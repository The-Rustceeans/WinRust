//! TAR (plain or packed with gzip, bzip2, xz, zstd) and RAR (#2672), read by the libarchive Windows brings along:
//! archiveint.dll, which its tar.exe and Explorer use as well. Not tar.exe itself: it leaves out files whose name the
//! system's code page cannot say. Names, writing and progress are ours, as for ZIP; nothing is ever written through a link.
//! shortcut: libarchive does not compare every check sum (not that of a file stored in a RAR without packing, nor gzip's), so
//! such damage goes unnoticed here as it does in tar.exe.
use super::*;
use crate::{exact as fs, zipx::{safe_path, set_mtime, unused}};
use std::{ffi::{CStr, c_char, c_int, c_void}, io::Write, path::{Path, PathBuf}, sync::{OnceLock, atomic::Ordering::Relaxed}, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows_sys::{Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW}, w};

const ENDINGS: [&str; 10] = [".rar", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz", ".txz", ".tar.zst", ".tzst"];
const EOF: c_int = 1;
const RETRY: c_int = -10;
const WARN: c_int = -20; // and below: this entry, or all of the archive, cannot be read

type Archive = *mut c_void;
type Entry = *mut c_void;

macro_rules! library {
    ($(fn $name:ident($($ty:ty),*) -> $ret:ty;)*) => {
        struct Lib { $($name: unsafe extern "C" fn($($ty),*) -> $ret,)* }
        impl Lib {
            /// Kept loaded for the life of the process, as these function pointers are.
            fn load() -> Option<Lib> {
                unsafe {
                    let dll = LoadLibraryExW(w!("archiveint.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                    if dll.is_null() { return None; }
                    Some(Lib { $($name: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn($($ty),*) -> $ret>(
                        GetProcAddress(dll, concat!(stringify!($name), "\0").as_ptr())?),)* })
                }
            }
        }
    };
}

library! {
    fn archive_read_new() -> Archive;
    fn archive_read_support_filter_all(Archive) -> c_int;
    fn archive_read_support_format_all(Archive) -> c_int;
    fn archive_read_set_options(Archive, *const c_char) -> c_int;
    fn archive_read_open_filename_w(Archive, *const u16, usize) -> c_int;
    fn archive_read_next_header(Archive, *mut Entry) -> c_int;
    fn archive_read_data(Archive, *mut c_void, usize) -> isize;
    fn archive_read_free(Archive) -> c_int;
    fn archive_filter_bytes(Archive, c_int) -> i64;
    fn archive_error_string(Archive) -> *const c_char;
    fn archive_entry_pathname_w(Entry) -> *const u16;
    fn archive_entry_hardlink_w(Entry) -> *const u16;
    fn archive_entry_filetype(Entry) -> u16;
    fn archive_entry_mtime(Entry) -> i64;
}

fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(Lib::load).as_ref()
}

/// The name without the archive's ending ("a" for "a.tar.gz"), for an archive that can be unpacked here.
pub(super) fn stem(p: &Path) -> Option<String> {
    let name = p.file_name()?.to_string_lossy().into_owned();
    let low = name.to_ascii_lowercase();
    let end = ENDINGS.iter().find(|e| low.len() > e.len() && low.ends_with(*e))?;
    lib()?;
    Some(name[..name.len() - end.len()].to_string())
}

struct Reader(&'static Lib, Archive);

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { (self.0.archive_read_free)(self.1) };
    }
}

impl Reader {
    /// `utf8`: names without a mark of their own (an ordinary TAR has none) are UTF-8, not the system's code page.
    fn open(archive: &Path, utf8: bool) -> Result<Reader, String> {
        let lib = lib().ok_or("archiveint.dll")?;
        unsafe {
            let r = Reader(lib, (lib.archive_read_new)());
            if r.1.is_null() { return Err("archiveint.dll".into()); }
            (lib.archive_read_support_filter_all)(r.1);
            (lib.archive_read_support_format_all)(r.1);
            if utf8 { (lib.archive_read_set_options)(r.1, c"hdrcharset=UTF-8".as_ptr()); }
            let path = crate::w(&fs::exact(archive).to_string_lossy());
            if (lib.archive_read_open_filename_w)(r.1, path.as_ptr(), 1 << 18) < WARN { return Err(r.error()); }
            Ok(r)
        }
    }

    fn error(&self) -> String {
        let s = unsafe { (self.0.archive_error_string)(self.1) };
        if s.is_null() { "?".into() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() }
    }

    /// The next entry; None at the end.
    fn next(&self) -> Result<Option<Entry>, String> {
        let mut e = std::ptr::null_mut();
        loop {
            return match unsafe { (self.0.archive_read_next_header)(self.1, &mut e) } {
                EOF => Ok(None),
                RETRY => continue,
                r if r < WARN => Err(self.error()),
                _ => Ok(Some(e)),
            };
        }
    }
}

/// A name of the archive, with "_" for a colon, as Windows' own tar.exe has it: `safe_path` takes one for a drive or a stream.
unsafe fn text(s: *const u16) -> Option<String> {
    if s.is_null() { return None; }
    let len = (0..).take_while(|&i| unsafe { *s.add(i) } != 0).count();
    let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(s, len) });
    Some(name.replace(':', "_"))
}

