//! Secondary bar click handling and WndProc.

use super::*;
use super::HOT;
use super::draw::paint;
use super::layout::*;
use super::layout::clock_w;
use super::layout::hit;

const PREVIEW_TIMER: usize = 0x2550; // the pointer has rested on a button

fn preview_target(hwnd: HWND, (on, hit): (HWND, i32)) -> Option<i32> {
    (on == hwnd && hit > 0).then_some(hit) // Start is 0 and tray and status items are negative
}

/// The previews of the windows behind the button the pointer rests on (#2550).
unsafe fn preview(hwnd: HWND) {
    let Some(h) = preview_target(hwnd, HOT.get()) else { return };
    if fly::any_open() {
        return;
    }
    let cx = at_monitor(hwnd, || if crate::mac_dock() { dock::button_cx(hwnd, h) } else { button_cx(hwnd, h) });
    if !cx.is_some_and(|cx| crate::thumbs::show_preview_on(hwnd, h, cx, wins_here(hwnd, h))) {
        crate::thumbs::hide_preview(); // another button's
    }
}

/// Start and the calendar open next to this bar instead of the primary one.
pub(super) unsafe fn panel(hwnd: HWND, kind: fly::Kind) {
    fly::toggle_click(kind);
    fly::move_to_bar(kind, hwnd, at_top());
}

