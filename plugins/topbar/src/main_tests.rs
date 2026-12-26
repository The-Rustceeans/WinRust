//! topbar: unit tests split out of main.rs.

use super::*;

#[cfg(test)]
mod floating_bar_tests {
    use crate::{i18n::style::Side, Style};

    #[test]
    fn floating_bar_is_gated_by_autohide_and_bottom_edge() {
        assert!(super::floats(Style::Dock, Side::Bottom, false, false, false));
        assert!(super::floats(Style::Mac, Side::Bottom, false, false, false));
        assert!(!super::floats(Style::Dock, Side::Top, true, true, false));
        assert!(!super::floats(Style::Normal, Side::Bottom, false, true, false));
        assert!(!super::floats(Style::Normal, Side::Bottom, true, false, false));
        assert!(super::floats(Style::Normal, Side::Bottom, true, true, false));
        assert!(super::floats(Style::Tiling, Side::Bottom, true, true, false));
        assert!(!super::floats(Style::Normal, Side::Top, true, true, false));
        assert!(!super::floats(Style::Normal, Side::Left, true, true, false));
        assert!(!super::floats(Style::Normal, Side::Right, true, true, false));
    }

    #[test]
    fn the_floating_dock_option_floats_over_full_screen_windows() {
        // the separate option floats the bar without auto-hide: windows keep the whole screen, the bar lies over them
        assert!(super::floats(Style::Normal, Side::Bottom, false, false, true));
        assert!(super::floats(Style::Tiling, Side::Bottom, true, false, true));
        // sides other than the bottom edge never float, with or without the option
        assert!(!super::floats(Style::Normal, Side::Top, false, false, true));
        assert!(!super::floats(Style::Normal, Side::Left, false, false, true));
        assert!(!super::floats(Style::Normal, Side::Right, false, false, true));
    }
}


#[cfg(test)]
mod tray_flyout_tests {
    

    #[test]
    fn overflow_stays_open_for_icon_clicks_and_the_apps_menu() {
        use crate::*;

        let prior_all = tray::TEST_SHOW_ALL.replace(Some(false));
        unsafe {
            let create = || CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(),
                WS_POPUP | WS_VISIBLE, -28000, -26000, 96, 96, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let flyout = create();
            let owner = create();
            assert!(!flyout.is_null() && !owner.is_null());
            TRAYFLY.set(flyout);
            const CALLBACK: u32 = WM_APP + 16;
            TAPPS.set(vec![TIcon { hwnd: owner, uid: 7, guid: [0; 16], pid: 0, icon: null_mut(), cb: CALLBACK,
                ver: 0, hidden: false, standard_tip: false, tip: String::new(), key: "tray-test".into(), overflow_key: "7:tray-test".into() }]);
            let at = (sc(18) << 16 | sc(18)) as LPARAM;
            for (click, release) in [(WM_LBUTTONDOWN, WM_LBUTTONUP), (WM_RBUTTONDOWN, WM_RBUTTONUP)] {
                fly_proc(flyout, click, 0, at);
                if click == WM_LBUTTONDOWN { fly_proc(flyout, WM_LBUTTONUP, 0, at); }
                assert_ne!(IsWindowVisible(flyout), 0);
                let mut message = MSG::default();
                assert_ne!(PeekMessageW(&mut message, owner, CALLBACK, CALLBACK, PM_REMOVE), 0);
                assert_eq!(message.lParam as u32, click);
                assert_ne!(PeekMessageW(&mut message, owner, CALLBACK, CALLBACK, PM_REMOVE), 0);
                assert_eq!(message.lParam as u32, release);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(owner, &mut pid);
            tray_foreground_changed(owner, pid + 1); // the menu comes from a helper process (#1001)
            assert_ne!(IsWindowVisible(flyout), 0);
            fly_proc(flyout, WM_LBUTTONDOWN, 0, at);
            fly_proc(flyout, WM_LBUTTONUP, 0, at);
            tray_foreground_changed(owner, pid); // the app's window after a left click
            assert_eq!(IsWindowVisible(flyout), 0);
            ShowWindow(flyout, SW_SHOWNA);
            fly_proc(flyout, WM_RBUTTONDOWN, 0, at);
            tray_foreground_changed(owner, pid);
            assert_ne!(IsWindowVisible(flyout), 0);
            tray_foreground_changed(owner, 0); // a foreground change outside the app's menu
            assert_eq!(IsWindowVisible(flyout), 0);
            ShowWindow(flyout, SW_SHOWNA);
            fly_proc(flyout, WM_KEYDOWN, VK_ESCAPE as usize, 0);
            assert_eq!(IsWindowVisible(flyout), 0);
            TAPPS.set(Vec::new());
            TRAYFLY.set(null_mut());
            DestroyWindow(owner);
            DestroyWindow(flyout);
        }
        tray::TEST_SHOW_ALL.set(prior_all);
    }
}

#[cfg(test)]
mod appcommand_tests {
    use crate::*;

    #[test]
    fn decodes_appcommand_from_lparam_with_flags() {
        assert_eq!(appcommand_of((APPCOMMAND_MEDIA_PLAY_PAUSE as isize) << 16), APPCOMMAND_MEDIA_PLAY_PAUSE);
        assert_eq!(appcommand_of((APPCOMMAND_LAUNCH_APP2 as isize) << 16), APPCOMMAND_LAUNCH_APP2);
        // FAPPCOMMAND_MOUSE (0x8000) sets bit 31, which sign-extends on 64-bit LPARAM.
        let neg_lp = ((0x8000u32 | APPCOMMAND_MEDIA_NEXTTRACK) << 16) as i32 as LPARAM;
        assert_eq!(appcommand_of(neg_lp), APPCOMMAND_MEDIA_NEXTTRACK);
        let oem_lp = (((0x1000u32 | APPCOMMAND_MEDIA_PREVIOUSTRACK) << 16) | 0x0004) as i32 as LPARAM;
        assert_eq!(appcommand_of(oem_lp), APPCOMMAND_MEDIA_PREVIOUSTRACK);
    }
}

#[cfg(test)]
mod pin_match_tests {
    use crate::{pin_of_a_copy, pin_of_other_exe};

    #[test]
    fn windows_find_their_pin_across_exes() {
        let up = r"c:\users\a\appdata\local\discord\update.exe";
        let app = r"c:\users\a\appdata\local\discord\app-1.0.9002\discord.exe";
        assert!(pin_of_other_exe(up, "--processStart Discord.exe", "", app, ""));
        assert!(pin_of_other_exe(up, "--processStart=\"Discord.exe\"", "", app, ""));
        assert!(pin_of_other_exe(r"c:\users\a\appdata\local\discord\app-1.0.9001\discord.exe", "", "", app, ""));
        let phoenix = r"c:\users\a\appdata\local\discord\phoenix-2.0.101989\discord.exe"; // (#1742)
        assert!(pin_of_other_exe(app, "", "", phoenix, ""));
        assert!(pin_of_other_exe(up, "--processStart Discord.exe", "", phoenix, ""));
        assert!(pin_of_other_exe(r"c:\x\launcher.exe", "", "com.app", app, "com.app"));
        assert!(!pin_of_other_exe(up, "--processStart Slack.exe", "", app, ""));
        assert!(!pin_of_other_exe(r"c:\x\launcher.exe", "", "", app, ""));
        assert!(!pin_of_other_exe("", "", "", app, ""));
    }

