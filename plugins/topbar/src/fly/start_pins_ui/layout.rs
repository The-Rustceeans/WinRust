//! Start menu viewport geometry, pin grid layout, and scroll clamping.

use super::*;

pub(in crate::fly) fn start_vp_bottom() -> i32 {
    start_h() - foot()
}

pub(super) fn start_vp_h() -> i32 {
    (start_vp_bottom() - list_y()).max(1)
}

pub(in crate::fly) fn max_scroll_y(content_h: i32) -> i32 {
    (content_h - start_vp_h()).max(0)
}

pub(super) fn all_grid() -> bool {
    crate::opt(crate::Opt::StartGrid) != 0 && QUERY.with_borrow(|q| q.is_empty())
}

pub(in crate::fly) fn visible_pin_count(query_empty: bool) -> usize {
    let pin_count = if query_empty { lock_pins().items.len() } else { 0 };
    crate::start_pins::visible_pin_count(crate::opt(crate::Opt::NoStartPins), query_empty, pin_count)
}

/// Apps listed under an expanded Start folder shift right by half a Start list icon, so the folder reads as their parent.
fn folder_indent() -> i32 {
    (START_LIST_ICON_PX / 2).max(1)
}

// Keep the six columns aligned with Pinned and the optional All grid, even for one shortcut.
fn recent_column(w: i32, idx: usize) -> (i32, i32) {
    let pad = (w / 4).clamp(0, 12);
    let span = (w - 2 * pad).max(0);
    let edge = |i| pad + span * i as i32 / GRID_COLS as i32;
    (edge(idx), edge(idx + 1))
}

pub(super) fn recent_horizontal(cur: usize, first: usize, size: usize, right: bool) -> usize {
    if right { (cur + 1).min(first + size - 1) } else { cur.saturating_sub(1).max(first) }
}

