//! Start menu keyboard navigation and app/pin activation.

use super::*;
use super::all_list::{NavDir, nav_items, next_start_sel, scroll_target_for_sel};
use super::grouped::grid_neighbor;
use super::layout::{pin_tile_rect, start_vp_h, visible_pin_count};
use super::rename::cancel_group_rename;

/// Starting entry for an arrow press. With nothing chosen yet, Down/Right selects the first item and Up/Left the last.
/// SEL=0 is only a default-Enter slot, not a prior selection: treating it as one made the first Down jump to item 2.
pub(super) fn navigation_origin(chosen: bool, selected: usize, total: usize, wp: usize) -> usize {
    if chosen {
        selected.min(total - 1)
    } else if matches!(wp as u16, VK_DOWN | VK_RIGHT) {
        0
    } else {
        total - 1
    }
}

pub(in crate::fly) fn move_start_sel(w: i32, wp: usize) -> bool {
    // Win7: single-column linear list — Down/Up/Left/Right all move by one row.
    if crate::start_win7() {
        let (_, total) = win7_rows();
        if total == 0 {
            return false;
        }
        let cur = SEL.get().min(total - 1);
        let down = wp == VK_DOWN as usize || wp == VK_RIGHT as usize;
        let up = wp == VK_UP as usize || wp == VK_LEFT as usize;
        if !down && !up {
            return false;
        }
        let next = if down { (cur + 1).min(total - 1) } else { cur.saturating_sub(1) };
        SEL.set(next);
        // Scroll to keep the selected row in view (logical px; the list ends at the real panel height).
        let (_, h) = size(Kind::Start);
        let avail = win7::rows_avail(h);
        let row_top = win7::TOP_MARGIN + next as i32 * win7::ROW_H;
        let row_bottom = row_top + win7::ROW_H;
        let sy = SCROLL_Y.get();
        let vp_top = win7::TOP_MARGIN + sy;
        let vp_bottom = vp_top + avail;
        let mut next_sy = sy;
        if row_top < vp_top {
            next_sy = (row_top - win7::TOP_MARGIN).max(0);
        } else if row_bottom > vp_bottom {
            next_sy = (row_bottom - avail - win7::TOP_MARGIN).max(0);
        }
        SCROLL_Y.set(next_sy.clamp(0, win7::max_scroll(h, total)));
        return true;
    }
    let dir = match wp as u16 {
        VK_UP => NavDir::Up,
        VK_DOWN => NavDir::Down,
        VK_LEFT => NavDir::Left,
        VK_RIGHT => NavDir::Right,
        _ => return false,
    };
    let layout = start_layout(w);
    let items = nav_items(&layout.nodes, layout.pin_count);
    let total = items.len();
    if total == 0 { return false; }
    let was_chosen = CHOSEN.get();
    let cur = navigation_origin(was_chosen, SEL.get(), total, wp);
    let Some(next) = next_start_sel(
        &items, cur, dir, layout.pin_count, layout.recent_count, layout.horizontal_recent, layout.all_cols,
    ) else { return false; };
    let next = if was_chosen { next } else { cur };
    let next = if was_chosen && layout.all_grid && layout.grouped_grid && cur >= layout.pin_count + layout.recent_count {
        grid_neighbor(&layout, cur, wp).unwrap_or(next)
    } else { next };
    SEL.set(next);
    CHOSEN.set(true);
    let next_sy = scroll_target_for_sel(&layout.nodes, layout.pin_count, next, SCROLL_Y.get(), start_vp_h(), layout.content_h);
    SCROLL_Y.set(next_sy);
    true
}
pub(in crate::fly) unsafe fn activate_start_sel(w: i32) -> bool {
    // Win7: sel is a row index (0..N in the left-column linear list).
    if crate::start_win7() {
        let (pin_n, total) = win7_rows();
        if total == 0 {
            return false;
        }
        let sel = SEL.get().min(total - 1);
        if sel < pin_n {
            // Activate pinned item: open its app or group.
            let item = lock_pins().items.get(sel).cloned();
            match item {
                Some(crate::start_pins::StartItem::App(path)) => {
                    launch_path(&path);
                    return true;
                }
                Some(crate::start_pins::StartItem::Group { .. }) => {
                    // Enter on a group row opens the group card, as in the other styles; Start stays open.
                    open_pin_group_at(sel, win7::left_row(sel, SCROLL_Y.get()));
                    return false;
                }
                _ => { return false; }
            }
        } else {
            // Launch from filtered list.
            let ai = sel - pin_n;
            if launch(ai) {
                return true;
            }
            return false;
        }
    }
    let query_empty = QUERY.with_borrow(|q| q.is_empty());
    let pin_count = visible_pin_count(query_empty);
    let sel = SEL.get();
    if sel < pin_count {
        activate_pin_item(w, sel)
    } else {
        launch(sel - pin_count)
    }
}

pub(in crate::fly) unsafe fn launch_path(path: &str) {
    let store_name = lock_apps().iter().find(|a| a.path_str.eq_ignore_ascii_case(path) && a.is_store).map(|a| a.name.clone());
    if let Some(name) = store_name {
        bump_name(&name);
    }
    open(&wide(path));
}

pub(super) unsafe fn activate_pin_item(w: i32, idx: usize) -> bool {
    let item = lock_pins().items.get(idx).cloned();
    match item {
        Some(crate::start_pins::StartItem::App(path)) => {
            launch_path(&path);
            true
        }
        Some(crate::start_pins::StartItem::Group { .. }) => {
            let from = pin_tile_rect(w, idx).unwrap_or_else(|| r(w / 2 - 44, list_y(), w / 2 + 44, list_y() + PIN_H));
            open_pin_group_at(idx, from);
            false
        }
        None => false,
    }
}

/// Opens the Pinned Group card for pin `idx`, growing from `from` (the clicked tile or row). Shared by every style
/// that can open a group card, including Win7, where the card grows out of the group's left-column row.
pub(in crate::fly) unsafe fn open_pin_group_at(idx: usize, from: RECT) {
    close_start_letters();
    OPEN_PIN_GROUP.set(Some(OpenPinGroup { idx, from, t0: std::time::Instant::now(), scroll_row: 0, sel: 0 }));
    reset_start_wheel();
    cancel_group_rename(FH.get());
}
