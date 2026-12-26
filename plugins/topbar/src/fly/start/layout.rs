//! Start menu geometry, side links, recent-install tracking, and scroll math.

use super::*;
use super::catalog::group_of;
use super::favorites::{FAV_ROWS, fav_show};

pub(in crate::fly) fn list_y() -> i32 { fav_y() + fav_h() + cap_h() }
/// Where the favourites row would start: under the store banner, or in its place.
pub(in crate::fly) fn fav_y() -> i32 { start_top() + if store_on() { 62 } else { 0 } }

pub(super) fn search_visible(hide_empty: bool, empty: bool, composing: bool) -> bool {
    !hide_empty || !empty || composing
}

pub(in crate::fly) fn show_start_search() -> bool {
    search_visible(opt(Opt::NoStartSearch) != 0, QUERY.with_borrow(|s| s.is_empty()), ime::composing())
}

pub(in crate::fly) fn start_top() -> i32 { if show_start_search() { 66 } else { 14 } }

pub(in crate::fly) fn store_on() -> bool {
    if crate::mac() { i18n::style::glass_cfg().store } else { crate::opt(crate::Opt::NoStore) == 0 }
}
/// Height of Start's favourites row in the macOS style (0 when it is off, a search is typed, or nothing qualifies).
pub(in crate::fly) fn fav_h() -> i32 { if fav_on() { fav_full() } else { 0 } }
/// That height with nothing typed, whatever is typed now: Start keeps its size while a search is typed.
fn fav_full() -> i32 { if fav_show() { FAV_H + FAV_ROW * (fav_rows() - 1) } else { 0 } }

// The macOS style's Start: narrower, rows a little lower, the list led by the recent apps under a caption, and a
// column of places and tools at its right while nothing is typed.
/// Start's width in logical px.
pub(in crate::fly) fn start_w() -> i32 { if crate::start_win7() { win7::WIN7_W } else if crate::mac() { 500 } else { 560 } }
/// One row of the list.
pub(super) fn row_h() -> i32 { if crate::mac() { 36 } else { 40 } }
/// Start's height below its app list.
pub(in crate::fly) fn foot() -> i32 { if crate::mac() { 72 } else { START_FOOT } }
/// The caption over the list ("Recent", "All apps").
pub(in crate::fly) fn cap_h() -> i32 { if crate::mac() && QUERY.with_borrow(|q| q.is_empty()) { CAP_H } else { 0 } }
pub(super) const CAP_H: i32 = 26;
/// Rows of the list the macOS style is as tall as, with nothing typed.
const MAC_ROWS: i32 = 8;
pub(in crate::fly) const SIDE_W: i32 = 152; // the column of links, from its first pixel to Start's right edge
pub(in crate::fly) const LINK_H: i32 = 30;
pub(in crate::fly) const LINK_PAD: i32 = 8; // above the first link and under the last

/// The links at the right of Start, as places in `START_LINKS`: the ones switched on, as many as Start is tall for.
pub(in crate::fly) fn links() -> Vec<usize> {
    let mut v = i18n::style::start_links(i18n::style::glass_cfg().links);
    v.truncate(((start_h() - fav_y() - fav_full() - foot() - LINK_PAD) / LINK_H).max(0) as usize);
    v
}
/// Win7 Start's right-column links: the configured list, cut to the rows that clear the shut-down button at height h.
pub(in crate::fly) fn win7_links(h: i32) -> Vec<usize> {
    let mut v = i18n::style::start_links(i18n::style::glass_cfg().links);
    let n = win7::link_count(h, v.len());
    v.truncate(n);
    v
}
/// The column is there in the macOS style while nothing is typed (results take the whole width) and Start is a list.
pub(in crate::fly) fn links_on() -> bool {
    crate::mac() && i18n::style::glass_cfg().links != 0 && QUERY.with_borrow(|q| q.is_empty()) && !grid()
}
/// Where the app list ends at the right.
pub(in crate::fly) fn list_right(w: i32) -> i32 { if links_on() { w - SIDE_W - 8 } else { w - 12 } }

/// Opens a link of the column.
pub(in crate::fly) unsafe fn link_go(i: usize) {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath}};
    let Some(&(_, _, _, _, _, _, to)) = i18n::style::START_LINKS.get(i) else { return };
    match to {
        "!term" => crate::open_terminal(),
        "!run" => crate::run_box(),
        _ => match to.strip_prefix("folder:") {
            // the user's own folder, wherever it was moved to: as a path, so the file manager in use opens it
            Some(name) => {
                let id = match name { "Downloads" => FOLDERID_Downloads, "Documents" => FOLDERID_Documents, "Pictures" => FOLDERID_Pictures, "Music" => FOLDERID_Music, _ => FOLDERID_Videos };
                if let Ok(p) = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) {
                    let path = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    open(&wide(&path));
                }
            }
            None => open(&wide(to)),
        },
    }
}

/// Where the recent apps are in Start's list: `n` rows from row `at` on, the first `new` of them newly installed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::fly) struct Seg {
    pub(in crate::fly) at: usize,
    pub(in crate::fly) n: usize,
    pub(in crate::fly) new: usize,
}

