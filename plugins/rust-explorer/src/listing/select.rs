//! rust-explorer: list view mode setup, columns, and selection helpers.

use crate::*;

pub(crate) fn list_view(list: HWND, drives: bool) {
    unsafe { ui::margin_dirty(list) };
    let icons = if viewmode::small() && !drives { LV_VIEW_SMALLICON } else { LV_VIEW_ICON };
    if ST.with_borrow(|st| st.grouped_icons) {
        if put(list, LVM_GETVIEW, 0, 0) != icons as isize { put(list, LVM_SETVIEW, icons as usize, 0); }
        small_columns(list);
        unsafe { ui::thumb_spacing(list); }
        return;
    }
    ui::drive_columns(list, drives);
    let thumbs = ST.with_borrow(|st| st.thumbs);
    if !(thumbs && drives) { unsafe { ui::drive_tiles::leave(list) }; }
    let mode = if thumbs { icons } else { LV_VIEW_DETAILS };
    if put(list, LVM_GETVIEW, 0, 0) != mode as isize {
        ui::row_height(list, !thumbs);
        put(list, LVM_SETVIEW, mode as usize, 0);
    }
    if thumbs { small_columns(list); }
    if thumbs { unsafe { ui::thumb_spacing(list) }; } // labels and cell height follow this folder's names
}

/// "Small icons" stand in columns as wide as Explorer's. The list view goes back to its own guess, which cuts every name after a
/// few letters, when it gets a new size or row count: `list_sub` calls this again before it paints.
pub(crate) fn small_columns(list: HWND) {
    thread_local!(static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    let wide = ui::sc(232) as isize;
    if put(list, LVM_GETVIEW, 0, 0) != LV_VIEW_SMALLICON as isize || put(list, LVM_GETITEMSPACING, 1, 0) & 0xFFFF == wide || BUSY.replace(true) { return; }
    put(list, LVM_SETCOLUMNWIDTH, usize::MAX, wide); // -1: the columns of this view
    // only a fresh count makes the virtual list place its rows by the new width: it drew a few of them, some astray
    if list == ST.with_borrow(|st| st.main_list) { put(list, LVM_SETITEMCOUNT, put(list, LVM_GETITEMCOUNT, 0, 0) as usize, 0); }
    unsafe { InvalidateRect(list, ptr::null(), 0) };
    BUSY.set(false);
}

/// (list, current dir, full paths of the selected rows)
pub(crate) fn selected() -> (HWND, PathBuf, Vec<PathBuf>) {
    ST.with_borrow(|st| {
        // Drive roots are destinations, not ordinary rows you can cut, rename or delete.
        if this_pc(&st.dir) && !ui::searching() { return (st.list, st.dir.clone(), Vec::new()); }
        let (mut sel, mut i) = (vec![], -1isize);
        loop {
            i = put(st.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
            let Some(r) = usize::try_from(i).ok().and_then(|i| st.rows.get(i)) else { break };
            if !r.hdr && !is_special_row(&r.name) { sel.push(crate::exact::row_path(&st.dir, &r.name)); } // namespace rows and the home folder are not files to delete, copy or drag
        }
        (st.list, st.dir.clone(), sel)
    })
}

/// The paths of the selected rows, drives of This PC too.
pub(crate) fn chosen() -> Vec<PathBuf> {
    if !showing_drives() { return selected().2; }
    let list = ST.with_borrow(|st| st.list);
    let next = |i: isize| Some(put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize)).filter(|&i| i >= 0);
    std::iter::successors(next(-1), |&i| next(i)).filter_map(drive_at).collect()
}

/// The first selected row a new name can be typed in: with everything selected in a grouped folder, a heading comes first.
pub(crate) fn rename_row(list: HWND) -> Option<usize> {
    let mut i = -1isize;
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        let row = usize::try_from(i).ok()?;
        if !ST.with_borrow(|st| st.rows.get(row).is_some_and(|r| r.hdr)) { return Some(row); }
    }
}

/// Preserve display order, including the first selected row that F5 scrolls into view.
pub(super) fn selection_indices(dir: &Path, rows: &[Row], paths: &[PathBuf]) -> Vec<usize> {
    if paths.is_empty() { return Vec::new(); }
    let wanted: std::collections::HashSet<_> = paths.iter().map(PathBuf::as_path).collect();
    rows.iter().enumerate().filter(|(_, r)| !r.hdr && wanted.contains(crate::exact::row_path(dir, &r.name).as_path())).map(|(i, _)| i).collect()
}

