//! The look of the file manager window, in the same palette as topbar: the top part (tabs, back / forward / up / reload,
//! address pill) and the status line are painted by hand (double buffered, eased hover, click flash); the file list is the
//! native list themed dark with taller rows. Its metrics follow the window DPI.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::{cell::{Cell, RefCell}, collections::HashMap, path::Path};
use windows_sys::Win32::{Graphics::Gdi::*, System::SystemInformation::GetTickCount64};

mod frame;
mod thumb_rename;
mod list_draw;
mod overlays;
pub(crate) mod zebra;
pub(crate) mod smooth_scroll;
mod groups;
mod columns;
mod marquee;
mod list_proc;
mod layout;
mod paint;
mod status;
mod tips;
mod chrome;
mod nav_pins;
mod drives;
pub(crate) mod drive_tiles;
mod nav_layout;
mod nav_paint;
#[cfg(test)]
mod tests;

pub use frame::{dark_mode, dark_title, show_painted, restyle, style_browser_list, style_list};
pub use thumb_rename::{DETAILS_ROW_H, ROW_H, begin_rename, clamp_rename_pos, end_rename, row_height};
pub(crate) use thumb_rename::*;
pub use list_draw::{list_draw};
pub(crate) use list_draw::*;
pub(crate) use overlays::*;
pub(crate) use groups::*;
pub use columns::{drive_columns, fit_browser_columns, fit_columns, folder_size_fits, measure_columns, resize_column};
pub(crate) use columns::*;
pub use marquee::{forward_margin_press, over_list_area};
pub(crate) use marquee::*;
pub use list_proc::{row_hot};
pub(crate) use list_proc::*;
pub use layout::{clear_remote_tab_drag, new_menu_anchor, place_edit, remote_tab_drag, tab_at, view_menu_anchor};
pub(crate) use layout::*;
pub use paint::{gdiplus_start};
pub(crate) use paint::*;
pub(crate) use status::margin_dirty;
pub use status::{paint_status, status_dirty};
pub use tips::{dismiss_tip};
pub(crate) use tips::*;
pub use nav_pins::{HOME_ROW, nav_at, nav_hot, nav_pin_hot, nav_pin_zone, nav_refresh, nav_refresh_pins, nav_window, onedrive, onedrive_hidden, pin_action, save_pin, save_pin_place, set_onedrive_hidden};
pub(crate) use nav_pins::*;
pub use drives::{command_row, FAVORITES, MAPDRIVE, drive_rows, drive_text, nav_dirty, nav_init, nav_path};
pub(crate) use drives::*;
pub(crate) use drive_tiles::{free_text, usage_bar};
pub use nav_layout::{layout_children};
pub(crate) use nav_layout::*;
pub(crate) use nav_paint::*;
pub(crate) use chrome::proc;

// The colours come from the WinRust style the topbar gear picks (normal, terminal, dock, tiling): the same palette as the bar.
pub use winrust_common::style::{pal, ui_face};
// sunk surfaces: darker than the window on the dark styles, white on the light one
// a background the user picked is used as is: darkened, a white one turned grey (#355)
pub(crate) fn own_bg() -> bool { winrust_common::style::custom_colors().is_some_and(|c| c[0] != u32::MAX) }
pub fn listbg() -> u32 { if own_bg() { pal().bg } else if winrust_common::style::style().light() { winrust_common::style::card() } else { mix(pal().bg, 0, 0.22) } }
pub fn pill() -> u32 { if own_bg() { mix(pal().bg, pal().text, 0.06) } else if winrust_common::style::style().light() { mix(pal().bg, pal().text, 0.06) } else { mix(pal().bg, 0, 0.35) } }
pub fn off() -> u32 { mix(pal().dim, pal().bg, 0.45) }

pub const CHROME_H: i32 = 88;
pub const STATUS_H: i32 = 26;
pub(crate) const LIST_MARGIN: i32 = 32; // before Name and at the right edge of grouped icon views

pub(crate) const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features

// what the pointer is over / what a click does
pub(crate) const NONE: i32 = -1;
pub(crate) const BACK: i32 = 1;
pub(crate) const FWD: i32 = 2;
pub(crate) const UP: i32 = 3;
pub(crate) const RELOAD: i32 = 4;
pub(crate) const SEARCH: i32 = 5;
pub(crate) const VIEW: i32 = 6;
pub(crate) const PLUS: i32 = 7;
pub(crate) const MORE: i32 = 8; // the folder menu
pub(crate) const NEW: i32 = 9; // the New button with its drop-down
pub(crate) const SCOPE: i32 = 20; // search scope chip inside the address pill
pub(crate) const SIDE: i32 = 16; // the details pane on / off
pub(crate) const CMD: i32 = 30; // + 0..7: cut, copy, paste, rename, delete (Windows 11 command buttons), PowerShell, PowerShell as administrator
pub(crate) const CMD_GLYPHS: [&str; 7] = ["\u{E8C6}", "\u{E8C8}", "\u{E77F}", "\u{E8AC}", "\u{E74D}", "\u{E756}", "\u{E7EF}"];
pub(crate) const CMD_END: i32 = CMD + CMD_GLYPHS.len() as i32;
pub(crate) const TAB: i32 = 100; // + index
pub(crate) const CLOSE: i32 = 200; // + index
pub(crate) const CRUMB: i32 = 400; // + index: a part of the path in the address pill