    #[test]
    fn another_copy_of_the_pinned_program_joins_its_pin() {
        let name = |f: &str| match f {
            r"c:\desk\app\chat.exe" | r"c:\programs\chat\chat.exe" => "Chat",
            r"c:\a\launcher.exe" => "Game A",
            r"c:\b\launcher.exe" => "Game B",
            r"c:\a\tool.exe" | r"c:\b\tool.exe" => "tool", // the files name no product
            _ => "Same",
        }.to_string();
        assert!(pin_of_a_copy(r"c:\desk\app\chat.exe", r"c:\programs\chat\chat.exe", name));
        assert!(!pin_of_a_copy(r"c:\a\launcher.exe", r"c:\b\launcher.exe", name));
        assert!(!pin_of_a_copy(r"c:\a\tool.exe", r"c:\b\tool.exe", name));
        assert!(!pin_of_a_copy(r"c:\a\electron.exe", r"c:\b\electron.exe", name));
        assert!(!pin_of_a_copy(r"c:\a\javaw.exe", r"c:\b\javaw.exe", name));
        assert!(!pin_of_a_copy(r"c:\a\x.exe", r"c:\a\y.exe", name));
        assert!(!pin_of_a_copy("", "", name));
    }
}

#[cfg(test)]
mod bar_tests {
    #[test]
    fn grouped_overlay_keeps_a_copy_and_falls_back_when_cleared() {
        use crate::*;
        unsafe {
            let a = GetDesktopWindow();
            let b = GetShellWindow();
            let icon = LoadIconW(null_mut(), IDI_APPLICATION);
            assert!(!icon.is_null());
            set_overlay(a, icon);
            let first = overlay_for(&[a]);
            assert!(!first.is_null() && first != icon);
            if !b.is_null() && b != a {
                set_overlay(b, icon);
                assert_ne!(overlay_for(&[a, b]), first);
                set_overlay(b, null_mut());
                assert_eq!(overlay_for(&[a, b]), first);
            }
            set_overlay(a, null_mut());
            assert!(overlay_for(&[a]).is_null());
        }
    }

    #[test]
    fn attention_marker_only_paints_the_upper_right_of_an_alerting_icon() {
        use crate::*;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let screen = GetDC(null_mut());
            let bmp = CreateCompatibleBitmap(screen, 96, 96);
            ReleaseDC(null_mut(), screen);
            let old = SelectObject(dc, bmp);
            let original_scale = SCALE.get();
            for (size, scale, shift) in [(16, 1.0, 2), (24, 1.0, 3), (32, 1.0, 3), (48, 1.5, 4), (64, 1.0, 3), (64, 2.0, 6)] {
                SCALE.set(scale);
                PatBlt(dc, 0, 0, 96, 96, BLACKNESS);
                let x = 8 + size - size / 5 + shift;
                let y = 8 + size / 5 - shift;
                task_icon(dc, null_mut(), 8, 8, size, false, &[]);
                assert_eq!(GetPixel(dc, x, y), 0);
                task_icon(dc, null_mut(), 8, 8, size, true, &[]);
                assert_eq!(GetPixel(dc, x, y), BAD);
                assert_eq!(GetPixel(dc, 8 + size / 2, 8 + size / 2), 0);
                // At 64px and 100% scale the three pixels outside the icon are the rim.
                let edge = if size == 64 && scale == 1.0 { pal().bg } else { BAD };
                assert_eq!(GetPixel(dc, 8 + size, y), edge);
                assert_eq!(GetPixel(dc, x, 7), edge);
                assert_eq!(GetPixel(dc, 8 + size + shift, y), 0);
                assert_eq!(GetPixel(dc, x, 7 - shift), 0);
            }
            SCALE.set(original_scale);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }

    #[test]
    fn switcher_close_preserves_selection_until_the_window_closes() {
        use crate::*;
        use windows_sys::Win32::{
            System::{StationsAndDesktops::*, Threading::{GetCurrentProcessId, GetCurrentThreadId}},
            UI::{Accessibility::{SetWinEventHook, UnhookWinEvent}, Input::Ime::ImmDisableIME},
        };

        unsafe extern "system" fn app_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if msg == WM_CLOSE && GetWindowLongPtrW(hwnd, GWLP_USERDATA) == 0 { return 0; } // the app vetoes close
            DefWindowProcW(hwnd, msg, wp, lp)
        }

        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId());
            let desk_name = wide(&format!("WinRustCloseTest-{}", std::process::id()));
            let desk = CreateDesktopW(desk_name.as_ptr(), null(), null(), 0, DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS, null());
            assert!(!desk.is_null());
            assert_ne!(SetThreadDesktop(desk), 0);
            ImmDisableIME(GetCurrentThreadId()); // avoid msctfmonitor!UninitLocalMsCtfMonitor deadlock on teardown
            let hi = GetModuleHandleW(null());
            let (switcher_class, app_class) = (wide("WinRustTestSwitcher"), wide("WinRustTestCloseApp"));
            let classes: [(&[u16], WNDPROC); 2] = [(&switcher_class, Some(sw_proc)), (&app_class, Some(app_proc))];
            for (class, proc) in classes {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: proc, hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
            }
            let sw = CreateWindowExW(WS_EX_NOACTIVATE, switcher_class.as_ptr(), null(), WS_POPUP, 0, 0, 240, 100, null_mut(), null_mut(), hi, null());
            let app = || CreateWindowExW(0, app_class.as_ptr(), wide("Test app").as_ptr(), WS_POPUP | WS_VISIBLE | WS_MINIMIZEBOX, 30, 30, 200, 100, null_mut(), null_mut(), hi, null());
            let [pointed, selected] = [app(), app()];
            assert!([sw, pointed, selected].iter().all(|w| !w.is_null()));
            ShowWindow(pointed, SW_SHOWMINNOACTIVE);
            SWWND.set(sw);
            SW_MON.set(RECT { left: 0, top: 0, right: 1920, bottom: 1080 });
            SW.set((vec![pointed, selected], 1));
            SW_CARDS.set((vec![
                RECT { left: 10, top: 10, right: 100, bottom: 90 },
                RECT { left: 110, top: 10, right: 200, bottom: 90 },
            ], Vec::new()));
            ShowWindow(sw, SW_SHOWNOACTIVATE);
            crate::switcher_hover::reset(sw, None);

