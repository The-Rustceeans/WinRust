//! Save plain text or a bitmap when the clipboard has no file or shell items.
use super::*;
use std::io::{self, Write};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

fn enabled(key: &str) -> bool {
    let default = u32::from(matches!(key, "DetectFormat" | "RenamePasted"));
    winrust_common::reg::get_dword(r"HKCU\Software\WinRust\Enhancements", key).unwrap_or(default) != 0
}

const BITMAP: u32 = 2;
const TEXT: u32 = 13;
pub(super) fn available() -> bool {
    unsafe { (enabled("PasteImage") && IsClipboardFormatAvailable(BITMAP) != 0) || (enabled("PasteText") && IsClipboardFormatAvailable(TEXT) != 0) }
}

// Conservative hints only. Never infer a script or executable suffix.
fn extension(data: &str) -> &'static str {
    let s = data.trim_start_matches('\u{feff}').trim();
    let prefix = s.chars().take(80).collect::<String>().to_ascii_lowercase();
    if prefix.starts_with("<!doctype html") || prefix.starts_with("<html>") || prefix.starts_with("<html ") {
        ".html"
    } else if prefix.starts_with("<?xml ") && s.ends_with('>') {
        ".xml"
    } else if (s.starts_with("{\"") || s.starts_with("{\n") || s.starts_with("{\r\n")) && s.ends_with('}')
        || s.starts_with("[{") && s.ends_with("}]") {
        ".json"
    } else if prefix.starts_with("# ") && s.contains('\n') {
        ".md"
    } else if prefix.starts_with("select ") && s.ends_with(';') {
        ".sql"
    } else if (prefix.starts_with('.') || prefix.starts_with('#')) && s.contains('{') && s.contains(':') && s.ends_with('}') {
        ".css"
    } else if prefix.starts_with("fn main()") && s.ends_with('}') {
        ".rs"
    } else { ".txt" }
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn image(bitmap: HANDLE) -> Option<Vec<u8>> {
    use windows::{core::Interface, Win32::System::Com::{StructuredStorage::*, STATFLAG_NONAME}};
    use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromHBITMAP, GdipDisposeImage, GdipSaveImageToStream};
    let stream = CreateStreamOnHGlobal(Default::default(), true).ok()?;
    let codec = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    let mut copy = ptr::null_mut();
    if GdipCreateBitmapFromHBITMAP(bitmap, ptr::null_mut(), &mut copy) != 0 { return None; }
    let status = GdipSaveImageToStream(copy.cast(), stream.as_raw(), &codec, ptr::null());
    GdipDisposeImage(copy.cast());
    if status != 0 { return None; }
    let mut stat = Default::default();
    stream.Stat(&mut stat, STATFLAG_NONAME).ok()?;
    let len = usize::try_from(stat.cbSize).ok()?;
    let block = GetHGlobalFromStream(&stream).ok()?.0;
    if len == 0 || len > isize::MAX as usize || len > GlobalSize(block) { return None; }
    let p = GlobalLock(block).cast::<u8>();
    if p.is_null() { return None; }
    let bytes = std::slice::from_raw_parts(p, len).to_vec();
    GlobalUnlock(block);
    Some(bytes)
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn content() -> Option<(String, Vec<u8>)> {
    let bitmap = if enabled("PasteImage") { GetClipboardData(BITMAP) } else { ptr::null_mut() };
    if !bitmap.is_null() {
        if let Some(bytes) = image(bitmap) { return Some((".png".into(), bytes)); }
    }
    if !enabled("PasteText") { return None; }
    let block = GetClipboardData(TEXT);
    if block.is_null() { return None; }
    let bytes = GlobalSize(block);
    if bytes < 2 || bytes > isize::MAX as usize { return None; }
    let n = bytes / 2;
    let p = GlobalLock(block).cast::<u16>();
    if p.is_null() { return None; }
    let data = std::slice::from_raw_parts(p, n);
    let text = data.iter().position(|&c| c == 0).map(|end| String::from_utf16_lossy(&data[..end]));
    GlobalUnlock(block);
    let text = text?;
    let suffix = if enabled("DetectFormat") { extension(&text) } else { ".txt" };
    Some((suffix.to_owned(), text.into_bytes()))
}

fn save(dir: &Path, base: &str, ext: &str, bytes: &[u8]) -> io::Result<String> {
    for i in 0..100000 {
        let name = if i == 0 { format!("{base}{ext}") } else { format!("{base} ({i}){ext}") };
        let path = dir.join(&name);
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    drop(file);
                    let _ = fs::remove_file(path);
                    return Err(e);
                }
                return Ok(name);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub(super) fn paste_data(h: HWND, dir: &Path) {
    if !dir.is_absolute() || !dir.is_dir() {
        warn(h, t!("Для вставки выберите обычную папку", "Choose a file system folder to paste here", es: "Elige una carpeta del sistema de archivos para pegar aquí", ar: "اختر مجلد نظام ملفات للصقه هنا", tw: "請選擇檔案系統中的資料夾以貼上內容", fr: "Choisissez un dossier du système de fichiers pour coller ici", de: "Wählen Sie zum Einfügen einen Ordner des Dateisystems", tr: "Buraya yapıştırmak için dosya sistemindeki bir klasörü seçin"));
        return;
    }
    let data = unsafe {
        if OpenClipboard(h) == 0 { warn(h, &io::Error::last_os_error().to_string()); return; }
        let data = content();
        CloseClipboard();
        data
    };
    let Some((ext, bytes)) = data else { warn(h, &io::Error::from_raw_os_error(13).to_string()); return };
    let base = t!("Буфер обмена", "Clipboard", es: "Portapapeles", ar: "الحافظة", tw: "剪貼簿", fr: "Presse-papiers", de: "Zwischenablage", tr: "Pano");
    match save(dir, base, &ext, &bytes) {
        Ok(name) => {
            record_created(&dir.join(&name), false);
            if cur_dir() == dir { reload_then(h, move || if enabled("RenamePasted") { rename_new(Some(name)) } else { select_row(&name) }); }
        }
        Err(e) => warn(h, &creation_error(dir, base, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn port_formats() {
        for (text, ext) in [(r#"{"a": 3}"#, ".json"), ("#!/bin/bash\necho hello", ".txt"),
            ("<html><body></body></html>", ".html"), ("Привет", ".txt"), ("fn main() {}", ".rs"),
            ("@echo off\r\ndir", ".txt"), ("[InternetShortcut]\nURL=...", ".txt"),
            ("\u{feff}<?xml version=\"1.0\"?><root/>", ".xml"), ("# Title\nBody", ".md"),
            ("SELECT * FROM items;", ".sql"), (".item { color: red }", ".css")] {
            assert_eq!(extension(text), ext);
        }
    }
    #[test]
    fn port_saving() {
        let dir = env::temp_dir().join(format!("wr-paste-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = "тест".as_bytes();
        assert_eq!(save(&dir, "Буфер", ".txt", data).unwrap(), "Буфер.txt");
        assert_eq!(save(&dir, "Буфер", ".txt", b"2").unwrap(), "Буфер (1).txt");
        assert_eq!(fs::read(dir.join("Буфер.txt")).unwrap(), data);
        assert_eq!(fs::read(dir.join("Буфер (1).txt")).unwrap(), b"2");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn port_png() {
        use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
        unsafe {
            ui::gdiplus_start();
            let pixels = [0xff112233u32; 4];
            let h = CreateBitmap(2, 2, 1, 32, pixels.as_ptr().cast());
            let png = image(h).unwrap();
            DeleteObject(h);
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        }
    }
}
