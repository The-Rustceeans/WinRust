//! rust-settings: a solid color as the desktop background, and keeping a picture in Pictures\Wallpapers as the wallpaper
//! (link.rs downloads one).

use super::*;
use std::{io::{ErrorKind, Write}, path::{Path, PathBuf}};

mod address;
mod download;
mod image;
pub(super) mod link;
pub(super) mod lock;

fn not_saved(e: impl std::fmt::Display) -> String {
    tf!("Не удалось сохранить картинку: {}", "Could not save the picture: {}", ar: "تعذّر حفظ الصورة: {}", ja: "画像を保存できませんでした: {}", pt: "Não foi possível salvar a imagem: {}", zh: "无法保存图片：{}", es: "No se pudo guardar la imagen: {}", de: "Das Bild konnte nicht gespeichert werden: {}", fr: "Impossible d’enregistrer l’image : {}", tr: "Resim kaydedilemedi: {}", tw: "無法儲存圖片：{}", ko: "사진을 저장할 수 없습니다: {}", uk: "Не вдалося зберегти зображення: {}", it: "Impossibile salvare l'immagine: {}", e)
}

fn refused() -> String {
    t!("Windows не приняла фон", "Windows refused the background", ar: "رفض Windows الخلفية", ja: "Windows が背景を受け付けませんでした", pt: "O Windows recusou o plano de fundo", zh: "Windows 拒绝了该背景", es: "Windows rechazó el fondo", de: "Windows hat den Hintergrund abgelehnt", fr: "Windows a refusé l’arrière-plan", tr: "Windows arka planı kabul etmedi", tw: "Windows 拒絕了此背景", ko: "Windows에서 배경을 받아들이지 않았습니다", uk: "Windows не прийняла тло", it: "Windows ha rifiutato lo sfondo").into()
}

/// Pictures\Wallpapers, made when missing.
fn folder() -> Result<PathBuf, String> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).map_err(not_saved)?;
        let dir = p.to_string().map_err(not_saved);
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        PathBuf::from(dir?).join("Wallpapers")
    };
    std::fs::create_dir_all(&dir).map_err(not_saved)?;
    Ok(dir)
}

