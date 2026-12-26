//! Unified Windows 11-style desktop compositor for rust-explorer --desktop.
//! Replaces LWA_COLORKEY with 32-bit premultiplied ARGB dirty-rect rendering:
//! - Live wallpaper mode (Wallpaper Engine / WorkerW): UpdateLayeredWindowIndirect(prcDirty),
//!   alpha=1/255 over fullscreen live wallpapers (hit-testable, visually invisible) and alpha=0
//!   cutouts over non-fullscreen interactive WorkerW widgets.
//! - Static wallpaper mode: identical compositing over WALL HBITMAP via dirty-rect BitBlt.
//! - Per-item cached Gaussian-shadowed labels (SPI_GETICONTITLELOGFONT) keep hover/marquee < 1 ms (144Hz+).
#![allow(unsafe_op_in_unsafe_fn)]
use std::{cell::{Cell, RefCell}, collections::HashMap, mem::size_of, path::PathBuf, ptr, rc::Rc};
use windows_sys::Win32::{Foundation::*, Graphics::{Gdi::*, GdiPlus::*}, UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};
use crate::{desk_icons::{PX_PARGB, argb}};
#[cfg(test)]
use crate::{put, w};
const WM_MOUSELEAVE: u32 = 0x02A3;

struct Surface { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u32, w: i32, h: i32, ready: bool }
impl Default for Surface {
    fn default() -> Self { Self { dc: ptr::null_mut(), bmp: ptr::null_mut(), old: ptr::null_mut(), bits: ptr::null_mut(), w: 0, h: 0, ready: false } }
}
impl Drop for Surface { fn drop(&mut self) { unsafe { self.clear(); } } }
impl Surface {
    unsafe fn ensure(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 { return false; }
        if !self.bmp.is_null() && self.w == w && self.h == h { return true; }
        self.clear();
        let scr = GetDC(ptr::null_mut());
        let dc = CreateCompatibleDC(scr);
        ReleaseDC(ptr::null_mut(), scr);
        if dc.is_null() { return false; }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits: *mut std::ffi::c_void = ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() { DeleteDC(dc); return false; }
        self.old = SelectObject(dc, bmp as HGDIOBJ);
        (self.dc, self.bmp, self.bits, self.w, self.h, self.ready) = (dc, bmp, bits as *mut u32, w, h, false);
        true
    }
    unsafe fn clear(&mut self) {
        if !self.dc.is_null() {
            if !self.old.is_null() { SelectObject(self.dc, self.old); }
            if !self.bmp.is_null() { DeleteObject(self.bmp as HGDIOBJ); }
            DeleteDC(self.dc);
        }
        (self.dc, self.bmp, self.old, self.bits, self.w, self.h, self.ready) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), 0, 0, false);
    }
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct LabelKey { text: String, max_w: i32, px10: i32, lines: u8 }
struct CachedLabel { gp: *mut GpBitmap, w: i32, h: i32, text_h: i32, pad: i32, used: u64, _buf: Box<[u32]> }
impl Drop for CachedLabel { fn drop(&mut self) { if !self.gp.is_null() { unsafe { GdipDisposeImage(self.gp as *mut GpImage); } } } }

