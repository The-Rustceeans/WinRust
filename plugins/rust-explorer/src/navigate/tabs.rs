use crate::*;
use super::{closed, cur_dir, put, tab_text};
#[cfg(test)]
use super::{col, w};

pub(super) fn active_list() -> Option<HWND> {
    if desk() || ui::searching() { return None; }
    let list = ST.with_borrow(|st| st.list);
    (!list.is_null()).then_some(list)
}

pub(super) fn tab_scroll() -> Option<TabScroll> {
    let list = active_list()?;
    match put(list, LVM_GETVIEW, 0, 0) as u32 {
        LV_VIEW_DETAILS => Some(TabScroll::DetailsTop(put(list, LVM_GETTOPINDEX, 0, 0) as i32)),
        LV_VIEW_ICON => {
            let mut origin = POINT { x: 0, y: 0 };
            (put(list, LVM_GETORIGIN, 0, &mut origin as *mut _ as isize) != 0).then_some(TabScroll::IconY(origin.y))
        }
        _ => None,
    }
}

pub(super) fn save_tab_view() -> Option<TabScroll> {
    if listing::loading() { return None; } // its rows are not there yet: what was saved before stays
    let scroll = tab_scroll();
    // A phone's display names are not stable item identities; search results can span folders.
    let paths = (!desk() && !ui::searching() && cur_dir().is_absolute() && !in_zip()).then(|| selected().2);
    ST.with_borrow_mut(|st| if let Some(tab) = st.tabs.get_mut(st.active) {
        tab.selected = paths;
        if scroll.is_some() { tab.scroll = scroll; }
    });
    scroll
}

pub(super) fn restore_details_top(list: HWND, target: i32) {
    let count = put(list, LVM_GETITEMCOUNT, 0, 0) as i32;
    if count <= 0 { return; }
    let current = put(list, LVM_GETTOPINDEX, 0, 0) as i32;
    let target = target.clamp(0, count - 1);
    if current == target { return; }
    // Make row zero visible first so Ensuring the last row of the target page
    // moves by the same amount in either direction.
    let per_page = (put(list, LVM_GETCOUNTPERPAGE, 0, 0) as i32).max(1);
    put(list, LVM_ENSUREVISIBLE, 0, 0);
    let last = target.saturating_add(per_page - 1).min(count - 1);
    put(list, LVM_ENSUREVISIBLE, last as usize, 0);
}

fn restore_icon_y(list: HWND, target_y: i32) {
    let mut now = POINT { x: 0, y: 0 };
    if put(list, LVM_GETORIGIN, 0, &mut now as *mut _ as isize) == 0 { return; }
    // Under ComCtl32 v6 (rust-explorer's manifest), LVM_GETORIGIN grows positively as the view scrolls down.
    let dy = target_y.saturating_sub(now.y);
    if dy != 0 { put(list, LVM_SCROLL, 0, dy as isize); }
}

pub(super) fn restore_tab_scroll(list: HWND, scroll: TabScroll) {
    let view = put(list, LVM_GETVIEW, 0, 0) as u32;
    match (view, scroll) {
        (LV_VIEW_DETAILS, TabScroll::DetailsTop(top)) => restore_details_top(list, top),
        (LV_VIEW_ICON, TabScroll::IconY(y)) => restore_icon_y(list, y),
        _ => {}
    }
}

pub(super) fn restore_tab_view(i: usize) {
    let (scroll, paths) = ST.with_borrow_mut(|st| {
        let tab = &mut st.tabs[i];
        (tab.scroll, tab.selected.take())
    });
    if let Some(paths) = paths { unsafe { apply_selection(&paths, true); } }
    if let (Some(list), Some(scroll)) = (active_list(), scroll) {
        restore_tab_scroll(list, scroll);
    }
}

/// Opens a new tab on the current folder.
pub(crate) fn tab_new() {
    wm::NETWORK_NAV.bump();
    let scroll = save_tab_view();
    let tab = ST.with_borrow_mut(|st| {
        st.tabs.push(Tab { dir: st.dir.clone(), scroll, selected: None });
        st.active = st.tabs.len() - 1;
        st.tab
    });
    tab_text(tab, 0, "", true);
}

