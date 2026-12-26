use super::{client, ctl, from_w, place, px, send, text, w, window};
use crate::theme;
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
    UI::{
        Controls::{Dialogs::*, EM_SETEXTENDEDSTYLE, EM_SETLIMITTEXT, EM_SETSEL, ES_EX_CONVERT_EOL_ON_PASTE},
        Input::KeyboardAndMouse::{EnableWindow, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_TAB},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

/// Puts `text` on the clipboard.
pub fn copy_text(h: HWND, text: &str) {
    const CF_UNICODETEXT: u32 = 13;
    let text = w(text);
    unsafe {
        if OpenClipboard(h) == 0 {
            return;
        }
        EmptyClipboard();
        let block = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let to = GlobalLock(block);
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), to.cast(), text.len());
            GlobalUnlock(block);
        }
        // the clipboard owns the block from here on
        if to.is_null() || SetClipboardData(CF_UNICODETEXT, block).is_null() {
            GlobalFree(block);
        }
        CloseClipboard();
    }
}

// ---- dialogs ----
fn file_dialog(owner: HWND, save: bool, initial: &str, filter: &str) -> Option<std::path::PathBuf> {
    let mut buf = vec![0u16; 32768];
    for (d, s) in buf.iter_mut().zip(initial.encode_utf16().take(32000)) {
        *d = s;
    }
    // the first filter's extension, added when the typed name has none (else "notes" saves with no .txt)
    let def_ext = filter.split('|').next().and_then(|p| p.strip_prefix("*.")).filter(|e| !e.is_empty() && *e != "*").map(w);
    let filter = w(&filter.replace('|', "\0"));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.lpstrDefExt = def_ext.as_ref().map_or(std::ptr::null(), |e| e.as_ptr());
    o.Flags = OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let ok = unsafe { if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } } != 0;
    ok.then(|| from_w(&buf).into())
}

pub fn open_file(owner: HWND, filter: &str) -> Option<std::path::PathBuf> {
    winrust_picker::choose(owner, filter, || file_dialog(owner, false, "", filter))
}

pub fn save_file(owner: HWND, initial: &str, filter: &str) -> Option<std::path::PathBuf> {
    file_dialog(owner, true, initial, filter)
}

thread_local!(static PROMPT: Cell<i32> = const { Cell::new(0) }); // 0 open, 1 OK, 2 cancel

unsafe extern "system" fn prompt_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if (wp & 0xffff) == IDOK as usize || (wp & 0xffff) == IDCANCEL as usize => {
            PROMPT.set(if (wp & 0xffff) == IDOK as usize { 1 } else { 2 });
            0
        }
        WM_CLOSE => {
            PROMPT.set(2);
            0
        }
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// The multi-line box would keep every key: Tab, Esc and Ctrl+Enter go to the dialog, a plain Enter is a new line.
unsafe extern "system" fn lines_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let code = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg != WM_GETDLGCODE || lp == 0 || unsafe { (*(lp as *const MSG)).message } != WM_KEYDOWN {
        return code;
    }
    match wp as u16 {
        VK_TAB | VK_ESCAPE => {}
        VK_RETURN if unsafe { GetKeyState(VK_CONTROL as i32) } < 0 => {}
        _ => return code,
    }
    code & !((DLGC_WANTALLKEYS | DLGC_WANTTAB) as LRESULT)
}

/// A modal one-line input box. None = cancelled.
pub fn prompt(owner: HWND, title: &str, initial: &str) -> Option<String> {
    ask(owner, title, initial, false)
}

/// The same with a multi-line box for text of any length; lines end with CRLF. Ctrl+Enter is OK.
pub fn prompt_lines(owner: HWND, title: &str, initial: &str) -> Option<String> {
    ask(owner, title, initial, true)
}

fn prompt_edit(parent: HWND, initial: &str, lines: bool) -> Option<HWND> {
    // not id 1: that is IDOK, and the edit's focus notice would press it
    let many = if lines { WS_VSCROLL | WS_HSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32 } else { 0 };
    let edit = ctl(parent, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32 | many, WS_EX_CLIENTEDGE, 100);
    if edit.is_null() {
        return None;
    }
    send(edit, EM_SETLIMITTEXT, 0, 0); // 0 = as much as the control can hold
    if lines {
        send(edit, EM_SETEXTENDEDSTYLE, ES_EX_CONVERT_EOL_ON_PASTE as usize, ES_EX_CONVERT_EOL_ON_PASTE as isize);
        unsafe { SetWindowSubclass(edit, Some(lines_proc), 1, 0) };
    }
    let expected = initial.split('\0').next().unwrap_or_default().encode_utf16().count();
    if unsafe { SetWindowTextW(edit, w(initial).as_ptr()) } == 0 || unsafe { GetWindowTextLengthW(edit) } as usize != expected {
        unsafe { DestroyWindow(edit) };
        return None;
    }
    Some(edit)
}

