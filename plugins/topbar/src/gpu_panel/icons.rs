//! GPU panel icon resources: HICON/glyph rasterization and the persistent per-app icon cache.

use super::render::gpu_log;
use super::*;

/// HICON to straight BGRA pixels at `size` x `size`, drawn with `DrawIconEx` — the same compositing the GDI
/// path uses, so mask-only and legacy icons come out right (GetIconInfo + GetDIBits lost them).
pub(super) unsafe fn icon_rgba(ic: isize, size: i32) -> Option<(u32, u32, Vec<u8>)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx};
    let s = size.max(1);
    let screen = GetDC(std::ptr::null_mut());
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = s;
    bmi.bmiHeader.biHeight = -s;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    let mem = CreateCompatibleDC(screen); // before the screen DC is released: it must still be valid
    ReleaseDC(std::ptr::null_mut(), screen);
    if hbm.is_null() || bits.is_null() || mem.is_null() {
        if !hbm.is_null() { DeleteObject(hbm); }
        if !mem.is_null() { DeleteDC(mem); }
        return None;
    }
    let old = SelectObject(mem, hbm);
    DrawIconEx(mem, 0, 0, ic as _, s, s, 0, std::ptr::null_mut(), DI_NORMAL);
    GdiFlush();
    let mut px = std::slice::from_raw_parts_mut(bits as *mut u8, s as usize * s as usize * 4).to_vec();
    SelectObject(mem, old);
    DeleteObject(hbm);
    DeleteDC(mem);
    // icons without a usable alpha channel (legacy, or DrawIconEx leaving only stray alpha) come out faint or
    // invisible: when no pixel is fully opaque, treat the whole icon as opaque
    let mut any_opaque = false;
    for p in px.chunks_exact(4) {
        if p[3] == 255 {
            any_opaque = true;
            break;
        }
    }
    if !any_opaque {
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
    // the DIB is BGRA; add_image takes RGBA
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some((s as u32, s as u32, px))
}

/// A glyph from the icon font (the folder rows): white coverage rasterized through GDI and returned as
/// straight BGRA tinted with `color` (ARGB), alpha = coverage.
pub(super) unsafe fn glyph_rgba(ch: char, size: i32, color: u32) -> Option<(u32, u32, Vec<u8>)> {
    let s = size.max(1);
    let screen = GetDC(std::ptr::null_mut());
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = s;
    bmi.bmiHeader.biHeight = -s;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    let mem = CreateCompatibleDC(screen);
    ReleaseDC(std::ptr::null_mut(), screen);
    if hbm.is_null() || bits.is_null() || mem.is_null() {
        if !hbm.is_null() { DeleteObject(hbm); }
        if !mem.is_null() { DeleteDC(mem); }
        return None;
    }
    let old = SelectObject(mem, hbm);
    let face = wide(winrust_common::style::icon_face());
    let font = CreateFontW(-crate::sc(16), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    let oldf = SelectObject(mem, font);
    SetBkMode(mem, TRANSPARENT as i32);
    SetTextColor(mem, 0x00FF_FFFF);
    let wc: Vec<u16> = vec![ch as u16, 0];
    let mut rc = RECT { left: 0, top: 0, right: s, bottom: s };
    DrawTextW(mem, wc.as_ptr(), 1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    GdiFlush();
    let mut px = std::slice::from_raw_parts_mut(bits as *mut u8, (s * s * 4) as usize).to_vec();
    SelectObject(mem, oldf);
    DeleteObject(font);
    SelectObject(mem, old);
    DeleteObject(hbm);
    DeleteDC(mem);
    let (cr, cg, cb) = ((((color >> 16) & 255) as u8), (((color >> 8) & 255) as u8), ((color & 255) as u8));
    for p in px.chunks_exact_mut(4) {
        let cov = p[0].max(p[1]).max(p[2]);
        p[0] = cr;
        p[1] = cg;
        p[2] = cb;
        p[3] = cov;
    }
    Some((s as u32, s as u32, px))
}

fn icon_cache_dir() -> std::path::PathBuf {
    std::env::var_os("APPDATA").map(|d| std::path::PathBuf::from(d).join("WinRust").join("gpu-icon-cache")).unwrap_or_default()
}

/// Stable file name for one app's icon at one size (FNV-1a over the path and size).
fn icon_cache_file(key: &str, size: i32) -> std::path::PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut bytes = b"v2".to_vec(); // bump when the extraction changes: old cache files are then ignored
    bytes.extend_from_slice(key.as_bytes());
    bytes.extend_from_slice(&size.to_le_bytes());
    for b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    icon_cache_dir().join(format!("{hash:016x}.bin"))
}

/// Persistent icon cache: `[u32 w][u32 h][BGRA]`, so a launch paints app icons from disk without
/// touching the icon handles.
pub(super) fn disk_load(key: &str, size: i32) -> Option<Vec<u8>> {
    let data = std::fs::read(icon_cache_file(key, size)).ok()?;
    if data.len() < 8 {
        return None;
    }
    let (w, h) = (u32::from_le_bytes(data[0..4].try_into().ok()?), u32::from_le_bytes(data[4..8].try_into().ok()?));
    if w == 0 || h == 0 || data.len() != 8 + (w * h * 4) as usize {
        return None;
    }
    Some(data[8..].to_vec())
}

pub(super) fn disk_store(key: &str, w: i32, h: i32, px: &[u8]) {
    let path = icon_cache_file(key, w);
    let mut err = String::new();
    if let Some(dir) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            err.push_str(&format!("mkdir {}: {e}; ", dir.display()));
        }
    }
    let mut out = Vec::with_capacity(8 + px.len());
    out.extend_from_slice(&(w as u32).to_le_bytes());
    out.extend_from_slice(&(h as u32).to_le_bytes());
    out.extend_from_slice(px);
    if let Err(e) = std::fs::write(&path, out) {
        err.push_str(&format!("write {}: {e}", path.display()));
    }
    if !err.is_empty() {
        gpu_log(&format!("icon store failed: {err}"));
    }
}
