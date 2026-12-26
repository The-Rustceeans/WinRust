#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::nav_pins::NAV;

/// Moves only `nav` and the file list views atomically (used during sidebar drag without repainting `chrome`).
pub(crate) unsafe fn layout_nav_and_list(cw: i32, ch: i32) {
    let (active_list, main_list, glist) = ST.with(|c| c.try_borrow().map_or((ptr::null_mut(), ptr::null_mut(), ptr::null_mut()), |s| (s.list, s.main_list, s.glist)));
    let nav = NAVWND.get() as HWND;
    let (top, status) = (sc(CHROME_H), sc(STATUS_H));
    let (mut nc_w, mut rest, mut old_client_w) = (0, 0, 0);
    if !main_list.is_null() {
        let mut wr: RECT = std::mem::zeroed();
        let mut lr: RECT = std::mem::zeroed();
        GetWindowRect(main_list, &mut wr);
        GetClientRect(main_list, &mut lr);
        nc_w = ((wr.right - wr.left) - lr.right).max(0);
        rest = (1..4).map(|k| SendMessageW(main_list, LVM_GETCOLUMNWIDTH, k, 0) as i32).sum();
        old_client_w = lr.right;
    }
    let mut nw = if cw > sc(760) { sc(clamp_nav_w(nav_w_vis().round() as i32, cw, SCALE.get())) } else { 0 };
    if nw > 0 && !main_list.is_null() {
        let max_nw = (cw - rest - nc_w - sc(80) - sc(LIST_MARGIN)).max(sc(NAV_MIN_W));
        nw = nw.min(max_nw);
    }
    let h = (ch - top - status).max(0);
    let lx = nw + sc(LIST_MARGIN);
    let side = crate::details::window();
    let dw = crate::details::pane_w((cw - sc(LIST_MARGIN)).max(0), nw);
    let new_list_w = (cw - lx - dw).max(0);
    let new_client_w = (new_list_w - nc_w).max(0);
    let live = NAV_DRAG.get().is_some() || NAV_ANIM_ON.get() || crate::details::dragging();
    let (prev_nw, prev_dw) = (NAV_LAST_NW.get(), NAV_LAST_DW.get());
    if live && prev_nw == nw && prev_dw == dw {
        return;
    }
    NAV_LAST_NW.set(nw);
    NAV_LAST_DW.set(dw);
    // Live resize (drag / animation): the list moves sideways by the same amount its Name column changes, so Date, Type and
    // Size stay put on screen. Two blits used to break that: SetWindowPos copied the old picture to the new origin (the
    // columns jumped by the move) and LVM_SETCOLUMNWIDTH scrolled them back. Freeze the list, move it without copying its
    // bits, fix the column, then paint it once.
    if live && !active_list.is_null() { SendMessageW(active_list, WM_SETREDRAW, 0, 0); }
    if !main_list.is_null() && new_client_w < old_client_w { fit_browser_columns_w(main_list, new_client_w); }
    let list_flags = SWP_NOZORDER | SWP_NOACTIVATE | if live { SWP_NOCOPYBITS } else { 0 };
    let count = 1 + (!main_list.is_null() as i32) + (!glist.is_null() as i32) + (!side.is_null() as i32);
    let mut hdwp = BeginDeferWindowPos(count);
    if !hdwp.is_null() {
        hdwp = DeferWindowPos(hdwp, nav, ptr::null_mut(), 0, top, nw, h, SWP_NOZORDER | SWP_NOACTIVATE);
        if !hdwp.is_null() && !side.is_null() {
            hdwp = DeferWindowPos(hdwp, side, ptr::null_mut(), cw - dw, top, dw, h, SWP_NOZORDER | SWP_NOACTIVATE | if live { SWP_NOCOPYBITS } else { 0 });
        }
        if !hdwp.is_null() && !main_list.is_null() {
            hdwp = DeferWindowPos(hdwp, main_list, ptr::null_mut(), lx, top, new_list_w, h, list_flags);
        }
        if !hdwp.is_null() && !glist.is_null() {
            hdwp = DeferWindowPos(hdwp, glist, ptr::null_mut(), lx, top, new_list_w, h, list_flags);
        }
        if !hdwp.is_null() { EndDeferWindowPos(hdwp); }
    } else {
        MoveWindow(nav, 0, top, nw, h, 1);
        if !side.is_null() { MoveWindow(side, cw - dw, top, dw, h, 1); }
        if !main_list.is_null() { MoveWindow(main_list, lx, top, new_list_w, h, 1); }
        if !glist.is_null() { MoveWindow(glist, lx, top, new_list_w, h, 1); }
    }
    // A height change or a pane can add/remove the scrollbar. Refit to
    // the actual client, even if the predicted width did not change.
    if !main_list.is_null() { fit_browser_columns(main_list); }
    if live {
        if !active_list.is_null() {
            SendMessageW(active_list, WM_SETREDRAW, 1, 0);
            RedrawWindow(active_list, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_NOERASE | RDW_UPDATENOW);
        }
        // repaint only what moved, in the same frame as the list: the navigation pane stays put during a details pane drag,
        // and the pane repaints right away instead of waiting behind the pointer messages
        if prev_nw != nw { RedrawWindow(nav, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_NOERASE | RDW_UPDATENOW); }
        if prev_dw != dw && !side.is_null() { RedrawWindow(side, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_NOERASE | RDW_UPDATENOW); }
    }
}

/// Lays out the navigation pane, the file list views and the details pane again (used while the details pane is dragged).
pub(crate) unsafe fn relayout_pane(h: HWND) {
    let mut pr: RECT = std::mem::zeroed();
    GetClientRect(GetParent(h), &mut pr);
    layout_nav_and_list(pr.right, pr.bottom);
}

/// Chrome on top, the pane on the left (hidden when the window is narrow), the list takes the rest.
pub unsafe fn layout_children(cw: i32, ch: i32) {
    let chrome = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
    MoveWindow(chrome, 0, 0, cw, sc(CHROME_H), 1);
    layout_nav_and_list(cw, ch);
}

/// The pane's scroll offset after moving by `by` px: never past the first or the last item.
pub(crate) fn nav_clamp(cur: i32, by: i32, content: i32, view: i32) -> i32 {
    (cur + by).min(content - view).max(0)
}

pub(crate) unsafe fn nav_scroll(hwnd: HWND, by: i32) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    let content = NAV.with_borrow(|n| n.iter().map(nav_h).sum::<i32>()) + sc(16);
    let s = nav_clamp(NAVSCROLL.get(), by, content, cr.bottom);
    if NAVSCROLL.replace(s) != s { InvalidateRect(hwnd, ptr::null(), 0); }
}

/// Item under y (None over headings or empty space).
pub(crate) fn nav_hit(y: i32) -> Option<usize> {
    let mut top = sc(8) - NAVSCROLL.get();
    NAV.with_borrow(|n| {
        for (i, it) in n.iter().enumerate() {
            let hgt = nav_h(it);
            if y >= top && y < top + hgt { return (!it.path.as_os_str().is_empty()).then_some(i); }
            top += hgt;
        }
        None
    })
}