            let opt = &opt_vals()[Opt::NoAltHover as usize];
            let saved = opt.swap(1, Relaxed);
            let first_card = (50 << 16) | 50;
            SW_PT.set(Some(cursor()));
            SendMessageW(sw, WM_MOUSEMOVE, 0, first_card);
            assert!(SW_HOVER.get().is_none(), "a card appearing under a still mouse must not pick it");
            SW_PT.set(None);
            SendMessageW(sw, WM_MOUSEMOVE, 0, first_card);
            assert_eq!(SW_HOVER.get(), Some(0));
            assert_eq!(SW.with_borrow(|(_, i)| *i), 1);
            SendMessageW(sw, WM_MOUSELEAVE, 0, 0);
            assert!(SW_HOVER.get().is_none());
            opt.store(0, Relaxed);
            SendMessageW(sw, WM_MOUSEMOVE, 0, first_card);
            assert_eq!(SW.with_borrow(|(_, i)| *i), 1, "entering a card must not pick it at once");
            SendMessageW(sw, WM_TIMER, switcher_hover::SW_HOVER_TIMER, 0);
            assert_eq!(SW.with_borrow(|(_, i)| *i), 1, "the hover timer must wait its whole dwell");
            thread::sleep(std::time::Duration::from_millis(switcher_hover::HOVER_DWELL_MS + 30));
            SendMessageW(sw, WM_TIMER, switcher_hover::SW_HOVER_TIMER, 0);
            assert_eq!(SW.with_borrow(|(_, i)| *i), 0, "hover picks a card after the 0.2 s dwell");
            opt.store(1, Relaxed);
            alt_tab(false);

            let close = SW_CARDS.with_borrow(|(cards, _)| thumbs::close_rect(&cards[0]));
            let at_close = ((close.top + 2) << 16 | (close.left + 2)) as isize;
            let click_close = || {
                SendMessageW(sw, WM_MOUSEMOVE, 0, at_close);
                SendMessageW(sw, WM_LBUTTONDOWN, 0, at_close);
                SendMessageW(sw, WM_LBUTTONUP, 0, at_close);
            };
            let dispatch_close = |target| {
                let mut msg: MSG = zeroed();
                assert_ne!(PeekMessageW(&mut msg, target, WM_CLOSE, WM_CLOSE, PM_REMOVE), 0);
                DispatchMessageW(&msg);
            };
            click_close();
            dispatch_close(pointed);
            SW.with_borrow(|(wins, i)| assert_eq!((wins.as_slice(), *i), (&[pointed, selected][..], 1)));
            assert_ne!(IsIconic(pointed), 0, "requesting close must not restore the other window");
            wndproc(sw, ALT_UP, 2, 0); // Delete still requests close on the selected card.
            dispatch_close(selected);
            assert_ne!(IsWindowVisible(sw), 0);