/// Opens `dir` in a new tab, staying on the current one (middle click on a folder row).
pub(crate) fn tab_open(dir: PathBuf) {
    let tab = ST.with_borrow_mut(|st| { st.tabs.push(Tab::new(dir)); st.tab });
    tab_text(tab, 0, "", true); // insert: the bar repaints with the new tab, the listing stays
}

/// Where a dragged tab lands: `slot` is the gap (0..=len) between the tabs before the move.
pub(crate) fn tab_drop_index(from: usize, slot: usize) -> usize {
    if slot > from { slot - 1 } else { slot }
}

/// The active tab's index after tab `from` moves to index `to`.
pub(crate) fn moved_active(active: usize, from: usize, to: usize) -> usize {
    if active == from { to }
    else if from < active && active <= to { active - 1 }
    else if to <= active && active < from { active + 1 }
    else { active }
}

/// Moves tab `from` to index `to` (a drag on the tab bar): the active tab stays active, the listing is unchanged.
pub(crate) fn tab_move(from: usize, to: usize) {
    let tab = ST.with_borrow_mut(|st| {
        if from >= st.tabs.len() || to >= st.tabs.len() || from == to { return None; }
        let moved = st.tabs.remove(from);
        st.tabs.insert(to, moved);
        st.active = moved_active(st.active, from, to);
        Some(st.tab)
    });
    if let Some(tab) = tab { tab_text(tab, 0, "", false); }
}

/// The payload of a tab moved to another explorer window: `slot\0folder`.
pub(crate) fn parse_tab_move(s: &str) -> Option<(usize, PathBuf)> {
    let (slot, dir) = s.split_once('\0')?;
    if dir.is_empty() { return None; }
    Some((slot.parse().ok()?, PathBuf::from(dir)))
}

/// Inserts `dir` as a tab at `at` and, when `activate` is set, opens it in that tab.
pub(crate) fn tab_insert(h: HWND, at: usize, dir: PathBuf, activate: bool) {
    let (tab, at) = ST.with_borrow_mut(|st| {
        let at = at.min(st.tabs.len());
        let before = st.active;
        st.tabs.insert(at, Tab::new(dir));
        st.active = if at <= before { before + 1 } else { before };
        (st.tab, at)
    });
    tab_text(tab, 0, "", true);
    if activate { tab_select(h, at); }
}

/// Removes tab `i` after it was dropped on another explorer window: the listing shows the next tab, or the window
/// closes when it was the last one.
pub(crate) fn tab_give(h: HWND, i: usize) {
    let (count, active) = ST.with_borrow(|st| (st.tabs.len(), st.active));
    if i >= count { return; }
    if count == 1 {
        unsafe { SendMessageW(h, WM_CLOSE, 0, 0) };
        return;
    }
    let (tab, was_active) = ST.with_borrow_mut(|st| {
        st.tabs.remove(i);
        st.active = if i < active { active - 1 } else { active.min(st.tabs.len() - 1) };
        (st.tab, i == active)
    });
    if was_active {
        closed::show_active(h);
    } else {
        tab_text(tab, 0, "", false);
    }
}

/// Opens `dir` in a window of its own, the way the explorer was started.
fn new_window(dir: &Path) -> std::io::Result<()> {
    let exe = env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--new-window");
    if !dir.as_os_str().is_empty() { cmd.arg(dir); }
    cmd.spawn().map(|_| ())
}

