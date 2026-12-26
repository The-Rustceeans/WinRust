//! topbar flyouts: unit tests.

use super::*;

#[cfg(test)]
mod tile_glide_tests {
    #[test]
    fn glides_reach_their_place() {
        let mut x = 0.0;
        for _ in 0..10 {
            x = super::glide(x, 100.0, 16.0);
        }
        assert!(x > 85.0 && x < 100.0, "{x}");
        assert_eq!(super::glide(0.0, 100.0, 500.0), 100.0); // the panel just opened: no glide
    }
}

#[cfg(test)]
mod group_tests {
    #[test]
    fn folders_keep_their_apps_until_opened() {
        let p = |s: &str| format!(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\{s}");
        assert_eq!(super::group_of(&p(r"Git\Git Bash.lnk")), Some("Git"));
        assert_eq!(super::group_of(&p("Paint.lnk")), None);
        let paths = ["group:Git".to_string(), p(r"Git\Git Bash.lnk"), p(r"Git\Git GUI.lnk"), p("Paint.lnk"), p(r"Solo\Solo.lnk")];
        let keys: Vec<(Option<&str>, Option<&str>)> = paths.iter().map(|p| (super::group_of(p), p.strip_prefix(super::GROUP))).collect();
        assert_eq!(super::grouped(&keys, vec![], ""), [0, 3, 4]); // a folder with one app has no row: the app is listed
        assert_eq!(super::grouped(&keys, vec![], "Git"), [0, 1, 2, 3, 4]);
        assert_eq!(super::grouped(&keys, vec![3], ""), [3, 0, 4]);
        // an entry listed under another folder than its own (a Windows tool): it opens with that folder's row
        let keys = [(None, Some("Windows Tools")), (Some("Windows Tools"), None), (Some("Windows Tools"), None), (None, None)];
        assert_eq!(super::grouped(&keys, vec![], ""), [0, 3]);
        assert_eq!(super::grouped(&keys, vec![], "Windows Tools"), [0, 1, 2, 3]);
    }

    #[test]
    fn the_list_leaves_out_what_windows_start_leaves_out() {
        use super::Shown::*;
        let w = r"c:\windows";
        let lnk = |f, n, t| super::shown_like_windows(f, n, t, w, true); // a shortcut of the Start menu folders
        let item = |f, n, t| super::shown_like_windows(f, n, t, w, false); // an Apps folder item or one of our own entries
        // apps stay, wherever they sit
        assert_eq!(lnk(None, "Bitwarden", r"c:\users\a\appdata\local\programs\bitwarden\bitwarden.exe"), App);
        assert_eq!(lnk(Some("VideoLAN"), "VLC media player", r"c:\program files\videolan\vlc\vlc.exe"), App);
        assert_eq!(item(None, "Calculator", "microsoft.windowscalculator_8wekyb3d8bbwe!app"), App);
        assert_eq!(lnk(None, "Office", ""), App); // an advertised shortcut names no file
        // ... also when they start a program of the Windows folder
        assert_eq!(lnk(Some("Accessibility"), "Magnifier", r"c:\windows\system32\magnify.exe"), App);
        assert_eq!(lnk(Some("Visual Studio 2026"), "Developer Command Prompt for VS", r"c:\windows\system32\cmd.exe"), App);
        assert_eq!(lnk(None, "WSL", r"c:\windows\system32\wsl.exe"), App);
        // manuals, web links, installers and uninstallers go
        assert_eq!(lnk(Some("PuTTY (64-bit)"), "PuTTY Manual", r"c:\program files\putty\putty.chm"), No);
        assert_eq!(lnk(Some("Python 3.12"), "Python 3.12 Manuals (64-bit)", r"c:\python312\doc\html\index.html"), No);
        assert_eq!(item(Some("VideoLAN"), "Release Notes", r"{6d809377-6af0-444b-8957-a3773f02200e}\videolan\vlc\news.txt"), No);
        assert_eq!(item(None, "Node.js website", "https://nodejs.org/"), No);
        assert_eq!(item(None, "Nsight Redistributable", r"c:\programdata\nvidia\nsight.msi"), No);
        assert_eq!(lnk(Some("ONLYOFFICE"), "Uninstall", r"c:\program files\onlyoffice\unins000.exe"), No);
        assert_eq!(lnk(Some("Startup"), "Steam", r"c:\program files\steam\steam.exe"), No);
        assert_eq!(lnk(None, "Administrative Tools", ""), No);
        assert_eq!(item(None, "Windows Tools", "microsoft.windows.administrativetools"), No); // the folder row stands for it
        // Windows' own tools: in Windows Tools
        assert_eq!(lnk(Some("Administrative Tools"), "Services", r"c:\windows\system32\services.msc"), Tool);
        assert_eq!(lnk(Some("System Tools"), "Command Prompt", r"c:\windows\system32\cmd.exe"), Tool);
        assert_eq!(lnk(Some("Windows PowerShell"), "Windows PowerShell", r"c:\windows\system32\windowspowershell\v1.0\powershell.exe"), Tool);
        assert_eq!(item(None, "Component Services", r"{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}\comexp.msc"), Tool);
        assert_eq!(item(None, "Programs and Features", r"c:\windows\system32\appwiz.cpl"), Tool);
        assert_eq!(item(None, "Windows App", r"c:\windowsapps\app.exe"), App); // "c:\windows" is not a prefix of "c:\windowsapps"
    }

    #[test]
    fn apps_folder_ids_name_their_file() {
        assert_eq!(super::apps_folder_target(r"C:\Tools\x.EXE").as_deref(), Some(r"c:\tools\x.exe"));
        assert_eq!(super::apps_folder_target("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), None);
        assert_eq!(super::apps_folder_target("electron.app.Bitwarden"), None);
        let win = std::env::var("SystemRoot").unwrap().to_lowercase();
        assert_eq!(super::apps_folder_target(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe"), Some(format!(r"{win}\system32\cmd.exe")));
    }
}

#[cfg(test)]
mod fly_tests {
    #[test]
    fn flyout_timer_ids_are_distinct() {
        let mut ids = [1, 2, 3, 6, super::ICON_TIMER, super::RECLAIM_TIMER, super::CARET_TIMER_ID];
        ids.sort_unstable();
        for w in ids.windows(2) {
            assert_ne!(w[0], w[1], "duplicate flyout timer id {}", w[0]);
        }
    }

    #[test]
    fn search_exe_suffix_handles_unicode_paths() {
        for path in ["", "exe", "微", "微信", "游戏库", "文件.gz", "工具.exe备份", "🙂中文"] {
            assert!(!super::has_exe_suffix(path));
        }
        assert!(super::has_exe_suffix(r"C:\程序\微信.ExE"));
        assert!(super::has_exe_suffix("tool.exe"));
    }

    use super::{flip_layout, score, init, is_open, toggle, toggle_click, close_now, should_suppress_toggle_click, start_hwnd, proc, wnd, Kind, FLY, FH, DEACT, now_ms, GetModuleHandleW, GetUpdateRect, SetProcessDPIAware, null, null_mut, DestroyWindow, IsWindow};

    #[test]
    fn outputs_mark_the_default_and_distinguish_identical_names() {
        use winrust_common::audio::Dev;
        let devices = ["LG", "USB", "LG"].map(|name| name.to_string());
        let devices: Vec<_> = devices.into_iter().enumerate().map(|(i, name)| Dev { name, id: i.to_string(), default: i == 2 }).collect();
        let items = super::output_items(&devices);
        assert_eq!(items.iter().map(|it| (it.label.as_str(), it.on)).collect::<Vec<_>>(), [("1. LG", false), ("USB", false), ("2. LG", true)]);
    }

    #[test]
    fn recent_apps_are_the_new_ones_then_the_last_used() {
        use super::pick_recent;
        let (day, now) = (24 * 3600, 1_000 * 24 * 3600);
        // (index, installed, last used, launches)
        let apps = [
            (0, now - day, 0, 0),        // installed yesterday, never opened: new
            (1, now - 3 * day, 0, 0),    // three days ago: new, after the newer one
            (2, now - 30 * day, 0, 0),   // a month ago and never opened: neither new nor used
            (3, now - day, now - 60, 1), // installed yesterday and opened since: used, not new
            (4, 0, now - 3600, 9),       // used an hour ago
            (5, 0, 0, 4),                // counted before use was timed: after the timed ones, by its count
            (6, 0, 0, 7),
        ];
        assert_eq!(pick_recent(&apps, now, 6), (vec![0, 1, 3, 4, 6, 5], 2));
        // the new ones take half the rows at most while used ones wait for the rest
        assert_eq!(pick_recent(&apps, now, 2), (vec![0, 3], 1));
        // nothing used yet (a new PC): the new ones fill the rows
        assert_eq!(pick_recent(&apps[..3], now, 4), (vec![0, 1], 2));
        assert_eq!(pick_recent(&apps, now, 0), (vec![], 0));
        // a suite's shortcuts, made by one installer a minute and a half apart: two stand for all of them
        let suite: Vec<_> = (0..9).map(|i| (i, now - day - 90 * i as u64, 0, 0)).chain([(9, now - 2 * day, 0, 0)]).collect();
        assert_eq!(pick_recent(&suite, now, 6), (vec![0, 1, 9], 3));
    }

    #[test]
    fn start_keeps_its_rows_on_a_short_screen() {
        use super::{rows_in, ROWS};
        if crate::mac() {
            // this machine's own style is the macOS one: lower rows and a lower foot, eight rows under the caption
            assert_eq!(rows_in(66 + 26 + 8 * 36 + 72, 66 + 26), 8);
            assert_eq!(rows_in(66 + 8 * 36 + 26 + 72, 66), 8, "a search: the rows the caption's room does not make nine");
            return;
        }
        assert_eq!(rows_in(640, 128), ROWS); // the usual panel: ten rows under the store banner
        assert_eq!(rows_in(640, 66), ROWS, "no banner: still ten, the panel keeps its size");
        assert_eq!(rows_in(480, 128), 6); // 1600x1200 at 200 %: a shorter panel, the search field stays on screen
        assert_eq!(rows_in(128 + 112 + 3 * 40, 128), 3);
        assert_eq!(rows_in(100, 128), 0, "nonsense in, nothing out");
    }

    /// A window's row in an app's menu has a × of its own, inside the row and on top of it; other rows have none (#401).
    #[test]
    fn a_window_row_has_its_own_close_box() {
        use super::{act_at, rects, Act, MItem, MHEAD, MITEMS};
        MHEAD.set(None);
        MITEMS.set(vec![MItem::new("Edge – a").closable(), MItem::new("Edge – b").closable(), MItem::new("New window").sep()]);
        let rs = rects(Kind::Menu);
        let at = |a: Act| rs.iter().find(|(_, b)| *b == a).map(|(r, _)| *r);
        for i in 0..2u8 {
            let (row, x) = (at(Act::Menu(i)).unwrap(), at(Act::MenuClose(i)).unwrap());
            assert!(x.left > row.left && x.right <= row.right && x.top >= row.top && x.bottom <= row.bottom, "inside its row");
            let hit = act_at(Kind::Menu, (x.left + x.right) / 2, (x.top + x.bottom) / 2).map(|a| a.1);
            assert!(hit == Some(Act::MenuClose(i)), "a click on the × closes, it does not activate");
            let hit = act_at(Kind::Menu, row.left + 4, (row.top + row.bottom) / 2).map(|a| a.1);
            assert!(hit == Some(Act::Menu(i)), "the rest of the row still activates the window");
        }
        assert!(at(Act::MenuClose(2)).is_none(), "only window rows");
        MITEMS.set(Vec::new());
    }

    #[test]
    fn a_row_of_two_lines_is_taller_and_the_others_keep_their_height() {
        use super::{menu_rows, MItem, MHEAD, MITEMS, MSUB};
        MHEAD.set(None);
        let two = || MItem::new("English").two_lines("US".into(), std::ptr::null_mut(), ("ENG".into(), String::new()));
        MITEMS.set(vec![two(), two(), MItem::new("Settings").sep()]);
        let (rows, h) = menu_rows();
        let height = |i: usize| rows[i].1 - rows[i].0;
        assert_eq!((height(0), height(1)), (height(2) + MSUB, height(2) + MSUB));
        assert_eq!(rows[1].0, rows[0].1, "no gap between rows");
        assert!(rows[2].0 > rows[1].1 && h > rows[2].1, "the separator's room, then the panel's foot");
        MITEMS.set(Vec::new());
    }

    #[test]
    fn dismissing_a_menu_drops_its_launcher_and_picking_runs_once() {
        use super::{close, pick_menu, MPICK};
        use std::rc::Rc;
        let seen = Rc::new(std::cell::Cell::new(0));
        for choose in [false, true] {
            let value = seen.clone();
            FLY.set(Some(Kind::Menu));
            MPICK.set(Some(Box::new(move |i| value.set(i))));
            if choose { pick_menu(1); } else { close(); }
            assert_eq!(Rc::strong_count(&seen), 1);
            assert_eq!(seen.get(), usize::from(choose));
            assert!(MPICK.take().is_none());
        }
    }

    #[test]
    fn menu_header_is_only_clickable_with_an_action() {
        use super::{act_at, rects, Act, MItem, MHEAD, MHEAD_ACT, MITEMS};
        use std::ptr::null_mut;
        MITEMS.set(vec![MItem::new("New window")]);
        MHEAD.set(Some((null_mut(), "", "App".into(), "Running".into())));
        MHEAD_ACT.set(None);
        assert!(rects(Kind::Menu).iter().all(|(_, a)| *a != Act::MenuHead), "plain header is not a hit target");
        MHEAD_ACT.set(Some(Box::new(|| {})));
        let rs = rects(Kind::Menu);
        let head = rs.iter().find(|(_, a)| *a == Act::MenuHead).unwrap().0;
        let row = rs.iter().find(|(_, a)| *a == Act::Menu(0)).unwrap().0;
        assert!(head.bottom < row.top, "header stays above the first item");
        assert!(act_at(Kind::Menu, (head.left + head.right) / 2, (head.top + head.bottom) / 2).map(|a| a.1) == Some(Act::MenuHead));
        MHEAD.set(None);
        assert!(rects(Kind::Menu).iter().all(|(_, a)| *a != Act::MenuHead), "no header, no target");
        MHEAD_ACT.set(None);
        MITEMS.set(Vec::new());
    }

    #[test]
    fn layout_flip_both_ways() {
        assert_eq!(flip_layout("сркщьу"), "chrome");
        assert_eq!(flip_layout("ntktuhfv"), "телеграм");
        assert_eq!(flip_layout("vs code"), "мы сщву");
    }

    #[test]
    fn wheel_only_scrolls_the_start_flyout() {
        use super::*;
        if crate::mac() {
            return; // this PC runs the Oxid style, whose Start scrolls by rows
        }
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP | WS_VISIBLE, -32000, -32000, 100, 100, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!hwnd.is_null());
            FH.set(hwnd);
            reset_start_wheel();
            FLY.set(Some(Kind::Quick));
            SCROLL_Y.set(START_WHEEL_STEP_PX);
            ValidateRect(hwnd, null());
            proc(hwnd, WM_MOUSEWHEEL, 120 << 16, 0);
            assert_eq!(SCROLL_Y.get(), START_WHEEL_STEP_PX);
            assert_eq!(GetUpdateRect(hwnd, null_mut(), 0), 0);

            FLY.set(Some(Kind::Start));
            proc(hwnd, WM_MOUSEWHEEL, 10 << 16, 0);
            assert_eq!(SCROLL_Y.get(), START_WHEEL_STEP_PX - 5);
            assert_ne!(GetUpdateRect(hwnd, null_mut(), 0), 0);
            ValidateRect(hwnd, null());
            proc(hwnd, WM_MOUSEWHEEL, 120 << 16, 0);
            assert_eq!(SCROLL_Y.get(), 0);
            assert_ne!(GetUpdateRect(hwnd, null_mut(), 0), 0);
            reset_start_wheel();
            FH.set(null_mut());
            FLY.set(None);
            DestroyWindow(hwnd);
        }
    }

    /// The Win button always opens Start: a press right after a close is not dropped, and a state left saying "open" with no
    /// window behind it (CreateWindowExW failed) does not turn the button into a close-only no-op.
    // Both live Start-panel tests share process-global START_HW and Win32 foreground state.
    static START_PANEL_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn win_button_always_opens_start() {
        let _guard = START_PANEL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            SetProcessDPIAware();
            init(GetModuleHandleW(null()));
            toggle(Kind::Start);
            assert!(is_open(Kind::Start), "the first press opens Start");
            assert_eq!(GetUpdateRect(FH.get(), null_mut(), 0), 0, "Start paints before returning to the message loop");
            toggle(Kind::Start);
            assert!(!is_open(Kind::Start), "the second press closes it");
            toggle(Kind::Start);
            assert!(is_open(Kind::Start), "a press right after the close opens it again");
            let live = FH.get();
            assert!(!live.is_null() && IsWindow(live) != 0);
            // Search has no edit control. A click must restore focus if Start stayed active but lost the keyboard.
            use super::{GetActiveWindow, GetFocus, SendMessageW, SetActiveWindow, SetFocus, WM_LBUTTONDOWN, sc, size, win7};
            SetActiveWindow(live);
            SetFocus(null_mut());
            assert_eq!(GetActiveWindow(), live);
            assert!(GetFocus().is_null());
            let y = if crate::start_win7() { win7::keyboard_rect(size(Kind::Start).1).top + sc(10) } else { sc(38) };
            SendMessageW(live, WM_LBUTTONDOWN, 1, (y << 16 | sc(96)) as isize);
            assert_eq!(GetFocus(), live);
            DestroyWindow(live);
            close_now();
            // the window is gone but the state still says "open" (what a failed creation or a kill behind our back leaves)
            FLY.set(Some(Kind::Start));
            FH.set(null_mut());
            toggle(Kind::Start);
            assert!(is_open(Kind::Start) && IsWindow(FH.get()) != 0, "the press opens a real panel");
            close_now();
        }
    }

    #[test]
    fn oxid_flyout_never_uses_deferred_ghost_fade_out() {
        use super::should_fade_out;
        assert!(!should_fade_out(true, true));
        assert!(!should_fade_out(true, false));
        assert!(should_fade_out(false, true));
        assert!(!should_fade_out(false, false));
    }

    #[test]
    fn oxid_close_destroys_window_immediately_without_ghost() {
        use super::*;
        unsafe {
            let class = crate::wide("STATIC");
            let make = || CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, -32000, -32000, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let hw = make();
            assert!(!hw.is_null() && IsWindow(hw) != 0);
            FH.set(hw);
            FLY.set(Some(Kind::Start));
            close_with(true, true);
            assert_eq!(IsWindow(hw), 0, "Oxid Start window must be destroyed immediately on close()");
            assert!(GHOST.get().0.is_null(), "Oxid close() must not leave a DwmFlush-dependent GHOST window");
            // Even if a stale GHOST exists when FH is already null, close() clears it in Oxid mode.
            let stale = make();
            assert!(!stale.is_null() && IsWindow(stale) != 0);
            GHOST.set((stale, 1, (0, 0)));
            close_with(true, true);
            assert_eq!(IsWindow(stale), 0, "stale GHOST must be destroyed on close() in Oxid mode");
            assert!(GHOST.get().0.is_null());
            close_now();
        }
    }

    #[test]
    fn toggle_click_never_blocks_closing_a_live_open_panel() {
        // Stale DEACT within 400ms must not block closing a live open Start panel.
        assert!(!should_suppress_toggle_click(Some(Kind::Start), true, (Some(Kind::Start), 1_000), Kind::Start, false, 1_100));
        // When already closed (or HWND dead), DEACT within 400ms still suppresses an accidental reopen.
        assert!(should_suppress_toggle_click(None, false, (Some(Kind::Start), 1_000), Kind::Start, false, 1_100));
        assert!(should_suppress_toggle_click(Some(Kind::Start), false, (Some(Kind::Start), 1_000), Kind::Start, false, 1_100));
        // Past 400ms, for a different panel kind, or for the island mini-calendar, reopen is allowed.
        assert!(!should_suppress_toggle_click(None, false, (Some(Kind::Start), 1_000), Kind::Start, false, 1_400));
        assert!(!should_suppress_toggle_click(None, false, (Some(Kind::Quick), 1_000), Kind::Start, false, 1_100));
        assert!(!should_suppress_toggle_click(None, false, (Some(Kind::Cal), 1_000), Kind::Cal, true, 1_100));
    }

    #[test]
    fn toggle_click_and_dismiss_message_close_open_start_panel() {
        let _guard = START_PANEL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            SetProcessDPIAware();
            init(GetModuleHandleW(null()));
            toggle(Kind::Start);
            assert!(is_open(Kind::Start));
            // Simulate a stale DEACT left from an earlier dismissal within 400ms.
            DEACT.set((Some(Kind::Start), now_ms()));
            toggle_click(Kind::Start);
            assert!(!is_open(Kind::Start), "clicking Start while open must close it even with a recent DEACT");
            close_now();

            toggle(Kind::Start);
            let hw = FH.get();
            assert!(is_open(Kind::Start) && start_hwnd() == hw);
            proc(hw, wnd::FLY_DISMISS, 0, 0);
            assert!(!is_open(Kind::Start) && start_hwnd().is_null(), "FLY_DISMISS must close Start and clear START_HW");
            close_now();
        }
    }

    #[test]
    fn repeated_menu_replaces_previous_window_cleanly_and_dismisses_on_esc() {
        let _guard = START_PANEL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            SetProcessDPIAware();
            init(GetModuleHandleW(null()));
            super::menu(200, None, vec![super::MItem::new("First")], |_| {});
            let hw1 = FH.get();
            assert!(is_open(Kind::Menu) && !hw1.is_null() && IsWindow(hw1) != 0);
            assert_eq!(super::active_hwnd(), hw1);

            // Second right-click while the menu is already open replaces hw1 cleanly without leaving a ghost/orphan.
            super::menu(260, None, vec![super::MItem::new("Second")], |_| {});
            let hw2 = FH.get();
            assert!(is_open(Kind::Menu) && !hw2.is_null() && IsWindow(hw2) != 0);
            assert_ne!(hw1, hw2);
            assert_eq!(IsWindow(hw1), 0, "previous menu window must be destroyed after handoff");
            assert!(super::REPLACING.get().is_null());
            assert!(super::GHOST.get().0.is_null());
            assert_eq!(super::active_hwnd(), hw2);

            // Bare Esc delivered to the menu window closes it and clears active_hwnd().
            proc(hw2, super::WM_KEYDOWN, super::VK_ESCAPE as usize, 0);
            assert!(!is_open(Kind::Menu));
            assert!(super::active_hwnd().is_null());
            close_now();
        }
    }