/// Which apps open Start's list: the ones installed in the last two weeks and not opened yet, newest first, then the
/// last used. The new ones take at most half of `n` (rounded up), and more when too few were used to fill the rest.
/// Of the shortcuts one installer made in a run (a suite of twenty tools, each within two minutes of the one before)
/// two stand for all.
/// `apps`: (index, installed, last used, launches), times in unix seconds, 0 = unknown. Returns the indices and how
/// many of them are new.
pub(in crate::fly) fn pick_recent(apps: &[(usize, u64, u64, u32)], now: u64, n: usize) -> (Vec<usize>, usize) {
    const FRESH: u64 = 14 * 24 * 3600;
    let mut new: Vec<_> = apps.iter().filter(|a| a.1 > 0 && now.saturating_sub(a.1) < FRESH && a.2 == 0 && a.3 == 0).collect();
    new.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut last, mut same) = (u64::MAX, 0);
    new.retain(|a| {
        if last.saturating_sub(a.1) > 120 {
            same = 0;
        }
        (last, same) = (a.1, same + 1);
        same <= 2
    });
    let mut used: Vec<_> = apps.iter().filter(|a| a.2 > 0 || a.3 > 0).collect();
    used.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
    new.truncate(n.div_ceil(2).max(n.saturating_sub(used.len())));
    used.truncate(n - new.len());
    (new.iter().chain(&used).map(|a| a.0).collect(), new.len())
}

/// When each Start entry was installed, unix seconds, by its path: a shortcut by the day it was made, a store app by
/// the day its data folder was. Read by load_apps.
pub(super) static BORN: Mutex<Option<std::collections::HashMap<String, u64>>> = Mutex::new(None);

pub(super) fn born_of(path: &str) -> u64 {
    let file = if let Some(id) = path.strip_prefix(r"shell:AppsFolder\") {
        let (Some((family, _)), Some(base)) = (id.split_once('!'), std::env::var_os("LOCALAPPDATA")) else { return 0 };
        PathBuf::from(base).join("Packages").join(family)
    } else {
        return 0;
    };
    std::fs::metadata(file).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}
/// Rows of favourites: one, and more when more apps are pinned than a row holds.
fn fav_rows() -> i32 { favorites().len().div_ceil(FAV_N).clamp(1, FAV_ROWS) as i32 }
pub(in crate::fly) fn start_h() -> i32 {
    let px = match BAR_ROOM.get() { 0 => unsafe { pop_room() }, other => other }; // next to the bar of another monitor: its room
    let room = (px as f32 / SCALE.get()) as i32;
    if crate::start_win7() {
        // Win7: two columns; the layout (win7.rs) moves its controls with the real height. Never taller than the
        // room, even when it is shorter than WIN7_MIN_H (#474).
        let hi = room.min(win7::WIN7_MAX_H);
        return hi.max(win7::WIN7_MIN_H.min(hi)).max(1);
    }
    if crate::mac() {
        // as tall as its favourites and eight rows under their caption need (ten links fit beside those); the same
        // while a search is typed
        let top = 66 + (if store_on() { 62 } else { 0 }) + fav_full();
        return room.min(top + CAP_H + MAC_ROWS * row_h() + foot()).max(top + CAP_H + row_h() * 3 + foot());
    }
    room.min(640 + fav_h()).max(list_y() + 40 * 3 + START_FOOT)
}

/// App rows that fit in Start; in the grid, the tiles that fit.
pub(in crate::fly) fn start_rows() -> usize {
    if grid() {
        return GRID_COLS * ((start_h() - list_y() - foot()) / GRID_H).max(1) as usize;
    }
    rows_in(start_h(), list_y())
}

/// Start as a grid of tiles, like Windows 11's (Settings), while nothing is typed: search results stay a list.
pub(in crate::fly) fn grid() -> bool {
    crate::start_prefs::grid() && QUERY.with_borrow(|q| q.is_empty())
}

/// Apps per step of the arrow keys and the wheel: a row of tiles in the grid, one row of the list.
pub(in crate::fly) fn start_step() -> usize {
    if grid() { GRID_COLS } else { 1 }
}

/// Whether `app` is listed under the expanded Start folder `open`.
pub(in crate::fly) fn is_open_folder_child(app: &AppEntry, open: &str) -> bool {
    !app.is_group && !open.is_empty() && group_of(&app.path_str) == Some(open)
}

/// Apps under an expanded Start folder shift right by half an icon (the macOS style's list icon is 24 px).
pub(in crate::fly) const FOLDER_HALF_ICON: i32 = 12;

/// Where the `i`th row of the macOS style's Start list sits.
pub(in crate::fly) fn app_rect(w: i32, i: usize) -> RECT {
    if grid() {
        let (c, row, cw) = ((i % GRID_COLS) as i32, (i / GRID_COLS) as i32, (w - 24) / GRID_COLS as i32);
        return r(12 + c * cw, list_y() + row * GRID_H, 12 + (c + 1) * cw, list_y() + (row + 1) * GRID_H);
    }
    r(12, list_y() + row_h() * i as i32, list_right(w), list_y() + row_h() * (i as i32 + 1))
}

/// The furthest Start can scroll: whole rows of tiles in the grid.
pub(in crate::fly) fn scroll_max() -> usize {
    let st = start_step();
    filtered().len().saturating_sub(start_rows()).div_ceil(st) * st
}

pub(in crate::fly) fn rows_in(h: i32, top: i32) -> usize {
    ((h - top - foot()) / row_h()).clamp(0, ROWS as i32) as usize
}

// Search results include folders and documents. The last four bytes may start inside a UTF-8 character.
pub(in crate::fly) fn has_exe_suffix(path: &str) -> bool {
    path.as_bytes().last_chunk::<4>().is_some_and(|tail| tail.eq_ignore_ascii_case(b".exe"))
}

// Shell objects stay on the thread that created them, including on early returns.