#[derive(Clone)]
struct ItemLayout { idx: usize, name: String, sys_idx: i32, link: bool, thumb_path: Option<PathBuf>, cx: i32, iy: i32, lbl_top: i32, max_lbl_w: i32, tile: RECT, sel: bool, drop_lit: bool, clip: u8 }

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DragGhostIcon {
    pub sys_idx: i32,
    pub link: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DragGhost {
    pub icons: Vec<DragGhostIcon>,
    pub insert: Option<[i32; 4]>,
}

#[derive(Default)]
struct DeskState {
    cutouts: Vec<RECT>,
    hot: isize,
    marquee: Option<(POINT, POINT)>,
    marquee_base: Vec<usize>,
    drag_ghost: Option<DragGhost>,
    pending: bool,
    /// Shared with the snapshot a render takes, so a hover or marquee frame does not copy every name and path.
    items: Rc<Vec<ItemLayout>>,
    icon_px: i32,
    font_px: f32,
    cw: i32,
    ch: i32,
}
impl DeskState {
    /// The items for editing: copied only while a render still holds its snapshot of them.
    fn items_mut(&mut self) -> &mut Vec<ItemLayout> { Rc::make_mut(&mut self.items) }
}

thread_local! {
    static ATTACHED: Cell<bool> = const { Cell::new(false) };
    static LIVE_MODE: Cell<bool> = const { Cell::new(false) };
    static RENDERING: Cell<bool> = const { Cell::new(false) };
    static RERENDER: Cell<bool> = const { Cell::new(false) };
    static SURFACE_DIRTY: Cell<bool> = const { Cell::new(false) };
    static SUPPRESS_POST: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<DeskState> = RefCell::new(DeskState { hot: -1, ..Default::default() });
    static SURFACE: RefCell<Surface> = RefCell::new(Surface::default());
    static LABELS: RefCell<HashMap<LabelKey, CachedLabel>> = RefCell::new(HashMap::new());
    static LABEL_TICK: Cell<u64> = const { Cell::new(0) };
    static SYS_FONT: RefCell<Option<(String, i32, LOGFONTW)>> = const { RefCell::new(None) };
}

// ---------- Geometry & Gaussian Shadow Helpers ----------

pub fn norm_rect(a: POINT, b: POINT) -> RECT { RECT { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) } }
pub fn rects_intersect(a: RECT, b: RECT) -> bool { a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top }
pub fn covers_monitor(c: RECT, m: RECT) -> bool { c.left <= m.left && c.top <= m.top && c.right >= m.right && c.bottom >= m.bottom }
#[inline] fn rect_empty(r: RECT) -> bool { r.right <= r.left || r.bottom <= r.top }
fn rect_inflate(r: RECT, d: i32) -> RECT { if rect_empty(r) { r } else { RECT { left: r.left - d, top: r.top - d, right: r.right + d, bottom: r.bottom + d } } }
fn rect_clamp(r: RECT, cw: i32, ch: i32) -> RECT { RECT { left: r.left.clamp(0, cw), top: r.top.clamp(0, ch), right: r.right.clamp(0, cw), bottom: r.bottom.clamp(0, ch) } }
fn rect_union(a: RECT, b: RECT) -> RECT {
    if rect_empty(a) { b } else if rect_empty(b) { a } else { RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) } }
}

fn label_lines(selected: bool) -> u8 { if selected { u8::MAX } else { 2 } }
/// Square-proportioned Win11 tile rect hugging the icon and actual wrapped label height.
pub fn compute_tile_rect(cx: i32, iy: i32, icon_px: i32, cell_w: i32, text_h: i32, pad_top: i32, gap: i32, pad_bot: i32, cw: i32, ch: i32) -> (RECT, i32, i32) {
    let max_w = (icon_px + (icon_px * 11) / 10).max(icon_px + 34);
    let min_w = icon_px + 26;
    let tile_w = (cell_w - 10).min(max_w).max(min_w).min(cell_w.max(min_w));
    let half_w = tile_w / 2;
    let lbl_top = iy + icon_px + gap;
    let tile_top = (iy - pad_top).max(1);
    // Bound the measured label by the desktop, not the original two-line grid cell.
    let max_bot = ch - 1;
    let r = RECT { left: (cx - half_w).max(1), top: tile_top, right: (cx + half_w).min(cw - 1), bottom: (lbl_top + text_h + pad_bot).min(max_bot) };
    (r, tile_w, lbl_top)
}

