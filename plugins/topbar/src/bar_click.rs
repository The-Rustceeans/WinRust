//! topbar: primary bar click dispatch.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

pub(crate) unsafe fn click(h: i32, left: bool, mid: bool) {
    liquid::note(&format!("click {h} left {left}"));
    if h <= 0 || !left || mid {
        clear_toggle();
    }
    match h {
        // the wide pill is a search field itself: typing goes into it, the results open over it (#228)
        SEARCH if left && lead_keys().iter().filter(|&&k| k == SEARCH).count() > 1 => {
            fly::toggle(fly::Kind::Start);
            let bar = BAR.load(Relaxed) as HWND;
            let (mut r, mut c): (RECT, RECT) = (zeroed(), zeroed());
            GetWindowRect(bar, &mut r);
            GetClientRect(bar, &mut c);
            if fly::is_open(fly::Kind::Start) {
                if let Some(x) = layout(c.right).lead_pos(SEARCH) {
                    fly::move_over_pill(r.left + x);
                }
            }
        }
        SEARCH if left => {
            // our search (rs-launcher listens for Alt+Space); without it the Start panel's own search
            let exe = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"rs-search\rs-launcher.exe")).filter(|p| p.is_file());
            if let Some(exe) = exe {
                if !open_launcher() {
                    // killed: restart it; faked Alt+Space opens the window menu (#291)
                    let _ = i18n::launch::program(&exe.to_string_lossy());
                    fly::toggle(fly::Kind::Start);
                }
            } else {
                fly::toggle(fly::Kind::Start);
            }
        }
        // virtual desktops (#83). Task View lives in explorer's shell: without it Win+Tab does nothing (#120), so the button
        // opens our window grid instead (the Alt+Tab one: click a card, arrows + Enter, Esc or the button again closes)
        TASKVIEW if left && !find_other("Shell_TrayWnd").is_null() => keys(&[VK_LWIN, VK_TAB]),
        // right click: the virtual desktops (#367). Windows' own shortcuts for them need Explorer, like Win+Tab above
        TASKVIEW if !left && !mid && !find_other("Shell_TrayWnd").is_null() => desktops_menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), TASKVIEW)),
        TASKVIEW if left => toggle_task_grid(),
        // left: the language picker; right: straight to the next one (Win+Space is explorer's, gone under rs-shell)
        LANG if left => lang_menu(BAR.load(Relaxed) as HWND),
        LANG => next_lang(BAR.load(Relaxed) as HWND, false),
        WIFI_I if left => if let Some(k) = tray_click_kind(WIFI_I, opt(Opt::ClassicFlyouts) != 0) { fly::toggle_click(k); },
        WIFI_I => match net_right_click(quick::has_wifi()) {
            NetRightClick::WifiFlyout => fly::toggle_click(fly::Kind::Wifi),
            NetRightClick::SettingsMenu => {
                // right click with no wireless adapter: only Network settings (like Windows 11's Ethernet icon)
                let items = vec![
                    fly::MItem::new(t!("Параметры сети", "Network settings", ar: "إعدادات الشبكة", ja: "ネットワーク設定", pt: "Configurações de rede", zh: "网络设置", es: "Configuración de red", de: "Netzwerkeinstellungen", fr: "Paramètres réseau", tr: "Ağ ayarları", tw: "網路設定", uk: "Параметри мережі", it: "Impostazioni di rete")),
                ];
                fly::menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), WIFI_I), None, items, |_| {
                    open(&wide("ms-settings:network"));
                });
            }
        },
        VOL_I if !left => {
            if mid {
                fly::output_menu(false);
            } else {
                fly::speaker_menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), VOL_I));
            }
        }
        DEV_I if !left => fly::toggle_click(fly::Kind::Bt),
        VOL_I | BAT_I | DEV_I => if let Some(k) = tray_click_kind(h, opt(Opt::ClassicFlyouts) != 0) { fly::toggle_click(k); },
        CLOCK | BELL if left => fly::toggle_click(fly::Kind::Cal), // the notifications are under the calendar
        CLOCK => clock_menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), CLOCK)), // right click: date and time and notifications (#126)
        SHOWDESK if left => winrust_common::desktop::toggle(),
        POW_R | POW_S | POW_H if left => power_click(h),
        POW_R => restart_menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), POW_R)),
        KEYB if left => fly::touch_keyboard(),
        TRASH if left => { open(&wide("shell:RecycleBinFolder")); }
        TRASH => {
            let items = vec![fly::MItem::new(t!("Очистить корзину", "Empty Recycle Bin", ar: "إفراغ سلة المحذوفات", ja: "ごみ箱を空にする", pt: "Esvaziar Lixeira", zh: "清空回收站", es: "Vaciar la Papelera", de: "Papierkorb leeren", fr: "Vider la Corbeille", tr: "Geri Dönüşüm Kutusunu boşalt", tw: "清理資源回收筒", ko: "휴지통 비우기", uk: "Очистити Кошик", it: "Svuota Cestino"))];
            fly::menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), TRASH), None, items, |_| {
                // Windows asks before it deletes; its own thread, a big bin takes a while
                crate::shared::spawn(|| _ = unsafe { windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW(null_mut(), null(), 0) });
            });
        }
        // WinRust Settings, as asked (#852); the bar's own settings are on right-click. Without it: the bar's.
        TOOLS if left => fly::toggle_click(fly::Kind::Tools),
        TOOLS => {}
        GEAR => match winrust_settings().map(|exe| i18n::launch::program(&exe.to_string_lossy())) {
            Some(true) => {}
            _ => bar_settings(),
        },
        TAPP..=-900 => {
            let slot = (h - TAPP) as usize;
            if slot == 0 {
                if left {
                    fly_toggle();
                } else if !mid {
                    fly_toggle(); // the ellipsis opens the complete tray list directly
                }
            } else if mid || (left && GetAsyncKeyState(VK_CONTROL as i32) < 0) {
                if let Some(k) = bar_idx().get(slot - 1).and_then(|&i| TAPPS.with_borrow(|t| t.get(i).map(|x| x.key.clone()))) {
                    toggle_shown(&k); // back into the flyout
                    fly_refresh();
                }
            } else {
                let ti = bar_idx().get(slot - 1).and_then(|&i| TAPPS.with_borrow(|t| t.get(i).map(|x| (x.hwnd, x.uid, x.cb, x.ver))));
                ti.into_iter().for_each(|ti| tray_click(ti, left));
            }
        }
        0 if left => if !start_program::open_chosen() { fly::toggle_click(fly::Kind::Start) },
        0 => start_menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), 0)),
        1.. => {
            if mid && opt(Opt::MidNew) == 2 { return; }
            if mid && opt(Opt::MidNew) == 1 {
                if let Some(button) = button_key(h) {
                    launch_instance(button);
                }
                return;
            }
            let (wins, pin) = BTNS.with_borrow(|b| b.get(h as usize).map(|b| (b.wins.clone(), b.pin))).unwrap_or_default();
            match (wins.first(), left) {
                // not running: launch the pinned app (a Store app may have updated since the pins were loaded)
                (None, true) => {
                    clear_toggle();
                    let launch = PINS.with_borrow_mut(|pins| pin.and_then(|i| pins.get_mut(i)).map(|p| {
                        if !p.file_manager {
                            p.target = fix_msix_pin(&p.lnk, &p.target).unwrap_or(std::mem::take(&mut p.target));
                        }
                        (p.file_manager, p.lnk.clone(), p.target.clone())
                    }));
                    if let Some((manager, lnk, target)) = launch {
                        if mac_dock() {
                            // the Mac's launch bounce, until the app's window shows up
                            if let Some(p) = pin {
                                mac::bounce(-(p as isize) - 1, false);
                            }
                        }
                        if manager {
                            here::expect(""); // a folder window
                            if let Some(exe) = file_manager::replacement() { open_file_manager(&exe, false); }
                        } else {
                            // a hidden main window is restored for apps that do not live in the tray (#1193); an app with
                            // a tray icon, a hidden helper or a Chromium/CEF frame is launched through its shortcut so it
                            // restores its own real window (#1787, #1405, #1607). Exception (#1948): when the hidden window
                            // is that tray app's real main window it is shown directly, because launching only forwards to
                            // the hidden instance and shows nothing.
                            let hidden = hidden_window_of(&target);
                            let tray = app_has_tray_icon(&target, 0);
                            if hidden_pin_action(hidden.is_some(), tray, hidden.is_some_and(|(_, tray_main)| tray_main)) == PinAction::ShowHidden {
                                if let Some((w, _)) = hidden {
                                    let cmd = if IsIconic(w) != 0 { SW_RESTORE } else { SW_SHOW };
                                    ShowWindowAsync(w, cmd); // never wait for a busy app on the bar's thread
                                    here::bring_here(w);
                                }
                            } else {
                                open(&lnk);
                            }
                        }
                    }
                }
                (Some(&w), false) => close_window(w), // right / middle click
                // several windows of one app: pick which one (the same list the right-click menu opens with)
                (Some(_), true) if wins.len() > 1 => {
                    clear_toggle();
                    if !click_group(&wins) {
                        let bar = BAR.load(Relaxed) as HWND;
                        if opt(Opt::MenuClick) != 0 || !thumbs::show_preview(h, tip_cx(&bar_layout(bar), h)) {
                            app_menu(bar, h); // (#358)
                        }
                    }
                }
                (Some(&w), true) => {
                    // like the Windows taskbar: the active app's button minimizes it, a minimized one restores, any other raises
                    let fg = GetForegroundWindow();
                    let active = fg == w || (
                        BTNS.with_borrow(|buttons| can_infer_active_window(fg, uncombine(), buttons))
                        && same_app_window(fg, w)
                    );
                    toggle_window(w, fg, active && IsIconic(fg) == 0);
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// A grouped button's cached list can miss a foreground window the app just made or swapped (#2211).
/// A window with its own button, including on another monitor, already belongs to that button.
fn can_infer_active_window(fg: HWND, uncombined: bool, buttons: &[Btn]) -> bool {
    !fg.is_null() && !uncombined && !buttons.iter().any(|b| b.wins.contains(&fg))
}

/// Whether `fg` is a window of the app the button's `w` stands for (#2211): the same executable and, when a
/// host process needs it to tell hosted apps apart, the same AppUserModelID — the rule the buttons group by
/// (`grouping::same_app`). Read fresh rather than from the button's cached list, which is what can lag.
unsafe fn same_app_window(fg: HWND, w: HWND) -> bool {
    grouping::same_app(&exe_of(fg), &win_meta(fg).0, &exe_of(w), &win_meta(w).0)
}

/// Which flyout a click on a system-tray icon opens.
/// When `classic` is true (Windows 10 style, #2709), Volume/Devices open `Kind::Volume`,
/// Network opens `Kind::Wifi`, and Battery still opens `Kind::Quick`.
pub(crate) fn tray_click_kind(slot: i32, classic: bool) -> Option<fly::Kind> {
    match slot {
        VOL_I | DEV_I => Some(if classic { fly::Kind::Volume } else { fly::Kind::Quick }),
        WIFI_I => Some(if classic { fly::Kind::Wifi } else { fly::Kind::Quick }),
        BAT_I => Some(fly::Kind::Quick),
        _ => None,
    }
}

#[cfg(test)]
mod tray_click_tests {
    use super::*;

    #[test]
    fn tray_click_dispatch_separates_flyouts_only_in_classic_mode() {
        for slot in [VOL_I, DEV_I, WIFI_I, BAT_I] {
            assert_eq!(tray_click_kind(slot, false), Some(fly::Kind::Quick));
        }
        assert_eq!(tray_click_kind(VOL_I, true), Some(fly::Kind::Volume));
        assert_eq!(tray_click_kind(DEV_I, true), Some(fly::Kind::Volume));
        assert_eq!(tray_click_kind(WIFI_I, true), Some(fly::Kind::Wifi));
        assert_eq!(tray_click_kind(BAT_I, true), Some(fly::Kind::Quick));
        assert_eq!(tray_click_kind(CLOCK, true), None);
        assert_eq!(tray_click_kind(NONE, false), None);
    }
}

#[cfg(test)]
mod window_click_tests {
    use super::*;

    fn button(w: HWND, mon: isize) -> Btn {
        Btn { pin: None, wins: vec![w], icon: null_mut(), mon, title: String::new() }
    }

    #[test]
    fn a_foreground_window_on_another_button_cannot_activate_this_one() {
        let clicked = 1usize as HWND;
        let foreground = 2usize as HWND;
        assert!(!can_infer_active_window(foreground, true, &[button(clicked, 0), button(foreground, 0)]));
        assert!(!can_infer_active_window(foreground, false, &[button(clicked, 0), button(foreground, 1)]));
    }

    #[test]
    fn only_grouped_buttons_can_infer_membership_of_unlisted_windows() {
        let foreground = 2usize as HWND;
        let buttons = [button(1usize as HWND, 0)];
        assert!(can_infer_active_window(foreground, false, &buttons));
        assert!(!can_infer_active_window(foreground, true, &buttons));
        assert!(!can_infer_active_window(null_mut(), false, &buttons));
    }
}
