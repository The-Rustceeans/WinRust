//! Grouped All-list layout for Start: letter sections, their six-column grid, and shared row helpers.

use super::*;

/// Lays out the grouped six-column grid from `(filtered index, index bucket)` entries. A group always starts on a new
/// row and gets its own heading; unused cells at the end of its last row stay blank rather than being filled by the next
/// letter. The right rail width is reserved from every tile column.
pub(in crate::fly) fn grouped_grid_nodes(w: i32, start_y: i32, entries: &[(usize, String)]) -> (Vec<StartNode>, Vec<(String, i32)>, i32) {
    let cw = (w - 24 - RAIL_RESERVED) / GRID_COLS as i32;
    let mut nodes = Vec::with_capacity(entries.len() + 8);
    let mut sections = Vec::new();
    let mut y = start_y;
    let mut in_group = 0usize;
    let mut current: Option<&str> = None;
    for (idx, bucket) in entries {
        if current != Some(bucket.as_str()) {
            if in_group > 0 {
                y += in_group.div_ceil(GRID_COLS) as i32 * GRID_H;
                in_group = 0;
            }
            nodes.push(StartNode::LetterHeader { label: bucket.clone(), top: y, bottom: y + LETTER_H });
            sections.push((bucket.clone(), y));
            y += LETTER_H;
            current = Some(bucket.as_str());
        }
        let (col, row) = ((in_group % GRID_COLS) as i32, (in_group / GRID_COLS) as i32);
        nodes.push(StartNode::AppRow {
            idx: *idx,
            left: 12 + col * cw,
            top: y + row * GRID_H,
            right: 12 + (col + 1) * cw,
            bottom: y + (row + 1) * GRID_H,
            tile: true,
        });
        in_group += 1;
    }
    if in_group > 0 { y += in_group.div_ceil(GRID_COLS) as i32 * GRID_H; }
    (nodes, sections, y)
}

/// Nearest tile in the requested direction, used by grouped grids where headers and short rows make arithmetic on the
/// app index wrong. Selection ids are the same as in `move_start_sel`: pin index, or pin count + filtered app index.
pub(super) fn grid_neighbor(layout: &StartLayout, cur: usize, wp: usize) -> Option<usize> {
    let tiles: Vec<(usize, i32, i32)> = layout.nodes.iter().filter_map(|n| match n {
        StartNode::PinTile { idx, left, right, top, bottom } => Some((*idx, left + right, top + bottom)),
        StartNode::AppRow { idx, left, right, top, bottom, tile: true } => Some((layout.pin_count + *idx, left + right, top + bottom)),
        _ => None,
    }).collect();
    let &(_, cx, cy) = tiles.iter().find(|t| t.0 == cur)?;
    let (mut best, mut best_dist): (Option<usize>, (i32, i32)) = (None, (i32::MAX, i32::MAX));
    for &(id, x, y) in &tiles {
        if id == cur { continue; }
        let (dx, dy) = ((x - cx).abs(), (y - cy).abs());
        let cand = match wp as u16 {
            VK_LEFT if y == cy && x < cx => (dx, dy),
            VK_RIGHT if y == cy && x > cx => (dx, dy),
            VK_UP if y < cy => (dy, dx),
            VK_DOWN if y > cy => (dy, dx),
            _ => continue,
        };
        if best.is_none() || cand.0 < best_dist.0 || (cand.0 == best_dist.0 && cand.1 < best_dist.1) {
            best = Some(id);
            best_dist = cand;
        }
    }
    best
}

/// Left edge (logical px) of a non-macOS list row. Expanded folder children move right by the same half-icon step in
/// both grouped and plain lists, so turning letter headings off never removes the visual hierarchy.
pub(super) fn list_row_left(base: i32, indent: i32, folder_child: bool) -> i32 {
    base + if folder_child { indent.max(0) } else { 0 }
}
