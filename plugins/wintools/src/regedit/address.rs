//! The path above the tree is a field: Enter opens the typed or pasted key, Esc puts the current path back.
use super::{
    BUSY, PATH, current, go_to,
    value::{ROOTS, open},
};
use crate::gui::*;
use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Registry::KEY_QUERY_VALUE};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_common::tf;

const SHORT: [&str; 5] = ["HKCR", "HKCU", "HKLM", "HKU", "HKCC"]; // in the order of ROOTS

fn root(name: &str) -> Option<&'static str> {
    let name = name.strip_suffix(':').unwrap_or(name); // PowerShell's HKCU:
    ROOTS.iter().zip(SHORT).find(|(long, short)| long.0.eq_ignore_ascii_case(name) || short.eq_ignore_ascii_case(name)).map(|(long, _)| long.0)
}

/// The path as the tree writes it. Takes what other programs give: short root names, `Registry::`, quotes,
/// forward or doubled slashes, the brackets of a .reg file and the "Computer" in front of the root.
fn full(typed: &str) -> Option<String> {
    let s = typed.trim().trim_matches('"').trim();
    let s = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).map(str::trim).unwrap_or(s);
    let mut parts = s.rsplit("::").next()?.split(['\\', '/']).filter(|p| !p.is_empty());
    let root = root(parts.next()?).or_else(|| root(parts.next()?))?;
    Some(std::iter::once(root).chain(parts).collect::<Vec<_>>().join("\\"))
}

/// For multi-line clipboard text, picks the first non-empty line so a leading newline never pastes blank into a single-line EDIT.
fn paste_line(clip: &str) -> Option<&str> {
    if !clip.contains(['\r', '\n']) {
        return None;
    }
    Some(clip.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(""))
}

fn clipboard_text(h: HWND) -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(h) == 0 {
            return None;
        }
        let result = (|| {
            let mem = GetClipboardData(CF_UNICODETEXT);
            if mem.is_null() {
                return None;
            }
            let ptr = GlobalLock(mem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let max = GlobalSize(mem) / 2;
            let text = from_w(std::slice::from_raw_parts(ptr, max));
            GlobalUnlock(mem);
            Some(text)
        })();
        CloseClipboard();
        result
    }
}

fn ctrl_only() -> bool {
    unsafe { GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_MENU as i32) >= 0 && GetKeyState(VK_SHIFT as i32) >= 0 }
}

pub(super) fn create(parent: HWND) -> HWND {
    let edit = ctl(parent, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, 1);
    unsafe { SetWindowSubclass(edit, Some(proc), 1, 0) };
    edit
}

/// Ctrl+L, as in Windows.
pub(super) fn focus() {
    let edit = PATH.get() as HWND;
    unsafe { SetFocus(edit) };
    send(edit, EM_SETSEL, 0, -1);
}

/// Esc: gives up what was typed. The text of a running search is not ours.
pub(super) fn restore() {
    let edit = PATH.get() as HWND;
    if !BUSY.get() && unsafe { GetFocus() } == edit {
        set_text(edit, &current().1);
        send(edit, EM_SETSEL, 0, -1);
    }
}

