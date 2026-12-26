//! Clipboard history panel geometry, text preview formatting, and hit testing.

use super::*;
use std::borrow::Borrow;

pub(super) const PREVIEW_CHARS: usize = 240;

/// Text preview formatted cleanly for multi-line card display (collapses excessive blank lines/tabs): the first four
/// non-blank lines, words joined by one space, cut at `PREVIEW_CHARS` with an ellipsis. Every paint runs this for each
/// visible card and a copy may be a megabyte long, so it stops reading as soon as the card has one character too many.
pub(super) fn preview_text(s: &str) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut lines = 0;
    let mut pending = None;
    for c in s.chars() {
        if c == '\n' {
            if lines == 4 { break; }
            if lines > 0 { pending = Some('\n'); }
        } else if c.is_whitespace() {
            if lines > 0 && pending.is_none() { pending = Some(' '); }
        } else {
            if lines == 0 || pending == Some('\n') { lines += 1; }
            for ch in pending.take().into_iter().chain([c]) {
                if n == PREVIEW_CHARS {
                    out.push('\u{2026}');
                    return out;
                }
                out.push(ch);
                n += 1;
            }
        }
    }
    out
}

/// Scales `(w, h)` proportionally to fit inside `(max_w, max_h)`.
pub(super) fn fit_image(w: i32, h: i32, max_w: i32, max_h: i32) -> (i32, i32) {
    if w <= 0 || h <= 0 || max_w <= 0 || max_h <= 0 {
        return (max_w.max(1), max_h.max(1));
    }
    let s = (max_w as f32 / w as f32).min(max_h as f32 / h as f32).min(1.0);
    (((w as f32 * s).round() as i32).max(1), ((h as f32 * s).round() as i32).max(1))
}

/// Clamps a `(w, h)` popup into the monitor's work area `work` with an 8px margin.
pub(crate) fn clamp_to_work(x: i32, y: i32, w: i32, h: i32, work: RECT) -> (i32, i32) {
    let min_x = work.left + 8;
    let max_x = (work.right - w - 8).max(min_x);
    let min_y = work.top + 8;
    let max_y = (work.bottom - h - 8).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

/// Logical height of all cards stacked, and panel logical height. The cards are the history, or what a search leaves of it (`search::with_view`).
pub(super) fn content_and_panel_h<E: Borrow<Entry>>(v: &[E]) -> (i32, i32) {
    if v.is_empty() {
        return (0, HEAD_H + EMPTY_H);
    }
    let cards: i32 = v.iter().map(|e| e.borrow().card_height() + CARD_GAP).sum::<i32>() + 6;
    let total = (HEAD_H + cards).clamp(HEAD_H + TEXT_CARD_H + 18, PANEL_MAX_H);
    (cards, total)
}

pub(super) fn max_scroll<E: Borrow<Entry>>(v: &[E], panel_h: i32) -> i32 {
    let (content_h, _) = content_and_panel_h(v);
    let view_h = (panel_h - HEAD_H).max(0);
    (content_h - view_h).max(0)
}

pub(super) fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: crate::sc(l), top: crate::sc(t), right: crate::sc(r), bottom: crate::sc(b) }
}

fn pt_in(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub(super) fn close_btn_rect() -> RECT {
    rc(PANEL_W - 34, 6, PANEL_W - 10, 26)
}

/// Right edge aligns flush with the clipboard cards (`PANEL_W - PAD_X`).
pub(super) fn clear_btn_rect() -> RECT {
    rc(PANEL_W - PAD_X - 88, 30, PANEL_W - PAD_X, 56)
}

/// Logical `(top, bottom)` of each card inside the scroll container (before scroll offset).
pub(super) fn card_spans<E: Borrow<Entry>>(v: &[E]) -> Vec<(i32, i32)> {
    let mut y = 2;
    v.iter()
        .map(|e| {
            let h = e.borrow().card_height();
            let span = (y, y + h);
            y += h + CARD_GAP;
            span
        })
        .collect()
}

/// The card Home, End, PageUp or PageDown goes to from `sel` in a view `view_h` tall; a page is at least one card.
pub(super) fn jump(spans: &[(i32, i32)], view_h: i32, sel: usize, vk: u16) -> usize {
    let last = spans.len().saturating_sub(1);
    let Some(&(top, bottom)) = spans.get(sel) else { return last };
    match vk {
        VK_HOME => 0,
        VK_END => last,
        VK_PRIOR => spans.partition_point(|s| s.0 < bottom - view_h).min(sel.saturating_sub(1)),
        _ => spans.partition_point(|s| s.1 <= top + view_h).saturating_sub(1).max(sel + 1).min(last),
    }
}

pub(super) fn card_rects(top: i32, bottom: i32, scroll: i32) -> (RECT, RECT, RECT, RECT) {
    let t = HEAD_H + top - scroll;
    let b = HEAD_H + bottom - scroll;
    let card = rc(PAD_X, t, PANEL_W - PAD_X, b);
    let rx = PANEL_W - PAD_X - 8 - BTN_SZ;
    let rem = rc(rx, t + 8, rx + BTN_SZ, t + 8 + BTN_SZ);
    let pin = rc(rx, b - 8 - BTN_SZ, rx + BTN_SZ, b - 8);
    let lock = rc(rx - BTN_SZ - 4, b - 8 - BTN_SZ, rx - 4, b - 8);
    (card, rem, pin, lock)
}

pub(super) fn hit_test<E: Borrow<Entry>>(v: &[E], scroll: i32, panel_h: i32, x: i32, y: i32) -> Option<Hit> {
    if pt_in(close_btn_rect(), x, y) {
        return Some(Hit::Close);
    }
    if v.iter().any(|e| !e.borrow().kept()) && pt_in(clear_btn_rect(), x, y) {
        return Some(Hit::Clear);
    }
    let view_top = crate::sc(HEAD_H);
    let view_bot = crate::sc(panel_h);
    if y < view_top || y >= view_bot {
        return None;
    }
    for (i, (top, bottom)) in card_spans(v).into_iter().enumerate() {
        let (card, rem, pin, lock) = card_rects(top, bottom, scroll);
        if card.bottom <= view_top || card.top >= view_bot {
            continue;
        }
        if pt_in(rem, x, y) {
            return Some(Hit::Remove(i));
        }
        if pt_in(pin, x, y) {
            return Some(Hit::Pin(i));
        }
        if pt_in(lock, x, y) { return Some(Hit::Protect(i)); }
        if pt_in(card, x, y) {
            return Some(Hit::Card(i));
        }
    }
    None
}

