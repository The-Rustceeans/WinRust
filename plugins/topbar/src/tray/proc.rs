//! topbar: tray host window procedure, appbar queries, and icon geometry.

use super::*;
pub(super) use super::appbar::appbar_answer;
#[cfg(test)]
pub(super) use super::appbar::{appbar_request, taskbar_strip};
use super::msg::{TRAY_DATA, tray_msg};

/// WM_COPYDATA (dwData 3) from Shell_NotifyIconGetRect: u32 magic, u32 op, size, pad, hWnd@16 uID@20 guid@24.
/// Op 1 wants the icon's left / top, op 2 its width / height, packed in one LRESULT.
pub(super) fn icon_query(d: &[u8]) -> Option<(u32, isize, u32, [u8; 16])> {
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    (d.len() >= 40).then(|| (u(4), u(16) as i32 as isize, u(20), d[24..40].try_into().unwrap()))
}

pub(crate) fn tray_px() -> i32 {
    match crate::opt(Opt::TrayIconPx) {
        0 => 16,
        v => v.clamp(16, 22) as i32, // the slot is 24 wide
    }
}

pub(crate) fn main_icon_bounds(client: RECT, along: i32) -> RECT {
    let size = sc(tray_px());
    let offset = (sc(24) - size) / 2;
    let (left, top) = if vert() {
        (client.right / 2 - size / 2, along + offset)
    } else {
        (along + offset, client.bottom / 2 - size / 2)
    };
    RECT { left, top, right: left + size, bottom: top + size }
}

pub(crate) fn overflow_icon_bounds(slot: usize, cols: usize) -> RECT {
    let size = fly_px(tray_px());
    let left = fly_px(8) + (slot % cols) as i32 * fly_px(FCELL) + fly_px(19) - size / 2;
    let top = fly_px(8) + (slot / cols) as i32 * fly_px(FCELL) + fly_px(18) - size / 2;
    RECT { left, top, right: left + size, bottom: top + size }
}

pub(super) unsafe fn client_bounds(window: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    (IsWindowVisible(window) != 0 && GetClientRect(window, &mut rect) != 0).then_some(rect)
}

pub(super) unsafe fn screen_bounds(window: HWND, rect: RECT) -> Option<RECT> {
    let mut origin = POINT::default();
    let moved = ClientToScreen(window, &mut origin);
    (moved != 0).then_some(RECT {
        left: rect.left + origin.x, top: rect.top + origin.y,
        right: rect.right + origin.x, bottom: rect.bottom + origin.y,
    })
}

unsafe fn drawn_icon_bounds(index: usize) -> Option<RECT> {
    let slot = bar_idx().iter().position(|&i| i == index);
    let bar = BAR.load(Relaxed) as HWND;
    let main = client_bounds(bar).and_then(|client| {
        let axis = if vert() { client.bottom } else { client.right };
        let tray_start = layout(axis).apps.0;
        let along = tray_start + sc(24) * slot.map_or(0, |i| tray_slot(i, chevron_shown()) as i32);
        screen_bounds(bar, main_icon_bounds(client, along))
    });
    let fly = TRAYFLY.get();
    let overflow = if slot.is_none() && IsWindowVisible(fly) != 0 {
        let icons = over_idx();
        icons.iter().position(|&i| i == index)
            .and_then(|i| screen_bounds(fly, overflow_icon_bounds(i, icons.len().min(6))))
    } else { None };

    let primary = if slot.is_some() { main } else { overflow };
    let mut secondary = second::tray_icon_rects(index).into_iter()
        .filter_map(|(window, rect)| screen_bounds(window, rect));
    let first = primary.or_else(|| secondary.next());
    // An icon can be pinned to several monitors. Under the pointer, prefer that copy.
    let (x, y) = cursor();
    first.into_iter().chain(secondary).find(|r| {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }).or(first).or(main) // an icon in a collapsed overflow falls back to the chevron
}

/// Tauri and other trays use the drawn rectangle to anchor menus (#316).
/// An unrecognized icon can still be resolved by the real Explorer taskbar.
pub(super) unsafe fn icon_rect(d: &[u8]) -> Option<LRESULT> {
    let (op, h, uid, guid) = icon_query(d)?;
    let index = TAPPS.with_borrow(|t| t.iter().position(|x| !x.hidden && if guid != [0; 16] {
        x.guid == guid
    } else {
        x.hwnd as isize == h && x.uid == uid
    }))?;
    let rect = hover::icon_rect(index).or_else(|| drawn_icon_bounds(index))?;
    let (a, b) = match op {
        1 => (rect.left, rect.top),
        2 => (rect.right - rect.left, rect.bottom - rect.top),
        _ => return None,
    };
    Some(((a as u32 & 0xffff) | (b as u32) << 16) as i32 as LRESULT)
}

