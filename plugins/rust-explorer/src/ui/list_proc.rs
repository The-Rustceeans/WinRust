#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::WM_MOUSELEAVE;
use windows_sys::Win32::{UI::Input::KeyboardAndMouse::{TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent}};

/// The list row under the pointer (-1: none), kept by the list's subclass.
pub fn row_hot() -> isize { ROWHOT.get() }

/// Repaints one row (hover moved on or off it).
pub(crate) unsafe fn redraw_row(list: HWND, i: isize) {
    if i < 0 { return; }
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, i as usize, &mut r as *mut _ as isize) != 0 {
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(list, &mut cr);
        InvalidateRect(list, &rc(0, r.top, cr.right, r.bottom), 0);
    }
}

/// The wheel during a margin drag: the box stays anchored to the row it started at and takes the rows scrolled past.
unsafe fn wheel_in_drag(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let first = || {
        let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
        (SendMessageW(h, LVM_GETITEMRECT, 0, &mut r as *mut _ as isize) != 0).then_some(r.top)
    };
    let before = first();
    let result = DefSubclassProc(h, WM_MOUSEWHEEL, wp, lp);
    if let (Some(from), Some(to)) = (before, first()) {
        let cur = MARQUEE.with_borrow_mut(|m| m.as_mut().map(|m| { m.start.y += to - from; m.cur }));
        if let Some(pt) = cur { move_margin_drag(h, pt); }
        InvalidateRect(h, ptr::null(), 0); // the scroll moved the box's old picture along
    }
    result
}

#[derive(Clone, Copy, Default)]
struct EmptyClick { hwnd: isize, at: Option<u32>, x: i32, y: i32 }

impl EmptyClick {
    /// Tracks taps on empty space: true when a single click (in single-click mode) or the second click within the
    /// double-click time and rectangle should navigate up one folder.
    fn step(&mut self, hwnd: isize, now: u32, x: i32, y: i32, dbl_ms: u32, dx: i32, dy: i32, single_click: bool) -> bool {
        if single_click { *self = Self::default(); return true; }
        let matched = self.hwnd == hwnd
            && self.at.is_some_and(|at| now.wrapping_sub(at) <= dbl_ms)
            && (self.x - x).abs() <= dx && (self.y - y).abs() <= dy;
        *self = if matched { Self::default() } else { Self { hwnd, at: Some(now), x, y } };
        matched
    }
}

thread_local!(static EMPTY_CLICK: Cell<EmptyClick> = const { Cell::new(EmptyClick { hwnd: 0, at: None, x: 0, y: 0 }) });
thread_local!(static IN_GROUPED_MARGIN_PRESS: Cell<bool> = const { Cell::new(false) });

/// True while `grouped_margin_press` is forwarding `WM_LBUTTONDOWN` to the grouped icon list.
pub(crate) fn in_grouped_margin_press() -> bool { IN_GROUPED_MARGIN_PRESS.get() }

/// Whether a non-drag empty-space click in a folder list may navigate up one folder level.
pub(crate) fn should_empty_click_go_up(desktop: bool, touch: bool, on_item: bool, on_heading: bool) -> bool {
    !desktop && !touch && !on_item && !on_heading
}

/// Whether an empty-space double-click in a folder list should navigate up one folder level.
pub(crate) fn should_empty_dblclick_go_up(desktop: bool, touch: bool, single_click: bool, on_item: bool, on_heading: bool) -> bool {
    !single_click && should_empty_click_go_up(desktop, touch, on_item, on_heading)
}

unsafe fn hit_item(list: HWND, pt: POINT) -> bool {
    let mut ht: LVHITTESTINFO = std::mem::zeroed();
    ht.pt = pt;
    SendMessageW(list, LVM_HITTEST, 0, &mut ht as *mut _ as isize) >= 0
}

fn is_touch() -> bool {
    unsafe { GetMessageExtraInfo() as u32 & 0xFFFF_FF00 == 0xFF51_5700 } // MI_WP_SIGNATURE: a pen or a finger
}

fn reset_empty_click() { EMPTY_CLICK.set(EmptyClick::default()); }

