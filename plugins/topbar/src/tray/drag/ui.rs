//! Win32 runtime controller and capture lifecycle for tray icon drag-and-drop.

use crate::*;
use super::draw::{destroy_ghost, hide_ghost, update_ghost};
use super::{BarDropGeo, DragItem, DragMachine, DragOutcome, DragSource, DropTarget, OverflowDropGeo, resolve_drop_target};
use crate::tray::{bar_idx, chevron_shown, demote_to_overflow_at, drag_overflow, hover, move_to_bar_at, over_idx, tray_click};

static DRAG_ACTIVE: AtomicBool = AtomicBool::new(false);

thread_local! {
    pub(super) static DRAG: RefCell<DragMachine> = const { RefCell::new(DragMachine::new()) };
    static CAPTURE_WND: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub(crate) fn drag_is_active() -> bool {
    DRAG_ACTIVE.load(Relaxed)
}

pub(crate) fn drag_is_dragging() -> bool {
    DRAG.with_borrow(|m| m.is_dragging())
}

pub(crate) fn drag_is_dragging_bar_slot(slot: usize) -> bool {
    DRAG.with_borrow(|m| matches!(m.dragging_item().map(|i| i.source), Some(DragSource::Bar { slot: s }) if s == slot))
}

pub(crate) fn drag_is_dragging_overflow_slot(slot: usize) -> bool {
    DRAG.with_borrow(|m| matches!(m.dragging_item().map(|i| i.source), Some(DragSource::Overflow { slot: s }) if s == slot))
}

pub(super) fn current_target() -> DropTarget {
    DRAG.with_borrow(|m| m.target())
}

pub(super) fn dragging_owner() -> Option<(isize, u32, [u8; 16])> {
    DRAG.with_borrow(|m| m.dragging_item().map(|i| i.owner))
}

/// Called from the low-level keyboard hook thread on `VK_ESCAPE`: swallows Esc and cancels active tray drag.
pub(crate) unsafe fn drag_esc_hook() -> bool {
    if !DRAG_ACTIVE.load(Relaxed) {
        return false;
    }
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        PostMessageW(bar, WM_CANCELMODE, 0, 0);
    }
    true
}

fn client_to_screen(hwnd: HWND, lp: LPARAM) -> (i32, i32) {
    let mut pt = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
    unsafe { ClientToScreen(hwnd, &mut pt); }
    (pt.x, pt.y)
}

unsafe fn drag_threshold() -> (i32, i32) {
    (GetSystemMetrics(SM_CXDRAG).max(sc(5)), GetSystemMetrics(SM_CYDRAG).max(sc(5)))
}

unsafe fn bar_geo() -> Option<BarDropGeo> {
    let bar = BAR.load(Relaxed) as HWND;
    if bar.is_null() || IsWindowVisible(bar) == 0 {
        return None;
    }
    let (mut wr, mut cr): (RECT, RECT) = (zeroed(), zeroed());
    if GetWindowRect(bar, &mut wr) == 0 || GetClientRect(bar, &mut cr) == 0 {
        return None;
    }
    let vertical = vert();
    let l = layout(if vertical { cr.bottom } else { cr.right });
    let origin = if vertical { wr.top } else { wr.left };
    let zone_end = origin + l.clock.1.max(l.sys.1).max(l.apps.1);
    Some(BarDropGeo {
        bar_rect: [wr.left, wr.top, wr.right, wr.bottom],
        vertical,
        tray_start: origin + l.apps.0,
        zone_end,
        slot_size: sc(24),
        has_chevron: chevron_shown(),
        tray_all: i18n::style::tray_all(),
        bar_count: bar_idx().len(),
        margin: sc(8),
    })
}

unsafe fn overflow_geo(hint_wnd: HWND) -> Option<OverflowDropGeo> {
    let bar = BAR.load(Relaxed) as HWND;
    let fly = TRAYFLY.get();
    let w = if !fly.is_null() && IsWindowVisible(fly) != 0 {
        fly
    } else if !hint_wnd.is_null() && hint_wnd != bar && IsWindowVisible(hint_wnd) != 0 {
        hint_wnd
    } else {
        return None;
    };
    let mut wr: RECT = zeroed();
    if GetWindowRect(w, &mut wr) == 0 {
        return None;
    }
    let count = over_idx().len();
    Some(OverflowDropGeo {
        fly_rect: [wr.left, wr.top, wr.right, wr.bottom],
        pad: popups::fly_px(8),
        cell: popups::fly_px(FCELL),
        cols: count.clamp(1, 6),
        count,
    })
}

unsafe fn repaint_drag_surfaces(extra: HWND) {
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() { InvalidateRect(bar, null(), 0); }
    let fly = TRAYFLY.get();
    if !fly.is_null() && IsWindowVisible(fly) != 0 { InvalidateRect(fly, null(), 0); }
    if !extra.is_null() && extra != bar && extra != fly { InvalidateRect(extra, null(), 0); }
}

unsafe fn begin_drag(hwnd: HWND, source: DragSource, idx: usize, lp: LPARAM) -> bool {
    let Some(item) = TAPPS.with_borrow(|t| t.get(idx).map(|x| DragItem {
        source,
        key: x.key.clone(),
        overflow_key: x.overflow_key.clone(),
        owner: (x.hwnd as isize, x.uid, x.guid),
    })) else { return false };
    drag_cancel();
    let origin = client_to_screen(hwnd, lp);
    SetCapture(hwnd);
    CAPTURE_WND.set(hwnd);
    DRAG.with_borrow_mut(|m| m.begin(item, origin));
    DRAG_ACTIVE.store(true, Relaxed);
    true
}

