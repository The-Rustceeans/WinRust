//! The mouse on another monitor's Oxid dock: the main dock's own actions, with the panels and menus they open brought here.

use super::dock::{button_cx, hit, press};
use super::wnd::{press_button, wins_here};
use super::*;
use crate::{BELL, TASKVIEW, VOL_I};

thread_local! {
    static HELD: RefCell<Option<(isize, String)>> = const { RefCell::new(None) }; // the tray icon pressed, and on which dock
}

/// The panel, menu or tray flyout a click here opened comes to this dock: the main dock's code opens it at the main one.
unsafe fn bring_here(hwnd: HWND, h: i32, cx: i32) {
    match fly::open_kind() {
        Some(fly::Kind::Menu) => fly::move_menu(cx, hwnd, at_top()),
        Some(k) => fly::move_to_bar(k, hwnd, at_top()),
        None if h == TAPP => crate::popups::fly_over(hwnd, cx),
        None => {}
    }
}

pub(super) unsafe fn press_at(hwnd: HWND, x: i32, msg: u32, wp: WPARAM) {
    let h = hit(hwnd, x);
    HELD.set(None);
    if h == NONE {
        if msg == WM_LBUTTONDOWN && fly::any_open() { fly::close(); }
        return;
    }
    press(hwnd, h);
    if h >= 0 {
        return press_button(hwnd, h, msg, wp);
    }
    // a tray icon's click waits for the release, as on the main dock
    if let Some(key) = crate::tray_key(h).filter(|_| msg == WM_LBUTTONDOWN) {
        if fly::any_open() { fly::close(); }
        return HELD.set(Some((hwnd as isize, key)));
    }
    click(h, msg == WM_LBUTTONDOWN, msg == WM_MBUTTONDOWN);
    bring_here(hwnd, h, screen_x(hwnd, x));
}

pub(super) unsafe fn release_at(hwnd: HWND, x: i32) {
    let Some((on, key)) = HELD.take() else { return };
    let h = hit(hwnd, x);
    if on == hwnd as isize && crate::tray_key(h).as_ref() == Some(&key) {
        click(h, true, false);
    }
}

pub(super) unsafe fn right_click(hwnd: HWND, x: i32) {
    let h = hit(hwnd, x);
    let cx = button_cx(hwnd, h).unwrap_or_else(|| screen_x(hwnd, x));
    if h != NONE {
        press(hwnd, h);
    }
    match h {
        NONE => fly::context_menu(cx),
        0 => start_menu(cx),
        i if i > 0 => return app_menu_on(hwnd, i, Some((cx, hwnd, at_top()))),
        CLOCK | BELL => clock_menu(cx),
        _ => click(h, false, false),
    }
    bring_here(hwnd, h, cx);
}

unsafe fn screen_x(hwnd: HWND, x: i32) -> i32 {
    let mut b: RECT = zeroed();
    GetWindowRect(hwnd, &mut b);
    b.left + x
}

/// Where the tray overflow of size `fw` by `fh` goes next to the bar `bar` of another monitor, its chevron at `anchor`
/// (screen x for horizontal bars, screen y for vertical bars). None without such a bar.
pub(crate) unsafe fn fly_pos((bar, anchor): (HWND, i32), fw: i32, fh: i32) -> Option<(i32, i32)> {
    let mut b: RECT = zeroed();
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if bar.is_null() || GetWindowRect(bar, &mut b) == 0 || GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return None;
    }
    let m = [mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom];
    let br = [b.left, b.top, b.right, b.bottom];
    Some(super::vertical::menu_pos(anchor, Some(m), br, fw, fh, sc(8), current_edge()))
}

/// The wheel, as on the main dock: the app's window over its button, when chosen, else split brightness/volume or volume.
pub(super) unsafe fn wheel(hwnd: HWND, wp: WPARAM, lp: LPARAM) {
    let h = if HOT.get().0 == hwnd { HOT.get().1 } else { NONE };
    if h == TASKVIEW {
        return; // the main dock steps through the desktops there; not a place to change the volume by accident
    }
    let wins = if h > 0 && crate::opt(crate::Opt::WheelWindow) != 0 { wins_here(hwnd, h) } else { Vec::new() };
    let (wx, wy) = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
    let mut r: RECT = zeroed();
    GetWindowRect(hwnd, &mut r);
    let target = crate::bar_wheel::wheel_target(wx, wy, r, false, h != VOL_I && crate::opt(crate::Opt::WheelBright) != 0);
    let key = if !wins.is_empty() {
        h
    } else if target == crate::bar_wheel::WheelTarget::Brightness {
        crate::bar_wheel::WHEEL_BRIGHT_KEY
    } else {
        NONE
    };
    let steps = crate::bar_input::wheel_notches(key, wp);
    if steps == 0 {
        return; // part of a notch, from a touchpad
    }
    if !wins.is_empty() {
        return crate::wheel_window(&wins, steps);
    }
    if target == crate::bar_wheel::WheelTarget::Brightness {
        return crate::bar_wheel::add_brightness(hwnd, steps);
    }
    if !crate::bar_input::wheel_sets_volume(h, crate::opt(crate::Opt::WheelVolIcon) != 0) { return; }
    crate::status::add_volume(2 * steps);
    press(hwnd, VOL_I);
}
