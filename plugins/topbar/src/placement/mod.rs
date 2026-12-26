//! topbar: the work area and how windows fit around the bar.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

thread_local! {
    pub(super) static BAR_WORK: Cell<(i32, i32, i32, i32)> = const { Cell::new((-1, -1, -1, -1)) }; // last work area reserved by place()
    pub(super) static BAR_OWN_WORK: Cell<(i32, i32, i32, i32)> = const { Cell::new((-1, -1, -1, -1)) }; // same, with only topbar's own strip
    pub(super) static BAR_SCREEN: Cell<[i32; 4]> = const { Cell::new([0, 0, 0, 0]) }; // bar monitor when BAR_WORK was computed
    pub(super) static LAST_APPBAR: Cell<(u32, i32, i32, i32, i32)> = const { Cell::new((u32::MAX, 0, 0, 0, 0)) }; // last (edge, rect) sent via ABM_SETPOS
    pub(super) static DISPLAY_AT: Cell<u64> = const { Cell::new(0) }; // timestamp of last WM_DISPLAYCHANGE
    pub(super) static DRIFT_GATE: Cell<(u64, u32)> = const { Cell::new((0, 0)) }; // work-area drift correction budget (#312)
}

/// Reserves a strip on the bar's screen edge so maximized windows stay clear of it.
pub(super) unsafe fn place(hwnd: HWND) {
    apply_opacity(hwnd);
    let [mx, my, mr, mb] = barmon::rect();
    let (cx, cy) = (mr - mx, mb - my);
    // the bar has left another monitor: that monitor gets its whole work area back before the new one is reserved (one that
    // is unplugged or has another size now does not: its old size would go to the windows of the nearest monitor)
    let old = BAR_SCREEN.get();
    let old_own = BAR_OWN_WORK.get();
    if old[2] > old[0] && old != [mx, my, mr, mb] && barmon::all().iter().any(|m| m.1 == old) {
        let r = tray::appbar::work_for(old, old);
        set_work_area(RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] });
    }
    let mut ab: APPBARDATA = zeroed();
    ab.cbSize = size_of::<APPBARDATA>() as u32;
    ab.hWnd = hwnd;
    // the reserved strip: the bar itself plus the dock's gap under it
    // the dock reserves nothing: maximized windows take the whole screen and the dock floats over them, unless "Windows stop
    // above the floating dock" is on (#1604)
    // the macOS dock keeps its strip like a Mac's Dock: windows (maximized ones too) stop above it, nothing is covered
    // (or, with "full screen" chosen in Oxid's settings, floats over them: mac::fit_app then sizes the exceptions)
    let over = if mac_dock() { mac::floats() } else { dock() && opt(Opt::DockSpace) == 0 };
    let strip = workarea::strip(bar_h(), dock_gap(), i18n::style::autohide() || over);
    if vert() {
        let left = i18n::style::side() == i18n::style::Side::Left;
        ab.uEdge = if left { ABE_LEFT } else { ABE_RIGHT };
        ab.rc = if left { RECT { left: mx, top: my, right: mx + strip, bottom: my + cy } } else { RECT { left: mx + cx - strip, top: my, right: mx + cx, bottom: my + cy } };
        SHAppBarMessage(ABM_QUERYPOS, &mut ab);
        if left { ab.rc.left = mx + sane_edge(ab.rc.left - mx, cx) } else { ab.rc.right = mx + cx - sane_edge(mx + cx - ab.rc.right, cx) }
        if left { ab.rc.right = ab.rc.left + strip } else { ab.rc.left = ab.rc.right - strip }
    } else if at_top() {
        ab.uEdge = ABE_TOP;
        ab.rc = RECT { left: mx, top: my, right: mx + cx, bottom: my + strip };
        SHAppBarMessage(ABM_QUERYPOS, &mut ab);
        ab.rc.top = my + sane_edge(ab.rc.top - my, cy);
        ab.rc.bottom = ab.rc.top + strip;
    } else {
        ab.uEdge = ABE_BOTTOM;
        ab.rc = RECT { left: mx, top: my + cy - strip, right: mx + cx, bottom: my + cy };
        SHAppBarMessage(ABM_QUERYPOS, &mut ab);
        ab.rc.bottom = my + cy - sane_edge(my + cy - ab.rc.bottom, cy);
        ab.rc.top = ab.rc.bottom - strip;
    }
    let ab_key = (ab.uEdge, ab.rc.left, ab.rc.top, ab.rc.right, ab.rc.bottom);
    if LAST_APPBAR.replace(ab_key) != ab_key {
        SHAppBarMessage(ABM_SETPOS, &mut ab);
    }
    // No explorer (rs-shell / rust-explorer): nobody handles appbars, so set the work area ourselves. Without it maximized
    // windows slide under the bar and, covering the whole monitor, count as "fullscreen" and hide the bar.
    // Also with Explorer: it does not always honour the appbar when its own taskbar is hidden (#89).
    let own_work = if vert() { if ab.uEdge == ABE_LEFT { RECT { left: ab.rc.right, top: my, right: mx + cx, bottom: my + cy } } else { RECT { left: mx, top: my, right: ab.rc.left, bottom: my + cy } } } else if at_top() { RECT { left: mx, top: ab.rc.bottom, right: mx + cx, bottom: my + cy } } else { RECT { left: mx, top: my, right: mx + cx, bottom: ab.rc.top } };
    let mon = [mx, my, mr, mb];
    let own = [own_work.left, own_work.top, own_work.right, own_work.bottom];
    let eff = tray::appbar::work_for(mon, own);
    let work = RECT { left: eff[0], top: eff[1], right: eff[2], bottom: eff[3] };
    BAR_SCREEN.set(mon);
    BAR_OWN_WORK.set((own[0], own[1], own[2], own[3]));
    BAR_WORK.set((work.left, work.top, work.right, work.bottom));
    set_work_area(work);
    let (x, w) = bar_x_w();
    // the dock has rounded corners, the other styles are a plain strip. DWM smooths them; a window region is a 1-bit mask
    // and left a staircase (#349), so the pill is only for Windows 10, which has no DWM rounding.
    // The glass style cuts its own corners into the picture (liquid.rs), so Windows must not round the window as well:
    // its smaller rounding and the shadow that comes with it showed as a faint second outline around the dock's ends.
    let corner: i32 = if mac() || (dock() && style().square()) { 1 } else if dock() { 2 } else { 0 }; // DWMWA_WINDOW_CORNER_PREFERENCE: square / round / default
    let dwm = DwmSetWindowAttribute(hwnd, 33, &corner as *const i32 as _, 4) == 0;
    mac_glass(hwnd);
    liquid::aside(hwnd, mac_dock());
    SetWindowRgn(hwnd, if dock() && !style().square() && !dwm { CreateRoundRectRgn(0, 0, w + 1, bar_h() + 1, bar_h(), bar_h()) } else { null_mut() }, 1);
    if vert() {
        SetWindowPos(hwnd, HWND_TOPMOST, bar_x(), my, bar_h(), cy, SWP_NOACTIVATE | SWP_NOZORDER);
    } else {
        // SWP_NOZORDER: the bar is topmost from its creation on. Raising it again here (this runs on every display change, which
        // a game switching into fullscreen causes) put it over the game and knocked that out of fullscreen, in a loop.
        SetWindowPos(hwnd, HWND_TOPMOST, x, bar_y(), w, bar_h(), SWP_NOACTIVATE | SWP_NOZORDER);
    }
    InvalidateRect(hwnd, null(), 0);
    second::sync();
    if old != mon || old_own != (own[0], own[1], own[2], own[3]) {
        tray::appbar::notify_all();
    }
}

