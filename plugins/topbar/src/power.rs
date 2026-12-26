//! topbar: the power button, its menus and the keys in front of the pins.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;


mod actions;
mod dialog;
mod close;
mod paint;

pub(crate) use actions::{power_keys, power_name, hibernate_glyph, power_shown, set_power_shown, power_confirm, power_question, power_verb, power_cancel, ask_power, power_click, restart_menu, sleep_menu, start_power, start_power_shown, visible_start_power, toggle_power_bit, has_other_accounts, switch_user};
pub(crate) use close::{close_bar};
pub(crate) use dialog::{Button, ask_choice, confirm};
pub(crate) use paint::{paint_power, symbol_font, tools_keys, lead_icon, lead_keys, paint_lead, search_field, search_slots, SEARCH_GLYPH};
#[cfg(test)]
use actions::{pill_keys};
#[cfg(test)]
use close::{CloseEnv, CloseOutcome, SavedProc, close_bar_with};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_icon_sizes_reach_every_button_and_tray() {
        // Settings are cached process-wide. Exercise the real drawing path without
        // overwriting any user preference or racing other tests.
        const CHILD: &str = "WINRUST_ICON_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let profile = std::env::temp_dir().join(format!("winrust-icon-test-{}", std::process::id()));
            let result = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "power::tests::taskbar_icon_sizes_reach_every_button_and_tray", "--nocapture"])
                .env(CHILD, "1").env("APPDATA", &profile).env("ProgramData", &profile)
                .env("WINRUST_STYLE", "win11-light").output().unwrap();
            let _ = std::fs::remove_dir_all(&profile);
            assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
                "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
            return;
        }
        let set = |k: Opt, v| opt_vals()[k as usize].store(v, Relaxed);
        set(Opt::RecycleBin, 1);
        set(Opt::NavigationIconPx, 24);
        set(Opt::TrayIconPx, 22);
        let client = RECT { left: 0, top: 0, right: 512, bottom: 56 };
        let width = |r: RECT| r.right - r.left;
        let tray = [width(tray::main_icon_bounds(client, 48)), width(tray::overflow_icon_bounds(0, 1))];
        unsafe {
            use windows_sys::Win32::Graphics::Gdi::GetPixel;
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 512, 56);
            ReleaseDC(null_mut(), screen);
            assert!(!bitmap.is_null() && !dc.is_null());
            let old = SelectObject(dc, bitmap);
            let mut l = layout(1920);
            l.power = (304, 400);
            l.x0 = 80;
            l.bw = 48;
            l.gap = 4;
            let cell = |x, w| RECT { left: x, right: x + w, top: 4, bottom: 52 };
            let f = bar_fonts()[2];
            let prev = SelectObject(dc, f);
            let draw = |px| {
                set(Opt::NavigationIconPx, px);
                fill(dc, client, pal().bg, 0);
                paint_lead(dc, &l, NONE, f, cell);
                paint_power(dc, &l, NONE, f, cell);
                let span = |r: RECT| {
                    let bg = GetPixel(dc, r.left, 6);
                    let mut cols = (r.left..r.right).filter(|&x| (6..50).any(|y| GetPixel(dc, x, y) != bg));
                    let first = cols.next().expect("missing taskbar icon");
                    cols.next_back().unwrap_or(first) - first + 1
                };
                [span(cell(l.gear_x, GEAR_X.1)), span(cell(l.lead_pos(SEARCH).unwrap(), l.bw)),
                    span(cell(l.lead_pos(TASKVIEW).unwrap(), l.bw)), span(cell(l.lead_pos(TRASH).unwrap(), l.bw)),
                    span(cell(l.power.0 + 3, 26))]
            };
            let auto = draw(0);
            let fixed = draw(24);
            let reset = draw(0);
            SelectObject(dc, prev);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            eprintln!("gear/search/task view/recycle bin/power: {auto:?} -> {fixed:?}, tray: {tray:?}");
            assert_eq!(auto, reset);
            assert!(fixed.into_iter().zip(auto).all(|(new, old)| new > old));
            assert_eq!(tray, [22, 22]);

            // Network, volume and battery stand next to the tray icons and have their size, whatever "Icons" says.
            assert_eq!(status_sc(16), 22);
            set(Opt::TrayIconPx, 0);
            assert_eq!(status_sc(16), 16);
            set(Opt::TrayIconPx, 22);

            // The flyout has its own scale (1 here), independently of a 150% bar.
            SCALE.set(1.5);
            assert_eq!(tray::tray_px(), 22);
            assert_eq!(width(tray::main_icon_bounds(client, 48)), 33);
            assert_eq!(width(tray::overflow_icon_bounds(0, 1)), 22);
        }
    }

    struct FakeCloseEnv {
        ready_seq: Vec<bool>,
        ready_i: usize,
        start_ok: bool,
        overlay: Vec<SavedProc>,
        desktop: Vec<SavedProc>,
        log: Vec<String>,
    }

    impl FakeCloseEnv {
        fn new(ready_seq: Vec<bool>, start_ok: bool) -> Self {
            Self {
                ready_seq,
                ready_i: 0,
                start_ok,
                overlay: vec![SavedProc { exe: PathBuf::from(r"C:\Program Files\rust-explorer\rs-shell.exe"), arg: "--overlay" }],
                desktop: vec![SavedProc { exe: PathBuf::from(r"C:\Program Files\rust-explorer\rust-explorer.exe"), arg: "--desktop" }],
                log: vec![],
            }
        }
    }

    impl CloseEnv for FakeCloseEnv {
        fn explorer_ready(&mut self) -> bool {
            let v = self.ready_seq.get(self.ready_i).copied().unwrap_or_else(|| self.ready_seq.last().copied().unwrap_or(false));
            self.ready_i += 1;
            v
        }
        fn stop_overlay(&mut self) -> Vec<SavedProc> {
            self.log.push("stop_overlay".into());
            self.overlay.clone()
        }
        fn release_host(&mut self) {
            self.log.push("release_host".into());
        }
        fn stop_desktop(&mut self) -> Vec<SavedProc> {
            self.log.push("stop_desktop".into());
            self.desktop.clone()
        }
        fn start_explorer(&mut self) -> bool {
            self.log.push("start_explorer".into());
            self.start_ok
        }
        fn sleep_tick(&mut self) {
            self.log.push("sleep".into());
        }
        fn cleanup_failed_explorer(&mut self) {
            self.log.push("cleanup_failed_explorer".into());
        }
        fn respawn(&mut self, procs: &[SavedProc]) {
            for p in procs {
                self.log.push(format!("respawn:{}", p.arg));
            }
        }
        fn restore_host(&mut self) {
            self.log.push("restore_host".into());
        }
        fn close_window(&mut self) {
            self.log.push("close_window".into());
        }
    }

    #[test]
    fn every_power_action_has_its_own_question() {
        let qs: Vec<&str> = (0..=6).map(power_question).collect();
        assert!(qs.iter().all(|q| q.ends_with('?') || q.ends_with('？') || q.ends_with(" ?")), "{qs:?}");
        for (i, a) in qs.iter().enumerate() {
            assert!(qs.iter().skip(i + 1).all(|b| a != b), "two actions share a question: {qs:?}");
        }
    }

    #[test]
    fn closes_directly_when_explorer_is_already_ready() {
        let mut env = FakeCloseEnv::new(vec![true], true);
        assert_eq!(close_bar_with(&mut env, 5), CloseOutcome::Closed);
        assert_eq!(env.log, ["stop_overlay", "close_window"]);
    }

    #[test]
    fn hidden_native_taskbar_still_counts_as_ready_and_closes_directly() {
        // settings::explorer_ready() checks shell window + Shell_TrayWnd owner PID, not visibility.
        let mut env = FakeCloseEnv::new(vec![true], false);
        assert_eq!(close_bar_with(&mut env, 5), CloseOutcome::Closed);
        assert_eq!(env.log, ["stop_overlay", "close_window"]);
    }

    #[test]
    fn replace_explorer_releases_host_and_desktop_before_starting_explorer() {
        let mut env = FakeCloseEnv::new(vec![false, false, true, true], true);
        assert_eq!(close_bar_with(&mut env, 10), CloseOutcome::Closed);
        assert_eq!(env.log, ["stop_overlay", "release_host", "stop_desktop", "start_explorer", "sleep", "sleep", "close_window"]);
    }

    #[test]
    fn rolls_back_when_explorer_fails_to_start() {
        let mut env = FakeCloseEnv::new(vec![false], false);
        assert_eq!(close_bar_with(&mut env, 5), CloseOutcome::RolledBack);
        assert_eq!(env.log, ["stop_overlay", "release_host", "stop_desktop", "start_explorer", "cleanup_failed_explorer", "respawn:--desktop", "respawn:--overlay", "restore_host"]);
    }

    #[test]
    fn rolls_back_when_explorer_times_out() {
        let mut env = FakeCloseEnv::new(vec![false], true);
        assert_eq!(close_bar_with(&mut env, 3), CloseOutcome::RolledBack);
        assert_eq!(env.log, ["stop_overlay", "release_host", "stop_desktop", "start_explorer", "sleep", "sleep", "cleanup_failed_explorer", "respawn:--desktop", "respawn:--overlay", "restore_host"]);
    }

    #[test]
    fn find_other_ignores_host_hwnd_from_another_thread() {
        unsafe {
            let w = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, -28000, -24900, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!w.is_null());
            let prev = HOST_HWND.swap(w as isize, Relaxed);
            let target = w as usize;
            let seen_by_other = thread::spawn(move || find_other("STATIC") as usize == target).join().unwrap();
            HOST_HWND.store(prev, Relaxed);
            DestroyWindow(w);
            assert!(!seen_by_other);
        }
    }

    #[test]
    fn pill_keys_follow_keyboard_shown_and_hibernate() {
        assert_eq!(pill_keys(true, true, true, 0), [KEYB, POW_R, POW_H, POW_S]);
        assert_eq!(pill_keys(true, true, false, 0), [KEYB, POW_R, POW_S]);
        assert_eq!(pill_keys(true, false, true, 0), [KEYB]);
        assert_eq!(pill_keys(true, false, false, 0), [KEYB]);
        assert_eq!(pill_keys(false, true, true, 0), [POW_R, POW_H, POW_S]);
        assert_eq!(pill_keys(false, true, false, 0), [POW_R, POW_S]);
        assert!(pill_keys(false, false, true, 0).is_empty());
        assert!(pill_keys(false, false, false, 0).is_empty());
    }

    #[test]
    fn pill_keys_follow_power_order() {
        let all = [
            [POW_R, POW_H, POW_S],
            [POW_R, POW_S, POW_H],
            [POW_H, POW_R, POW_S],
            [POW_H, POW_S, POW_R],
            [POW_S, POW_H, POW_R],
            [POW_S, POW_R, POW_H],
        ];
        for (i, want) in all.iter().enumerate() {
            let order = i as u32;
            assert_eq!(pill_keys(false, true, true, order), *want);
            assert_eq!(pill_keys(true, true, true, order), [KEYB, want[0], want[1], want[2]]);
            // with hibernation off the two left keep the preset's relative order
            let two = if i < 3 { [POW_R, POW_S] } else { [POW_S, POW_R] };
            assert_eq!(pill_keys(false, true, false, order), two);
            assert_eq!(pill_keys(true, true, false, order), [KEYB, two[0], two[1]]);
            assert_eq!(pill_keys(false, false, true, order), [] as [i32; 0]);
        }
        assert_eq!(pill_keys(false, true, true, 99), [POW_R, POW_H, POW_S]);
        assert_eq!(pill_keys(true, true, false, 99), [KEYB, POW_R, POW_S]);
        assert_eq!(pill_keys(true, true, true, u32::MAX), [KEYB, POW_R, POW_H, POW_S]);
    }

    #[test]
    fn hibernate_glyph_is_the_clock() {
        assert_eq!(hibernate_glyph(), "\u{E823}");
    }
}
