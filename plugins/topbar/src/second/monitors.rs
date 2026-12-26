//! Secondary monitor discovery, bar lifecycle, and work-area management.

use super::*;
use super::wnd::proc;

/// The bar's rectangle on the monitor `m` in real pixels: the window is per-monitor aware.
pub(super) unsafe fn real_bar(m: [i32; 4]) -> [i32; 4] {
    let mon = MonitorFromPoint(POINT { x: (m[0] + m[2]) / 2, y: (m[1] + m[3]) / 2 }, MONITOR_DEFAULTTONEAREST);
    let ctx = SetThreadDpiAwarenessContext(PER_MONITOR_V2 as _);
    // asked as a per-monitor aware thread: a system-aware one is told the system DPI (96 here) for every monitor
    let (mut dx, mut dy) = (96u32, 96u32);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let known = GetMonitorInfoW(mon, &mut mi) != 0;
    let scale = SCALE.replace(dx as f32 / 96.0);
    let size = bar_h();
    let dock = (known && crate::mac_dock()).then(|| {
        let r = mi.rcMonitor;
        dock::place_of([r.left, r.top, r.right, r.bottom], crate::mon_id(mon))
    });
    SCALE.set(scale);
    SetThreadDpiAwarenessContext(ctx);
    let edge = current_edge();
    if known {
        let r = mi.rcMonitor;
        let m = [r.left, r.top, r.right, r.bottom];
        dock.unwrap_or_else(|| bar_rect_edge(m, size, edge))
    } else {
        bar_rect_edge(m, bar_h(), edge)
    }
}

/// Runs `f` in the per-monitor aware (v2) context: monitor, bar, window and cursor rectangles are real pixels there,
/// whichever context the caller happened to be in. Every rectangle this module compares or hands to `set_work_area`
/// has to come from one such run, or a mixed-DPI setup mixes physical and virtualized pixels.
unsafe fn per_monitor<R>(f: impl FnOnce() -> R) -> R {
    let ctx = SetThreadDpiAwarenessContext(PER_MONITOR_V2 as _);
    let out = f();
    SetThreadDpiAwarenessContext(ctx);
    out
}

/// Every monitor but the one that hosts the main bar.
pub unsafe fn others() -> Vec<[i32; 4]> {
    monitors().into_iter().map(|(m, ..)| m).collect()
}

/// The monitors that show one of Explorer's own taskbars (visible): their work area is Explorer's to reserve.
unsafe fn taskbar_monitors() -> Vec<[i32; 4]> {
    tray().into_iter().filter(|&t| !t.is_null() && IsWindowVisible(t) != 0).filter_map(|t| {
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        (GetMonitorInfoW(MonitorFromWindow(t, MONITOR_DEFAULTTONEAREST), &mut mi) != 0).then_some([mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom])
    }).collect()
}

/// Monitors other than the bar's own that get no WinRust bar and no visible Explorer taskbar, with their current work
/// area. Their work area must be the whole monitor: a stale smaller area would shrink their maximized windows.
unsafe fn free_work_areas(barred: &[[i32; 4]]) -> Vec<([i32; 4], [i32; 4])> {
    let taskbars = taskbar_monitors();
    monitors().into_iter().map(|(m, w, _)| (m, w)).filter(|(m, _)| workarea::free_monitor(*m, barred, &taskbars)).collect()
}

/// The other monitors that get a bar: all but the displays without a taskbar. (monitor rect, current work area)
unsafe fn with_bar() -> Vec<([i32; 4], [i32; 4])> {
    let list = hidden();
    monitors().into_iter().filter(|(.., dev)| !hidden_display(&list, dev)).map(|(m, w, _)| (m, w)).collect()
}

pub(super) type Monitor = ([i32; 4], [i32; 4], [u16; 32]);

/// Every monitor but the main bar's one: (monitor rect, current work area, GDI name).
pub(super) unsafe fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> i32 {
        let mut mi: MONITORINFOEXW = zeroed();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut mi as *mut _ as *mut MONITORINFO) != 0 {
            let (r, w) = (mi.monitorInfo.rcMonitor, mi.monitorInfo.rcWork);
            let m = [r.left, r.top, r.right, r.bottom];
            if m != crate::barmon::rect() {
                (*(lp as *mut Vec<Monitor>)).push((m, [w.left, w.top, w.right, w.bottom], mi.szDevice));
            }
        }
        1
    }
    per_monitor(|| {
        let mut v: Vec<Monitor> = Vec::new();
        EnumDisplayMonitors(null_mut(), null(), Some(each), &mut v as *mut _ as LPARAM);
        v
    })
}

/// The strip of the monitor `m` its bar `b` reserves on `edge`, the gap under a dock too.
fn strip(m: [i32; 4], b: [i32; 4], edge: workarea::Edge) -> i32 {
    if i18n::style::autohide() || (crate::mac_dock() && i18n::style::glass_cfg().fill) { 0 } else { workarea::strip_on_edge(m, b, edge) }
}

