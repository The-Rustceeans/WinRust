//! topbar flyouts: Start pinned-page layout, drag-and-drop sorting, open Pinned Group overlay, and inline rename.
//! (split out of fly.rs and start.rs to keep module boundaries clean).

use super::*;

pub(super) const START_HEADER_H: i32 = 34;
pub(super) const PIN_H: i32 = 86;
pub(super) const LIST_H: i32 = 40;
const RECENT_H: i32 = 64;
pub(super) const LETTER_H: i32 = 24;
pub(super) const SECTION_GAP: i32 = 20;
pub(super) const GROUP_COLS: usize = 4;
pub(super) const GROUP_CARD_W: i32 = 400;
pub(super) const GROUP_TITLE_H: i32 = 48;
pub(super) const GROUP_ANIM_MS: f32 = 140.0;
pub(super) const TILE_GLIDE_MS: f32 = 220.0;
pub(super) const CARET_TIMER_ID: usize = 9;

#[derive(Clone, Copy)]
pub(super) struct OpenPinGroup {
    pub(super) idx: usize,
    pub(super) from: RECT,
    pub(super) t0: std::time::Instant,
    pub(super) scroll_row: usize,
    pub(super) sel: usize,
}

#[derive(Clone)]
pub(super) struct GroupRename {
    pub(super) buf: String,
    pub(super) cursor: usize,
    pub(super) anchor: usize,
    pub(super) dragging: bool,
}

impl GroupRename {
    pub(super) fn sel_range(&self) -> (usize, usize) {
        let len = self.buf.chars().count();
        let (a, c) = (self.anchor.min(len), self.cursor.min(len));
        (a.min(c), a.max(c))
    }

    pub(super) fn has_sel(&self) -> bool {
        let (lo, hi) = self.sel_range();
        lo < hi
    }

    pub(super) fn delete_sel(&mut self) -> bool {
        let (lo, hi) = self.sel_range();
        if lo >= hi {
            return false;
        }
        let (lb, hb) = (char_byte_idx(&self.buf, lo), char_byte_idx(&self.buf, hi));
        self.buf.drain(lb..hb);
        self.cursor = lo;
        self.anchor = lo;
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PinDragSrc {
    Top(usize),
    Member { group: usize, member: usize },
}

#[derive(Clone, Copy)]
pub(super) struct PinDrag {
    pub(super) src: PinDragSrc,
    pub(super) down: (i32, i32),
    pub(super) cur: (i32, i32),
    pub(super) active: bool,
    pub(super) dirty: bool,
}

thread_local! {
    pub(super) static SCROLL_Y: Cell<i32> = const { Cell::new(0) };
    pub(super) static OPEN_PIN_GROUP: Cell<Option<OpenPinGroup>> = const { Cell::new(None) };
    pub(super) static GROUP_RENAME: RefCell<Option<GroupRename>> = const { RefCell::new(None) };
    pub(super) static PIN_DRAG: Cell<Option<PinDrag>> = const { Cell::new(None) };
    pub(super) static TILE_GLIDE: RefCell<HashMap<String, (f32, f32, std::time::Instant)>> = RefCell::new(HashMap::new());
    pub(super) static CARET_ON: Cell<bool> = const { Cell::new(true) };
}

pub(super) fn lock_pins() -> std::sync::MutexGuard<'static, crate::start_pins::PinLayout> {
    PIN_LAYOUT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn lock_apps() -> std::sync::MutexGuard<'static, Vec<AppEntry>> {
    APPS.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn lock_open_group() -> std::sync::MutexGuard<'static, String> {
    OPEN_GROUP.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub(super) fn default_group_name() -> &'static str {
    t!(
        "Новая группа",
        "New group", ar: "مجموعة جديدة",
        ja: "新しいグループ",
        pt: "Novo grupo",
        zh: "新建分组",
        cs: "Nová skupina",
        es: "Nuevo grupo",
        de: "Neue Gruppe",
        fr: "Nouveau groupe",
        tr: "Yeni grup",
        tw: "新群組",
        ko: "새 그룹", uk: "Нова група"
    )
}

#[derive(Clone)]
pub(super) enum StartNode {
    SectionHeader { text: &'static str, top: i32, bottom: i32 },
    LetterHeader { label: String, top: i32, bottom: i32 },
    PinTile { idx: usize, left: i32, top: i32, right: i32, bottom: i32 },
    AppRow { idx: usize, left: i32, top: i32, right: i32, bottom: i32, tile: bool },
}

pub(super) struct StartLayout {
    pub(super) nodes: Vec<StartNode>,
    pub(super) filtered: Vec<usize>,
    pub(super) content_h: i32,
    pub(super) pin_count: usize,
    pub(super) recent_count: usize,
    pub(super) horizontal_recent: bool,
    pub(super) app_count: usize,
    pub(super) all_grid: bool,
    pub(super) grouped_grid: bool,
    pub(super) rail: Vec<StartRailItem>,
    pub(super) all_cols: usize,
}


mod all_list;
mod drag;
mod drag_drop;
mod grouped;
mod group;
mod layout;
mod names;
mod letters;
mod nav;
mod rail;
mod rename;

use grouped::{grouped_grid_nodes, list_row_left};
use rail::{rail_geometry, RAIL_RESERVED};
pub(in crate::fly) use rail::{active_rail, rail_jump_target, StartRailItem};
pub(in crate::fly) use all_list::{row_text_bounds, start_icon_sizes};
use all_list::START_LIST_ICON_PX;
pub(in crate::fly) use layout::{visible_pin_count, clamp_start_scroll, clip_to_vp, max_scroll_y, start_layout, start_node_rect, start_vp_bottom};
pub(in crate::fly) use names::{app_name_for_path, resolve_uwp_pin_name, warm_pin_names};
pub(in crate::fly) use nav::{activate_start_sel, launch_path, move_start_sel, open_pin_group_at};
pub(in crate::fly) use letters::{close_start_letters, jump_to_letter, paint_start_letters, start_content_rects, start_letters_active, toggle_start_letters};
pub(in crate::fly) use group::{activate_pin_group_sel, char_byte_idx, close_pin_group, end_group_rename_drag, group_card_rect, group_member_rect, group_title_rect, group_visible_rows, move_pin_group_sel, open_group_snapshot, scroll_pin_group};
pub(in crate::fly) use rename::{commit_group_rename, handle_group_rename_char, handle_group_rename_key, handle_group_rename_move, start_group_rename};
pub(in crate::fly) use drag::{cancel_pin_drag, clear_tile_glide, drag_crossed, group_member_glide_key, live_pin_drag, pin_drop_preview, pin_item_glide_key, tile_glide_offset};
pub(in crate::fly) use drag_drop::{finish_pin_drag};
pub(in crate::fly) use drag::sync_start_after_pin_change;