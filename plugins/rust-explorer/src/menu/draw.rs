//! Owner-draw menu measuring, painting, and native popup window framing.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{bitmap_info, chrome, metrics, ours, parts, sc};
use crate::ui::{fill, pal, ui_face};
use std::{cell::Cell, ptr};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Controls::*, WindowsAndMessaging::*}};

fn font(px: i32, weight: i32, face: &str) -> isize { crate::ui::font_px(sc(px), weight, face) }

/// Windows can leave the shared menu DC in OPAQUE / black-background state during a partial
/// redraw (when a submenu opens). Reset it before every DrawTextW to avoid black boxes.
unsafe fn draw_text_w(dc: HDC, chars: &[u16], r: RECT, color: u32, flags: u32) {
    if chars.is_empty() { return; }
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    SetTextColor(dc, color);
    let mut rc = r;
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut rc, flags | DT_SINGLELINE | DT_VCENTER);
}

unsafe fn draw_text_str(dc: HDC, s: &str, r: RECT, color: u32, flags: u32) {
    if s.is_empty() { return; }
    let wide: Vec<u16> = s.encode_utf16().collect();
    draw_text_w(dc, &wide, r, color, flags | DT_NOPREFIX | DT_END_ELLIPSIS);
}

unsafe fn bitmap_icon(dc: HDC, bitmap: HBITMAP, r: RECT, icon_px: i32) {
    let Some(b) = bitmap_info(bitmap) else { return };
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, bitmap);
    let k = (icon_px as f32 / b.bmWidth.max(1) as f32).min(icon_px as f32 / b.bmHeight.max(1) as f32);
    let (w, h) = ((b.bmWidth as f32 * k).round().max(1.0) as i32,
                  (b.bmHeight as f32 * k).round().max(1.0) as i32);
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    if b.bmBitsPixel == 32 {
        AlphaBlend(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8,
        });
    } else {
        StretchBlt(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, SRCCOPY);
    }
    SelectObject(src, old);
    DeleteDC(src);
}

unsafe fn label_width(dc: HDC, chars: &[u16]) -> i32 {
    let mut bounds = RECT::default();
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut bounds, DT_CALCRECT | DT_SINGLELINE);
    bounds.right
}

const MENU_CLASS: [u16; 6] = [0x23, 0x33, 0x32, 0x37, 0x36, 0x38]; // "#32768", the popup menu window class

#[derive(Clone, Copy)]
struct Shaped {
    hwnd: usize,
    w: i32,
    h: i32,
    square: bool,
}

thread_local! {
    static SHAPED: Cell<[Shaped; 8]> = const { Cell::new([Shaped { hwnd: 0, w: 0, h: 0, square: false }; 8]) };
}

/// Drops cached popup-window corner shapes so theme switches re-apply square vs rounded regions immediately.
pub fn invalidate() {
    SHAPED.set([Shaped { hwnd: 0, w: 0, h: 0, square: false }; 8]);
}

struct Found {
    hwnds: [HWND; 8],
    n: usize,
}

unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> i32 {
    let f = &mut *(lp as *mut Found);
    if f.n == f.hwnds.len() { return 1 }
    let mut class = [0u16; 8];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    if len == 6 && class[..6] == MENU_CLASS {
        f.hwnds[f.n] = hwnd;
        f.n += 1;
    }
    1
}

/// Trims the light native popup frame and applies corners through `menu::chrome` (following `style().square()`).
/// `DRAWITEMSTRUCT::hwndItem` holds the menu's `HMENU`, not a window, which is why the popups are looked up by class:
/// every menu, submenus included, is a `#32768` window of this thread.
unsafe fn shape() {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    let square = winrust_common::style::style().square();
    let mut f = Found { hwnds: [ptr::null_mut(); 8], n: 0 };
    EnumThreadWindows(GetCurrentThreadId(), Some(visit), &mut f as *mut Found as LPARAM);
    for hwnd in f.hwnds[..f.n].iter().copied() {
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 8 || h < 8 { continue }
        if SHAPED.with(|c| c.get()).iter().any(|s| s.hwnd == hwnd as usize && s.w == w && s.h == h && s.square == square) { continue }
        chrome::trim(hwnd, w, h); // clip the light theme frame and apply square or rounded corners
        SHAPED.with(|c| {
            let mut a = c.get();
            a.rotate_left(1);
            a[7] = Shaped { hwnd: hwnd as usize, w, h, square };
            c.set(a);
        });
    }
}

