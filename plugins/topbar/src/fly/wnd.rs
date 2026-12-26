//! topbar flyouts: window procedure and lifecycle/async message dispatch.

use super::*;

pub(super) const FLY_DISMISS: u32 = WM_APP + 22;

thread_local! {
    static NOFG_HOOK: Cell<HHOOK> = const { Cell::new(null_mut()) };
}

unsafe fn point_in_window(w: HWND, pt: POINT) -> bool {
    if w.is_null() || IsWindowVisible(w) == 0 {
        return false;
    }
    // MSLLHOOKSTRUCT.pt is in physical per-monitor coordinates; query GetWindowRect in PMv2 to match.
    let ctx = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _);
    let mut r: RECT = zeroed();
    let ok = GetWindowRect(w, &mut r) != 0;
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(ctx);
    ok && pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

unsafe fn point_in_any_bar(pt: POINT) -> bool {
    point_in_window(BAR.load(Relaxed) as HWND, pt)
        || crate::second::bars().into_iter().any(|(b, _)| point_in_window(b, pt))
}

unsafe extern "system" fn nofg_mouse_hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 && l != 0 && matches!(w as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let hw = FH.get();
        if hw.is_null() || FLY.get().is_none() || GetForegroundWindow() == hw {
            unfocused_unwatch();
        } else {
            let pt = (*(l as *const MSLLHOOKSTRUCT)).pt;
            if !point_in_window(hw, pt) && !point_in_any_bar(pt) {
                unfocused_unwatch();
                PostMessageW(hw, FLY_DISMISS, 0, 0);
            }
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}

/// Fallback outside-click watcher used only when a flyout opens without acquiring foreground.
pub(super) unsafe fn unfocused_watch() {
    if NOFG_HOOK.get().is_null() {
        NOFG_HOOK.set(SetWindowsHookExW(WH_MOUSE_LL, Some(nofg_mouse_hook), GetModuleHandleW(null()), 0));
    }
}

pub(super) unsafe fn unfocused_unwatch() {
    let h = NOFG_HOOK.replace(null_mut());
    if !h.is_null() {
        UnhookWindowsHookEx(h);
    }
}

unsafe fn defer_close_for_drag(hw: HWND, k: Kind) -> bool {
    if k == Kind::Start && OPEN_PIN_GROUP.get().is_none() && GetAsyncKeyState(VK_LBUTTON as i32) < 0 {
        // Poll every 30ms so drag-onto-Start works while regular clicks dismiss right after mouse-up.
        SetTimer(hw, 6, 30, None);
        return true;
    }
    false
}

/// Dismisses an open flyout when foreground moves to another process (covers flyouts that never became active).
pub(crate) unsafe fn on_external_foreground() {
    if PREVIEW.load(Relaxed) || RECLAIM_TRIES.get() > 0 {
        return;
    }
    let hw = FH.get();
    let Some(k) = FLY.get() else { return };
    if hw.is_null() || GetForegroundWindow() == hw {
        return;
    }
    if !defer_close_for_drag(hw, k) {
        close();
    }
}

pub(super) unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hw);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let r = proc_at(hw, msg, wp, lp);
    SCALE.set(scale);
    r
}

/// The window of the panel or menu that is open.
pub(crate) fn open_window() -> Option<HWND> {
    FLY.get().map(|_| FH.get()).filter(|w| !w.is_null())
}