    #[test]
    fn orphaned_visible_flyout_window_self_destructs_on_click() {
        let _guard = START_PANEL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            SetProcessDPIAware();
            init(GetModuleHandleW(null()));
            close_now();
            let cls = crate::wide("topbar_fly");
            let orphan = super::CreateWindowExW(
                super::WS_EX_TOOLWINDOW | super::WS_EX_NOACTIVATE,
                cls.as_ptr(),
                null(),
                super::WS_POPUP | super::WS_VISIBLE,
                -32000, -32000, 40, 40,
                null_mut(), null_mut(), GetModuleHandleW(null()), null(),
            );
            assert!(!orphan.is_null() && IsWindow(orphan) != 0);
            proc(orphan, super::WM_LBUTTONDOWN, 0, 0);
            assert_eq!(IsWindow(orphan), 0, "orphaned visible flyout window must self-destruct on input");
        }
    }

    #[test]
    fn ranking() {
        assert_eq!(score("visual studio code", "vis"), Some(0));
        assert_eq!(score("visual studio code", "cod"), Some(1));
        assert_eq!(score("visual studio code", "vsc"), Some(2));
        assert_eq!(score("calculator", "cul"), Some(3));
        assert_eq!(score("calculator", "xyz"), None);
        assert_eq!(score("calculator", ""), None);
        assert_eq!(score("v", "v"), Some(0)); // one-letter initials do not count, the prefix does
    }
}

