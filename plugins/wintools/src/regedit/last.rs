//! The key that was open when the window was closed: the next start opens it again, like in Windows.
use super::{current, go_to, value::ROOTS};
use crate::gui::HWND;
use std::path::PathBuf;

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\regedit-key.txt"))
}

/// The path in the file, if it is one of ours.
fn path(s: &str) -> Option<&str> {
    let s = s.trim_matches(['\r', '\n']);
    ROOTS.iter().any(|r| s.split('\\').next() == Some(r.0)).then_some(s)
}

/// A key that is gone since then opens the tree as far as it goes.
pub(super) fn open() {
    if let Some(s) = file().and_then(|p| std::fs::read_to_string(p).ok()) {
        if let Some(path) = path(&s) {
            go_to(path, None);
        }
    }
}

pub(super) fn keep() {
    let (Some(p), (item, path)) = (file(), current()) else { return };
    if item != 0 {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::notepad::write_atomic(&p, path.as_bytes()); // not kept: the next start opens at the roots
    }
}

/// "Restart as administrator": the new window starts before this one is gone, and opens the same key.
pub(super) fn elevate(h: HWND) {
    keep();
    crate::gui::elevate(h, "regedit");
}

#[test]
fn only_a_path_of_the_registry_is_opened() {
    assert_eq!(path("HKEY_CURRENT_USER\\Software\\ a \r\n"), Some("HKEY_CURRENT_USER\\Software\\ a "));
    assert_eq!(path("HKEY_USERS"), Some("HKEY_USERS"));
    assert!(["", "Software", "HKEY_CURRENT_USERS\\a", "\\HKEY_USERS"].iter().all(|s| path(s).is_none()));
}