unsafe fn proc_at(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TIMER && wp == 3 {
        anim_step(hw); // also for the fading-out ghost window
        return 0;
    }
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCDESTROY {
        if hw == FH.get() || FH.get().is_null() {
            unfocused_unwatch();
        }
        if FLY_HW.load(Acquire) == hw as isize {
            FLY_HW.store(0, Release);
        }
        if GHOST.get().0 == hw {
            GHOST.set((null_mut(), 0, (0, 0)));
        }
        return DefWindowProcW(hw, msg, wp, lp);
    }
    let zombie_dismiss = matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_KEYDOWN | FLY_DISMISS)
        || (msg == WM_ACTIVATE && wp & 0xffff == 0);
    if hw != FH.get() {
        if hw != REPLACING.get() && IsWindowVisible(hw) != 0 && zombie_dismiss {
            if hw == GHOST.get().0 {
                if !should_fade_out(crate::mac(), winrust_common::motion::enabled()) {
                    kill_ghost();
                }
            } else {
                crate::liquid::forget(hw);
                DestroyWindow(hw);
            }
            return 0;
        }
        return DefWindowProcW(hw, msg, wp, lp); // ghost or a window still being created
    }
    let Some(k) = FLY.get() else {
        if IsWindowVisible(hw) != 0 && zombie_dismiss {
            close_now();
            return 0;
        }
        return DefWindowProcW(hw, msg, wp, lp);
    };
    if ((k == Kind::Start && GROUP_RENAME.with_borrow(|r| r.is_none())) || (k == Kind::Cal && cal_reminders_on()))
        && let Some(result) = ime::message(hw, msg, wp, lp)
    {
        return result;
    }
    let (x, y) = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32);
    match msg {
        msg if msg == winrust_common::fg::WM_FORCE => {
            winrust_common::fg::take_foreground(hw);
            return 0;
        }
        READS_READY => deliver_reads(hw, k),
        WIFI_CHANGED if matches!(k, Kind::Quick | Kind::Wifi) => {
            crate::read_wifi();
            networks_changed();
        }
        BT_CHANGED if k == Kind::Bt => bt_devices_changed(),
        BRIGHTNESS_CHANGED if k == Kind::Quick => {
            BRIGHT_READ.with_borrow_mut(ReadSlot::refresh);
            deliver_reads(hw, k);
        }
        RADIOS_CHANGED if matches!(k, Kind::Quick | Kind::Bt | Kind::Wifi) => {
            if crate::quick::take_radio_denied() {
                // the radio refused the switch, it was not lost: say so and show the page that holds the setting
                NOTE.set(t!("Windows не разрешает приложениям управлять радио, открываю параметры", "Windows does not let apps control radios, opening Settings", ar: "لا يسمح Windows للتطبيقات بالتحكم في أجهزة الراديو، جارٍ فتح الإعدادات", ja: "Windows がアプリによる無線の操作を許可していません。設定を開きます", pt: "O Windows não permite que aplicativos controlem os rádios, abrindo as Configurações", zh: "Windows 不允许应用控制无线电，正在打开设置", es: "Windows no permite que las aplicaciones controlen las radios; abriendo Configuración", de: "Windows lässt Apps die Funkgeräte nicht steuern, Einstellungen werden geöffnet", fr: "Windows n’autorise pas les applications à contrôler les radios, ouverture des Paramètres", tr: "Windows uygulamaların telsizleri denetlemesine izin vermiyor, Ayarlar açılıyor", tw: "Windows 不允許應用程式控制無線電，正在開啟設定", uk: "Windows не дозволяє програмам керувати радіомодулями, відкриваю параметри", pl: "System Windows nie pozwala aplikacjom sterować modułami radiowymi, otwieranie Ustawień").into());
                open(&wide("ms-settings:privacy-radios"));
                close();
                return 0;
            }
            if k == Kind::Bt {
                bt_devices_changed();
            }
            resize_state_panel(hw, k);
            InvalidateRect(hw, null(), 0);
        }
        WM_PAINT => paint(hw, k),
        WM_ERASEBKGND => return 1,
        WM_APP_ICON => {
            if !ICON_WAIT.replace(true) {
                SetTimer(hw, ICON_TIMER, 60, None);
            }
        }
        WM_TIMER if wp == START_PREVIEW_TIMER => {
            KillTimer(hw, START_PREVIEW_TIMER);
            // Once the user clicks Start, it is a normal interactive menu.
            if GetForegroundWindow() != hw { close(); }
        }
        WM_TIMER if wp == ICON_TIMER => {
            KillTimer(hw, ICON_TIMER);
            ICON_WAIT.set(false);
            if drain_ready_icons() {
                InvalidateRect(hw, null(), 0);
            }
        }
        WM_APP_APPS => {
            if wp == 1 && k == Kind::Start {
                // an uninstalled app's pins are gone: an open group or a drag may point at another tile now
                PINNED_GEN.set(PINNED_GEN.get().wrapping_add(1));
                sync_start_after_pin_change(true);
            }
            InvalidateRect(hw, null(), 0);
        }
        FLY_DISMISS => close(),
        WM_ACTIVATE if wp & 0xffff != 0 => unfocused_unwatch(),
        WM_ACTIVATE if wp & 0xffff == 0 && !PREVIEW.load(Relaxed) => {
            // A file drag that began elsewhere (desktop icon, folder window) deactivates this panel with the button still
            // down: keep Start open so the drop can land on it, and close once the button is up (timer 6).
            if defer_close_for_drag(hw, k) {
                return 0;
            } else if k == Kind::Start
                && crate::run::suppressing_stock_start()
                && (crate::run::is_stock_start(GetForegroundWindow()) || now_ms().saturating_sub(T0.get()) < 200)
            {
                RECLAIM_TRIES.set(8);
                SetTimer(hw, RECLAIM_TIMER, 15, None);
            } else {
                DEACT.set((Some(k), now_ms()));
                close();
            }
        }
        WM_TIMER if wp == 6 => {
            if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 {
                KillTimer(hw, 6);
                if GetForegroundWindow() != hw {
                    close();
                }
            }
        }
        WM_TIMER if wp == RECLAIM_TIMER => {
            if FLY.get() != Some(k) || FH.get() != hw {
                KillTimer(hw, RECLAIM_TIMER);
                RECLAIM_TRIES.set(0);
                return 0;
            }
            let fg = GetForegroundWindow();
            if fg == hw {
                KillTimer(hw, RECLAIM_TIMER);
                RECLAIM_TRIES.set(0);
            } else if (crate::run::is_stock_start(fg) || now_ms().saturating_sub(T0.get()) < 200) && RECLAIM_TRIES.get() > 0 {
                RECLAIM_TRIES.set(RECLAIM_TRIES.get() - 1);
                force_fg(hw);
            } else {
                KillTimer(hw, RECLAIM_TIMER);
                RECLAIM_TRIES.set(0);
                DEACT.set((Some(k), now_ms()));
                close();
            }
        }
        WM_DROPFILES => on_files(hw, wp as HDROP),
        WM_TIMER if wp == 2 => next_frame(hw),
        WM_TIMER if wp == CARET_TIMER_ID => {
            CARET_ON.set(!CARET_ON.get());
            InvalidateRect(hw, null(), 0);
        }
        WM_TIMER => {
            if k == Kind::Cal {
                if cal_notifs_on() { crate::notif::refresh(); }
                let changed = refresh_calendar();
                if changed { hover_calendar(hw); }
                if !changed && !cal_clock_on() { return 0; }
            }
            if k == Kind::Quick {
                QUICK_READ.with_borrow_mut(ReadSlot::request);
            }
            if k == Kind::Wifi && PASS.with_borrow(|p| p.is_none()) {
                NET_READ.with_borrow_mut(ReadSlot::request);
            }
            if k == Kind::Bt {
                BT_READ.with_borrow_mut(ReadSlot::request);
            }
            if matches!(k, Kind::Quick | Kind::Wifi | Kind::Bt) {
                deliver_reads(hw, k);
            }
            InvalidateRect(hw, null(), 0);
        }
        WM_MOUSELEAVE if k == Kind::Start => start_bar::left(hw),
        WM_CAPTURECHANGED => {
            end_group_rename_drag();
            cancel_pin_drag(false);
            start_bar::forget();
            TILE_GRAB.set(None); // the button came up elsewhere: the tile must not stay stuck to the pointer
            InvalidateRect(hw, null(), 0);
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP | WM_LBUTTONUP | WM_MOUSEWHEEL
            | winrust_common::touch::WM_GESTURENOTIFY | winrust_common::touch::WM_GESTURE => {
            if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP) {
                crate::here::pressed(hw);
            }
            return wnd_mouse::on_mouse(hw, msg, wp, lp, k, x, y);
        }
        WM_KEYDOWN | WM_CHAR => {
            return wnd_key::on_key(hw, msg, wp, lp, k);
        }
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}
