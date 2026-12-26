//! Edit menu: find next and previous, go to a line, insert the time and the date.
use super::state::*;
use crate::{gui::*, richedit::*};
use std::ptr::null;
use windows_sys::Win32::{
    Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS},
    UI::Controls::Dialogs::{FR_DOWN, FR_MATCHCASE},
};
use winrust_common::t;

fn selection(e: HWND) -> CHARRANGE {
    let mut sel: CHARRANGE = unsafe { std::mem::zeroed() };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    sel
}

fn select(e: HWND, range: CHARRANGE) {
    send(e, EM_EXSETSEL, 0, &range as *const _ as isize);
    send(e, EM_SCROLLCARET, 0, 0);
    unsafe { SetFocus(e) };
}

/// What is selected, for the Find box: None for nothing, for several lines and for more than one would search for.
pub(super) fn selected_words(e: HWND) -> Option<String> {
    const MOST: i32 = 200;
    let sel = selection(e);
    if !(1..=MOST).contains(&(sel.cpMax - sel.cpMin)) {
        return None;
    }
    let mut b = [0u16; MOST as usize + 1];
    send(e, EM_GETSELTEXT, 0, b.as_mut_ptr() as isize);
    one_line(from_w(&b))
}

fn one_line(s: String) -> Option<String> {
    (!s.trim().is_empty() && !s.contains(['\r', '\n', '\u{b}'])).then_some(s)
}

/// The next match after the selection, or the one before it; past the end the search goes on from the other side.
fn find(back: bool) -> bool {
    let needle = w(&FIND.with_borrow(|f| f.0.clone()));
    if needle.len() < 2 {
        return false;
    }
    let e = edit();
    let sel = selection(e);
    let flags = if back { 0 } else { FR_DOWN } | if CASE.get() { FR_MATCHCASE } else { 0 };
    let starts = if back { [sel.cpMin, i32::MAX] } else { [sel.cpMax, 0] };
    for from in starts {
        let mut f: FINDTEXTEXW = unsafe { std::mem::zeroed() };
        f.chrg = CHARRANGE { cpMin: from, cpMax: if back { 0 } else { -1 } };
        f.lpstrText = needle.as_ptr();
        if send(e, EM_FINDTEXTEXW, flags as usize, &mut f as *mut _ as isize) >= 0 {
            select(e, f.chrgText);
            return true;
        }
    }
    false
}

pub(super) fn search(back: bool) {
    if !find(back) {
        info(main_h(), t!("Не найдено", "Not found", ja: "見つかりませんでした", pt: "Não encontrado", zh: "未找到", cs: "Nenalezeno", ko: "찾을 수 없음", tw: "找不到", uk: "Не знайдено", ar: "غير موجود", es: "No encontrado", fr: "Introuvable", de: "Nicht gefunden", tr: "Bulunamadı", pl: "Nie znaleziono"));
    }
}

/// Skips up to `lines` line ends of `part`: how many are still to skip, and the place after the last one.
fn skip(part: &[u16], lines: usize) -> (usize, Option<usize>) {
    let ends = part.iter().enumerate().filter(|c| *c.1 == 13).take(lines);
    let (n, last) = ends.fold((0, None), |(n, _), c| (n + 1, Some(c.0 + 1)));
    (lines - n, last)
}

/// Asks for a line, counted as in the status line; a number past the end goes to the last one.
pub(super) fn go_to_line() {
    let e = edit();
    let now = place_of(e, selection(e).cpMax).0 + 1;
    let title = t!("Перейти к строке", "Go to line", ja: "行へ移動", pt: "Ir para a linha", zh: "转到行", tw: "移至行", uk: "Перейти до рядка", ar: "الانتقال إلى سطر", es: "Ir a la línea", fr: "Atteindre la ligne", de: "Gehe zu Zeile", tr: "Satıra git", pl: "Przejdź do wiersza");
    let Some(line) = prompt(main_h(), title, &now.to_string()).and_then(|s| s.trim().parse::<usize>().ok()) else { return };
    let (mut left, mut start) = (line.saturating_sub(1), 0);
    read(e, length(e) as i32, |at, part| {
        let (rest, last) = skip(part, left);
        left = rest;
        start = last.map_or(start, |i| at + i as i32);
        left > 0
    });
    select(e, CHARRANGE { cpMin: start, cpMax: start });
}

/// The time and the date in the user's own format, at the caret.
pub(super) fn insert_now() {
    let (mut time, mut date) = ([0u16; 80], [0u16; 80]);
    unsafe {
        GetTimeFormatEx(null(), TIME_NOSECONDS, null(), null(), time.as_mut_ptr(), 80);
        GetDateFormatEx(null(), DATE_SHORTDATE, null(), null(), date.as_mut_ptr(), 80, null());
    }
    send(edit(), EM_REPLACESEL, 1, w(&format!("{} {}", from_w(&time), from_w(&date))).as_ptr() as isize);
    invalidate_place();
}

#[cfg(test)]
mod tests {
    use super::{one_line, skip};

    #[test]
    fn only_words_of_one_line_go_into_the_find_box() {
        assert_eq!(one_line("two words".into()).as_deref(), Some("two words"));
        for s in ["", "  ", "a\rb", "a\nb", "line\r"] {
            assert_eq!(one_line(s.into()), None, "{s:?}");
        }
    }

    #[test]
    fn a_line_starts_after_the_line_ends_before_it() {
        let text: Vec<u16> = "ab\r\rcd\r".encode_utf16().collect();
        assert_eq!(skip(&text, 0), (0, None));
        assert_eq!(skip(&text, 1), (0, Some(3)));
        assert_eq!(skip(&text, 2), (0, Some(4)));
        assert_eq!(skip(&text, 3), (0, Some(7)));
        assert_eq!(skip(&text, 9), (6, Some(7)));
        assert_eq!(skip(&[], 1), (1, None));
    }
}