/// One separable 5x5 Gaussian blur (`[1, 4, 6, 4, 1] / 16` horizontally, then vertically): a soft halo
/// that reaches 2 px around the glyphs, without swallowing thin strokes.
pub fn blur_alpha_5x5(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    if w == 0 || h == 0 || src.len() < w * h { return vec![]; }
    let (mut cur, mut tmp) = (src[..w * h].to_vec(), vec![0u8; w * h]);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let s = cur[row + x.saturating_sub(2)] as u32 + cur[row + x.saturating_sub(1)] as u32 * 4
                + cur[row + x] as u32 * 6 + cur[row + (x + 1).min(w - 1)] as u32 * 4 + cur[row + (x + 2).min(w - 1)] as u32;
            tmp[row + x] = ((s + 8) >> 4) as u8;
        }
    }
    for y in 0..h {
        let (y0, y1, y2, y3, y4) = (y.saturating_sub(2) * w, y.saturating_sub(1) * w, y * w, (y + 1).min(h - 1) * w, (y + 2).min(h - 1) * w);
        for x in 0..w {
            let s = tmp[y0 + x] as u32 + tmp[y1 + x] as u32 * 4 + tmp[y2 + x] as u32 * 6 + tmp[y3 + x] as u32 * 4 + tmp[y4 + x] as u32;
            cur[y2 + x] = ((s + 8) >> 4) as u8;
        }
    }
    cur
}

/// Composites crisp white glyph alpha over a soft black drop shadow into premultiplied PARGB: the glyphs blurred and moved
/// `dx`, `dy` pixels down and right, like Explorer's desktop labels. The shadow is kept close and light: a wider or heavier
/// halo around thin white strokes reads as a smudge and makes the text look blurry.
pub fn composite_white_over_shadow(text_alpha: &[u8], w: usize, h: usize, dx: usize, dy: usize) -> Vec<u32> {
    let blur = blur_alpha_5x5(text_alpha, w, h);
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let ta = text_alpha[row + x] as u32;
            let ba = if y >= dy && x >= dx { blur[(y - dy) * w + x - dx] as u32 } else { 0 };
            let sa = ((ba * 384) >> 8).min(160); // about 1.5x: visible shadow, without darkening the edge of the glyph
            let out_a = ta + ((sa * (255 - ta) + 127) / 255);
            out[row + x] = (out_a << 24) | (ta << 16) | (ta << 8) | ta;
        }
    }
    out
}

/// Composites crisp white glyph alpha into premultiplied PARGB with no drop shadow.
pub fn composite_white_no_shadow(text_alpha: &[u8], w: usize, h: usize) -> Vec<u32> {
    if w == 0 || h == 0 || text_alpha.len() < w * h { return vec![]; }
    text_alpha[..w * h].iter().map(|&a| {
        let a = a as u32;
        (a << 24) | (a << 16) | (a << 8) | a
    }).collect()
}

/// Composites desktop icon label glyphs into premultiplied PARGB, with or without a drop shadow.
pub fn composite_label(text_alpha: &[u8], w: usize, h: usize, shadow: bool) -> Vec<u32> {
    if shadow {
        composite_white_over_shadow(text_alpha, w, h, 1, 1)
    } else {
        composite_white_no_shadow(text_alpha, w, h)
    }
}


