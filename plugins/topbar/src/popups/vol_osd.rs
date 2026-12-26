//! Tooltip fonts and volume/brightness OSD pill layout and painting.

use super::*;

/// Extended styles for the unowned `TIPWND` popup window (topmost, non-activating, hidden from Alt+Tab).
pub(crate) const TIP_EX_STYLE: u32 = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
/// `SetWindowPos` flags for raising the OSD pill above borderless fullscreen windows without taking focus.
pub(super) const OSD_SWP_FLAGS: u32 = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;
/// Logical size of the bottom-center volume/brightness OSD pill.
pub(super) const OSD_W: i32 = 232;
pub(super) const OSD_H: i32 = 52;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OsdKind {
    Volume,
    Brightness(i32),
}

#[derive(Clone, Copy)]
pub(super) struct OsdLayout {
    pub(super) icon: RECT,
    pub(super) track: RECT,
    pub(super) track_h: i32,
    pub(super) label: RECT,
}

pub(super) fn tip_ex_style_for_osd(ex: u32, osd: bool) -> u32 {
    if osd { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT }
}

pub(super) unsafe fn set_tip_transparent(tw: HWND, on: bool) {
    let ex = GetWindowLongW(tw, GWL_EXSTYLE) as u32;
    let next = tip_ex_style_for_osd(ex, on);
    if next != ex {
        SetWindowLongW(tw, GWL_EXSTYLE, next as i32);
    }
}

pub(super) unsafe fn tip_font() -> HFONT {
    hint_font(sc(12))
}

pub(super) unsafe fn hint_font(height: i32) -> HFONT {
    CreateFontW(-height, 0, 0, 0, if mac() { 500 } else { 400 }, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr())
}

pub(crate) fn request_vol_osd() {
    VOL_OSD_PENDING.store(true, Relaxed);
}

/// Speaker glyph for the volume OSD pill.
pub(super) fn vol_osd_glyph(vol: i32, muted: bool) -> &'static str {
    if muted || vol <= 0 {
        "\u{E74F}"
    } else if vol < 34 {
        "\u{E993}"
    } else if vol < 67 {
        "\u{E994}"
    } else {
        "\u{E995}"
    }
}

/// Numeric readout shown in the OSD pill: `"0"` when muted, otherwise `level` clamped to `0..=100`.
pub(super) fn vol_osd_label(level: i32, muted: bool) -> String {
    let shown = if muted { 0 } else { level.clamp(0, 100) };
    shown.to_string()
}

/// Computes non-overlapping icon, slider track, and numeric label rectangles inside an OSD pill of size `w`×`h`.
pub(super) fn vol_osd_layout(w: i32, h: i32, scale: f32) -> OsdLayout {
    let s = |v: i32| (v as f32 * scale) as i32;
    let pad_l = s(14);
    let pad_r = s(16);
    let gap_l = s(10);
    let gap_r = s(8);
    let icon_w = s(28);
    let label_w = s(32);

    let icon = RECT { left: pad_l, top: 0, right: (pad_l + icon_w).min(w), bottom: h };
    let label_right = (w - pad_r).max(icon.right);
    let label_left = (label_right - label_w).max(icon.right);
    let label = RECT { left: label_left, top: 0, right: label_right, bottom: h };

    let mid = h / 2;
    let th = s(2).max(1);
    let track_h = 2 * th;
    let track_left = (icon.right + gap_l).min(label.left);
    let track_right = (label.left - gap_r).max(track_left);
    let track = RECT { left: track_left, top: mid - th, right: track_right, bottom: mid + th };

    OsdLayout { icon, track, track_h, label }
}

/// Filled track width in pixels: 0 when muted or at 0%, otherwise at least a full rounded cap (`track_h`).
pub(super) fn vol_osd_fill_width(track_w: i32, track_h: i32, vol: i32, muted: bool) -> i32 {
    if muted || vol <= 0 || track_w <= 0 {
        return 0;
    }
    let frac = vol.clamp(0, 100) as f32 / 100.0;
    let raw = (track_w as f32 * frac).round() as i32;
    let min_cap = track_h.max(1).min(track_w);
    raw.clamp(min_cap, track_w)
}

/// Bottom-center `(x, y)` for the volume OSD pill: `gap` above a visible bottom bar, or `bottom_margin` above the screen edge.
#[allow(clippy::too_many_arguments)]
pub(super) fn vol_osd_pos(
    screen_w: i32,
    screen_h: i32,
    osd_w: i32,
    osd_h: i32,
    at_bottom_bar: bool,
    bar_visible: bool,
    bar_top_y: i32,
    gap: i32,
    bottom_margin: i32,
) -> (i32, i32) {
    let x = ((screen_w - osd_w) / 2).max(0);
    let max_y = (screen_h - osd_h - gap).max(0);
    let y = if at_bottom_bar && bar_visible {
        (bar_top_y - osd_h - gap).clamp(gap.min(max_y), max_y)
    } else {
        (screen_h - osd_h - bottom_margin).max(0)
    };
    (x, y)
}

