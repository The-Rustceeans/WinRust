use crate::*;
use super::{DRAG_FROM, DROP_AT, DragItem, DragPreview, Grid, PREVIEW, inset, origin, placed_targets, pos, save, set_pos, snapshot};
use std::collections::HashSet;

thread_local! { static INSERTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

fn icon_top_left(list: HWND, row: usize, px: i32) -> (i32, i32) {
    let mut ri: RECT = unsafe { std::mem::zeroed() };
    ri.left = LVIR_ICON as i32;
    if put(list, LVM_GETITEMRECT, row, &mut ri as *mut _ as isize) != 0 && ri.right > ri.left {
        ((ri.left + ri.right) / 2 - px / 2, (ri.top + ri.bottom - px) / 2)
    } else {
        let (x, y) = pos(list, row);
        let o = origin();
        (x + o.0 + inset(list), y + o.1)
    }
}

pub(crate) fn hide_preview_ghost(list: HWND) {
    INSERTING.set(false);
    if !list.is_null() { unsafe { desk_alpha::set_drag_ghost(list, None); } }
}

fn clear_preview(list: HWND) {
    PREVIEW.with_borrow_mut(|p| { p.take(); });
    hide_preview_ghost(list);
}

/// Snapshot the selection and its cell positions at drag start. The target preview and the drop use this same
/// snapshot, so whatever cells are shown are exactly the cells committed on release.
pub fn drag_preview_begin(list: HWND) {
    if DRAG_FROM.get().is_none() { return; }
    let px = ui::sc(desk_metrics::desktop_metrics(desktop_scale()).0).max(1);
    let grid = Grid::of(list);
    let n = put(list, LVM_GETITEMCOUNT, 0, 0).max(0) as usize;
    let (mut selected, mut rows) = (HashSet::new(), Vec::new());
    let mut i = -1isize;
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 { break; }
        if let Ok(row) = usize::try_from(i) {
            selected.insert(row);
            rows.push(row);
        }
    }
    let taken = (0..n).filter(|i| !selected.contains(i)).filter_map(|i| grid.cell(pos(list, i))).collect();
    let items = rows.into_iter().map(|row| DragItem {
        cell: pos(list, row),
        icon: icon_top_left(list, row, px),
        sys_idx: row_icon(row),
        link: ST.with_borrow(|st| st.rows.get(row).is_some_and(|r| desk_arrow::is_shortcut_name(&r.name))),
    }).collect();
    PREVIEW.with_borrow_mut(|p| *p = Some(DragPreview { grid, items, taken }));
}

/// Recompute the snapped target cells from the pointer and paint ghost icons exactly there.
pub fn drag_update_preview() {
    let mut cursor: POINT = unsafe { std::mem::zeroed() };
    unsafe { GetCursorPos(&mut cursor); }
    drag_update_preview_at((cursor.x, cursor.y));
}