fn enter(edit: HWND) {
    let typed = text(edit);
    if BUSY.get() || typed.trim().is_empty() {
        return;
    }
    let path = full(&typed);
    // a key that may not be read still opens the tree as far as it goes
    match path.filter(|p| matches!(open(p, KEY_QUERY_VALUE), Ok(_) | Err(ERROR_ACCESS_DENIED))) {
        Some(path) => go_to(&path, None),
        None => info(unsafe { GetParent(edit) }, &tf!("Такого раздела нет:\n{}", "There is no such key:\n{}", ar: "لا يوجد مفتاح كهذا:\n{}", ja: "このキーはありません:\n{}", pt: "Essa chave não existe:\n{}", zh: "没有此项:\n{}", tw: "沒有此機碼：\n{}", uk: "Такого розділу немає:\n{}", es: "No existe esa clave:\n{}", fr: "Cette clé n’existe pas :\n{}", de: "Diesen Schlüssel gibt es nicht:\n{}", tr: "Böyle bir anahtar yok:\n{}", it: "Questa chiave non esiste:\n{}", typed.trim())),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    const ENTER: usize = VK_RETURN as usize;
    const KEY_A: usize = b'A' as usize;
    match (msg, wp) {
        (WM_KEYDOWN, ENTER) => enter(h),
        (WM_CHAR, ENTER) => {} // a one-line field beeps at it
        (WM_KEYDOWN, KEY_A) if ctrl_only() => {
            send(h, EM_SETSEL, 0, -1);
        }
        (WM_CHAR, 1) => {} // Ctrl+A sends SOH (0x01) which makes a single-line EDIT beep
        (WM_PASTE, _) => {
            if let Some(clip) = clipboard_text(h)
                && let Some(line) = paste_line(&clip)
            {
                send(h, EM_REPLACESEL, 1, w(line).as_ptr() as isize);
                return 0;
            }
            return unsafe { DefSubclassProc(h, msg, wp, lp) };
        }
        _ => return unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_from_elsewhere_is_written_like_the_tree() {
        let run = Some(r"HKEY_CURRENT_USER\Software\Run".to_string());
        for typed in [
            r"HKEY_CURRENT_USER\Software\Run",
            r"  hkcu\Software\Run\ ",
            r"HKCU:\Software\Run",
            "HKCU/Software/Run/",
            r"Computer\HKEY_CURRENT_USER\Software\Run",
            r"Компьютер\HKEY_CURRENT_USER\Software\Run",
            r"\\Computer\HKCU\Software\Run",
            r"Microsoft.PowerShell.Core\Registry::HKEY_CURRENT_USER\Software\Run",
            r"[HKEY_CURRENT_USER\Software\Run]",
            r"[ HKCU\Software\Run ]",
            r#""HKCU\\Software\\Run""#,
            r#""  HKCU\Software\Run  ""#,
        ] {
            assert_eq!(full(typed), run, "{typed}");
        }
        assert_eq!(full("HKLM").as_deref(), Some("HKEY_LOCAL_MACHINE"));
        assert_eq!(full("HKCR").as_deref(), Some("HKEY_CLASSES_ROOT"));
        assert_eq!(full("HKU").as_deref(), Some("HKEY_USERS"));
        assert_eq!(full("HKCC").as_deref(), Some("HKEY_CURRENT_CONFIG"));
        assert_eq!(full(r"HKCR\[x]").as_deref(), Some(r"HKEY_CLASSES_ROOT\[x]"));
        assert_eq!(full(r"C:\Windows"), None);
        assert_eq!(full(r"Computer\Unknown\Key"), None);
        assert_eq!(full("Software"), None);
        assert_eq!(full(""), None);
        assert_eq!(full("   "), None);
    }

    #[test]
    fn multi_line_clipboard_picks_first_non_empty_line() {
        assert_eq!(paste_line(r"HKCU\Software"), None);
        assert_eq!(paste_line("\r\n  HKCU\\Software  \r\nsecond"), Some(r"HKCU\Software"));
        assert_eq!(paste_line("HKLM\\SOFTWARE\n"), Some(r"HKLM\SOFTWARE"));
        assert_eq!(paste_line("\r\n  \n"), Some(""));
    }

    #[test]
    fn address_edit_is_editable_and_accepts_text_and_replace() {
        let edit = create(HWND_MESSAGE);
        assert!(!edit.is_null());
        let style = unsafe { GetWindowLongW(edit, GWL_STYLE) } as u32;
        assert_eq!(style & ES_READONLY as u32, 0, "address bar must not be read-only");
        assert_eq!(style & WS_DISABLED, 0, "address bar must not be disabled");

        set_text(edit, r"HKEY_CURRENT_USER\Software");
        assert_eq!(text(edit), r"HKEY_CURRENT_USER\Software");

        send(edit, EM_SETSEL, 0, -1);
        let pasted = w(r"HKLM\SOFTWARE\Microsoft");
        send(edit, EM_REPLACESEL, 1, pasted.as_ptr() as isize);
        assert_eq!(text(edit), r"HKLM\SOFTWARE\Microsoft");
        assert_eq!(full(&text(edit)).as_deref(), Some(r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft"));

        // Verify root and existing key queries succeed read-only
        assert!(open("HKEY_CURRENT_USER", KEY_QUERY_VALUE).is_ok());
        assert!(open(r"HKEY_LOCAL_MACHINE\SOFTWARE", KEY_QUERY_VALUE).is_ok());
        assert!(open(r"HKEY_CURRENT_USER\WinRust_NonExistent_Key_3124", KEY_QUERY_VALUE).is_err());

        unsafe { DestroyWindow(edit) };
    }
}