/// Base work area on `mon` with only WinRust's own bar strip subtracted (before third-party AppBars).
pub(crate) unsafe fn own_work_for(mon: [i32; 4]) -> [i32; 4] {
    if mon == BAR_SCREEN.get() {
        if let Some(w) = cached_work(BAR_OWN_WORK.get()) {
            return [w.left, w.top, w.right, w.bottom];
        }
    }
    second::own_work_area(mon).unwrap_or(mon)
}

/// Recomputes and applies `mon`'s work area after a third-party AppBar changes or exits.
pub(crate) unsafe fn apply_appbar_work(mon: [i32; 4]) {
    let eff = tray::appbar::work_for(mon, own_work_for(mon));
    if mon == BAR_SCREEN.get() {
        BAR_WORK.set((eff[0], eff[1], eff[2], eff[3]));
    }
    set_work_area(RECT { left: eff[0], top: eff[1], right: eff[2], bottom: eff[3] });
}

/// The macOS style's frosted glass and hairline border on a bar or panel window, or neither in the other styles.
pub(crate) unsafe fn mac_glass(hwnd: HWND) {
    // the macOS style: a layered window with per-pixel alpha, its glass drawn by rust-glass (liquid.rs)
    if mac() {
        // square for Windows (DWMWCP_DONOTROUND): the corners are in the picture, and a window Windows rounds gets a
        // shadow and a clip of its own radius, which showed around the glass
        let square: i32 = 1;
        DwmSetWindowAttribute(hwnd, 33, &square as *const i32 as _, 4);
        liquid::adopt(hwnd);
        if liquid::enabled() {
            liquid::warm();
        } else {
            liquid::sync_gpu();
        }
    } else if !GetPropW(hwnd, wide("liquid").as_ptr()).is_null() {
        liquid::release(hwnd);
        settings::apply_opacity(hwnd);
    }
    if mac() {
        i18n::style::set_glass(hwnd, 0, None);
        let none = 0xFFFF_FFFEu32; // DWMWA_COLOR_NONE: the glass draws its own rim
        DwmSetWindowAttribute(hwnd, 34, &none as *const u32 as _, 4);
    } else {
        i18n::style::set_glass(hwnd, 0, None);
        let none = 0xFFFF_FFFFu32; // DWMWA_COLOR_DEFAULT
        DwmSetWindowAttribute(hwnd, 34, &none as *const u32 as _, 4);
    }
}