/// Same as above with the screen point supplied by IDropTarget::DragOver, which is the authoritative drag position.
pub(crate) fn drag_update_preview_at(at: (i32, i32)) {
    if PREVIEW.with_borrow(|p| p.is_none()) { return; }
    let list = ST.with_borrow(|st| st.list);
    if list.is_null() { return; }
    let Some(from) = DRAG_FROM.get() else { return; };
    let mut pt = POINT { x: at.0, y: at.1 };
    unsafe { ScreenToClient(list, &mut pt); }
    let mut ht: LVHITTESTINFO = unsafe { std::mem::zeroed() };
    ht.pt = pt;
    let tgt = put(list, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
    let ins = super::autosort::insertion_mark(list, (pt.x - origin().0, pt.y - origin().1));
    INSERTING.set(ins.is_some());
    if ins.is_none() && tgt >= 0 {
        let is_selected = (put(list, LVM_GETITEMSTATE, tgt as usize, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED) != 0;
        if !is_selected {
            let target = ST.with_borrow(|st| st.rows.get(tgt as usize).is_some_and(|r| !r.hdr && (r.dir || r.name == BIN || sh::takes_files(Path::new(&r.name)))));
            if target { hide_preview_ghost(list); return; }
        }
    }
    let ghost = PREVIEW.with_borrow(|p| {
        let p = p.as_ref()?;
        let (dx, dy) = (pt.x - from.0, pt.y - from.1);
        let mut taken = p.taken.clone();
        let cells: Vec<(i32, i32)> = p.items.iter().map(|item| item.cell).collect();
        let targets = placed_targets(&p.grid, &cells, dx, dy, &mut taken);
        let mut icons = Vec::with_capacity(p.items.len());
        for (item, cell) in p.items.iter().zip(targets) {
            let target = p.grid.at(cell);
            let x = item.icon.0 + (target.0 - item.cell.0);
            let y = item.icon.1 + (target.1 - item.cell.1);
            if item.sys_idx >= 0 {
                icons.push(desk_alpha::DragGhostIcon { sys_idx: item.sys_idx, link: item.link, x, y });
            }
        }
        Some(desk_alpha::DragGhost { icons, insert: None })
    });
    let ghost = if let Some((_, line)) = ins {
        let (ox, oy) = origin();
        Some(desk_alpha::DragGhost { icons: Vec::new(), insert: Some([line[0] + ox, line[1] + oy, line[2] + ox, line[3] + oy]) })
    } else { ghost.filter(|g| !g.icons.is_empty()) };
    unsafe { desk_alpha::set_drag_ghost(list, ghost); }
}

/// Our own drag of desktop icons starts (`from` in list coordinates).
pub fn drag_start(from: (i32, i32)) {
    INSERTING.set(false);
    DRAG_FROM.set(Some(from));
    DROP_AT.set(None);
    PREVIEW.with_borrow_mut(|p| { p.take(); });
}
/// Moves icons that OLE cannot drag: waits for the button, then places them.
pub fn drag_icon(h: HWND, list: HWND) {
    drag_preview_begin(list);
    unsafe {
        SetCapture(h as _);
        let mut m: MSG = std::mem::zeroed();
        let mut dropped = false;
        while std::ptr::eq(GetCapture(), h) && winrust_common::msg::next(&mut m) {
            if m.message == WM_LBUTTONUP { dropped = true; break; }
            // Esc or a right click calls the drag off, as in OLE's own drags
            if m.message == WM_RBUTTONDOWN || (m.message == WM_KEYDOWN && m.wParam == 0x1B) { break; }
            if m.message == WM_MOUSEMOVE { drag_update_preview(); }
            DispatchMessageW(&m);
        }
        ReleaseCapture();
        if !dropped { DRAG_FROM.set(None); }
    }
    drag_end(h, list);
}
/// Call right after an OLE drag: with no drop on us, a button still held (or Esc) means it was cancelled, and the
/// icons must stay: not moved, and not recycled.
pub fn forget_if_cancelled() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let down = |vk: i32| unsafe { GetAsyncKeyState(vk) } < 0;
    // the physical buttons: VK_LBUTTON / VK_RBUTTON, swapped or not
    if DROP_AT.get().is_none() && (down(0x01) || down(0x02) || down(0x1B)) { DRAG_FROM.set(None); }
}
pub fn dragging() -> bool { DRAG_FROM.get().is_some() }
pub(crate) fn inserting() -> bool { INSERTING.get() }
/// Called by the drop target: the drag ended on the desktop itself at screen point `at`.
pub fn dropped_here(at: (i32, i32)) { DROP_AT.set(Some(at)); }

/// After the drag: on a folder icon (not one of the dragged) the selection moves into that folder; anywhere else the
/// icons move by the drag distance, snapped to the grid, each to the nearest free cell. true = handled here.
pub fn drag_end(h: HWND, list: HWND) -> bool {
    let from = DRAG_FROM.take();
    clear_preview(list);
    let Some(from) = from else { return false };
    // normally our drop target recorded where it ended; over a live wallpaper OLE never reaches it (the wallpaper window of
    // another process is under the pointer), so then: the pointer is over our desktop window = the drop was on the desktop
    let at = DROP_AT.take().or_else(|| unsafe {
        let mut c = POINT { x: 0, y: 0 };
        GetCursorPos(&mut c);
        (GetAncestor(WindowFromPoint(c), GA_ROOT) == h).then_some((c.x, c.y))
    });
    let Some(at) = at else { return false };
    let mut pt = POINT { x: at.0, y: at.1 };
    unsafe { ScreenToClient(list, &mut pt) };
    let (_, dir, paths) = selected();
    let mut sel = vec![];
    let mut i = -1isize;
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 { break; }
        sel.push(i as usize);
    }
    // onto a folder icon or a file icon
    let mut ht: LVHITTESTINFO = unsafe { std::mem::zeroed() };
    ht.pt = pt;
    let tgt = put(list, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
    if let Some((boundary, _)) = super::autosort::insertion_mark(list, (pt.x - origin().0, pt.y - origin().1)) {
        let before = snapshot(list).0;
        if super::autosort::after_insert(list, &sel, boundary) {
            let after = snapshot(list).0;
            super::undo::record_layout(before, after);
            unsafe { desk_alpha::request_render(list) };
            return true;
        }
    }
    if winrust_common::shortcuts::current_mods() & winrust_common::shortcuts::MOD_ALT != 0 && !paths.is_empty() {
        // Alt+drag: a shortcut in the folder icon under the pointer, or in the desktop folder itself (#1017)
        let to = if tgt >= 0 && !sel.contains(&(tgt as usize)) {
            ST.with_borrow(|st| st.rows.get(tgt as usize).filter(|r| r.dir).map(|r| crate::exact::row_path(&st.dir, &r.name)))
        } else {
            (tgt < 0).then(|| ST.with_borrow(|st| st.dir.clone()))
        };
        if let Some(to) = to.filter(|d| d.is_dir()) {
            let mut made = false;
            for p in &paths {
                match sh::create_shortcut(p, &to) {
                    Ok(_) => made = true,
                    Err(e) => warn(h, &e),
                }
            }
            if made {
                unsafe { PostMessageW(h, WM_APP, 0, 0) };
                return true;
            }
        }
    }
    if tgt >= 0 && !sel.contains(&(tgt as usize)) {
        let target = ST.with_borrow(|st| st.rows.get(tgt as usize).filter(|r| !r.hdr && (r.dir || r.name == BIN || sh::takes_files(std::path::Path::new(&r.name)))).map(|r| (crate::exact::row_path(&st.dir, &r.name), r.dir)));
        if let Some((t, is_dir)) = target.filter(|_| !paths.is_empty()) {
            let _ = dir;
            use winrust_common::shortcuts::{current_mods, MOD_CONTROL};
            if is_bin(&t) { delete_in_background(h, &paths); } // onto the Recycle Bin icon: into the bin
            else if is_dir {
                let cut = current_mods() & MOD_CONTROL == 0;
                actions::start_drop(h, paths, t, cut, None, actions::AfterTransfer::Refresh);
                return true;
            }
            else {
                sh::open_with_files(windows::Win32::Foundation::HWND(h), &t, &paths); // onto a file: run it with the dropped files
                return true;
            }
            unsafe { PostMessageW(h, WM_APP, 0, 0) }; // reload: the moved icons are gone from here
            return true;
        }
    }
    let before = snapshot(list).0;
    let g = Grid::of(list);
    let n = put(list, LVM_GETITEMCOUNT, 0, 0).max(0) as usize;
    let mut taken: HashSet<(i32, i32)> = (0..n).filter(|i| !sel.contains(i)).filter_map(|i| g.cell(pos(list, i))).collect();
    let (dx, dy) = (pt.x - from.0, pt.y - from.1);
    let cells: Vec<(i32, i32)> = sel.iter().map(|&i| pos(list, i)).collect();
    let targets = placed_targets(&g, &cells, dx, dy, &mut taken);
    if super::autosort::after_drop(list, &sel, &targets) {
        let after = snapshot(list).0;
        super::undo::record_layout(before, after);
        unsafe { desk_alpha::request_render(list) };
        return true;
    }
    for (&i, cell) in sel.iter().zip(targets) {
        set_pos(list, i, g.at(cell));
    }
    save(list);
    let after = snapshot(list).0;
    super::undo::record_layout(before, after);
    unsafe { desk_alpha::request_render(list) };
    true
}

// ---------- Wallpaper Engine (and other live wallpapers) ----------
//
// They look for the "Progman" window (our desktop's class), send it 0x052C and place their window into the
// "WorkerW" child behind the icons. While WorkerW holds a live wallpaper the icon list switches to a 32-bit
// premultiplied ARGB layered surface (UpdateLayeredWindowIndirect) so icons, shadowed labels, and marquee
// selection composite cleanly without color-key halos or click-through breakage.