/// The windows button `i` stands for on this bar.
pub(super) unsafe fn wins_here(hwnd: HWND, i: i32) -> Vec<HWND> {
    let mut wins = BTNS.with_borrow(|b| b.get(i as usize).map(|b| b.wins.clone())).unwrap_or_default();
    if crate::opt(crate::Opt::OwnMonitor) != 0 {
        wins.retain(|&w| MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
    }
    wins
}

pub(super) unsafe fn press_button(hwnd: HWND, i: i32, msg: u32, wp: WPARAM) {
    match i {
        NONE if msg == WM_LBUTTONDOWN => if fly::any_open() { fly::close(); },
        CLOCK if msg == WM_LBUTTONDOWN => panel(hwnd, fly::Kind::Cal),
        CHEV if msg == WM_LBUTTONDOWN => choose(hwnd),
        0 if msg == WM_LBUTTONDOWN => if !crate::start_program::open_chosen() { panel(hwnd, fly::Kind::Start) },
        1.. => {
            if msg == WM_LBUTTONDOWN && fly::any_open() { fly::close(); }
            if msg == WM_MBUTTONDOWN && crate::opt(crate::Opt::MidNew) == 2 { return; }
            if (shift_click(msg, wp) || (msg == WM_MBUTTONDOWN && crate::opt(crate::Opt::MidNew) == 1)) && let Some(button) = button_key(i) {
                launch_instance(button);
                return;
            }
            let wins = wins_here(hwnd, i);
            match msg {
                // several windows: honor GroupClick if set, otherwise cycle (the list menu belongs to the primary bar)
                WM_LBUTTONDOWN if wins.len() > 1 => {
                    clear_toggle();
                    if !crate::click_group(&wins) {
                        if let Some(w) = crate::buttons::next_in_group(&wins, GetForegroundWindow()) {
                            bring(w);
                        }
                    }
                }
                // idle here but maybe open elsewhere: launch, and never touch that monitor's windows
                WM_LBUTTONDOWN | WM_MBUTTONDOWN if wins.is_empty() && crate::opt(crate::Opt::OwnMonitor) != 0 => {
                    if msg == WM_LBUTTONDOWN {
                        let pin = BTNS.with_borrow(|b| b.get(i as usize).and_then(|b| b.pin));
                        if let Some(l) = pin.and_then(|p| PINS.with_borrow(|v| v.get(p).map(|x| x.lnk.clone()))) {
                            crate::open(&l);
                        }
                    }
                }
                WM_LBUTTONDOWN => click(i, true, false),
                WM_MBUTTONDOWN => click(i, false, true),
                _ => {}
            }
        }
        i if (TAPP..TAPP + 64).contains(&i) && msg == WM_LBUTTONDOWN => if fly::any_open() { fly::close(); },
        _ => {}
    }
}

/// Screen x (horizontal) or screen y (vertical) of the middle of button `i` on this bar, when the bar shows it.
unsafe fn button_cx(hwnd: HWND, i: i32) -> Option<i32> {
    let (mut r, mut b): (RECT, RECT) = (zeroed(), zeroed());
    if GetClientRect(hwnd, &mut r) == 0 || GetWindowRect(hwnd, &mut b) == 0 {
        return None;
    }
    let list = shown(hwnd);
    let slot = list.iter().position(|&x| x as i32 == i)?;
    let axis = if vert() { r.bottom } else { r.right };
    let (s0, slen) = *slots(axis, &list, right(hwnd).0.width()).get(slot)?;
    Some(if vert() { b.top } else { b.left } + s0 + slen / 2)
}

/// Right click on this bar: the primary bar's menus, opened next to this bar at the click. What the click hit is looked
/// up in this bar's real pixels; the menu is made by the rest of the bar and then moved here (`fly::move_menu`).
unsafe fn right_click(hwnd: HWND, x: i32, y: i32) {
    let (h, cx) = at_monitor(hwnd, || {
        let v = vert();
        let h = hit(hwnd, if v { y } else { x });
        let mut b: RECT = zeroed();
        GetWindowRect(hwnd, &mut b);
        let fallback = if v { b.top + y } else { b.left + x };
        let cx = match h {
            CLOCK => if v { b.bottom - right(hwnd).0.clock_w / 2 } else { b.right - clock_w() / 2 },
            0.. => button_cx(hwnd, h).unwrap_or(fallback),
            _ => fallback,
        };
        (h, cx)
    });
    let top = at_top();
    match h {
        NONE => fly::context_menu(cx),
        CHEV => return choose(hwnd),
        CLOCK => clock_menu(cx),
        0 => start_menu(cx),
        i if i > 0 => return app_menu_on(hwnd, i, Some((cx, hwnd, top))),
        _ => return, // a tray icon: its own menu comes from the icon itself on WM_RBUTTONUP
    }
    fly::move_menu(cx, hwnd, top);
}

pub(super) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
    if matches!(msg, WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN | WM_DESTROY) {
        tray::hover::leave(hwnd);
        KillTimer(hwnd, PREVIEW_TIMER);
    }
    if matches!(msg, WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN) { crate::thumbs::hide_preview(); }
    if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP) { drop_target::bar_press(msg == WM_LBUTTONDOWN); } // a held click of our own is no file drag
    // the pointer's position along the bar is in this bar's real pixels: the buttons are looked up at its monitor's own scale
    let over = || at_monitor(hwnd, || hit(hwnd, if vert() { y } else { x }));
    match msg {
        WM_PAINT => at_monitor(hwnd, || paint(hwnd)),
        WM_DROPFILES => {
            let hd = wp as HDROP;
            let mut pt: POINT = zeroed();
            // The point is in this bar's real pixels, but the shell's own verdict (DragQueryPoint's result) compares it with the
            // client size at another scale: on a 175 % monitor every drop was called "outside". Judge it by the real client size.
            DragQueryPoint(hd, &mut pt);
            let (h, inside) = at_monitor(hwnd, || {
                let mut r: RECT = zeroed();
                GetClientRect(hwnd, &mut r);
                (hit(hwnd, if vert() { pt.y } else { pt.x }), dropopen::inside(r.right, r.bottom, pt.x, pt.y))
            });
            // Only app buttons gain a drop handler here. Never pin a miss or a drop over this bar's tray.
            let files = if inside && button_key(h).is_some() { pins::dropped_files(hd) } else { Vec::new() };
            DragFinish(hd);
            if !files.is_empty() {
                pins::drop_files(hwnd, h, files);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_TIMER if wp == PREVIEW_TIMER => {
            KillTimer(hwnd, wp);
            preview(hwnd);
        }
        WM_TIMER if wp == dock::FOLLOW_TIMER => dock::follow(hwnd),
        WM_TIMER if wp == dock::FRAME_TIMER => {
            KillTimer(hwnd, wp);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_TIMER if wp == dock::EDGE_TIMER => update(BAR.load(Relaxed) as HWND),
        WM_TIMER if wp == dock::WALL_TIMER => dock::refresh(hwnd),
        WM_TIMER if wp == dock_anim::ANIM_TIMER => dock_anim::step(hwnd),
        WM_SETTINGCHANGE if wp == 0x14 && crate::mac_dock() => _ = SetTimer(hwnd, dock::WALL_TIMER, 700, None), // the wallpaper, once it is on screen
        WM_DISPLAYCHANGE if crate::mac_dock() => dock::refresh(hwnd),
        WM_MOUSEWHEEL if crate::mac_dock() => dock_mouse::wheel(hwnd, wp, lp),
        WM_LBUTTONUP if crate::mac_dock() => dock_mouse::release_at(hwnd, x),
        WM_LBUTTONDOWN | WM_MBUTTONDOWN if crate::mac_dock() => dock_mouse::press_at(hwnd, x, msg, wp),
        WM_RBUTTONDOWN if crate::mac_dock() => dock_mouse::right_click(hwnd, x),
        WM_RBUTTONUP if crate::mac_dock() => {}
        WM_MOUSEMOVE => {
            if crate::dim::amount(hwnd) > 0 {
                crate::dim::wake(BAR.load(Relaxed) as HWND);
            }
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let now = (hwnd, over());
            if HOT.replace(now) != now {
                tray::hover::leave(hwnd);
                SetTimer(hwnd, PREVIEW_TIMER, crate::bar_input::hover_ms(crate::opt(crate::Opt::PreviewDelay), false).0, None);
                // measured at this monitor's scale, as the bar is painted: the tip appears over the cell
                if crate::mac_dock() && (TAPP..TAPP + 64).contains(&now.1) {
                    // the dock's own slots: the chevron first, then the main bar's icons
                    if let Some((index, cell)) = dock::tray_cell(hwnd, now.1) {
                        tray::hover::start(hwnd, index, if index.is_none() { TAPP } else { NONE }, cell);
                    }
                } else if (TAPP..TAPP + 64).contains(&now.1) || matches!(now.1, CLOCK | CHEV) { at_monitor(hwnd, || {
                    let mut cr = RECT::default();
                    GetClientRect(hwnd, &mut cr);
                    let (side, shown) = right(hwnd);
                    if matches!(now.1, CLOCK | CHEV) {
                        let cell = match (now.1, vert()) {
                            (CLOCK, true) => RECT { top: cr.bottom - side.clock_w, bottom: cr.bottom - sc(6), ..cr },
                            (CLOCK, false) => RECT { left: cr.right - side.clock_w, right: cr.right - sc(6), ..cr },
                            (_, true) => { let top = side.tray_x(cr.bottom, 0); RECT { top, bottom: top + side.cell, ..cr } }
                            (_, false) => { let left = side.tray_x(cr.right, 0); RECT { left, right: left + side.cell, ..cr } }
                        };
                        tray::hover::start(hwnd, None, if now.1 == CHEV { TAPP } else { CLOCK }, cell);
                    } else {
                        let slot = (now.1 - TAPP) as usize;
                        let size = sc(tray::tray_px());
                        let cell = if vert() { vertical::tray_icon_bounds(cr, &side, slot, size) } else { tray_icon_bounds(cr, &side, slot, size) };
                        tray::hover::start(hwnd, shown.get(slot).copied(), NONE, cell);
                    }
                }); }
                InvalidateRect(hwnd, null(), 0);
            } else { tray::hover::moved(hwnd); }
        }
        WM_MOUSELEAVE => {
            HOT.set((null_mut(), NONE));
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONUP | WM_RBUTTONUP if (TAPP..TAPP + 64).contains(&over()) => {
            let k = (over() - TAPP) as usize;
            if let Some(&i) = right(hwnd).1.get(k) {
                let t = TAPPS.with_borrow(|t| t.get(i).map(|x| (x.hwnd, x.uid, x.cb, x.ver)));
                t.into_iter().for_each(|t| tray_click(t, msg == WM_LBUTTONUP));
            }
        }
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            let h = over();
            press_button(hwnd, h, msg, wp);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_MOUSEWHEEL => {
            let h = if HOT.get().0 == hwnd { HOT.get().1 } else { NONE };
            let wins = if h > 0 && crate::opt(crate::Opt::WheelWindow) != 0 { wins_here(hwnd, h) } else { Vec::new() };
            let split = crate::opt(crate::Opt::WheelBright) != 0;
            if wins.is_empty() && !split {
                return 0;
            }
            let mut r: RECT = zeroed();
            GetWindowRect(hwnd, &mut r);
            let target = crate::bar_wheel::wheel_target(x, y, r, vert(), split);
            let key = if !wins.is_empty() {
                h
            } else if target == crate::bar_wheel::WheelTarget::Brightness {
                crate::bar_wheel::WHEEL_BRIGHT_KEY
            } else {
                NONE
            };
            let steps = crate::bar_input::wheel_notches(key, wp);
            if steps == 0 {
                return 0;
            }
            if !wins.is_empty() {
                crate::wheel_window(&wins, steps);
            } else if target == crate::bar_wheel::WheelTarget::Brightness {
                crate::bar_wheel::add_brightness(hwnd, steps);
            } else if crate::bar_input::wheel_sets_volume(h, crate::opt(crate::Opt::WheelVolIcon) != 0) {
                crate::status::add_volume(2 * steps);
                crate::popups::show_vol_osd(BAR.load(Relaxed) as HWND);
            }
        }
        WM_RBUTTONDOWN => {
            clear_toggle();
            right_click(hwnd, x, y);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DPICHANGED => {
            clear_icons();
            sync();
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

#[cfg(test)]
#[test]
fn secondary_preview_targets_an_app_on_the_hovered_bar() {
    let bar = std::ptr::without_provenance_mut(1);
    let other = std::ptr::without_provenance_mut(2);
    assert_eq!(preview_target(bar, (bar, 1)), Some(1));
    assert_eq!(preview_target(bar, (other, 1)), None);
    for hit in [NONE, 0, CLOCK, CHEV, TAPP, TAPP + 1] {
        assert_eq!(preview_target(bar, (bar, hit)), None);
    }
}