/// Positions and shows the bottom-center OSD pill for volume or brightness.
pub(super) unsafe fn show_osd_pill(tw: HWND, kind: OsdKind) {
    shot::forget_notice();
    thumb_drop();
    TIP_BTNS.set(Vec::new());
    liquid::forget(tw);
    TIP_OSD.set(Some(kind));
    set_tip_transparent(tw, true);
    let (w, h) = (sc(OSD_W), sc(OSD_H));
    if mac() {
        SetWindowRgn(tw, null_mut(), 1);
    } else {
        SetWindowRgn(tw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(16), rr(16)), 1);
    }
    mac_glass(tw);
    let bar = BAR.load(Relaxed) as HWND;
    let at_bottom_bar = !vert() && !at_top();
    let bar_visible = !FULLSCREEN.load(Relaxed)
        && !bar.is_null()
        && IsWindowVisible(bar) != 0
        && (!mac_dock() || BAR_P.get() > 0.0)
        && bar_off() < bar_h();
    let [left, top, right, bottom] = barmon::rect(); // the bar's monitor, not always the main one
    let (x, y) = vol_osd_pos(
        right - left,
        bottom - top,
        w,
        h,
        at_bottom_bar,
        bar_visible,
        bar_top() + bar_off() - top,
        sc(12),
        sc(48),
    );
    SetWindowPos(tw, HWND_TOPMOST, left + x, top + y, w, h, OSD_SWP_FLAGS);
    InvalidateRect(tw, null(), 0);
}

pub(crate) unsafe fn show_vol_osd(bar: HWND) -> bool {
    VOL_OSD_PENDING.store(false, Relaxed);
    let tw = TIPWND.get();
    if tw.is_null() || osd_blocked(osd_suppressed(), crate::island::alerting()) {
        return false;
    }
    KillTimer(bar, 2);
    show_osd_pill(tw, OsdKind::Volume);
    SetTimer(bar, 6, 1200, None);
    true
}

pub(crate) unsafe fn show_brightness_osd(bar: HWND, level: i32) -> bool {
    let tw = TIPWND.get();
    if tw.is_null() || osd_blocked(osd_suppressed(), crate::island::alerting()) {
        return false;
    }
    KillTimer(bar, 2);
    show_osd_pill(tw, OsdKind::Brightness(level.clamp(0, 100)));
    SetTimer(bar, 6, 1200, None);
    true
}

unsafe fn paint_vol_osd_content(dc: HDC, w: i32, h: i32, kind: OsdKind) {
    let (glyph, fg, level, muted) = match kind {
        OsdKind::Volume => {
            let (vol, muted) = VOL.get();
            let vol = vol.clamp(0, 100);
            (vol_osd_glyph(vol, muted), if muted { pal().dim } else { pal().text }, vol, muted)
        }
        OsdKind::Brightness(level) => ("\u{E706}", pal().text, level.clamp(0, 100), false),
    };
    let layout = vol_osd_layout(w, h, display_scale());
    SetBkMode(dc, TRANSPARENT as i32);

    let f_glyph = CreateFontW(
        -sc(18), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0,
        wide(winrust_common::style::icon_face()).as_ptr(),
    );
    let of = SelectObject(dc, f_glyph);
    text(dc, glyph, layout.icon, fg, DT_CENTER);
    SelectObject(dc, of);
    DeleteObject(f_glyph);

    let track_bg = mix(pal().bg, pal().text, if style().light() { 0.20 } else { 0.22 });
    fill(dc, layout.track, track_bg, layout.track_h);

    let fw = vol_osd_fill_width(layout.track.right - layout.track.left, layout.track_h, level, muted);
    if fw > 0 {
        fill(dc, RECT { right: layout.track.left + fw, ..layout.track }, pal().accent, layout.track_h);
    }

    let f_label = CreateFontW(
        -sc(13), 0, 0, 0, if mac() { 500 } else { 600 }, 0, 0, 0, 1, 0, 0, 5, 0,
        wide(ui_face()).as_ptr(),
    );
    let of = SelectObject(dc, f_label);
    let label = vol_osd_label(level, muted);
    text(dc, &label, layout.label, fg, DT_RIGHT);
    SelectObject(dc, of);
    DeleteObject(f_label);
}

