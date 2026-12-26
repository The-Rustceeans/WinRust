#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use super::start_tiles::{lerp_rect, tile_inset, accent_argb, draw_pin_tile};

#[allow(clippy::too_many_arguments)]
pub(in crate::fly::draw) unsafe fn paint_open_group(dc: HDC, w: i32, h: i32, apps: &[AppEntry], card: u32, f_small: HFONT, f_txt: HFONT, f_title: HFONT, px: i32, active_drag: Option<PinDrag>) {
    let Some((og, gname, members)) = open_group_snapshot() else { return };
    let over = OVER.get();
    let drag_on = active_drag.is_some();
    let now = std::time::Instant::now();
    let raw_t = (now.saturating_duration_since(og.t0).as_secs_f32() * 1000.0 / GROUP_ANIM_MS).clamp(0.0, 1.0);
    let p = ease_out_cubic(raw_t);
    if raw_t < 1.0 {
        BUSY.set(true);
    }
    winrust_common::dwrite::flush_text_frame(); // the card covers the labels under it
    let dim_a = (p * if style().light() { 70.0 } else { 145.0 }) as u32;
    fill_alpha(dc, r(1, 1, w - 1, h - 1), dim_a << 24, sc(16));
    let target = group_card_rect(w, h, members.len());
    let cur = lerp_rect(og.from, target, p);
    surface(dc, cur, card, sc(16));
    if raw_t < 0.25 {
        return;
    }
    let saved = SaveDC(dc);
    let clip = inset(cur, sc(2));
    IntersectClipRect(dc, clip.left, clip.top, clip.right, clip.bottom);
    let title_rc = group_title_rect(target);
    let rename = GROUP_RENAME.with_borrow(|r| r.clone());
    let renaming = rename.is_some();
    if let Some(ren) = rename {
        fill(dc, title_rc, mix(card, pal().text, 0.06), sc(8));
        let line_h = sc(2).max(2);
        let us = SaveDC(dc);
        IntersectClipRect(dc, title_rc.left, title_rc.bottom - line_h, title_rc.right, title_rc.bottom);
        fill(dc, title_rc, pal().accent, sc(8));
        RestoreDC(dc, us);
        SelectObject(dc, f_title);
        let inner = RECT { left: title_rc.left + sc(10), right: title_rc.right - sc(10), ..title_rc };
        let mut full_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if !ren.buf.is_empty() {
            DrawTextW(dc, wide(&ren.buf).as_ptr(), -1, &mut full_rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        }
        let tx = ((inner.left + inner.right - full_rc.right) / 2).max(inner.left);
        let (lo, hi) = ren.sel_range();
        if lo < hi {
            let measure = |ci: usize| -> i32 {
                if ci == 0 {
                    return 0;
                }
                let b = char_byte_idx(&ren.buf, ci);
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                DrawTextW(dc, wide(&ren.buf[..b]).as_ptr(), -1, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                rc.right
            };
            let (x0, x1) = ((tx + measure(lo)).max(inner.left), (tx + measure(hi)).min(inner.right));
            fill_alpha(dc, RECT { left: x0 - sc(1), top: title_rc.top + sc(4), right: x1 + sc(1), bottom: title_rc.bottom - sc(5) }, accent_argb(0x48), sc(4));
        }
        text(dc, &ren.buf, RECT { left: tx, right: inner.right, ..title_rc }, pal().text, DT_LEFT);
        if lo == hi && CARET_ON.get() {
            let b = char_byte_idx(&ren.buf, ren.cursor.min(ren.buf.chars().count()));
            let mut pre_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if b > 0 {
                DrawTextW(dc, wide(&ren.buf[..b]).as_ptr(), -1, &mut pre_rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            }
            let caret_x = (tx + pre_rc.right).min(inner.right - sc(2));
            fill(dc, RECT { left: caret_x, top: title_rc.top + sc(6), right: caret_x + sc(2).max(1), bottom: title_rc.bottom - sc(6) }, pal().accent, 0);
        }
    } else {
        glow(dc, title_rc.top * 4096 + title_rc.left + 1_000_000, !drag_on && over == Some(Act::PinGroupTitle), title_rc, card, mix(card, pal().text, 0.06), sc(8));
        SelectObject(dc, f_title);
        text(dc, &gname, title_rc, pal().text, DT_CENTER);
    }
    fill(dc, RECT { left: target.left + sc(16), top: target.top + sc(45), right: target.right - sc(16), bottom: target.top + sc(46) }, mix(card, pal().text, 0.08), 0);

    let vis_rows = group_visible_rows(h, members.len());
    let total_rows = members.len().div_ceil(GROUP_COLS).max(1);
    for (j, mpath) in members.iter().enumerate() {
        let Some(mrc) = group_member_rect(target, j, og.scroll_row, vis_rows) else { continue };
        if active_drag.is_some_and(|d| d.src == PinDragSrc::Member { group: og.idx, member: j }) {
            continue;
        }
        let (gx, gy) = tile_glide_offset(&group_member_glide_key(mpath), now);
        let mrc = RECT { left: mrc.left + gx, top: mrc.top + gy, right: mrc.right + gx, bottom: mrc.bottom + gy };
        let box_rc = tile_inset(mrc);
        let sel = !renaming && !drag_on && j == og.sel;
        let base = if sel { mix(card, pal().accent, 0.14) } else { card };
        if sel {
            fill(dc, box_rc, base, sc(8));
        }
        glow(dc, 4_000_000 + j as i32, !drag_on && over == Some(Act::PinGroupMember(j)), box_rc, base, if sel { mix(card, pal().accent, 0.22) } else { mix(card, pal().text, 0.06) }, sc(8));
        let item = crate::start_pins::StartItem::App(mpath.clone());
        draw_pin_tile(dc, mrc, &item, apps, card, f_small, f_txt, px);
    }

    // Compact scroll thumb when the group has more rows than fit in the card.
    if total_rows > vis_rows {
        let track_top = target.top + sc(GROUP_TITLE_H + 4);
        let track_bot = target.bottom - sc(12);
        let track_h = (track_bot - track_top).max(sc(16));
        let thumb_h = ((track_h as usize * vis_rows) / total_rows).max(sc(18) as usize) as i32;
        let max_sr = total_rows - vis_rows;
        let thumb_y = track_top + if max_sr > 0 { ((track_h - thumb_h) * og.scroll_row as i32) / max_sr as i32 } else { 0 };
        fill(dc, RECT { left: target.right - sc(8), top: thumb_y, right: target.right - sc(4), bottom: thumb_y + thumb_h }, mix(card, pal().dim, 0.45), sc(4));
    }

    RestoreDC(dc, saved);
}