/// True when the bar has to place itself again: some other monitor's work area is not what its bar reserves (#601).
/// `primary` is the primary monitor's (reserved, current) work area, `None` when it could not be read.
pub(crate) unsafe fn drifted(primary: Option<([i32; 4], [i32; 4])>) -> bool {
    per_monitor(|| {
        let edge = current_edge();
        let all = monitors();
        if all.is_empty() { return workarea::pairs_drifted(primary, &[]); }
        let list = hidden();
        let on = enabled();
        let barred: Vec<[i32; 4]> = all.iter().filter(|(.., d)| on && !hidden_display(&list, d)).map(|&(m, ..)| m).collect();
        let taskbars = taskbar_monitors();
        let others: Vec<_> = all.into_iter().filter_map(|(m, w, _)| {
            if barred.contains(&m) { Some((tray::appbar::work_for(m, work_edge(m, strip(m, real_bar(m), edge), edge)), w)) }
            else if workarea::free_monitor(m, &barred, &taskbars) { Some((tray::appbar::work_for(m, m), w)) }
            else { None }
        }).collect();
        workarea::pairs_drifted(primary, &others)
    })
}

/// Repair lost strips without changing z-order or repainting bars on unaffected monitors.
pub(crate) unsafe fn repair_work_areas() {
    per_monitor(|| {
        let edge = current_edge();
        let list = if enabled() { with_bar() } else { Vec::new() };
        let barred: Vec<_> = list.iter().map(|b| b.0).collect();
        if bars().iter().map(|b| b.1).ne(barred.iter().copied()) { sync(); return; }
        for (m, current) in list {
            let want = tray::appbar::work_for(m, work_edge(m, strip(m, real_bar(m), edge), edge));
            if current != want { set_work_area(rect(want)); }
        }
        for (m, current) in free_work_areas(&barred) {
            let want = tray::appbar::work_for(m, m);
            if current != want { set_work_area(rect(want)); }
        }
    });
}

/// Creates, moves or removes the bars to match the monitors and settings. Called whenever the main bar is placed.
pub(crate) unsafe fn sync() {
    per_monitor(|| {
        APPLIED.set(Some(hidden()));
        let want: Vec<[i32; 4]> = if enabled() { with_bar().into_iter().map(|(m, _)| m).collect() } else { Vec::new() };
        if bars().iter().map(|b| b.1).ne(want.iter().copied()) {
            release();
            let hi = GetModuleHandleW(null());
            let class = wide("topbar_second");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() });
            // made in this per-monitor aware context: at the monitor's real top left, placed in real pixels below
            let made = want.iter().map(|&m| {
                let at = real_bar(m);
                (CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), null(), WS_POPUP, at[0], at[1], 1, 1, null_mut(), null_mut(), hi, null()), m)
            }).collect();
            BARS.set(made);
            for (w, _) in bars() {
                crate::drop_target::install(w);
            }
        }
        let edge = current_edge();
        for (w, m) in bars() {
            if crate::mac_dock() {
                crate::mac_glass(w);
                crate::liquid::aside(w, true);
            } else {
                dock_anim::forget(w);
                crate::liquid::release(w); // nothing to undo on a bar that had no glass
            }
            apply_opacity(w);
            let b = real_bar(m);
            let (px, py) = if crate::mac_dock() { dock_anim::sync_home(w, b, m[3], IsWindowVisible(w) != 0) } else { (b[0], b[1]) };
            SetWindowPos(w, HWND_TOPMOST, px, py, b[2] - b[0], b[3] - b[1], SWP_NOACTIVATE);
            set_work_area(rect(tray::appbar::work_for(m, work_edge(m, strip(m, b, edge), edge))));
            InvalidateRect(w, null(), 0);
        }
        // Monitors without a WinRust bar and without a visible Explorer taskbar (the primary with the main bar on another
        // monitor and "A bar on every monitor" off, or a display set to have no taskbar): give them their whole area back.
        for (m, _) in free_work_areas(&want) {
            set_work_area(rect(tray::appbar::work_for(m, m)));
        }
        update(BAR.load(Relaxed) as HWND);
    });
}

/// The work area reserved by a secondary bar alone (before third-party AppBars), if `m` has one.
pub(crate) unsafe fn own_work_area(m: [i32; 4]) -> Option<[i32; 4]> {
    per_monitor(|| {
        if i18n::style::autohide() || !bars().iter().any(|b| b.1 == m) { return None; }
        let edge = current_edge();
        Some(work_edge(m, strip(m, real_bar(m), edge), edge))
    })
}

