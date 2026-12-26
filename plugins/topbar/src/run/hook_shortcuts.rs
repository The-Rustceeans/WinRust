//! Shortcut dispatch for the low-level keyboard hook (tiling, snipping, desktops, shell, and window management).

use super::*;
use super::desktops::switch_desktop;
use super::hook::held_mods;
use super::hook_match::{ShellHook, ctrl_esc_start, first_press, match_shell_hook, match_window_mgmt_hook, matches_bar_toggle, matches_emoji_hook, matches_win_q_fallback, owns_shell_hook, panel_key};
use super::synth::{queue_mask, suppress_start};

pub(super) unsafe fn handle_shortcuts(k: &KBDLLHOOKSTRUCT, down0: bool) -> bool {
    // Win+Shift+S is our own region clipper (also under Explorer); without explorer nobody opens the screen
    // capture either: PrtSc (when Windows is set to snip with it; otherwise it copies the screen by itself) does it here
    let held = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
    // Win counts as held also when it was swallowed (SendInput blocked): Windows then never saw it go down
    let held_win = || held(VK_LWIN) || held(VK_RWIN) || WIN_DOWN.load(Relaxed) != 0;
    // Win+L while Win was swallowed: Windows never sees the chord, so lock here
    if k.vkCode == b'L' as u32 && down0 && SWALLOWED_WIN.load(Relaxed) != 0 && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
        if !SWALLOWED_L.swap(true, Relaxed) {
            WIN_ALONE.store(false, Relaxed);
            CHORD_NEEDS_E8.store(false, Relaxed);
            WIN_DOWN.store(0, Relaxed);
            let _ = Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).creation_flags(NO_WINDOW).spawn();
        }
        return true;
    }
    // the shortcuts are the configurable ones (rust-shortcuts); only the lock-free cached table is read here
    let cur = held_mods(k);
    let is = |a: Action| sc::cached(a).matches(cur, k.vkCode);
    // a key between Win/Alt down and up: no Start menu or window menu bar on release
    let eat_win = || {
        if cur & sc::MOD_WIN != 0 {
            suppress_start();
        } else {
            WIN_ALONE.store(false, Relaxed);
            if cur & sc::MOD_ALT != 0 {
                queue_mask(0);
            }
        }
    };
    // the tiling shortcut (default Ctrl+Alt+T) runs the same action as the bar settings window, once per key press
    if k.vkCode == TILE_VK.load(Relaxed) && !down0 && TILE_KEY_DOWN.swap(false, Relaxed) {
        return true;
    }
    if down0 && is(Action::BarTile) {
        if !TILE_KEY_DOWN.swap(true, Relaxed) {
            eat_win();
            TILE_VK.store(k.vkCode, Relaxed);
            PostMessageW(BAR.load(Relaxed) as HWND, TILE_WINDOWS, 0, 0);
        }
        return true;
    }
    // the tiler's keys: only its switch is taken while it is off, the others stay with Windows
    {
        use crate::tiler::Command as T;
        let tiler_keys = [
            (Action::TilerToggle, T::Toggle), (Action::TilerLayout, T::Layout), (Action::TilerFloat, T::Float),
            (Action::TilerFocusLeft, T::FocusLeft), (Action::TilerFocusRight, T::FocusRight),
            (Action::TilerFocusUp, T::FocusUp), (Action::TilerFocusDown, T::FocusDown),
            (Action::TilerMoveLeft, T::MoveLeft), (Action::TilerMoveRight, T::MoveRight),
            (Action::TilerMoveUp, T::MoveUp), (Action::TilerMoveDown, T::MoveDown),
            (Action::TilerGapMore, T::GapMore), (Action::TilerGapLess, T::GapLess),
            (Action::TilerPromote, T::Promote), (Action::TilerWider, T::Wider), (Action::TilerNarrower, T::Narrower),
        ];
        for (action, command) in tiler_keys {
            if (matches!(command, T::Toggle) || crate::tiler::on()) && is(action) {
                if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                    eat_win();
                    PostMessageW(BAR.load(Relaxed) as HWND, TILER, command as usize, 0);
                }
                return true;
            }
        }
    }
    // HDR on or off (default Win+Alt+B, as in Windows, where only the Game Bar listens for it)
    if is(Action::BarHdr) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            eat_win();
            crate::quick::hdr_key();
        }
        return true;
    }
    // Win+Shift+R: record the screen, or end the recording
    if opt(Opt::NoSnip) == 0 {
        for (action, command) in [(Action::BarPinClipboard, 6), (Action::BarPinsVisible, 7), (Action::BarPinsPass, 8)] {
            if is(action) {
                if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                    eat_win();
                    if command != 6 || !crate::clip::route_pin() {
                        PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 8, command);
                    }
                }
                return true;
            }
        }
    }
    if crate::snip::records(opt(Opt::NoSnip) != 0, sc::cached(Action::BarRecord), cur, k.vkCode) {
        if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 6, 0);
        }
        return true;
    }
    let capture = crate::snip::owned(
        opt(Opt::NoSnip) != 0,
        crate::snip::external_capture_running(),
        EXPLORER_UP.load(Relaxed),
        opt(Opt::ShotAlways) != 0,
        sc::cached(Action::BarScreenshot),
        sc::cached(Action::BarSnip),
        cur,
        k.vkCode,
        down0,
    );
    // ShareX owns PrtSc while it runs (#1079); the process list is read only on that key press
    if let Some(capture) = capture.filter(|_| k.vkCode != VK_SNAPSHOT as u32 || !winrust_common::proc::list().iter().any(|(_, n)| n.eq_ignore_ascii_case("ShareX.exe"))) {
        if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
            if cur & sc::MOD_WIN != 0 {
                // a key between Win down and up, so Windows does not open Start on release (the same key keeps a
                // released Alt from opening the window's menu)
                suppress_start();
            } else {
                WIN_ALONE.store(false, Relaxed);
                if cur & sc::MOD_ALT != 0 {
                    // a key between Alt down and up, so Windows does not open the window's menu on release
                    queue_mask(0);
                }
            }
            let wp = match capture {
                crate::snip::Snip::Region => 0,
                crate::snip::Snip::Screen => 1,
                crate::snip::Snip::Window => 3,
            };
            // WIN_HELD above filters repeats until key-up. Identify the binding for this overlay.
            PostMessageW(BAR.load(Relaxed) as HWND, SNIP, wp, k.vkCode as LPARAM);
        }
        return true;
    }
    // Win+1..9: the n-th app button of the bar (Windows 11 taskbar behaviour)
    if (0x31..=0x39).contains(&k.vkCode) && held_win() && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            suppress_start(); // a key between Win down and up: no Start menu on release
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_NUM, k.vkCode as usize - 0x31, 0);
        }
        return true;
    }
    // Virtual desktop hotkeys (default Win+Ctrl+1..3 -> desktop 1..3, Win+` -> previous desktop)
    let desktop_id = [Action::Desktop1, Action::Desktop2, Action::Desktop3]
        .into_iter()
        .enumerate()
        .find_map(|(i, a)| is(a).then_some(i))
        .or_else(|| is(Action::DesktopPrev).then_some(usize::MAX));
    if let Some(id) = desktop_id {
        if !sc::is_modifier_vk(k.vkCode) {
            if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                eat_win();
                let need_win = cur & sc::MOD_WIN == 0;
                crate::shared::spawn(move || switch_desktop(if id == usize::MAX { PREV_DESKTOP.load(Relaxed) } else { id }, need_win));
            }
            return true;
        }
    }
    // Win+Space / Win+Shift+Space: without explorer nobody switches the keyboard layout (Alt+Shift still works, the
    // system handles that one itself). Our own Start in front: the system switcher's request never reaches the elevated
    // bar (UIPI drops it), so it is done here too (#105). Next to explorer its switcher is only the fallback (timer 7):
    // it can stop reacting to the key until explorer restarts. One input method: nothing to switch, the key goes on.
    if k.vkCode == VK_SPACE as u32 && held_win() && !held(VK_CONTROL) && !held(VK_MENU)
        && lang::takes_win_space(lang::CAN_SWITCH.load(Relaxed), system_switcher(), own_foreground(), lang::OWN_SWITCH.load(Relaxed))
    {
        if down0 {
            suppress_start(); // a key between Win down and up: no Start menu on release
            PostMessageW(BAR.load(Relaxed) as HWND, NEXT_LANG, held(VK_SHIFT) as usize, 0);
        }
        return true;
    }
    // Open files / Show desktop / Open settings / Open terminal: handled in this elevated hook
    // (default Win+E / Win+D / Win+I / Win+T)
    if let Some(act) = match_shell_hook(&sc::cached_table(), cur, k.vkCode) {
        if !sc::is_modifier_vk(k.vkCode) {
            let files_default = sc::cached(Action::ShellOpenFiles) == Action::ShellOpenFiles.default();
            if owns_shell_hook(act, files_default, file_manager::replacement().is_some()) {
                if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
                    eat_win();
                    match act {
                        ShellHook::Files => { crate::shared::spawn(|| unsafe { open_files_shortcut(); }); }
                        // Show desktop: the shortcut alone may be primary-only (setting read on each press)
                        ShellHook::Desktop => { crate::shared::spawn(winrust_common::desktop::toggle_shortcut); }
                        ShellHook::Settings => { crate::shared::spawn(|| winrust_common::settings::open("ms-settings:")); }
                        ShellHook::Terminal => { crate::shared::spawn(|| unsafe { open_terminal(); }); }
                    }
                }
                return true;
            }
        }
    }
    // Win+R: always our Run box, also while Explorer runs (lent to Settings, or not replaced): its own box is the plain one
    if is(Action::SearchRun) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            eat_win();
            run_box();
        }
        return true;
    }
    // Win+S / Win+Q: our search card when it runs (rust-search switches Windows' own search off, so they opened nothing)
    if is(Action::SearchWinS) || matches_win_q_fallback(&sc::cached_table(), cur, k.vkCode) {
        let h = launcher_hwnd();
        if !h.is_null() {
            if first_press(&WIN_HELD, k.vkCode, down0) {
                eat_win();
                show_launcher(h, LAUNCHER_SEARCH);
            }
            return true;
        }
    }
    // Win+V: clipboard history is Explorer's; without it, ours (#171)
    // (a shortcut of the user's own is ours also while Explorer runs: Explorer does not know it)
    if (!EXPLORER_UP.load(Relaxed) || sc::cached(Action::BarClip) != Action::BarClip.default()) && is(Action::BarClip) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_V, 0, 0);
        }
        return true;
    }
    // Win+. / Win+;: emoji picker is Explorer's; without it, ours (#581)
    // (a shortcut of the user's own is ours also while Explorer runs: Explorer does not know it)
    if matches_emoji_hook(&sc::cached_table(), cur, k.vkCode, EXPLORER_UP.load(Relaxed), opt(Opt::NoEmoji) != 0) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_EMOJI, 0, 0);
        }
        return true;
    }
    // Win+arrows (snap, maximize, minimize; with Shift Left/Right: to the next monitor), Win+M, Win+Shift+M and Win+Home
    // are Explorer's; without it, ours (a shortcut of the user's own is ours also while Explorer runs).
    // Ctrl+Win+Left/Right stay Windows' own (virtual desktops, also sent by switch_desktop).
    if let Some((msg, wp, lp)) = match_window_mgmt_hook(&sc::cached_table(), cur, k.vkCode, EXPLORER_UP.load(Relaxed)) {
        // once per press: a held key must not throw the window across every slot
        if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, msg, wp, lp);
        }
        return true;
    }
    // Win+Tab: Task View lives in Explorer; without it, our window grid, like the bar's button (#1424)
    if !EXPLORER_UP.load(Relaxed) && k.vkCode == VK_TAB as u32 && held_win() && !held(VK_CONTROL) && !held(VK_MENU) {
        if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_TAB, 0, 0);
        }
        return true;
    }
    // Win+X: our power-user menu (the one Start's right click opens); Explorer's needs its own taskbar, which is hidden
    if is(Action::BarPowerMenu) {
        if down0 {
            eat_win();
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_X, 0, 0);
        }
        return true;
    }
    // Show or hide the taskbar (unbound by default, configurable in Shortcuts, #2950)
    if matches_bar_toggle(&sc::cached_table(), cur, k.vkCode) {
        if first_press(&WIN_HELD, k.vkCode, down0) { eat_win(); PostMessageW(BAR.load(Relaxed) as HWND, BAR_TOGGLE, 0, 0); }
        return true;
    }
    // Win+A / Win+G / Win+N / Win+P while the shell is absent (or Win was swallowed over a protected game). Ignore auto-repeat.
    let shell_sees_win = EXPLORER_UP.load(Relaxed) && SWALLOWED_WIN.load(Relaxed) == 0;
    if cur == sc::MOD_WIN && panel_key(&sc::cached_table(), cur, k.vkCode, shell_sees_win) {
        if down0 && WIN_HELD.swap(k.vkCode, Relaxed) != k.vkCode {
            eat_win();
            SWALLOWED_KEYS.with_borrow_mut(|keys| if !keys.contains(&k.vkCode) { keys.push(k.vkCode); });
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_PANEL, k.vkCode as usize, 0);
        }
        return true;
    }
    // Ctrl+Esc is Windows' other key for Start: it opened the stock one, and the bar crashed (#2711)
    if ctrl_esc_start(&sc::cached_table(), cur, k.vkCode) {
        if first_press(&WIN_HELD, k.vkCode, down0) {
            queue_mask(0); // our own input: Start may take the focus, as after Win
            PostMessageW(BAR.load(Relaxed) as HWND, WIN_START, 0, 0);
        }
        return true;
    }
    false
}
