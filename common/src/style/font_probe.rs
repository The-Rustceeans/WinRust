//! Win32 GDI font family and glyph availability probes (cached, cleared on style reload).
use std::{collections::HashMap, sync::Mutex};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DEFAULT_CHARSET, DeleteObject, EnumFontFamiliesExW, GGI_MARK_NONEXISTING_GLYPHS,
    GetDC, GetGlyphIndicesW, LOGFONTW, ReleaseDC, SelectObject, TEXTMETRICW,
};

static INSTALLED_FAMILIES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
static ICON_FACES: Mutex<Option<HashMap<char, &'static str>>> = Mutex::new(None);

fn query_font_family_installed(face: &str) -> bool {
    let face = face.trim();
    if face.is_empty() {
        return false;
    }
    let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
    lf.lfCharSet = DEFAULT_CHARSET;
    let max = lf.lfFaceName.len() - 1;
    for (dst, ch) in lf.lfFaceName.iter_mut().take(max).zip(face.encode_utf16()) {
        *dst = ch;
    }
    unsafe extern "system" fn found(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, lp: isize) -> i32 {
        unsafe { *(lp as *mut bool) = true };
        0
    }
    let mut present = false;
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        if !dc.is_null() {
            EnumFontFamiliesExW(dc, &lf, Some(found), (&raw mut present) as isize, 0);
            ReleaseDC(std::ptr::null_mut(), dc);
        }
    }
    present
}

pub(super) fn font_family_installed(face: &str) -> bool {
    let key = face.trim().to_ascii_lowercase();
    if key.is_empty() {
        return false;
    }
    let mut guard = INSTALLED_FAMILIES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(&ok) = map.get(&key) {
        return ok;
    }
    let ok = query_font_family_installed(face);
    if map.len() >= 128 {
        map.clear();
    }
    map.insert(key, ok);
    ok
}

fn face_has_glyph(face: &str, ch: char) -> bool {
    let mut u16buf = [0u16; 2];
    let encoded = ch.encode_utf16(&mut u16buf);
    if encoded.len() != 1 {
        return false;
    }
    let wface: Vec<u16> = face.encode_utf16().chain([0]).collect();
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return true;
        }
        let f = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wface.as_ptr());
        if f.is_null() {
            ReleaseDC(std::ptr::null_mut(), dc);
            return true;
        }
        let old = SelectObject(dc, f);
        let mut idx = 0xFFFFu16;
        let ok = GetGlyphIndicesW(dc, encoded.as_ptr(), 1, &mut idx, GGI_MARK_NONEXISTING_GLYPHS) == 1 && idx != 0xFFFF;
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(std::ptr::null_mut(), dc);
        ok
    }
}

/// Icon font face for a specific glyph: prefers `icon_face()`, falling back to `Segoe MDL2 Assets` if missing.
pub fn icon_face_for(ch: char) -> &'static str {
    let primary = super::fonts::icon_face();
    if primary == "Segoe MDL2 Assets" || ch == '\0' {
        return primary;
    }
    let mut guard = ICON_FACES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(&face) = map.get(&ch) {
        return face;
    }
    let face = if face_has_glyph(primary, ch) { primary } else { "Segoe MDL2 Assets" };
    if map.len() >= 128 {
        map.clear();
    }
    map.insert(ch, face);
    face
}

pub(super) fn invalidate_probes() {
    *INSTALLED_FAMILIES.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *ICON_FACES.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_family_installed_detects_standard_windows_fonts() {
        assert!(font_family_installed("Segoe UI"));
        assert!(!font_family_installed("WinRust Nonexistent Test Font 99999"));
        assert!(!font_family_installed("   "));
    }

    #[test]
    fn icon_face_for_returns_valid_icon_font() {
        let face = icon_face_for('\u{E701}');
        assert!(matches!(face, "Segoe Fluent Icons" | "Segoe MDL2 Assets"));
    }
}
