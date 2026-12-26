//! topbar flyouts: monitor/bar placement, sizing, and layout constants.

use super::*;

pub(super) const CAL_W: i32 = 330; // the calendar panel, which the month's layout is made for
pub(super) const CAL_H: i32 = 340; // the month
const MONTH_PCT: i32 = 115; // the island's month alone is a little larger than the bar's calendar

/// A length of the month, logical px: larger in the island's month alone, as it is in the bar's calendar otherwise.
pub(super) fn mz(v: i32) -> i32 {
    if CAL_MINI.get() { v * MONTH_PCT / 100 } else { v }
}

/// r() for the month's layout (made for CAL_W), zoomed by mz().
pub(super) fn rm(l: i32, t: i32, rr: i32, b: i32) -> RECT {
    r(mz(l), mz(t), mz(rr), mz(b))
}
pub(super) const REM_ROWS: usize = 3; // the reminders of the picked day that fit under the month
pub(super) const REM_H: i32 = 76 + 30 * REM_ROWS as i32 + 8; // the reminders: title, input, rows
pub(super) const NOTES_H: i32 = 40 + 56 * crate::notif::ROWS as i32 + 8; // the notifications below it (#126)

/// Wi-Fi panel rows in logical px: (top, bottom) per network (the connected one is a taller card),
/// y of the "Other networks" label, and the panel height.
/// How long the refresh arrow turns: a scan has reported its networks by then.
pub(super) const SCAN_MS: u64 = 4000;

/// Quick settings: how many slider rows (volume, plus brightness on a laptop).
pub(super) const TILES: u8 = 12; // a grid 3 wide

// the tiles can be dragged into another order (#166)
thread_local! {
    pub(super) static ORDER: Cell<Option<[u8; TILES as usize]>> = const { Cell::new(None) }; // tile ids by place, read on first use
    // the tile the button went down on, where it went down and where the pointer is now (client px)
    pub(super) static TILE_GRAB: Cell<Option<(u8, (i32, i32), (i32, i32))>> = const { Cell::new(None) };
    pub(super) static TILE_POS: Cell<[(f32, f32); TILES as usize]> = const { Cell::new([(0.0, 0.0); TILES as usize]) }; // where each is drawn, unscaled
    pub(super) static TILE_T: Cell<u64> = const { Cell::new(0) }; // when they were last drawn
}

// One quick-settings tile: 104 x 84, and the 8 px gap between tiles.
pub(super) const TILE_W: i32 = 104;
pub(super) const TILE_H: i32 = 84;
pub(super) const TILE_DX: i32 = TILE_W + 8;
pub(super) const TILE_DY: i32 = TILE_H + 8;

pub(super) const SL_PCT_W: i32 = 46; // room at the right end of a slider row for its percentage label
pub(super) const OUTPUT_H: i32 = 36;
pub(super) const MEDIA_H: i32 = 68; // the player card (and its gap) under the sliders

pub(super) const CTX_W: i32 = 196; // right-click menu width, logical px
pub(super) const CTX_WIDE: i32 = 336; // ...of one that names adapters (#1572)
pub(super) const CTX_ROW: i32 = 34;

/// Start's foot shows the question that follows a power button instead of the buttons (the macOS style arms them instead).
pub(super) fn asks_power() -> bool {
    CONFIRM.get() >= 0 && !crate::start_mac()
}

/// The buttons at the right end of Start's foot. Apart from `rects`, which locks the app list: the foot is drawn with that
/// list already locked.
pub(super) fn power_rects(w: i32, h: i32) -> Vec<(RECT, Act)> {
    if asks_power() {
        // every power action asks first: the icons make room for the question's two buttons
        return vec![
            (r(w - 16 - 100, h - 52, w - 16, h - 12), Act::PowerNo),
            (r(w - 16 - 100 - 8 - 130, h - 52, w - 16 - 100 - 8, h - 12), Act::PowerGo(CONFIRM.get() as u8)),
        ];
    }
    let pw = power_order();
    let n = pw.len() as i32;
    pw.iter().enumerate().map(|(i, &p)| (r(w - 16 - n * 44 + 44 * i as i32, h - 52, w - 16 - n * 44 + 44 * (i as i32 + 1) - 4, h - 12), Act::Power(p))).collect()
}

