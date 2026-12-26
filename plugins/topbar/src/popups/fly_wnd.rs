//! Tray overflow flyout window procedure.

use super::*;
use super::overflow::*;
use super::vol_osd::hint_font;

pub(crate) unsafe fn tray_flyout_on_primary() -> bool {
    let w = TRAYFLY.get();
    !w.is_null() && IsWindowVisible(w) != 0 && FLY_OVER.get().0.is_null()
}

pub(crate) unsafe fn tray_flyout_on_bar(bar: HWND) -> bool {
    let w = TRAYFLY.get();
    !bar.is_null() && !w.is_null() && IsWindowVisible(w) != 0 && FLY_OVER.get().0 == bar
}

pub(crate) unsafe fn hide_tray_flyout_now() {
    let w = TRAYFLY.get();
    if !w.is_null() && IsWindowVisible(w) != 0 {
        hide_tray_flyout(w);
    }
}

pub(super) unsafe fn hide_tray_flyout(window: HWND) {
    let prev_bar = FLY_OVER.replace((null_mut(), 0)).0;
    tray::drag_cancel_from_capture(window);
    tray::hover::leave(window);
    FHOT.set(-1);
    TRAY_MENU_OWNER.set(0);
    TRAY_MENU_UNTIL.set(0);
    KillTimer(window, 1);
    ShowWindow(window, SW_HIDE);
    if prev_bar.is_null() { crate::fullscreen::keep_bar_awake(); } else { crate::second::keep_bar_awake(prev_bar); }
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        InvalidateRect(bar, null(), 0); // the bar's chevron turns with it
        second::invalidate();
    }
}

