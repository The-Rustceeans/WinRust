use crate::{app::*, single};
use native_windows_gui as nwg;
use std::rc::Rc;
use winapi::um::winuser::*;

fn sync_hotkey(hwnd: winapi::shared::windef::HWND) {
    use winrust_common::shortcuts::{get, Action};
    unsafe { UnregisterHotKey(hwnd, 1) };
    let s = get(Action::TaskmgrToggle);
    if !s.is_none() {
        unsafe { RegisterHotKey(hwnd, 1, s.mods | 0x4000 /* MOD_NOREPEAT */, s.vk) };
    }
}

fn xy(l: isize) -> (i32, i32) {
    ((l & 0xFFFF) as i16 as i32, ((l >> 16) & 0xFFFF) as i16 as i32)
}


pub(crate) fn run_loop(app: Rc<App>, show: bool) {
    // global hotkey (default Ctrl+Alt+T), changeable in rust-shortcuts
    let hwnd = app.win.handle.hwnd().unwrap();
    sync_hotkey(hwnd);
    winrust_common::shortcuts::allow_broadcast(hwnd as _); // this window may be elevated

    // второй запуск присылает это сообщение: показать окно вместо второго диспетчера задач
    let activate_msg = single::activate_message();
    let style_msg = winrust_common::style::msg();
    let taskbar_msg = crate::tray_icon::taskbar_created_message();
    if crate::sys::is_admin() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ChangeWindowMessageFilterEx, MSGFLT_ALLOW};
        if activate_msg != 0 {
            // A standard launch must be able to wake this elevated tray window.
            // Allow only the registered, payload-free show request on this HWND.
            unsafe { ChangeWindowMessageFilterEx(hwnd.cast(), activate_msg, MSGFLT_ALLOW, std::ptr::null_mut()) };
        }
        if style_msg != 0 {
            // Unelevated rust-settings / topbar broadcast WinRustStyleChanged; UIPI drops it otherwise (#2886).
            unsafe { ChangeWindowMessageFilterEx(hwnd.cast(), style_msg, MSGFLT_ALLOW, std::ptr::null_mut()) };
        }
        if taskbar_msg != 0 {
            unsafe { ChangeWindowMessageFilterEx(hwnd.cast(), taskbar_msg, MSGFLT_ALLOW, std::ptr::null_mut()) };
        }
    }

    let minimized = std::cell::Cell::new(false);
    let a = app.clone();
    let _raw = nwg::bind_raw_event_handler(&app.win.handle, 0x10000, move |hwnd, msg, w, l| -> Option<isize> {
        match msg {
            WM_PAINT => {
                a.paint(hwnd);
                Some(0)
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                a.refresh_system_theme();
                None
            }
            m if style_msg != 0 && m == style_msg => {
                winrust_common::style::reload();
                a.apply_theme();
                a.update_tray_meter();
                None
            }
            m if taskbar_msg != 0 && m == taskbar_msg => {
                a.restore_tray_icon();
                None
            }
            WM_ERASEBKGND => Some(1),
            WM_GETMINMAXINFO => unsafe {
                let mmi = &mut *(l as *mut MINMAXINFO);
                mmi.ptMinTrackSize = winapi::shared::windef::POINT { x: (860.0 * a.scale) as i32, y: (560.0 * a.scale) as i32 };
                Some(0)
            },
            WM_DISPLAYCHANGE => {
                single::ensure_on_screen(hwnd);
                a.update_tray_meter();
                None
            }
            WM_SIZE => {
                if w == SIZE_RESTORED {
                    single::ensure_on_screen(hwnd);
                }
                if minimized.replace(w == SIZE_MINIMIZED) && w != SIZE_MINIMIZED {
                    a.on_restored();
                }
                a.invalidate();
                None
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy(l);
                a.on_mouse_move(hwnd, x, y);
                None
            }
            WM_MOUSELEAVE => {
                a.on_mouse_leave();
                None
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy(l);
                a.on_lbutton_down(hwnd, x, y);
                Some(0)
            }
            WM_LBUTTONUP => {
                a.on_lbutton_up();
                None
            }
            WM_CAPTURECHANGED => {
                a.on_capture_lost();
                None
            }
            WM_RBUTTONUP => {
                let (x, y) = xy(l);
                a.on_rbutton_up(hwnd, x, y);
                Some(0)
            }
            WM_MOUSEWHEEL => {
                a.on_wheel(((w >> 16) & 0xFFFF) as i16);
                Some(0)
            }
            winrust_common::touch::WM_GESTURENOTIFY => unsafe {
                winrust_common::touch::allow_vertical_pan(hwnd as _);
                None
            },
            winrust_common::touch::WM_GESTURE => unsafe {
                if let Some(steps) = winrust_common::touch::vertical_pan_steps(hwnd as _, l, 24) {
                    if steps != 0 {
                        a.on_wheel((-steps).saturating_mul(120).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
                    }
                    Some(0)
                } else {
                    None
                }
            },
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                a.on_key(hwnd, w as u32, l & (1 << 30) != 0);
                None
            }
            WM_GETDLGCODE => Some(LIST_KEYS),
            WM_CONTEXTMENU if l as i32 == -1 => {
                a.on_menu_key(hwnd); // the menu key or Shift+F10; the right button opens its menu in WM_RBUTTONUP
                Some(0)
            }
            GATHERED => {
                a.on_gathered();
                Some(0)
            }
            STARTUP_READ => {
                a.on_startup_read();
                Some(0)
            }
            WM_TIMER if w == REPAINT_TIMER => unsafe {
                KillTimer(hwnd, w);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                Some(0)
            },
            WM_TIMER if w == TOAST_TIMER => {
                unsafe { KillTimer(hwnd, w) };
                a.ui.borrow_mut().toast = None;
                a.invalidate();
                Some(0)
            }
            WM_TIMER if w == 77 => {
                a.on_tip_timer(hwnd);
                Some(0)
            }
            WM_CTLCOLOREDIT => unsafe {
                // поле поиска: цвета как у плашки в шапке
                let Ok(ui) = a.ui.try_borrow() else { return None };
                let th = ui.th;
                winapi::um::wingdi::SetTextColor(w as _, th.text.c());
                winapi::um::wingdi::SetBkColor(w as _, th.panel.c());
                Some(a.edit_brush.get())
            },
            m if m == winrust_common::shortcuts::msg() => {
                winrust_common::shortcuts::reload();
                sync_hotkey(hwnd);
                a.invalidate();
                Some(0)
            }
            WM_HOTKEY if w == 1 => {
                a.show_window();
                Some(0)
            }
            m if activate_msg != 0 && m == activate_msg && w == 0 && l == 0 => {
                a.show_window();
                Some(0)
            }
            WM_SETCURSOR => {
                // над границей колонки — курсор «тянуть влево-вправо», иначе обычная стрелка от nwg
                let over = matches!(a.ui.try_borrow().map(|u| u.hit), Ok(Hit::ColResize(_)));
                if over {
                    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_SIZEWE)) };
                    Some(1)
                } else {
                    None
                }
            }
            _ => None,
        }
    })
    .unwrap();

    let a = app.clone();
    let _h = nwg::full_bind_event_handler(&app.win.handle, move |evt, data, handle| {
        use nwg::Event as E;
        match evt {
            E::OnWindowClose => {
                if let nwg::EventData::OnWindowClose(d) = data {
                    let (asked, to_tray) = { let c = &a.data.borrow().cfg; (c.tray_asked, c.to_tray) };
                    let to_tray = if asked { Some(to_tray) } else { a.ask_tray() };
                    if to_tray.is_none() {
                        d.close(false); // "Cancel": the window stays
                    } else if to_tray == Some(true) {
                        d.close(false);
                        a.save_settings();
                        a.win.set_visible(false);
                    } else {
                        a.quit();
                    }
                }
            }
            E::OnTimerTick => a.on_timer(),
            E::OnTextInput if handle == a.search.handle => a.on_search_changed(),
            E::OnMousePress(nwg::MousePressEvent::MousePressLeftUp) if handle == a.tray.handle => a.show_window(),
            E::OnContextMenu if handle == a.tray.handle => {
                let (x, y) = nwg::GlobalCursor::position();
                let items = a.tray_menu();
                if let Some(h) = a.win.handle.hwnd() {
                    if let Some(act) = a.show_menu(h, &items, x, y) {
                        a.do_act(act);
                    }
                }
            }
            _ => {}
        }
    });
    // Enter — запустить, Esc — закрыть: клавиши приходят в поле ввода, до окна они не доходят
    let a = app.clone();
    let _run_keys = nwg::bind_raw_event_handler(&app.run_input.handle, 0x10001, move |_hwnd, msg, w, _l| -> Option<isize> {
        match (msg, w) {
            (WM_GETDLGCODE, _) => Some(EDIT_KEYS), // or the message loop keeps Enter and Esc
            (WM_CHAR, 9 | 13 | 27) => Some(0),     // the box beeps at them
            (WM_KEYDOWN, 13) => {
                a.run_command();
                Some(0)
            }
            (WM_KEYDOWN, 27) => {
                a.close_run_dialog();
                Some(0)
            }
            _ => None,
        }
    })
    .unwrap();
    let a = app.clone();
    let _search_keys = nwg::bind_raw_event_handler(&app.search.handle, 0x10002, move |_, msg, w, _| -> Option<isize> {
        match (msg, w) {
            (WM_GETDLGCODE, _) => Some(EDIT_KEYS),
            (WM_CHAR, 9 | 13 | 27) => Some(0),
            (WM_KEYDOWN, _) => a.on_search_key(hwnd, w as u32).then_some(0),
            _ => None,
        }
    })
    .unwrap();
    if show {
        // Show only after theme and paint/GATHERED handlers are bound so the first frame paints immediately
        // while tick 1 runs in the background (#2298).
        app.win.set_visible(true);
        single::ensure_on_screen(hwnd);
        // started by a hotkey or another process: Windows may keep it behind the app in front (#272)
        winrust_common::fg::force(hwnd as _);
    }
    app.last_tick.set(std::time::Instant::now());
    app.tick();
    app.apply_speed(); // сохранённая частота обновления (в том числе «Приостановлено»)
    nwg::dispatch_thread_events();
}
