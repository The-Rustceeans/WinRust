//! topbar: window events and the keyboard hook helpers.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

thread_local! {
    pub(super) static APP_FG: Cell<HWND> = const { Cell::new(null_mut()) }; // last foreground window that is not ours: the language button acts on it
}

/// The app window the user is typing in: the foreground window, or, while our own bar / panel / menu holds the
/// foreground (after a right click, a closed Start...), the last app window that had it.
pub(super) unsafe fn app_window() -> HWND {
    let fg = GetForegroundWindow();
    let mut pid = 0u32;
    GetWindowThreadProcessId(fg, &mut pid);
    if !fg.is_null() && pid != std::process::id() {
        APP_FG.set(fg);
        return fg;
    }
    let last = APP_FG.get();
    if IsWindow(last) != 0 { last } else { fg }
}

/// Whether a view signature change warrants repainting the bar.
pub(crate) fn should_repaint(sig: u64, last: u64) -> bool {
    sig != last
}

/// Repaints (GDI+, the costly part) only when something shown changed.
pub(super) unsafe fn repaint_if_changed(hwnd: HWND, tick: bool) {
    if tick && mac_dock() {
        mac::tick(hwnd);
        second::tick();
    } else if tick {
        mac::corner_hide();
    }
    let (last, _) = SIG.get();
    let s = view_sig();
    if should_repaint(s, last) {
        SIG.set((s, 0));
        InvalidateRect(hwnd, null(), 0);
        second::invalidate();
    }
}

/// Pure filter deciding whether a WinEvent for a window can change taskbar buttons.
pub(crate) fn win_event_relevant(ev: u32, known: bool, top: bool, visible: bool, tool_only: bool, uncombine: bool) -> bool {
    match ev {
        0x8001 | 0x8003 | 0x8017 => known, // destroyed, hidden, cloaked: only relevant if already on the bar
        0x800C => if known { uncombine } else { top && visible && !tool_only }, // title set
        0x8000 | 0x8002 | 0x8018 => known || (top && visible && !tool_only), // created, shown, uncloaked
        _ => known || top, // minimize start/end
    }
}

/// Centers Windows' `OpenWith.exe` dialog once when it opens (it can spawn off-screen without Explorer as the shell).
/// If the user later drags the dialog, it stays where they put it until closed and reopened.
unsafe fn center_open_with_once(ev: u32, w: HWND) {
    use std::sync::atomic::AtomicUsize;
    static LAST_HWND: AtomicUsize = AtomicUsize::new(0);
    let key = w as usize;
    if ev == 0x8001 {
        if LAST_HWND.load(Relaxed) == key {
            LAST_HWND.store(0, Relaxed);
        }
        return;
    }
    if !matches!(ev, 0x0003 | 0x8002 | 0x8018) || LAST_HWND.load(Relaxed) == key || GetAncestor(w, GA_PARENT) != GetDesktopWindow() {
        return;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(w, &mut pid);
    if pid != 0 && i18n::proc::exe_name(pid).is_some_and(|n| n.eq_ignore_ascii_case("openwith.exe")) && i18n::place::reposition_dialog(w as _, true) {
        LAST_HWND.store(key, Relaxed);
    }
}

/// Window events (WINEVENT_OUTOFCONTEXT: delivered on the bar's thread inside GetMessageW). Instead of enumerating every
/// window twice a second, the bar looks again ~30 ms after something that can change a button happened.
pub(super) unsafe extern "system" fn win_event(_: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK, ev: u32, w: HWND, id: i32, child: i32, _: u32, _: u32) {
    if id != 0 || child != 0 || w.is_null() {
        return; // only whole windows (not carets, cursors, parts of controls)
    }
    center_open_with_once(ev, w);
    if ev == 0x8001 || (ev == 0x8003 && IsWindowVisible(w) == 0) {
        snap_group::remove_window(w);
        sw_remove_window(w); // EVENT_OBJECT_DESTROY / HIDE (including apps that close to the tray)
        drop_target::note_window(w, false); // gone or hidden: a drag can bring it no more
    }
    let bar = BAR.load(Relaxed) as HWND;
    if bar.is_null() {
        return;
    }
    let known = || BTNS.with_borrow(|b| b.iter().any(|b| b.wins.contains(&w)));
    let top = || GetAncestor(w, GA_PARENT) == GetDesktopWindow();
    let relevant = match ev {
        0x0003 => {
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            if w == GetForegroundWindow() {
                tray_foreground_changed(w, pid);
                update_remote_fg(w);
                drop_target::note_window(w, true); // the activation history a drag's bring picks from
            }
            if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId() { return; }
            if crate::run::suppressing_stock_start() && crate::run::is_stock_start(w) {
                let launcher = crate::run::launcher_hwnd();
                let prev = APP_FG.get();
                let valid_prev = !prev.is_null() && IsWindow(prev) != 0 && IsWindowVisible(prev) != 0 && !crate::run::is_stock_start(prev);
                let target = fly::current_hwnd()
                    .or_else(|| (!launcher.is_null() && IsWindowVisible(launcher) != 0).then_some(launcher))
                    .or_else(|| valid_prev.then_some(prev));
                if let Some(target) = target.filter(|&t| t != w) {
                    crate::run::allow_fg(target);
                    force_fg(target);
                }
            } else {
                APP_FG.set(w);
                fly::on_external_foreground();
            }
            island::wake(); // back on top of the newly active app at once
            shelf::update(); // the dot under the app in front
            second::notches();
            clear_bar_reveal();
            fs_update(bar); // EVENT_SYSTEM_FOREGROUND: the active button and fullscreen may change
            if opt(Opt::NoLang) == 0 || mac_dock() {
                refresh_lang();
            }
            true
        }
        _ => {
            let known = known();
            let top = if known { false } else { top() };
            let visible = if top { IsWindowVisible(w) != 0 } else { false };
            let tool_only = if visible {
                let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
                ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_APPWINDOW == 0
            } else {
                false
            };
            win_event_relevant(ev, known, top, visible, tool_only, uncombine())
        }
    };
    if relevant && !WIN_DIRTY.replace(true) {
        SetTimer(bar, 8, 30, None);
    }
}

/// Stream the same length and ordered pairs as a Vec, without allocating per button.
fn hash_windows(wins: &[HWND], mut iconic: impl FnMut(HWND) -> i32, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    wins.len().hash(h);
    for &w in wins {
        (w as usize, iconic(w)).hash(h);
    }
}

/// Hash of the window buttons, tray icons and system status.
pub(super) unsafe fn view_sig() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::devbat::list().hash(&mut h);
    BTNS.with_borrow(|buttons| {
        for b in buttons {
            (b.pin, b.icon as usize, &b.title).hash(&mut h);
            hash_windows(&b.wins, |w| IsIconic(w), &mut h);
        }
    });
    let p = pal();
    (uncombine(), GetForegroundWindow() as usize, BAT.get(), (CHARGING.load(Relaxed), SAVER.load(Relaxed)), VOL.get(), WIFI.get(), INET.get(), EXPLORER_UP.load(Relaxed), clock_texts()).hash(&mut h);
    (style().name(), p.bg, p.text, p.accent, i18n::style::bar_opacity(), opt(Opt::FlatBar), i18n::style::glass_cfg(), i18n::style::icon_size(), i18n::style::custom_colors()).hash(&mut h);
    PINS.with_borrow(|pins| pins.iter().for_each(|p| (p.icon as usize, p.file_manager).hash(&mut h)));
    TAPPS.with_borrow(|t| t.iter().for_each(|x| (x.hwnd as usize, x.uid, x.icon as usize, x.hidden, &x.tip).hash(&mut h)));
    h.finish()
}