/// What ITaskbarList asks of the task band, applied to `skip`: DeleteTab (HSHELL_WINDOWDESTROYED for a window that lives
/// on) takes the window's button away, AddTab (HSHELL_WINDOWCREATED) gives it back. Closed windows are forgotten.
/// true = the window's button comes or goes.
pub(super) fn taskband(skip: &mut Vec<HWND>, code: WPARAM, w: HWND, alive: impl Fn(HWND) -> bool) -> bool {
    skip.retain(|&x| alive(x));
    let had = skip.contains(&w);
    match code {
        2 if !had && alive(w) => skip.push(w),
        1 if had => skip.retain(|&x| x != w),
        _ => return false,
    }
    true
}

/// How SHQueryUserNotificationState asks the taskbar whether the user may be disturbed; the answer is a QUNS_ value. Left
/// unanswered it says 0, and programs (this bar too, see `notif::welcome`) then keep their notifications to themselves.
const NOTIFY_STATE: u32 = 0x4EF;

fn notify_state(explorer: usize, fullscreen: bool, quiet: bool) -> LRESULT {
    match explorer {
        0 if fullscreen => 2, // QUNS_BUSY
        0 if quiet => 6,      // QUNS_QUIET_TIME
        0 => 5,               // QUNS_ACCEPTS_NOTIFICATIONS
        said => said as LRESULT,
    }
}

pub(crate) unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == SET_OVERLAY {
        set_overlay(wp as HWND, lp as HICON);
        return 0;
    }
    if msg == progress::SET_VALUE || msg == progress::SET_STATE {
        progress::receive(msg, wp as HWND, lp);
        return 0;
    }
    if msg == THUMBBAR_ADD || msg == THUMBBAR_UPDATE {
        // the app's own buttons under its preview (#1813); S_OK either way, as the taskbar answers
        crate::thumbs::thumbbar::receive(wp as HWND, lp, msg == THUMBBAR_ADD);
        return 0;
    }
    if msg == THUMBBAR_SET_IMAGELIST {
        crate::thumbs::thumbbar::receive_imagelist(wp as HWND, lp);
        return 0;
    }
    if msg != 0 && msg == SH_MSG.get() {
        // ITaskbarList on the task band we named in TaskbandHWND. Tauri's skipTaskbar works this way, and Tauri sends it again
        // when the bar announces itself (TaskbarCreated), so a restarted bar learns it too.
        if SKIP.with_borrow_mut(|s| taskband(s, wp, lp as HWND, |x| IsWindow(x) != 0)) {
            let bar = BAR.load(Relaxed) as HWND;
            if !bar.is_null() && !WIN_DIRTY.replace(true) {
                SetTimer(bar, 8, 30, None);
            }
        }
        return 0;
    }
    if msg == NOTIFY_STATE {
        let (other, mut said) = (find_other("Shell_TrayWnd"), 0usize);
        if !other.is_null() {
            SendMessageTimeoutW(other, msg, wp, lp, SMTO_ABORTIFHUNG, 300, &mut said);
        }
        return notify_state(said, FULLSCREEN.load(Relaxed), quiet::on());
    }
    if msg == WM_COPYDATA {
        let c = &*(lp as *const Cds);
        if c.dw == 1 && c.cb as usize >= TRAY_DATA && !c.p.is_null() {
            let (ok, changed) = tray_msg(std::slice::from_raw_parts(c.p, c.cb as usize));
            if changed {
                second::invalidate(); // the icons kept on the other monitors' bars
                crate::icon_contrast::clear_cache(); // replaced or removed icons may free handles the next icon reuses
                let bar = BAR.load(Relaxed) as HWND;
                if IsWindowVisible(TRAYFLY.get()) != 0 {
                    fly_refresh(); // startup apps can add another row while the overflow is open
                } else if !bar.is_null() {
                    super::repaint_if_changed(bar, false);
                }
            }
            return ok as LRESULT;
        }
        if c.dw == 3 && c.cb >= 40 && !c.p.is_null() {
            if let Some(r) = icon_rect(std::slice::from_raw_parts(c.p, c.cb as usize)) {
                return r;
            }
        }
        // SHAppBarMessage (our own bar's work-area reservation, ABM_SETSTATE...) also goes to "Shell_TrayWnd": hand it to explorer's
        // with a timeout: a hung explorer must not freeze the bar. Without explorer's taskbar (rs-shell), answer the bar position
        // ourselves: nobody else does.
        let other = find_other("Shell_TrayWnd");
        if !other.is_null() {
            let mut r = 0usize;
            SendMessageTimeoutW(other, msg, wp, lp, SMTO_ABORTIFHUNG, 300, &mut r);
            return r as LRESULT;
        }
        if c.dw == 0 && c.cb >= 0x34 && !c.p.is_null() {
            return appbar_answer(std::slice::from_raw_parts(c.p, c.cb as usize));
        }
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

#[cfg(test)]
#[test]
fn programs_may_notify_unless_explorer_or_the_bar_knows_better() {
    assert_eq!(notify_state(0, false, false), 5);
    assert_eq!(notify_state(0, true, true), 2);
    assert_eq!(notify_state(0, false, true), 6);
    assert_eq!(notify_state(4, false, false), 4); // Explorer knows of a presentation
}