#[cfg(test)]
mod tile_tests {
    use super::*;

    #[test]
    fn night_menu_lists_every_strength_light_to_strong() {
        let k = crate::quick::NIGHT_STEPS;
        assert!(k.windows(2).all(|w| w[0] > w[1]), "warmer down the list");
        let labels: Vec<String> = k.iter().map(|&k| night_step_label(k)).collect();
        assert!(labels.iter().zip(k).all(|(l, k)| l.ends_with(&format!("{k} K"))));
        assert_eq!(labels.iter().collect::<std::collections::HashSet<_>>().len(), k.len(), "no two rows alike");
    }

    #[test]
    fn saved_order_survives_junk_and_moves() {
        assert_eq!(parse_order(""), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(parse_order("2 2 99 x 0"), [2, 0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        // an order saved before the VPN tile came keeps its places, the newer tiles last
        assert_eq!(parse_order("8 7 6 5 4 3 2 1 0"), [8, 7, 6, 5, 4, 3, 2, 1, 0, 9, 10, 11]);
        let o = parse_order("");
        assert_eq!(moved(o, 0, 2), [1, 2, 0, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(moved(o, 8, 0), [8, 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11]);
        assert_eq!(moved(o, 4, 4), o);
    }

    static POWER_OPT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct HideStartPowerGuard {
        prev: u32,
    }
    impl HideStartPowerGuard {
        fn set(mask: u32) -> Self {
            let slot = &crate::opt_vals()[crate::Opt::HideStartPower as usize];
            Self { prev: slot.swap(mask, Relaxed) }
        }
    }
    impl Drop for HideStartPowerGuard {
        fn drop(&mut self) {
            crate::opt_vals()[crate::Opt::HideStartPower as usize].store(self.prev, Relaxed);
        }
    }

    #[test]
    fn fly_glass_is_disabled_for_win7_start_only() {
        assert!(!fly_glass_of(false, Kind::Start, false));
        assert!(!fly_glass_of(false, Kind::Start, true));
        assert!(fly_glass_of(true, Kind::Start, false));
        assert!(!fly_glass_of(true, Kind::Start, true));
        assert!(fly_glass_of(true, Kind::Quick, true));
        assert!(fly_glass_of(true, Kind::Cal, true));
    }

    #[test]
    fn each_start_power_icon_offers_cancel_and_returns_to_the_row() {
        use super::{Act, CONFIRM, power_order, rects, run_act};
        if crate::mac() {
            return; // that style arms the button instead of asking
        }
        if crate::start_win7() {
            return; // the two-column Win7 Start layout keeps power actions behind its power menu
        }
        let _lock = POWER_OPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = HideStartPowerGuard::set(0);
        CONFIRM.set(-1);
        for p in power_order() {
            let at = |a| rects(Kind::Start).into_iter().find(|&(_, v)| v == a).unwrap().0;
            let icon = at(Act::Power(p));
            // Only dispatch the icon and Cancel. Never execute the action under test.
            unsafe { run_act(Act::Power(p), icon, icon.left) };
            assert_eq!(CONFIRM.get(), p as i32);
            assert!(!rects(Kind::Start).iter().any(|(_, a)| matches!(a, Act::Power(_))));
            let cancel = at(Act::PowerNo);
            assert!(at(Act::PowerGo(p)).right < cancel.left);
            unsafe { run_act(Act::PowerNo, cancel, cancel.left) };
            assert_eq!(CONFIRM.get(), -1);
            assert_eq!(rects(Kind::Start).iter().filter(|(_, a)| matches!(a, Act::Power(_))).count(), power_order().len());
        }
    }

    #[test]
    fn start_power_confirm_rule_respects_toggle_across_all_styles_and_actions() {
        use super::actions_panel::needs_start_power_confirm;
        for p in 0..=6u8 {
            // Confirm ON, non-mac styles (Windows/Win7/Dock): every power button asks first.
            assert!(needs_start_power_confirm(true, false, -1, p));
            assert!(needs_start_power_confirm(true, false, p as i32, p));
            // Confirm ON, macOS style: only restart (2), shut down (3), sign out (5) arm on first click.
            let mac_arms = matches!(p, 2 | 3 | 5);
            assert_eq!(needs_start_power_confirm(true, true, -1, p), mac_arms);
            assert_eq!(needs_start_power_confirm(true, true, 99, p), mac_arms);
            assert!(!needs_start_power_confirm(true, true, p as i32, p));
            // Confirm OFF: never requires confirmation on any style, armed state, or action.
            for mac in [false, true] {
                for armed in [-1, 0, 2, 3, 5, p as i32] {
                    assert!(!needs_start_power_confirm(false, mac, armed, p));
                }
            }
        }
    }

    #[test]
    fn sign_out_is_offered_with_its_own_labels_and_glyph() {
        use super::{power_face, power_order};
        let _lock = POWER_OPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = HideStartPowerGuard::set(0);
        assert!(power_order().contains(&5));
        let (glyph, label) = power_face(5);
        assert!(!glyph.is_empty() && !label.is_empty());
        for p in 0..=4u8 {
            assert_ne!(power_face(p).1, label);
            assert_ne!(crate::power_question(p), crate::power_question(5));
            assert_ne!(crate::power_verb(p), crate::power_verb(5));
        }
    }

    #[test]
    fn switch_user_is_offered_only_with_other_accounts() {
        assert_eq!(crate::start_power(true, true), [0, 6, 5, 1, 4, 2, 3]);
        assert_eq!(crate::start_power(false, false), [0, 5, 1, 2, 3]);
        for p in 0..=5u8 {
            assert_ne!(super::power_face(p), super::power_face(6));
            assert_ne!(crate::power_question(p), crate::power_question(6));
            assert_ne!(crate::power_verb(p), crate::power_verb(6));
        }
    }

    #[test]
    fn start_power_visibility_bitmask_updates_rects_and_handles_empty() {
        use super::{Act, CONFIRM, POWER_MENU, base_power_order, power_order, power_rects, rects, win7};
        let _lock = POWER_OPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = HideStartPowerGuard::set(0);
        let slot = &crate::opt_vals()[crate::Opt::HideStartPower as usize];
        let prev_confirm = CONFIRM.replace(-1);
        let prev_menu = POWER_MENU.replace(false);

        // Hide Lock (0) and Sign out (5); remaining supported buttons stay visible.
        let mask = (1u32 << 0) | (1u32 << 5);
        slot.store(mask, Relaxed);
        let filtered = power_order();
        assert!(!filtered.contains(&0) && !filtered.contains(&5));
        assert_eq!(filtered, crate::visible_start_power(base_power_order(), mask));
        let (w, h) = super::size(Kind::Start);
        let prects = power_rects(w, h);
        assert_eq!(prects.len(), filtered.len());
        assert!(prects.iter().all(|(rc, _)| rc.right > rc.left && rc.bottom > rc.top));
        assert_eq!(win7::power_menu_rows(w, h, filtered.len()), filtered.len().min(win7::power_menu_rows(w, h, 16)));

        // Hide every button: 0 visible buttons must produce valid geometry and no panics.
        slot.store(u32::MAX, Relaxed);
        assert!(power_order().is_empty());
        assert!(power_rects(w, h).is_empty());
        assert_eq!(win7::power_menu_rows(w, h, 0), 0);
        POWER_MENU.set(true);
        let start_rects = rects(Kind::Start);
        assert!(start_rects.iter().all(|(rc, _)| rc.right > rc.left && rc.bottom > rc.top));
        if !crate::win7() {
            assert!(!start_rects.iter().any(|(_, a)| matches!(a, Act::Power(_))));
        } else {
            assert!(!start_rects.iter().any(|(_, a)| *a == Act::PowerMenuClose));
        }

        POWER_MENU.set(prev_menu);
        CONFIRM.set(prev_confirm);
    }

    #[test]
    fn visible_order_hides_missing_radios_and_preserves_saved_order() {
        let base = parse_order("");
        let none = TileCaps { wifi: false, bluetooth: false, airplane: false, hotspot: false, vpn: false };
        let vis = visible_order(base, none);
        assert_eq!(vis, vec![3, 4, 5, 7, 8, 10, 11]);
        assert_eq!(tile_rows_for(vis.len()), 3);
        // Reordering visible tiles preserves hidden IDs so plugging in a USB adapter restores them.
        let reordered = moved(base, 8, 3);
        assert_eq!(visible_order(reordered, none), vec![8, 3, 4, 5, 7, 10, 11]);
        assert_eq!(visible_order(reordered, TileCaps { wifi: true, bluetooth: false, airplane: true, hotspot: true, vpn: false }), vec![0, 2, 8, 3, 4, 5, 6, 7, 10, 11]);
        // the VPN tile shows only where there is a VPN to switch
        assert_eq!(visible_order(base, TileCaps { wifi: true, bluetooth: true, airplane: true, hotspot: true, vpn: true }), (0..12).collect::<Vec<u8>>());
        assert_eq!(tile_rows_for(10), 4);
        assert_eq!(tile_rows_for(9), 3);
        // the glass panel: four wide ones, the rest round, five a row
        assert_eq!([3, 9, 10, 11].map(round_rows), [1, 1, 2, 2]);
    }
}

#[cfg(test)]
mod flyout_pos_tests {
    use super::{Kind, flyout_x, over_bar_x};

    #[test]
    fn start_opens_over_its_button_on_another_monitors_dock() {
        assert_eq!(over_bar_x(Kind::Start, (-1410, -510), 640, true, 8), -1410);
        assert_eq!(over_bar_x(Kind::Start, (-1920, 0), 640, false, 8), -1280); // the plain bar: its buttons are in the middle
        assert_eq!(over_bar_x(Kind::Cal, (-1410, -510), 330, true, 8), -848);
        // the plain bar with its buttons at the left (#2481): from its edge, `place_at_bar` adds the margin
        assert_eq!(over_bar_x(Kind::Start, (-1920, 0), 640, true, 8), -1920);
    }

    #[test]
    fn flyouts_align_with_full_width_dock_and_fitted_bars() {
        // Full-width bar [0, 1920): keeps the 8 px margin from screen edges
        assert_eq!(flyout_x(Kind::Quick, 360, 1920, 0, 1920, false, 0, 8), 1552);
        assert_eq!(flyout_x(Kind::Volume, 360, 1920, 0, 1920, false, 0, 8), 1552);
        assert_eq!(flyout_x(Kind::Wifi, 360, 1920, 0, 1920, false, 0, 8), 1552);
        assert_eq!(flyout_x(Kind::Cal, 360, 1920, 0, 1920, false, 0, 8), 1552);
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 0, 1920, true, 0, 8), 8);
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 0, 1920, false, 0, 8), 700);
        assert_eq!(flyout_x(Kind::Tools, 228, 1920, 0, 1920, true, 0, 8), 8);
        assert_eq!(flyout_x(Kind::Menu, 240, 1920, 0, 1920, false, 400, 8), 400);

        // Floating Dock (60% width: [384, 1536))
        assert_eq!(flyout_x(Kind::Quick, 360, 1920, 384, 1152, false, 0, 8), 1176); // right edge = 1536
        assert_eq!(flyout_x(Kind::Volume, 360, 1920, 384, 1152, false, 0, 8), 1176);
        assert_eq!(flyout_x(Kind::Wifi, 360, 1920, 384, 1152, false, 0, 8), 1176);
        assert_eq!(flyout_x(Kind::Cal, 360, 1920, 384, 1152, false, 0, 8), 1176);
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 384, 1152, true, 0, 8), 384); // left edge = 384
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 384, 1152, false, 0, 8), 700);

        // "Length fits the contents" bar ([640, 1280))
        assert_eq!(flyout_x(Kind::Quick, 360, 1920, 640, 640, false, 0, 8), 920); // right edge = 1280
        assert_eq!(flyout_x(Kind::Cal, 360, 1920, 640, 640, false, 0, 8), 920);
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 640, 640, true, 0, 8), 640); // left edge = 640
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 640, 640, false, 0, 8), 700);

        // Nearly full-width fitted bar ([3, 1917)): respects screen margins
        assert_eq!(flyout_x(Kind::Quick, 360, 1920, 3, 1914, false, 0, 8), 1552);
        assert_eq!(flyout_x(Kind::Start, 520, 1920, 3, 1914, true, 0, 8), 8);

        // Narrow bar (240 px) and screen narrower than flyout: stays on screen without panicking
        assert_eq!(flyout_x(Kind::Quick, 360, 1920, 840, 240, false, 0, 8), 720);
        assert_eq!(flyout_x(Kind::Start, 520, 400, 0, 400, false, 0, 8), 8);
    }

    #[test]
    fn start_opens_level_with_its_button_on_a_side_bar() {
        use super::side_start_y;
        assert_eq!(side_start_y(50, 640, 0, 1080, 8), 50); // the button at the top
        assert_eq!(side_start_y(4, 640, 0, 1080, 8), 8);
        assert_eq!(side_start_y(700, 640, 0, 1080, 8), 432); // whole on the screen: up to its bottom edge
        assert_eq!(side_start_y(-1030, 640, -1080, 0, 8), -1030); // a monitor above the primary one
        assert_eq!(side_start_y(50, 900, 0, 768, 8), 8); // taller than the screen: its top stays on it
    }

    #[test]
    fn map_coord_translates_virtualized_coords_after_scale_change() {
        use super::map_coord;
        // Scale unchanged: identity
        assert_eq!(map_coord(640, 0, 1920, 0, 1920), 640);
        // Scale increased 100% -> 150%: 1920x1080 virtualized to 1280x720
        assert_eq!(map_coord(0, 0, 1280, 0, 1920), 0);
        assert_eq!(map_coord(640, 0, 1280, 0, 1920), 960);
        assert_eq!(map_coord(1280, 0, 1280, 0, 1920), 1920);
        // Scale decreased 150% -> 100%: 1920x1080 virtualized to 2880x1620
        assert_eq!(map_coord(1440, 0, 2880, 0, 1920), 960);
        // Non-zero origin monitor
        assert_eq!(map_coord(2560, 1920, 3200, 1920, 3840), 2880);
        // Degenerate span: safe fallback
        assert_eq!(map_coord(100, 0, 0, 0, 1920), 100);
    }
}

