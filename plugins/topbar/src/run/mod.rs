//! topbar: run (keyboard hook, virtual desktops, Run dialog, and Win-key suppression).
use super::*;

use i18n::shortcuts::{self as sc, Action};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize};

mod desktops;
mod hook;
mod hook_match;
mod hook_shortcuts;
mod injected;
mod synth;
#[cfg(test)]
mod run_tests;

pub(super) static WIN_ALONE: AtomicBool = AtomicBool::new(false);
pub(super) static REMOTE_FG: AtomicBool = AtomicBool::new(false);

const PROBE_TAG: usize = 0x5752_5442;
static TILE_KEY_DOWN: AtomicBool = AtomicBool::new(false);
static TILE_VK: AtomicU32 = AtomicU32::new(0);
static WIN_DOWN: AtomicU8 = AtomicU8::new(0); // LWin 1, RWin 2, from every event the hook sees
static ALT_DOWN: AtomicU8 = AtomicU8::new(0); // LAlt 1, RAlt 2, from every event the hook sees
static SWALLOWED_WIN: AtomicU8 = AtomicU8::new(0); // LWin 1, RWin 2 swallowed at key-down when SendInput was blocked
static SWALLOWED_L: AtomicBool = AtomicBool::new(false);
static CHORD_NEEDS_E8: AtomicBool = AtomicBool::new(false);
static SENDINPUT_BLOCKED: AtomicBool = AtomicBool::new(false);
static SUPPRESS_STOCK_START_UNTIL: AtomicU64 = AtomicU64::new(0);
static WIN_HELD: AtomicU32 = AtomicU32::new(0); // Win+key still down: auto-repeat must not re-fire the action
static PREV_DESKTOP: AtomicUsize = AtomicUsize::new(usize::MAX);

thread_local! {
    static SWALLOWED_KEYS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

pub(crate) use desktops::run_box;
pub(crate) use synth::{allow_fg, is_stock_start, launcher_hwnd, suppressing_stock_start, update_remote_fg};
pub(crate) use desktops::{desktops_menu, step_desktops};
pub(crate) use hook::kb_hook;

// Windhawk f1-blocker 0.0.3 (d0gkiller87). Foreground exe checked off the keyboard thread.
static HELP_ENABLED: AtomicBool = AtomicBool::new(false);
fn sync_help() {
    HELP_ENABLED.store(i18n::reg::get_dword(r"HKCU\Software\WinRust\Enhancements", "BlockF1").unwrap_or(0) != 0, Relaxed);
}
static BLOCK_F1: AtomicBool = AtomicBool::new(false);
fn suppress_help(plain_down: bool, modified: bool, enabled: bool, target: bool) -> bool {
    plain_down && !modified && enabled && target
}

fn block_help(file: &str) -> bool {
    matches!(file, "explorer.exe" | "rust-explorer.exe" | "notepad.exe" | "7zfm.exe" | "winrar.exe" | "helppane.exe")
}
#[test]
fn port_f1_scope() {
    assert!(block_help("7zfm.exe") && block_help("rust-explorer.exe") && block_help("notepad.exe"));
    assert!(!block_help("notepad++.exe") && !block_help("firefox.exe"));
}

#[test]
fn port_f1_respects_modifiers_and_disabled_state() {
    assert!(suppress_help(true, false, true, true));
    assert!(!suppress_help(true, true, true, true));
    assert!(!suppress_help(false, false, true, true));
    assert!(!suppress_help(true, false, false, true));
    assert!(!suppress_help(true, false, true, false));
}