fn record_empty_click(h: HWND, pt: POINT, single_click: bool) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    let (dx, dy, dbl_ms, now) = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK) / 2, GetSystemMetrics(SM_CYDOUBLECLK) / 2, GetDoubleClickTime(), GetMessageTime() as u32) };
    let mut state = EMPTY_CLICK.get();
    let fire = state.step(h as isize, now, pt.x, pt.y, dbl_ms, dx, dy, single_click);
    EMPTY_CLICK.set(state);
    fire
}

/// A press on empty space ended at `pt` without a drag: a double click there (one click in single-click mode) goes up one
/// folder, like QTTabBar (#139). The strip around a card still belongs to its item and does not count, nor does a finger,
/// whose double taps land there by accident (#1292).
unsafe fn empty_click(h: HWND, pt: POINT) {
    let near = |x: i32, y: i32| (x - pt.x).abs() <= GetSystemMetrics(SM_CXDOUBLECLK) / 2 && (y - pt.y).abs() <= GetSystemMetrics(SM_CYDOUBLECLK) / 2;
    if !MARQUEE.with_borrow(|m| m.as_ref().is_some_and(|m| near(m.start.x, m.start.y))) { return; }
    if should_empty_click_go_up(desk(), is_touch(), hit_item(h, pt), false) && record_empty_click(h, pt, crate::actions::single_click()) {
        PostMessageW(GetParent(h), WM_NAV, 4, 0);
    }
}

unsafe fn grouped_margin_release_goes_up(list: HWND, pt: POINT, end: POINT, desktop: bool, touch: bool, single_click: bool) -> bool {
    let near = (end.x - pt.x).abs() <= GetSystemMetrics(SM_CXDOUBLECLK) / 2 && (end.y - pt.y).abs() <= GetSystemMetrics(SM_CYDOUBLECLK) / 2;
    let on_item = hit_item(list, pt) || hit_item(list, end);
    let on_heading = heading_at(list, pt.x, pt.y).is_some() || heading_at(list, end.x, end.y).is_some();
    near && should_empty_click_go_up(desktop, touch, on_item, on_heading) && record_empty_click(list, end, single_click)
}

/// Margin press forwarded to the grouped icon list: SysListView32 handles rubber-band selection in a modal loop; if the
/// press ended without dragging, a double click (or one click in single-click mode) in the margin goes up one folder (#2715).
pub(crate) unsafe fn grouped_margin_press(list: HWND, wp: WPARAM, l: isize, pt: POINT) {
    let touch = is_touch();
    struct Guard(bool);
    impl Drop for Guard { fn drop(&mut self) { IN_GROUPED_MARGIN_PRESS.set(self.0); } }
    let guard = Guard(IN_GROUPED_MARGIN_PRESS.replace(true));
    SendMessageW(list, WM_LBUTTONDOWN, wp | 1, l);
    drop(guard);
    if !ST.with(|c| c.try_borrow().is_ok_and(|st| st.grouped_icons && st.glist == list)) { return; }
    let mut end: POINT = std::mem::zeroed();
    if GetCursorPos(&mut end) == 0 { return; }
    ScreenToClient(list, &mut end);
    if grouped_margin_release_goes_up(list, pt, end, desk(), touch, crate::actions::single_click()) {
        PostMessageW(GetParent(list), WM_NAV, 4, 0);
    }
}