#[cfg(test)]
mod disconnect_tests {
    use super::*;

    fn net(ssid: &str, connected: bool, g: u128) -> Net {
        Net { ssid: ssid.into(), raw: ssid.as_bytes().to_vec(), q: 3, secure: true, profile: Some(ssid.into()), connected, auth: 8, g: windows_sys::core::GUID::from_u128(g), adapter: String::new(), ways: vec![], conn: None }
    }

    #[test]
    fn disconnect_targets_only_the_clicked_network() {
        let a = 0x1111_1111_1111_1111_1111_1111_1111_1111u128;
        let b = 0x2222_2222_2222_2222_2222_2222_2222_2222u128;
        let nets = [net("hotspot", true, a), net("work", true, b)];
        // GUID has no PartialEq/Debug here: compare its first field
        assert_eq!(disconnect_target(&nets, 0).map(|g| g.data1), Some(0x1111_1111));
        assert_eq!(disconnect_target(&nets, 1).map(|g| g.data1), Some(0x2222_2222));
        assert_eq!(disconnect_target(&nets, 2).map(|g| g.data1), None);
    }

    #[test]
    fn wifi_scan_rect_follows_radio_state_when_disconnected() {
        let prev_wifi = WIFI.replace(-1);
        let prev_nets = NETS.replace(Vec::new());
        let prev_radio = wlan_radio_on();
        let has_scan = || rects(Kind::Wifi).iter().any(|(_, a)| *a == Act::WifiScan);
        set_wlan_radio(Some(true));
        assert!(wifi_on(), "Wi-Fi ON-but-disconnected with empty NETS must report on");
        assert!(has_scan(), "manual scan button must be clickable when Wi-Fi radio is on");
        set_wlan_radio(Some(false));
        assert!(!wifi_on(), "Wi-Fi OFF with empty NETS must report off");
        assert!(!has_scan(), "manual scan button must be hidden when Wi-Fi radio is off");
        set_wlan_radio(prev_radio);
        NETS.set(prev_nets);
        WIFI.set(prev_wifi);
    }

