use super::{ctl, px, send, w};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::ClientToScreen,
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

// ---- list view (report mode) ----
pub fn list(parent: HWND, id: usize, cols: &[(&str, i32)]) -> HWND {
    let h = ctl(parent, "SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, WS_EX_CLIENTEDGE, id);
    send(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    for (i, (name, width)) in cols.iter().enumerate() {
        let mut t = w(name);
        let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
        c.mask = LVCF_TEXT | LVCF_WIDTH;
        c.cx = px(*width);
        c.pszText = t.as_mut_ptr();
        send(h, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
    }
    h
}

pub fn row(h: HWND, cells: &[&str]) {
    let at = send(h, LVM_GETITEMCOUNT, 0, 0) as i32;
    for (col, cell) in cells.iter().enumerate() {
        let mut t = w(cell);
        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = LVIF_TEXT;
        it.iItem = at;
        it.iSubItem = col as i32;
        it.pszText = t.as_mut_ptr();
        send(h, if col == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &it as *const _ as isize);
    }
}

pub fn clear(h: HWND) {
    send(h, LVM_DELETEALLITEMS, 0, 0);
}

pub fn selected(h: HWND) -> Option<usize> {
    let i = send(h, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    (i >= 0).then_some(i as usize)
}

/// Where the right-click menu of a list opens: at `lp`, a screen point, or under the selected row for -1 (the keyboard).
pub fn menu_point(list: HWND, lp: LPARAM) -> POINT {
    if lp as i32 != -1 {
        let (x, y) = crate::draw::point(lp);
        return POINT { x, y };
    }
    let mut pt = below_selected(list);
    unsafe { ClientToScreen(list, &mut pt) };
    pt
}

/// The lower left corner of the selected row, scrolled into view, in the list's own coordinates; its top left corner without one.
pub fn below_selected(list: HWND) -> POINT {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    r.left = LVIR_LABEL as i32;
    let found = selected(list).is_some_and(|i| {
        send(list, LVM_ENSUREVISIBLE, i, 0);
        send(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) != 0
    });
    if found { POINT { x: r.left, y: r.bottom } } else { POINT { x: 0, y: 0 } }
}

/// The notification code and source id of a WM_NOTIFY.
pub fn notification(lp: LPARAM) -> (usize, u32) {
    let n = unsafe { &*(lp as *const NMHDR) };
    (n.idFrom, n.code)
}

// ---- tree view ----
pub fn tree(parent: HWND, id: usize) -> HWND {
    ctl(parent, "SysTreeView32", "", WS_TABSTOP | TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS, WS_EX_CLIENTEDGE, id)
}

/// Adds a node; `has_children` shows the [+] before they are loaded. `parent` 0 = top level.
pub fn node(h: HWND, parent: HTREEITEM, label: &str, param: isize, has_children: bool) -> HTREEITEM {
    node_after(h, parent, TVI_LAST, label, param, has_children)
}

pub fn node_after(h: HWND, parent: HTREEITEM, after: HTREEITEM, label: &str, param: isize, has_children: bool) -> HTREEITEM {
    let mut t = w(label);
    let mut ins: TVINSERTSTRUCTW = unsafe { std::mem::zeroed() };
    ins.hParent = if parent == 0 { TVI_ROOT } else { parent };
    ins.hInsertAfter = after;
    let item = unsafe { &mut ins.Anonymous.item };
    item.mask = TVIF_TEXT | TVIF_PARAM | TVIF_CHILDREN;
    item.pszText = t.as_mut_ptr();
    item.lParam = param;
    item.cChildren = has_children as i32;
    send(h, TVM_INSERTITEMW, 0, &ins as *const _ as isize) as HTREEITEM
}

pub fn tree_next(h: HWND, rel: u32, item: HTREEITEM) -> HTREEITEM {
    send(h, TVM_GETNEXTITEM, rel as usize, item) as HTREEITEM
}

pub fn tree_param(h: HWND, item: HTREEITEM) -> Option<isize> {
    let mut it: TVITEMW = unsafe { std::mem::zeroed() };
    it.mask = TVIF_PARAM;
    it.hItem = item;
    (item != 0 && send(h, TVM_GETITEMW, 0, &mut it as *mut _ as isize) != 0).then_some(it.lParam)
}

pub fn expand(h: HWND, item: HTREEITEM) {
    send(h, TVM_EXPAND, TVE_EXPAND as usize, item);
}

thread_local!(static FOCUS: Cell<isize> = const { Cell::new(0) }); // the control that had the keyboard when the window lost it

/// For a window of controls: the keyboard goes back to the control that had it, not to the frame, and Tab moves on.
pub fn keep_focus(main: HWND) {
    unsafe { SetWindowSubclass(main, Some(focus_proc), FOCUS_ID, 0) };
}

const FOCUS_ID: usize = 2; // 1 is the theme's

unsafe extern "system" fn focus_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_ACTIVATE if wp & 0xffff == 0 => {
                let focus = GetFocus();
                if IsChild(h, focus) != 0 {
                    FOCUS.set(focus as isize);
                }
            }
            WM_SETFOCUS => {
                let last = FOCUS.get() as HWND;
                SetFocus(if IsChild(h, last) != 0 && IsWindowVisible(last) != 0 { last } else { GetNextDlgTabItem(h, null_mut(), 0) });
                return 0;
            }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// Tab in `control`, for a window with `keep_focus`: false = not ours.
pub fn next_control(main: HWND, control: HWND) -> bool {
    unsafe {
        if GetParent(control) != main || GetWindowSubclass(main, Some(focus_proc), FOCUS_ID, null_mut()) == 0 {
            return false;
        }
        SetFocus(GetNextDlgTabItem(main, control, (GetKeyState(VK_SHIFT as i32) < 0) as i32));
        true
    }
}
