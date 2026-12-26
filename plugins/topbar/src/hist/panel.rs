//! Clipboard history popup lifecycle, sizing, scrolling, and paste trigger.

use super::*;
use super::clipboard::*;
use super::layout::*;
use super::wnd::proc;

pub(super) unsafe fn mk_font(px: i32, weight: i32, face: &str) -> HFONT {
    let mut lf: LOGFONTW = zeroed();
    lf.lfHeight = -crate::sc(px);
    lf.lfWeight = weight;
    lf.lfQuality = CLEARTYPE_QUALITY;
    for (dst, src) in lf.lfFaceName.iter_mut().zip(face.encode_utf16()) {
        *dst = src;
    }
    CreateFontIndirectW(&lf)
}

/// Spawns near the mouse cursor, clamped to that cursor's monitor work area (multi-monitor safe).
unsafe fn cursor_origin(pw: i32, ph: i32) -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let want_x = pt.x - pw / 2;
    let want_y = pt.y + crate::sc(14);
    if GetMonitorInfoW(mon, &mut mi) != 0 {
        clamp_to_work(want_x, want_y, pw, ph, mi.rcWork)
    } else {
        (want_x.max(8), want_y.max(8))
    }
}

pub(super) unsafe fn close_panel() {
    PANEL_HW.store(0, Ordering::SeqCst);
    if let Some(st) = PANEL.take() {
        if !st.hwnd.is_null() {
            KillTimer(st.hwnd, CLOSE_TIMER);
            DestroyWindow(st.hwnd);
        }
    }
}

/// Was a mouse button pressed since the last call? Also one already up again: a tap on a touchpad is shorter than the timer.
pub(super) unsafe fn clicked() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|b| GetAsyncKeyState(b as i32) != 0).contains(&true)
}

unsafe fn apply_window_style(hw: HWND, pw_px: i32, ph_px: i32) {
    let st = crate::style();
    let dark: i32 = (!st.light()) as i32;
    let _ = DwmSetWindowAttribute(hw, 20, &dark as *const i32 as _, 4);
    let corner: i32 = if st.square() { 1 } else { 2 }; // DWMWCP_DONOTROUND / DWMWCP_ROUND
    let dwm = DwmSetWindowAttribute(hw, 33, &corner as *const i32 as _, 4) == 0;
    if st.square() || dwm {
        SetWindowRgn(hw, null_mut(), 1);
    } else {
        SetWindowRgn(hw, CreateRoundRectRgn(0, 0, pw_px + 1, ph_px + 1, crate::sc(14), crate::sc(14)), 1);
    }
    let border = crate::pal().line;
    let _ = DwmSetWindowAttribute(hw, 34, &border as *const u32 as _, 4);
}

/// Looks again which cards are on show, and resizes the panel in place, preserving any position the user dragged it to (only clamping if growth overflows).
pub(super) unsafe fn resize_and_repaint(hw: HWND) {
    search::refilter(); // the history or the search changed: the cards on show may have
    let ph = search::with_view(|v| {
        let (_, ph) = content_and_panel_h(v);
        PANEL.with_borrow_mut(|p| {
            let Some(st) = p.as_mut() else { return };
            let ms = max_scroll(v, ph);
            st.scroll = st.scroll.clamp(0, ms);
            if v.is_empty() {
                st.sel = 0;
            } else {
                st.sel = st.sel.min(v.len() - 1);
            }
        });
        ph
    });
    let (pw_px, ph_px) = (crate::sc(PANEL_W), crate::sc(ph));
    let mut wr: RECT = zeroed();
    if GetWindowRect(hw, &mut wr) != 0 {
        let pt = POINT { x: (wr.left + wr.right) / 2, y: (wr.top + wr.bottom) / 2 };
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let (cx, cy) = clamp_to_work(wr.left, wr.top, pw_px, ph_px, mi.rcWork);
            if cx != wr.left || cy != wr.top {
                SetWindowPos(hw, HWND_TOPMOST, cx, cy, pw_px, ph_px, SWP_NOACTIVATE);
            } else {
                SetWindowPos(hw, HWND_TOPMOST, 0, 0, pw_px, ph_px, SWP_NOMOVE | SWP_NOACTIVATE);
            }
        } else {
            SetWindowPos(hw, HWND_TOPMOST, 0, 0, pw_px, ph_px, SWP_NOMOVE | SWP_NOACTIVATE);
        }
    } else {
        SetWindowPos(hw, HWND_TOPMOST, 0, 0, pw_px, ph_px, SWP_NOMOVE | SWP_NOACTIVATE);
    }
    apply_window_style(hw, pw_px, ph_px);
    InvalidateRect(hw, null(), 0);
}

pub(super) unsafe fn ensure_visible(sel: usize) {
    search::with_view(|v| {
        let spans = card_spans(v);
        let Some(&(top, bottom)) = spans.get(sel) else { return };
        let (_, ph) = content_and_panel_h(v);
        let view_h = ph - HEAD_H;
        let ms = max_scroll(v, ph);
        PANEL.with_borrow_mut(|p| {
            let Some(st) = p.as_mut() else { return };
            if top < st.scroll {
                st.scroll = top.max(0);
            } else if bottom > st.scroll + view_h {
                st.scroll = (bottom - view_h).clamp(0, ms);
            }
        });
    });
}

pub(super) unsafe fn paste_index(idx: usize) {
    let picked = HIST.with_borrow(|v| v.get(idx).cloned());
    let ctx = PANEL.with_borrow(|p| p.as_ref().map(|s| (s.bar, s.target)));
    close_panel();
    if let (Some(entry), Some((bar, target))) = (picked, ctx) {
        if set_entry(bar, &entry) {
            if !target.is_null() {
                crate::force_fg(target);
                crate::keys(&[VK_CONTROL, b'V' as u16]);
            }
            HIST.with_borrow_mut(|v| store::push(v, entry.content)); // the newest again: `on_update` leaves our own copy alone
        }
    }
}

/// Win+V: opens (or toggles closed) the Windows 11-style clipboard history panel near the mouse cursor.
pub unsafe fn show(bar: HWND, _cx: i32) {
    if PANEL.with_borrow(|p| p.is_some()) {
        close_panel();
        return;
    }
    let target = GetForegroundWindow();
    let hi = GetModuleHandleW(null());
    let cls = crate::wide("WinRustClipboard");
    if !CLASS_READY.replace(true) {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hi,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
    }
    let shown = HIST.with_borrow(|v| search::visible(v, ""));
    let (_, ph) = HIST.with_borrow(|v| content_and_panel_h(v));
    let (pw_px, ph_px) = (crate::sc(PANEL_W), crate::sc(ph));
    let (x, y) = cursor_origin(pw_px, ph_px);
    let hw = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        cls.as_ptr(),
        null(),
        WS_POPUP | WS_CLIPCHILDREN,
        x,
        y,
        pw_px,
        ph_px,
        null_mut(),
        null_mut(),
        hi,
        null(),
    );
    if hw.is_null() {
        return;
    }
    apply_window_style(hw, pw_px, ph_px);

    PANEL.set(Some(PanelState { hwnd: hw, bar, target, scroll: 0, sel: 0, hover: None, tracking: false, dragging: false, query: String::new(), shown }));
    PANEL_HW.store(hw as isize, Ordering::SeqCst);
    ShowWindow(hw, SW_SHOWNOACTIVATE); // never take the foreground: Start (or any input window) stays active
    clicked(); // forget the clicks before
    SetTimer(hw, CLOSE_TIMER, 30, None); // a no-activate panel gets no WA_INACTIVE: watch outside clicks instead
    InvalidateRect(hw, null(), 0);
}