    #[test]
    fn wifi_rows_expand_connected_card_when_portal_link_is_shown() {
        let a = 0x1111_1111_1111_1111_1111_1111_1111_1111u128;
        let nets = [net("campus", true, a), net("guest", false, a)];
        let (rows_plain, label_plain, h_plain) = wifi_rows_for(&nets, false);
        let (rows_portal, label_portal, h_portal) = wifi_rows_for(&nets, true);
        assert_eq!(rows_plain[0], (64, 124));
        assert_eq!(rows_portal[0], (64, 148));
        assert_eq!(label_portal, label_plain.map(|y| y + 24));
        assert_eq!(h_portal, h_plain + 24);
        assert_eq!(rows_portal[1].0, rows_plain[1].0 + 24);
        // The sign-in link sits strictly inside the connected card and clear of the 32 px Disconnect button.
        let (t, b) = rows_portal[0];
        let w = 360;
        let disconnect = r(w - 12 - 108, t + 14, w - 24, t + 46);
        let portal = r(12 + 44, b - 28, w - 24, b - 4);
        assert!(portal.top >= t && portal.bottom <= b && portal.left >= 12 && portal.right <= w - 12);
        assert!(portal.top >= disconnect.bottom);
    }
}

#[cfg(test)]
mod classic_flyout_tests {
    use super::*;

