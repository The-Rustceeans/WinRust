// The macOS style: one slim bar of Liquid Glass (liquid.rs) as wide as what is on it. Left to right: Start, a search
// pill, the apps (a soft tile behind the one in front, a short line under each running one), the tray and status
// icons, and the time and date on one line. No rim, no shadow, nothing that moves under the pointer: hovering only
// lights a tile, so a frame is cheap. App icons are scaled smoothly from hi-res sources by GDI+.
use super::*;
use windows_sys::Win32::Graphics::GdiPlus::{
    ColorAdjustTypeDefault, ColorMatrix, ColorMatrixFlagsDefault, GdipAddPathArc, GdipClosePathFigure, GdipCreateBitmapFromScan0, GdipCreateImageAttributes, GdipCreatePath, GdipDeletePath, GdipDisposeImage,
    GdipDisposeImageAttributes, GdipDrawImageRectRect, GdipDrawLine, GdipFillPath, GdipSetImageAttributesColorMatrix, GdipSetInterpolationMode, GdipSetPixelOffsetMode, GdipSetSmoothingMode, GpBitmap, GpImage,
    GpImageAttributes, InterpolationModeHighQualityBicubic, PixelOffsetModeHighQuality,
};

mod anim;
mod corner;
mod draw;
mod icons;
mod labels;
mod shapes;
mod system;

pub(crate) use anim::{bounce, release_unused, tick, under};
pub(crate) use corner::{corner_hide, corner_place, covered, fit_app, floats};
#[cfg(test)]
pub(crate) use corner::corner_wanted;
pub(crate) use draw::paint;
pub(crate) use icons::{canvas, draw_icon, draw_icon_temp, draw_tray_icon, forget_icons, forget_tray_icons};
pub(crate) use labels::{app_name, clock_line, label, real_name};
pub(crate) use shapes::{field, fill_round, hair, wash};
pub(crate) use system::{dib, draw_avatar, power_with_update, radius, update_waits, user_name, welcome};

use anim::hop;
use labels::button_app;
use shapes::{argb, divider, magnifier, round_path, start_mark, windows_mark};

thread_local! {
    pub(super) static SEEN: RefCell<HashMap<isize, u64>> = RefCell::new(HashMap::new()); // when each dock icon first showed
}

/// 0..1 over 260 ms after an icon first appears on the dock: a new window's icon pops in instead of snapping into place.
/// With Windows' animation effects off it is there at its full size at once.
unsafe fn appear(key: isize) -> f32 {
    let now = now_ms();
    let t0 = SEEN.with_borrow_mut(|m| {
        if m.len() > 512 {
            m.clear(); // closed windows are never pruned one by one; a clear only replays the pop-in
        }
        *m.entry(key).or_insert(now)
    });
    if !winrust_common::motion::enabled() {
        return 1.0;
    }
    let t = now.saturating_sub(t0) as f32 / 260.0;
    if t >= 1.0 {
        return 1.0;
    }
    BUSY.set(true);
    ease(t)
}

fn size_step() -> i32 {
    [-4, 0, 6, -8][i18n::style::bar_size() as usize % 4]
}

/// The app icon and the dock's height in logical px: each has its own setting (Oxid settings, Dock); unset, the icon
/// size setting takes the icon from 30 to 38 px and the dock is 9 px more.
fn sizes() -> (f32, f32) {
    let g = i18n::style::glass_cfg();
    i18n::style::dock_sizes(g.icon, g.dock, (22 + size_step()) as f32 + 16.0 * i18n::style::icon_size() as f32 / 100.0)
}

/// The size of the side text and of the side symbols (1.0: 13 px and 16 px): they follow the dock's height.
pub(crate) fn side() -> (f32, f32) {
    i18n::style::dock_side(sizes().1)
}

/// One connected device's battery slot inside the dock's status pill.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct DevSlot {
    pub glyph: i32,
    pub glyph_w: i32,
    pub pct: i32,
}

pub(crate) const MAX_DEVS: usize = 4;

/// The dock's status group, px from its left edge: the language's slot, then one pill with the network symbol, the
/// volume, the laptop battery, and any connected Bluetooth/HID devices' batteries.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Status {
    pub lang: i32,      // the language slot's width
    pub pill: i32,      // where the pill starts
    pub wifi: (i32, i32), // the network symbol: its centre and its size (the symbol is 1.25 of it wide, as tall as it)
    pub vol: i32,       // the volume's ink: its left edge
    pub bat: (i32, i32, i32), // the battery: its left edge (-1: none), width and height
    pub pct: i32,       // the percentage's left edge
    pub cuts: (i32, i32), // where the volume's and the battery's parts of the pill start, for the pointer
    pub dev_cut: i32,   // where the connected devices' batteries start (i32::MAX when none)
    pub devs: [DevSlot; MAX_DEVS],
    pub dev_n: usize,
    pub w: i32,         // the whole group
}

