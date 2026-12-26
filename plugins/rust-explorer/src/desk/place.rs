//! Desktop new-item placement and partial `later` recovery.
//! Pure helpers live here so they can be unit-tested without Win32 windows.

use super::{Grid, origin};
use crate::*;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

thread_local! {
    static PENDING_NEW: RefCell<Option<(String, POINT)>> = const { RefCell::new(None) };
}

/// Record the screen position where a right-click created `name` on the desktop.
pub(crate) fn expect_new_at(name: &str, screen_pt: POINT) {
    PENDING_NEW.with_borrow_mut(|p| *p = Some((name.to_owned(), screen_pt)));
}

/// Consume the pending click position if `names` now contains that item.
pub(super) fn take_pending_area_pt(list: HWND, names: &[String]) -> Option<(String, (i32, i32))> {
    let matches = PENDING_NEW.with_borrow(|p| {
        p.as_ref().is_some_and(|(name, _)| names.iter().any(|n| n.eq_ignore_ascii_case(name)))
    });
    if !matches {
        return None;
    }
    let (name, mut pt) = PENDING_NEW.with_borrow_mut(Option::take)?;
    unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(list, &mut pt); }
    let o = origin();
    Some((name, (pt.x - o.0, pt.y - o.1)))
}

/// The grid cell containing a click at primary-area coordinates `(x, y)`.
pub(super) fn click_cell(grid: &Grid, (x, y): (i32, i32)) -> (i32, i32) {
    (x.div_euclid(grid.cx), y.div_euclid(grid.cy))
}

/// Like Grid::cell, but tolerates the narrow right-edge column remnant and the last half-row of a work area: a saved
/// icon there is still on a visible monitor and must keep its place instead of being pushed into later and cascading.
pub(super) fn loose_cell(grid: &Grid, p: (i32, i32)) -> Option<(i32, i32)> {
    let c = grid.nearest(p);
    if grid.cells.contains(&c) { return Some(c); }
    let (x, y) = (c.0 * grid.cx, c.1 * grid.cy);
    grid.areas.iter().any(|&(l, t, r, b)| x >= l && y >= t && x + grid.cx / 2 <= r && y + grid.cy / 2 <= b).then_some(c)
}

pub(super) struct LaterPlan {
    pub(super) placements: Vec<(usize, (i32, i32))>,
    pub(super) new_entries: Vec<(String, (i32, i32))>,
    pub(super) only_new: bool,
}

/// Assign cells for items whose saved position could not be used directly (`later`).
/// - A pending right-click-created item is placed first, nearest the clicked cell.
/// - Displaced items that already have a saved position stay nearest that saved position.
/// - Other new items fill down the columns from the first free cell.
pub(super) fn plan_later(
    grid: &Grid,
    names: &[String],
    old: &HashMap<String, (i32, i32)>,
    later: &[usize],
    taken: &mut HashSet<(i32, i32)>,
    pending: Option<(&str, (i32, i32))>,
) -> LaterPlan {
    let only_new = !later.is_empty() && later.iter().all(|&i| !old.contains_key(&names[i]));
    let is_pending = |i: usize| {
        pending.is_some_and(|(pname, _)| !old.contains_key(&names[i]) && names[i].eq_ignore_ascii_case(pname))
    };
    let mut order = Vec::with_capacity(later.len());
    order.extend(later.iter().copied().filter(|&i| is_pending(i)));
    order.extend(later.iter().copied().filter(|&i| !is_pending(i)));

    let mut placements = Vec::with_capacity(order.len());
    let mut new_entries = Vec::new();
    for i in order {
        let want = if let Some((_, pt)) = pending.filter(|_| is_pending(i)) {
            Some(click_cell(grid, pt))
        } else {
            old.get(&names[i]).map(|&saved_pt| grid.nearest(saved_pt))
        };
        let cell = grid.free(taken, want);
        taken.insert(cell);
        placements.push((i, cell));
        if !old.contains_key(&names[i]) {
            new_entries.push((names[i].clone(), grid.at(cell)));
        }
    }
    LaterPlan { placements, new_entries, only_new }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_cell_floors_inside_the_clicked_cell() {
        let g = Grid::new(100, 90, &[(0, 0, 500, 360)]);
        assert_eq!(click_cell(&g, (0, 0)), (0, 0));
        assert_eq!(click_cell(&g, (190, 80)), (1, 0));
        assert_eq!(click_cell(&g, (100, 90)), (1, 1));
        assert_eq!(click_cell(&g, (-1, 0)), (-1, 0));
    }

    #[test]
    fn pending_new_item_takes_clicked_cell_even_with_displaced_saved_item() {
        let g = Grid::new(100, 90, &[(0, 0, 500, 360)]);
        let names = vec!["OffScreen".to_string(), "New folder".to_string()];
        // OffScreen had a saved position on an unplugged monitor to the right.
        let old = HashMap::from([("OffScreen".to_string(), (900, 180))]);
        let mut taken = HashSet::new();
        let plan = plan_later(&g, &names, &old, &[0, 1], &mut taken, Some(("new folder", (250, 200))));
        assert!(!plan.only_new, "partial later must not claim all items are new");
        assert_eq!(plan.new_entries, vec![("New folder".to_string(), (200, 180))]);
        let pos_of = |idx: usize| plan.placements.iter().find(|&&(i, _)| i == idx).unwrap().1;
        assert_eq!(pos_of(1), (2, 2), "new item lands in the clicked cell");
        assert_eq!(pos_of(0), (4, 2), "displaced item stays nearest its saved position");
    }

    #[test]
    fn pending_new_item_uses_nearest_free_cell_when_clicked_cell_is_taken() {
        let g = Grid::new(100, 90, &[(0, 0, 500, 360)]);
        let names = vec!["New.txt".to_string()];
        let old = HashMap::new();
        let mut taken = HashSet::from([(2, 1)]);
        let plan = plan_later(&g, &names, &old, &[0], &mut taken, Some(("New.txt", (240, 120))));
        assert!(plan.only_new);
        assert_eq!(plan.placements, vec![(0, (1, 1))]);
        assert_eq!(plan.new_entries, vec![("New.txt".to_string(), (100, 90))]);
    }

    #[test]
    fn hiding_recycle_bin_keeps_its_saved_position_for_later_restore() {
        let g = Grid::new(100, 90, &[(0, 0, 500, 360)]);
        let old = HashMap::from([
            (BIN.to_string(), (200, 90)),
            ("Work".to_string(), (0, 0)),
            ("notes.txt".to_string(), (0, 90)),
        ]);
        // Recycle Bin hidden: remaining items keep their saved cells and nothing rewrites desktop-icons.txt.
        let hidden_names = vec!["Work".to_string(), "notes.txt".to_string()];
        let mut taken = HashSet::new();
        let mut later = Vec::new();
        for (i, name) in hidden_names.iter().enumerate() {
            match old.get(name).and_then(|&p| loose_cell(&g, p)).filter(|c| !taken.contains(c)) {
                Some(c) => { taken.insert(c); }
                None => later.push(i),
            }
        }
        let plan = plan_later(&g, &hidden_names, &old, &later, &mut taken, None);
        assert!(later.is_empty());
        assert!(!plan.only_new);
        assert!(plan.new_entries.is_empty());
        assert_eq!(old.get(BIN), Some(&(200, 90)));

        // Recycle Bin re-enabled: returns straight to its preserved saved cell (2, 1).
        assert_eq!(old.get(BIN).and_then(|&p| loose_cell(&g, p)), Some((2, 1)));
    }
}