            let hook = SetWinEventHook(0x8001, 0x8003, null_mut(), Some(win_event), GetCurrentProcessId(), GetCurrentThreadId(), 0);
            assert!(!hook.is_null());
            SetWindowLongPtrW(pointed, GWLP_USERDATA, 1);
            click_close();
            dispatch_close(pointed);
            assert_eq!(IsWindow(pointed), 0);
            let start = std::time::Instant::now();
            while SW.with_borrow(|(wins, _)| wins.len()) > 1 && start.elapsed().as_secs() < 2 {
                let mut msg: MSG = zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&msg); }
                thread::sleep(std::time::Duration::from_millis(10));
            }
            UnhookWinEvent(hook);
            SW.with_borrow(|(wins, i)| assert_eq!((wins.as_slice(), *i), (&[selected][..], 0)));
            assert_ne!(IsWindowVisible(sw), 0);

            opt.store(saved, Relaxed);
            alt_done(true);
            DestroyWindow(sw);
            DestroyWindow(selected);
            SWWND.set(null_mut());
            UnregisterClassW(app_class.as_ptr(), hi);
            UnregisterClassW(switcher_class.as_ptr(), hi);
            SetThreadDesktop(original); // best effort: fails while a system window (IME) is left on the thread, which ends here anyway
            CloseDesktop(desk);
        }
    }

    #[test]
    fn win_x_letters_sit_on_their_items() {
        let targets: Vec<&str> = super::WINX_TOOLS.iter().chain(super::WINX_POWER.iter()).map(|t| t.5).collect();
        assert_eq!(targets.len(), super::WINX_KEYS.len(), "an item without a letter (or a letter without an item)");
        let key = |to: &str| super::WINX_KEYS[targets.iter().position(|&t| t == to).unwrap()];
        // the letters Windows' own Win+X menu uses
        for (to, k) in [("mblctr.exe", "b"), ("ms-settings:appsfeatures", "f"), ("powercfg.cpl", "o"), ("eventvwr.msc", "v"), ("ms-settings:about", "y"),
            ("devmgmt.msc", "m"), ("ms-settings:network", "w"), ("diskmgmt.msc", "k"), ("compmgmt.msc", "g"), ("!term", "i"), ("taskmgr.exe", "t"),
            ("ms-settings:", "n"), ("shell:MyComputerFolder", "e"), ("!run", "r"), ("!desktop", "d"), ("!sleep", "us"), ("!hibernate", "uh"),
            ("!restart", "ur"), ("!shutdown", "uu")]
        {
            assert_eq!(key(to), k, "{to}");
        }
    }

    #[test]
    fn a_nudge_does_not_pick_an_alt_tab_card() {
        assert!(super::nudged((500, 300), (500, 300), 10)); // the switcher appeared under a still pointer
        assert!(super::nudged((500, 300), (507, 296), 10)); // the hand on the mouse while typing
        assert!(!super::nudged((500, 300), (512, 300), 10)); // a real move: the pointer picks
        assert!(!super::nudged((500, 300), (500, 280), 10));
    }

    #[test]
    fn an_overlay_of_a_tray_app_gets_no_button() {
        use crate::{app_style, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};
        const NOACTIVATE: u32 = 0x0800_0000;
        assert!(app_style(0), "an ordinary window");
        assert!(app_style(WS_EX_APPWINDOW));
        assert!(app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW), "a tool window that asks for a button");
        assert!(!app_style(WS_EX_TOOLWINDOW), "a plain tool window");
        assert!(!app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW | NOACTIVATE), "a full-screen layer that cannot be activated");
        assert!(app_style(NOACTIVATE), "no-activate alone is not a tool window: it keeps its button");
    }

    #[test]
    fn flyout_width_follows_the_grid_and_wraps_its_hint() {
        // 0 icons: no blank 38 px icon row above "No more icons"; the minimum three cells (3 * 38 + 16) set the width
        let (cols, w, h) = super::fly_dimensions(0, 20, 38, 8);
        assert_eq!((cols, w, h), (1, 130, 28));

        // 1 icon: still three cells wide, not the hint's old single-line width; the hint band is the wrapped height, so the panel grows downward instead (#677)
        let (cols, w, h) = super::fly_dimensions(1, 36, 38, 8);
        assert_eq!((cols, w, h), (1, 130, 90));

        // 2 icons: same width as one (the three-cell minimum), the height follows the single row
        let (cols, w, h) = super::fly_dimensions(2, 20, 38, 8);
        assert_eq!((cols, w, h), (2, 130, 74));

        // 7 icons: 6 columns x 2 rows; the grid width (6 * 38 + 16 = 244) is the width now
        let (cols, w, h) = super::fly_dimensions(7, 20, 38, 8);
        assert_eq!((cols, w, h), (6, 244, 112));
    }

    #[test]
    fn tray_menu_entries_deduplicate_by_process_key() {
        let got = super::dedup_tray_entries([
            ("openmausbot.exe".into(), String::new()),
            ("discord.exe".into(), "Discord".into()),
            ("OpenMausBot.exe".into(), "OpenMausBot".into()),
            ("discord.exe".into(), "Discord Helper".into()),
        ]);
        assert_eq!(got, vec![
            ("openmausbot.exe".into(), "OpenMausBot".into()),
            ("discord.exe".into(), "Discord".into()),
        ]);
    }

    #[test]
    fn work_area_fights_end() {
        let mut g = (0, 0);
        let ok: Vec<bool> = (0..5).map(|i| { let (n, ok) = super::drift_gate(g, 1000 + i); g = n; ok }).collect();
        assert_eq!(ok, [true, true, true, false, false]);
        assert!(super::drift_gate(g, 70_000).1);
    }

    #[test]
    fn maximized_rect_expands_when_work_area_reclaims_hidden_taskbar_strip() {
        use windows_sys::Win32::Foundation::RECT;
        let eq = |a: RECT, b: RECT| (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom);
        // Explorer temporarily carved 48 px off the right edge, then topbar restored 1920x1032
        let old = RECT { left: 0, top: 0, right: 1872, bottom: 1032 };
        let want = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        let cur = RECT { left: -8, top: -8, right: 1880, bottom: 1040 };
        assert!(eq(super::maximized_rect(cur, old, want, 8, 8, false), RECT { left: -8, top: -8, right: 1928, bottom: 1040 }));

        // Window still stuck at a lower fullscreen resolution (1280x1024 -> 1920x1080) expands on display change
        let old_res = RECT { left: -8, top: -8, right: 1240, bottom: 1032 };
        assert!(eq(super::maximized_rect(old_res, old, want, 8, 8, true), RECT { left: -8, top: -8, right: 1928, bottom: 1040 }));

        // Shrinking the bottom edge still trims without stretching an unrelated narrower right edge
        let full = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let narrow = RECT { left: -8, top: -8, right: 1000, bottom: 1088 };
        assert!(eq(super::maximized_rect(narrow, full, want, 8, 8, false), RECT { left: -8, top: -8, right: 1000, bottom: 1040 }));

        // Moving the bar from left to bottom expands left and trims bottom
        let left_bar = RECT { left: 60, top: 0, right: 1920, bottom: 1080 };
        let was_left = RECT { left: 52, top: -8, right: 1928, bottom: 1088 };
        assert!(eq(super::maximized_rect(was_left, left_bar, want, 8, 8, false), RECT { left: -8, top: -8, right: 1928, bottom: 1040 }));
    }

    #[test]
    fn trims_visible_top_overlap_without_removing_invisible_resize_border() {
        let screen = [0, 0, 1920, 1080];
        let work = [0, 60, 1920, 1080];
        let outer = [-9, -9, 1929, 1089];
        let fitted = [-9, 51, 1929, 1089];
        assert_eq!(super::trim_reserved_edges(outer, screen, screen, work), fitted);
        assert_eq!(super::trim_reserved_edges(fitted, work, screen, work), fitted);
        assert_eq!(super::trim_reserved_edges(outer, screen, screen, screen), outer);
    }

    #[test]
    fn trims_only_reserved_edges_on_a_secondary_monitor() {
        let screen = [-1920, -300, 0, 780];
        let work = [-1920, -300, 0, 732];
        let outer = [-1929, -309, 9, 789];
        assert_eq!(super::trim_reserved_edges(outer, screen, screen, work), [-1929, -309, 9, 741]);
    }

    #[test]
    fn frame_overhang_respects_borderless_and_custom_inset_windows() {
        use windows_sys::Win32::Foundation::RECT;
        let old = RECT { left: 0, top: 0, right: 1872, bottom: 1032 };
        let framed = RECT { left: -8, top: -8, right: 1880, bottom: 1040 };
        let flush = RECT { left: 0, top: 0, right: 1872, bottom: 1032 };
        assert_eq!(super::frame_overhang(super::WS_THICKFRAME, framed, old, 8, 8), (8, 8));
        assert_eq!(super::frame_overhang(0, framed, old, 8, 8), (0, 0));
        assert_eq!(super::frame_overhang(super::WS_THICKFRAME, flush, old, 8, 8), (0, 0));
    }

    #[test]
    fn magnet_picks_the_nearest_edge_within_reach() {
        let r = windows_sys::Win32::Foundation::RECT { left: 105, top: 50, right: 505, bottom: 350 };
        assert_eq!(super::magnet(r, &[100, 900], &[0, 1000], 14), (-5, 0)); // left edge to 100
        assert_eq!(super::magnet(r, &[512, 100], &[], 14), (-5, 0)); // 105->100 (5) beats 505->512 (7)
        assert_eq!(super::magnet(r, &[515], &[340], 14), (10, -10)); // right edge to 515, bottom to 340
        assert_eq!(super::magnet(r, &[130, 0], &[80], 14), (0, 0)); // nothing close enough
    }

    #[test]
    fn a_far_off_appbar_edge_goes_back_to_the_screen_edge() {
        assert_eq!(super::sane_edge(48, 1080), 48); // another bar below ours: stack above it
        assert_eq!(super::sane_edge(540, 1080), 0); // half the screen (#106)
        assert_eq!(super::sane_edge(-20, 1080), 0);
    }

    /// The clock cell is measured from the time and the date in the bar's own fonts, so the air around the block is the
    /// same in every language, and the date of a locale still fits (no ellipsis, no clipped slash).
    #[test]
    fn clock_cell_fits_every_locale() {
        use crate::*;
        const LOCALES: [(u32, &str); 5] = [(0x0409, "en-US"), (0x0419, "ru-RU"), (0x0411, "ja-JP"), (0x0416, "pt-BR"), (0x0804, "zh-CN")];
        unsafe {
            SCALE.set(2.0); // the 200 % case, the tightest one: everything else scales with it
            let [_, f_date, _, f_time] = bar_fonts(); // the fonts the bar paints the clock with
            let dc = CreateCompatibleDC(null_mut());
            for (locale, name, seconds) in LOCALES.into_iter().flat_map(|(l, n)| [(l, n, false), (l, n, true)]) {
                let (tm, dt) = clock_texts_of(locale, seconds);
                assert!(!tm.is_empty() && !dt.is_empty(), "{name}: empty clock");
                let (tw, dw) = (text_size(dc, f_time, &tm).0, text_size(dc, f_date, &dt).0);
                let w = clock_cell_w(tw, dw);
                assert!(tw <= w - 2 * sc(CLOCK_PAD), "{name}: the time {tm} does not fit its cell");
                assert!(dw <= w - 2 * sc(CLOCK_PAD), "{name}: the date {dt} does not fit its cell");
                assert!(w >= sc(CLOCK_MIN), "{name}: the cell is narrower than the minimum");
            }
            DeleteDC(dc);
        }
    }

    #[test]
    fn single_layout_indicator_has_a_compact_slot() {
        use crate::*;
        set_opt(Opt::NoLang, 0); // these tests are about the label being there
        let saved = LANG_LABEL.replace("ENG".to_string());
        assert_eq!(lang_slot(), SYS_LANG);
        LANG_LABEL.set("中".to_string());
        if !vert() { assert_eq!(lang_slot(), 28); }
        LANG_LABEL.set(saved);
    }

    /// The right group ends where its last icon ends: a wider slot was the hole between the volume icon and the clock
    /// (and a battery panel under a click on empty space).
    #[test]
    fn system_group_is_as_wide_as_it_draws() {
        use crate::*;
        if mac_dock() {
            return; // this PC runs the Oxid dock, which lays the group out by its symbols' ink (mac::status)
        }
        set_opt(Opt::NoLang, 0);
        set_opt(Opt::NoNet, 0);
        BAT.set((-1, false)); // a desktop: no battery in the group
        assert_eq!(sys_w(), SYS_LANG + SYS_WIFI + SYS_VOL + SYS_END);
        BAT.set((80, false));
        assert_eq!(sys_w(), SYS_LANG + SYS_WIFI + SYS_VOL + SYS_BAT + SYS_END);
        BAT.set((-1, false));
        set_opt(Opt::NoNet, 1);
        assert_eq!(sys_w(), SYS_LANG + SYS_VOL + SYS_END);
        set_opt(Opt::NoNet, 0);
    }

    #[test]
    fn borderless_games_count_as_fullscreen() {
        use crate::{RECT, covers_monitor};
        let m = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        assert!(covers_monitor(m, m, false, false, || None)); // plain borderless / exclusive fullscreen
        assert!(covers_monitor(m, m, true, false, || None)); // borderless window that kept its caption style
        // Minecraft (SDL_app): caption style, not maximized, sized one pixel past the monitor — still fullscreen
        assert!(covers_monitor(RECT { left: 0, top: 0, right: 1921, bottom: 1080 }, m, true, false, || None));
        assert!(!covers_monitor(RECT { left: -8, top: -8, right: 1928, bottom: 1088 }, m, true, true, || None)); // framed maximized window (#88)
        let framed_game = RECT { left: -8, top: -31, right: 1928, bottom: 1088 };
        assert!(covers_monitor(framed_game, m, true, false, || Some(m)));
        assert!(!covers_monitor(framed_game, m, true, false, || Some(RECT { bottom: 1032, ..m })));
        assert!(!covers_monitor(framed_game, m, true, true, || Some(m)));
        assert!(!covers_monitor(m, m, true, true, || None)); // a maximized window is never a game
        assert!(!covers_monitor(RECT { left: -8, top: -8, right: 1928, bottom: 1088 }, m, true, false, || None)); // same, IsZoomed false (#237)
        assert!(!covers_monitor(RECT { left: 0, top: 0, right: 1920, bottom: 1032 }, m, false, false, || None)); // leaves the bar's strip
    }

    #[test]
    fn a_middle_click_goes_round_the_monitors() {
        let m = [[0, 0, 1000, 1000], [1000, 0, 3000, 500]];
        assert_eq!(super::next_spot((500, 500), &m), Some((2000, 250)));
        assert_eq!(super::next_spot((2000, 250), &m), Some((500, 500)));
        assert_eq!(super::next_spot((500, 500), &m[..1]), None);
    }

    #[test]
    fn a_window_keeps_its_place_on_the_next_monitor() {
        let r = |l, t, rr, b| super::RECT { left: l, top: t, right: rr, bottom: b };
        let (a, b) = ([0, 0, 1920, 1080], [1920, 0, 3200, 1024]);
        assert_eq!(super::same_spot(r(100, 50, 900, 650), a, b), (2020, 50));
        assert_eq!(super::same_spot(r(1200, 600, 1900, 1070), a, b), (2500, 554)); // pulled in
        assert_eq!(super::same_spot(r(0, 0, 1920, 1080), a, b), (1920, 0)); // bigger than the monitor: its corner
    }

    #[test]
    fn slots_follow_the_hidden_buttons_and_start() {
        use crate::{SEARCH, TASKVIEW, slot_key};
        let row = |lead: &[i32], first, corner| (0..4).map(|i| slot_key(i, lead, first, corner)).collect::<Vec<_>>();
        assert_eq!(row(&[SEARCH, TASKVIEW], false, false), [SEARCH, TASKVIEW, 0, 1]);
        assert_eq!(row(&[SEARCH, TASKVIEW], true, false), [0, SEARCH, TASKVIEW, 1]);
        assert_eq!(row(&[SEARCH, TASKVIEW], true, true), [SEARCH, TASKVIEW, 1, 2]); // Start in the corner
        assert_eq!(row(&[TASKVIEW], false, false), [TASKVIEW, 0, 1, 2]);
        assert_eq!(row(&[], true, false), [0, 1, 2, 3]);
        assert_eq!(row(&[], false, true), [1, 2, 3, 4]);
    }

    #[test]
    fn pinned_and_running_items_can_be_reordered_together() {
        use crate::DragButton::{Pin, Window};
        let mut items = vec![Pin(vec![1]), Window(42), Pin(vec![2])];
        assert!(super::move_item(&mut items, 0, 1));
        assert!(matches!(items.as_slice(), [Window(42), Pin(_), Pin(_)]));
        assert!(super::move_item(&mut items, 2, 0));
        assert!(matches!(items.as_slice(), [Pin(_), Window(42), Pin(_)]));
    }
    #[test]
    fn drag_accepts_gaps_and_edges_without_targeting_start() {
        assert_eq!(super::drag_slot(208, 100, 40, 4, 5, 400, 1), Some(1));
        assert_eq!(super::drag_slot(232, 100, 40, 4, 5, 400, 1), Some(2));
        assert_eq!(super::drag_slot(399, 100, 40, 4, 5, 400, 1), Some(4));
        assert_eq!(super::drag_slot(400, 100, 40, 4, 5, 400, 1), None);
        // search and Task View before Start: the first button after Start is three slots in
        assert_eq!(super::drag_slot(100 + 3 * 44, 100, 40, 4, 5, 400, 2), Some(1));
    }
    #[test]
    fn network_icon_state() {
        use crate::{INET, Link, WIFI, WIRED, arcs_lit, net};
        let at = |q: i32, inet: bool, wired: bool| {
            WIFI.set(q);
            INET.set(inet);
            WIRED.set(wired);
            net()
        };
        assert!(at(80, true, false) == Link::Wifi(80));
        assert!(at(80, false, false) == Link::NoInternet(80)); // wifi without a way out: the warning icon
        assert!(at(-1, true, false) == Link::Cable);
        assert!(at(-1, false, false) == Link::Offline); // nothing at all: the crossed-out wifi icon
        assert!(at(80, true, true) == Link::Cable); // a cable in use outranks connected wifi (#555)
        assert_eq!((arcs_lit(0), arcs_lit(40), arcs_lit(100)), (1, 2, 3));
    }

    #[test]
    fn network_right_click_opens_wifi_only_when_wireless_present() {
        assert_eq!(super::net_right_click(true), super::NetRightClick::WifiFlyout);
        assert_eq!(super::net_right_click(false), super::NetRightClick::SettingsMenu);
    }

    #[test]
    fn file_manager_windows_belong_to_the_file_explorer_pin() {
        use crate::as_pinned_exe;
        let (rx, ex) = (r"c:\program files\rust-explorer\rust-explorer.exe", r"c:\windows\explorer.exe");
        assert_eq!(as_pinned_exe(rx, ex, true), ex); // the pin the user clicks gets the windows
        assert_eq!(as_pinned_exe(rx, ex, false), rx); // no such pin: the file manager's own pin keeps them
        assert_eq!(as_pinned_exe(r"c:\tools\other.exe", ex, true), r"c:\tools\other.exe");
    }

    #[test]
    fn bar_fonts_key_changes_with_icon_size() {
        let a = super::bar_fonts_key(1.0, "Segoe UI Variable", "Segoe Fluent Icons", 60);
        let b = super::bar_fonts_key(1.0, "Segoe UI Variable", "Segoe Fluent Icons", 100);
        assert_ne!(a, b);
    }

    #[test]
    fn mix_blends() {
        assert_eq!(super::mix(super::rgb(0, 0, 0), super::rgb(200, 100, 50), 0.0), super::rgb(0, 0, 0));
        assert_eq!(super::mix(super::rgb(0, 0, 0), super::rgb(200, 100, 50), 1.0), super::rgb(200, 100, 50));
        assert_eq!(super::mix(super::rgb(0, 0, 0), super::rgb(200, 100, 50), 0.5), super::rgb(100, 50, 25));
    }

    #[test]
    fn msix_family_from_package_path() {
        let f = super::msix_family(r"C:\Program Files\WindowsApps\Claude_5.11492.5.0_x64__pzs8sxrjxfjjc\app\claude.exe");
        assert_eq!(f, Some(("claude_pzs8sxrjxfjjc".into(), r"app\claude.exe".into())));
        assert_eq!(super::msix_family(r"C:\Program Files\Steam\steam.exe"), None);
    }

    #[test]
    fn stale_claude_pin_resolves_to_installed_version() {
        // real system check: skipped where the Claude package is not installed (CI)
        let old = r"c:\program files\windowsapps\claude_5.11492.5.0_x64__pzs8sxrjxfjjc\app\claude.exe";
        let Some((fam, _)) = super::msix_family(old) else { panic!() };
        let mut n = 0u32;
        let mut len = 0u32;
        unsafe { windows_sys::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily(super::wide(&fam).as_ptr(), &mut n, std::ptr::null_mut(), &mut len, std::ptr::null_mut()) };
        if n == 0 {
            return;
        }
        let tmp = std::env::temp_dir().join("topbar-msix-test.lnk");
        let _ = std::fs::remove_file(&tmp);
        unsafe {
            use windows::Win32::System::Com::*;
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let sl: windows::Win32::UI::Shell::IShellLinkW = CoCreateInstance(&windows::Win32::UI::Shell::ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            sl.SetPath(windows::core::PCWSTR(super::wide(old).as_ptr())).unwrap();
            windows::core::Interface::cast::<IPersistFile>(&sl).unwrap().Save(windows::core::PCWSTR(super::wide(&tmp.to_string_lossy()).as_ptr()), true).unwrap();
            let lnk = super::wide(&tmp.to_string_lossy());
            let new = super::fix_msix_pin(&lnk, old).expect("re-pointed");
            assert!(std::path::Path::new(&new).exists() && new.ends_with(r"\app\claude.exe"), "{new}");
            assert_eq!(super::lnk_target(&lnk), new);
        }
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod env_tests {
    #[test]
    fn expands_known_variables_only() {
        let windir = std::env::var("windir").unwrap();
        assert_eq!(super::expand_env(r"%windir%\explorer.exe"), format!(r"{windir}\explorer.exe"));
        assert_eq!(super::expand_env(r"%no_such_var_x%\a.exe"), r"%no_such_var_x%\a.exe");
        assert_eq!(super::expand_env("100% sure"), "100% sure");
    }
}

#[cfg(test)]
mod restore_rect_tests {
    use crate::*;

    #[test]
    fn maximized_restore_rect_fits_under_a_top_bar() {
        let m = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let work = workspace(RECT { top: 40, ..m }, m);
        let mut n = RECT { left: -8, top: -8, right: 1928, bottom: 1088 };
        assert!(clamp_rect(&mut n, work));
        assert_eq!((n.left, n.top, n.right, n.bottom), (0, 0, 1920, 1040));
        assert!(!clamp_rect(&mut n, work));
    }
}

#[cfg(test)]
mod mark_color_tests {
    #[test]
    fn colours_file_skips_bad_lines() {
        let m = super::parse_mark_colors("c:\\a\\x.exe\tFF0000\nbroken\n\t00FF00\nc:\\y.exe\tGGGGGG\nc:\\z.exe\t1000000\n");
        assert_eq!(m.len(), 1);
        assert_eq!(m.get("c:\\a\\x.exe"), Some(&0xFF0000));
    }
}

#[cfg(test)]
mod pill_tests {
    #[test]
    fn the_pill_shows_the_end_of_a_long_query() {
        assert_eq!(super::pill_text("paint"), "paint|");
        assert_eq!(super::pill_text("abcdefghijklmnopqrstuvwxyz"), "klmnopqrstuvwxyz|");
    }
}

#[cfg(test)]
mod monitor_tests {
    use crate::*;

    #[test]
    fn each_bar_gets_its_own_windows() {
        let h = |n: usize| n as HWND;
        let b = |pin, wins: Vec<HWND>| Btn { pin, wins, icon: null_mut(), mon: 0, title: "win".into() };
        // window numbers double as their monitor: 1 = primary, 2 = the other one
        let (out, primary) = by_monitor(vec![b(None, vec![]), b(Some(0), vec![h(2)]), b(None, vec![h(1), h(2)])], 1, |w| w as isize);
        let got: Vec<(isize, usize, &str)> = out.iter().map(|b| (b.mon, b.wins.len(), b.title.as_str())).collect();
        assert_eq!(primary, 3); // Start, the idle pin, the loose app
        assert_eq!(got, [(0, 0, "win"), (0, 0, "win"), (0, 1, "win"), (2, 1, "win"), (2, 1, "win")]);
    }

    #[test]
    fn compute_widths_expands_labels_and_shrinks_under_crowding() {
        // Plenty of room: compact buttons stay icon_max (44), labeled buttons take label_max (160)
        assert_eq!(super::compute_widths(1000, 4, 3, 2, 16, 44, 160, false), (44, 160));
        // Moderate crowding: compact stays 44, labeled shrinks proportionally to fit
        assert_eq!(super::compute_widths(350, 4, 3, 2, 16, 44, 160, false), (44, 101));
        // Heavy crowding: both compact and labeled shrink together down to icon_min
        assert_eq!(super::compute_widths(150, 4, 3, 2, 16, 44, 160, false), (26, 26));
        assert_eq!(super::compute_widths(60, 4, 3, 2, 16, 44, 160, false), (16, 16));
        // A content-fit bar keeps natural button widths while its row fits left of the tray ...
        assert_eq!(super::compute_widths(468, 4, 3, 2, 16, 44, 160, true), (44, 160));
        // ... and compresses once it does not (#1915): a bar capped by the screen kept its natural widths, so its
        // last buttons were painted under the tray icons instead of shrinking.
        assert_eq!(super::compute_widths(150, 4, 3, 2, 16, 44, 160, true), (26, 26));
        assert_eq!(super::compute_widths(60, 4, 3, 2, 16, 44, 160, true), (16, 16));
    }

    #[test]
    fn a_content_fit_row_never_runs_past_the_tray() {
        // #1915: never-combine plus a content-fit bar. Whatever the room left of the tray, the row has to fit in it.
        for avail in [96, 150, 300, 467, 468, 1000] {
            let (bw, lw) = super::compute_widths(avail, 4, 3, 2, 16, 44, 160, true);
            let row = 3 * bw + 2 * lw + 4 * 4;
            assert!(row <= avail, "avail {avail}: a row of {bw}/{lw} px is {row} px wide");
        }
    }

}

#[cfg(test)]
mod smart_hide_tests {
    #[test]
    fn only_a_window_under_the_bar_hides_it() {
        let bar = [0, 1032, 1920, 1080];
        assert!(super::in_the_way("Notepad", true, [-8, -8, 1928, 1040], bar));
        assert!(super::in_the_way("Notepad", false, [100, 600, 700, 1050], bar));
        assert!(!super::in_the_way("Notepad", false, [100, 100, 700, 900], bar));
        assert!(!super::in_the_way("RustExplorer", false, [0, 0, 1920, 1080], bar)); // the desktop
        assert!(super::in_the_way("RustExplorer", true, [0, 0, 1920, 1080], bar)); // a maximized file manager
        assert!(!super::in_the_way("Progman", false, [0, 0, 1920, 1080], bar));
    }
}

#[cfg(test)]
mod opacity_tests {
    use crate::*;

    #[test]
    fn only_the_background_fades() {
        let bg = 0x0064_3210;
        assert_eq!(composite_pixel(bg, bg, 128), 0x8032_1908);
        assert_eq!(composite_pixel(bg, 0x00FF_FFFF, 128), 0xFFFF_FFFF); // text
        assert_eq!(composite_pixel(bg, 0xFF10_2030, 128), 0xFF10_2030); // an icon pixel
    }

    /// The snapshot buffer is kept across paints: refilled each frame, never leaving stale pixels or a wrong length.
    #[test]
    fn the_background_snapshot_reuses_its_buffer() {
        unsafe {
            let mut pixels = vec![0xFF12_3456u32; 40 * 20]; // a stand-in back buffer with alpha set
            let bits = pixels.as_mut_ptr();
            let mut buf = Vec::new();
            background(bits, 40, 20, &mut buf);
            assert_eq!(buf.len(), 40 * 20);
            assert!(buf.iter().all(|&p| p == 0x0012_3456)); // alpha masked, colour kept
            assert!(pixels.iter().all(|&p| p & 0xFF00_0000 == 0)); // masked in the back buffer too
            pixels.fill(0xFFAB_CDEF); // the pixels of a later frame
            background(bits, 40, 20, &mut buf);
            assert!(buf.iter().all(|&p| p == 0x00AB_CDEF)); // refilled, not the first frame's
            background(bits, 20, 10, &mut buf); // a smaller bar into the same, roomier buffer
            assert_eq!(buf.len(), 20 * 10);
            assert!(buf.iter().all(|&p| p == 0x00AB_CDEF));
        }
    }

    /// Heap-profiles the background snapshot the way the bar takes it every frame: the reused buffer (new, as
    /// BG_SNAP does) against the old per-frame `to_vec()`. dhat allows only one profiler at a time, so run it alone:
    ///   cargo test -p topbar --features dhat bench_background_allocs -- --ignored --nocapture
    #[cfg(feature = "dhat")]
    #[test]
    #[ignore]
    fn bench_background_allocs() {
        unsafe {
            let class = wide("STATIC");
            let w = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 8, 8, null_mut(), null_mut(), null_mut(), null());
            assert!(!w.is_null());
            let wdc = GetDC(w);
            let (width, height, frames) = (1920i32, 48i32, 100usize); // a 1080p-wide bar, 100 frames
            let (bmp, bits) = back_buffer(wdc, width, height, true);
            assert!(!bits.is_null());

            let _profiler = dhat::Profiler::builder().testing().build();

            // NEW: one buffer reused across frames, exactly as BG_SNAP does in the paint path
            let mut buf = Vec::new();
            let before = dhat::HeapStats::get();
            for _ in 0..frames {
                background(bits, width, height, &mut buf);
            }
            std::hint::black_box(&buf);
            let after_new = dhat::HeapStats::get();

            // OLD: every frame allocated a fresh screen-sized Vec, as background() used to
            for _ in 0..frames {
                let px = std::slice::from_raw_parts(bits, (width * height) as usize);
                std::hint::black_box(px.to_vec());
            }
            let after_old = dhat::HeapStats::get();

            let frame_bytes = (width * height) as u64 * 4;
            let (new_a, new_b) = (after_new.total_blocks - before.total_blocks, after_new.total_bytes - before.total_bytes);
            let (old_a, old_b) = (after_old.total_blocks - after_new.total_blocks, after_old.total_bytes - after_new.total_bytes);
            println!("\n=== background() snapshot: {}x{} bar ({} B/frame) x {} frames ===", width, height, frame_bytes, frames);
            println!("NEW (reuse buffer): {:>4} allocs, {:>9} B total - one {} B buffer kept alive", new_a, new_b, frame_bytes);
            println!("OLD (to_vec/frame): {:>4} allocs, {:>9} B total - {:.1} MB of churn", old_a, old_b, old_b as f64 / 1e6);
            println!("=> the fix drops {} allocations and {:.1} MB of per-frame churn down to a single reused buffer.\n", old_a.saturating_sub(new_a), old_b as f64 / 1e6);

            DeleteObject(bmp);
            ReleaseDC(w, wdc);
            DestroyWindow(w);
        }
    }

    #[test]
    fn a_dimmed_frame_is_darker_and_keeps_its_alpha_in_both_modes() {
        unsafe {
            let class = wide("STATIC");
            let w = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 40, 20, null_mut(), null_mut(), null_mut(), null());
            assert!(!w.is_null());
            let wdc = GetDC(w);
            let dc = CreateCompatibleDC(wdc);
            let (bmp, bits) = back_buffer(wdc, 40, 20, true);
            let old = SelectObject(dc, bmp);
            for per_pixel in [false, true] {
                layer(w, per_pixel);
                let frame = |dim| {
                    std::slice::from_raw_parts_mut(bits, 40 * 20).fill(0xFFC8_6432);
                    let bg = vec![0; 40 * 20];
                    assert!(present(w, wdc, dc, bits, &bg, RECT { left: 0, top: 0, right: 40, bottom: 20 }, 255, per_pixel, dim));
                    GdiFlush();
                    *bits
                };
                assert_eq!(frame(0), 0xFFC8_6432);
                assert_eq!(frame(127), 0xFF64_3219);
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(w, wdc);
            DestroyWindow(w);
        }
    }

    /// The window must keep getting WM_PAINT and take each mode in turn, or the bar would stay invisible.
    #[test]
    fn a_window_changes_between_both_layered_modes() {
        unsafe {
            let class = wide("STATIC");
            let w = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 40, 20, null_mut(), null_mut(), null_mut(), null());
            assert!(!w.is_null());
            ShowWindow(w, SW_SHOWNOACTIVATE);
            for per_pixel in [true, false, true] {
                layer(w, per_pixel);
                assert_ne!(GetUpdateRect(w, null_mut(), 0), 0, "nothing to paint");
                let wdc = GetDC(w);
                let dc = CreateCompatibleDC(wdc);
                let (bmp, bits) = back_buffer(wdc, 40, 20, per_pixel);
                let old = SelectObject(dc, bmp);
                let mut bg = Vec::new();
                background(bits, 40, 20, &mut bg);
                assert!(present(w, wdc, dc, bits, &bg, RECT { left: 0, top: 0, right: 40, bottom: 20 }, 128, per_pixel, 0));
                if per_pixel {
                    assert_eq!(GetLayeredWindowAttributes(w, null_mut(), null_mut(), null_mut()), 0);
                } else {
                    assert_ne!(GetLayeredWindowAttributes(w, null_mut(), null_mut(), null_mut()), 0);
                }
                SelectObject(dc, old);
                DeleteObject(bmp);
                DeleteDC(dc);
                ReleaseDC(w, wdc);
                ValidateRect(w, null());
            }
            DestroyWindow(w);
        }
    }
}

