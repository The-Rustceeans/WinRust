//! Per-user Start menu appearance preferences shared by topbar and rust-settings.
//!
//! The old grid switch lived only in `%APPDATA%\topbar-start-grid.txt` and was read once by topbar. The typed file here
//! is the new source of truth; when it is absent its layout is migrated from that legacy value. `broadcast()` tells a
//! running topbar to reload immediately, while a modified-time check on the reader side is the fallback.

use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartLayout {
    List,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPrefs {
    pub layout: StartLayout,
    pub group_by_initial: bool,
}

impl Default for StartPrefs {
    fn default() -> Self { Self { layout: StartLayout::List, group_by_initial: true } }
}

impl StartPrefs {
    pub fn toggle_list(&mut self) { self.layout = if self.layout == StartLayout::List { StartLayout::Grid } else { StartLayout::List }; }
    pub fn toggle_group(&mut self) { self.group_by_initial = !self.group_by_initial; }
}

/// Parses the small `key=value` file. Missing or malformed fields keep their defaults; unknown keys are ignored so a
/// newer topbar can add preferences without breaking older readers.
pub fn parse(text: &str) -> StartPrefs {
    let mut p = StartPrefs::default();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else { continue };
        let value = value.trim();
        match (key.trim(), value) {
            ("layout", "grid") => p.layout = StartLayout::Grid,
            ("layout", "list") => p.layout = StartLayout::List,
            ("group_by_initial", "0" | "false") => p.group_by_initial = false,
            ("group_by_initial", "1" | "true") => p.group_by_initial = true,
            _ => {}
        }
    }
    p
}

pub fn encode(p: StartPrefs) -> String {
    format!("version=1\nlayout={}\ngroup_by_initial={}\n", if p.layout == StartLayout::Grid { "grid" } else { "list" }, u8::from(p.group_by_initial))
}

fn roaming() -> Option<PathBuf> { std::env::var_os("APPDATA").map(PathBuf::from) }

/// `%APPDATA%\WinRust\start-menu.txt`.
pub fn path() -> Option<PathBuf> { roaming().map(|a| a.join("WinRust").join("start-menu.txt")) }

/// Layout saved by the old topbar-only setting, before the typed preferences file existed.
fn legacy_layout() -> StartLayout {
    let Some(p) = roaming().map(|a| a.join("topbar-start-grid.txt")) else { return StartLayout::List };
    match std::fs::read_to_string(p).ok().and_then(|s| s.trim().parse::<u32>().ok()) {
        Some(1) => StartLayout::Grid,
        _ => StartLayout::List,
    }
}

pub fn load() -> StartPrefs {
    if let Some(p) = path() {
        if let Ok(text) = std::fs::read_to_string(p) { return parse(&text); }
    }
    StartPrefs { layout: legacy_layout(), ..StartPrefs::default() }
}

/// Writes the typed file atomically (same-directory temporary then replace). Returns false when the per-user directory
/// or file could not be written so Settings can report the failure instead of pretending the switch took effect.
pub fn save(prefs: StartPrefs) -> bool {
    let Some(p) = path() else { return false };
    let Some(dir) = p.parent() else { return false };
    if std::fs::create_dir_all(dir).is_err() { return false; }
    let tmp = dir.join(format!("start-menu.tmp-{}", std::process::id()));
    if std::fs::write(&tmp, encode(prefs)).is_err() { return false; }
    if std::fs::rename(&tmp, &p).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

fn changed_message() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe {
        let name: Vec<u16> = "WinRust.StartMenuChanged\0".encode_utf16().collect();
        windows_sys::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(name.as_ptr())
    })
}

/// Wakes every topbar instance so an already-open Start menu updates without closing it.
pub fn broadcast() {
    let msg = changed_message();
    if msg != 0 {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(windows_sys::Win32::UI::WindowsAndMessaging::HWND_BROADCAST, msg, 0, 0) };
    }
}

/// True for the private reload notification sent by `broadcast()`.
pub fn is_changed_message(msg: u32) -> bool { msg != 0 && msg == changed_message() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_list_with_grouping_enabled() {
        let p = StartPrefs::default();
        assert_eq!(p.layout, StartLayout::List);
        assert!(p.group_by_initial);
        assert_eq!(parse(""), p);
        assert_eq!(parse("version=1\ngarbage\nlayout=sideways\n"), p);
    }

    #[test]
    fn encode_parse_round_trip_all_combinations_and_aliases() {
        for layout in [StartLayout::List, StartLayout::Grid] {
            for group in [false, true] {
                let p = StartPrefs { layout, group_by_initial: group };
                assert_eq!(parse(&encode(p)), p);
            }
        }
        assert_eq!(parse("layout=grid\ngroup_by_initial=false\n"), StartPrefs { layout: StartLayout::Grid, group_by_initial: false });
        assert_eq!(parse("layout=list\ngroup_by_initial=true\nfuture=value\n"), StartPrefs { layout: StartLayout::List, group_by_initial: true });
    }

    #[test]
    fn toggles_are_independent() {
        let mut p = StartPrefs::default();
        p.toggle_group();
        assert_eq!(p, StartPrefs { layout: StartLayout::List, group_by_initial: false });
        p.toggle_list();
        assert_eq!(p, StartPrefs { layout: StartLayout::Grid, group_by_initial: false });
        p.toggle_list();
        assert_eq!(p.layout, StartLayout::List);
    }
}