/// Takes tab `i` out of the tab bar into a new explorer window (a drag below or outside the tab bar).
pub(crate) fn tab_detach(h: HWND, i: usize) {
    let dir = ST.with_borrow(|st| (st.tabs.len() > 1).then(|| st.tabs.get(i).map(|t| t.dir.clone())).flatten());
    let Some(dir) = dir else { return };
    if let Err(e) = new_window(&dir) {
        warn(h, &tf!("Не удалось открыть новое окно: {}", "Couldn't open a new window: {}", ar: "تعذر فتح نافذة جديدة: {}", ja: "新しいウィンドウを開けませんでした: {}", pt: "Não foi possível abrir uma nova janela: {}", zh: "无法打开新窗口：{}", es: "No se pudo abrir una ventana nueva: {}", de: "Neues Fenster konnte nicht geöffnet werden: {}", fr: "Impossible d’ouvrir une nouvelle fenêtre : {}", tr: "Yeni pencere açılamadı: {}", tw: "無法開啟新視窗：{}", ko: "새 창을 열 수 없습니다: {}", uk: "Не вдалося відкрити нове вікно: {}", it: "Impossibile aprire una nuova finestra: {}", e));
        return;
    }
    let (tab, was_active) = ST.with_borrow_mut(|st| {
        st.tabs.remove(i);
        let before = st.active;
        st.active = if i < before { before - 1 } else { before.min(st.tabs.len() - 1) };
        (st.tab, i == before)
    });
    if was_active {
        closed::show_active(h);
    } else {
        tab_text(tab, 0, "", false);
    }
}

pub(crate) fn tab_select(h: HWND, i: usize) {
    if ST.with_borrow(|st| st.active) != i { listing::go_tab(h, i, || ()); }
}

/// Puts tab `i` in front; `show` lists its folder. False: it could not, and the tab that was in front stays there.
pub(crate) fn tab_show(i: usize, show: impl FnOnce() -> bool) -> bool {
    save_tab_view();
    let before = ST.with_borrow_mut(|st| std::mem::replace(&mut st.active, i));
    if show() { restore_tab_view(i); return true; }
    ST.with_borrow_mut(|st| st.active = before);
    false
}

pub(crate) fn tab_close(h: HWND) {
    let (count, active) = ST.with_borrow(|st| (st.tabs.len(), st.active));
    if count == 1 { unsafe { SendMessageW(h, WM_CLOSE, 0, 0) }; } else { tab_close_at(h, active); }
}

/// Closes tab `i` (the last one stays). The listing changes only when the active tab was the one closed.
pub(crate) fn tab_close_at(h: HWND, i: usize) {
    save_tab_view(); // Ctrl+Shift+T brings the tab back as it was left
    let (tab, was_active) = ST.with_borrow_mut(|st| {
        if st.tabs.len() < 2 || i >= st.tabs.len() { return (st.tab, None); }
        closed::remember(i, st.tabs.remove(i));
        let before = st.active;
        st.active = if i < before { before - 1 } else { before.min(st.tabs.len() - 1) };
        (st.tab, Some(i == before))
    });
    match was_active {
        Some(true) => closed::show_active(h),
        Some(false) => tab_text(tab, 0, "", false),
        None => {}
    }
}

#[cfg(test)]
mod tab_drag_tests {
    use super::{moved_active, parse_tab_move, tab_drop_index};

    #[test]
    fn dropped_tab_lands_in_the_gap_it_was_released_on() {
        assert_eq!(tab_drop_index(0, 0), 0);
        assert_eq!(tab_drop_index(0, 1), 0); // just after itself: no move
        assert_eq!(tab_drop_index(0, 2), 1);
        assert_eq!(tab_drop_index(2, 0), 0);
        assert_eq!(tab_drop_index(2, 2), 2);
        assert_eq!(tab_drop_index(2, 3), 2); // just after itself: no move
        assert_eq!(tab_drop_index(2, 4), 3);
    }

    #[test]
    fn active_tab_stays_active_when_tabs_are_reordered() {
        assert_eq!(moved_active(0, 1, 3), 0);
        assert_eq!(moved_active(2, 0, 3), 1);
        assert_eq!(moved_active(0, 0, 3), 3);
        assert_eq!(moved_active(3, 1, 0), 3);
        assert_eq!(moved_active(1, 1, 2), 2);
        assert_eq!(moved_active(1, 2, 0), 2);
    }

    #[test]
    fn moved_tab_payload_carries_the_slot_and_the_folder() {
        assert_eq!(parse_tab_move("2\0C:\\Users"), Some((2, "C:\\Users".into())));
        assert_eq!(parse_tab_move("0\0shell:MyComputerFolder"), Some((0, "shell:MyComputerFolder".into())));
        assert_eq!(parse_tab_move("x\0C:\\Users"), None);
        assert_eq!(parse_tab_move("1\0"), None);
        assert_eq!(parse_tab_move("C:\\Users"), None);
    }
}