/// Win7 Start's left-column rows: (pinned rows, total rows). Pins show only while nothing is typed.
pub(super) fn win7_rows() -> (usize, usize) {
    let q_empty = QUERY.with_borrow(|q| q.is_empty());
    let pin_n = visible_pin_count(q_empty);
    (pin_n, pin_n + filtered().len())
}

/// Largest Win7 Start scroll offset (logical px) for the current rows and the real panel height.
pub(super) fn win7_max_scroll() -> i32 {
    let (_, h) = size(Kind::Start);
    let (_, total) = win7_rows();
    win7::max_scroll(h, total)
}


pub(crate) fn move_to_bar(k: Kind, bar: HWND, top: bool) {
    if is_open(k) {
        unsafe { at_bar(bar, |b| place_at_bar(k, bar, b, top)) };
    }
}

/// The bar of the other monitor the open panel is on, None on the main bar's monitor.
pub(super) unsafe fn second_bar() -> Option<HWND> {
    let monitor = |w| MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
    let here = monitor(FH.get());
    crate::second::bars().into_iter().map(|(bar, _)| bar).find(|&bar| monitor(bar) == here)
}

/// `toggle` for a panel that another one leads to: it opens over the `bar` that one was on.
pub(super) unsafe fn toggle_on(k: Kind, bar: Option<HWND>) {
    toggle(k);
    if let Some(bar) = bar {
        move_to_bar(k, bar, crate::at_top());
    }
}

/// The menu of a tile, at the pointer, on the monitor of the panel the tile is in.
pub(super) unsafe fn tile_menu(head: Option<(HICON, &'static str, String, String)>, items: Vec<MItem>, pick: impl FnOnce(usize) + 'static) {
    let bar = second_bar();
    let mut pt: POINT = zeroed();
    match bar {
        Some(bar) => _ = crate::second::at_monitor(bar, || GetCursorPos(&mut pt)),
        None => _ = GetCursorPos(&mut pt),
    }
    let anchor = if vert() { pt.y } else { pt.x };
    menu(anchor, head, items, pick);
    if let Some(bar) = bar {
        move_menu(anchor, bar, crate::at_top());
    }
}

/// Maps a coordinate from `[from_lo, from_hi)` onto `[to_lo, to_hi)`.
/// Translates system-DPI coordinates from the main bar into per-monitor-V2 physical pixels after a display-scale change.
pub(super) fn map_coord(v: i32, from_lo: i32, from_hi: i32, to_lo: i32, to_hi: i32) -> i32 {
    let from_span = from_hi - from_lo;
    let to_span = to_hi - to_lo;
    if from_span <= 0 || to_span <= 0 || (from_lo == to_lo && from_hi == to_hi) {
        return v;
    }
    to_lo + ((v - from_lo) as f32 * to_span as f32 / from_span as f32).round() as i32
}

/// Runs `f` in PER_MONITOR_AWARE_V2 at the main bar monitor's live DPI, passing its real physical rect and `barmon::rect()`.
pub(super) unsafe fn at_main_bar<R>(f: impl FnOnce([i32; 4], [i32; 4]) -> R) -> R {
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext};
    let sys_mon = crate::barmon::rect();
    let bar_hw = crate::BAR.load(Relaxed) as HWND;
    let ctx = SetThreadDpiAwarenessContext(-4isize as _); // PER_MONITOR_AWARE_V2
    // not MonitorFromWindow(bar): an auto-hidden bar waits past its monitor's edge, which may be on another monitor
    let hmon = if !bar_hw.is_null() && IsWindow(bar_hw) != 0 {
        crate::barmon::hmon()
    } else {
        MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
    };
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mon = if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
        [mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom]
    } else {
        sys_mon
    };
    let (mut dx, mut dy) = (0u32, 0u32);
    let live_scale = if !hmon.is_null() && GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 && dx > 0 {
        dx as f32 / 96.0
    } else {
        SCALE.get()
    };
    let prev_scale = SCALE.replace(live_scale);
    let out = f(mon, sys_mon);
    SCALE.set(prev_scale);
    SetThreadDpiAwarenessContext(ctx);
    out
}