    fn overlaps(a: RECT, b: RECT) -> bool {
        a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
    }

    #[test]
    fn volume_flyout_layout_and_hit_rects_exclude_quick_tiles() {
        let (w, h) = size(Kind::Volume);
        assert_eq!(w, 360);
        assert!((100..=120).contains(&h));
        let rs = rects(Kind::Volume);
        assert_eq!(rs.len(), 3);
        assert!(rs.iter().any(|(_, a)| *a == Act::Outputs));
        assert!(rs.iter().any(|(_, a)| *a == Act::Mute));
        assert!(rs.iter().any(|(_, a)| *a == Act::VolSlide));
        assert!(rs.iter().all(|(_, a)| !matches!(a, Act::Tile(_) | Act::BrightSlide | Act::Media(_))));
        let out = rs.iter().find(|(_, a)| *a == Act::Outputs).unwrap().0;
        assert!(act_at(Kind::Volume, (out.left + out.right) / 2, (out.top + out.bottom) / 2).is_some_and(|(_, a)| a == Act::Outputs));
        let mute = rs.iter().find(|(_, a)| *a == Act::Mute).unwrap().0;
        assert!(act_at(Kind::Volume, (mute.left + mute.right) / 2, (mute.top + mute.bottom) / 2).is_some_and(|(_, a)| a == Act::Mute));
    }

