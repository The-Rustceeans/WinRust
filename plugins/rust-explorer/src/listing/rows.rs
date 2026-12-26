//! rust-explorer: formatting, reading, diffing, and refreshing folder rows.

use super::{auto_sizes_marker, group_by, pictures, sort_and_regroup, sort_rows};
use crate::*;

/// The list is sorted by Size and folder sizes keep arriving: sort again. Nothing to do in the thumbnail views, where
/// sizes are not listed. False = a name box is open; its row must not move, so the caller tries again later.
pub(crate) fn resort_by_size(list: HWND) -> bool {
    if ST.with_borrow(|st| st.thumbs || st.grouped_icons) { return true; }
    if unsafe { SendMessageW(list, LVM_GETEDITCONTROL, 0, 0) } != 0 { return false; }
    let n = resort(list, 3, SORT_ASC.load(Relaxed));
    if n > 0 { put(list, LVM_REDRAWITEMS, 0, n as isize - 1); }
    true
}

/// Sorts the rows with the selection and the focus kept on the same items (by name), so the chosen rows stay chosen when
/// they move. The rows of folded groups take part too (they are in `hidden`). Returns the number of rows.
fn resort(list: HWND, col: usize, asc: bool) -> usize {
    let (sel, focus) = ST.with_borrow(|st| {
        let mut sel = std::collections::HashSet::new();
        let mut i = -1isize;
        loop {
            i = put(st.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
            let Some(r) = usize::try_from(i).ok().and_then(|i| st.rows.get(i)) else { break };
            if !r.hdr { sel.insert(r.name.clone()); }
        }
        let fi = put(st.list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
        let focus = usize::try_from(fi).ok().and_then(|i| st.rows.get(i)).filter(|r| !r.hdr).map(|r| r.name.clone());
        (sel, focus)
    });
    let mut item: LVITEMW = unsafe { std::mem::zeroed() };
    item.stateMask = LVIS_SELECTED | LVIS_FOCUSED; // the old indices hold other rows now
    put(list, LVM_SETITEMSTATE, usize::MAX, &item as *const _ as isize);
    let n = ST.with_borrow_mut(|st| sort_and_regroup(st, col, asc));
    let mut focus_idx = None;
    ST.with_borrow(|st| {
        for (i, r) in st.rows.iter().enumerate() {
            let is_focus = !r.hdr && focus.as_deref() == Some(r.name.as_str());
            if is_focus { focus_idx = Some(i); }
            let state = (if !r.hdr && sel.contains(&r.name) { LVIS_SELECTED } else { 0 })
                | (if is_focus { LVIS_FOCUSED } else { 0 });
            if state == 0 { continue; }
            item.stateMask = state;
            item.state = state;
            put(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
        }
    });
    put(list, LVM_SETSELECTIONMARK, 0, focus_idx.map_or(-1, |i| i as isize));
    n
}

/// Sorts what the list shows by a column, as a click on its header asks; search results stay too.
pub(crate) fn sort_column(h: HWND, list: HWND, c: usize, asc: bool) {
    SORT_COL.store(c, Relaxed);
    SORT_ASC.store(asc, Relaxed);
    if !desk() && !ui::searching() { folders::remember_sort(h, &cur_dir()); }
    let n = resort(list, c, asc);
    unsafe { ui::measure_columns(list, true) }; // the sort arrow moved: keep the widths the user set, widen if the arrow needs it
    // a new era would also stop a search still streaming in
    if !search_live() { pictures::renumber(); }
    if ST.with_borrow(|st| st.thumbs) { unsafe { ui::thumb_spacing(list) }; } // rows moved: fit their labels again
    put(list, LVM_REDRAWITEMS, 0, n as isize - 1);
    if c == 3 && !desk() { calc_dir_folder_sizes(h, true, None); }
}

/// Explorer's "Type" column in short form: "File folder", "TXT file", "File".
pub(crate) fn type_text(name: &str, dir: bool) -> String {
    if dir { return t!("Папка с файлами", "File folder", ar: "مجلد ملفات", ja: "ファイル フォルダー", pt: "Pasta de arquivos", zh: "文件夹", es: "Carpeta de archivos", de: "Dateiordner", fr: "Dossier", tr: "Dosya klasörü", tw: "檔案資料夾", uk: "Тека з файлами").into(); }
    let file = name.rsplit('\\').next().unwrap_or(name);
    match file.rsplit_once('.') { Some((stem, e)) if !stem.is_empty() && !e.is_empty() => tf!("Файл {}", "{} file", ar: "ملف {}", ja: "{} ファイル", pt: "Arquivo {}", zh: "{} 文件", es: "Archivo {}", de: "{}-Datei", fr: "{} fichier", tr: "{} dosyası", tw: "{} 檔案", uk: "Файл {}", e.to_uppercase()), _ => t!("Файл", "File", ar: "ملف", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", uk: "Файл").into() }
}

/// Explorer shows file sizes in KB; the bigger ones read better in MB / GB / TB.
pub(crate) fn size_text(b: u64) -> String {
    match b {
        0..0x10_0000 => format!("{} KB", b.div_ceil(1024)),
        0x10_0000..0x4000_0000 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        0x4000_0000..0x100_0000_0000 => format!("{:.2} GB", b as f64 / (1u64 << 30) as f64),
        _ => format!("{:.2} TB", b as f64 / (1u64 << 40) as f64),
    }
}

pub(crate) fn date_text(ft: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    if ft == 0 { return String::new(); }
    unsafe {
        let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed());
        if FileTimeToSystemTime(&f, &mut u) == 0 || SystemTimeToTzSpecificLocalTime(ptr::null(), &u, &mut l) == 0 { return String::new(); }
        format!("{:04}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute)
    }
}

/// Rows of `dir`, folders first. Desktop mode merges the public desktop (absolute names) and hides hidden files.
/// None = `dir` itself is unreadable. The rows carry their group; headings are added by the caller.
pub(crate) fn rows_of(dir: &PathBuf) -> Option<Vec<Row>> { rows_sorted(dir, (SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed))) }

/// The same in the order `(col, asc)`; for a plain folder also away from the UI thread.
pub(super) fn rows_sorted(dir: &PathBuf, order: (usize, bool)) -> Option<Vec<Row>> {
    rows_sorted_res(dir, order).ok()
}

/// Like `rows_sorted`, keeping the OS error code when reading the target folder itself fails.
pub(super) fn rows_sorted_res(dir: &PathBuf, order: (usize, bool)) -> Result<Vec<Row>, Option<i32>> {
    read_sorted(dir, order, false)
}

/// Refresh a real directory only. A failed network enumeration may stop partway through the listing.
pub(super) fn rows_sorted_complete(dir: &PathBuf, order: (usize, bool)) -> Option<Vec<Row>> {
    read_sorted(dir, order, true).ok()
}

/// Pure desktop row builder: prepends the Recycle Bin row only when `show_bin` is true,
/// keeps regular desktop files/folders untouched, and drops names owned by a desktop fence.
pub(super) fn build_desktop_rows(show_bin: bool, entries: Vec<Row>, fenced: &std::collections::HashSet<String>) -> Vec<Row> {
    let mut rows = Vec::with_capacity(entries.len() + usize::from(show_bin));
    if show_bin {
        rows.push(Row { display_date: None, name: BIN.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 });
    }
    rows.extend(entries);
    rows.retain(|r| !fenced.contains(&r.name) && !Path::new(&r.name).file_name().is_some_and(|n| fenced.contains(&*n.to_string_lossy())));
    rows
}

fn read_sorted(dir: &PathBuf, (col, asc): (usize, bool), complete: bool) -> Result<Vec<Row>, Option<i32>> {
    if this_pc(dir) { return Ok(ui::drive_rows()); }
    if let Some(server) = unc_server(dir) { // bare \\server: its shares, like Explorer's network computer
        let mut rows: Vec<Row> = shares_of_cached(&server).ok_or(None)?.into_iter().map(|name| Row { display_date: None, name, dir: true, size: SIZE_UNKNOWN, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        sort_rows(&mut rows, col, asc, None);
        return Ok(rows);
    }
    let by = group_by(dir);
    if sh::is_portable(dir) {
        let mut rows: Vec<Row> = sh::portable_rows(dir).ok_or(None)?.into_iter().map(|(name, folder)| Row { display_date: None, name, dir: folder, size: if folder { SIZE_UNKNOWN } else { 0 }, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        sort_rows(&mut rows, col, asc, None);
        return Ok(rows);
    }
    if !desk() && !complete {
        if let Some((arc, inner)) = zipx::split_zip(dir) { // inside a .zip: its entries are the rows
            let mut rows: Vec<Row> = zipx::list_dir(&arc, &inner).map_err(|_| None)?.into_iter().map(|i| Row { display_date: None, name: i.name, dir: i.dir, size: if i.dir { SIZE_UNKNOWN } else { i.size }, time: zipx::dos_to_filetime(i.time), icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
            sort_rows(&mut rows, col, asc, by);
            return Ok(rows);
        }
    }
    let mut dirs = vec![dir.clone()];
    if desk() { dirs.extend(sh::desktop_dirs().into_iter().skip(1)); }
    let mut rows = Vec::new();
    for (n, d) in dirs.iter().enumerate() {
        let rd = match exact::read_dir(d) {
            Ok(rd) => rd,
            Err(e) if n == 0 => return Err(e.raw_os_error()),
            Err(_) => continue,
        };
        for entry in rd {
            let e = match entry {
                Ok(e) => e,
                Err(e) if complete => return Err(e.raw_os_error()),
                Err(_) => continue,
            };
            let m = e.metadata().ok();
            // a link's own marks count, not its target's: "Documents and Settings" is hidden, Users is not
            let shown = !desk() && SHOW_HIDDEN.load(Relaxed);
            if m.as_ref().is_some_and(|m| concealed(m.file_attributes(), shown, SHOW_SYSTEM.load(Relaxed))) { continue; }
            let m = if m.as_ref().is_none_or(|m| m.is_symlink() || (m.file_attributes() & 0x400 != 0)) {
                fs::metadata(e.path()).ok().or(m)
            } else {
                m
            };
            let name = if n == 0 { exact::show_name(&e.file_name()) } else { exact::show_name(e.path().as_os_str()) };
            rows.push(row(name, m.as_ref()));
        }
    }
    // the desktop shows the Recycle Bin according to Windows' Desktop Icon Settings & Group Policy (#3287);
    // a fence hides the names it holds (public-desktop rows carry their full path)
    if desk() { rows = build_desktop_rows(!bin_hidden(), rows, &fences::fenced_names()); }
    if !desk() { folder_dates::apply(dir, &mut rows); }
    if !desk() { fill_known_sizes(dir, &mut rows); } // sizes found earlier this session: a tab opened again shows them at once
    sort_rows(&mut rows, col, asc, by);
    Ok(rows)
}

/// Loads `dir` into the file list and the active tab. Unreadable dir (access denied, gone) leaves the view unchanged.
/// Never call with ST borrowed: the list sends GETDISPINFO back into the window proc.
pub(crate) fn changed_at(dir: &Path) -> Option<std::time::SystemTime> {
    if unc_server(dir).is_some() { return None; } // bare \\server: not a file-system folder, do not wait on the network
    exact::metadata(dir).and_then(|m| m.modified()).ok()
}

fn row_eq(a: &Row, b: &Row) -> bool {
    a.name == b.name && a.dir == b.dir && a.size == b.size && a.time == b.time && a.display_date == b.display_date && a.grp == b.grp
}

#[cfg(test)]
pub(super) fn rows_differ(shown: &[&Row], fresh: &[Row]) -> bool {
    shown.len() != fresh.len() || shown.iter().zip(fresh).any(|(a, b)| !row_eq(a, b))
}

pub(super) fn rows_changed_from(dir: &PathBuf, fresh: &[Row]) -> bool {
    ST.with_borrow(|st| {
        if st.dir != *dir { return true; }
        let mut i = 0;
        for r in &st.rows {
            if r.hdr {
                if let Some(bucket) = usize::try_from(r.grp).ok().and_then(|g| st.hidden.get(g)) {
                    for h in bucket {
                        if fresh.get(i).is_none_or(|b| !row_eq(h, b)) { return true; }
                        i += 1;
                    }
                }
            } else {
                if fresh.get(i).is_none_or(|b| !row_eq(r, b)) { return true; }
                i += 1;
            }
        }
        i != fresh.len()
    })
}

/// Row `(name, time)` entries of the folders in `rows` whose full paths appear in `paths`.
pub(crate) fn folder_names_for(dir: &Path, rows: &[Row], paths: &[PathBuf]) -> Vec<(String, u64)> {
    if paths.is_empty() { return Vec::new(); }
    let wanted: std::collections::HashSet<_> = paths.iter().map(PathBuf::as_path).collect();
    rows.iter()
        .filter(|r| r.dir && !r.hdr && wanted.contains(crate::exact::row_path(dir, &r.name).as_path()))
        .map(|r| (r.name.clone(), r.time))
        .collect()
}

/// Starts folder-size walks for the current listing (`unknown_only`: skip folders with a known size).
pub(crate) fn calc_dir_folder_sizes(h: HWND, unknown_only: bool, max_dirs: Option<usize>) {
    let (dir, items) = ST.with_borrow(|st| {
        let items: Vec<(String, u64)> = st.rows.iter().chain(st.hidden.iter().flatten())
            .filter(|r| r.dir && !r.hdr && (!unknown_only || r.size == SIZE_UNKNOWN))
            .map(|r| (r.name.clone(), r.time))
            .collect();
        (st.dir.clone(), items)
    });
    if !items.is_empty() { folder_sizes(h, dir, items, max_dirs); }
}

pub(crate) fn maybe_auto_calc_folder_sizes(h: HWND, dir: &Path) {
    let thumbs = ST.with_borrow(|st| st.thumbs);
    let minimized = unsafe { IsIconic(h) != 0 };
    if should_auto_calc_folder_sizes(
        auto_sizes_marker().exists(),
        thumbs,
        minimized,
        ui::searching(),
        can_calc_folder_sizes(dir),
        is_drive_root(dir),
    ) {
        calc_dir_folder_sizes(h, true, Some(AUTO_SIZE_MAX_DIRS));
    }
}

/// True when the desktop listing differs from what is on screen. Folder notifications that change no visible item (for
/// example synced temporary files under Parallels Desktop) must not redraw the desktop in a loop (#1064).
pub(crate) fn desk_rows_changed() -> bool {
    let dir = cur_dir();
    let Some(fresh) = rows_of(&dir) else { return true };
    rows_changed_from(&dir, &fresh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn sample_row(name: &str, dir: bool) -> Row {
        Row { display_date: None, name: name.into(), dir, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }
    }

    #[test]
    fn build_desktop_rows_omits_recycle_bin_when_hidden_without_affecting_other_items() {
        let entries = vec![sample_row("Work", true), sample_row("notes.txt", false), sample_row("fenced.lnk", false)];
        let fenced = HashSet::from(["fenced.lnk".to_string()]);
        let rows = build_desktop_rows(false, entries, &fenced);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Work", "notes.txt"]);
        assert!(rows.iter().all(|r| r.name != BIN));
    }

    #[test]
    fn build_desktop_rows_includes_recycle_bin_when_shown_and_keeps_regular_entries() {
        let entries = vec![sample_row("Work", true), sample_row("notes.txt", false), sample_row(r"C:\Users\Public\Desktop\fenced.lnk", false)];
        let fenced = HashSet::from(["fenced.lnk".to_string()]);
        let rows = build_desktop_rows(true, entries, &fenced);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec![BIN, "Work", "notes.txt"]);
        assert!(!rows[0].dir && !rows[0].hdr);
    }
}