mod edit_box;
mod font;
mod input;
mod label;
mod rename;
mod render;
pub use label::{clear_label_cache, set_live, invalidate_wallpaper, request_render, set_drag_ghost, attach};
pub(crate) use font::{label_font_px, label_max_width, wrap_label};
pub(crate) use rename::{begin_rename, reset_blink};
#[cfg(test)]
use font::font_family_candidates;
#[cfg(test)]
use input::{SuppressPostGuard, desk_list_sub, native_hit, tile_click_selection};
#[cfg(test)]
use label::{drag_ghost_bounds, mark_surface_dirty, surface_extent, surface_is_ready};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_wrap_breaks_cjk_and_words_and_ellipsizes() {
        let measure = |s: &str| s.chars().count() as i32 * 10;
        // CJK breaks between characters
        assert_eq!(wrap_label("临时文件", 20, 2, &measure), vec!["临时".to_string(), "文件".to_string()]);
        // a word wider than the line is cut at a character and ellipsized on the last line
        let lines = wrap_label("Unity 2019.4.40f1c", 50, 2, &measure);
        assert_eq!(lines[0], "Unity");
        assert!(lines[1].ends_with('\u{2026}') && measure(&lines[1]) <= 50, "{lines:?}");
        // text that fits keeps no ellipsis
        assert_eq!(wrap_label("KuroCat", 100, 2, &measure), vec!["KuroCat".to_string()]);
        // CJK + Latin without spaces: the CJK part can break before the Latin word
        let lines = wrap_label("嘉立创EDA(专业版)", 30, 2, &measure);
        assert_eq!(lines[0], "嘉立创");
        assert!(lines[1].ends_with('\u{2026}') && measure(&lines[1]) <= 30, "{lines:?}");
    }

    #[test]
    fn label_wrap_keeps_the_prefix_of_mixed_chinese_names() {
        let measure = |s: &str| s.chars().count() as i32 * 10;
        assert_eq!(wrap_label("ABCDEF\u{4e2d}\u{6587}", 50, 2, &measure), ["ABCDE", "F\u{4e2d}\u{6587}"]);
        assert_eq!(wrap_label("ABCDEF\u{4e2d}\u{6587}\u{ff09}", 50, 2, &measure), ["ABCDE", "F\u{4e2d}\u{6587}\u{ff09}"]);
        assert_eq!(wrap_label("ABCDEFGHIJK\u{6280}\u{672f}\u{62a5}\u{544a}.txt", 50, 2, &measure), ["ABCDE", "FGHI\u{2026}"]);
        assert_eq!(wrap_label("ABCDE\u{20000}\u{6587}", 50, 2, &measure), ["ABCDE", "\u{20000}\u{6587}"]);
    }

    #[test]
    fn marquee_rect_normalizes_and_intersects() {
        let r = norm_rect(POINT { x: 200, y: 150 }, POINT { x: 50, y: 40 });
        assert_eq!((r.left, r.top, r.right, r.bottom), (50, 40, 200, 150));
        assert!(rects_intersect(r, RECT { left: 10, top: 10, right: 60, bottom: 50 }));
        assert!(!rects_intersect(r, RECT { left: 200, top: 150, right: 260, bottom: 210 }));
    }

    #[test]
    fn drag_ghost_bounds_cover_every_preview_icon() {
        let ghost = DragGhost { icons: vec![
            DragGhostIcon { sys_idx: 1, link: false, x: 100, y: 100 },
            DragGhostIcon { sys_idx: 2, link: false, x: 300, y: 50 },
        ], insert: None };
        let r = drag_ghost_bounds(&ghost, 48).unwrap();
        assert!(r.left <= 98 && r.top <= 48);
        assert!(r.right >= 350 && r.bottom >= 150);
        assert!(drag_ghost_bounds(&DragGhost { icons: vec![], insert: None }, 48).is_none());
        let b = drag_ghost_bounds(&DragGhost { icons: vec![], insert: Some([1, 2, 30, 8]) }, 48).unwrap();
        assert!(b.left <= 1 && b.top <= 2 && b.right >= 30 && b.bottom >= 8);
    }

    #[test]
    fn monitor_coverage_distinguishes_wallpaper_from_widgets() {
        let mon = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        assert!(covers_monitor(RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, mon));
        assert!(!covers_monitor(RECT { left: 1400, top: 40, right: 1880, bottom: 300 }, mon));
    }

    #[test]
    fn gaussian_shadow_preserves_premultiplied_alpha_invariant() {
        let mut mask = vec![0u8; 16 * 16];
        for y in 6..10 { for x in 6..10 { mask[y * 16 + x] = 255; } }
        let out = composite_white_over_shadow(&mask, 16, 16, 1, 1);
        for &p in &out {
            let (a, r, g, b) = ((p >> 24) & 0xFF, (p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            assert!(r <= a && g <= a && b <= a);
        }
        assert_eq!(out[7 * 16 + 7], 0xFFFF_FFFF);
        let below = out[11 * 16 + 7];
        assert!((below >> 24) > 0 && (below & 0x00FF_FFFF) == 0);
    }

    #[test]
    fn thin_strokes_get_a_soft_shadow_down_right() {
        // a 1 px vertical stroke: visibly darker beside it on the right, lighter on the left, never a hard outline
        let mut mask = vec![0u8; 16 * 16];
        for y in 3..13 { mask[y * 16 + 8] = 255; }
        let out = composite_white_over_shadow(&mask, 16, 16, 1, 1);
        let (right, left) = (out[8 * 16 + 9] >> 24, out[8 * 16 + 7] >> 24);
        assert!((60..=200).contains(&right), "right alpha {right}");
        assert!(left < right, "left {left} right {right}");
        assert_eq!(out[8 * 16 + 9] & 0x00FF_FFFF, 0);
    }

    #[test]
    fn composite_label_omits_shadow_halo_when_disabled_and_draws_shadow_when_enabled() {
        let mut mask = vec![0u8; 16 * 16];
        for y in 5..11 { mask[y * 16 + 8] = 255; }
        mask[7 * 16 + 7] = 128; // anti-aliased edge pixel

        let plain = composite_label(&mask, 16, 16, false);
        assert_eq!(plain.len(), 16 * 16);
        for (i, &p) in plain.iter().enumerate() {
            let a = mask[i] as u32;
            let expected = (a << 24) | (a << 16) | (a << 8) | a;
            assert_eq!(p, expected, "pixel {i} must be crisp premultiplied white with zero halo");
        }
        // Neighbors including (x+1, y+1) where text_alpha == 0 must stay completely transparent.
        assert_eq!(plain[6 * 16 + 9], 0);
        assert_eq!(plain[11 * 16 + 9], 0);

        let shadowed = composite_label(&mask, 16, 16, true);
        let down_right = shadowed[6 * 16 + 9];
        assert!((down_right >> 24) > 0, "shadow enabled should darken down-right neighbor");
        assert_eq!(down_right & 0x00FF_FFFF, 0, "shadow pixels must be black (RGB == 0)");
    }

    #[test]
    fn rect_union_and_clip_handle_empty_and_bounds() {
        let e = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let (a, b) = (RECT { left: 10, top: 20, right: 50, bottom: 60 }, RECT { left: -5, top: 40, right: 120, bottom: 90 });
        let u = rect_union(e, a);
        assert_eq!((u.left, u.top, u.right, u.bottom), (10, 20, 50, 60));
        let u2 = rect_clamp(rect_union(a, b), 100, 80);
        assert_eq!((u2.left, u2.top, u2.right, u2.bottom), (0, 20, 100, 80));
    }

    #[test]
    fn selection_fits_the_whole_wrapped_label() {
        let measure = |s: &str| s.chars().count() as i32 * 10;
        let wrap = |sel| wrap_label("abcdefghijklmnopqrstuvwx", 50, label_lines(sel) as usize, &measure);
        assert_eq!(wrap(false).len(), 2);
        assert_eq!(wrap(true).concat(), "abcdefghijklmnopqrstuvwx");
        let h = 19 * wrap(true).len() as i32;
        let (tile, _, top) = compute_tile_rect(70, 10, 50, 138, h, 6, 5, 6, 1920, 1080);
        assert_eq!(tile.bottom, top + h + 6);
    }
    #[test]
    fn tile_geometry_hugs_single_vs_double_line_labels() {
        let (r1, w1, _) = compute_tile_rect(70, 10, 50, 138, 19, 6, 5, 6, 1920, 1080);
        let (r2, w2, _) = compute_tile_rect(70, 10, 50, 138, 38, 6, 5, 6, 1920, 1080);
        assert_eq!(w1, w2);
        assert!((90..=110).contains(&w1));
        assert!((r1.bottom - r1.top) < (r2.bottom - r2.top));
    }

    #[test]
    fn render_snapshot_shares_items_until_they_are_edited() {
        let item = |idx: usize| ItemLayout {
            idx, name: format!("Item {idx}"), sys_idx: 0, link: false, thumb_path: Some(PathBuf::from(format!(r"C:\Users\Public\Desktop\Item {idx}.png"))),
            cx: 0, iy: 0, lbl_top: 0, max_lbl_w: 0, tile: RECT { left: 0, top: 0, right: 10, bottom: 10 }, sel: false, drop_lit: false, clip: 0,
        };
        let mut s = DeskState { items: Rc::new(vec![item(0), item(1)]), ..Default::default() };
        // a render snapshot is the same list, not a copy of every name and path
        let snap = Rc::clone(&s.items);
        assert!(Rc::ptr_eq(&snap, &s.items));
        // an edit while the snapshot is alive leaves the snapshot as it was
        s.items_mut()[1].sel = true;
        assert!(!snap[1].sel && s.items[1].sel);
        assert!(!Rc::ptr_eq(&snap, &s.items));
        // with no snapshot alive the edit is made in place
        drop(snap);
        let before = Rc::as_ptr(&s.items);
        s.items_mut()[0].sel = true;
        assert_eq!(Rc::as_ptr(&s.items), before);
        assert!(s.items[0].sel && s.items[1].sel);
    }

    #[test]
    fn surface_clear_and_drop_do_not_recurse() {
        let mut s = Surface::default();
        unsafe { s.clear(); }
        drop(s);
    }

    #[test]
    fn font_family_candidates_strips_subfamily_suffixes() {
        assert_eq!(font_family_candidates("Segoe UI Variable Text"), vec!["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"]);
        assert_eq!(font_family_candidates("Roboto Medium"), vec!["Roboto Medium", "Roboto"]);
        assert_eq!(font_family_candidates("Pacifico"), vec!["Pacifico"]);
    }

    #[test]
    fn surface_dirty_and_ready_checks_do_not_panic_while_borrowed() {
        SURFACE_DIRTY.set(false);
        SURFACE.with(|cell| {
            let mut guard = cell.borrow_mut();
            guard.ready = true;
            assert!(!surface_is_ready(), "borrowed surface reports not ready instead of panicking");
            mark_surface_dirty();
            assert!(SURFACE_DIRTY.get());
        });
        assert!(!surface_is_ready());
        SURFACE_DIRTY.set(false);
        SURFACE.with_borrow_mut(|s| s.ready = false);
    }

    #[test]
    fn desktop_subclass_strips_scrollbars_and_live_extent_uses_window_rect() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        unsafe {
            let inst = GetModuleHandleW(ptr::null());
            let parent = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 320, 200, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!parent.is_null());
            // A bordered child has GetClientRect < GetWindowRect: live surface_extent must still return the full window rect.
            let bordered = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_CHILD | WS_BORDER, 0, 0, 320, 200, parent, ptr::null_mut(), inst, ptr::null());
            assert!(!bordered.is_null());
            let (lw, lh) = surface_extent(bordered, true);
            let (sw, sh) = surface_extent(bordered, false);
            assert_eq!((lw, lh), (320, 200));
            assert!(sw < lw && sh < lh);

            // Desktop subclass suppresses WS_HSCROLL/WS_VSCROLL and keeps client rect equal to window rect.
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_HSCROLL | WS_VSCROLL, 0, 0, 320, 200, parent, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            SetWindowSubclass(list, Some(desk_list_sub), 2, 0);
            SetWindowLongPtrW(list, GWL_STYLE, GetWindowLongPtrW(list, GWL_STYLE) | (WS_HSCROLL | WS_VSCROLL) as isize);
            SetWindowPos(list, ptr::null_mut(), 0, 0, 320, 200, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            let style = GetWindowLongPtrW(list, GWL_STYLE) as u32;
            assert_eq!(style & (WS_HSCROLL | WS_VSCROLL), 0);
            assert_eq!(surface_extent(list, false), (320, 200));
            assert_eq!(surface_extent(list, true), (320, 200));
            RemoveWindowSubclass(list, Some(desk_list_sub), 2);
            DestroyWindow(parent);
        }
    }

    #[test]
    fn tile_click_selection_handles_plain_ctrl_shift_and_multisel() {
        // Plain click on unselected icon selects only that icon and sets anchor mark.
        assert_eq!(tile_click_selection(&[], None, 2, false, false), (vec![2], Some(2), false));
        assert_eq!(tile_click_selection(&[0, 1], Some(0), 2, false, false), (vec![2], Some(2), false));
        // Plain click on already-selected single icon keeps it selected with no collapse needed.
        assert_eq!(tile_click_selection(&[2], Some(2), 2, false, false), (vec![2], None, false));
        // Plain click on an item inside a multi-selection preserves the group for dragging,
        // and asks the caller to collapse to the clicked item if DragDetect returns false.
        assert_eq!(tile_click_selection(&[1, 2, 4], Some(1), 2, false, false), (vec![1, 2, 4], None, true));
        // Ctrl toggles membership.
        assert_eq!(tile_click_selection(&[1], Some(1), 3, true, false), (vec![1, 3], Some(3), false));
        assert_eq!(tile_click_selection(&[1, 3], Some(1), 3, true, false), (vec![1], Some(3), false));
        // Shift selects inclusive range from anchor; Ctrl+Shift unions with existing selection.
        assert_eq!(tile_click_selection(&[1], Some(1), 4, false, true), (vec![1, 2, 3, 4], None, false));
        assert_eq!(tile_click_selection(&[0], Some(2), 4, true, true), (vec![0, 2, 3, 4], None, false));
    }

    #[test]
    fn tile_edge_double_click_with_mousemove_activates_without_spurious_drag() {
        for moved in [false, true] { check_tile_edge_double_click(moved); }
    }

    fn check_tile_edge_double_click(moved: bool) {
        use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering::Relaxed};
        static BEGINS: AtomicUsize = AtomicUsize::new(0);
        static ACTIVATED: AtomicI32 = AtomicI32::new(-1);

        struct TestCleanup {
            inst: HINSTANCE,
            cls: Vec<u16>,
            registered: bool,
            host: HWND,
            lv: HWND,
            il: HIMAGELIST,
            subclassed: bool,
            _suppress: Option<SuppressPostGuard>,
        }
        impl Drop for TestCleanup {
            fn drop(&mut self) {
                unsafe {
                    if self.subclassed && !self.lv.is_null() {
                        RemoveWindowSubclass(self.lv, Some(desk_list_sub), 2);
                    }
                    STATE.with_borrow_mut(|s| s.items_mut().clear());
                    self._suppress = None;
                    if !self.host.is_null() { DestroyWindow(self.host); }
                    if self.il != 0 { ImageList_Destroy(self.il); }
                    if self.registered { UnregisterClassW(self.cls.as_ptr(), self.inst); }
                }
            }
        }

        unsafe extern "system" fn host_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if m == WM_NOTIFY {
                let nm = &*(lp as *const NMHDR);
                if nm.code == LVN_BEGINDRAG { BEGINS.fetch_add(1, Relaxed); }
                if nm.code == LVN_ITEMACTIVATE {
                    ACTIVATED.store((*(lp as *const NMITEMACTIVATE)).iItem, Relaxed);
                }
            }
            DefWindowProcW(h, m, wp, lp)
        }

        unsafe {
            BEGINS.store(0, Relaxed);
            ACTIVATED.store(-1, Relaxed);
            let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES };
            InitCommonControlsEx(&icc);
            let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let cls = w("RxDeskAlphaDblClkTest");
            let registered = RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(host_proc), hInstance: inst, lpszClassName: cls.as_ptr(), ..std::mem::zeroed() }) != 0;
            let mut guard = TestCleanup {
                inst, cls, registered,
                host: ptr::null_mut(), lv: ptr::null_mut(), il: 0,
                subclassed: false, _suppress: None,
            };

            guard.host = CreateWindowExW(WS_EX_TOOLWINDOW, guard.cls.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 240, 240, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!guard.host.is_null());
            guard.lv = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON | LVS_EDITLABELS | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS, 0, 0, 240, 240, guard.host, ptr::null_mut(), inst, ptr::null());
            assert!(!guard.lv.is_null());
            guard.il = ImageList_Create(48, 48, ILC_COLOR32 | ILC_MASK, 4, 4);
            put(guard.lv, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, guard.il as isize);
            put(guard.lv, LVM_SETICONSPACING, 0, (85 << 16) | 76);
            let mut label = w("App");
            let mut it: LVITEMW = std::mem::zeroed();
            it.mask = LVIF_TEXT | LVIF_IMAGE;
            it.iItem = 0;
            it.pszText = label.as_mut_ptr();
            it.iImage = 0;
            put(guard.lv, LVM_INSERTITEMW, 0, &it as *const _ as isize);
            // A different native icon position makes the old fixed edge hit the item on some layouts.
            if moved { assert_ne!(put(guard.lv, LVM_SETITEMPOSITION, 0, 40 << 16), 0); }

            let mut ri = RECT { left: LVIR_ICON as i32, ..std::mem::zeroed() };
            assert_ne!(SendMessageW(guard.lv, LVM_GETITEMRECT, 0, &mut ri as *mut _ as isize), 0);
            let cx = (ri.left + ri.right) / 2;
            let iy = (ri.top + ri.bottom - 48) / 2;
            // Keep the same synthetic tile size relative to the measured native icon. Choose a real
            // native-miss point on its perimeter, far enough from the icon center to catch a false drag.
            let tile = RECT { left: (cx - 37).max(0), top: (iy - 6).max(0), right: (cx + 37).min(240), bottom: (iy + 74).min(240) };
            let edge = (tile.top..tile.bottom).flat_map(|y| [POINT { x: tile.left, y }, POINT { x: tile.right - 1, y }])
                .chain((tile.left..tile.right).flat_map(|x| [POINT { x, y: tile.top }, POINT { x, y: tile.bottom - 1 }]))
                .filter(|&pt| native_hit(guard.lv, pt) < 0)
                .max_by_key(|pt| (pt.x - cx).abs().max((pt.y - iy - 24).abs()))
                .expect("expected a tile edge outside native LVM_HITTEST");
            assert!((edge.x - cx).abs() > GetSystemMetrics(SM_CXDRAG) || (edge.y - iy - 24).abs() > GetSystemMetrics(SM_CYDRAG));

            // Align the unshown host with the current cursor, not the other way around. Posted
            // WM_MOUSEMOVE stamps msg.pt = GetCursorPos(), so real DragDetect sees zero delta.
            let mut cur = POINT { x: 0, y: 0 };
            assert_ne!(GetCursorPos(&mut cur), 0);
            let mut screen = edge;
            assert_ne!(ClientToScreen(guard.lv, &mut screen), 0);
            let mut hr: RECT = std::mem::zeroed();
            assert_ne!(GetWindowRect(guard.host, &mut hr), 0);
            assert_ne!(SetWindowPos(guard.host, ptr::null_mut(), hr.left + cur.x - screen.x, hr.top + cur.y - screen.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE), 0);
            let mut aligned = edge;
            assert_ne!(ClientToScreen(guard.lv, &mut aligned), 0);
            assert_eq!((aligned.x, aligned.y), (cur.x, cur.y));

            // Populate cached Win11 tile covering `edge`, attach subclass, and suppress render posts.
            STATE.with_borrow_mut(|s| {
                s.icon_px = 48;
                s.items = Rc::new(vec![ItemLayout {
                    idx: 0, name: "App".into(), sys_idx: 0, link: false, thumb_path: None, cx, iy, lbl_top: iy + 53, max_lbl_w: 68,
                    tile, sel: false, drop_lit: false, clip: 0,
                }]);
            });
            guard._suppress = Some(SuppressPostGuard::new());
            guard.subclassed = SetWindowSubclass(guard.lv, Some(desk_list_sub), 2, 0) != 0;
            assert!(guard.subclassed);

            let edge_lp = (((edge.y as u16) as isize) << 16) | (edge.x as u16) as isize;
            PostMessageW(guard.lv, WM_LBUTTONDOWN, 1, edge_lp);
            PostMessageW(guard.lv, WM_MOUSEMOVE, 1, edge_lp);
            PostMessageW(guard.lv, WM_LBUTTONUP, 0, edge_lp);
            PostMessageW(guard.lv, WM_LBUTTONDBLCLK, 1, edge_lp);
            PostMessageW(guard.lv, WM_LBUTTONUP, 0, edge_lp);

            let mut msg: MSG = std::mem::zeroed();
            for _ in 0..100 {
                if PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) == 0 { break; }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            drop(guard);

            // DragDetect watches the real mouse: if someone moved it meanwhile, a drag is correct and proves nothing.
            let mut now = POINT { x: 0, y: 0 };
            GetCursorPos(&mut now);
            if (now.x, now.y) != (cur.x, cur.y) {
                eprintln!("skipped: the mouse moved during the test");
                return;
            }

            assert_eq!(BEGINS.load(Relaxed), 0, "tile-edge click + mousemove must not false-trigger LVN_BEGINDRAG");
            assert_eq!(ACTIVATED.load(Relaxed), 0, "first double-click on tile edge must activate item 0");
        }
    }
}