/// The effective work area reserved on monitor `m` (secondary bar + any third-party AppBars), if smaller than `m`.
pub(crate) unsafe fn reserved_work_area(m: [i32; 4]) -> Option<[i32; 4]> {
    let w = tray::appbar::work_for(m, own_work_area(m).unwrap_or(m));
    (w != m).then_some(w)
}

thread_local! {
    static KEPT: RefCell<HashMap<isize, crate::fullscreen::AutoHideState>> = RefCell::new(HashMap::new()); // per-bar auto-hide countdown state
}

/// Resets a secondary bar's auto-hide countdown when a popup/preview opens or closes on it.
pub(crate) unsafe fn keep_bar_awake(bar: HWND) {
    if bar.is_null() { return; }
    let now = crate::now_ms();
    KEPT.with_borrow_mut(|k| k.entry(bar as isize).or_default().keep_awake(now));
}

/// Hidden under a fullscreen window of its monitor, and with auto-hide once the pointer and popups have been gone for the hide delay.
pub(crate) unsafe fn update(main: HWND) {
    let list = bars();
    if list.is_empty() { return; }
    per_monitor(|| {
        let covered = fullscreen_monitors(main);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let edge = current_edge();
        let delay = crate::fullscreen::hide_delay();
        let now = crate::now_ms();
        for (w, m) in list {
            let shown = IsWindowVisible(w) != 0;
            let dock = crate::mac_dock();
            let b = if dock { dock::stands(w) } else { real_bar(m) };
            let hmon = MonitorFromPoint(POINT { x: (m[0] + m[2]) / 2, y: (m[1] + m[3]) / 2 }, MONITOR_DEFAULTTONEAREST);
            let over = if dock { dock::over(m, b, (pt.x, pt.y), shown) || crate::shelf::under_at(w as isize, m, pt) } else { workarea::over_edge(m, b, (pt.x, pt.y), shown, edge) };
            let hides = match i18n::style::autohide_mode() {
                i18n::style::AutoHide::Always => true,
                i18n::style::AutoHide::Smart => front_covers(w, b),
                i18n::style::AutoHide::Off => false,
            };
            dock::watch(w, dock && hides);
            let keep = crate::fullscreen::KeepOpen {
                pointer_over_bar: over,
                pointer_over_popup: crate::fullscreen::pointer_over_secondary_popup(w, hmon, pt),
                flyout_open: fly::open_on(hmon),
                tray_overflow_open: crate::popups::tray_flyout_on_bar(w),
                tray_menu_open: shown && crate::fullscreen::classic_menu_on(hmon),
                preview_open: crate::thumbs::preview_open_on_bar(w),
                ..Default::default()
            };
            let revealed = crate::fullscreen::bar_revealed();
            let wanted = !hides || keep.any() || revealed;
            let fs = covered.contains(&m) && !revealed;
            let show = !fs
                && KEPT.with_borrow_mut(|k| k.entry(w as isize).or_default().should_show_secondary(wanted, shown, now, delay));
            if dock {
                dock_anim::set_target(w, m, show, fs);
            } else if show != shown {
                if show {
                    SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                } else {
                    ShowWindow(w, SW_HIDE);
                }
            }
        }
    });
}

pub(crate) unsafe fn invalidate() {
    for (w, _) in bars() { InvalidateRect(w, null(), 0); }
}

/// A widget's text changed: the bars and docks that show them are painted again.
pub(crate) unsafe fn invalidate_widgets() {
    if crate::opt(crate::Opt::SecondNoWidgets) == 0 { invalidate(); }
}

/// Removes the bars and gives their strips back.
pub(crate) unsafe fn release() {
    for (w, _) in BARS.take() {
        crate::drop_target::uninstall(w);
        KEPT.with_borrow_mut(|k| k.remove(&(w as isize)));
        dock::forget(w);
        DestroyWindow(w);
        if let Some(slot) = FRAMES.with_borrow_mut(|frames| frames.remove(&w)) {
            slot.get().release();
        }
    }
    restore_work_areas();
}

/// Also for `--restore`: a killed bar's strips are still reserved.
pub(crate) unsafe fn restore_work_areas() {
    per_monitor(|| for m in others() { set_work_area(rect(tray::appbar::work_for(m, m))); });
}

#[cfg(test)]
mod tests {
    use crate::fullscreen::AutoHideState;

    #[test]
    fn a_bar_waits_out_the_hide_delay_but_never_comes_back_by_itself() {
        let mut st = AutoHideState::new();
        assert!(st.should_show_secondary(true, false, 1000, 2000));
        assert!(st.should_show_secondary(false, true, 1000, 2000));
        assert!(st.should_show_secondary(false, true, 2999, 2000));
        assert!(!st.should_show_secondary(false, true, 3000, 2000));
        assert!(!st.should_show_secondary(false, false, 3010, 2000)); // a fullscreen window took it away meanwhile
    }
}