    #[test]
    fn calendar_rects_shift_with_clock_and_drop_hidden_sections() {
        let vals = crate::options::opt_vals();
        let prev = [
            vals[Opt::CalClock as usize].load(Relaxed),
            vals[Opt::CalNoReminders as usize].load(Relaxed),
            vals[Opt::CalNoNotifs as usize].load(Relaxed),
        ];
        let prev_mini = CAL_MINI.replace(false);
        let prev_cal = CAL.replace((2026, 6));
        let prev_past = REM_PAST.replace(false);

        let set_cal_opts = |clock: u32, no_rem: u32, no_notifs: u32| {
            vals[Opt::CalClock as usize].store(clock, Relaxed);
            vals[Opt::CalNoReminders as usize].store(no_rem, Relaxed);
            vals[Opt::CalNoNotifs as usize].store(no_notifs, Relaxed);
        };

        // Baseline: default off
        set_cal_opts(0, 0, 0);
        let base_h = size(Kind::Cal).1;
        let base_rs = rects(Kind::Cal);
        let base_today = base_rs.iter().find(|(_, a)| *a == Act::CalToday).unwrap().0;
        let base_day1 = base_rs.iter().find(|(_, a)| *a == Act::CalDay(1)).unwrap().0;
        assert!(base_rs.iter().any(|(_, a)| *a == Act::RemAdd));

        // Clock ON, reminders + notifs OFF: compact height, month shifted by CAL_CLOCK_H, zero reminder/notif rects
        set_cal_opts(1, 1, 1);
        let compact_h = size(Kind::Cal).1;
        assert_eq!(compact_h, CAL_CLOCK_H + CAL_H);
        assert!(compact_h < base_h);
        let compact_rs = rects(Kind::Cal);
        let shifted_today = compact_rs.iter().find(|(_, a)| *a == Act::CalToday).unwrap().0;
        let shifted_day1 = compact_rs.iter().find(|(_, a)| *a == Act::CalDay(1)).unwrap().0;
        assert_eq!(shifted_today.top - base_today.top, sc(CAL_CLOCK_H));
        assert_eq!(shifted_day1.top - base_day1.top, sc(CAL_CLOCK_H));
        assert!(compact_rs.iter().all(|(_, a)| !matches!(a, Act::RemEvery | Act::RemAdd | Act::RemDel(_) | Act::NoteClear | Act::NoteOpen(_) | Act::Note(_))));
        for (i, &(a, _)) in compact_rs.iter().enumerate() {
            for &(b, _) in &compact_rs[i + 1..] {
                assert!(!overlaps(a, b), "calendar rects overlapped");
            }
        }

        // Clock ON, reminders ON, notifs OFF: reminder rects shift too and do not overlap day cells
        set_cal_opts(1, 0, 1);
        assert_eq!(size(Kind::Cal).1, CAL_CLOCK_H + CAL_H + REM_H);
        let rem_rs = rects(Kind::Cal);
        let add_rc = rem_rs.iter().find(|(_, a)| *a == Act::RemAdd).unwrap().0;
        assert!(add_rc.top >= sc(CAL_CLOCK_H + CAL_H));
        assert!(rem_rs.iter().all(|(_, a)| !matches!(a, Act::NoteClear | Act::NoteOpen(_) | Act::Note(_))));
        for (i, &(a, _)) in rem_rs.iter().enumerate() {
            for &(b, _) in &rem_rs[i + 1..] {
                assert!(!overlaps(a, b), "calendar+reminders rects overlapped");
            }
        }

        // CAL_MINI stays unaffected even with all three options enabled
        set_cal_opts(1, 0, 0);
        CAL_MINI.set(true);
        assert_eq!(size(Kind::Cal), (mz(CAL_W), mz(CAL_H)));
        let mini_rs = rects(Kind::Cal);
        assert!(mini_rs.iter().all(|(_, a)| !matches!(a, Act::RemAdd | Act::RemEvery | Act::NoteClear)));
        let mini_today = mini_rs.iter().find(|(_, a)| *a == Act::CalToday).unwrap().0;
        assert_eq!(mini_today.top, rm(16, 10, CAL_W - 100, 42).top);

        // Restore thread-local / global test state
        REM_PAST.set(prev_past);
        CAL.set(prev_cal);
        CAL_MINI.set(prev_mini);
        set_cal_opts(prev[0], prev[1], prev[2]);
    }