/// How far from its screen edge the bar may sit after ABM_QUERYPOS (room left for other appbars). Explorer sometimes answers
/// with a far-off edge (a stale or huge appbar entry), and the work area then shrank to half the screen (#106): past a
/// quarter of the screen, or off it, the bar goes back to the edge.
pub(super) fn sane_edge(offset: i32, size: i32) -> i32 {
    if (0..=size / 4).contains(&offset) { offset } else { 0 }
}

pub(super) unsafe fn set_work_area(mut want: RECT) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mon = MonitorFromRect(&want, MONITOR_DEFAULTTONEAREST);
    GetMonitorInfoW(mon, &mut mi);
    let cur = mi.rcWork;
    let changed = (cur.left, cur.top, cur.right, cur.bottom) != (want.left, want.top, want.right, want.bottom);
    if changed {
        // SPIF_SENDCHANGE waits for every top-level window (took ~3 s, #94): set quietly and post the notice instead
        SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut want as *mut _ as *mut _, 0);
        PostMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, SPI_SETWORKAREA as usize, 0);
    }
    // the desktop icon list too: with the bar on the top edge Explorer only keeps new icons (a file saved to the
    // Desktop) inside the work area when it knows it, otherwise they land behind the bar
    desk_icons::apply(want);
    let refit_all = DISPLAY_AT.get() != 0 && now_ms().saturating_sub(DISPLAY_AT.get()) < 2500;
    if changed || refit_all {
        let wf = WorkFit { mon, screen: mi.rcMonitor, old: cur, want, refit_all };
        EnumWindows(Some(fit_maximized), &wf as *const WorkFit as isize);
    }
}

fn cached_work((left, top, right, bottom): (i32, i32, i32, i32)) -> Option<RECT> {
    (left < right && top < bottom).then_some(RECT { left, top, right, bottom })
}

/// Restores the main bar's work area after Explorer overwrites it. If the bar's monitor changed, re-places the bar;
/// otherwise only re-asserts SPI_SETWORKAREA without re-sending ABM_SETPOS to Explorer (which can make Explorer
/// carve out its hidden taskbar edge again).
pub(super) unsafe fn fix_work_area_drift(hwnd: HWND) {
    if BAR_SCREEN.get() != barmon::rect() {
        place(hwnd);
        return;
    }
    if let Some(want) = cached_work(BAR_WORK.get()) {
        set_work_area(want);
    }
    // the other monitors too: after a restart Explorer's hidden secondary taskbars gave their strips back after our bars
    // had claimed theirs, and only the primary was put right, so maximized windows went under the side bars for good
    second::repair_work_areas();
}

/// Explorer and display changes can reset the work area after the bar has already claimed its edge.
pub(super) unsafe fn work_area_drifted() -> bool {
    let Some(want) = cached_work(BAR_WORK.get()) else { return false };
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let hmon = MonitorFromRect(&want, MONITOR_DEFAULTTONEAREST);
    let main = (GetMonitorInfoW(hmon, &mut mi) != 0)
        .then_some(([want.left, want.top, want.right, want.bottom], [mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom]));
    second::drifted(main) // and every other monitor: a fullscreen app can reset one without touching the bar's (#601)
}

/// Explorer can insist on its own work area and answer every correction with another change: maximized windows then
/// resized without end (#312). Three corrections a minute, then Explorer's answer stays until the minute is over.
pub(super) fn drift_gate((start, n): (u64, u32), now: u64) -> ((u64, u32), bool) {
    if n == 0 || now.saturating_sub(start) > 60_000 { ((now, 1), true) } else { ((start, n.min(3) + 1), n < 3) }
}

pub(super) unsafe fn may_fix_drift() -> bool {
    let (next, ok) = drift_gate(DRIFT_GATE.get(), now_ms());
    DRIFT_GATE.set(next);
    ok
}

pub(super) fn reset_drift_gate() {
    DRIFT_GATE.set((0, 0));
}

/// Clears stale drift-correction counts once the work area has stayed intact for 10 s
/// (so isolated resets minutes apart do not accumulate into a 60 s lockout).
pub(super) unsafe fn note_work_area_healthy() {
    let (start, n) = DRIFT_GATE.get();
    if n > 0 && n < 3 && now_ms().saturating_sub(start) >= 10_000 {
        DRIFT_GATE.set((0, 0));
    }
}


mod fit;
mod unlock;

use fit::fit_maximized;
pub(crate) use unlock::{UNLOCK_TIMER, listen_unlock, session_changed, unlock_look};
pub(crate) use fit::{clamp_rect, fit_normal, fit_restored, keep_maximized_clear_of_bar, workspace};
#[cfg(test)]
pub(crate) use fit::{frame_overhang, maximized_rect, trim_reserved_edges};

#[cfg(test)]
#[test]
fn negative_monitor_coordinates_are_not_an_empty_reservation() {
    assert!(cached_work((-1920, 40, 0, 1080)).is_some());
    assert!(cached_work((-1, -1, -1, -1)).is_none());
}
