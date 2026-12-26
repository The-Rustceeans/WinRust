#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::nav_pins::NAV;
use super::timer_precise;
use super::WM_MOUSELEAVE;
use std::path::Path;
use windows_sys::Win32::{UI::Input::KeyboardAndMouse::{TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent}};
use winrust_common::backbuf::BackBuffer;
use crate::wm::WM_UI;

pub(crate) unsafe fn paint_nav(hwnd: HWND) {
    nav_scroll(hwnd, 0); // the window grew or a drive left: back inside the list
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    thread_local!(static FRAME: BackBuffer = const { BackBuffer::new() });
    let dc = FRAME.with(|f| f.get(wdc, cr.right, cr.bottom));
    if dc.is_null() { EndPaint(hwnd, &ps); return; }
    BUSY.set(false);
    let bg = CreateSolidBrush(pal().bg);
    FillRect(dc, &cr, bg);
    DeleteObject(bg);
    winrust_common::style::backdrop(dc, cr, sc(100) as f32 / 100.0);
    SetBkMode(dc, TRANSPARENT as i32);
    let (f_txt, f_head, f_glyph, f_small) = (kept_font(13, 400, ui_face()) as HFONT, kept_font(12, 600, ui_face()) as HFONT, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT, kept_font(11, 400, ui_face()) as HFONT);
    let f_pin = kept_font(11, 400, winrust_common::style::icon_face()) as HFONT;
    let of = SelectObject(dc, f_txt);
    // where we are = the deepest item that contains the current folder
    let cur = if recent() { RECENT.into() } else { ST.with(|c| c.try_borrow().ok().map(|s| s.dir.to_string_lossy().to_lowercase())).unwrap_or_default() };
    let dragged = NAVDRAG.get().filter(|d| d.2).map(|d| d.0);
    let drag_sec = dragged.and_then(drag_range);
    let hot = dragged.map_or(NAVHOT.get(), |d| d as i32); // the dragged item stays lit
    let pin_hot = NAVPINHOT.get();
    // where a dragged pin or favorite would land: a line in that gap
    let gap = NAVGAP.get().filter(|_| drag_sec.is_some());
    let gap_line = |dc: HDC, y: i32| fill(dc, rc(sc(24), y - sc(1), cr.right - sc(24), y + sc(1)), pal().accent, sc(1));
    let spacing = compact::cur();
    let right = cr.right - sc(8) - nav_bar::room(&cr); // where the rows end
    NAV.with_borrow(|n| {
        let here = n.iter().enumerate().filter(|(_, it)| !it.path.as_os_str().is_empty() && is_inside(&cur, &it.path.to_string_lossy().to_lowercase())).max_by_key(|(_, it)| (it.path.as_os_str().len(), it.glyph != FAVORITE_GLYPH)).map(|(i, _)| i);
        let mut y = sc(8) - NAVSCROLL.get();
        for (i, it) in n.iter().enumerate() {
            if it.path.as_os_str().is_empty() {
                paint_heading(dc, it, i, y, right, hot, pin_hot, f_head, f_glyph);
                y += sc(spacing.nav_head);
                continue;
            }
            let hgt = nav_h(it);
            let r = rc(sc(8), y, right, y + hgt);
            let (th, ta) = (hv(5000 + i as i32, hot == i as i32), hv(6000 + i as i32, here == Some(i)));
            let p = press_t(5000 + i as i32);
            if th.max(ta) > 0.01 || p > 0.0 { fill(dc, r, mix(mix(mix(pal().bg, pal().hover, th), pal().active, ta), pal().accent, 0.3 * p), sc(10)); }
            if ta > 0.01 { fill(dc, rc(r.left, y + sc(10), r.left + sc(3), y + hgt - sc(10)), mix(pal().active, pal().accent, ta), sc(3)); }
            let label = labels::color(&it.path);
            let inset = if it.glyph == FAVORITE_GLYPH { sc(12) } else { 0 }; // below "Favorites"
            let line = rc(r.left + inset, y, r.right, y + sc(spacing.nav_row)); // the title line (a drive has its usage bar below it)
            // a drive shows its own coloured icon, as in Explorer; other rows theirs when that is switched on, else a glyph
            let own = DRIVES.with_borrow(|d| d.iter().find(|d| Path::new(&d.root) == it.path).map(drive_icon));
            let icon = own.unwrap_or_else(|| if inset > 0 { -1 } else { nav_icons::icon(&it.path) });
            let himl = if icon >= 0 { small_icons() } else { 0 };
            if himl != 0 {
                let (mut iw, mut ih) = (0, 0);
                ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
                ImageList_Draw(himl as _, icon, dc, line.left + sc(25) - iw / 2, (line.top + line.bottom - ih) / 2, ILD_TRANSPARENT);
            } else {
                SelectObject(dc, f_glyph);
                let ink = label.filter(|_| inset > 0).unwrap_or_else(|| mix(pal().dim, pal().accent, ta));
                text(dc, it.glyph, rc(line.left + sc(10), line.top, line.left + sc(40), line.bottom), ink, DT_CENTER);
            }
            SelectObject(dc, f_txt);
            let mut end = r.right - sc(8);
            if own.is_none() && icon >= 0 && is_pin(i) {
                // its icon no longer says that it is pinned: a small pin at the end does, as in Explorer
                SelectObject(dc, f_pin);
                text(dc, "\u{E840}", rc(end - sc(16), line.top, end, line.bottom), pal().dim, DT_CENTER);
                SelectObject(dc, f_txt);
                end -= sc(18);
            }
            if let Some(c) = label.filter(|_| inset == 0) { spot(dc, end - sc(8), (line.top + line.bottom) / 2, c); end -= sc(18); }
            text(dc, &it.title, rc(line.left + sc(48), line.top, end, line.bottom), mix(pal().dim, pal().text, ta.max(th)), DT_LEFT);
            if let Some(drive) = it.cap {
                let bar = rc(r.left + sc(48), y + sc(spacing.nav_bar), r.right - sc(14), y + sc(spacing.nav_bar + 4));
                usage_bar(dc, bar, pal().bg, drive);
                SelectObject(dc, f_small);
                text(dc, &free_text(drive), rc(bar.left, bar.bottom + sc(1), r.right - sc(8), y + hgt - sc(2)), pal().dim, DT_LEFT);
            }
            if let Some(ref sec) = drag_sec {
                if sec.contains(&i) && gap == Some(i - sec.start) { gap_line(dc, y); }
                if sec.contains(&i) && gap == Some(i + 1 - sec.start) && i + 1 == sec.end { gap_line(dc, y + hgt); } // below the last item
            }
            y += hgt;
        }
    });
    nav_bar::paint(dc, &cr);
    let grip = hv(4999, NAV_DRAG.get().is_some() || NAV_GRIP_HOT.get());
    let gw = if grip > 0.05 { sc(2).max(2) } else { 1 };
    fill(dc, rc(cr.right - gw, 0, cr.right, cr.bottom), mix(pal().line, pal().accent, grip), 0); // hairline/splitter between the pane and the list
    FRAME.with(|f| f.show(wdc, &cr));
    SelectObject(dc, of);
    if BUSY.get() { winrust_common::frames::next(hwnd, 4); } else { KillTimer(hwnd, 4); }
    EndPaint(hwnd, &ps);
}