/// `u`: px per unit (a symbol's box is 16 units); `vol_w`: the volume glyph's ink; `pct_w`: the percentage's text,
/// None without a battery.
#[cfg(test)]
pub(crate) fn status_layout(u: f32, vol_w: i32, pct_w: Option<i32>) -> Status {
    status_layout_devs(u, vol_w, pct_w, &[], [true; 2])
}

pub(crate) fn status_layout_devs(u: f32, vol_w: i32, pct_w: Option<i32>, dev_pct_ws: &[i32], [has_lang, has_net]: [bool; 2]) -> Status {
    let r = |v: f32| (v * u).round() as i32;
    let (pad, gap) = (r(9.0), r(9.0));
    let (lang, size) = (if has_lang { r(36.0) } else { 0 }, r(13.5)); // as tall as the volume glyph's ink
    let wifi_w = (size as f32 * 1.25).round() as i32;
    let pill = if has_lang { lang + r(2.0) } else { 0 };
    let x0 = pill + pad;
    let has_vol = vol_w > 0;
    let vol = x0 + if has_net { wifi_w + if has_vol { gap } else { 0 } } else { 0 };
    let mut st = Status { lang, pill, wifi: (x0 + wifi_w / 2, size), vol, bat: (-1, r(22.0), r(11.0)), cuts: (if has_net { x0 + wifi_w + gap / 2 } else { 0 }, i32::MAX), dev_cut: i32::MAX, ..Default::default() };
    let mut end = vol + vol_w;
    if let Some(pw) = pct_w {
        st.bat.0 = end + if has_net || has_vol { gap } else { 0 };
        st.cuts.1 = st.bat.0 - gap / 2;
        st.pct = st.bat.0 + st.bat.1 + r(2.5) + r(5.5); // after the battery's nub
        end = st.pct + pw;
    }
    let (dev_gw, dev_gap) = (r(16.0), r(3.5));
    for (i, &dw) in dev_pct_ws.iter().take(MAX_DEVS).enumerate() {
        let gx = end + if i > 0 || has_net || has_vol || pct_w.is_some() { gap } else { 0 };
        if i == 0 { st.dev_cut = gx - gap / 2; }
        let px = gx + dev_gw + dev_gap;
        st.devs[i] = DevSlot { glyph: gx, glyph_w: dev_gw, pct: px };
        st.dev_n = i + 1;
        end = px + dw;
    }
    st.w = if has_net || has_vol || pct_w.is_some() || st.dev_n > 0 { end + pad } else { pill };
    st
}

thread_local! {
    static STATUS: Cell<(u64, Status, [i32; 4])> = const { Cell::new((0, Status { lang: 0, pill: 0, wifi: (0, 0), vol: 0, bat: (0, 0, 0), pct: 0, cuts: (0, 0), dev_cut: i32::MAX, devs: [DevSlot { glyph: 0, glyph_w: 0, pct: 0 }; MAX_DEVS], dev_n: 0, w: 0 }, [0; 4])) };
}

/// The status group as it stands now, and the volume glyph's ink in its font: where it starts in the glyph's cell
/// (x, then y from the cell's top) and its size. Measured again only when the fonts, battery or devices change.
pub(crate) unsafe fn status() -> (Status, [i32; 4]) {
    let [_, f_small, f_glyph, _] = bar_fonts();
    let pct = BAT.get().0;
    let devs = crate::devbat::list();
    let u = side().1 * crate::SCALE.get();
    let shown = [Opt::NoLang, Opt::NoNet, Opt::NoSound].map(|o| crate::opt(o) == 0);
    let key = crate::FONTS.get()[0].1 ^ key_of((pct, u.to_bits(), &devs, shown)) | 1;
    let (k, st, ink) = STATUS.get();
    if k == key {
        return (st, ink);
    }
    use windows_sys::Win32::Graphics::Gdi::{GetGlyphOutlineW, GetTextMetricsW, FIXED, GGO_METRICS, GLYPHMETRICS, MAT2, TEXTMETRICW};
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, f_glyph);
    let (mut gm, mut tm): (GLYPHMETRICS, TEXTMETRICW) = (zeroed(), zeroed());
    let one = FIXED { fract: 0, value: 1 };
    let m = MAT2 { eM11: one, eM12: FIXED { fract: 0, value: 0 }, eM21: FIXED { fract: 0, value: 0 }, eM22: one };
    GetTextMetricsW(dc, &mut tm);
    let em = (16.0 * u).round() as i32;
    // the loudest glyph: the others are the same speaker with fewer waves, so they all start where it starts
    let ink = if GetGlyphOutlineW(dc, 0xE995, GGO_METRICS, &mut gm, 0, null_mut(), &m) != u32::MAX && gm.gmBlackBoxX > 0 {
        [gm.gmptGlyphOrigin.x, gm.gmBlackBoxX as i32, tm.tmAscent - gm.gmptGlyphOrigin.y, gm.gmBlackBoxY as i32]
    } else {
        [0, em, em / 8, em * 3 / 4]
    };
    let pw = (pct >= 0).then(|| text_size(dc, f_small, &format!("{pct}%")).0);
    let dev_ws: Vec<i32> = devs.iter().take(MAX_DEVS).map(|d| text_size(dc, f_small, &format!("{}%", d.pct)).0).collect();
    SelectObject(dc, old);
    DeleteDC(dc);
    let st = status_layout_devs(u, if shown[2] { ink[1] } else { 0 }, pw, &dev_ws, [shown[0], shown[1]]);
    STATUS.set((key, st, ink));
    (st, ink)
}