/// Selects the rows whose full paths are in `paths` (as after a reload that cleared the selection) and scrolls the first
/// into view: F5 keeps a renamed file selected on screen.
pub(crate) unsafe fn select_paths(paths: &[PathBuf]) {
    unsafe { apply_selection(paths, false); }
}

/// Tab restoration is exact even if no selected path survives; ordinary refresh keeps its fallback.
pub(crate) unsafe fn apply_selection(paths: &[PathBuf], clear_on_miss: bool) {
    let (list, first) = unsafe { set_selection(paths, clear_on_miss) };
    if let Some(first) = first { put(list, LVM_ENSUREVISIBLE, first, 0); }
}

/// The selection alone, without scrolling to it: (list, first selected row).
pub(crate) unsafe fn set_selection(paths: &[PathBuf], clear_on_miss: bool) -> (HWND, Option<usize>) {
    let (list, hits) = ST.with_borrow(|st| (st.list, selection_indices(&st.dir, &st.rows, paths)));
    if hits.is_empty() && !clear_on_miss { return (list, None); }
    unsafe {
        let mut none: LVITEMW = std::mem::zeroed();
        none.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        put(list, LVM_SETITEMSTATE, usize::MAX, &none as *const _ as isize);
        for (n, &i) in hits.iter().enumerate() {
            let mut it: LVITEMW = std::mem::zeroed();
            it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
            it.state = LVIS_SELECTED | if n == 0 { LVIS_FOCUSED } else { 0 };
            put(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
        }
        put(list, LVM_SETSELECTIONMARK, 0, hits.first().map_or(-1, |&i| i as isize));
    }
    (list, hits.first().copied())
}

#[test]
fn restoring_selection_uses_row_order_and_ignores_headers_and_missing_paths() {
    let dir = Path::new(r"C:\folder");
    let row = |name: &str, hdr| Row { display_date: None, name: name.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr, grp: 0 };
    let rows = [row("a", true), row("b", false), row("a", false), row("c", false)];
    let paths = ["a", "gone", "a", "b"].map(|name| dir.join(name));
    assert_eq!(selection_indices(dir, &rows, &paths), vec![1, 2]);
    assert!(selection_indices(dir, &rows, &[]).is_empty());
    assert!(selection_indices(Path::new(r"C:\other"), &rows, &paths).is_empty());
}

/// A refresh leaves the chosen files chosen, whatever came before them; so it does for the drives of This PC.
#[test]
fn a_refresh_keeps_the_selection() {
    use windows_sys::Win32::UI::Controls::{ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx};
    let d = env::temp_dir().join(format!("rx-kept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    for n in ["b", "c", "d"] { fs::write(d.join(n), n).unwrap(); }
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
        let host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 300, 220, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null());
        let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | LVS_REPORT | LVS_OWNERDATA, 0, 0, 280, 200, host, ptr::null_mut(), ptr::null_mut(), ptr::null());
        ST.with_borrow_mut(|st| { (st.list, st.main_list, st.dir) = (list, list, d.clone()); st.tabs.push(Tab::new(d.clone())); });
        load(host, d.clone());
        let two = vec![d.join("b"), d.join("d")];
        select_paths(&two);
        fs::write(d.join("a"), "a").unwrap(); // the rows move down
        let keep = chosen();
        load(host, d.clone());
        assert!(chosen().is_empty(), "their numbers are other files now");
        select_paths(&keep);
        assert_eq!((keep, chosen()), (two.clone(), two));

        let drive = |n: &str| Row { display_date: None, name: n.into(), dir: true, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 };
        ST.with_borrow_mut(|st| { st.dir = THIS_PC.into(); st.rows = vec![drive(r"C:\"), drive(r"D:\")]; });
        put(list, LVM_SETITEMCOUNT, 2, 0);
        select_paths(&[r"D:\".into()]);
        assert_eq!(chosen(), [PathBuf::from(r"D:\")]);
        assert!(selected().2.is_empty(), "a drive is no file to cut or delete");
        DestroyWindow(host);
        ST.with_borrow_mut(|st| { st.rows.clear(); st.tabs.clear(); (st.list, st.main_list) = (ptr::null_mut(), ptr::null_mut()); });
    }
    let _ = fs::remove_dir_all(&d);
}