#[cfg(test)]
mod fullscreen_hold_tests {
    #[test]
    fn start_temporarily_reveals_the_bar_in_fullscreen() {
        assert!(super::hide_for_fullscreen(true, false));
        assert!(!super::hide_for_fullscreen(true, true));
        assert!(!super::hide_for_fullscreen(false, true));
        assert!(!super::hide_for_fullscreen(false, false));
    }

    use crate::keeps_fullscreen;

    #[test]
    fn work_on_another_monitor_keeps_the_fullscreen_one() {
        assert!(keeps_fullscreen(false, false, false, false)); // a window clicked on the other screen
        assert!(keeps_fullscreen(false, true, true, false)); // the desktop spans every screen
        assert!(!keeps_fullscreen(false, false, true, false)); // another window brought up over it
    }

    #[test]
    fn alt_esc_to_desktop_releases_a_covered_game() {
        assert!(!keeps_fullscreen(false, true, true, true));
    }

    #[test]
    fn alt_esc_to_another_monitor_releases_a_covered_game() {
        assert!(!keeps_fullscreen(false, false, false, true));
    }

    #[test]
    fn foreground_game_keeps_fullscreen_even_when_covered() {
        assert!(keeps_fullscreen(true, false, true, false));
        assert!(keeps_fullscreen(true, false, true, true));
    }
}