/// Runs `f` with the rectangle of `bar` in real pixels (what the panel's window uses) and at its monitor's scale.
unsafe fn at_bar(bar: HWND, f: impl FnOnce(RECT)) {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext};
    let ctx = SetThreadDpiAwarenessContext(-4isize as _); // PER_MONITOR_AWARE_V2
    let mut b: RECT = zeroed();
    GetWindowRect(bar, &mut b);
    let dpi = GetDpiForWindow(bar);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    f(b);
    SCALE.set(scale);
    SetThreadDpiAwarenessContext(ctx);
}

/// The left edge of the panel `k`, `w` wide, over another monitor's bar from `left` to `right`. The Oxid dock and a bar with
/// its buttons at the left begin with Start (`start_left`): its panel opens over the button, not in the middle.
#[cfg(test)]
pub(super) fn over_bar_x(k: Kind, (left, right): (i32, i32), w: i32, start_left: bool, margin: i32) -> i32 {
    match k {
        Kind::Start if start_left => left,
        Kind::Start => (left + right - w) / 2,
        _ => right - w - margin,
    }
}

unsafe fn place_at_bar(k: Kind, bar_hwnd: HWND, bar: RECT, top: bool) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mon = (GetMonitorInfoW(MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST), &mut mi) != 0)
        .then_some([mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom]);
    let edge = crate::second::current_edge();
    let br = [bar.left, bar.top, bar.right, bar.bottom];
    // Start's height comes from the room on this monitor, not on the main one (a taller monitor showed fewer rows)
    BAR_ROOM.set(mon.map_or(0, |m| crate::second::panel_room(m, br, sc(16), edge)));
    let (w, h) = (sc(size(k).0), sc(size(k).1));
    // not `opens_at_left`: these bars keep Start with the other buttons when the main one has it alone in the corner
    let start_left = crate::mac_dock() || i18n::style::align_left();
    let start_y = if k == Kind::Start && edge.is_vert() { crate::second::start_y(bar_hwnd) } else { None };
    let (x, y) = crate::second::panel_pos(k == Kind::Start, mon, br, w, h, start_left, start_y, sc(8), edge);
    FIN.set((x, y));
    FIN_TOP.set(top);
    settle(k, x, y, w, h);
}

/// The open panel's window at its place (x, y) on another monitor, in that monitor's size.
unsafe fn settle(k: Kind, x: i32, y: i32, w: i32, h: i32) {
    let hw = FH.get();
    let glass = fly_glass(k); // no slide-in, and the glass has its own corners
    let rise = if glass { 0 } else { ((1.0 - opening_opacity(now_ms())) * sc(14) as f32) as i32 }; // where the slide-in is now
    SetWindowPos(hw, null_mut(), x, y + rise, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    if !glass {
        let rgn = if k == Kind::Start && crate::start_win7() { start_region(w, h) } else { CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(winrust_common::style::MENU_CORNER_D), rr(winrust_common::style::MENU_CORNER_D)) };
        SetWindowRgn(hw, rgn, 1);
    }
    InvalidateRect(hw, null(), 0);
}

/// Moves the just opened menu next to another monitor's bar and centres it on screen x `cx` (in that monitor's real
/// pixels): a right click on that bar opens its menu over the click, the way a right click on the primary bar does.
pub(crate) fn move_menu(cx: i32, bar: HWND, top: bool) {
    if is_open(Kind::Menu) {
        unsafe { at_bar(bar, |b| place_menu(cx, b, top)) };
    }
}