/// WM_MEASUREITEM / WM_DRAWITEM for our items; false: an extension or the default window proc owns it.
pub unsafe fn message(h: HWND, msg: u32, lp: LPARAM) -> bool {
    let m = metrics();
    if msg == WM_MEASUREITEM {
        let mi = &mut *(lp as *mut MEASUREITEMSTRUCT);
        let Some(e) = ours(mi.CtlType, mi.itemData) else { return false };
        if chrome::is_pad(e) {
            (mi.itemWidth, mi.itemHeight) = (0, chrome::pad_height());
            return true;
        }
        if e.sep {
            (mi.itemWidth, mi.itemHeight) = (0, m.sep_height as u32);
            return true;
        }
        if let Some(width) = e.width {
            (mi.itemWidth, mi.itemHeight) = (sc(width) as u32, m.row_height as u32);
            return true;
        }
        let dc = GetDC(h);
        let f = font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT;
        let old = SelectObject(dc, f);
        let (label, shortcut) = parts(e);
        let hint = if shortcut.is_empty() { 0 } else { sc(24) + label_width(dc, shortcut) };
        let width = if e.shell {
            label_width(dc, label) + hint
        } else {
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(dc, label.as_ptr(), label.len() as i32, &mut extent);
            extent.cx + hint
        };
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(h, dc);
        let overhead = m.text_offset + m.content_margin + m.icon_px;
        (mi.itemWidth, mi.itemHeight) = ((width + overhead) as u32, m.row_height as u32);
        return true;
    }
    let di = &*(lp as *const DRAWITEMSTRUCT);
    shape(); // every popup loses its frame, extension items included
    let Some(e) = ours(di.CtlType, di.itemData) else { return false };
    let (dc, r) = (di.hDC, di.rcItem);
    let saved = SaveDC(dc);
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    fill(dc, r, pal().bg, 0);
    if chrome::is_pad(e) { RestoreDC(dc, saved); return true; }
    if e.sep {
        let y = (r.top + r.bottom) / 2;
        fill(dc, RECT { left: r.left + m.sep_inset, top: y, right: r.right - m.sep_inset, bottom: y + 1 }, pal().line, 0);
        RestoreDC(dc, saved);
        SetBkMode(dc, TRANSPARENT as i32);
        SetBkColor(dc, pal().bg);
        return true;
    }
    if di.itemState & ODS_SELECTED != 0 && !e.off {
        fill(dc, RECT { left: r.left + m.outer_margin, top: r.top + sc(1), right: r.right - m.outer_margin, bottom: r.bottom - sc(1) }, pal().hover, m.hover_radius);
    }
    let disabled = di.itemState & (ODS_GRAYED | ODS_DISABLED) != 0;
    let (label, shortcut) = parts(e);
    let f_txt = font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT;
    let f_glyph = crate::ui::font_px(m.glyph_px, 400, winrust_common::style::icon_face()) as HFONT;
    let old = SelectObject(dc, f_glyph);
    let ink = if e.off { winrust_common::style::mix(pal().bg, pal().dim, 0.55) } else { pal().text };
    let icon_cx = r.left + m.content_margin + m.icon_px / 2;
    let icon = RECT { left: icon_cx - m.icon_slot / 2, right: icon_cx + m.icon_slot / 2, ..r };
    let bitmap = e.icon.as_ref().map_or(e.bitmap, super::assets::Icon::bitmap);
    if !bitmap.is_null() { bitmap_icon(dc, bitmap, icon, m.icon_px); }
    else { draw_text_str(dc, e.glyph, icon, if e.off { ink } else { pal().dim }, DT_CENTER); }
    let right_cx = r.right - m.content_margin - m.icon_px / 2;
    let right = RECT { left: right_cx - m.right_slot / 2, right: right_cx + m.right_slot / 2, ..r };
    let checked = e.checked || di.itemState & ODS_CHECKED != 0;
    let checkmark = e.checkmarks[checked as usize];
    if !checkmark.is_null() {
        let target = if !bitmap.is_null() && !e.sub && shortcut.is_empty() { right } else { icon };
        bitmap_icon(dc, checkmark, target, m.icon_px);
    } else if checked {
        draw_text_str(dc, "\u{E73E}", if e.sub || !shortcut.is_empty() { icon } else { right }, pal().accent, DT_CENTER);
    }
    if e.sub { draw_text_str(dc, "\u{E76C}", right, pal().dim, DT_CENTER); }

    SelectObject(dc, f_txt);
    let mut bounds = RECT { left: r.left + m.text_offset, right: r.right - m.content_margin - m.icon_px, ..r };
    if !shortcut.is_empty() {
        draw_text_w(dc, shortcut, bounds, pal().dim, DT_RIGHT | DT_NOPREFIX);
        bounds.right -= label_width(dc, shortcut) + sc(12);
    }
    let text_color = if e.off { ink } else if disabled { pal().dim } else { pal().text };
    let prefix = if !e.shell { DT_NOPREFIX } else if di.itemState & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 };
    draw_text_w(dc, label, bounds, text_color, DT_END_ELLIPSIS | prefix);
    SelectObject(dc, old);
    DeleteObject(f_txt);
    DeleteObject(f_glyph);
    RestoreDC(dc, saved);
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    if e.sub {
        ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom); // keeps the system from painting its own arrow over ours
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_text_w_enforces_transparent_background_even_when_dc_was_opaque() {
        unsafe {
            let screen = GetDC(ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, 96, 32);
            ReleaseDC(ptr::null_mut(), screen);
            assert!(!dc.is_null() && !bmp.is_null());
            let old_bmp = SelectObject(dc, bmp);
            let f = crate::ui::font_px(14, 400, "Segoe UI") as HFONT;
            let old_font = SelectObject(dc, f);

            // Paint a distinct non-black fill, then sabotage the DC with OPAQUE + black background color
            // (reproducing the submenu partial-repaint failure mode).
            let bg = 0x0044_6688u32;
            fill(dc, RECT { left: 0, top: 0, right: 96, bottom: 32 }, bg, 0);
            SetBkMode(dc, OPAQUE as i32);
            SetBkColor(dc, 0x0000_0000);

            let label: Vec<u16> = "Copy".encode_utf16().collect();
            draw_text_w(dc, &label, RECT { left: 8, top: 0, right: 88, bottom: 32 }, 0x00FF_FFFF, DT_NOPREFIX);

            assert_eq!(GetBkMode(dc), TRANSPARENT as i32);
            // Corner pixels inside the text rect must retain the underlying fill rather than an opaque black box.
            assert_eq!(GetPixel(dc, 8, 2), bg);
            assert_eq!(GetPixel(dc, 84, 29), bg);

            SelectObject(dc, old_font);
            DeleteObject(f);
            SelectObject(dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
}
