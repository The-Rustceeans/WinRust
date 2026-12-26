//! topbar: tray (split out of main.rs; shares its items through `super::*`).
use super::*;

pub(super) mod drag;
pub(super) mod hover;
mod msg;
mod proc;
mod order;
#[cfg(test)]
mod tray_tests;

pub(crate) use drag::{
    drag_begin_bar, drag_begin_overflow, drag_cancel, drag_cancel_from_capture, drag_esc_hook,
    drag_is_active, drag_is_dragging, drag_is_dragging_bar_slot, drag_is_dragging_overflow_slot,
    drag_move, drag_release, drag_shutdown, paint_bar_overlay, paint_overflow_overlay,
};
pub(crate) use msg::window_pid;
pub(crate) use proc::{tray_px, main_icon_bounds, overflow_icon_bounds};
pub(crate) use proc::tray_proc;
pub(crate) use order::{
    tray_click, bar_idx, move_to_bar_at, demote_to_overflow_at, windows_promoted,
    chevron_shown, tray_count, tray_slot, drag_overflow, over_idx, reset_shown, toggle_shown,
};
#[cfg(test)]
pub(crate) use order::TEST_SHOW_ALL;

thread_local! {
    pub(super) static SH_MSG: Cell<u32> = const { Cell::new(0) }; // "SHELLHOOK": window events for the shell (we are the shell hook window without explorer)
    static NOTIFY: Cell<HWND> = const { Cell::new(null_mut()) }; // the host's "TrayNotifyWnd" child, as in Explorer's taskbar
    static HOST_RECT: Cell<Option<[i32; 4]>> = const { Cell::new(None) };
    static NOTIFY_RECT: Cell<Option<[i32; 4]>> = const { Cell::new(None) };
    static NOTIFY_SPAN: Cell<Option<(i32, i32, i32, bool)>> = const { Cell::new(None) }; // (apps.0, clock.1, bar_len, vertical)
    static WATCHED: Cell<u32> = const { Cell::new(0) }; // the explorer process watch_explorer waits on
    static HOST_WAIT: Cell<(u64, bool)> = const { Cell::new((0, false)) }; // host gone: give up waiting at (ms), explorer ready last tick
}

/// Records the tray span from the main bar's last paint so `sync_host` avoids recomputing `layout()` every second.
pub(crate) fn note_notify_span(apps0: i32, clock1: i32, bar_len: i32, vertical: bool) {
    NOTIFY_SPAN.set(Some((apps0, clock1, bar_len, vertical)));
}

/// Pure check: only re-raise `Shell_TrayWnd` when Explorer's taskbar is present and has jumped ahead of ours.
pub(crate) fn host_needs_raise(explorer_up: bool, first_is_host: bool) -> bool {
    explorer_up && !first_is_host
}

/// Pure check: skip `SetWindowPos` when the cached target rectangle has not changed.
pub(crate) fn rect_changed(prev: Option<[i32; 4]>, cur: [i32; 4]) -> bool {
    prev != Some(cur)
}

/// Our own Shell_TrayWnd (hidden, topmost, so apps find it before explorer's): apps register their tray icons here.
pub(super) unsafe fn create_host() {
    let (hi, tc) = (GetModuleHandleW(null()), wide("Shell_TrayWnd"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: hi, lpszClassName: tc.as_ptr(), ..zeroed() }); // again after explorer_gone: fails, the class stays
    let host = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, tc.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), hi, null());
    HOST.set(host);
    HOST_RECT.set(None);
    NOTIFY_RECT.set(None);
    HOST_HWND.store(host as isize, Relaxed);
    // The bar may run elevated while apps and explorer do not; UIPI would drop their messages to us (icon data).
    for m in [WM_COPYDATA, SET_OVERLAY, progress::SET_VALUE, progress::SET_STATE, THUMBBAR_ADD, THUMBBAR_UPDATE, THUMBBAR_SET_IMAGELIST, DESKTOP_SWIPE, SH_MSG.get()] {
        ChangeWindowMessageFilterEx(host, m, MSGFLT_ALLOW, null_mut());
    }
    // ITaskbarList::HrInit reads the task band from this property of the first Shell_TrayWnd, which is ours: without it
    // HrInit failed (E_NOTIMPL) for every app while the bar ran. DeleteTab / AddTab then come here (tray_proc).
    SetPropW(host, wide("TaskbandHWND").as_ptr(), host);
}

