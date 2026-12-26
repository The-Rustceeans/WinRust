//! Visual feedback for tray icon drag-and-drop: bar/overflow insertion indicators and floating ghost icon.

use crate::*;
use super::DropTarget;
use super::ui::{current_target, dragging_owner};
use crate::tray::tray_px;

thread_local! {
    static GHOST_WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static GHOST_SZ: Cell<i32> = const { Cell::new(0) };
}

/// Paints tray drag target indicators (chevron drop highlight and slot insertion line) on the primary bar.
pub(crate) unsafe fn paint_bar_overlay(dc: HDC, l: &Layout, cr: RECT, has_chevron: bool, vertical: bool) {
    let slot = sc(24);
    let accent = pal().accent;
    match current_target() {
        DropTarget::Chevron => {
            let start = if has_chevron { l.apps.0 } else { l.apps.0 - slot };
            let r = if vertical {
                RECT { left: sc(6), top: start, right: cr.right - sc(6), bottom: start + slot }
            } else {
                RECT { left: start, top: sc(6), right: start + slot, bottom: cr.bottom - sc(6) }
            };
            fill(dc, r, mix(pal().bg, accent, 0.35), sc(8));
        }
        DropTarget::BarSlot { index } => {
            let first = l.apps.0 + i32::from(has_chevron) * slot;
            let pos = first + index as i32 * slot;
            let thick = sc(3).max(2);
            let span = sc(18);
            let r = if vertical {
                let cx = cr.right / 2;
                RECT { left: cx - span / 2, top: pos - thick / 2, right: cx + span / 2, bottom: pos - thick / 2 + thick }
            } else {
                let cy = cr.bottom / 2;
                RECT { left: pos - thick / 2, top: cy - span / 2, right: pos - thick / 2 + thick, bottom: cy + span / 2 }
            };
            fill(dc, r, accent, thick);
        }
        _ => {}
    }
}

/// Paints tray drag target indicator (cell highlight and vertical insertion bar) inside `TRAYFLY`.
pub(crate) unsafe fn paint_overflow_overlay(dc: HDC, client: RECT, cols: usize, count: usize) {
    let DropTarget::OverflowSlot { index, edge_after } = current_target() else { return };
    let accent = pal().accent;
    if count == 0 {
        let m = popups::fly_px(6);
        let r = RECT { left: m, top: m, right: (client.right - m).max(m + 2), bottom: (client.bottom - m).max(m + 2) };
        fill(dc, r, mix(pal().bg, accent, 0.25), popups::fly_px(8));
        return;
    }
    let cols = cols.max(1);
    let idx = index.min(count - 1);
    let (pad, cell) = (popups::fly_px(8), popups::fly_px(FCELL));
    let x = pad + (idx % cols) as i32 * cell;
    let y = pad + (idx / cols) as i32 * cell;
    fill(dc, RECT { left: x, top: y, right: x + cell, bottom: y + cell }, mix(pal().bg, accent, 0.18), popups::fly_px(6));
    let thick = popups::fly_px(3).max(2);
    let edge_x = if edge_after { x + cell } else { x };
    let inset = popups::fly_px(6);
    fill(dc, RECT { left: edge_x - thick / 2, top: y + inset, right: edge_x - thick / 2 + thick, bottom: y + cell - inset }, accent, thick);
}

unsafe fn ensure_ghost() -> HWND {
    if BAR.load(Relaxed) == 0 {
        return null_mut();
    }
    let w = GHOST_WND.get();
    if !w.is_null() {
        return w;
    }
    let hi = GetModuleHandleW(null());
    let cls = wide("topbar_traydrag");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ghost_proc), hInstance: hi, lpszClassName: cls.as_ptr(), ..zeroed() });
    let w = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
        cls.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null(),
    );
    if !w.is_null() {
        SetLayeredWindowAttributes(w, 0, 225, LWA_ALPHA);
        GHOST_WND.set(w);
    }
    w
}

pub(super) unsafe fn update_ghost(pt: (i32, i32)) {
    let w = ensure_ghost();
    if w.is_null() { return; }
    let sz = sc(30).max(24);
    if GHOST_SZ.replace(sz) != sz {
        let rad = rr(8).min(sz / 2);
        SetWindowRgn(w, CreateRoundRectRgn(0, 0, sz + 1, sz + 1, rad, rad), 1);
    }
    SetWindowPos(w, HWND_TOPMOST, pt.0 - sz / 2, pt.1 - sz / 2, sz, sz, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(w, null(), 0);
}

pub(super) unsafe fn hide_ghost() {
    let w = GHOST_WND.get();
    if !w.is_null() && IsWindowVisible(w) != 0 {
        ShowWindow(w, SW_HIDE);
    }
}

pub(super) unsafe fn destroy_ghost() {
    let g = GHOST_WND.replace(null_mut());
    if !g.is_null() {
        DestroyWindow(g);
    }
    GHOST_SZ.set(0);
}

unsafe extern "system" fn ghost_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ERASEBKGND { return 1; }
    if msg == WM_PAINT {
        let mut ps: PAINTSTRUCT = zeroed();
        let wdc = BeginPaint(hwnd, &mut ps);
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, r.right, r.bottom));
        let old = SelectObject(dc, bmp);
        let p = pal();
        fill(dc, r, p.accent, sc(8));
        fill(dc, RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 }, p.bg, sc(8));
        if let Some(owner) = dragging_owner() {
            TAPPS.with_borrow(|icons| {
                if let Some(ti) = icons.iter().find(|t| (t.hwnd as isize, t.uid, t.guid) == owner) {
                    if !ti.icon.is_null() {
                        let isz = sc(tray_px()).min((r.right - sc(6)).max(12));
                        icon_contrast::draw_tray(dc, (r.right - isz) / 2, (r.bottom - isz) / 2, ti.icon, isz);
                    }
                }
            });
        }
        BitBlt(wdc, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