fn ask(owner: HWND, title: &str, initial: &str, lines: bool) -> Option<String> {
    let (width, height) = if lines { (520, 360) } else { (420, 140) };
    let h = window("wintools-prompt", title, width, height, prompt_proc, WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let Some(edit) = prompt_edit(h, initial, lines) else {
        unsafe { DestroyWindow(h) };
        return None;
    };
    let ok = ctl(h, "BUTTON", "OK", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, IDOK as usize);
    let no = ctl(h, "BUTTON", winrust_common::t!("Отмена", "Cancel", ar: "إلغاء الأمر", tw: "取消", uk: "Скасувати", es: "Cancelar", fr: "Annuler", de: "Abbrechen", tr: "İptal", it: "Annulla"), WS_TABSTOP, 0, IDCANCEL as usize);
    let (cx, cy) = client(h);
    place(edit, px(12), px(16), cx - px(24), if lines { cy - px(68) } else { px(24) });
    place(ok, cx - px(196), cy - px(40), px(90), px(28));
    place(no, cx - px(100), cy - px(40), px(90), px(28));
    theme::attach(h);
    PROMPT.set(0);
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut r);
        SetWindowPos(h, null_mut(), r.left + px(80), r.top + px(80), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        EnableWindow(owner, 0);
        crate::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(edit);
        send(edit, EM_SETSEL, 0, if lines { 0 } else { -1 }); // many lines: a stray key must not replace them all
        let mut m: MSG = std::mem::zeroed();
        while PROMPT.get() == 0 && winrust_common::msg::next(&mut m) {
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if PROMPT.get() == 0 {
            PostQuitMessage(0); // the main window was closed from the taskbar meanwhile: its own loop has to end too
        }
        let r = (PROMPT.get() == 1).then(|| text(edit));
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Controls::{EM_GETLIMITTEXT, EM_GETSEL, EM_REPLACESEL};

    #[test]
    fn prompt_edit_keeps_and_edits_values_past_65536_chars() {
        let hex: String = (0..25_000).map(|i| format!("{:02x}", i & 0xff)).collect::<Vec<_>>().join(" ");
        assert!(hex.len() > 65_536);
        let samples = [
            "".to_string(),
            "hello".to_string(),
            "a\nb\rc\r\nd".to_string(),
            "before\0after".to_string(),
            "a".repeat(70_000),
            "😀".repeat(40_000), // 80,000 UTF-16 code units
            hex,
        ];
        for lines in [false, true] {
            for sample in &samples {
                let edit = prompt_edit(HWND_MESSAGE, sample, lines).expect("edit created");
                let limit = send(edit, EM_GETLIMITTEXT, 0, 0) as u32;
                assert!(limit >= 0x7FFF_FFFE, "limit was not lifted: {limit}");
                let expected = sample.split('\0').next().unwrap_or_default();
                assert_eq!(text(edit), expected);
                if !lines && expected.len() >= 70_000 {
                    let u16_len = expected.encode_utf16().count();
                    send(edit, EM_SETSEL, 0, -1);
                    let (mut s, mut e) = (0u32, 0u32);
                    send(edit, EM_GETSEL, &mut s as *mut u32 as usize, &mut e as *mut u32 as isize);
                    assert_eq!((s, e), (0, u16_len as u32));
                    // appending past 65,536 chars works too (not capped at 0x10000)
                    send(edit, EM_SETSEL, u16_len, u16_len as isize);
                    let suffix = w(" ff");
                    send(edit, EM_REPLACESEL, 0, suffix.as_ptr() as isize);
                    assert_eq!(text(edit), format!("{expected} ff"));
                }
                unsafe { DestroyWindow(edit) };
            }
        }
    }

    #[test]
    fn prompt_edit_returns_none_when_control_creation_fails() {
        for lines in [false, true] {
            assert!(prompt_edit(null_mut(), "value", lines).is_none());
        }
    }
}

