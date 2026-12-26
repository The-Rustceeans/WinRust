#![windows_subsystem = "windows"]
// rust-settings [page]   A small Settings window that does not need Explorer or the Store Settings app.
// Pages: Display (resolution, refresh rate, scale, orientation, HDR, night light, arrangement of several displays by dragging), Sound (output/input
// device, volume, mute, volume per app), Power & storage (battery, power plan and mode, drives with the disk model and SSD/HDD, disk cleanup), Network (adapters, Wi-Fi on every adapter:
// radio, connect with a password or 802.1X user name/password, hidden networks, disconnect/forget on right click; mobile hotspot; VPN; proxy), Bluetooth (radio,
// airplane mode, paired and nearby devices), Apps (installed programs, uninstall), Default apps (WinRust Notepad, WinRust
// Player, Photo Viewer and the wintools redirects: which file types and programs already open with them, links to Windows'
// Default apps page), Windows Update (check, install), Personalization, Right-click menu, Security, Shortcuts, About.
// Without `page` (or with a bare ms-settings:, Win+I) it opens the overview (overview.rs). `page` is a name or an ms-settings: address;
// anything unknown opens the first page. Esc goes back to the overview and closes from it, Up/Down change the page, Ctrl+K searches,
// Tab goes through what is on the page (keys.rs).
// A new resolution or refresh rate is temporary until confirmed: Enter keeps it, Esc or 15 s without a key goes back.
// Safety: only documented Win32/WinRT calls (undocumented are the default-device switch of the sound panel, see audio.rs, and the power mode, see common power_mode.rs);
// written are the HKCU values in `pages()`, the desktop color, pictures in Pictures\Wallpapers (a solid color, or downloaded from a link
// copied by the user: see wall/link.rs), the proxy values, the display mode and layout, the audio volume/mute/default device,
// Wi-Fi profiles through the WLAN API (a password typed here goes only into the profile Windows stores), the night-light setting;
// started: a program's own uninstaller after a second click, this exe again for the night-light filter, and on the Security page
// Defender's MpCmdRun.exe and wevtutil.exe with fixed arguments (plus the folder picked for a scan). No shell, no strings run as commands.
// Display: resolution, refresh rate, scale (undocumented DisplayConfig type -4, the one Windows' Settings uses), orientation, HDR.
// Several displays: pick the display the rows act on, extend/duplicate/one screen only (confirmed like a resolution), make main.
// shortcut: night light is a colour filter of our own (a gamma ramp kept by a helper process), not Windows' schedule-driven one (an undocumented per-build blob).
#[macro_use]
extern crate winrust_common;
mod handlers;
use handlers::*;
mod audio;
mod backdrop;
mod bright;
mod bt;
mod chrome;
mod default_apps;
mod disk;
mod display;
mod events;
use events::*;
mod ext;
mod fields;
use fields::*;
mod find;
mod frame;
mod fx;
mod glass;
mod hotspot;
mod menu;
mod net;
mod netdata;
mod overview;
mod power;
mod power_mode;
mod sys;
mod wall;
mod wifi;
mod wu;
mod labels;
mod live;
mod look;
mod topbar_opts;
mod startmenu_rows; // Start menu appearance switches on Personalization
mod rows;
mod security;
mod sidebar;
mod draw;
mod input;
mod keys;
mod pick_keys;
mod prompts;
use labels::*;
use rows::*;
use draw::*;
use input::*;
use prompts::*;
mod state;
mod types;
mod wndproc;
use state::*;
use types::*;
use winrust_common::style::rgb;
use wndproc::proc;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use sys::wide;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        SystemInformation::*,
    },
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};


/// The page index a CLI argument selects, or None for the overview (no arg, blank, or bare `ms-settings:` in any case).
fn start_page(arg: Option<&str>) -> Option<usize> {
    let a = arg?.trim();
    (!a.is_empty() && !a.eq_ignore_ascii_case("ms-settings:")).then(|| page_for(a))
}

