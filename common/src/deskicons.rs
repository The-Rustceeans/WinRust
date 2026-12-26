//! The desktop icons of Windows' Personalization -> Themes -> "Desktop icon settings" dialog: shown or hidden per
//! namespace item through `HKCU\...\Explorer\HideDesktopIcons\NewStartPanel`. The dialog writes `1` for hidden and
//! `0` for shown. When a value is absent Windows uses per-icon defaults: only the Recycle Bin is shown on a fresh
//! profile, the other four are hidden. WinRust's desktop and settings follow the same values and defaults.

/// The key as `winrust_common::reg` wants it (root first).
pub const REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
/// The same key without the root, for a read or write through an already-known `HKEY_CURRENT_USER`.
pub const SETTINGS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";

pub const THIS_PC: &str = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
pub const RECYCLE_BIN: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";
/// "用户的文件": the user's home folder as the dialog's checkbox knows it.
pub const USERS_FILES: &str = "{59031A47-3F72-44A7-89C5-5595FE6B30EE}";
/// Windows 11's desktop Control Panel icon (the old `{21EC2020-…}` is gone from modern systems).
pub const CONTROL_PANEL: &str = "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}";
/// The desktop Network icon on Windows 8 and newer.
pub const NETWORK: &str = "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";

/// Windows' default while the value is absent from `NewStartPanel`: only the Recycle Bin is shown on a fresh profile;
/// This PC, User's Files, Control Panel and Network start hidden until explicitly enabled.
pub fn default_hidden(clsid: &str) -> bool { clsid != RECYCLE_BIN }

/// Pure rule of the key: an explicit `1` hides and `0` shows, regardless of the default. An absent value follows the
/// icon's Windows default (`default_hidden`).
pub fn value_hides(v: Option<u32>, default_hidden: bool) -> bool {
    match v {
        Some(value) => value == 1,
        None => default_hidden,
    }
}

/// Whether this desktop icon is hidden, honoring both explicit Windows settings and Windows' per-icon absent default.
pub fn hidden(clsid: &str) -> bool { value_hides(crate::reg::get_dword(REG_KEY, clsid), default_hidden(clsid)) }

/// Shows or hides the icon the way the dialog does: an explicit `0` for shown, `1` for hidden.
pub fn set_shown(clsid: &str, shown: bool) -> bool { crate::reg::set_dword(REG_KEY, clsid, u32::from(!shown)) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_hides_and_missing_values_follow_the_per_icon_windows_default() {
        // Explicit values written by the Windows dialog override the default for every icon.
        for default_hidden in [false, true] {
            assert!(!value_hides(Some(0), default_hidden));
            assert!(value_hides(Some(1), default_hidden));
            assert!(!value_hides(Some(2), default_hidden));
            assert_eq!(value_hides(None, default_hidden), default_hidden);
        }
        // On a fresh profile only the Recycle Bin is shown; the other four start hidden.
        assert!(!default_hidden(RECYCLE_BIN));
        let names = [THIS_PC, RECYCLE_BIN, USERS_FILES, CONTROL_PANEL, NETWORK];
        for clsid in names {
            assert_eq!(default_hidden(clsid), clsid != RECYCLE_BIN, "{clsid}");
            assert_eq!(value_hides(None, default_hidden(clsid)), clsid != RECYCLE_BIN, "{clsid}");
        }
        assert_eq!(names.len(), 5);
        for a in 0..names.len() {
            for b in (a + 1)..names.len() {
                assert_ne!(names[a], names[b]);
            }
        }
        assert!(names.iter().all(|n| n.starts_with('{') && n.ends_with('}') && n.len() == 38)); // {8-4-4-12}
    }
}