pub(super) unsafe fn paint_vol_osd(hwnd: HWND, wdc: HDC, r: RECT, kind: OsdKind) {
    if r.right <= 0 || r.bottom <= 0 {
        return;
    }
    if mac() {
        let (bmp, bits) = mac::dib(wdc, r.right, r.bottom);
        let dc = CreateCompatibleDC(wdc);
        if dc.is_null() || bmp.is_null() || bits.is_null() {
            if !bmp.is_null() { DeleteObject(bmp); }
            if !dc.is_null() { DeleteDC(dc); }
            return;
        }
        let old = SelectObject(dc, bmp);
        let _frame = liquid::frame(dc, bits, r.right, r.bottom);
        liquid::base(hwnd, bits, r.right, r.bottom, sc(16), liquid::Mat::Panel, false);
        paint_vol_osd_content(dc, r.right, r.bottom, kind);
        drop(_frame);
        liquid::present(hwnd, dc, bits, r.right, r.bottom);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        return;
    }
    let bmp = CreateCompatibleBitmap(wdc, r.right, r.bottom);
    let dc = CreateCompatibleDC(wdc);
    if dc.is_null() || bmp.is_null() {
        if !bmp.is_null() { DeleteObject(bmp); }
        if !dc.is_null() { DeleteDC(dc); }
        return;
    }
    let old = SelectObject(dc, bmp);
    let border = if style().light() { mix(pal().bg, pal().dim, 0.28) } else { mix(pal().bg, pal().text, 0.14) };
    let rad = rr(16);
    fill(dc, r, border, rad);
    fill(dc, RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 }, pal().bg, (rad - 2).max(0));
    paint_vol_osd_content(dc, r.right, r.bottom, kind);
    BitBlt(wdc, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

#[cfg(test)]
mod tests {
    use super::{OSD_H, OSD_W, vol_osd_fill_width, vol_osd_label, vol_osd_layout};

    #[test]
    fn label_formats_clamps_and_handles_mute() {
        assert_eq!(vol_osd_label(0, false), "0");
        assert_eq!(vol_osd_label(1, false), "1");
        assert_eq!(vol_osd_label(50, false), "50");
        assert_eq!(vol_osd_label(100, false), "100");
        assert_eq!(vol_osd_label(50, true), "0");
        assert_eq!(vol_osd_label(100, true), "0");
        assert_eq!(vol_osd_label(-5, false), "0");
        assert_eq!(vol_osd_label(-1, true), "0");
        assert_eq!(vol_osd_label(140, false), "100");
    }

    #[test]
    fn layout_keeps_icon_track_and_label_separated_across_dpis() {
        for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0, 2.5] {
            let w = (OSD_W as f32 * scale) as i32;
            let h = (OSD_H as f32 * scale) as i32;
            let l = vol_osd_layout(w, h, scale);

            // All rectangles stay strictly inside pill bounds
            assert!(l.icon.left > 0 && l.icon.left < l.icon.right, "scale={scale}");
            assert!(l.icon.top == 0 && l.icon.bottom == h, "scale={scale}");
            assert!(l.track.left < l.track.right, "scale={scale}");
            assert!(l.track.top > 0 && l.track.bottom < h, "scale={scale}");
            assert_eq!(l.track.bottom - l.track.top, l.track_h, "scale={scale}");
            assert!(l.label.left < l.label.right && l.label.right < w, "scale={scale}");
            assert!(l.label.top == 0 && l.label.bottom == h, "scale={scale}");

            // Non-overlapping horizontal order with positive gaps between sections
            assert!(l.icon.right < l.track.left, "icon overlaps track at scale={scale}");
            assert!(l.track.right < l.label.left, "track overlaps label at scale={scale}");

            // Label box fits 3 digits ("100") and track stays comfortably wide
            assert!(l.label.right - l.label.left >= (30.0 * scale) as i32, "label too narrow at scale={scale}");
            assert!(l.track.right - l.track.left >= (110.0 * scale) as i32, "track too narrow at scale={scale}");

            // Full track fill never extends past the track into the label
            let full_w = vol_osd_fill_width(l.track.right - l.track.left, l.track_h, 100, false);
            assert_eq!(l.track.left + full_w, l.track.right, "scale={scale}");
            assert!(l.track.left + full_w < l.label.left, "scale={scale}");
        }
    }

    #[test]
    fn layout_stays_ordered_on_degenerate_narrow_width() {
        let l = vol_osd_layout(40, 52, 1.0);
        assert!(l.icon.left <= l.icon.right);
        assert!(l.icon.right <= l.track.left);
        assert!(l.track.left <= l.track.right);
        assert!(l.track.right <= l.label.left);
        assert!(l.label.left <= l.label.right);
        assert!(l.label.right <= 40);
    }

    #[test]
    fn osd_pill_centers_cleanly_at_default_size() {
        assert_eq!(super::vol_osd_pos(1920, 1080, OSD_W, OSD_H, true, true, 1032, 12, 48), (844, 968));
        assert_eq!(super::vol_osd_pos(1920, 1080, OSD_W, OSD_H, false, true, 0, 12, 48), (844, 980));
    }
}