fn main() {
    winrust_common::crash::log_panics("rust-settings");
    let args: Vec<String> = winrust_common::launch::args().collect();
    if args.get(1).map(String::as_str) == Some("--sec") {
        std::process::exit(security::run_cli(&args[2..])); // elevated helper for system security writes
    }
    if args.get(1).map(String::as_str) == Some("--set-dns") {
        std::process::exit(net::dns::run_cli(&args[2..])); // elevated helper for adapter DNS writes
    }
    if args.get(1).map(String::as_str) == Some("--restart-component") {
        let target = args.get(2).map(String::as_str).unwrap_or("all");
        if target != "all" && winrust_common::install::component_exe_paths(target).is_empty() {
            std::process::exit(2);
        }
        let r = if target == "all" {
            winrust_common::install::restart_all_stale_components(|_| false, |_| 0).map(|_| ())
        } else {
            winrust_common::install::restart_stale_component(target, |_| false, |_| 0)
        };
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if args.get(1).map(String::as_str) == Some("--fetch") {
        return winrust_common::terminal::fetch(); // the greeting of the WinRust profile of Windows Terminal
    }
    if args.get(1).map(String::as_str) == Some("--nightlight") {
        return ext::night_helper(); // the colour filter's background process, see ext.rs
    }
    // the bar's quick settings tile switches the same filter as the Display page
    if let [_, cmd, k] = &args[..] {
        if cmd == "--nightset" {
            return ext::set_night(k.parse().unwrap_or(0));
        }
    }
    let arg1 = args.get(1).map(String::as_str);
    let start = start_page(arg1);
    let class = wide("WinRustSettings");
    // Only a plain launch (the taskbar gear or Win+I) reuses a window. A page or update URI still runs its own action.
    let _home_instance = if start.is_none() {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        let name = wide(r"Local\WinRust.Settings.Home");
        unsafe {
            let h = windows_sys::Win32::System::Threading::CreateMutexW(null(), 0, name.as_ptr());
            let starting = !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS;
            let guard = (!h.is_null()).then(|| OwnedHandle::from_raw_handle(h));
            let old = FindWindowW(class.as_ptr(), null());
            if !old.is_null() {
                if IsIconic(old) != 0 { ShowWindowAsync(old, SW_RESTORE); }
                SetForegroundWindow(GetLastActivePopup(old));
                return;
            }
            if starting { return; } // two quick clicks before the first window exists
            guard
        }
    } else { None };
    audio::init();
    unsafe {
        let (mut token, mut input): (usize, windows_sys::Win32::Graphics::GdiPlus::GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        windows_sys::Win32::Graphics::GdiPlus::GdiplusStartup(&mut token, &input, null_mut()); // for the smooth rounded shapes
        SetProcessDPIAware();
        let dpi = GetDpiForSystem() as i32;
        let apply_ver = arg1.and_then(winrust_common::install::parse_apply_uri);
        // the overview takes some labels from Display and Sound; the other pages are read after the first paint
        let (pg, lay) = (pages_for(|i| start.is_none() && i < 2), display::layout()); // read before the borrow: COM calls inside can run the window procedure
        APP.with_borrow_mut(|a| (a.pages, a.page, a.dpi, a.layout) = (pg, start.unwrap_or(0), dpi, lay));
        APP.with_borrow_mut(|a| a.home = start.is_none());
        overview::read_display();
        refresh_fonts();
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: LoadIconW(inst, 1 as _), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: class.as_ptr() };
        RegisterClassW(&wc);
        let p = winrust_common::place::centered(1010 * dpi / 96, 740 * dpi / 96);
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide(t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", uk: "Параметри")).as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, p.x, p.y, p.w, p.h, null_mut(), null_mut(), inst, null());
        frame(hwnd);
        winrust_common::icons::apply(hwnd, 1);
        MAIN.store(hwnd as isize, std::sync::atomic::Ordering::Relaxed);
        bright::refresh(ping);
        // SWP_FRAMECHANGED: Windows asks for the client area again, only then it takes the caption's place
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW);
        wifi::watch(hwnd);
        UpdateWindow(hwnd);
        if let Some(ver) = apply_ver {
            let already = winrust_common::install::installed_version()
                .and_then(|cur| winrust_common::install::parse_ver(&cur))
                .zip(winrust_common::install::parse_ver(&ver))
                .is_some_and(|(cur, tgt)| cur >= tgt);
            if !already {
                run_winrust_apply(ver);
            }
        }
        overview::refresh();
        bt::refresh(ping);
        if let Some(page) = start {
            goto(hwnd, page); // reads the page fresh and starts what it needs (a Wi-Fi scan, the Bluetooth lists)
        }
        SetTimer(hwnd, 2, 4000, None);
        SetTimer(hwnd, FILL_TIMER, 10, None);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, date: &str) -> ext::App {
        ext::App {
            name: name.into(), search_name: name.to_lowercase(), date: date.into(),
            uninstall: format!("remove {name}"), version: String::new(), kb: 0, location: String::new(), icon: None,
        }
    }

    #[test]
    fn app_search_keeps_actions_with_their_names_and_resets_confirmation() {
        let apps = [program("Alpha Éditeur", "20240101"), program("Beta", ""), program("Éditeur Pro", "20250101")];
        let mut a = App { scroll: 120, armed: Some("Beta".into()), hover: Some(2), ..App::default() };
        filter_apps(&mut a, "  ÉDIT  ");
        assert_eq!((a.scroll, a.armed, a.hover), (0, None, None));
        for (order, first) in [(AppOrder::Name, "Alpha Éditeur"), (AppOrder::Date, "Éditeur Pro")] {
            let rows = apps_rows(&apps, &a.app_query, order);
            assert_eq!(rows.len(), 4);
            assert!(matches!(&rows[0], Row::Header(s) if s.contains("2 / 3")));
            assert!(matches!(&rows[2], Row::Item(name, _, Cmd::Uninstall(cmd, _)) if name == first && cmd == &format!("remove {first}")));
        }
    }

    #[test]
    fn date_order_reads_dashes_and_puts_impossible_dates_last() {
        let apps = [program("Discord", "20262031"), program("Old", "20261115"), program("Roblox", "2026-12-20"), program("Undated", "")];
        let rows = apps_rows(&apps, "", AppOrder::Date);
        let names: Vec<_> = rows[2..].iter().map(|r| if let Row::Item(name, ..) = r { name.as_str() } else { "" }).collect();
        assert_eq!(names, ["Roblox", "Old", "Discord", "Undated"]);
    }

    #[test]
    fn size_order_puts_the_largest_first_and_unknown_sizes_last() {
        let sized = |name: &str, kb: u32| ext::App { kb, ..program(name, "") };
        let apps = [sized("Alpha", 0), sized("Beta", 20), sized("Gamma", 3000), sized("Omega", 20)];
        let rows = apps_rows(&apps, "", AppOrder::Size);
        let names: Vec<_> = rows[2..].iter().map(|r| if let Row::Item(name, ..) = r { name.as_str() } else { "" }).collect();
        assert_eq!(names, ["Gamma", "Beta", "Omega", "Alpha"]); // the same size: by name
        assert_eq!([AppOrder::Name, AppOrder::Date, AppOrder::Size].map(AppOrder::next), [AppOrder::Date, AppOrder::Size, AppOrder::Name]);
    }

    #[test]
    fn search_includes_late_entries_and_no_match_is_inert() {
        let apps: Vec<_> = (0..501).map(|i| program(&format!("Tool {i:03}"), "")).collect();
        assert_eq!(apps_rows(&apps, "", AppOrder::Name).len(), 503);
        assert!(matches!(&apps_rows(&apps, "500", AppOrder::Name)[2], Row::Item(name, _, _) if name == "Tool 500"));
        assert!(matches!(&apps_rows(&apps, "missing", AppOrder::Name)[..], [Row::Header(_), Row::Item(_, _, Cmd::AppsSort), Row::Info(_, _)]));
    }

    #[test]
    fn search_stays_in_the_title_area_at_different_scales() {
        for dpi in [96, 120, 144, 192] {
            for width in [680, 720, 940, 1600] {
                let cw = width * dpi / 96;
                let (r, e) = search_rect(cw, dpi);
                assert!(r.left > col(cw, dpi).0 && r.right <= cw && r.bottom <= HEAD * dpi / 96);
                assert!(r.left < e.left && e.left < e.right && e.right < r.right && r.top < e.top && e.bottom < r.bottom);
            }
        }
    }

    #[test]
    fn toggle_state_follows_value_and_default() {
        assert!(is_on(Some(0), 0, 1)); // dark theme: value 0 is "on"
        assert!(!is_on(Some(1), 0, 1));
        assert!(!is_on(None, 0, 1)); // no value: light theme
        assert!(!is_on(None, 1, 0)); // accent on title bars is off by default
    }

    #[test]
    fn rows_are_hit_by_position() {
        let rows: Vec<Row> = (0..3).map(|_| Row::Info(String::new(), String::new())).collect();
        let p = |v: i32| v;
        assert_eq!(row_at(&rows, 10, 76, 0, &p), None); // above the first row
        assert_eq!(row_at(&rows, 76, 76, 0, &p), Some(0));
        assert_eq!(row_at(&rows, 76 + 52 * 2 + 51, 76, 0, &p), Some(2));
        assert_eq!(row_at(&rows, 76 + 52 * 3, 76, 0, &p), None); // below the last row
    }

    #[test]
    fn short_pages_do_not_scroll_and_long_ones_stop_at_the_end() {
        let rows = |n: usize| -> Vec<Row> { (0..n).map(|_| Row::Info(String::new(), String::new())).collect() };
        assert_eq!(max_scroll(&rows(3), 620), 0);
        assert_eq!(max_scroll(&rows(20), 620), ROWS_TOP + ROW_H * 20 + 24 - 620);
    }

    #[test]
    fn every_page_has_its_keys() {
        assert_eq!(pages().len(), PAGE_KEYS.len());
        assert_eq!(page_for("ms-settings:network-status"), 3);
    }

    #[test]
    fn the_arrangement_picture_maps_both_ways_and_keeps_displays_inside() {
        let mons = [display::Mon { x: 0, y: 0, w: 1920, h: 1080, primary: true }, display::Mon { x: 1920, y: 0, w: 1280, h: 1024, primary: false }];
        let bx = RECT { left: 100, top: 20, right: 500, bottom: 180 };
        let m = arr_map(&mons, bx);
        let (x0, y0) = m.dev(0, 0);
        let (x1, y1) = m.dev(3200, 1080);
        assert!(x0 >= bx.left && y0 >= bx.top && x1 <= bx.right && y1 <= bx.bottom);
        let (bx2, by2) = m.dev(1920, 500);
        assert!((m.desk(bx2, by2).0 - 1920).abs() <= 8 && (m.desk(bx2, by2).1 - 500).abs() <= 8); // round trip within a few pixels
    }

    #[test]
    fn slider_maps_position_to_whole_percent() {
        assert_eq!(slider_value(100, 100, 300), 0.0);
        assert_eq!(slider_value(200, 100, 300), 0.5);
        assert_eq!(slider_value(900, 100, 300), 1.0); // dragged past the end
        assert_eq!(slider_value(-5, 100, 300), 0.0);
    }

    #[test]
    fn names_and_pages() {
        assert_eq!(os_name("Windows 10 Pro", 26100), "Windows 11 Pro");
        assert_eq!(os_name("Windows 10 Pro", 19045), "Windows 10 Pro");
        assert_eq!(gb(16 << 30), "16.0 GB");
        assert_eq!((page_for("ms-settings:about"), page_for("more"), page_for("ms-settings:display"), page_for("")), (ABOUT_PAGE, 0, 0, 0));
        assert_eq!(page_for_with("ms-settings:taskbar", true), TOPBAR_PAGE);
        assert_eq!(page_for_with("topbar", true), TOPBAR_PAGE);
        assert_eq!(page_for_with("ms-settings:taskbar", false), 0);
        assert_eq!(page_for_with("ms-settings:personalization-colors", true), PERSONAL_PAGE);
        assert_eq!(page_for_with("ms-settings:personalization-background", true), WALL_PAGE);
        assert_eq!(page_for("ms-settings:winrust"), WINRUST_UPDATE_PAGE);
        assert_eq!(page_for("winrust-update://apply/v0.8.8"), WINRUST_UPDATE_PAGE);
        assert_eq!(page_for("ms-settings:windowsupdate"), WU_PAGE);
        assert_eq!(page_for("ms-settings:windowsdefender"), SECURITY_PAGE);
        assert_eq!(page_for("ms-settings:shortcuts"), SHORTCUTS_PAGE);
        assert_eq!(page_for("ms-settings:personalization-background"), WALL_PAGE);
        assert_eq!(page_for("ms-settings:lockscreen"), WALL_PAGE);
        assert_eq!(page_for("lockscreen"), WALL_PAGE);
        assert_eq!(page_for("wallpaper"), WALL_PAGE);
        assert_eq!(page_for("ms-settings:defaultapps"), DEFAULT_APPS_PAGE);
        assert_eq!((page_for("ms-settings:sound"), page_for("ms-settings:personalization-colors")), (1, 8));
        assert_eq!((page_for("bluetooth"), page_for("apps"), page_for("update"), page_for("network")), (BT_PAGE, APPS_PAGE, WU_PAGE, NET_PAGE));
        assert_eq!((page_for("ms-settings:powersleep"), page_for("ms-settings:storagesense")), (2, 2));
        assert_eq!((start_page(None), start_page(Some("")), start_page(Some("  ")), start_page(Some("ms-settings:")), start_page(Some(" MS-Settings: "))), (None, None, None, None, None));
        assert_eq!((start_page(Some("ms-settings:display")), start_page(Some("sound"))), (Some(0), Some(1)));
    }
}
