//! Pure shortcut-table matchers for the low-level keyboard hook.

use super::*;

/// The modifiers Windows holds around the F22 it injects for a three-finger tap set to "Search": exactly Win+Ctrl+Shift.
pub(super) fn touchpad_search_tap(mods: u32) -> bool {
    mods == sc::MOD_WIN | sc::MOD_CONTROL | sc::MOD_SHIFT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TouchpadGesture { Search, ShowDesktop, TaskView }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InjectedAction { Pass, Swallow, Trigger(TouchpadGesture), MaskWinRelease }

/// Matches synthetic Win chords Windows' Precision Touchpad driver injects for multi-finger gestures:
/// 3/4-finger tap (`Win+Ctrl+Shift+F22`), swipe down (`Win+D`), and swipe up (`Win+Tab` when Explorer is absent).
pub(super) fn match_touchpad_gesture(
    vk: u32,
    mods: u32,
    remote_fg: bool,
    explorer_up: bool,
    own_probe: bool,
) -> Option<TouchpadGesture> {
    if remote_fg || own_probe {
        return None;
    }
    if vk == VK_F22 as u32 && touchpad_search_tap(mods) {
        Some(TouchpadGesture::Search)
    } else if vk == b'D' as u32 && mods == sc::MOD_WIN {
        Some(TouchpadGesture::ShowDesktop)
    } else if vk == VK_TAB as u32 && mods == sc::MOD_WIN && !explorer_up {
        Some(TouchpadGesture::TaskView)
    } else {
        None
    }
}

/// Tracks the held key and Win-release masking for injected Precision Touchpad gestures so repeats do not re-fire,
/// matching key-ups are swallowed even if Win releases first, and the injected Win release does not open stock Start.
pub(super) fn step_injected_gesture(
    swallowed: &AtomicU32,
    mask_win: &AtomicBool,
    vk: u32,
    down: bool,
    gesture: Option<TouchpadGesture>,
) -> InjectedAction {
    let is_win = matches!(vk as u16, VK_LWIN | VK_RWIN);
    if !down {
        if is_win && mask_win.swap(false, Relaxed) {
            return InjectedAction::MaskWinRelease;
        }
        let matched = vk != 0 && swallowed.compare_exchange(vk, 0, Relaxed, Relaxed).is_ok();
        return if matched || gesture.is_some() { InjectedAction::Swallow } else { InjectedAction::Pass };
    }
    if is_win {
        swallowed.store(0, Relaxed);
        mask_win.store(false, Relaxed);
        return InjectedAction::Pass;
    }
    match gesture {
        Some(g) if swallowed.swap(vk, Relaxed) != vk => {
            mask_win.store(true, Relaxed);
            InjectedAction::Trigger(g)
        }
        Some(_) => InjectedAction::Swallow,
        None => {
            if vk != 0 {
                let _ = swallowed.compare_exchange(vk, 0, Relaxed, Relaxed);
            }
            InjectedAction::Pass
        }
    }
}

/// Ctrl+Esc and nothing else held (Ctrl+Shift+Esc is the Task Manager), unless the user gave it to an action of their own.
pub(super) fn ctrl_esc_start(table: &sc::Table, mods: u32, vk: u32) -> bool {
    mods == sc::MOD_CONTROL && vk == VK_ESCAPE as u32 && !sc::ALL.iter().any(|a| a.global() && table[*a as usize].matches(mods, vk))
}

#[test]
fn ctrl_esc_opens_start_and_its_neighbours_stay_windows_own() {
    const ESC: u32 = VK_ESCAPE as u32;
    let mut table = sc::ALL.map(|a| a.default());
    assert!(ctrl_esc_start(&table, sc::MOD_CONTROL, ESC));
    for mods in [0, sc::MOD_CONTROL | sc::MOD_SHIFT, sc::MOD_CONTROL | sc::MOD_ALT, sc::MOD_CONTROL | sc::MOD_WIN] {
        assert!(!ctrl_esc_start(&table, mods, ESC));
    }
    assert!(!ctrl_esc_start(&table, sc::MOD_CONTROL, VK_TAB as u32));
    table[Action::BarClip as usize] = sc::Shortcut::new(sc::MOD_CONTROL, ESC);
    assert!(!ctrl_esc_start(&table, sc::MOD_CONTROL, ESC));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShellHook { Files, Desktop, Settings, Terminal }

pub(super) fn match_shell_hook(table: &i18n::shortcuts::Table, cur: u32, vk: u32) -> Option<ShellHook> {
    [
        (Action::ShellOpenFiles, ShellHook::Files),
        (Action::ShellShowDesktop, ShellHook::Desktop),
        (Action::ShellOpenSettings, ShellHook::Settings),
        (Action::ShellOpenTerminal, ShellHook::Terminal),
    ]
    .into_iter()
    .find_map(|(act, hook)| table[act as usize].matches(cur, vk).then_some(hook))
}

/// Default Win+E belongs to WinRust only while its file manager replaces Explorer. Otherwise leave the key
/// to Windows or to another file manager's integration (e.g. Arke, #1070); a user's own remap is still ours.
pub(super) fn owns_shell_hook(act: ShellHook, files_default: bool, has_file_manager: bool) -> bool {
    act != ShellHook::Files || !files_default || has_file_manager
}

pub(super) fn match_window_mgmt_hook(table: &i18n::shortcuts::Table, cur: u32, vk: u32, explorer_up: bool) -> Option<(u32, usize, isize)> {
    use i18n::shortcuts::Action;
    for (act, msg, wp, lp) in [
        (Action::BarSnapLeft, WIN_ARROW, 0, 0),
        (Action::BarSnapRight, WIN_ARROW, 1, 0),
        (Action::BarSnapUp, WIN_ARROW, 2, 0),
        (Action::BarSnapDown, WIN_ARROW, 3, 0),
        (Action::BarMoveLeftMonitor, WIN_ARROW, 0, 1),
        (Action::BarMoveRightMonitor, WIN_ARROW, 1, 1),
        (Action::BarMinimizeAll, WIN_MIN, 0, 0),
        (Action::BarRestoreAll, WIN_MIN, 1, 0),
        (Action::BarMinimizeOthers, WIN_MIN, 2, 0),
    ] {
        let configured = table[act as usize];
        if (!explorer_up || configured != act.default()) && configured.matches(cur, vk) {
            return Some((msg, wp, lp));
        }
    }
    None
}

pub(super) fn matches_win_q_fallback(table: &i18n::shortcuts::Table, cur: u32, vk: u32) -> bool {
    use i18n::shortcuts::{self as sc, Action};
    vk == 0x51
        && cur == sc::MOD_WIN
        && table[Action::SearchWinS as usize] == Action::SearchWinS.default()
        && !sc::ALL.iter().any(|&a| a.global() && table[a as usize].matches(sc::MOD_WIN, 0x51))
}

/// The volume step (`VOLKEY`'s wParam) of a key the bar takes for itself without Explorer; None leaves the key to other programs.
pub(super) fn volume_key(vk: u32, disabled: bool) -> Option<usize> {
    if disabled { return None; }
    [VK_VOLUME_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE].iter().position(|&v| v as u32 == vk)
}

pub(super) fn matches_emoji_hook(table: &i18n::shortcuts::Table, cur: u32, vk: u32, explorer_up: bool, disabled: bool) -> bool {
    if disabled {
        return false;
    }
    use i18n::shortcuts::{self as sc, Action};
    let configured = table[Action::BarEmoji as usize];
    let is_default = configured == Action::BarEmoji.default();
    if (!explorer_up || !is_default) && configured.matches(cur, vk) {
        return true;
    }
    !explorer_up
        && is_default
        && cur == sc::MOD_WIN
        && vk == VK_OEM_1 as u32
        && !sc::ALL.iter().any(|&a| a.global() && table[a as usize].matches(sc::MOD_WIN, VK_OEM_1 as u32))
}

pub(super) fn matches_bar_toggle(table: &i18n::shortcuts::Table, cur: u32, vk: u32) -> bool {
    table[Action::BarToggle as usize].matches(cur, vk)
}

/// Win+A / Win+G / Win+N / Win+P when Explorer is absent (or Win was swallowed over a protected game).
/// Leaves Explorer's own bindings and any explicit global remap alone.
pub(super) fn panel_key(table: &sc::Table, mods: u32, vk: u32, shell_sees_win: bool) -> bool {
    !shell_sees_win && mods == sc::MOD_WIN && matches!(vk, 0x41 | 0x47 | 0x4E | 0x50)
        && !sc::ALL.iter().any(|a| a.global() && table[*a as usize].matches(mods, vk))
}

/// Whether this event is a new press of a Win+key shortcut, not the auto-repeat of the key in `held`.
pub(super) fn first_press(held: &AtomicU32, vk: u32, down: bool) -> bool {
    down && held.swap(vk, Relaxed) != vk
}

/// The key in `WIN_HELD` after this event. Pressing Win clears it too: a release on the UAC or lock screen never gets here.
pub(super) fn held_after(held: u32, vk: u32, down: bool) -> u32 {
    let win = matches!(vk as u16, VK_LWIN | VK_RWIN);
    let over = if down { win } else { held == vk };
    if over { 0 } else { held }
}

/// The Alt keys Windows still holds down although their release already went by.
pub(super) fn stuck_alt(seen: u8, system: u8) -> u8 {
    system & !seen
}

/// Tracks LAlt (1) and RAlt (2) from events the hook sees.
pub(super) fn alt_down_after(seen: u8, vk: u32, down: bool) -> u8 {
    let bit = match vk as u16 { VK_LMENU => 1, VK_RMENU => 2, VK_MENU if !down => 3, _ => return seen };
    if down { seen | bit } else { seen & !bit }
}

/// Stuck Alt keys to release on a non-Alt key-down, skipping AltGr (`Ctrl+RAlt`), remote desktop, and active Alt+Tab.
pub(super) fn alt_recovery_mask(seen: u8, system: u8, ctrl_down: bool, remote_fg: bool, switching: bool) -> u8 {
    if remote_fg || switching { return 0; }
    let stuck = stuck_alt(seen, system);
    if ctrl_down { stuck & !2 } else { stuck }
}

#[test]
fn a_held_win_shortcut_acts_once_per_press() {
    const WIN: u32 = VK_LWIN as u32;
    let presses = |keys: &[(u32, bool)]| {
        let held = AtomicU32::new(0);
        keys.iter().filter(|&&(vk, down)| {
            held.store(held_after(held.load(Relaxed), vk, down), Relaxed);
            vk != WIN && first_press(&held, vk, down)
        }).count()
    };
    let (win, one, one_up, two) = ((WIN, true), (0x31, true), (0x31, false), (0x32, true));
    assert_eq!(presses(&[win, one, one, one, one_up]), 1, "auto-repeat");
    assert_eq!(presses(&[win, one, one_up, one, one_up]), 2, "pressed twice while Win stays down");
    assert_eq!(presses(&[win, one, two, two]), 2, "another key");
    // UAC or the lock screen took the releases: the next Win press starts over
    assert_eq!(presses(&[win, one, win, one]), 2, "a lost release");
}
