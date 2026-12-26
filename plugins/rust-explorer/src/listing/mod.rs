//! rust-explorer: reading a folder into rows, sorting and grouping them.
//! (split out of main.rs; shares its items through `super::*`).
pub(super) use icon_groups::fill_icon_groups;
#[cfg(test)]
pub(super) use rows::rows_of;

mod folder_path;
mod group;
mod icon_groups;
mod load;
mod locked;
pub(super) mod pictures;
mod poll;
mod reader;
mod refresh;
mod rows;
mod select;
pub(crate) mod size_watch;

use super::*;
pub(super) use group::{
    bucket, bucket_refresh, group_titles, insert_headers, number_types, sort_and_regroup, toggle_collapse,
    toggle_icon_group,
};
#[cfg(test)]
pub(super) use group::{bucket_of_day, BCTX, BucketCtx};
pub(super) use icon_groups::{icon_group_label, sync_group_state};
pub(super) use load::{load, relist};
pub(super) use reader::{Answer, answered, go, go_tab, front, go_then, loading, on_worker, start, reload, reload_kept, reload_then, reopen};
pub(super) use refresh::refresh_if_changed;
pub(super) use rows::{
    calc_dir_folder_sizes, changed_at, date_text, desk_rows_changed, folder_names_for,
    maybe_auto_calc_folder_sizes, resort_by_size, size_text, sort_column,
    type_text,
};
pub(super) use select::{apply_selection, list_view, select_paths, selected, set_selection};
pub(crate) use select::{chosen, rename_row, small_columns};
pub(super) use winrust_common::files::name_key;

/// Sorts by a key made once per item; equal ones keep their order, both ways.
pub(super) fn sort_by<T, K: Ord>(v: &mut [T], asc: bool, key: impl Fn(&T) -> K) {
    if asc { v.sort_by_cached_key(key) } else { v.sort_by_cached_key(|x| std::cmp::Reverse(key(x))) }
}

/// Key of the Type column, as Explorer orders it: the localized type name ("Папка с файлами", "Файл TXT"), then
/// the extension (case-blind, so .txt and .TXT are one type), then the name in Windows' logical order.
pub(super) fn type_key(name: &str, dir: bool) -> (String, String, Vec<u8>) {
    let file = name.rsplit('\\').next().unwrap_or(name);
    let ext = match file.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() && !e.is_empty() => e.to_uppercase(),
        _ => String::new(),
    };
    (type_text(name, dir), ext, name_key(file))
}

/// Column of `sort_rows` for the desktop "Sort icons by" menu item: 8 name, 9 date, 10 size, 12 type.
/// 11 ("Arrange icons") has none: it keeps the order the icons have now.
pub(super) fn desk_sort_col(id: i32) -> Option<usize> {
    match id {
        8 => Some(0),
        9 => Some(1),
        10 => Some(3),
        12 => Some(2),
        _ => None,
    }
}

/// Folders first (unless "Folders first" is off in the folder's menu, #162); inside each group by the column (0 name, 1 modified, 2 type, 3 size), ties by name.
/// With `by` the rows are then ordered by date bucket or by type, so each heading is followed by its files.
pub(crate) fn sort_rows(rows: &mut [Row], col: usize, asc: bool, by: Option<Group>) {
    fn key(r: &Row) -> &str { r.name.rsplit('\\').next().unwrap_or("") }
    let mixed = !desk() && (mixed_marker().exists() || (col == 3 && winrust_common::reg::get_dword(r"HKCU\Software\WinRust\Enhancements", "MixedBySize").unwrap_or(0) != 0));
    // by name first: each later sort keeps the order of the rows that are equal for it
    if col != 2 { sort_by(rows, asc || (1..=3).contains(&col), |r| name_key(key(r))); } // the type key has the name in it
    match col {
        1 => sort_by(rows, asc, |r| r.shown_time()),
        2 => sort_by(rows, asc, |r| type_key(&r.name, r.dir)),
        3 => sort_by(rows, asc, |r| if r.size == SIZE_UNKNOWN { 0 } else { r.size }),
        _ => {}
    }
    if !mixed { rows.sort_by_key(|r| !r.dir); }

    // the groups are contiguous (the stable sort keeps the order above inside each one)
    match by {
        Some(Group::Date) => {
            bucket_refresh();
            rows.sort_by(|a, b| bucket(a.shown_time()).cmp(&bucket(b.shown_time())));
            for r in rows { r.grp = bucket(r.shown_time()); }
        }
        Some(Group::Type) => {
            rows.sort_by_cached_key(|r| (!mixed && !r.dir, type_text(&r.name, r.dir)));
            number_types(rows);
        }
        None => for r in rows { r.grp = -1; }
    }
}

