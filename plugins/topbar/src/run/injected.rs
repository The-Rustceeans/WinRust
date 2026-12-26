//! Injected Precision Touchpad / OEM three-finger gesture matching and dispatch for `WH_KEYBOARD_LL`.

use super::*;
use super::hook::held_mods;
use super::hook_match::{InjectedAction, alt_down_after, match_touchpad_gesture, step_injected_gesture};
use super::synth::{
    dispatch_touchpad_gesture, mask_injected_win_release, queue_alt_up, queue_enter_switch, queue_release,
};

/// True when `dwExtraInfo` marks a `SendInput` event injected by `topbar` itself (`PROBE_TAG` or `SYNTH_TAG`).
pub(super) fn is_own_synth(extra: usize) -> bool {
    extra == PROBE_TAG || extra == SYNTH_TAG
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InjectedSwitchAction {
    Pass,
    Swallow,
    Step { back: bool },
    CommitAlt,
    CommitEnter,
    Cancel,
    MaskAltRelease,
}

fn switch_nav_bit(vk: u32) -> u16 {
    match vk as u16 {
        VK_TAB => 1 << 0,
        VK_LEFT => 1 << 1,
        VK_RIGHT => 1 << 2,
        VK_UP => 1 << 3,
        VK_DOWN => 1 << 4,
        VK_RETURN => 1 << 5,
        VK_ESCAPE => 1 << 6,
        _ => 0,
    }
}

/// Tracks injected Precision Touchpad / OEM three-finger app-switching chords (`Alt+Tab`, `Alt+Shift+Tab`,
/// `Ctrl+Alt+Tab`, continuous arrow/Tab stepping, `Alt`-up / `Enter` commit, and `Esc` cancel).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct InjectedSwitchState {
    alt_commit: bool,
    mask_alt: bool,
    swallowed_mask: u16,
}

impl InjectedSwitchState {
    pub(super) fn step(
        &mut self,
        vk: u32,
        down: bool,
        mods: u32,
        switching: bool,
        remote_fg: bool,
        own_synth: bool,
    ) -> InjectedSwitchAction {
        if own_synth {
            return InjectedSwitchAction::Pass;
        }
        if remote_fg {
            *self = Self::default();
            return InjectedSwitchAction::Pass;
        }
        let is_alt = matches!(vk as u16, VK_LMENU | VK_RMENU | VK_MENU);
        if is_alt {
            if down {
                if !switching {
                    *self = Self::default();
                }
                return InjectedSwitchAction::Pass;
            }
            let commit = std::mem::take(&mut self.alt_commit);
            let mask = std::mem::take(&mut self.mask_alt);
            return if commit && switching {
                InjectedSwitchAction::CommitAlt
            } else if mask {
                InjectedSwitchAction::MaskAltRelease
            } else {
                InjectedSwitchAction::Pass
            };
        }
        let bit = switch_nav_bit(vk);
        if !down {
            if bit != 0 && self.swallowed_mask & bit != 0 {
                self.swallowed_mask &= !bit;
                return InjectedSwitchAction::Swallow;
            }
            return InjectedSwitchAction::Pass;
        }
        // Leave Win chords untouched (including 4-finger virtual desktop swipes: Win+Ctrl+Left/Right).
        if mods & sc::MOD_WIN != 0 {
            return InjectedSwitchAction::Pass;
        }
        if vk == VK_TAB as u32 && mods & sc::MOD_ALT != 0 {
            let back = mods & sc::MOD_SHIFT != 0;
            if !switching {
                self.alt_commit = mods & sc::MOD_CONTROL == 0;
            }
            self.mask_alt = true;
            self.swallowed_mask |= bit;
            return InjectedSwitchAction::Step { back };
        }
        if !switching {
            return InjectedSwitchAction::Pass;
        }
        match vk as u16 {
            VK_ESCAPE => {
                self.alt_commit = false;
                self.swallowed_mask |= bit;
                InjectedSwitchAction::Cancel
            }
            VK_RETURN => {
                self.alt_commit = false;
                self.swallowed_mask |= bit;
                InjectedSwitchAction::CommitEnter
            }
            VK_LEFT | VK_UP => {
                self.swallowed_mask |= bit;
                InjectedSwitchAction::Step { back: true }
            }
            VK_RIGHT | VK_DOWN => {
                self.swallowed_mask |= bit;
                InjectedSwitchAction::Step { back: false }
            }
            VK_TAB => {
                self.swallowed_mask |= bit;
                InjectedSwitchAction::Step { back: mods & sc::MOD_SHIFT != 0 }
            }
            _ => InjectedSwitchAction::Pass,
        }
    }
}

thread_local! {
    static INJECTED_SWITCH: Cell<InjectedSwitchState> = const { Cell::new(InjectedSwitchState { alt_commit: false, mask_alt: false, swallowed_mask: 0 }) };
}

/// Handles injected touchpad gestures (Win chords for tap/swipe-down/swipe-up, and `Alt+Tab` /
/// `Ctrl+Alt+Tab` + arrow/Tab stepping + `Alt`-up / `Enter` / `Esc` for 3-finger switch apps).
/// Returns `true` when the event was consumed and must not pass to `CallNextHookEx`.
pub(super) unsafe fn handle_injected_gesture(k: &KBDLLHOOKSTRUCT, down0: bool) -> bool {
    static SWALLOWED: AtomicU32 = AtomicU32::new(0);
    static MASK_WIN: AtomicBool = AtomicBool::new(false);

    let mods = held_mods(k);
    let remote = REMOTE_FG.load(Relaxed);
    let own = is_own_synth(k.dwExtraInfo);
    let g = match_touchpad_gesture(k.vkCode, mods, remote, EXPLORER_UP.load(Relaxed), own);
    match step_injected_gesture(&SWALLOWED, &MASK_WIN, k.vkCode, down0, g) {
        InjectedAction::Trigger(g) => {
            dispatch_touchpad_gesture(g);
            return true;
        }
        InjectedAction::Swallow => return true,
        InjectedAction::MaskWinRelease if mask_injected_win_release(k.vkCode) => return true,
        InjectedAction::MaskWinRelease | InjectedAction::Pass => {}
    }

    let action = INJECTED_SWITCH.with(|cell| {
        let mut st = cell.get();
        let act = st.step(k.vkCode, down0, mods, SWITCHING.load(Relaxed), remote, own);
        cell.set(st);
        act
    });
    let bar = BAR.load(Relaxed) as HWND;
    match action {
        InjectedSwitchAction::Pass => false,
        InjectedSwitchAction::Swallow => true,
        InjectedSwitchAction::Step { back } => {
            SWITCHING.store(true, Relaxed);
            PostMessageW(bar, ALT_TAB, back as usize, 0);
            true
        }
        InjectedSwitchAction::CommitAlt => {
            SWITCHING.store(false, Relaxed);
            ALT_DOWN.store(alt_down_after(ALT_DOWN.load(Relaxed), k.vkCode, false), Relaxed);
            queue_alt_up(k.vkCode as u16, bar)
        }
        InjectedSwitchAction::MaskAltRelease => {
            ALT_DOWN.store(alt_down_after(ALT_DOWN.load(Relaxed), k.vkCode, false), Relaxed);
            queue_release(k.vkCode as u16, k.vkCode == VK_RMENU as u32)
        }
        InjectedSwitchAction::CommitEnter => {
            SWITCHING.store(false, Relaxed);
            queue_enter_switch(bar);
            true
        }
        InjectedSwitchAction::Cancel => {
            SWITCHING.store(false, Relaxed);
            PostMessageW(bar, ALT_UP, 1, 0);
            true
        }
    }
}