/// Posts EXPLORER_GONE to the bar when the process that owns explorer's taskbar `tray` ends (crash, killed, signed out).
pub(super) unsafe fn watch_explorer(bar: HWND, tray: HWND) {
    let pid = if tray.is_null() { 0 } else { window_pid(tray) };
    if pid == 0 || WATCHED.replace(pid) == pid {
        return;
    }
    use windows_sys::Win32::System::Threading::{INFINITE, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if p.is_null() {
        return;
    }
    let (p, bar) = (p as usize, bar as usize);
    let started = crate::shared::spawn(move || unsafe {
        WaitForSingleObject(p as HANDLE, INFINITE);
        CloseHandle(p as HANDLE);
        PostMessageW(bar as HWND, EXPLORER_GONE, 0, 0);
    });
    if !started {
        CloseHandle(p as HANDLE);
        WATCHED.set(0); // tried again on the next look
    }
}

/// Explorer's process ended, and Winlogon starts a new one at once. That one becomes the shell only in part when it finds
/// our Shell_TrayWnd before its own: windows opened from then on got no virtual desktop (GetWindowDesktopId failed with
/// TYPE_E_ELEMENTNOTFOUND) and showed on every desktop. Like at sign-in (wait_for_explorer), the host is gone until the new
/// Explorer is the shell with its taskbar up, or 15 s have passed; at once when no Explorer is coming (rs-shell lent it).
pub(super) unsafe fn explorer_gone(bar: HWND) {
    if CLOSING.load(Relaxed) {
        return;
    }
    WATCHED.set(0);
    argus::release(bar);
    let host = HOST.replace(null_mut());
    HOST_HWND.store(0, Relaxed);
    if host.is_null() {
        return;
    }
    DestroyWindow(host); // and its TrayNotifyWnd child
    NOTIFY.set(null_mut());
    HOST_RECT.set(None);
    NOTIFY_RECT.set(None);
    if !winrust_common::settings::explorer_comes() {
        create_host();
        announce();
        return;
    }
    HOST_WAIT.set((now_ms() + 15_000, false));
    SetTimer(bar, HOST_TIMER, 500, None);
}

/// HOST_TIMER: the host comes back once the new Explorer was ready on two ticks in a row (it may still be starting up when
/// its taskbar appears), and the apps register their icons with us again.
pub(super) unsafe fn host_back(bar: HWND) {
    if CLOSING.load(Relaxed) {
        KillTimer(bar, HOST_TIMER);
        return;
    }
    let (due, was) = HOST_WAIT.get();
    let ready = winrust_common::settings::explorer_ready();
    HOST_WAIT.set((due, ready));
    if !(ready && was) && now_ms() < due {
        return;
    }
    KillTimer(bar, HOST_TIMER);
    create_host();
    announce();
}

/// Tears down our Shell_TrayWnd host while handing the shell back to Explorer (or on exit).
pub(super) unsafe fn release_host(bar: HWND) {
    soda_music::release();
    argus::release(bar); // its original parent must still exist
    KillTimer(bar, HOST_TIMER);
    WATCHED.set(0);
    let host = HOST.replace(null_mut());
    HOST_HWND.store(0, Relaxed);
    if !host.is_null() {
        DestroyWindow(host);
    }
    NOTIFY.set(null_mut());
    HOST_RECT.set(None);
    NOTIFY_RECT.set(None);
}

/// Restores our Shell_TrayWnd host after a failed or timed-out Explorer handoff.
pub(super) unsafe fn restore_host() {
    if HOST.get().is_null() {
        create_host();
        announce();
    }
}

/// The tray part of the bar in its client coordinates: from the first tray icon to the end of the clock (`span`, along the
/// bar), across the whole bar, like Explorer's TrayNotifyWnd.
fn notify_rect(span: (i32, i32), client: RECT, vertical: bool) -> RECT {
    if vertical {
        RECT { left: client.left, top: span.0, right: client.right, bottom: span.1 }
    } else {
        RECT { left: span.0, top: client.top, right: span.1, bottom: client.bottom }
    }
}

/// Apps that place their tray menu by the taskbar window itself (the rectangle of "Shell_TrayWnd" or of its "TrayNotifyWnd"
/// child) found a hidden 0×0 window in the screen's corner and opened the menu at the top left (Logitech G Hub, #804). The
/// host stays hidden but takes the bar's rectangle, and a TrayNotifyWnd child the tray's. Once a second, with the re-raise.
pub(crate) unsafe fn sync_host() {
    let (host, bar) = (HOST.get(), BAR.load(Relaxed) as HWND);
    if host.is_null() {
        return; // gone while a new explorer starts (explorer_gone)
    }
    let (mut r, mut c) = (RECT::default(), RECT::default());
    if GetWindowRect(bar, &mut r) == 0 || GetClientRect(bar, &mut c) == 0 {
        if host_needs_raise(EXPLORER_UP.load(Relaxed), FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()) == host) {
            SetWindowPos(host, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        return;
    }
    let bar_rc = [r.left, r.top, r.right, r.bottom];
    let raise = host_needs_raise(EXPLORER_UP.load(Relaxed), FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()) == host);
    let moved = rect_changed(HOST_RECT.get(), bar_rc);
    if raise || moved {
        let zflags = if raise { SWP_NOACTIVATE } else { SWP_NOZORDER | SWP_NOACTIVATE };
        SetWindowPos(host, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, zflags);
        HOST_RECT.set(Some(bar_rc));
    }
    if NOTIFY.get().is_null() {
        let (hi, class) = (GetModuleHandleW(null()), wide("TrayNotifyWnd"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
        NOTIFY.set(CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD, 0, 0, 0, 0, host, null_mut(), hi, null()));
        NOTIFY_RECT.set(None);
        if NOTIFY.get().is_null() {
            return;
        }
    }
    let is_vert = vert();
    let bar_len = if is_vert { c.bottom } else { c.right };
    let span = match NOTIFY_SPAN.get() {
        Some((apps0, clock1, len, v)) if len == bar_len && v == is_vert => (apps0, clock1),
        _ => {
            let l = layout(bar_len);
            let s = (argus::tray_start(l.apps.0, l.sys.0), l.clock.1);
            NOTIFY_SPAN.set(Some((s.0, s.1, bar_len, is_vert)));
            s
        }
    };
    let n = notify_rect(span, c, is_vert);
    let n_rc = [n.left, n.top, n.right, n.bottom];
    if rect_changed(NOTIFY_RECT.get(), n_rc) {
        SetWindowPos(NOTIFY.get(), null_mut(), n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOZORDER | SWP_NOACTIVATE);
        NOTIFY_RECT.set(Some(n_rc));
    }
}

/// First top-level window of the class that is not our own tray host (explorer's real taskbar).
pub(crate) unsafe fn find_other(class: &str) -> HWND {
    let (c, own, mut h) = (wide(class), HOST_HWND.load(Relaxed) as HWND, null_mut());
    loop {
        h = FindWindowExW(null_mut(), h, c.as_ptr(), null());
        if h.is_null() || h != own {
            return h;
        }
    }
}

/// Explorer's taskbars: the primary first (may be null), then one per other monitor. All of them: a second monitor's taskbar
/// left visible made every tick re-hide the others, which explorer then showed again (5 Hz flicker, #252).
pub(crate) unsafe fn tray() -> Vec<HWND> {
    let (c, own, mut h, mut v) = (wide("Shell_SecondaryTrayWnd"), HOST_HWND.load(Relaxed) as HWND, null_mut(), vec![find_other("Shell_TrayWnd")]);
    loop {
        h = FindWindowExW(null_mut(), h, c.as_ptr(), null());
        if h.is_null() {
            return v;
        }
        if h != own {
            v.push(h);
        }
    }
}

/// Some apps allocate a fresh icon ID on every TaskbarCreated. Retry only missing windows (#552, #799).
unsafe extern "system" fn ask_missing(h: HWND, msg: LPARAM) -> i32 {
    if argus::keep_control(h) { return 1; }
    if !TAPPS.with_borrow(|t| t.iter().any(|x| x.hwnd == h && x.pid == window_pid(h))) {
        PostMessageW(h, msg as u32, 0, 0);
    }
    1
}

// Neither HWND_BROADCAST nor EnumWindows reaches a message-only tray owner.
fn message_windows() -> impl Iterator<Item = HWND> {
    let mut h = null_mut();
    std::iter::from_fn(move || {
        h = unsafe { FindWindowExW(HWND_MESSAGE, h, null(), null()) };
        (!h.is_null()).then_some(h)
    })
}

pub(crate) unsafe fn announce() {
    let msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
    if msg == 0 { return; }
    let all = HOST.get().is_null() || TAPPS.with_borrow(|t| t.is_empty());
    if all {
        PostMessageW(HWND_BROADCAST, msg, 0, 0); // handing back to Explorer, or starting fresh
    } else {
        EnumWindows(Some(ask_missing), msg as LPARAM);
    }
    for h in message_windows() {
        if all {
            PostMessageW(h, msg, 0, 0);
        } else {
            ask_missing(h, msg as LPARAM);
        }
    }
}

