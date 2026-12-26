//! topbar flyouts: calendar, notification, network, Start, and power actions.

use super::*;

pub(super) fn needs_start_power_confirm(confirm_on: bool, mac: bool, armed: i32, p: u8) -> bool {
    if !confirm_on {
        return false;
    }
    if mac {
        matches!(p, 2 | 3 | 5) && armed != p as i32
    } else {
        true
    }
}

pub(super) unsafe fn run_panel_act(a: Act, rect: RECT, x: i32) {
    match a {
        Act::CalPrev | Act::CalNext => {
            let (mut y, mut m) = CAL.get();
            m += if a == Act::CalNext { 1 } else { -1 };
            (y, m) = if m < 1 { (y - 1, 12) } else if m > 12 { (y + 1, 1) } else { (y, m) };
            CAL.set((y, m));
        }
        Act::Note(id) => crate::notif::dismiss(id),
        Act::NoteOpen(id) => {
            crate::notif::mark_seen(id);
            if READING.get() == Some(id) {
                READING.set(None);
            } else if crate::notif::activate(id) {
                crate::notif::dismiss(id);
                close();
            } else {
                reset_note_scroll();
                READING.set(Some(id));
            }
        }
        Act::NoteClear => crate::notif::clear(),
        Act::CalToday => {
            let t = display_now();
            CAL.set((t.wYear as i32, t.wMonth as i32));
            SELDAY.set((0, 0, 0));
            REM_PAST.set(false);
        }
        Act::CalDay(d) => {
            let (y, m) = CAL.get();
            SELDAY.set((y, m, d));
            REM_PAST.set(false);
        }
        Act::RemEvery => {
            use crate::rem::Every;
            REM_PAST.set(false);
            REM_EVERY.set(match REM_EVERY.get() {
                Every::Once => Every::Day,
                Every::Day => Every::Week,
                Every::Week => Every::Month(0), // the picked day's number, once it is added
                Every::Month(_) => Every::Once,
            });
        }
        Act::StartScroll => {} // start_bar takes its presses
        Act::RemTime(choice) => quick_time::activate(choice),
        Act::RemAdd => {
            REM_PAST.set(false);
            rem_commit();
        }
        Act::RemDel(i) => {
            if let Some(r) = calendar_page().reminders.0.get(i) {
                crate::rem::remove(r);
            }
        }
        Act::Net(i) => match NETS.with_borrow(|n| n.get(i).map(|n| (n.connected, n.ways.len()))) {
            None | Some((true, _)) => {} // the card is information; its Disconnect button is the action
            Some((_, 2..)) => open_ctx(i, x, rect.bottom), // several adapters see it: the menu asks which one joins (#1572)
            _ => join_with(i, 0),
        },
        Act::NetOff(i) => {
            winrust_common::portal::clear();
            // only the clicked network's adapter: a second adapter keeps its connection (#1335)
            if let Some(g) = NETS.with_borrow(|n| disconnect_target(n, i)) {
                with_iface(&g, |h, g| _ = WlanDisconnect(h, g, null()));
            }
            CONNECTING.set(None);
            NOTE.set(t!("Отключено", "Disconnected", ar: "منقطع الاتصال", ja: "切断", pt: "Desconectado", zh: "已断开", es: "Desconectado", de: "Getrennt", fr: "Déconnecté", tr: "Bağlı değil", tw: "已中斷連線", uk: "Відключено").into());
            networks_changed();
        }
        Act::Portal => {
            if winrust_common::portal::open_current() {
                close();
            } else {
                NOTE.set(t!("Не удалось открыть страницу входа", "Could not open the login page", ar: "تعذّر فتح صفحة تسجيل الدخول", ja: "ログイン ページを開けませんでした", pt: "Não foi possível abrir a página de login", zh: "无法打开登录页面", cs: "Nepodařilo se otevřít přihlašovací stránku", es: "No se pudo abrir la página de inicio de sesión", de: "Anmeldeseite konnte nicht geöffnet werden", fr: "Impossible d’ouvrir la page de connexion", tr: "Giriş sayfası açılamadı", tw: "無法開啟登入頁面", ko: "로그인 페이지를 열 수 없습니다", uk: "Не вдалося відкрити сторінку входу").into());
            }
        }
        Act::Ctx(j) => {
            let Some((ssid, g, ..)) = CTX.take() else { return };
            let row = NETS.with_borrow(|n| row_of(n, &ssid, &g));
            match ctx_items(&ssid, &g).get(j as usize).map(|i| i.1) {
                Some(0) => {
                    if let Some(i) = row {
                        run_act(Act::Net(i), rect, x);
                    }
                }
                Some(1) => {
                    if let Some(i) = row {
                        run_act(Act::NetOff(i), rect, x);
                    }
                }
                Some(k @ CTX_WAY..) => {
                    if let Some(i) = row {
                        join_with(i, (k - CTX_WAY) as usize);
                    }
                }
                Some(2) => forget(&ssid),
                Some(3) => {
                    open(&wide("ms-settings:network-wifisettings"));
                    close();
                }
                _ => {}
            }
        }
        Act::App(i) => {
            if launch(i) {
                close();
            }
        }
        Act::StartLetter(i) => {
            let layout = start_layout(size(Kind::Start).0);
            let max_y = max_scroll_y(layout.content_h);
            if let Some(target) = rail_jump_target(&layout.rail, i, max_y) {
                SCROLL_Y.set(target);
                clear_tile_glide();
                BUSY.set(true); // next animation frame paints the new offset and refreshes the active letter
                InvalidateRect(FH.get(), null(), 0);
            }
        }
        Act::LetterHeader(_) => {
            toggle_start_letters();
        }
        Act::JumpLetter(i) => {
            jump_to_letter(size(Kind::Start).0, i);
        }
        Act::Fav(ai) => {
            let Some(app) = APPS.lock().unwrap().get(ai).cloned() else { return };
            if app.is_store {
                bump_name(&app.name);
            }
            open(&app.path);
            close();
        }
        Act::PinGroupBackdrop | Act::PinGroupCard => {
            close_pin_group(FH.get(), true);
        }
        Act::PinGroupTitle => {
            start_group_rename(FH.get(), rect, x);
        }
        Act::PinItem(idx) => {
            // In Win7 two-column Start, a pin item is a left-column row: open its app, or open its group card for a group.
            // Other Start layouts activate pins on mouse-up via activate_pin_item in finish_pin_drag.
            if crate::start_win7() {
                let item = lock_pins().items.get(idx).cloned();
                match item {
                    Some(crate::start_pins::StartItem::App(path)) => {
                        launch_path(&path);
                        close();
                    }
                    Some(crate::start_pins::StartItem::Group { .. }) => {
                        POWER_MENU.set(false);
                        open_pin_group_at(idx, rect);
                    }
                    None => {}
                }
            }
        }
        Act::PinGroupMember(_) => {}
        Act::PowerMenu => {
            // Two-column Win7 Start's shut-down arrow: open or close the power menu above the button.
            if crate::start_win7() {
                let (w, h) = size(Kind::Start);
                let open = !POWER_MENU.get() && win7::power_menu_rows(w, h, power_order().len()) > 0;
                POWER_MENU.set(open);
                CONFIRM.set(-1);
                OVER.set(None);
                if open {
                    close_pin_group(FH.get(), true);
                }
            }
        }
        Act::PowerMenuClose => {
            POWER_MENU.set(false);
            OVER.set(None);
        }
        Act::PowerNo => {
            CONFIRM.set(-1);
            OVER.set(None);
        }
        // lock, sleep, hibernate, restart, sign out, switch user and shut down ask first when confirmation is on
        Act::Power(p) | Act::PowerGo(p) => {
            if a == Act::Power(p) && needs_start_power_confirm(crate::power_confirm(), crate::start_mac(), CONFIRM.get(), p) {
                if !crate::start_mac() {
                    POWER_MENU.set(false);
                    OVER.set(None); // the question's buttons now sit where the icons were: no stale hover (and name hint) of the icon
                }
                CONFIRM.set(p as i32);
                return;
            }
            POWER_MENU.set(false);
            CONFIRM.set(-1);
            close();
            match p {
                0 => {
                    let _ = Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).creation_flags(NO_WINDOW).spawn();
                }
                1 => {
                    // on its own thread: the call returns only after wake-up
                    crate::shared::spawn(sleep_now);
                }
                // the macOS style with a Windows update waiting: the buttons say "Update and ...", and do that
                2 if update_at_power() && crate::mac::power_with_update(true) => {}
                3 if update_at_power() && crate::mac::power_with_update(false) => {}
                2 => {
                    let args = winrust_common::power::Action::Restart.shutdown_args().unwrap_or(&["/r", "/t", "0"]);
                    let _ = Command::new("shutdown").args(args).creation_flags(NO_WINDOW).spawn();
                }
                4 => {
                    let _ = Command::new("shutdown").arg("/h").creation_flags(NO_WINDOW).spawn();
                }
                5 => {
                    let _ = winrust_common::power::Action::SignOut.run();
                }
                6 => crate::switch_user(),
                _ => {
                    let args = winrust_common::power::Action::ShutDown.shutdown_args().unwrap_or(&["/s", "/t", "0"]);
                    let _ = Command::new("shutdown").args(args).creation_flags(NO_WINDOW).spawn();
                }
            }
        }
        _ => {}
    }
}