pub(crate) unsafe fn stop_nav_anim(h: HWND) {
    NAV_ANIM_T.set(0);
    if NAV_ANIM_ON.replace(false) {
        KillTimer(h, 5);
        timer_precise(false);
    }
}

pub(crate) unsafe fn step_nav_anim(h: HWND) {
    let t = now();
    let prev = NAV_ANIM_T.replace(t);
    let dt = if prev == 0 { 0.008 } else { ((t.saturating_sub(prev)) as f32 / 1000.0).clamp(0.002, 0.05) };
    let target = nav_w_cur() as f32;
    let cur = nav_w_vis();
    let diff = target - cur;
    if diff.abs() <= 0.6 {
        NAV_W_VIS.set(target);
        stop_nav_anim(h);
    } else {
        let alpha = 1.0 - (-dt * 42.0).exp();
        NAV_W_VIS.set(cur + diff * alpha);
        winrust_common::frames::next(h, 5);
    }
    let mut pr: RECT = std::mem::zeroed();
    GetClientRect(GetParent(h), &mut pr);
    layout_nav_and_list(pr.right, pr.bottom);
}

pub unsafe extern "system" fn nav_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let x = (lp & 0xFFFF) as i16 as i32;
    let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
    match m {
        WM_PAINT => paint_nav(h),
        WM_ERASEBKGND => return 1,
        WM_DESTROY => stop_nav_anim(h),
        WM_TIMER if wp == 4 => { InvalidateRect(h, ptr::null(), 0); }
        WM_TIMER if wp == 5 => step_nav_anim(h),
        WM_SETCURSOR => {
            if (lp & 0xFFFF) as u32 == HTCLIENT {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                ScreenToClient(h, &mut pt);
                if NAV_DRAG.get().is_some() || nav_on_grip(h, pt.x) {
                    SetCursor(LoadCursorW(ptr::null_mut(), IDC_SIZEWE));
                    return 1;
                }
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_MOUSEMOVE => {
            if let Some((start_x, start_w)) = NAV_DRAG.get() {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                let mut pr: RECT = std::mem::zeroed();
                GetClientRect(GetParent(h), &mut pr);
                let new_w = ((start_w + (pt.x - start_x)) as f32 / SCALE.get().max(0.01)).round() as i32;
                let clamped = clamp_nav_w(new_w, pr.right, SCALE.get());
                if NAV_W_CUR.replace(clamped) != clamped && !NAV_ANIM_ON.replace(true) {
                    timer_precise(true);
                    NAV_ANIM_T.set(now());
                    SetTimer(h, 5, 8, None);
                    step_nav_anim(h);
                }
                return 0;
            }
            if nav_bar::drag(h, y) { return 0; }
            let grip = NAVDRAG.get().is_none() && nav_on_grip(h, x);
            let bar = nav_bar::point(h, NAVDRAG.get().is_none() && nav_bar::hit(h, x));
            let k = if grip || bar { -1 } else { nav_row_at(y).map_or(-1, |i| i as i32) };
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if NAVHOT.replace(k) != k || NAV_GRIP_HOT.replace(grip) != grip { InvalidateRect(h, ptr::null(), 0); }
            // a pressed pin or favorite that moves past the drag distance is being dragged to another place in its list
            if let Some((i, y0, moving)) = NAVDRAG.get() {
                if moving || (y - y0).abs() >= GetSystemMetrics(SM_CYDRAG) {
                    NAVDRAG.set(Some((i, y0, true)));
                    let gap = in_pane(h, x).then(|| drag_range(i).map(|r| drag_gap(y, r))).flatten(); // off the pane: no gap, a release there cancels
                    if NAVGAP.replace(gap) != gap || !moving { InvalidateRect(h, ptr::null(), 0); }
                }
            }
        }
        WM_MOUSELEAVE => {
            NAVHOT.set(-1);
            NAV_GRIP_HOT.set(false);
            nav_bar::point(h, false);
            InvalidateRect(h, ptr::null(), 0);
        }
        // one wheel notch (120) = two rows
        WM_MOUSEWHEEL => {
            nav_scroll(h, -i32::from((wp >> 16) as u16 as i16) * sc(compact::cur().nav_row * 2) / 120);
            if let Some((i, _, true)) = NAVDRAG.get() {
                // the rows moved under a dragged item: its gap follows (the wheel gives screen coordinates)
                let mut pt = POINT { x, y };
                ScreenToClient(h, &mut pt);
                NAVGAP.set(in_pane(h, pt.x).then(|| drag_range(i).map(|r| drag_gap(pt.y, r))).flatten());
                InvalidateRect(h, ptr::null(), 0);
            }
        }
        winrust_common::touch::WM_GESTURENOTIFY => {
            winrust_common::touch::allow_vertical_pan(h);
            return DefWindowProcW(h, m, wp, lp);
        }
        winrust_common::touch::WM_GESTURE => {
            if let Some(dy) = winrust_common::touch::vertical_pan(h, lp) {
                if dy != 0 { nav_scroll(h, dy); }
                return 0;
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_RBUTTONUP => {
            if NAV_DRAG.get().is_none() && !nav_on_grip(h, x) && !nav_bar::hit(h, x) {
                if let Some((i, path)) = nav_at(y).filter(|(_, p)| !command_row(p)) {
                    let mut at = POINT { x, y };
                    ClientToScreen(h, &mut at);
                    crate::nav_menu(GetParent(h), path, (FIRST_PIN..FIRST_PIN + PIN_COUNT.get()).contains(&i), i, at);
                }
            }
        }
        WM_MBUTTONDOWN => {
            if NAV_DRAG.get().is_none() && NAVDRAG.get().is_none() && !nav_on_grip(h, x) && !nav_bar::hit(h, x) {
                if let Some((i, _)) = nav_at(y).filter(|(_, p)| can_open_nav_in_tab(p)) {
                    PRESS.set((5000 + i as i32, now()));
                    InvalidateRect(h, ptr::null(), 0);
                    PostMessageW(GetParent(h), WM_UI, 30, i as isize);
                }
            }
        }
        WM_LBUTTONDOWN => {
            if nav_on_grip(h, x) {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(h, &mut cr);
                NAV_DRAG.set(Some((pt.x, cr.right)));
                SetCapture(h);
                SetCursor(LoadCursorW(ptr::null_mut(), IDC_SIZEWE));
                InvalidateRect(h, ptr::null(), 0);
            } else if nav_bar::hit(h, x) {
                nav_bar::press(h, y);
            } else if let Some(i) = nav_row_at(y) {
                if let Some(sec) = NAV.with_borrow(|n| n.get(i).and_then(|it| it.sec)) {
                    set_section_folded(sec, !section_folded(sec));
                    NAVHOT.set(-1);
                    nav_refresh();
                } else {
                    PRESS.set((5000 + i as i32, now()));
                    InvalidateRect(h, ptr::null(), 0);
                    if drag_range(i).is_some() {
                        // a pin or favorite can be dragged to another place: it opens on the release unless it moved
                        NAVDRAG.set(Some((i, y, false)));
                        SetCapture(h);
                    } else {
                        PostMessageW(GetParent(h), WM_UI, 20, i as isize);
                    }
                }
            }
        }
        WM_LBUTTONUP => {
            if nav_bar::release(h) { return 0; }
            if NAV_DRAG.take().is_some() {
                ReleaseCapture();
                places::save_nav_w(nav_w_cur());
                InvalidateRect(h, ptr::null(), 0);
            } else if let Some((i, _, moving)) = NAVDRAG.take() {
                finish_nav_drag(h, x, y, i, moving);
            }
        }
        // the capture went elsewhere (Alt+Tab, a popup): the drag is called off
        WM_CAPTURECHANGED => {
            nav_bar::forget();
            if NAV_DRAG.take().is_some() {
                places::save_nav_w(nav_w_cur());
                InvalidateRect(h, ptr::null(), 0);
            }
            if NAVDRAG.take().is_some() {
                NAVGAP.set(None);
                InvalidateRect(h, ptr::null(), 0);
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// `dir` is `root` or a folder below it (both in lower case): `c:\work2` is not inside `c:\work`.
pub(crate) fn is_inside(dir: &str, root: &str) -> bool {
    dir.strip_prefix(root).is_some_and(|rest| rest.is_empty() || root.ends_with('\\') || rest.starts_with('\\'))
}
