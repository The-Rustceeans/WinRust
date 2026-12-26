//! How the file is stored: a click on the encoding or the line ends in the status line, or the File menu, changes it.
use super::{codec::Enc, session::schedule_save, state::*};
use crate::{gui::*, theme};
use std::cell::Cell;

const ENCODINGS: [(Enc, &str); 5] = [(Enc::Utf8, "UTF-8"), (Enc::Utf8Bom, "UTF-8 BOM"), (Enc::Utf16Le, "UTF-16 LE"), (Enc::Utf16Be, "UTF-16 BE"), (Enc::Ansi, "ANSI")];
const ENDS: [(bool, &str); 2] = [(false, "Windows (CRLF)"), (true, "Unix (LF)")]; // `Doc::lf`

thread_local! {
    pub(super) static SPOT: Cell<i32> = const { Cell::new(i32::MAX) }; // where the two names start in the status line
    static LIST: Cell<isize> = const { Cell::new(0) };
}

/// The encoding and the line ends as the status line names them.
pub(super) fn names(enc: Enc, lf: bool) -> (&'static str, &'static str) {
    let name = |i: Option<usize>| i.unwrap_or(0);
    (ENCODINGS[name(ENCODINGS.iter().position(|e| e.0 == enc))].1, ENDS[lf as usize].1)
}

pub(super) fn on_names(h: HWND, (x, y): (i32, i32)) -> bool {
    x >= SPOT.get() && y >= client(h).1 - px(STATUS)
}

fn list() -> HMENU {
    if LIST.get() == 0 {
        unsafe {
            let m = CreatePopupMenu();
            for (i, name) in ENCODINGS.iter().map(|e| e.1).chain([""]).chain(ENDS.iter().map(|e| e.1)).enumerate() {
                AppendMenuW(m, MF_OWNERDRAW | if name.is_empty() { MF_SEPARATOR } else { 0 }, i + 1, theme::add_menu_label(name) as *const u16);
            }
            theme::mark_checkable_menu(m);
            LIST.set(m as isize);
        }
    }
    LIST.get() as HMENU
}

/// What row `cmd` of the list makes of a file stored as `(enc, lf)`.
fn picked(cmd: usize, (enc, lf): (Enc, bool)) -> (Enc, bool) {
    match cmd {
        1..=5 => (ENCODINGS[cmd - 1].0, lf),
        7..=8 => (enc, ENDS[cmd - 7].0),
        _ => (enc, lf),
    }
}

/// Opens the list above the status line. The file itself changes with the next save.
pub(super) fn choose() {
    let (h, m, d) = (main_h(), list(), doc());
    let now = (d.enc, d.lf);
    let mut at = POINT { x: client(h).0 - px(8), y: client(h).1 - px(STATUS) };
    let cmd = unsafe {
        for i in 1..=8 {
            let on = i != 6 && picked(i, now) == now;
            CheckMenuItem(m, i as u32, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED });
        }
        theme::menu_bg(m);
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(h, &mut at);
        TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_BOTTOMALIGN, at.x, at.y, 0, h, std::ptr::null()) as usize
    };
    let new = picked(cmd, now);
    if new != now {
        DOCS.with_borrow_mut(|all| {
            let d = &mut all[CUR.get()];
            (d.enc, d.lf) = new;
        });
        // an empty new tab has nothing to save
        if d.path.is_some() || length(d.edit as HWND) > 0 {
            send(d.edit as HWND, EM_SETMODIFY, 1, 0);
        }
        titles();
        schedule_save();
    }
}

#[test]
fn a_row_changes_one_of_the_two() {
    let now = (Enc::Utf16Le, true);
    assert_eq!([1, 5, 7, 8, 6, 0].map(|i| picked(i, now)), [(Enc::Utf8, true), (Enc::Ansi, true), (Enc::Utf16Le, false), now, now, now]);
    assert_eq!(names(Enc::Utf16Le, true), ("UTF-16 LE", "Unix (LF)"));
}