/// The file is there = the option is on.
pub(super) fn flip_marker(k: &Path) {
    if k.exists() { let _ = fs::remove_file(k); } else { if let Some(d) = k.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(k, "1"); }
}

/// One window, every folder a tab of it (#313).
pub(super) fn single_marker() -> PathBuf { mixed_marker().with_file_name("single-window") }

pub(super) fn auto_sizes_marker() -> PathBuf { mixed_marker().with_file_name("auto-folder-sizes") }

pub(super) fn mixed_marker() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("rust-explorer").join("folders-mixed") }

/// "Open .zip files with the default app" (the folder menu switch, #1788): the marker is absent by default, so a .zip opens like a folder.
pub(super) fn zip_default_marker() -> PathBuf { mixed_marker().with_file_name("zip-default-app") }

pub(super) fn zip_default_app() -> bool { zip_default_marker().exists() }

/// "Show the full Windows menu on right-click" (#1425): the marker is absent by default, so the short menu comes first.
pub(super) fn full_menu_marker() -> PathBuf { mixed_marker().with_file_name("full-menu") }

pub(super) fn group_marker() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"rust-explorer\group-by-date") }

/// The user turned date grouping off in Downloads (the menu switch there): without this Downloads is grouped like Explorer's.
pub(super) fn group_off_marker() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"rust-explorer\group-by-date-off") }

/// Present: the folders are grouped by type (#1349); Downloads has a marker of its own, as for the date.
pub(super) fn group_type_marker(downloads: bool) -> PathBuf { group_marker().with_file_name(if downloads { "group-by-type-downloads" } else { "group-by-type" }) }

/// What the rows of a folder window are gathered by: one of these or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group { Date, Type }

/// The grouping the markers stand for. `date`: the date marker is there ("off" in Downloads, "on" elsewhere).
pub(super) fn group_of_markers(downloads: bool, date: bool, by_type: bool) -> Option<Group> {
    if by_type { Some(Group::Type) } else if downloads != date { Some(Group::Date) } else { None }
}

/// The other way round: which of the two markers (date, type) have to exist for `by`.
pub(super) fn markers_of_group(downloads: bool, by: Option<Group>) -> (bool, bool) {
    (downloads != (by == Some(Group::Date)), by == Some(Group::Type))
}

pub(super) fn downloads_dir() -> Option<PathBuf> {
    thread_local!(static DIR: std::cell::OnceCell<Option<PathBuf>> = const { std::cell::OnceCell::new() });
    DIR.with(|d| d.get_or_init(|| sh::known_dir(&windows::Win32::UI::Shell::FOLDERID_Downloads)).clone())
}

pub(super) fn same_path(a: &str, b: &str) -> bool { a.trim_end_matches(['\\', '/']).to_lowercase() == b.trim_end_matches(['\\', '/']).to_lowercase() }

/// The headings the rows of `dir` are shown under: Windows groups the Downloads folder by date out of the box,
/// and the folder menu can switch grouping on everywhere (or off in Downloads).
pub(super) fn group_by(dir: &Path) -> Option<Group> {
    if cfg!(test) || desk() || this_pc(dir) || ui::searching() { return None; }
    if sh::is_portable(&dir.to_path_buf()) { return None; }
    let downloads = is_downloads(dir);
    group_of_markers(downloads, if downloads { group_off_marker() } else { group_marker() }.exists(), group_type_marker(downloads).exists())
}

pub(super) fn is_downloads(dir: &Path) -> bool {
    downloads_dir().is_some_and(|d| same_path(&dir.to_string_lossy(), &d.to_string_lossy()))
}

/// The "Group by date" and "Group by type" switches of the folder menu: picks `by`, or no grouping when it is on already.
/// Downloads (by date by default) and all other folders are switched apart.
pub(super) fn flip_group(dir: &Path, by: Group) {
    let downloads = is_downloads(dir);
    let (date, by_type) = markers_of_group(downloads, (group_by(dir) != Some(by)).then_some(by));
    for (marker, want) in [(if downloads { group_off_marker() } else { group_marker() }, date), (group_type_marker(downloads), by_type)] {
        if want {
            if let Some(d) = marker.parent() { let _ = fs::create_dir_all(d); }
            let _ = fs::write(marker, "1");
        } else {
            let _ = fs::remove_file(marker);
        }
    }
}