    #[test]
    fn overdue_ghost_is_swept_and_external_destroy_clears_open_state() {
        assert!(!panel::ghost_overdue(0, 10_000));
        assert!(!panel::ghost_overdue(1_000, 1_499));
        assert!(panel::ghost_overdue(1_000, 1_500));
        assert!(panel::ghost_overdue(1_000, 30_000));
        unsafe {
            init(GetModuleHandleW(null()));
            let cls = wide("topbar_fly");
            let g = CreateWindowExW(WS_EX_TOOLWINDOW, cls.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!g.is_null() && IsWindow(g) != 0);
            let now = now_ms();
            GHOST.set((g, now.saturating_sub(100), (0, 0)));
            sweep_ghost();
            assert_ne!(IsWindow(g), 0, "fresh ghost stays alive while fading");
            GHOST.set((g, now.saturating_sub(600), (0, 0)));
            sweep_ghost();
            assert_eq!(IsWindow(g), 0, "overdue ghost is destroyed by sweep");
            assert!(GHOST.get().0.is_null());

            // External destruction (e.g. Alt+F4 -> WM_CLOSE -> DestroyWindow) clears open Start state.
            let s = CreateWindowExW(WS_EX_TOOLWINDOW, cls.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!s.is_null());
            FH.set(s);
            FLY.set(Some(Kind::Start));
            START_HW.store(s as isize, Release);
            DestroyWindow(s);
            assert!(FH.get().is_null());
            assert!(!is_open(Kind::Start));
            assert!(start_hwnd().is_null());
        }
    }
}