unsafe fn place_menu(cx: i32, bar: RECT, top: bool) {
    let (w, h) = (sc(size(Kind::Menu).0), sc(size(Kind::Menu).1));
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mon = (GetMonitorInfoW(MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST), &mut mi) != 0)
        .then_some([mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom]);
    let (x, y) = crate::second::menu_pos(cx, mon, [bar.left, bar.top, bar.right, bar.bottom], w, h, sc(8), crate::second::current_edge());
    FIN.set((x, y));
    FIN_TOP.set(top);
    settle(Kind::Menu, x, y, w, h);
}

/// Preserve the monitor and the edge the flyout was attached to, including during its slide-in.
pub(super) unsafe fn resize_state_panel(hw: HWND, k: Kind) {
    let (w, h) = (sc(size(k).0), sc(size(k).1));
    let mut r: RECT = zeroed();
    if GetClientRect(hw, &mut r) == 0 || (r.right, r.bottom) == (w, h) { return; }
    let (x, y) = FIN.get();
    let y = if FIN_TOP.get() { y } else { y + r.bottom - h };
    FIN.set((x, y));
    // the glass does not rise as it fades in, and cuts its own corners (liquid.rs)
    let glass = fly_glass(k);
    let offset = if glass || !winrust_common::motion::enabled() { 0 } else { ((1.0 - opening_opacity(now_ms())) * sc(14) as f32) as i32 };
    SetWindowPos(hw, null_mut(), x, y + offset, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    if !glass {
        SetWindowRgn(hw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(winrust_common::style::MENU_CORNER_D), rr(winrust_common::style::MENU_CORNER_D)), 1);
    }
}

pub(super) unsafe fn begin_state_reads(hw: HWND, k: Kind) {
    if !matches!(k, Kind::Quick | Kind::Wifi | Kind::Bt) {
        return;
    }
    READ_GENERATION.set(READ_GENERATION.get() + 1);
    READ_TARGET.store(hw as isize, Relaxed);
    SCAN_NETWORKS.set(k == Kind::Wifi);
    NET_READ.with_borrow_mut(|slot| slot.set_requested(matches!(k, Kind::Quick | Kind::Wifi)));
    QUICK_READ.with_borrow_mut(|slot| slot.set_requested(k == Kind::Quick));
    BRIGHT_READ.with_borrow_mut(|slot| slot.set_requested(k == Kind::Quick));
    BT_READ.with_borrow_mut(|slot| slot.set_requested(matches!(k, Kind::Bt | Kind::Quick)));
    deliver_reads(hw, k);
}


/// `flyout_x`'s `start_left` for the panel `k`: Start's button is at the bar's left end, as it always is on the Oxid dock.
pub(super) fn opens_at_left(k: Kind) -> bool {
    i18n::style::start_left() || i18n::style::align_left() || (k == Kind::Start && crate::mac_dock())
}

pub(super) fn flyout_x(k: Kind, w: i32, sw: i32, bar_x: i32, bar_w: i32, start_left: bool, menu_x: i32, margin: i32) -> i32 {
    let hi = sw - w - margin;
    let raw = match k {
        Kind::Start | Kind::Tools if start_left => bar_x,
        Kind::Start | Kind::Tools => bar_x + (bar_w - w) / 2,
        Kind::Menu => menu_x,
        Kind::Quick | Kind::Volume | Kind::Wifi | Kind::Bt | Kind::Cal => bar_x + bar_w - w,
    };
    raw.min(hi).max(margin)
}

/// Top of Start beside a side bar: level with the Start button at `button`, but whole on the monitor (`top`..`bottom`).
pub(super) fn side_start_y(button: i32, h: i32, top: i32, bottom: i32, margin: i32) -> i32 {
    button.min(bottom - h - margin).max(top + margin)
}