thread_local! {
    pub(crate) static CRUMBS: RefCell<Vec<(RECT, PathBuf)>> = const { RefCell::new(Vec::new()) }; // where each path part was painted
    pub(crate) static SEARCHING: RefCell<Option<String>> = const { RefCell::new(None) }; // the list shows hits for this query
}

/// The list shows search hits for `q` (None: a folder again); the pill says so instead of showing the path.
pub fn set_search(q: Option<String>) { SEARCHING.set(q); }
pub fn searching() -> bool { SEARCHING.with_borrow(|query| query.is_some()) }
/// The left pane's "Recent files" row, no folder either; as a query (no file name has a colon): the list shows those files.
pub const RECENT: &str = "::recent";
pub fn recent() -> bool { SEARCHING.with_borrow(|q| q.as_deref() == Some(RECENT)) }

thread_local! {
    pub(crate) static ASKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static SEARCH_SCOPE: std::cell::Cell<crate::finding::SearchScope> = const { std::cell::Cell::new(crate::finding::SearchScope::Folder) };
    pub(crate) static SCOPE_RECT: std::cell::Cell<RECT> = const { std::cell::Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
}
/// The address box is taking a search (Ctrl+F, the magnifier button): what is typed is a query, not a path.
pub fn set_asking(on: bool) { ASKING.set(on); }
pub fn asking() -> bool { ASKING.get() }
pub fn search_query() -> Option<String> { SEARCHING.with_borrow(|q| q.clone()) }
pub(crate) fn search_scope() -> crate::finding::SearchScope { SEARCH_SCOPE.get() }
pub(crate) fn set_search_scope(s: crate::finding::SearchScope) { SEARCH_SCOPE.set(s); }

pub(crate) unsafe fn scope_chip_metrics(chrome: HWND, dir: &Path) -> Option<(String, i32)> {
    if !(asking() || searching() && !recent()) { return None; }
    let label = crate::finding::scope_chip_label(search_scope(), dir);
    let dc = GetDC(chrome);
    if dc.is_null() { return None; }
    let f = font(12, 400, ui_face()) as HFONT;
    let of = SelectObject(dc, f);
    let mut tr = rc(0, 0, 0, 0);
    DrawTextW(dc, w(&label).as_ptr(), -1, &mut tr, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, of);
    DeleteObject(f);
    ReleaseDC(chrome, dc);
    Some((label, (tr.right + sc(18)).min(sc(150))))
}

/// Folder of the path part `i` of the address pill.
pub fn crumb_path(i: usize) -> Option<PathBuf> { CRUMBS.with_borrow(|c| c.get(i).map(|x| x.1.clone())) }

pub(crate) fn crumb_at(x: i32, y: i32) -> Option<usize> { CRUMBS.with_borrow(|c| c.iter().position(|(r, _)| inside(r, x, y))) }

/// Path parts with the folder each one opens: C:\Users\me -> [("C:", C:\), ("Users", C:\Users), ("me", C:\Users\me)].
pub(crate) fn crumbs_of(dir: &Path) -> Vec<(String, PathBuf)> {
    if this_pc(dir) { return vec![(pc_label().into(), dir.to_path_buf())]; }
    let mut acc = PathBuf::new();
    dir.components().filter_map(|c| {
        acc.push(c.as_os_str());
        match c {
            std::path::Component::RootDir => None, // folded into the drive part
            std::path::Component::Prefix(p) => { acc.push("\\"); Some((p.as_os_str().to_string_lossy().into_owned(), acc.clone())) }
            _ => Some((c.as_os_str().to_string_lossy().into_owned(), acc.clone())),
        }
    }).collect()
}

#[derive(Clone, Copy)]
pub(crate) struct TabDrag { pub(crate) from: usize, pub(crate) x0: i32, pub(crate) y0: i32, pub(crate) x: i32, pub(crate) moved: bool, pub(crate) slot: usize, pub(crate) outside: bool, pub(crate) target: HWND }

thread_local! {
    pub(crate) static SCALE: Cell<f32> = const { Cell::new(1.0) };
    pub(crate) static HV: RefCell<HashMap<i32, (f32, u64)>> = RefCell::new(HashMap::new()); // eased hover per element: (0..1, last update)
    pub(crate) static BUSY: Cell<bool> = const { Cell::new(false) }; // something is still easing: paint another frame
    pub(crate) static HOT: Cell<i32> = const { Cell::new(NONE) };
    pub(crate) static PRESS: Cell<(i32, u64)> = const { Cell::new((i32::MIN, 0)) };
    pub(crate) static BRUSH: Cell<isize> = const { Cell::new(0) }; // address box background
    pub(crate) static TIPWND: Cell<isize> = const { Cell::new(0) }; // the toolbar tooltip popup
    pub(crate) static TIPTEXT: RefCell<String> = const { RefCell::new(String::new()) };
    pub(crate) static TIPSIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // size of the tooltip popup's last text
    pub(crate) static NEW_W: Cell<i32> = const { Cell::new(0) }; // width of the New button at this DPI and font
    pub(crate) static TABDRAG: Cell<Option<TabDrag>> = const { Cell::new(None) }; // a tab pressed on the bar: dragging reorders it, dragging out opens a window
    pub(crate) static REMOTE_HOVER: Cell<Option<usize>> = const { Cell::new(None) }; // slot shown while a tab dragged from another explorer window is over this one

}

pub fn init_scale() {
    unsafe {
        let dc = GetDC(ptr::null_mut());
        set_dpi(GetDeviceCaps(dc, LOGPIXELSX as i32) as u32);
        ReleaseDC(ptr::null_mut(), dc);
    }
}

pub fn set_dpi(dpi: u32) {
    if dpi != 0 { SCALE.set(dpi as f32 / 96.0); NEW_W.set(0); }
}

pub fn sc(v: i32) -> i32 { (v as f32 * SCALE.get()).round() as i32 }
/// The gap between the navigation pane and the file list, in pixels.
pub(crate) fn list_margin() -> i32 { sc(LIST_MARGIN) }
/// The window's DPI scale factor (1.0 at 96 DPI).
pub(crate) fn scale() -> f32 { SCALE.get() }

pub(crate) fn now() -> u64 { unsafe { GetTickCount64() } }

pub(crate) fn ease(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }

pub(crate) fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t) as u32
    };
    ch(0) | ch(8) << 8 | ch(16) << 16
}