/// Unified vertical layout for Start's single scrollable page in logical px relative to `list_y()`.
pub(in crate::fly) fn start_layout(w: i32) -> StartLayout {
    let query_empty = QUERY.with_borrow(|q| q.is_empty());
    let grid_all = all_grid();
    let pin_count = visible_pin_count(query_empty);
    let f = filtered();
    let recent_count = SEG.get().n;
    let horizontal_recent = crate::start_recent_layout() == crate::StartRecentLayout::Horizontal;
    let app_count = f.len();
    let mut nodes = Vec::with_capacity(pin_count + app_count + 32);
    let mut y = 0;

    if query_empty && pin_count > 0 {
        nodes.push(StartNode::SectionHeader {
            text: t!(
                "Закреплённые",
                "Pinned", ar: "المثبتة",
                ja: "ピン留め済み",
                pt: "Fixados",
                zh: "已固定",
                cs: "Připnuto",
                es: "Anclados",
                de: "Angeheftet",
                fr: "Épinglés",
                tr: "Sabitlenenler",
                tw: "已釘選",
                ko: "고정됨", uk: "Закріплені", pl: "Przypięte"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        let cw = (w - 24) / GRID_COLS as i32;
        for idx in 0..pin_count {
            let (c, row) = ((idx % GRID_COLS) as i32, (idx / GRID_COLS) as i32);
            nodes.push(StartNode::PinTile {
                idx,
                left: 12 + c * cw,
                top: y + row * PIN_H,
                right: 12 + (c + 1) * cw,
                bottom: y + (row + 1) * PIN_H,
            });
        }
        let pin_rows = pin_count.div_ceil(GRID_COLS) as i32;
        y += pin_rows * PIN_H;
        y += SECTION_GAP;
    }

    if recent_count > 0 {
        nodes.push(StartNode::SectionHeader {
            text: t!("Недавние", "Recent", ar: "الأخيرة", zh: "最近使用", es: "Recientes", tw: "最近使用", uk: "Нещодавні", fr: "Récentes", de: "Zuletzt verwendet", tr: "Son kullanılanlar", pl: "Ostatnie"),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        for idx in 0..recent_count {
            let (left, right, height) = if horizontal_recent {
                let (left, right) = recent_column(w, idx);
                (left, right, RECENT_H)
            } else {
                (12, w - 12, LIST_H)
            };
            nodes.push(StartNode::AppRow { idx, left, top: y, right, bottom: y + height, tile: horizontal_recent });
            if !horizontal_recent {
                y += height;
            }
        }
        if horizontal_recent {
            y += RECENT_H;
        }
        y += SECTION_GAP;
    }

    if query_empty {
        nodes.push(StartNode::SectionHeader {
            text: t!(
                "Все",
                "All", ar: "الكل",
                ja: "すべて",
                pt: "Todos",
                zh: "全部",
                cs: "Vše",
                es: "Todo",
                de: "Alle",
                fr: "Tout",
                tr: "Tümü",
                tw: "全部",
                ko: "모두", uk: "Усі", pl: "Wszystkie"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
    }

    let all_cols = if grid_all {
        let cw = (w - 24) / GRID_COLS as i32;
        for idx in recent_count..app_count {
            let i = idx - recent_count;
            let (c, row) = ((i % GRID_COLS) as i32, (i / GRID_COLS) as i32);
            nodes.push(StartNode::AppRow {
                idx,
                left: 12 + c * cw,
                top: y + row * GRID_H,
                right: 12 + (c + 1) * cw,
                bottom: y + (row + 1) * GRID_H,
                tile: true,
            });
        }
        y += (app_count - recent_count).div_ceil(GRID_COLS) as i32 * GRID_H;
        GRID_COLS
    } else if query_empty {
        let apps = lock_apps();
        let open_folder = lock_open_group().clone();
        let indent = folder_indent();
        let entries: Vec<all_list::AllListEntry<'_>> = f
            .iter()
            .enumerate()
            .skip(recent_count)
            .map(|(idx, &ai)| {
                let (name, child) = apps
                    .get(ai)
                    .map_or(("", false), |app| (app.name.as_str(), is_open_folder_child(app, &open_folder)));
                all_list::AllListEntry { idx, name, is_open_folder_child: child }
            })
            .collect();
        let (next_y, cols) = all_list::layout_all_list(&entries, w, y, indent, &mut nodes);
        y = next_y;
        cols
    } else {
        for idx in 0..app_count {
            nodes.push(StartNode::AppRow { idx, left: 12, top: y, right: w - 12, bottom: y + LIST_H, tile: false });
            y += LIST_H;
        }
        1
    };

    StartLayout { nodes, filtered: f, content_h: y, pin_count, recent_count, horizontal_recent, app_count, all_cols }
}

pub(in crate::fly) fn start_node_rect(left: i32, top: i32, right: i32, bottom: i32, scroll_y: i32) -> RECT {
    let dy = list_y() - scroll_y;
    r(left, top + dy, right, bottom + dy)
}

pub(in crate::fly) fn clip_to_vp(rc: RECT) -> Option<RECT> {
    let top = rc.top.max(sc(list_y()));
    let bottom = rc.bottom.min(sc(start_vp_bottom()));
    if bottom > top { Some(RECT { top, bottom, ..rc }) } else { None }
}

pub(super) fn pin_tile_rect(w: i32, idx: usize) -> Option<RECT> {
    let sy = SCROLL_Y.get();
    start_layout(w).nodes.into_iter().find_map(|n| match n {
        StartNode::PinTile { idx: i, left, top, right, bottom } if i == idx => Some(start_node_rect(left, top, right, bottom, sy)),
        _ => None,
    })
}

pub(in crate::fly) fn clamp_start_scroll(w: i32) {
    if crate::start_win7() {
        let (_, total) = win7_rows();
        SCROLL_Y.set(SCROLL_Y.get().clamp(0, win7_max_scroll()));
        SEL.set(SEL.get().min(total.saturating_sub(1)));
        return;
    }
    let layout = start_layout(w);
    let max_y = max_scroll_y(layout.content_h);
    SCROLL_Y.set(SCROLL_Y.get().clamp(0, max_y));
    let total = layout.pin_count + layout.app_count;
    SEL.set(SEL.get().min(total.saturating_sub(1)));
}


#[cfg(test)]
mod recent_tiles_tests {
    use super::*;

    #[test]
    fn six_columns_fill_one_row_without_overflow_at_normal_and_narrow_widths() {
        for w in [560, 320, 185, 80] {
            let cols = (0..GRID_COLS).map(|i| recent_column(w, i)).collect::<Vec<_>>();
            assert!(cols.iter().all(|&(left, right)| 0 <= left && left < right && right <= w));
            assert!(cols.windows(2).all(|a| a[0].1 == a[1].0));
            assert_eq!(cols[0].0, w - cols[GRID_COLS - 1].1);
        }
        const { assert!(RECENT_H < 2 * LIST_H) };
    }

    #[test]
    fn horizontal_recent_navigation_stays_in_the_row_after_pins() {
        assert_eq!(recent_horizontal(3, 3, 2, false), 3);
        assert_eq!(recent_horizontal(3, 3, 2, true), 4);
        assert_eq!(recent_horizontal(4, 3, 2, true), 4);
        assert_eq!(recent_horizontal(4, 3, 2, false), 3);
        assert_eq!(recent_horizontal(0, 0, 1, true), 0);
    }
}
