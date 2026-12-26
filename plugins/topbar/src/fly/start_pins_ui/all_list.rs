//! Pure Start menu icon sizing, 2-column All-apps bucket layout, row label bounds, and keyboard navigation.
//! Kept free of Win32 drawing/window calls so every rule is host-testable.

use super::*;
use super::layout::recent_horizontal;

/// Logical Start menu icon sizes, decoupled from the taskbar's `icon_px()`.
pub(in crate::fly) const START_PIN_ICON_PX: i32 = 32;
pub(in crate::fly) const START_RECENT_ICON_PX: i32 = 28;
pub(in crate::fly) const START_LIST_ICON_PX: i32 = 24;

/// Minimum logical Start panel width for 2-column All-apps list mode.
pub(super) const ALL_LIST_TWO_COL_MIN_W: i32 = 420;
/// Logical horizontal gap between the two All-apps columns.
pub(super) const ALL_COL_GAP: i32 = 8;

/// Physical icon sizes for Start menu tiles and list rows at a given DPI scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::fly) struct StartIconSizes {
    pub(in crate::fly) pin: i32,
    pub(in crate::fly) recent: i32,
    pub(in crate::fly) list: i32,
}

/// Computes physical Start menu icon sizes at `scale`, independent of taskbar bar/icon density.
pub(in crate::fly) fn start_icon_sizes_at(scale: f32) -> StartIconSizes {
    let s = |v: i32| ((v as f32 * scale).round() as i32).max(1);
    StartIconSizes { pin: s(START_PIN_ICON_PX), recent: s(START_RECENT_ICON_PX), list: s(START_LIST_ICON_PX) }
}

/// Physical Start menu icon sizes for the current monitor scale.
pub(in crate::fly) fn start_icon_sizes() -> StartIconSizes {
    start_icon_sizes_at(display_scale())
}

/// Computes `(name_right, badge_left)` inside an All-apps or search row.
/// Reserves right-hand space for the hint/badge only when `badge_w > 0`.
pub(in crate::fly) fn row_text_bounds(
    rc_right: i32,
    text_left: i32,
    badge_w: i32,
    right_pad: i32,
    gap: i32,
    min_name_w: i32,
) -> (i32, Option<i32>) {
    let inner_right = (rc_right - right_pad).max(text_left);
    if badge_w <= 0 {
        return (inner_right, None);
    }
    let min_badge_left = (text_left + min_name_w + gap).min(inner_right);
    let badge_left = (inner_right - badge_w).max(min_badge_left);
    let name_right = (badge_left - gap).max(text_left);
    (name_right, (badge_left < inner_right).then_some(badge_left))
}

pub(super) fn all_list_cols(w: i32) -> usize {
    if w >= ALL_LIST_TWO_COL_MIN_W { 2 } else { 1 }
}

/// Horizontal logical bounds `(left, right)` for column `col` of `cols` in All-apps list mode.
pub(super) fn all_list_column_bounds(w: i32, col: usize, cols: usize, indent: i32) -> (i32, i32) {
    let left_edge = 12 + indent;
    let right_edge = (w - 12).max(left_edge + 1);
    if cols <= 1 {
        return (left_edge, right_edge);
    }
    let avail = (right_edge - left_edge).max(1);
    let col_w = ((avail - ALL_COL_GAP).max(1)) / 2;
    if col == 0 {
        (left_edge, left_edge + col_w)
    } else {
        (left_edge + col_w + ALL_COL_GAP, right_edge)
    }
}

pub(super) struct AllListEntry<'a> {
    pub(super) idx: usize,
    pub(super) name: &'a str,
    pub(super) is_open_folder_child: bool,
}

pub(super) fn letter_bucket(name: &str) -> String {
    match name.trim_start().chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().to_string(),
        _ => "#".to_string(),
    }
}