/// Unpacks everything into `out`. Err("cancelled") after a cancel, as from the ZIP code.
pub(super) fn extract(archive: &Path, out: &Path, p: &Progress) -> Result<(), String> {
    p.total_bytes.fetch_add(fs::metadata(archive).map_or(0, |m| m.len()), Relaxed);
    let mut shown = 0;
    if unpack(archive, out, p, true, &mut shown)? { return Ok(()); }
    let _ = fs::remove_dir_all(out); // made just now; its names were not UTF-8: once more, in the system's code page
    if unpack(archive, out, p, false, &mut shown)? { Ok(()) } else { Err(t!("Неверное имя", "bad name", ar: "اسم غير صالح", ja: "ファイル名が無効です", pt: "Nome inválido", zh: "文件名无效", cs: "Neplatný název", es: "Nombre no válido", de: "Ungültiger Name", fr: "Nom invalide", tr: "Geçersiz ad", tw: "檔名無效", ko: "잘못된 이름", uk: "Хибне ім’я", it: "nome non valido").into()) }
}

/// Ok(false): a name could not be read. `shown`: how much of the archive the progress has counted already.
fn unpack(archive: &Path, out: &Path, p: &Progress, utf8: bool, shown: &mut i64) -> Result<bool, String> {
    let r = Reader::open(archive, utf8)?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let (mut dirs, mut links) = (Vec::<(PathBuf, SystemTime)>::new(), 0);
    let mut buf = vec![0u8; 1 << 18];
    while let Some(e) = r.next()? {
        if !p.wait() { return Err("cancelled".into()); }
        let Some(name) = (unsafe { text((r.0.archive_entry_pathname_w)(e)) }) else { return Ok(false) };
        let Some(path) = safe_path(out, &name)? else { continue };
        let ctx = |x: std::io::Error| format!("{name}: {x}");
        let time = u64::try_from(unsafe { (r.0.archive_entry_mtime)(e) }).ok().filter(|&s| s > 0).and_then(|s| UNIX_EPOCH.checked_add(Duration::from_secs(s)));
        let hard = unsafe { text((r.0.archive_entry_hardlink_w)(e)) };
        match unsafe { (r.0.archive_entry_filetype)(e) } & 0xF000 {
            0x4000 => {
                fs::create_dir_all(&path).map_err(ctx)?;
                dirs.extend(time.map(|t| (path, t)));
                continue;
            }
            0x8000 | 0 => {}
            _ => { links += 1; continue } // a symbolic link, a device: a file written through a link could leave the folder
        }
        let path = unused(path);
        if let Some(d) = path.parent() { fs::create_dir_all(d).map_err(ctx)?; }
        let mut f = fs::File::create_new(&path).map_err(ctx)?;
        if let Some(from) = hard { // the same file once more: only its first name has the data
            let from = safe_path(out, &from)?.ok_or_else(|| name.clone())?;
            let mut from = fs::File::open(from).map_err(ctx)?;
            std::io::copy(&mut from, &mut f).map_err(ctx)?;
            continue;
        }
        loop {
            let n = unsafe { (r.0.archive_read_data)(r.1, buf.as_mut_ptr().cast(), buf.len()) };
            if n == RETRY as isize { continue; }
            if n < 0 { return Err(format!("{name}: {}", r.error())); }
            if n == 0 { break; }
            f.write_all(&buf[..n as usize]).map_err(ctx)?;
            let read = unsafe { (r.0.archive_filter_bytes)(r.1, -1) };
            if read > *shown { p.bytes.fetch_add((read - *shown) as u64, Relaxed); *shown = read; }
            if !p.wait() { return Err("cancelled".into()); }
        }
        if let Some(t) = time { let _ = f.set_modified(t); }
    }
    for (d, t) in dirs.into_iter().rev() { set_mtime(&d, t); } // writing into a folder changes its time
    if links > 0 { return Err(links_left_out(links)); }
    Ok(true)
}

fn links_left_out(n: u32) -> String {
    tf!("Символические ссылки не распакованы: {n}. Остальное распаковано.", "Symbolic links were left out: {n}. Everything else was unpacked.", ar: "تُركت الروابط الرمزية: {n}. فُكّ ضغط كل شيء آخر.", ja: "シンボリック リンクは展開されませんでした: {n}。それ以外は展開されました。", pt: "Links simbólicos não extraídos: {n}. Todo o resto foi extraído.", zh: "未解压符号链接：{n}。其余内容已解压。", cs: "Symbolické odkazy nebyly rozbaleny: {n}. Vše ostatní bylo rozbaleno.", es: "Enlaces simbólicos no extraídos: {n}. Todo lo demás se extrajo.", de: "Symbolische Links nicht entpackt: {n}. Alles andere wurde entpackt.", fr: "Liens symboliques non extraits : {n}. Tout le reste a été extrait.", tr: "Sembolik bağlantılar çıkarılmadı: {n}. Geri kalan her şey çıkarıldı.", tw: "未解壓縮符號連結：{n}。其餘內容已解壓縮。", ko: "기호화된 링크는 풀지 않았습니다: {n}. 나머지는 모두 풀었습니다.", uk: "Символічні посилання не розпаковано: {n}. Решту розпаковано.", it: "I collegamenti simbolici sono stati esclusi: {n}. Tutto il resto è stato estratto.")
}

#[cfg(test)]
#[path = "tar_rar_tests.rs"]
mod tests;