#[test]
fn details_tab_restores_scroll_and_selection_by_path() {
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
        let host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 300, 220, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
        assert!(!host.is_null());
        struct Window(HWND);
        impl Drop for Window {
            fn drop(&mut self) { unsafe { DestroyWindow(self.0); } }
        }
        let _host = Window(host);
        let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | LVS_REPORT | LVS_OWNERDATA, 0, 0, 280, 200, host, ptr::null_mut(), inst, ptr::null());
        assert!(!list.is_null());
        col(list, 0, "Name", 250);
        put(list, LVM_SETITEMCOUNT, 100, 0);
        for row in [15, 27, 15, 0] {
            restore_details_top(list, row);
            assert_eq!(put(list, LVM_GETTOPINDEX, 0, 0), row as isize);
        }
        let dir = PathBuf::from(r"C:\fixture");
        let rows = |names: [&str; 3]| names.into_iter().map(|name| Row { display_date: None, name: name.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        ST.with_borrow_mut(|st| {
            st.list = list; st.tabs.push(Tab::new(dir.clone())); st.dir = dir.clone(); st.rows = rows(["a", "b", "c"]);
        });
        put(list, LVM_SETITEMCOUNT, 3, 0);
        let all = LVITEMW { state: LVIS_SELECTED, stateMask: LVIS_SELECTED, ..std::mem::zeroed() };
        put(list, LVM_SETITEMSTATE, usize::MAX, &all as *const _ as isize); // Ctrl+A
        save_tab_view();
        put(list, LVM_DELETEALLITEMS, 0, 0);
        ST.with_borrow_mut(|st| st.rows = rows(["c", "new", "a"]));
        put(list, LVM_SETITEMCOUNT, 3, 0);
        restore_tab_view(0);
        assert_eq!(selected().2, [dir.join("c"), dir.join("a")]);
        for _ in 0..2 { // first both saved entries have gone; then the saved selection is empty
            save_tab_view();
            ST.with_borrow_mut(|st| st.rows = rows(["sub", "new", "other"]));
            select_row("sub"); // normal navigation would preselect the child folder we left
            assert_eq!(selected().2, [dir.join("sub")]);
            restore_tab_view(0);
            assert!(selected().2.is_empty());
        }
    }
}

#[test]
fn icon_view_restores_vertical_origin() {
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
        let host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 300, 220, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
        assert!(!host.is_null());
        struct Window(HWND);
        impl Drop for Window {
            fn drop(&mut self) { unsafe { DestroyWindow(self.0); } }
        }
        let _host = Window(host);
        let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON | LVS_OWNERDATA | LVS_AUTOARRANGE, 0, 0, 280, 200, host, ptr::null_mut(), inst, ptr::null());
        assert!(!list.is_null());
        put(list, LVM_SETICONSPACING, 0, ((80isize) << 16) | 80);
        put(list, LVM_SETITEMCOUNT, 120, 0);
        put(list, LVM_ENSUREVISIBLE, 100, 0);
        let mut down = POINT { x: 0, y: 0 };
        assert_ne!(put(list, LVM_GETORIGIN, 0, &mut down as *mut _ as isize), 0);
        assert!(down.y > 0, "scrolled icon view should report a positive vertical origin, got {}", down.y);

        // Simulate tab switch resetting origin to top, then restore downward and upward.
        put(list, LVM_ENSUREVISIBLE, 0, 0);
        restore_icon_y(list, down.y);
        let mut after = POINT { x: 0, y: 0 };
        assert_ne!(put(list, LVM_GETORIGIN, 0, &mut after as *mut _ as isize), 0);
        assert_eq!(after.y, down.y);

        let mid = down.y / 2;
        restore_icon_y(list, mid);
        let mut after_up = POINT { x: 0, y: 0 };
        assert_ne!(put(list, LVM_GETORIGIN, 0, &mut after_up as *mut _ as isize), 0);
        assert_eq!(after_up.y, mid);
    }
}