#[cfg(test)]
mod announce_tests {
    use crate::announce_due;

    #[test]
    fn keeps_asking_while_the_tray_is_still_filling() {
        assert!(announce_due(2, 0)); // no icons at all
        assert!(announce_due(6, 1)); // one system icon arrived, apps may still be missing (#552)
        assert!(announce_due(58, 3));
        assert!(!announce_due(7, 1)); // not on every tick
        assert!(!announce_due(62, 3)); // after the first minute only an empty tray is worth waking every window
        assert!(announce_due(62, 0));
    }

    #[test]
    fn a_minimized_full_screen_window_is_left_once_another_window_holds_the_front() {
        use crate::left_for_real;
        assert!(left_for_real(true, true, 200));
        assert!(!left_for_real(true, true, 100)); // the front changed just now: give it a moment
        assert!(!left_for_real(false, true, 5000)); // still shown: a mode switch, wait it out
        assert!(!left_for_real(true, false, 5000)); // no other program's window in front (none, or its own)
    }

    #[test]
    fn a_hidden_full_screen_window_with_its_own_app_window_in_front_ends_fullscreen() {
        use crate::back_to_own_window;
        // Telegram Desktop's fullscreen media viewer closes by hiding its window and focusing the chat window (#2003)
        assert!(back_to_own_window(true, true, true, false, false));
        assert!(!back_to_own_window(false, true, true, false, false)); // still shown: a game switching modes, wait it out
        assert!(!back_to_own_window(true, false, true, false, false)); // another program in front: left_for_real decides
        assert!(!back_to_own_window(true, true, false, false, false)); // the window in front is not shown
        assert!(!back_to_own_window(true, true, true, true, false)); // minimized
        assert!(!back_to_own_window(true, true, true, false, true)); // the window in front is fullscreen itself
    }

    #[test]
    fn empty_bar_right_click_uses_screen_axis() {
        assert_eq!(super::bar_click_axis(false, 0, 240, 20), 240);
        assert_eq!(super::bar_click_axis(false, 560, 240, 20), 800);
        assert_eq!(super::bar_click_axis(true, 1860, 20, 310), 310);
    }
}
