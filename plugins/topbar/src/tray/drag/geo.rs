//! Pure drop-zone hit-testing geometry and list ordering helpers for tray drag-and-drop.

use super::{DragSource, DropTarget};

#[derive(Clone, Copy, Debug)]
pub(crate) struct BarDropGeo {
    pub(crate) bar_rect: [i32; 4],
    pub(crate) vertical: bool,
    pub(crate) tray_start: i32,
    pub(crate) zone_end: i32,
    pub(crate) slot_size: i32,
    pub(crate) has_chevron: bool,
    pub(crate) tray_all: bool,
    pub(crate) bar_count: usize,
    pub(crate) margin: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OverflowDropGeo {
    pub(crate) fly_rect: [i32; 4],
    pub(crate) pad: i32,
    pub(crate) cell: i32,
    pub(crate) cols: usize,
    pub(crate) count: usize,
}

fn in_rect(r: [i32; 4], pt: (i32, i32)) -> bool {
    pt.0 >= r[0] && pt.0 < r[2] && pt.1 >= r[1] && pt.1 < r[3]
}

pub(crate) fn resolve_drop_target(
    source: DragSource,
    cursor: (i32, i32),
    bar: Option<BarDropGeo>,
    overflow: Option<OverflowDropGeo>,
) -> DropTarget {
    if let Some(ov) = overflow {
        if in_rect(ov.fly_rect, cursor) {
            if ov.count == 0 {
                return if matches!(source, DragSource::Bar { .. }) {
                    DropTarget::OverflowSlot { index: 0, edge_after: false }
                } else {
                    DropTarget::None
                };
            }
            let cell = ov.cell.max(1);
            let cols = ov.cols.max(1);
            let rows = ov.count.div_ceil(cols);
            let lx = cursor.0 - ov.fly_rect[0] - ov.pad;
            let ly = cursor.1 - ov.fly_rect[1] - ov.pad;
            let col = (lx.max(0) / cell).min(cols as i32 - 1) as usize;
            let row = (ly.max(0) / cell).min(rows as i32 - 1) as usize;
            let raw = row * cols + col;
            return match source {
                DragSource::Overflow { slot } => {
                    let index = raw.min(ov.count - 1);
                    DropTarget::OverflowSlot { index, edge_after: index > slot }
                }
                DragSource::Bar { .. } => {
                    if raw >= ov.count {
                        DropTarget::OverflowSlot { index: ov.count - 1, edge_after: true }
                    } else {
                        let cell_x = lx - (col as i32) * cell;
                        DropTarget::OverflowSlot { index: raw, edge_after: cell_x >= cell / 2 }
                    }
                }
            };
        }
    }
    let Some(b) = bar else { return DropTarget::None };
    let on_cross = if b.vertical {
        cursor.0 >= b.bar_rect[0] - b.margin && cursor.0 < b.bar_rect[2] + b.margin
    } else {
        cursor.1 >= b.bar_rect[1] - b.margin && cursor.1 < b.bar_rect[3] + b.margin
    };
    if !on_cross {
        return DropTarget::None;
    }
    let pos = if b.vertical { cursor.1 } else { cursor.0 };
    let slot_size = b.slot_size.max(1);
    let first_icon = b.tray_start + i32::from(b.has_chevron) * slot_size;
    match source {
        DragSource::Bar { slot } => {
            if !b.tray_all {
                let chev_lo = if b.has_chevron { b.tray_start - b.margin } else { b.tray_start - slot_size };
                let chev_hi = if b.has_chevron { b.tray_start + slot_size } else { b.tray_start };
                if pos >= chev_lo && pos < chev_hi {
                    return DropTarget::Chevron;
                }
            }
            if pos >= first_icon && pos < b.zone_end + b.margin && b.bar_count > 0 {
                if pos >= first_icon + (b.bar_count as i32) * slot_size {
                    return DropTarget::BarSlot { index: b.bar_count };
                }
                let target = ((pos - first_icon) / slot_size).clamp(0, b.bar_count as i32 - 1) as usize;
                let index = if target > slot { target + 1 } else { target };
                return DropTarget::BarSlot { index };
            }
            DropTarget::None
        }
        DragSource::Overflow { .. } => {
            if pos >= b.tray_start - b.margin && pos < b.zone_end + b.margin {
                if b.bar_count == 0 {
                    return DropTarget::BarSlot { index: 0 };
                }
                let rel = pos - first_icon;
                if rel <= 0 {
                    return DropTarget::BarSlot { index: 0 };
                }
                let index = ((rel + slot_size / 2) / slot_size) as usize;
                return DropTarget::BarSlot { index: index.min(b.bar_count) };
            }
            DropTarget::None
        }
    }
}

/// Inserts or moves `key` so that among `live` items it lands at gap `insert_index` (`0..=live.len()`),
/// preserving offline entries already present in `list`. Returns `true` when `list` changed.
pub(crate) fn insert_in_order(list: &mut Vec<String>, live: &[String], key: &str, insert_index: usize) -> bool {
    for k in live {
        if !list.iter().any(|x| x == k) {
            list.push(k.clone());
        }
    }
    let idx = insert_index.min(live.len());
    enum Anchor { Before(String), After(String), End }
    let anchor = if live.is_empty() {
        Anchor::End
    } else if idx < live.len() {
        if let Some(next) = live[idx..].iter().find(|k| k.as_str() != key) {
            Anchor::Before(next.clone())
        } else if let Some(prev) = live[..idx].iter().rev().find(|k| k.as_str() != key) {
            Anchor::After(prev.clone())
        } else {
            return false;
        }
    } else if let Some(last) = live.iter().rev().find(|k| k.as_str() != key) {
        Anchor::After(last.clone())
    } else {
        return false;
    };
    let before = list.clone();
    list.retain(|x| x != key);
    let pos = match anchor {
        Anchor::Before(ref t) => list.iter().position(|x| x == t).unwrap_or(list.len()),
        Anchor::After(ref t) => list.iter().position(|x| x == t).map_or(list.len(), |p| p + 1),
        Anchor::End => list.len(),
    };
    list.insert(pos, key.to_string());
    *list != before
}