unsafe fn is_hidden_explorer_taskbar(w: HWND) -> bool {
    if IsWindowVisible(w) != 0 { return false; }
    let mut cls = [0u16; 32];
    let n = GetClassNameW(w, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
    matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

pub(crate) unsafe fn tray_foreground_changed(window: HWND, pid: u32) {
    let flyout = TRAYFLY.get();
    if window.is_null() || tray::drag_is_active() { return; }
    // some apps show their tray menu from a helper process, not the one that owns the icon (#1001)
    let grace = pid != 0 && window != flyout && now_ms() < TRAY_MENU_UNTIL.get();
    if grace {
        TRAY_MENU_UNTIL.set(0);
        TRAY_MENU_OWNER.set(pid);
        return;
    }
    let own_chrome = window == BAR.load(Relaxed) as HWND || second::is_bar(window) || window == HOST.get() || window == TIPWND.get() || window == thumbs::PVWND.get();
    let same_owner = pid != 0 && pid == TRAY_MENU_OWNER.get();
    if fullscreen::should_dismiss_tray_flyout(IsWindowVisible(flyout) != 0, window == flyout, own_chrome, is_hidden_explorer_taskbar(window), grace, same_owner) {
        hide_tray_flyout(flyout);
    }
}

pub(crate) unsafe extern "system" fn fly_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == winrust_common::fg::WM_FORCE {
        winrust_common::fg::take_foreground(hwnd);
        return 0;
    }
    if matches!(msg, WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE) && IsWindowVisible(hwnd) != 0 {
        fly_refresh();
    }
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            // drawn off screen first: painting every animation frame straight to the window flickered (#199)
            let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, r.right, r.bottom));
            let screen_bmp = SelectObject(dc, bmp);
            fill(dc, r, pal().line, fly_px(12));
            fill(dc, RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 }, pal().bg, fly_px(12));
            let over = over_idx();
            let cols = fly_cols(over.len());
            let dragging = tray::drag_is_dragging();
            let show_hint = show_fly_hint(over.len(), opt(Opt::NoTrayHint) != 0);
            TAPPS.with_borrow(|t| {
                for (n, &ix) in over.iter().enumerate() {
                    let ti = &t[ix];
                    let (x, y) = (fly_px(8) + (n % cols) as i32 * fly_px(FCELL), fly_px(8) + (n / cols) as i32 * fly_px(FCELL));
                    if tray::drag_is_dragging_overflow_slot(n) {
                        fill(dc, RECT { left: x + fly_px(3), top: y + fly_px(3), right: x + fly_px(FCELL) - fly_px(3), bottom: y + fly_px(FCELL) - fly_px(3) }, mix(pal().bg, pal().line, 0.55), fly_px(6));
                        continue;
                    }
                    if !dragging && FHOT.get() == n as i32 {
                        fill(dc, RECT { left: x, top: y, right: x + fly_px(FCELL), bottom: y + fly_px(FCELL) }, tray::hover::color(), fly_px(6));
                    }
                    if !ti.icon.is_null() {
                        // 16 logical px, the small-icon size apps make theirs for: any other size gets resampled and blurs
                        let r = tray::overflow_icon_bounds(n, cols);
                        let size = r.right - r.left;
                        icon_contrast::draw_tray(dc, r.left, r.top, ti.icon, size);
                        tray_attention(dc, ix, r.left, r.top, size);
                    }
                }
            });
            tray::paint_overflow_overlay(dc, r, cols, over.len());
            if show_hint {
                let f = hint_font(fly_px(12));
                let of = SelectObject(dc, f);
                SetBkMode(dc, TRANSPARENT as i32);
                let tip = fly_hint(over.is_empty());
                // the same footer band fly_size measured the hint wrapped into: below the icon grid (plus its pad gap), above the bottom pad (#677)
                let tr = if over.is_empty() {
                    RECT { left: fly_px(10), top: fly_px(4), right: r.right - fly_px(10), bottom: r.bottom - fly_px(4) }
                } else {
                    RECT { left: fly_px(10), top: fly_px(8) + over.len().div_ceil(cols) as i32 * fly_px(FCELL) + fly_px(8), right: r.right - fly_px(10), bottom: r.bottom - fly_px(4) }
                };
                winrust_common::dwrite::draw_text(dc, tip, tr, pal().dim, DT_LEFT | DT_NOPREFIX | DT_WORDBREAK);
                SelectObject(dc, of);
                DeleteObject(f);
            }
            BitBlt(wdc, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
            SelectObject(dc, screen_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            if tray::drag_move(hwnd, lp) {
                return 0;
            }
            let n = fly_cell_at(lp, over_idx().len());
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if FHOT.replace(n) != n {
                tray::hover::leave(hwnd);
                if n >= 0 {
                    let icons = over_idx();
                    let cell = tray::overflow_icon_bounds(n as usize, icons.len().min(6));
                    tray::hover::start(hwnd, icons.get(n as usize).copied(), NONE, cell);
                }
                InvalidateRect(hwnd, null(), 0);
            } else { tray::hover::moved(hwnd); }
            0
        }
        WM_MOUSELEAVE => {
            tray::hover::leave(hwnd);
            FHOT.set(-1);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => { tray::drag_cancel_from_capture(hwnd); 0 }
        WM_LBUTTONUP => {
            tray::drag_release(hwnd, lp);
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            tray::hover::leave(hwnd);
            if msg == WM_RBUTTONDOWN && tray::drag_is_active() {
                tray::drag_cancel();
                return 0;
            }
            tray::drag_cancel();
            let hidden = over_idx();
            let slot = fly_cell_at(lp, hidden.len());
            let cell = hidden.get(slot as usize).copied();
            if let Some(i) = cell {
                let (owner, cb, ver, key) = TAPPS.with_borrow(|icons| {
                    let t = &icons[i]; ((t.hwnd, t.uid, t.guid), t.cb, t.ver, t.key.clone())
                });
                // middle-click, or Ctrl+left for touchpads without a middle button
                if msg == WM_MBUTTONDOWN || (msg == WM_LBUTTONDOWN && GetAsyncKeyState(VK_CONTROL as i32) < 0) {
                    toggle_shown(&key);
                    fly_refresh();
                } else if msg == WM_LBUTTONDOWN {
                    TRAY_MENU_OWNER.set(0);
                    TRAY_MENU_UNTIL.set(0);
                    tray::drag_begin_overflow(hwnd, slot as usize, lp);
                } else {
                    let mut pid = 0;
                    GetWindowThreadProcessId(owner.0, &mut pid);
                    TRAY_MENU_OWNER.set(pid);
                    TRAY_MENU_UNTIL.set(now_ms() + 700);
                    tray_click((owner.0, owner.1, cb, ver), false);
                }
            }
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => {
            if tray::drag_is_active() {
                tray::drag_cancel();
            } else {
                hide_tray_flyout(hwnd);
            }
            0
        }
        WM_TIMER => {
            let (_, x, y) = TF_ANIM.get();
            let e = tf_progress(0);
            SetLayeredWindowAttributes(hwnd, 0, (255.0 * e) as u8, LWA_ALPHA);
            SetWindowPos(hwnd, null_mut(), x, y + tf_slide(e), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(hwnd, null(), 0);
            if e >= 1.0 {
                KillTimer(hwnd, 1);
            } else {
                winrust_common::frames::next(hwnd, 1);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

