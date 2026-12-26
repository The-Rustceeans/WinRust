//! Search on the bars of the other monitors (#3190): one button, or the wide field (#228), next to Start as on the primary
//! bar. The Oxid dock draws its own (`mac::search`).

use super::*;
use super::layout::*;
use crate::{Opt, opt, search_slots};

/// Search among a bar's BTNS indices, once for each slot it takes. It is no index: `as i32` makes it SEARCH again, so the
/// hit test and the hover need no case of their own.
pub(super) const SEARCH_SLOT: usize = SEARCH as usize;

/// `list` with `n` slots for Search: before Start, or after it with `after_start`.
pub(super) fn place(mut list: Vec<usize>, n: usize, after_start: bool) -> Vec<usize> {
    let at = usize::from(after_start && list.first() == Some(&0));
    list.splice(at..at, std::iter::repeat_n(SEARCH_SLOT, n));
    list
}

/// `list` with Search as the settings want it. Start in the corner of the primary bar comes before Search there, and here.
pub(super) fn placed(list: Vec<usize>) -> Vec<usize> {
    let n = if opt(Opt::SecondNoSearch) == 0 { search_slots() } else { 0 };
    place(list, n, opt(Opt::StartFirst) != 0 || i18n::style::start_left())
}

/// Search's (start, length) along the bar, the gaps between its slots included.
pub(super) fn span(list: &[usize], slots: &[(i32, i32)]) -> Option<(i32, i32)> {
    let mut own = slots.iter().zip(list).filter(|&(_, &i)| i == SEARCH_SLOT).map(|(&s, _)| s);
    let (start, len) = own.next()?;
    let (last, last_len) = own.next_back().unwrap_or((start, len));
    Some((start, last + last_len - start))
}

/// Search in `r`, lit under the pointer.
pub(super) unsafe fn paint(dc: HDC, r: RECT, hot: bool, f_glyph: HFONT) {
    let font = SelectObject(dc, f_glyph);
    let wide = search_slots() > 1;
    if hot { fill(dc, r, pal().hover, if wide { sc(16) } else { bar_btn_rad() }); }
    if wide { crate::search_field(dc, r, f_glyph) } else { crate::lead_icon(dc, crate::SEARCH_GLYPH, r, hot, f_glyph) }
    SelectObject(dc, font);
}

/// Search's rectangle in the client area of the bar `hwnd`, at the scale in effect.
unsafe fn bounds(hwnd: HWND) -> Option<RECT> {
    let mut c: RECT = zeroed();
    if GetClientRect(hwnd, &mut c) == 0 { return None; }
    let list = shown(hwnd);
    let axis = if vert() { c.bottom } else { c.right };
    let (at, len) = span(&list, &slots(axis, &list, right(hwnd).0.width()))?;
    Some(if vert() { RECT { top: at, bottom: at + len, ..c } } else { RECT { left: at, right: at + len, ..c } })
}

pub(super) unsafe fn tip(hwnd: HWND) {
    at_monitor(hwnd, || if let Some(r) = bounds(hwnd) { tray::hover::start(hwnd, None, SEARCH, r) });
}

/// The primary bar's click. The search card opens on the monitor of the pointer by itself; Start is brought to this bar.
pub(super) unsafe fn open(hwnd: HWND) {
    click(SEARCH, true, false);
    let field = if search_slots() > 1 { at_monitor(hwnd, || {
        let mut b: RECT = zeroed();
        GetWindowRect(hwnd, &mut b);
        bounds(hwnd).map(|r| b.left + r.left)
    }) } else { None };
    match field {
        Some(x) => fly::move_over_second_pill(hwnd, x, at_top()),
        None => fly::move_to_bar(fly::Kind::Start, hwnd, at_top()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: i32 = 1200;
    const S: usize = SEARCH_SLOT;

    #[test]
    fn search_stands_next_to_start_as_on_the_primary_bar() {
        assert_eq!(S as i32, SEARCH);
        assert_eq!(place(vec![0, 1, 2], 1, false), [S, 0, 1, 2]);
        assert_eq!(place(vec![0, 1, 2], 1, true), [0, S, 1, 2]);
        assert_eq!(place(vec![0, 1], 4, false), [S, S, S, S, 0, 1]);
        assert_eq!(place(vec![0, 1], 0, true), [0, 1]);
        // Start hidden on these bars, or no button at all
        assert_eq!(place(vec![3, 4], 1, true), [S, 3, 4]);
        assert_eq!(place(Vec::new(), 1, true), [S]);
    }

    #[test]
    fn a_click_finds_search_where_it_is_drawn() {
        let side = Side::new(true, true, 2, 96, 28);
        for (n, after_start, left) in [(1, false, false), (1, true, true), (4, false, false), (4, true, true)] {
            let list = place(vec![0, 1, 2], n, after_start);
            let slots = row_slots(W, list.len(), 2, 16, 36, side.width(), left);
            let (at, len) = span(&list, &slots).unwrap();
            assert_eq!(len, n as i32 * 38 - 2);
            for x in -8..W + 8 {
                let h = classify(&side, W, x, &slots, &list);
                assert_eq!(h == SEARCH, x >= at && x < at + len, "{n} {after_start}: {x}");
            }
            // the buttons keep their own numbers
            for (&(x, w), &i) in slots.iter().zip(&list) {
                assert_eq!(classify(&side, W, x + w / 2, &slots, &list), i as i32);
            }
        }
        let none = place(vec![0, 1], 0, false);
        assert_eq!(span(&none, &row_slots(W, 2, 2, 16, 36, 0, false)), None);
    }

    #[test]
    fn a_crowded_bar_keeps_search_clear_of_the_tray() {
        let side = Side::new(true, true, 2, 96, 28);
        let list = place((0..60).collect(), 1, false);
        let slots = row_slots(W, list.len(), 2, 16, 36, side.width(), false);
        let (at, len) = span(&list, &slots).unwrap();
        assert!(at >= 2 && len == 16);
        assert_eq!(classify(&side, W, at + len / 2, &slots, &list), SEARCH);
    }
}
