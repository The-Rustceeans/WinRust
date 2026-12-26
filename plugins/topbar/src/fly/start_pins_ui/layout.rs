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
    crate::start_prefs::current().layout == winrust_common::startmenu::StartLayout::Grid && QUERY.with_borrow(|q| q.is_empty())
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
    let prefs = crate::start_prefs::current();
    let query_empty = QUERY.with_borrow(|q| q.is_empty());
    let grid_all = all_grid();
    let grouped_list = query_empty && !grid_all && prefs.group_by_initial;
    let grouped_grid = grid_all && prefs.group_by_initial;
    // Grouping owns a fixed rail slot for the whole initial page, including Pinned and Recent above the All list, so
    // the rail can never cover the last tile column. Typing a query and the ungrouped compact grid reclaim the width.
    let reserve_rail = query_empty && prefs.group_by_initial;
    let content_w = w - if reserve_rail { RAIL_RESERVED } else { 0 };
    let pin_count = visible_pin_count(query_empty);
    let f = filtered();
    let recent_count = SEG.get().n;
    let horizontal_recent = crate::start_recent_layout() == crate::StartRecentLayout::Horizontal;
    let app_count = f.len();
    let mut nodes = Vec::with_capacity(pin_count + app_count + 32);
    let mut sections: Vec<(String, i32)> = Vec::new();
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
                ko: "고정됨", uk: "Закріплені"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        let cw = (content_w - 24) / GRID_COLS as i32;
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
            text: t!("Недавние", "Recent", ar: "الأخيرة", zh: "最近使用", es: "Recientes", tw: "最近使用", uk: "Нещодавні", fr: "Récentes", de: "Zuletzt verwendet", tr: "Son kullanılanlar"),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        for idx in 0..recent_count {
            let (left, right, height) = if horizontal_recent {
                let (left, right) = recent_column(content_w, idx);
                (left, right, RECENT_H)
            } else {
                (12, content_w - 12, LIST_H)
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
                ko: "모두", uk: "Усі"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
    }

    let all_cols = if grouped_grid {
        let apps = lock_apps();
        let open_folder = lock_open_group().clone();
        let mut current = String::new();
        let mut entries = Vec::with_capacity(app_count.saturating_sub(recent_count));
        for (idx, &ai) in f.iter().enumerate().skip(recent_count) {
            let Some(app) = apps.get(ai) else { continue };
            if !is_open_folder_child(app, &open_folder) { current = all_list::letter_bucket(&app.name); }
            if current.is_empty() { current = "#".to_string(); }
            entries.push((idx, current.clone()));
        }
        let (mut grid_nodes, mut grid_sections, end_y) = grouped_grid_nodes(w, y, &entries);
        nodes.append(&mut grid_nodes);
        sections.append(&mut grid_sections);
        y = end_y;
        GRID_COLS
    } else if grid_all {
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
    } else if grouped_list {
        let apps = lock_apps();
        let open_folder = lock_open_group().clone();
        let indent = folder_indent();
        let mut last_bucket: Option<String> = None;
        for (idx, &ai) in f.iter().enumerate().skip(recent_count) {
            let mut left = 12;
            if let Some(app) = apps.get(ai) {
                if is_open_folder_child(app, &open_folder) {
                    left = list_row_left(left, indent, true);
                } else {
                    let bucket = all_list::letter_bucket(&app.name);
                    if last_bucket.as_deref() != Some(bucket.as_str()) {
                        nodes.push(StartNode::LetterHeader { label: bucket.clone(), top: y, bottom: y + LETTER_H });
                        sections.push((bucket.clone(), y));
                        y += LETTER_H;
                        last_bucket = Some(bucket);
                    }
                }
            }
            nodes.push(StartNode::AppRow { idx, left, top: y, right: content_w - 12, bottom: y + LIST_H, tile: false });
            y += LIST_H;
        }
        1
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
        let apps = lock_apps();
        let open_folder = lock_open_group().clone();
        let indent = folder_indent();
        let first = if query_empty { recent_count } else { 0 };
        for idx in first..app_count {
            let folder_child = query_empty && f.get(idx).and_then(|&ai| apps.get(ai)).is_some_and(|app| is_open_folder_child(app, &open_folder));
            let left = list_row_left(12, indent, folder_child);
            nodes.push(StartNode::AppRow { idx, left, top: y, right: w - 12, bottom: y + LIST_H, tile: false });
            y += LIST_H;
        }
        1
    };

    let rail = if reserve_rail { rail_geometry(w, &sections, list_y(), start_vp_h()) } else { Vec::new() };
    StartLayout { nodes, filtered: f, content_h: y, pin_count, recent_count, horizontal_recent, app_count, all_grid: grid_all, grouped_grid, rail, all_cols }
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
#[cfg(test)]
mod rail_and_group_layout_tests {
    use super::*;
    use super::super::grouped::grid_neighbor;
    use super::super::nav::navigation_origin;
    use super::super::rail::RAIL_W;

    #[test]
    fn fixed_rail_is_centred_inside_the_viewport_and_jumps_to_section_anchors() {
        let sections = vec![("#".to_string(), 10), ("A".to_string(), 40), ("B".to_string(), 90)];
        let rail = rail_geometry(560, &sections, 66, 300);
        assert_eq!(rail.len(), 3);
        assert!(rail.iter().all(|r| r.left == 526 && r.right == 548), "rail stays inside the right padding");
        assert_eq!((rail[0].top, rail[0].bottom), (183, 205));
        assert_eq!((rail[2].top, rail[2].bottom), (227, 249));
        assert_eq!(rail[0].anchor, 10); // anchors are content coordinates and remain independent of rail's fixed y
        assert_eq!(active_rail(&rail, 0, 100), Some(0));
        assert_eq!(active_rail(&rail, 0, 0), Some(0), "everything fits: the first section leads");
        assert_eq!(active_rail(&rail, 35, 100), Some(0));
        assert_eq!(active_rail(&rail, 40, 100), Some(1));
        assert_eq!(active_rail(&rail, 94, 100), Some(2));
        assert_eq!(active_rail(&rail, 100, 100), Some(2), "bottom stays on the last, possibly short, section");
        assert_eq!(rail_jump_target(&rail, 0, 100), Some(8));
        assert_eq!(rail_jump_target(&rail, 1, 100), Some(38));
        assert_eq!(rail_jump_target(&rail, 2, 100), Some(88));
        assert_eq!(rail_jump_target(&rail, 2, 30), Some(30), "short trailing section clamps to maximum scroll");
        assert_eq!(rail_jump_target(&rail, 3, 100), None);
        assert!(rail_geometry(560, &sections[..1], 66, 300).is_empty(), "one section needs no navigation");
        assert!(rail_geometry(560, &sections, 66, 0).is_empty());
    }

    #[test]
    fn large_alphabet_rail_shrinks_rows_to_remain_visible() {
        let sections: Vec<(String, i32)> = (0..27).map(|i| (i.to_string(), i * 20)).collect();
        let rail = rail_geometry(560, &sections, 66, 378);
        let h = rail[0].bottom - rail[0].top;
        assert_eq!(h, 14);
        assert!(rail.last().unwrap().bottom <= 66 + 378);
        assert!(rail.iter().all(|r| r.bottom > r.top));
        let short = rail_geometry(560, &sections, 66, 120);
        assert!(short.iter().all(|r| r.top >= 66 && r.bottom <= 66 + 120), "even a minimum-height viewport keeps every letter visible");
        assert!(short.iter().all(|r| r.bottom > r.top));
    }

    #[test]
    fn first_arrow_picks_an_end_and_only_a_prior_keyboard_choice_resumes_from_sel() {
        assert_eq!(navigation_origin(false, 0, 5, VK_DOWN as usize), 0);
        assert_eq!(navigation_origin(false, 0, 5, VK_RIGHT as usize), 0);
        assert_eq!(navigation_origin(false, 0, 5, VK_UP as usize), 4);
        assert_eq!(navigation_origin(false, 0, 5, VK_LEFT as usize), 4);
        assert_eq!(navigation_origin(true, 2, 5, VK_DOWN as usize), 2);
        assert_eq!(navigation_origin(true, 9, 5, VK_UP as usize), 4, "stale index is clamped after the list shrinks");
    }

    #[test]
    fn plain_list_rows_keep_the_same_folder_child_indent_as_grouped_rows() {
        let indent = 16;
        let parent = list_row_left(12, indent, false);
        let child = list_row_left(12, indent, true);
        assert_eq!(parent, 12);
        assert_eq!(child, 28);
        assert_eq!(child - parent, indent, "expanded children retain the half-icon hierarchy without letter headings");
        assert_eq!(list_row_left(12, -4, true), 12, "a negative indent can never push rows outside the panel");
    }

    #[test]
    fn grouped_grid_starts_each_bucket_on_a_new_row_and_reserves_the_rail() {
        let mut entries: Vec<(usize, String)> = vec![(0, "#".to_string()), (1, "#".to_string())];
        entries.extend((2..=9).map(|i| (i, "A".to_string())));
        entries.push((10, "B".to_string()));
        let (nodes, sections, end_y) = grouped_grid_nodes(560, 0, &entries);
        assert_eq!(end_y, 400);
        assert_eq!(sections, vec![("#".to_string(), 0), ("A".to_string(), 106), ("B".to_string(), 294)]);
        let headers: Vec<(String, i32, i32)> = nodes.iter().filter_map(|n| match n {
            StartNode::LetterHeader { label, top, bottom } => Some((label.clone(), *top, *bottom)), _ => None,
        }).collect();
        assert_eq!(headers, vec![("#".to_string(), 0, 24), ("A".to_string(), 106, 130), ("B".to_string(), 294, 318)]);
        let tiles: Vec<(usize, i32, i32, i32, i32)> = nodes.iter().filter_map(|n| match *n {
            StartNode::AppRow { idx, left, top, right, bottom, tile: true } => Some((idx, left, top, right, bottom)), _ => None,
        }).collect();
        assert_eq!(tiles.len(), entries.len());
        assert_eq!(tiles[0], (0, 12, 24, 97, 106));
        assert_eq!(tiles[1], (1, 97, 24, 182, 106));
        assert_eq!(tiles[2], (2, 12, 130, 97, 212), "A starts at the first column under its own heading");
        assert_eq!(tiles[7], (7, 437, 130, 522, 212), "six tiles in the first A row");
        assert_eq!(tiles[8], (8, 12, 212, 97, 294), "the seventh A tile wraps to a fresh row");
        assert_eq!(tiles[9], (9, 97, 212, 182, 294));
        assert_eq!(tiles[10], (10, 12, 318, 97, 400), "B starts a new row instead of filling A's trailing four blanks");
        let rail_left = 560 - 12 - RAIL_W;
        assert!(tiles.iter().all(|t| t.1 >= 12 && t.3 <= rail_left - 4), "tiles never sit under the fixed rail");
        let empty: Vec<(usize, String)> = Vec::new();
        let (empty_nodes, empty_sections, empty_y) = grouped_grid_nodes(560, 77, &empty);
        assert!(empty_nodes.is_empty() && empty_sections.is_empty() && empty_y == 77);
    }

    #[test]
    fn grouped_grid_arrow_keys_respect_headers_and_short_rows() {
        let entries: Vec<(usize, String)> = (0usize..=10).map(|i| (i, if i < 2 { "#" } else if i == 10 { "B" } else { "A" }.to_string())).collect();
        let (nodes, _, content_h) = grouped_grid_nodes(560, 0, &entries);
        let layout = StartLayout { nodes, filtered: (0..11).collect(), content_h, pin_count: 0, recent_count: 0, horizontal_recent: false, app_count: 11, all_grid: true, grouped_grid: true, rail: Vec::new(), all_cols: GRID_COLS };
        let left = VK_LEFT as usize;
        let right = VK_RIGHT as usize;
        let up = VK_UP as usize;
        let down = VK_DOWN as usize;
        assert_eq!(grid_neighbor(&layout, 7, right), None, "right at the end of a short group does not fall into the next group's first tile");
        assert_eq!(grid_neighbor(&layout, 8, left), None);
        assert_eq!(grid_neighbor(&layout, 1, right), None, "a short # row does not wrap onto the A heading's tile");
        assert_eq!(grid_neighbor(&layout, 8, right), Some(9));
        assert_eq!(grid_neighbor(&layout, 9, left), Some(8));
        assert_eq!(grid_neighbor(&layout, 8, up), Some(2), "same column in the previous visual row");
        assert_eq!(grid_neighbor(&layout, 2, down), Some(8));
        assert_eq!(grid_neighbor(&layout, 9, down), Some(10), "down reaches a single-tile group below");
        assert_eq!(grid_neighbor(&layout, 10, up), Some(8), "up prefers the closest column in the preceding row");
        assert_eq!(grid_neighbor(&layout, 0, up), None);
        assert_eq!(grid_neighbor(&layout, 10, down), None);
    }
}