/// Lays out All-apps list rows grouped by letter bucket, using 2 balanced columns in wide mode.
/// Returns `(next_y, columns_used)`.
pub(super) fn layout_all_list(
    entries: &[AllListEntry<'_>],
    w: i32,
    start_y: i32,
    indent: i32,
    nodes: &mut Vec<StartNode>,
) -> (i32, usize) {
    let cols = all_list_cols(w);
    let mut y = start_y;
    let mut col = 0usize;
    let mut last_bucket: Option<String> = None;
    let mut in_folder_children = false;

    let flush_row = |y: &mut i32, col: &mut usize| {
        if *col > 0 {
            *y += LIST_H;
            *col = 0;
        }
    };

    for entry in entries {
        if entry.is_open_folder_child {
            if !in_folder_children {
                flush_row(&mut y, &mut col);
                in_folder_children = true;
            }
            let (left, right) = all_list_column_bounds(w, col, cols, indent);
            nodes.push(StartNode::AppRow { idx: entry.idx, left, top: y, right, bottom: y + LIST_H, tile: false });
            col += 1;
            if col >= cols {
                y += LIST_H;
                col = 0;
            }
            continue;
        }

        if in_folder_children {
            flush_row(&mut y, &mut col);
            in_folder_children = false;
        }
        let bucket = letter_bucket(entry.name);
        if last_bucket.as_deref() != Some(bucket.as_str()) {
            flush_row(&mut y, &mut col);
            nodes.push(StartNode::LetterHeader { label: bucket.clone(), top: y, bottom: y + LETTER_H });
            y += LETTER_H;
            last_bucket = Some(bucket);
        }
        let (left, right) = all_list_column_bounds(w, col, cols, 0);
        nodes.push(StartNode::AppRow { idx: entry.idx, left, top: y, right, bottom: y + LIST_H, tile: false });
        col += 1;
        if col >= cols {
            y += LIST_H;
            col = 0;
        }
    }

    flush_row(&mut y, &mut col);
    (y, cols)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NavDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NavItem {
    pub(super) sel: usize,
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
}

pub(super) fn nav_items(nodes: &[StartNode], pin_count: usize) -> Vec<NavItem> {
    nodes
        .iter()
        .filter_map(|n| match *n {
            StartNode::PinTile { idx, left, top, right, .. } => Some(NavItem { sel: idx, left, top, right }),
            StartNode::AppRow { idx, left, top, right, .. } => Some(NavItem { sel: pin_count + idx, left, top, right }),
            StartNode::SectionHeader { .. } | StartNode::LetterHeader { .. } => None,
        })
        .collect()
}

/// Computes the next selection index for an arrow key press across Pinned, Recent, and All-apps nodes.
/// Returns `None` when the key should be ignored (e.g. Left/Right in a single-column section).
pub(super) fn next_start_sel(
    items: &[NavItem],
    cur: usize,
    dir: NavDir,
    pin_count: usize,
    recent_count: usize,
    horizontal_recent: bool,
    all_cols: usize,
) -> Option<usize> {
    let total = items.len();
    if total == 0 {
        return None;
    }
    let cur = cur.min(total - 1);
    let in_pin = cur < pin_count;
    let in_recent = !in_pin && cur - pin_count < recent_count;
    let is_lr = matches!(dir, NavDir::Left | NavDir::Right);
    let horizontal_keys = in_pin || if in_recent { horizontal_recent } else { all_cols > 1 };
    if is_lr && !horizontal_keys {
        return None;
    }
    let next = match dir {
        NavDir::Left => {
            if in_recent {
                recent_horizontal(cur, pin_count, recent_count, false)
            } else {
                cur.saturating_sub(1)
            }
        }
        NavDir::Right => {
            if in_recent {
                recent_horizontal(cur, pin_count, recent_count, true)
            } else {
                (cur + 1).min(total - 1)
            }
        }
        NavDir::Up | NavDir::Down => {
            let cur_item = items.iter().find(|it| it.sel == cur)?;
            let cx = cur_item.left + cur_item.right;
            let cy = cur_item.top;
            let down = dir == NavDir::Down;
            items
                .iter()
                .filter(|it| if down { it.top > cy } else { it.top < cy })
                .min_by_key(|it| (it.top.abs_diff(cy), (it.left + it.right).abs_diff(cx)))
                .map_or(cur, |it| it.sel)
        }
    };
    Some(next)
}

/// Computes the clamped vertical scroll offset that keeps `next` (and any immediately preceding header) visible.
pub(super) fn scroll_target_for_sel(
    nodes: &[StartNode],
    pin_count: usize,
    next: usize,
    cur_sy: i32,
    vp_h: i32,
    content_h: i32,
) -> i32 {
    let max_y = (content_h - vp_h.max(1)).max(0);
    let bounds = nodes.iter().find_map(|n| match *n {
        StartNode::PinTile { idx, top, bottom, .. } if next < pin_count && idx == next => Some((top, bottom)),
        StartNode::AppRow { idx, top, bottom, .. } if next >= pin_count && idx == next - pin_count => Some((top, bottom)),
        _ => None,
    });
    let Some((top, bottom)) = bounds else {
        return cur_sy.clamp(0, max_y);
    };
    let mut sy = cur_sy;
    if next == 0 {
        sy = 0;
    } else if top < sy {
        let header_top = nodes.iter().find_map(|n| match *n {
            StartNode::LetterHeader { top: ht, bottom: hb, .. } | StartNode::SectionHeader { top: ht, bottom: hb, .. }
                if hb == top && bottom - ht <= vp_h =>
            {
                Some(ht)
            }
            _ => None,
        });
        sy = header_top.unwrap_or(top);
    } else if bottom > sy + vp_h {
        sy = bottom - vp_h;
    }
    sy.clamp(0, max_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_icon_sizes_are_decoupled_from_taskbar_and_scale_with_dpi() {
        let s100 = start_icon_sizes_at(1.0);
        assert_eq!(s100, StartIconSizes { pin: 32, recent: 28, list: 24 });

        let s125 = start_icon_sizes_at(1.25);
        assert_eq!(s125, StartIconSizes { pin: 40, recent: 35, list: 30 });

        let s150 = start_icon_sizes_at(1.5);
        assert_eq!(s150, StartIconSizes { pin: 48, recent: 42, list: 36 });

        // Compact taskbar settings (bar_size=3 very small, icon_size=60) produce 16 px on the taskbar,
        // while Start menu icons remain full 32 / 28 / 24 logical px.
        assert_eq!(crate::app_icon::logical(3, 60, 0), 16);
        assert!(s100.pin > crate::app_icon::logical(3, 60, 0));
        assert!(s100.recent > crate::app_icon::logical(3, 60, 0));
        assert!(s100.list > crate::app_icon::logical(3, 60, 0));

        // Icon + top/bottom margins + label room stay cleanly inside each cell at 100%, 125%, and 150% DPI.
        for scale in [1.0f32, 1.25, 1.5] {
            let s = start_icon_sizes_at(scale);
            let px = |v: i32| (v as f32 * scale).round() as i32;
            assert!(px(10) + s.pin + px(4) + px(24) <= px(PIN_H));
            assert!(px(7) + s.recent + px(4) + px(14) <= px(RECENT_H));
            assert!(s.list + px(8) <= px(LIST_H));
        }
    }

    #[test]
    fn row_text_bounds_uses_full_width_when_no_badge_and_reserves_exact_badge_when_drawn() {
        // 2-col row: [12..276], icon+gap ends at 58, right pad 12 -> full text right is 264.
        assert_eq!(row_text_bounds(276, 58, 0, 12, 8, 60), (264, None));
        // With "App" badge (24 px): badge at 240..264, name at 58..232.
        assert_eq!(row_text_bounds(276, 58, 24, 12, 8, 60), (232, Some(240)));
        // Very wide badge in narrow row still guarantees minimum room for the app name.
        let (name_r, badge_l) = row_text_bounds(200, 58, 160, 12, 8, 60);
        assert_eq!(name_r, 118);
        assert_eq!(badge_l, Some(126));
    }

    #[test]
    fn two_column_all_apps_buckets_layout_balanced_non_overlapping_rects() {
        let names = ["Alpha", "Ant", "Atom", "Box", "Calc", "Calendar", "Camera", "Clock"];
        let entries: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, &name)| AllListEntry { idx: i, name, is_open_folder_child: false })
            .collect();
        let mut nodes = Vec::new();
        let (end_y, cols) = layout_all_list(&entries, 560, 0, 12, &mut nodes);
        assert_eq!(cols, 2);

        // Expect 3 letter headers (A, B, C) and 8 app rows.
        let headers: Vec<(&str, i32, i32)> = nodes
            .iter()
            .filter_map(|n| match n {
                StartNode::LetterHeader { label, top, bottom } => Some((label.as_str(), *top, *bottom)),
                _ => None,
            })
            .collect();
        assert_eq!(headers.iter().map(|h| h.0).collect::<Vec<_>>(), vec!["A", "B", "C"]);

        // Bucket A (3 items -> 2 rows): 0..24 header, 24..64 row 0 (2 cols), 64..104 row 1 (1 col)
        // Bucket B (1 item -> 1 row): 104..128 header, 128..168 row 0 (1 col)
        // Bucket C (4 items -> 2 rows): 168..192 header, 192..232 row 0 (2 cols), 232..272 row 1 (2 cols)
        assert_eq!(headers[0], ("A", 0, 24));
        assert_eq!(headers[1], ("B", 104, 128));
        assert_eq!(headers[2], ("C", 168, 192));
        assert_eq!(end_y, 272);

        let rows: Vec<(usize, i32, i32, i32, i32)> = nodes
            .iter()
            .filter_map(|n| match *n {
                StartNode::AppRow { idx, left, top, right, bottom, tile } => {
                    assert!(!tile);
                    Some((idx, left, top, right, bottom))
                }
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 8);

        // Every rect fits within [12, 548] and no two rects overlap.
        for &(idx, l, t, r, b) in &rows {
            assert!(l >= 12 && r <= 548 && l < r && t < b, "row {idx} out of bounds: ({l},{t},{r},{b})");
        }
        for i in 0..rows.len() {
            for j in (i + 1)..rows.len() {
                let (_, l1, t1, r1, b1) = rows[i];
                let (_, l2, t2, r2, b2) = rows[j];
                let overlap = l1 < r2 && l2 < r1 && t1 < b2 && t2 < b1;
                assert!(!overlap, "rows {} and {} overlap", rows[i].0, rows[j].0);
            }
        }
        // Row 0 of A: Alpha left, Ant right, equal widths.
        assert_eq!(rows[0].2, rows[1].2);
        assert_eq!(rows[0].3 - rows[0].1, rows[1].3 - rows[1].1);
        assert_eq!(rows[1].1 - rows[0].3, ALL_COL_GAP);
    }

    #[test]
    fn narrow_width_falls_back_to_single_column() {
        let entries = [
            AllListEntry { idx: 0, name: "Alpha", is_open_folder_child: false },
            AllListEntry { idx: 1, name: "Ant", is_open_folder_child: false },
        ];
        let mut nodes = Vec::new();
        let (end_y, cols) = layout_all_list(&entries, 320, 0, 12, &mut nodes);
        assert_eq!(cols, 1);
        assert_eq!(end_y, LETTER_H + 2 * LIST_H);
    }

    #[test]
    fn keyboard_navigation_and_scrolling_cover_even_odd_and_single_item_buckets() {
        let names = ["Alpha", "Ant", "Atom", "Box", "Calc", "Calendar", "Camera", "Clock"];
        let entries: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, &name)| AllListEntry { idx: i, name, is_open_folder_child: false })
            .collect();
        let mut nodes = Vec::new();
        let (content_h, cols) = layout_all_list(&entries, 560, 0, 12, &mut nodes);
        let items = nav_items(&nodes, 0);

        let go = |cur, dir| next_start_sel(&items, cur, dir, 0, 0, false, cols);
        // Row 0 of A: 0 (left) <-> 1 (right)
        assert_eq!(go(0, NavDir::Right), Some(1));
        assert_eq!(go(1, NavDir::Left), Some(0));
        // Down from both columns of A row 0 lands on odd trailing item 2 (Atom)
        assert_eq!(go(0, NavDir::Down), Some(2));
        assert_eq!(go(1, NavDir::Down), Some(2));
        // Down from Atom -> single-item bucket B (Box = 3) -> Calc (4) -> Camera (6)
        assert_eq!(go(2, NavDir::Down), Some(3));
        assert_eq!(go(3, NavDir::Down), Some(4));
        assert_eq!(go(4, NavDir::Right), Some(5));
        assert_eq!(go(5, NavDir::Down), Some(7));
        assert_eq!(go(7, NavDir::Down), Some(7)); // bottom clamps
        // Up from Clock (7) -> Calendar (5) -> Box (3) -> Atom (2) -> Alpha (0)
        assert_eq!(go(7, NavDir::Up), Some(5));
        assert_eq!(go(5, NavDir::Up), Some(3));
        assert_eq!(go(3, NavDir::Up), Some(2));
        assert_eq!(go(2, NavDir::Up), Some(0));
        assert_eq!(go(0, NavDir::Up), Some(0)); // top clamps

        // Scrolling down to bottom row clamps to max_scroll, scrolling back up reveals preceding LetterHeader.
        let vp_h = 140;
        let sy_bot = scroll_target_for_sel(&nodes, 0, 7, 0, vp_h, content_h);
        assert_eq!(sy_bot, content_h - vp_h);
        // Moving up to Box (top=128, header B top=104) while sy_bot=132 pulls header B into view at 104.
        let sy_b = scroll_target_for_sel(&nodes, 0, 3, sy_bot, vp_h, content_h);
        assert_eq!(sy_b, 104);
        assert_eq!(scroll_target_for_sel(&nodes, 0, 0, sy_b, vp_h, content_h), 0);
    }

    #[test]
    fn expanded_folder_children_stay_indented_under_their_folder_without_duplicate_headers() {
        let entries = [
            AllListEntry { idx: 0, name: "Git", is_open_folder_child: false },
            AllListEntry { idx: 1, name: "Git Bash", is_open_folder_child: true },
            AllListEntry { idx: 2, name: "Git CMD", is_open_folder_child: true },
            AllListEntry { idx: 3, name: "Google Chrome", is_open_folder_child: false },
        ];
        let mut nodes = Vec::new();
        let (_, cols) = layout_all_list(&entries, 560, 0, 12, &mut nodes);
        assert_eq!(cols, 2);
        let headers: Vec<_> = nodes.iter().filter(|n| matches!(n, StartNode::LetterHeader { .. })).collect();
        assert_eq!(headers.len(), 1);
        let rows: Vec<_> = nodes
            .iter()
            .filter_map(|n| match *n {
                StartNode::AppRow { idx, left, top, right, .. } => Some((idx, left, top, right)),
                _ => None,
            })
            .collect();
        assert_eq!(rows[0].1, 12); // Git at col 0
        assert_eq!(rows[1].1, 24); // Git Bash indented on next row
        assert_eq!(rows[1].2, rows[0].2 + LIST_H);
        assert_eq!(rows[2].2, rows[1].2); // Git CMD beside Git Bash
        assert_eq!(rows[3].1, 12); // Google Chrome back at unindented col 0
        assert_eq!(rows[3].2, rows[1].2 + LIST_H);
    }

    #[test]
    fn navigation_crosses_pinned_recent_and_two_column_all_and_ignores_lr_in_search() {
        // 2 pinned tiles + 2 horizontal recent tiles + 3 two-column All apps (bucket A).
        let mut nodes = vec![
            StartNode::PinTile { idx: 0, left: 12, top: 34, right: 101, bottom: 120 },
            StartNode::PinTile { idx: 1, left: 101, top: 34, right: 190, bottom: 120 },
            StartNode::AppRow { idx: 0, left: 12, top: 174, right: 101, bottom: 238, tile: true },
            StartNode::AppRow { idx: 1, left: 101, top: 174, right: 190, bottom: 238, tile: true },
        ];
        let entries = [
            AllListEntry { idx: 2, name: "Alpha", is_open_folder_child: false },
            AllListEntry { idx: 3, name: "Ant", is_open_folder_child: false },
            AllListEntry { idx: 4, name: "Atom", is_open_folder_child: false },
        ];
        let (_, cols) = layout_all_list(&entries, 560, 292, 12, &mut nodes);
        let items = nav_items(&nodes, 2);

        // Pin 0 -> Down -> Recent 0 (sel=2) -> Right -> Recent 1 (sel=3) -> Down -> Alpha (sel=4)
        assert_eq!(next_start_sel(&items, 0, NavDir::Down, 2, 2, true, cols), Some(2));
        assert_eq!(next_start_sel(&items, 2, NavDir::Right, 2, 2, true, cols), Some(3));
        assert_eq!(next_start_sel(&items, 3, NavDir::Right, 2, 2, true, cols), Some(3)); // clamps in recent row
        assert_eq!(next_start_sel(&items, 3, NavDir::Down, 2, 2, true, cols), Some(4));
        assert_eq!(next_start_sel(&items, 4, NavDir::Right, 2, 2, true, cols), Some(5));
        assert_eq!(next_start_sel(&items, 5, NavDir::Down, 2, 2, true, cols), Some(6));

        // 1-column search results ignore Left/Right and step linearly with Up/Down.
        let search_nodes = vec![
            StartNode::AppRow { idx: 0, left: 12, top: 0, right: 548, bottom: 40, tile: false },
            StartNode::AppRow { idx: 1, left: 12, top: 40, right: 548, bottom: 80, tile: false },
        ];
        let search_items = nav_items(&search_nodes, 0);
        assert_eq!(next_start_sel(&search_items, 0, NavDir::Left, 0, 0, false, 1), None);
        assert_eq!(next_start_sel(&search_items, 0, NavDir::Right, 0, 0, false, 1), None);
        assert_eq!(next_start_sel(&search_items, 0, NavDir::Down, 0, 0, false, 1), Some(1));
        assert_eq!(next_start_sel(&search_items, 1, NavDir::Up, 0, 0, false, 1), Some(0));
    }
}