/// An app icon, px.
fn icon_rest() -> f32 {
    sizes().0 * crate::display_scale()
}

/// The bar's height: the icon and a little air, room for the line under a running app.
pub(crate) fn bar_height() -> i32 {
    (sizes().1 * crate::display_scale()).round() as i32
}

/// One app's cell.
pub(crate) fn cell() -> i32 {
    icon_rest().round() as i32 + sc(18)
}

/// The size app icons are loaded at.
pub(crate) fn icon_load_px() -> i32 {
    icon_rest().round() as i32 // drawn at this size: no scaling
}

/// Start's cell: none on another monitor's dock that leaves Start out.
pub(crate) fn start_w() -> i32 { if second::hides().start { 0 } else { cell() } }

/// The air a divider stands in.
pub(crate) fn divider_room() -> i32 {
    sc(29)
}

/// The air between the pieces of the right group (tray, status, clock).
pub(crate) fn group_gap() -> i32 {
    sc(10)
}

pub(crate) fn pad() -> i32 {
    sc(12)
}

/// A small button of the bar (search as an icon, Task View).
fn small() -> i32 {
    sc(40)
}

/// Search: its left edge and width (width 0 when it is switched off), and whether it is the pill (else an icon).
pub(crate) fn search() -> (i32, i32, bool) {
    let x = pad() + start_w();
    match i18n::style::glass_cfg().search {
        _ if second::hides().search => (x, 0, false),
        1 => (x + sc(8), sc(190), true),
        2 => (x, small(), false),
        _ => (x, 0, false),
    }
}

/// The Task View button: its left edge and width (0 when it is switched off). It follows search.
pub(crate) fn taskview() -> (i32, i32) {
    let (sx, sw, pill) = search();
    (sx + sw + if pill { sc(6) } else { 0 }, if i18n::style::glass_cfg().taskview { small() } else { 0 })
}

/// Where the first app's cell starts: after Start, search, Task View and a divider.
pub(crate) fn apps_x0() -> i32 {
    let (tx, tw) = taskview();
    if tx + tw == pad() { pad() } else { tx + tw + divider_room() } // nothing before the apps: no divider either
}

/// The middle of search or Task View, along the bar (for their labels).
pub(crate) fn lead_cx(h: i32) -> i32 {
    let (x, w) = if h == SEARCH { let s = search(); (s.0, s.1) } else { taskview() };
    x + w / 2
}

thread_local! {
    static NOTES: Cell<usize> = const { Cell::new(0) }; // notifications that wait, as last counted
}

/// The notification bell's width: wider when it shows a number (0 when it is switched off).
pub(crate) fn bell_w() -> i32 {
    if !i18n::style::glass_cfg().bell { 0 } else if NOTES.get() > 0 { sc(50) } else { sc(34) }
}

/// The bell's left edge: it stands left of the clock.
pub(crate) fn bell_x(l: &Layout) -> i32 {
    l.clock.0 - group_gap() - bell_w()
}

/// Where the apps end (`n`: buttons on the bar, Start included).
fn apps_end(n: i32) -> i32 {
    if n > 1 { apps_x0() + (n - 1) * cell() } else { apps_x0() - divider_room() }
}

/// The width the bar wants: everything on it, and no more.
unsafe fn target_w() -> i32 {
    fitted_w(crate::barmon::width())
}

/// The same on a monitor `room` px wide, for the buttons in effect.
pub(crate) unsafe fn fitted_w(room: i32) -> i32 {
    let (big, l) = (100_000, layout(100_000));
    let w = apps_end(primary_n() as i32) + divider_room() + (big - l.apps.0);
    w.min(room - sc(16))
}

pub(crate) unsafe fn width() -> i32 {
    target_w()
}

/// The bar takes its new width when what is on it changed (asked for after the frame, not inside it).
pub(crate) unsafe fn follow_width(hwnd: HWND) {
    let mut cr: RECT = zeroed();
    GetClientRect(hwnd, &mut cr);
    if cr.right != target_w() {
        SetTimer(hwnd, 41, 1, None);
    }
}

pub(crate) unsafe fn width_step(hwnd: HWND) {
    KillTimer(hwnd, 41);
    let (x, w) = bar_x_w();
    SetWindowPos(hwnd, null_mut(), x, bar_y(), w, bar_h(), SWP_NOZORDER | SWP_NOACTIVATE);
    InvalidateRect(hwnd, null(), 0);
    corner_place(hwnd);
}
