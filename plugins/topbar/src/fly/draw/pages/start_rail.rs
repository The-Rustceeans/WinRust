#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

/// Fixed first-letter rail for the grouped list. It does not move with SCROLL_Y; the active letter follows both
/// wheel/touch scrolling and click jumps, and the row hit targets come from the same layout items. GDI draws it
/// above the GPU scene too (the GPU branch returns before the GDI list loop, which also carries the rail).
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_start_letter_rail(dc: HDC, layout: &StartLayout, sy: i32, vp_top: i32, vp_bot: i32, card: u32, f_txt: HFONT, f_semi: HFONT, f_small: HFONT, over: Option<Act>) {
    if layout.rail.is_empty() {
        return;
    }
    let max_y = max_scroll_y(layout.content_h);
    if let Some(active) = active_rail(&layout.rail, sy, max_y) {
        for (i, item) in layout.rail.iter().enumerate() {
            let rc = r(item.left, item.top, item.right, item.bottom);
            if rc.bottom <= sc(vp_top) || rc.top >= sc(vp_bot) { continue; }
            let is_active = i == active;
            let is_hot = over == Some(Act::StartLetter(i));
            if is_active || is_hot {
                let bg = RECT { left: rc.left + sc(1), top: rc.top + sc(1), right: rc.right - sc(1), bottom: rc.bottom - sc(1) };
                fill(dc, bg, if is_active { mix(card, pal().accent, 0.22) } else { mix(card, pal().hover, 0.82) }, sc(6));
            }
            SelectObject(dc, if is_active { f_semi } else { f_small });
            text(dc, &item.label, rc, if is_active { pal().accent } else if is_hot { pal().text } else { pal().dim }, DT_CENTER);
        }
        SelectObject(dc, f_txt);
    }
}