/// Writes `data` to `stem.ext` in `dir`, or `stem-1.ext` and so on: another file is never overwritten, and one that already
/// holds `data` is used as it is. The flag says whether the file is new.
fn keep(dir: &Path, stem: &str, ext: &str, data: &[u8]) -> std::io::Result<(PathBuf, bool)> {
    let mut n = 0;
    loop {
        let file = dir.join(if n == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") });
        match std::fs::File::options().write(true).create_new(true).open(&file) {
            Ok(mut f) => {
                let written = f.write_all(data);
                drop(f);
                written.inspect_err(|_| drop(std::fs::remove_file(&file)))?;
                return Ok((file, true));
            }
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
            Err(_) if std::fs::metadata(&file)?.len() == data.len() as u64 && std::fs::read(&file)? == data => return Ok((file, false)),
            Err(_) => n += 1,
        }
    }
}

/// Keeps `data` and hands the file to `set`. When that fails, a file written for it is removed again.
fn keep_and_set(dir: &Path, stem: &str, ext: &str, data: &[u8], set: impl FnOnce(&str) -> bool) -> Result<PathBuf, String> {
    let (file, new) = keep(dir, stem, ext, data).map_err(not_saved)?;
    if set(&file.to_string_lossy()) {
        return Ok(file);
    }
    if new {
        let _ = std::fs::remove_file(&file);
    }
    Err(refused())
}

/// Keeps `data` in Pictures\Wallpapers and makes it the wallpaper of the display chosen on the page.
fn apply(stem: &str, ext: &str, data: &[u8]) -> Result<PathBuf, String> {
    keep_and_set(&folder()?, stem, ext, data, |file| backdrop::set(file).is_ok())
}

/// An 8 x 8 BMP of one color (24 bits; a row of 8 needs no padding). The desktop stretches it over every monitor.
fn solid_bmp([r, g, b]: [u8; 3]) -> Vec<u8> {
    const DATA: u32 = 8 * 8 * 3;
    let mut out = b"BM".to_vec();
    // the file: its size, reserved, where the pixels start; then the header: its size, width, height
    for v in [54 + DATA, 0, 54, 40, 8, 8] {
        out.extend(v.to_le_bytes());
    }
    out.extend([1, 0, 24, 0]); // planes, bits
    for v in [0, DATA, 2835, 2835, 0, 0] {
        out.extend(v.to_le_bytes()); // no compression, pixel bytes, 72 dpi, no palette
    }
    out.extend([b, g, r].repeat(8 * 8));
    out
}

/// "#RRGGBB" when `file` is a color kept by `set_color`.
fn color_of(file: &Path) -> Option<String> {
    let (hex, number) = file.file_name()?.to_str()?.strip_prefix("solid-")?.strip_suffix(".bmp")?.split_at_checked(6)?;
    // "", or "-1" and so on from `keep`
    let ours = number.is_empty() || number.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (ours && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{hex}"))
}

/// The value of the "Solid color" row, read at every paint; empty while the wallpaper is a picture.
pub(super) fn color_text() -> String {
    backdrop::still().0.and_then(|f| color_of(&f)).unwrap_or_default()
}

/// A click on the "Solid color" row.
pub(super) fn pick_color(hwnd: HWND) {
    if let Some(c) = sys::pick_color(hwnd, unsafe { GetSysColor(COLOR_DESKTOP) }) {
        if let Err(e) = set_color(c) {
            note(e);
        }
    }
}

/// Makes `c` the desktop color (kept in the registry for the next sign-in) and a picture of it the wallpaper: with no
/// wallpaper at all the desktop goes on showing Windows' cached copy of the last picture. After a failure the old color is back.
fn set_color(c: u32) -> Result<(), String> {
    const KEY: &str = r"Control Panel\Colors";
    let [r, g, b, _] = c.to_le_bytes();
    let picture = || apply(&format!("solid-{r:02X}{g:02X}{b:02X}"), "bmp", &solid_bmp([r, g, b])).map(drop);
    if backdrop::chosen().is_some() {
        return picture(); // the desktop color is the one of every display
    }
    let paint = |c: u32| unsafe { SetSysColors(1, &COLOR_DESKTOP, &c) } != 0;
    let (old, saved) = (unsafe { GetSysColor(COLOR_DESKTOP) }, sys::string(HKEY_CURRENT_USER, KEY, "Background").unwrap_or_default());
    // the color first: the desktop repaints when the wallpaper changes
    let done = if sys::set_hkcu_string(KEY, "Background", &format!("{r} {g} {b}")) && paint(c) {
        picture()
    } else {
        Err(refused())
    };
    if done.is_err() {
        sys::set_hkcu_string(KEY, "Background", &saved);
        paint(old);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_color_is_a_valid_bmp() {
        let b = solid_bmp([0x12, 0x34, 0x56]);
        assert_eq!((b.len(), &b[..2]), (54 + 8 * 8 * 3, &b"BM"[..]));
        assert_eq!(u32::from_le_bytes(b[2..6].try_into().unwrap()) as usize, b.len());
        let file = std::env::temp_dir().join(format!("winrust-solid-{}.bmp", std::process::id()));
        std::fs::write(&file, &b).unwrap();
        // GDI reads it, as rust-explorer's desktop does
        unsafe {
            let bmp = LoadImageW(null_mut(), wide(&file.to_string_lossy()).as_ptr(), IMAGE_BITMAP, 0, 0, LR_LOADFROMFILE);
            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, bmp);
            assert_eq!([GetPixel(dc, 0, 0), GetPixel(dc, 7, 7), GetPixel(dc, 8, 0)], [0x563412, 0x563412, CLR_INVALID]);
            SelectObject(dc, old);
            DeleteDC(dc);
            DeleteObject(bmp);
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn the_preview_of_a_solid_color_is_even() {
        use windows_sys::Win32::Graphics::GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput};
        let file = std::env::temp_dir().join(format!("winrust-solid-preview-{}.bmp", std::process::id()));
        std::fs::write(&file, solid_bmp([0x2F, 0x6F, 0xA8])).unwrap();
        unsafe {
            let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
            input.GdiplusVersion = 1;
            GdiplusStartup(&mut token, &input, null_mut());
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = draw::scaled_wallpaper(screen, Some(&file), 160, 90);
            let old = SelectObject(dc, bmp);
            let odd = (0..160 * 90).find(|i| GetPixel(dc, i % 160, i / 160) != 0xA86F2F);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            GdiplusShutdown(token);
            assert_eq!(odd, None);
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn the_color_is_read_from_the_wallpaper() {
        assert_eq!(color_of(Path::new(r"C:\p\solid-1A2B3C.bmp")).as_deref(), Some("#1A2B3C"));
        assert_eq!(color_of(Path::new(r"C:\p\solid-1A2B3C-12.bmp")).as_deref(), Some("#1A2B3C"));
        for other in [r"C:\p\solid-facade-paris.jpg", r"C:\p\solid-facade-paris.bmp", r"C:\p\solid-facade.jpg", r"C:\p\solid-facade-.bmp", r"C:\p\solid-facade1.bmp", r"C:\p\solid-rock-photo.jpg", r"C:\p\solid-1A.bmp", r"C:\p\wallpaper-1.jpg", ""] {
            assert_eq!(color_of(Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn a_refused_picture_leaves_no_file_and_an_older_one_stays() {
        let dir = std::env::temp_dir().join(format!("winrust-wall-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let files = || std::fs::read_dir(&dir).unwrap().count();
        assert!(keep_and_set(&dir, "a", "bmp", b"one", |_| false).is_err());
        assert_eq!(files(), 0);
        let first = keep_and_set(&dir, "a", "bmp", b"one", |f| Path::new(f).is_file()).unwrap();
        assert_eq!(keep_and_set(&dir, "a", "bmp", b"one", |_| true).unwrap(), first); // the same color again: the same file
        assert!(keep_and_set(&dir, "a", "bmp", b"one", |_| false).is_err());
        assert_eq!(files(), 1); // it was there before
        assert!(keep_and_set(&dir, "a", "bmp", b"two", |_| true).unwrap().ends_with("a-1.bmp"));
        assert_eq!(std::fs::read(first).unwrap(), b"one"); // never overwritten
        let _ = std::fs::remove_dir_all(dir);
    }
}