/// Column header, drawn by hand: bar colour, white / dim title, a sort arrow on the sorted column. The header reports its
/// custom draw to its parent, the list, so the hook sits on the list.
pub(crate) unsafe extern "system" fn list_sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if m == WM_PAINT && viewmode::compact_icon() { crate::listing::small_columns(h); } // a new size reset them some messages ago
    if matches!(m, LVM_SETITEMCOUNT | WM_NCHITTEST) && ST.with(|c| c.try_borrow().is_ok_and(|s| s.main_list == h || s.glist == h)) {
        if m == LVM_SETITEMCOUNT {
            smooth_scroll::cancel(h);
            reset_empty_click();
            if marquee_active(h) { finish_margin_drag(h, true, None); }
        }
        let result = DefSubclassProc(h, m, wp, lp);
        if m == LVM_SETITEMCOUNT {
            crate::listing::small_columns(h); // a new row count resets them
            if SendMessageW(h, LVM_GETVIEW, 0, 0) == LV_VIEW_DETAILS as isize { fit_browser_columns(h); } // the new row count may have added or removed the scrollbar
        } else if result == HTCLIENT as isize {
            // Margins do not belong to a row: they pass through to the window, which starts the margin drag or opens
            // the folder menu. The grouped icon view keeps the right margin only.
            let mut pt = POINT { x: lp as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(h, &mut pt);
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            if custom_rows(h) {
                if !point_on_row(h, cr, pt) { return HTTRANSPARENT as isize; }
            } else if grid_view(h) {
                if !point_on_grid(h, cr, pt) { return HTTRANSPARENT as isize; }
            } else if pt.x >= columns_right(cr.right) { return HTTRANSPARENT as isize; }
        }
        return result;
    }
    if m == WM_TIMER && wp == smooth_scroll::SMOOTH_TIMER { smooth_scroll::on_timer(h); return 0; }
    if matches!(m, WM_DESTROY | WM_VSCROLL | WM_KEYDOWN | WM_LBUTTONDOWN) { smooth_scroll::cancel(h); }
    if m == WM_MOUSEWHEEL && marquee_active(h) { smooth_scroll::cancel(h); return wheel_in_drag(h, wp, lp); }
    if m == WM_MOUSEWHEEL && smooth_scroll::on_wheel(h, wp) { return 0; }
    if (m == WM_MOUSEMOVE || m == WM_LBUTTONUP || m == WM_CAPTURECHANGED) && marquee_active(h) {
        let pt = POINT { x: lp as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
        match m {
            WM_MOUSEMOVE => { move_margin_drag(h, pt); }
            WM_LBUTTONUP => { empty_click(h, pt); finish_margin_drag(h, true, Some(pt)); }
            _ => { finish_margin_drag(h, false, None); }
        }
        return 0;
    }
    if m == WM_ERASEBKGND && NAV_DRAG.get().is_some() {
        return 1; // LVS_EX_DOUBLEBUFFER paints the full background; skipping erase eliminates resize flicker
    }
    if m == WM_STYLECHANGING && wp == GWL_STYLE as usize && NAV_DRAG.get().is_some() {
        (*(lp as *mut STYLESTRUCT)).styleNew &= !WS_HSCROLL;
    }
    if m == WM_CTLCOLOREDIT {
        let dc = wp as HDC;
        SetTextColor(dc, pal().text);
        SetBkColor(dc, pill());
        if BRUSH.get() == 0 { BRUSH.set(CreateSolidBrush(pill()) as isize); }
        return BRUSH.get();
    }
    if matches!(m, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) && checks::press(h, POINT { x: lp as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 }) { return 0; }
    if m == WM_LBUTTONDOWN || m == WM_LBUTTONDBLCLK || m == WM_LBUTTONUP {
        // grouped icon view: a date heading (chevron, name or the rest of its band) folds its group on one click
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
        if ST.with(|c| c.try_borrow().is_ok_and(|st| st.grouped_icons && st.glist == h)) {
            if let Some(b) = heading_at(h, x, y) {
                if m == WM_LBUTTONDOWN { SetFocus(h); toggle_icon_group(h, b); }
                return 0; // the second press of a double click must not fold it back
            }
        }
        // touch double-taps in margins/gaps can still reach SysListView32; ignore if outside every card (#1292)
        if m == WM_LBUTTONDBLCLK {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            let pt = POINT { x, y };
            let grouped = ST.with(|c| c.try_borrow().is_ok_and(|st| st.grouped_icons && st.glist == h));
            let miss = if custom_rows(h) {
                !point_on_row(h, cr, pt)
            } else if grid_view(h) {
                !point_on_grid(h, cr, pt)
            } else if grouped {
                let mut ht: LVHITTESTINFO = std::mem::zeroed();
                ht.pt = pt;
                SendMessageW(h, LVM_HITTEST, 0, &mut ht as *mut _ as isize) < 0
            } else {
                false
            };
            if miss {
                if grouped && should_empty_dblclick_go_up(desk(), is_touch(), crate::actions::single_click(), false, false) {
                    PostMessageW(GetParent(h), WM_NAV, 4, 0);
                }
                return 0;
            }
        }
    }
    if m == WM_MOUSEMOVE {
        // hover row for list_draw
        let mut ht: LVHITTESTINFO = std::mem::zeroed();
        let (mx, my) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
        let pt = POINT { x: mx, y: my };
        ht.pt = pt;
        let mut i = SendMessageW(h, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
        if custom_rows(h) {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            if !point_on_row(h, cr, pt) { i = -1; } // the space around the cards is margin, not a row
        }
        let old = ROWHOT.replace(i);
        let mut moved = old != i;
        if moved {
            redraw_row(h, old);
            redraw_row(h, i);
        }
        // date heading under the pointer in the grouped icon view (same soft highlight as the details headings)
        let hb = if ST.with(|c| c.try_borrow().is_ok_and(|st| st.grouped_icons && st.glist == h)) { heading_at(h, mx, my).map_or(-1, |b| b as isize) } else { -1 };
        if HDRHOT.replace(hb) != hb {
            moved = true;
            InvalidateRect(h, ptr::null(), 0);
        }
        if moved {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
        }
    } else if m == WM_MOUSELEAVE {
        redraw_row(h, ROWHOT.replace(-1));
        if HDRHOT.replace(-1) != -1 { InvalidateRect(h, ptr::null(), 0); }
    } else if m == WM_SETFOCUS || m == WM_KILLFOCUS {
        InvalidateRect(h, ptr::null(), 0); // the selection is accent-coloured only while the list has the focus
    }
    if m == WM_NOTIFY {
        let nm = &*(lp as *const NMCUSTOMDRAW);
        let hdr = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
        if nm.hdr.hwndFrom == hdr && nm.hdr.code == NM_CUSTOMDRAW {
            return match nm.dwDrawStage {
                CDDS_PREPAINT => {
                    fill_rect_solid(nm.hdc, &nm.rc, pal().bg); // the bar behind the columns too
                    CDRF_NOTIFYITEMDRAW as isize
                }
                CDDS_ITEMPREPAINT => {
                    let (dc, r, i) = (nm.hdc, nm.rc, nm.dwItemSpec);
                    fill_rect_solid(dc, &r, pal().bg);
                    fill(dc, rc(r.right - 1, r.top + sc(8), r.right, r.bottom - sc(8)), pal().line, 0);
                    let mut buf = [0u16; 128];
                    let mut it: HDITEMW = std::mem::zeroed();
                    it.mask = HDI_TEXT;
                    it.pszText = buf.as_mut_ptr();
                    it.cchTextMax = 128;
                    SendMessageW(hdr, HDM_GETITEMW, i, &mut it as *mut _ as isize);
                    let drives = ST.with(|s| s.try_borrow().is_ok_and(|s| this_pc(&s.dir))) && !searching();
                    let sorted = !drives && SORT_COL.load(Relaxed) == i;
                    let arrow = if !sorted { "" } else if SORT_ASC.load(Relaxed) { "  \u{2191}" } else { "  \u{2193}" };
                    let f = kept_font(13, if sorted { 600 } else { 400 }, ui_face()) as HFONT;
                    let of = SelectObject(dc, f);
                    SetBkMode(dc, TRANSPARENT as i32);
                    let all = if i == 0 { checks::all_box(r) } else { None };
                    if let Some(b) = all { checks::draw(dc, b, checks::all_marked(h)); }
                    let left = all.map_or(r.left + sc(10), |b| b.right + sc(8));
                    text(dc, &format!("{}{arrow}", wstr(buf.as_ptr())), rc(left, r.top, r.right - sc(12), r.bottom), if sorted { pal().text } else { pal().dim }, DT_LEFT);
                    SelectObject(dc, of);
                    CDRF_SKIPDEFAULT as isize
                }
                _ => 0,
            };
        }
    }
    if m == WM_LBUTTONDOWN {
        if let Some(res) = range_sel::on_lbutton_down(h, wp, lp) { return res; }
    }
    if m == WM_KEYDOWN {
        if let Some(res) = range_sel::on_key_down(h, wp, lp) { return res; }
    }
    DefSubclassProc(h, m, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_dblclick_navigates_up_only_for_mouse_on_folder_empty_space() {
        assert!(should_empty_dblclick_go_up(false, false, false, false, false));
        assert!(!should_empty_dblclick_go_up(true, false, false, false, false), "desktop must not go up");
        assert!(!should_empty_dblclick_go_up(false, true, false, false, false), "touch double-tap must not go up (#1292)");
        assert!(!should_empty_dblclick_go_up(false, false, true, false, false), "single-click mode already went up on first click");
        assert!(!should_empty_dblclick_go_up(false, false, false, true, false), "double-click on item opens it");
        assert!(!should_empty_dblclick_go_up(false, false, false, false, true), "double-click on group heading must not go up");
    }

    #[test]
    fn empty_click_tracks_double_clicks_wraparound_and_single_click_mode() {
        let mut s = EmptyClick::default();
        assert!(!s.step(1, 100, 50, 80, 500, 2, 2, false));
        assert!(s.step(1, 350, 52, 79, 500, 2, 2, false), "second click within time and distance goes up");
        assert!(!s.step(1, 400, 52, 79, 500, 2, 2, false), "third click starts a new pair");
        assert!(!s.step(1, 901, 52, 79, 500, 2, 2, false), "too slow");
        assert!(!s.step(1, 950, 60, 79, 500, 2, 2, false), "too far horizontally");
        assert!(!s.step(2, 960, 60, 79, 500, 2, 2, false), "different list hwnd");
        // 32-bit tick wraparound including tick 0
        s = EmptyClick::default();
        assert!(!s.step(1, u32::MAX - 10, 10, 20, 500, 2, 2, false));
        assert!(s.step(1, 20, 10, 20, 500, 2, 2, false));
        assert!(!s.step(1, 0, 10, 20, 500, 2, 2, false));
        assert!(s.step(1, 100, 10, 20, 500, 2, 2, false));
        // single-click mode fires on the first click and clears prior state
        assert!(s.step(1, 200, 10, 20, 500, 2, 2, true));
        assert!(s.at.is_none());
    }

    #[test]
    fn grouped_icon_empty_dblclick_posts_nav_up_and_ignores_headings_and_items() {
        thread_local!(static NAV_UPS: Cell<usize> = const { Cell::new(0) });
        unsafe extern "system" fn host_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if m == crate::WM_NAV && wp == 4 { NAV_UPS.set(NAV_UPS.get() + 1); return 0; }
            DefWindowProcW(h, m, wp, lp)
        }
        if crate::actions::single_click() { return; }
        unsafe {
            init_scale();
            let inst = GetModuleHandleW(ptr::null());
            let cls = w("RustExplorerGroupedDblClickTest");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(host_proc);
            wc.hInstance = inst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(0, cls.as_ptr(), ptr::null(), WS_OVERLAPPEDWINDOW, 0, 0, 900, 600, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!h.is_null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON | LVS_SHAREIMAGELISTS, 0, 0, 860, 560, h, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            SetWindowSubclass(list, Some(list_sub), 1, 0);
            let mut title = w("Today");
            let mut g: LVGROUP = std::mem::zeroed();
            g.cbSize = size_of::<LVGROUP>() as u32;
            g.mask = LVGF_HEADER | LVGF_GROUPID | LVGF_STATE;
            g.pszHeader = title.as_mut_ptr();
            g.cchHeader = 5;
            g.iGroupId = 1;
            g.stateMask = LVGS_COLLAPSIBLE;
            g.state = LVGS_COLLAPSIBLE;
            SendMessageW(list, LVM_INSERTGROUP, usize::MAX, &g as *const _ as isize);
            let mut name = w("a.txt");
            let mut it: LVITEMW = std::mem::zeroed();
            it.mask = LVIF_TEXT | LVIF_GROUPID | LVIF_IMAGE;
            it.pszText = name.as_mut_ptr();
            it.iGroupId = 1;
            it.iImage = I_IMAGENONE;
            SendMessageW(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
            SendMessageW(list, LVM_ENABLEGROUPVIEW, 1, 0);
            fit_group_metrics(list);
            ST.with_borrow_mut(|st| {
                st.glist = list;
                st.list = list;
                st.grouped_icons = true;
                st.groups = vec!["Today".into()];
            });
            let bands = icon_heading_bands(list);
            assert_eq!(bands.len(), 1);
            let band = bands[0].1;
            assert_eq!(heading_at(list, -10, (band.top + band.bottom) / 2), None, "left margin is not a heading");
            NAV_UPS.set(0);
            let pump = || {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, h, crate::WM_NAV, crate::WM_NAV, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
            };
            // Double-click on heading: must NOT navigate up
            let hdr_lp = (((band.top + band.bottom) / 2) << 16) | 20;
            SendMessageW(list, WM_LBUTTONDBLCLK, 1, hdr_lp as isize);
            pump();
            assert_eq!(NAV_UPS.get(), 0);
            // Double-click on item: must NOT navigate up
            let mut ir = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            assert_ne!(SendMessageW(list, LVM_GETITEMRECT, 0, &mut ir as *mut _ as isize), 0);
            let item_lp = (((ir.top + ir.bottom) / 2) << 16) | ((ir.left + ir.right) / 2);
            SendMessageW(list, WM_LBUTTONDBLCLK, 1, item_lp as isize);
            pump();
            assert_eq!(NAV_UPS.get(), 0);
            // Double-click on empty space below item: MUST post WM_NAV (4 = up)
            let empty_lp = ((ir.bottom + 120) << 16) | 400;
            SendMessageW(list, WM_LBUTTONDBLCLK, 1, empty_lp as isize);
            pump();
            assert_eq!(NAV_UPS.get(), 1);
            ST.with_borrow_mut(|st| { st.glist = ptr::null_mut(); st.list = ptr::null_mut(); st.grouped_icons = false; st.groups.clear(); });
            DestroyWindow(h);
        }
    }

    #[test]
    fn grouped_margin_press_honors_single_click_mode_and_preserves_guards() {
        thread_local!(static NM_CLICK_GUARDED: Cell<Option<bool>> = const { Cell::new(None) });
        unsafe extern "system" fn host_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if m == WM_NOTIFY && (*(lp as *const NMHDR)).code == NM_CLICK {
                NM_CLICK_GUARDED.set(Some(in_grouped_margin_press()));
            }
            DefWindowProcW(h, m, wp, lp)
        }
        unsafe {
            init_scale();
            let inst = GetModuleHandleW(ptr::null());
            let cls = w("RustExplorerGroupedMarginTest");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(host_proc);
            wc.hInstance = inst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(0, cls.as_ptr(), ptr::null(), WS_OVERLAPPEDWINDOW, 0, 0, 900, 600, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!h.is_null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON | LVS_SHAREIMAGELISTS, 0, 0, 860, 560, h, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_ONECLICKACTIVATE as usize, LVS_EX_ONECLICKACTIVATE as isize);
            let mut title = w("Today");
            let mut g: LVGROUP = std::mem::zeroed();
            g.cbSize = size_of::<LVGROUP>() as u32;
            g.mask = LVGF_HEADER | LVGF_GROUPID | LVGF_STATE;
            g.pszHeader = title.as_mut_ptr();
            g.cchHeader = 5;
            g.iGroupId = 1;
            g.stateMask = LVGS_COLLAPSIBLE;
            g.state = LVGS_COLLAPSIBLE;
            SendMessageW(list, LVM_INSERTGROUP, usize::MAX, &g as *const _ as isize);
            let mut name = w("a.txt");
            let mut it: LVITEMW = std::mem::zeroed();
            it.mask = LVIF_TEXT | LVIF_GROUPID | LVIF_IMAGE;
            it.pszText = name.as_mut_ptr();
            it.iGroupId = 1;
            it.iImage = I_IMAGENONE;
            SendMessageW(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
            SendMessageW(list, LVM_ENABLEGROUPVIEW, 1, 0);
            fit_group_metrics(list);
            ST.with_borrow_mut(|st| {
                st.glist = list;
                st.list = list;
                st.grouped_icons = true;
                st.groups = vec!["Today".into()];
            });
            let bands = icon_heading_bands(list);
            assert_eq!(bands.len(), 1);
            let band = bands[0].1;
            let mut ir = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            assert_ne!(SendMessageW(list, LVM_GETITEMRECT, 0, &mut ir as *mut _ as isize), 0);

            let left_margin = POINT { x: -6, y: (band.top + band.bottom) / 2 };
            let right_margin = POINT { x: 855, y: ir.bottom + 40 };
            let on_heading = POINT { x: 20, y: (band.top + band.bottom) / 2 };
            let on_item = POINT { x: (ir.left + ir.right) / 2, y: (ir.top + ir.bottom) / 2 };
            assert!(hit_item(list, on_item));
            assert!(heading_at(list, on_heading.x, on_heading.y).is_some());

            // Single-click mode: first click in empty left or right margin navigates up immediately
            reset_empty_click();
            assert!(grouped_margin_release_goes_up(list, left_margin, left_margin, false, false, true));
            assert!(grouped_margin_release_goes_up(list, right_margin, right_margin, false, false, true));

            // Single-click mode still honors drag, desktop, touch, item, and heading guards
            assert!(!grouped_margin_release_goes_up(list, left_margin, POINT { x: 80, y: left_margin.y + 80 }, false, false, true), "marquee drag must not go up");
            assert!(!grouped_margin_release_goes_up(list, left_margin, left_margin, true, false, true), "desktop must not go up");
            assert!(!grouped_margin_release_goes_up(list, left_margin, left_margin, false, true, true), "touch tap must not go up (#1292)");
            assert!(!grouped_margin_release_goes_up(list, on_item, on_item, false, false, true), "click on item must not go up");
            assert!(!grouped_margin_release_goes_up(list, on_heading, on_heading, false, false, true), "click on group heading must not go up");
            let near_heading_margin = POINT { x: -1, y: (band.top + band.bottom) / 2 };
            let near_heading_edge = POINT { x: band.left, y: (band.top + band.bottom) / 2 };
            assert!(!grouped_margin_release_goes_up(list, near_heading_margin, near_heading_edge, false, false, true), "release drifting onto group heading must not go up");

            // Double-click mode: first click arms, second click navigates up
            reset_empty_click();
            assert!(!grouped_margin_release_goes_up(list, left_margin, left_margin, false, false, false));
            assert!(grouped_margin_release_goes_up(list, left_margin, left_margin, false, false, false));

            // Forwarding WM_LBUTTONDOWN via grouped_margin_press keeps in_grouped_margin_press() active for any
            // synchronous NM_CLICK (so handlers/notify.rs does not double-navigate in single-click mode) and resets it after.
            unsafe extern "system" fn emit_nm_click(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
                if m == WM_LBUTTONDOWN {
                    let nm = NMHDR { hwndFrom: h, idFrom: 0, code: NM_CLICK };
                    SendMessageW(GetParent(h), WM_NOTIFY, 0, &nm as *const _ as isize);
                    return 0;
                }
                DefSubclassProc(h, m, wp, lp)
            }
            SetWindowSubclass(list, Some(emit_nm_click), 2, 0);
            NM_CLICK_GUARDED.set(None);
            let l_right = (((right_margin.y & 0xFFFF) as isize) << 16) | ((right_margin.x & 0xFFFF) as isize);
            grouped_margin_press(list, 1, l_right, right_margin);
            assert_eq!(NM_CLICK_GUARDED.get(), Some(true));
            assert!(!in_grouped_margin_press());

            reset_empty_click();
            ST.with_borrow_mut(|st| { st.glist = ptr::null_mut(); st.list = ptr::null_mut(); st.grouped_icons = false; st.groups.clear(); });
            DestroyWindow(h);
        }
    }
}