/// Presses the keys in order, releases them in reverse (e.g. Win+A).
pub(super) unsafe fn keys(vks: &[u16]) {
    let send = |vk: u16, up: bool| {
        let i = key_input(vk, if up { KEYEVENTF_KEYUP } else { 0 }, SYNTH_TAG);
        SendInput(1, &i, size_of::<INPUT>() as i32);
    };
    vks.iter().for_each(|&v| send(v, false));
    vks.iter().rev().for_each(|&v| send(v, true));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::{DefaultHasher, Hash, Hasher};

    #[test]
    fn streamed_windows_match_collected_signature() {
        let wins = [10usize as HWND, 20usize as HWND, 30usize as HWND];
        for n in 0..=wins.len() {
            let mut actual = DefaultHasher::new();
            let mut expected = DefaultHasher::new();
            let mut calls = 0;
            hash_windows(&wins[..n], |w| {
                calls += 1;
                i32::from(w == wins[1])
            }, &mut actual);
            [(10usize, 0i32), (20, 1), (30, 0)][..n].hash(&mut expected);
            assert_eq!(calls, n);
            assert_eq!(actual.finish(), expected.finish());
        }
    }

    #[test]
    fn should_repaint_only_when_signature_changes() {
        assert!(!should_repaint(42, 42));
        assert!(should_repaint(43, 42));
        assert!(should_repaint(0, u64::MAX));
    }

    #[test]
    fn win_event_filter_drops_irrelevant_hidden_and_tool_events() {
        // Destroy (0x8001), Hide (0x8003), Cloaked (0x8017): only relevant for windows already on the bar
        for ev in [0x8001, 0x8003, 0x8017] {
            assert!(win_event_relevant(ev, true, false, false, false, false));
            assert!(!win_event_relevant(ev, false, true, true, false, false));
        }
        // Create (0x8000), Show (0x8002), Uncloaked (0x8018): ignore hidden, child, or tool-only unknown windows
        for ev in [0x8000, 0x8002, 0x8018] {
            assert!(win_event_relevant(ev, true, false, false, false, false));
            assert!(win_event_relevant(ev, false, true, true, false, false));
            assert!(!win_event_relevant(ev, false, false, true, false, false));
            assert!(!win_event_relevant(ev, false, true, false, false, false));
            assert!(!win_event_relevant(ev, false, true, true, true, false));
        }
        // Name change (0x800C): known windows only matter when uncombined; unknown only if visible top-level non-tool
        assert!(!win_event_relevant(0x800C, true, true, true, false, false));
        assert!(win_event_relevant(0x800C, true, true, true, false, true));
        assert!(win_event_relevant(0x800C, false, true, true, false, false));
        assert!(!win_event_relevant(0x800C, false, true, false, false, false));
        assert!(!win_event_relevant(0x800C, false, true, true, true, false));
    }
}