pub(crate) unsafe fn drag_begin_bar(hwnd: HWND, slot: usize, lp: LPARAM) -> bool {
    bar_idx().get(slot).copied().is_some_and(|idx| begin_drag(hwnd, DragSource::Bar { slot }, idx, lp))
}

pub(crate) unsafe fn drag_begin_overflow(hwnd: HWND, slot: usize, lp: LPARAM) -> bool {
    over_idx().get(slot).copied().is_some_and(|idx| begin_drag(hwnd, DragSource::Overflow { slot }, idx, lp))
}

pub(crate) unsafe fn drag_move(hwnd: HWND, lp: LPARAM) -> bool {
    if !DRAG_ACTIVE.load(Relaxed) || CAPTURE_WND.get() != hwnd {
        return false;
    }
    if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
        drag_cancel();
        return true;
    }
    let pt = client_to_screen(hwnd, lp);
    let thresh = drag_threshold();
    let (bar, ov) = (bar_geo(), overflow_geo(hwnd));
    let eff = DRAG.with_borrow_mut(|m| m.move_to(pt, thresh, |src, cur| resolve_drop_target(src, cur, bar, ov)));
    if eff.entered_dragging {
        hover::leave(hwnd);
        let b = BAR.load(Relaxed) as HWND;
        if !b.is_null() { hide_tip(b); }
    }
    if eff.open_flyout {
        let fly = TRAYFLY.get();
        if !fly.is_null() && IsWindowVisible(fly) == 0 {
            popups::fly_open_for_drag();
            DRAG.with_borrow_mut(|m| m.mark_flyout_auto_opened());
        }
    }
    if drag_is_dragging() {
        update_ghost(pt);
    }
    if eff.changed || eff.entered_dragging || eff.open_flyout {
        repaint_drag_surfaces(hwnd);
    }
    true
}

pub(crate) unsafe fn drag_release(hwnd: HWND, lp: LPARAM) -> bool {
    if !DRAG_ACTIVE.load(Relaxed) || CAPTURE_WND.get() != hwnd {
        return false;
    }
    CAPTURE_WND.set(null_mut());
    DRAG_ACTIVE.store(false, Relaxed);
    if GetCapture() == hwnd { ReleaseCapture(); }
    hide_ghost();
    let pt = client_to_screen(hwnd, lp);
    let thresh = drag_threshold();
    let (bar, ov) = (bar_geo(), overflow_geo(hwnd));
    let outcome = DRAG.with_borrow_mut(|m| m.release(pt, thresh, |src, cur| resolve_drop_target(src, cur, bar, ov)));
    match outcome {
        DragOutcome::None => {}
        DragOutcome::Click { item } => {
            let click = TAPPS.with_borrow(|icons| {
                icons.iter()
                    .find(|t| (t.hwnd as isize, t.uid, t.guid) == item.owner)
                    .map(|t| (t.hwnd, t.uid, t.cb, t.ver))
            });
            if let Some(t) = click { tray_click(t, true); }
        }
        DragOutcome::ReorderBar { key, insert_index, close_auto_flyout } => {
            move_to_bar_at(&key, insert_index);
            if close_auto_flyout { popups::hide_tray_flyout_now(); }
            second::invalidate();
            popups::fly_refresh();
        }
        DragOutcome::PromoteToBar { key, insert_index } => {
            move_to_bar_at(&key, insert_index);
            second::invalidate();
            popups::fly_refresh();
        }
        DragOutcome::DemoteToOverflow { key, overflow_key, insert_index } => {
            demote_to_overflow_at(&key, &overflow_key, insert_index);
            second::invalidate();
            popups::fly_refresh();
            let fly = TRAYFLY.get();
            if !fly.is_null() && IsWindowVisible(fly) != 0 { force_fg(fly); }
        }
        DragOutcome::ReorderOverflow { overflow_key, target_slot } => {
            let hidden = over_idx();
            if let Some(&target_ix) = hidden.get(target_slot) {
                TAPPS.with_borrow(|icons| {
                    let target_key = &icons[target_ix].overflow_key;
                    if overflow_key != *target_key {
                        drag_overflow(hidden.iter().map(|&i| icons[i].overflow_key.clone()), &overflow_key, target_key);
                    }
                });
            }
        }
        DragOutcome::Cancel { close_auto_flyout } => {
            if close_auto_flyout { popups::hide_tray_flyout_now(); }
        }
    }
    repaint_drag_surfaces(hwnd);
    true
}

pub(crate) unsafe fn drag_cancel() {
    let was = DRAG_ACTIVE.swap(false, Relaxed);
    let close_fly = DRAG.with_borrow_mut(|m| m.cancel());
    let cap = CAPTURE_WND.replace(null_mut());
    if !cap.is_null() && GetCapture() == cap { ReleaseCapture(); }
    hide_ghost();
    if close_fly { popups::hide_tray_flyout_now(); }
    if was { repaint_drag_surfaces(cap); }
}

pub(crate) unsafe fn drag_cancel_from_capture(hwnd: HWND) {
    if CAPTURE_WND.get() == hwnd { drag_cancel(); }
}

pub(crate) unsafe fn drag_shutdown() {
    drag_cancel();
    destroy_ghost();
}