/// Eased 0..1 hover value of one element; keeps the painter running while it moves. With Windows' animation effects
/// off it is simply the target value (no frames scheduled).
pub(crate) fn hv(key: i32, on: bool) -> f32 {
    let target = if on { 1.0 } else { 0.0 };
    if !winrust_common::motion::enabled() {
        return target;
    }
    let t = now();
    let v = HV.with_borrow_mut(|m| {
        let e = m.entry(key).or_insert((0.0, t));
        let dt = t.saturating_sub(e.1).min(50) as f32;
        e.1 = t;
        e.0 = if e.0 < target { (e.0 + dt / 120.0).min(target) } else { (e.0 - dt / 200.0).max(target) };
        e.0
    });
    if v != target { BUSY.set(true); }
    ease(v)
}

/// 1.0 right after a click, easing to 0 over 320 ms. No flash when Windows' animation effects are off.
pub(crate) fn press_t(key: i32) -> f32 {
    if !winrust_common::motion::enabled() {
        return 0.0;
    }
    let (k, t0) = PRESS.get();
    let t = now().saturating_sub(t0) as f32 / 320.0;
    if k != key || t >= 1.0 { return 0.0; }
    BUSY.set(true);
    (1.0 - t) * (1.0 - t)
}

/// Starts a paint pass of another child window that shares the hover / press easing (details pane).
pub(crate) fn frame_begin() { BUSY.set(false); }
/// Ends such a pass: another frame while something still eases.
pub(crate) fn frame_end(h: HWND) { unsafe { if BUSY.get() { winrust_common::frames::next(h, 4); } else { KillTimer(h, 4); } } }
/// Flashes `key` like a toolbar button click (the press easing).
pub(crate) fn press(key: i32) { PRESS.set((key, now())); }
/// Eased hover (0..1) of an element of another child window sharing this easing.
pub(crate) fn hover_amt(key: i32, on: bool) -> f32 { hv(key, on) }
/// Press flash (1..0) of such an element.
pub(crate) fn press_amt(key: i32) -> f32 { press_t(key) }

/// `font`, kept for good: for a paint that runs on every frame. Never `DeleteObject` it.
pub(crate) fn kept_font(px: i32, weight: i32, face: &'static str) -> isize {
    thread_local!(static KEPT: RefCell<HashMap<(i32, i32, &'static str), isize>> = RefCell::new(HashMap::new()));
    let height = sc(px); // the few sizes of the look, once per scale the window has been at
    KEPT.with_borrow_mut(|k| *k.entry((height, weight, face)).or_insert_with(|| font_px(height, weight, face)))
}

pub fn font(px: i32, weight: i32, face: &str) -> isize {
    font_px(sc(px), weight, face)
}

pub(super) fn font_px(height: i32, weight: i32, face: &str) -> isize {
    unsafe { CreateFontW(-height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, w(face).as_ptr()) as isize }
}
