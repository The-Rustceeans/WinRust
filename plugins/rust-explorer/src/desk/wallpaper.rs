use crate::*;
use super::{DRAG_FROM, WORKERW, work_area};
use super::wallpaper_we::{WPE_ADOPTED, adopt_wpe_wall, ensure_wpe_pair, hide_wpe_host, layout_wpe_wall};
pub use super::wallpaper_we::defview_proc;
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, FillRect, HDC, PAINTSTRUCT, ScreenToClient};

const WPE_FAST_POLLS: u8 = 20;

pub unsafe fn spawn_workerw(h: HWND) {
    ensure_wpe_pair();
    WPE_POLL_LEFT.set(WPE_FAST_POLLS);
    if WORKERW.get() != 0 && IsWindow(WORKERW.get() as HWND) != 0 { SetTimer(h, 9, 150, None); return; }
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let ww = CreateWindowExW(0, w("WorkerW").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE, 0, 0, r.right, r.bottom, h, 0 as _, GetModuleHandleW(ptr::null()), ptr::null());
    SetWindowPos(ww, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); // under the icon list
    WORKERW.set(ww as isize);
    SetTimer(h, 9, 150, None);
}

/// A web wallpaper can consume right clicks when hiding the desktop list exposes WorkerW.
/// Use our otherwise empty DefView as a nearly transparent hit surface, like the live icon list.
/// Only cover wallpaper monitors, leaving smaller interactive widgets and uncovered screens alone.
unsafe fn wallpaper_input(h: HWND, list: HWND, screens: &[RECT], widgets: &[RECT]) {
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, SetWindowRgn};
    let view = FindWindowExW(h, ptr::null_mut(), w("SHELLDLL_DefView").as_ptr(), ptr::null());
    if view.is_null() { return; }
    if screens.is_empty() || GetWindowLongW(list, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
        if IsWindowVisible(view) != 0 { ShowWindow(view, SW_HIDE); }
        return;
    }
    let region = wallpaper_region(screens, widgets);
    if region.is_null() { return; }
    let mut rc = RECT::default();
    GetClientRect(h, &mut rc);
    if SetWindowRgn(view, region, 0) == 0 { DeleteObject(region); return; }
    if SetLayeredWindowAttributes(view, 0, 1, LWA_ALPHA) != 0 {
        SetWindowPos(view, HWND_TOP, 0, 0, rc.right, rc.bottom, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub(super) unsafe fn wallpaper_region(screens: &[RECT], widgets: &[RECT]) -> windows_sys::Win32::Graphics::Gdi::HRGN {
    use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRectRgnIndirect, DeleteObject, RGN_DIFF, RGN_OR};
    let region = CreateRectRgn(0, 0, 0, 0);
    if region.is_null() { return ptr::null_mut(); }
    for (rects, op) in [(screens, RGN_OR), (widgets, RGN_DIFF)] {
        for r in rects {
            let part = CreateRectRgnIndirect(r);
            if part.is_null() { DeleteObject(region); return ptr::null_mut(); }
            let ok = CombineRgn(region, region, part, op);
            DeleteObject(part);
            if ok == 0 { DeleteObject(region); return ptr::null_mut(); }
        }
    }
    region
}

unsafe fn web_wallpaper(child: HWND) -> bool {
    // Wallpaper Engine's native DX11 scene already forwards context menus. Its Chromium child consumes them.
    let mut class = [0u16; 64];
    let len = GetClassNameW(child, class.as_mut_ptr(), class.len() as i32) as usize;
    class[..len].iter().copied().eq("WPEDesktopCEFWindow".encode_utf16())
}

unsafe fn scan_live_host(host: HWND, h: HWND, mons: &[RECT], live: &mut bool, cutouts: &mut Vec<RECT>, screens: &mut Vec<RECT>) {
    if host.is_null() || IsWindow(host) == 0 || GetParent(host) != h { return; }
    let mut child = GetWindow(host, GW_CHILD);
    while !child.is_null() {
        if IsWindowVisible(child) != 0 {
            *live = true;
            let mut wr: RECT = std::mem::zeroed();
            if GetWindowRect(child, &mut wr) != 0 && wr.right > wr.left && wr.bottom > wr.top {
                let (mut tl, mut br) = (POINT { x: wr.left, y: wr.top }, POINT { x: wr.right, y: wr.bottom });
                ScreenToClient(h, &mut tl); ScreenToClient(h, &mut br);
                let cr = RECT { left: tl.x, top: tl.y, right: br.x, bottom: br.y };
                if !mons.iter().any(|&m| desk_alpha::covers_monitor(cr, m)) { cutouts.push(cr); }
                else if web_wallpaper(child) { screens.push(cr); }
            }
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
}

/// Checks for visible children inside WorkerW and updates live-alpha mode + non-fullscreen widget cutouts.
pub unsafe fn check_live(h: HWND, list: HWND) {
    let (vx, vy, ..) = virt();
    let mons = super::wall::monitors(vx, vy);
    let (mut live, mut cutouts, mut screens) = (false, vec![], vec![]);

    // Wallpaper Engine (Win10): keep a top-level anchor pair ready for WE, and once WE has placed its
    // wallpaper in w_wall, fold w_wall in under the icon list so WE's picture wins over our static image.
    let adopted = WPE_ADOPTED.get() as HWND;
    // Container lifetime = the folded-in w_wall HWND still exists under rs-desktop. Do NOT tie it to has_wpe_content:
    // WE briefly hides its renderer child when switching wallpapers, and treating that as "adoption lost" spawned extra
    // top-level pairs and dropped the adopted wall tracking.
    let adopted_alive = !adopted.is_null() && IsWindow(adopted) != 0 && GetParent(adopted) == h;
    if !adopted_alive {
        if !adopted.is_null() { WPE_POLL_LEFT.set(WPE_FAST_POLLS); }
        WPE_ADOPTED.set(0);
        ensure_wpe_pair();
    } else {
        hide_wpe_host();
    }
    adopt_wpe_wall(h, list);
    layout_wpe_wall(h, list);

    let ww = WORKERW.get() as HWND;
    scan_live_host(ww, h, &mons, &mut live, &mut cutouts, &mut screens);
    scan_live_host(WPE_ADOPTED.get() as HWND, h, &mons, &mut live, &mut cutouts, &mut screens);
    // Only keep the 150ms fast-poll timer active during the short settle window after spawn_workerw;
    // timer 7 (2s) still catches late Wallpaper Engine startups without waking the CPU at 150ms forever.
    if WPE_ADOPTED.get() != 0 {
        WPE_POLL_LEFT.set(0);
    } else if WPE_POLL_LEFT.get() > 0 {
        WPE_POLL_LEFT.set(WPE_POLL_LEFT.get() - 1);
        SetTimer(h, 9, 150, None);
    }
    wallpaper_input(h, list, &screens, &cutouts);
    let (dx, dy) = list_offset();
    for r in &mut cutouts { r.left -= dx; r.right -= dx; r.top -= dy; r.bottom -= dy; }
    desk_alpha::set_live(h, list, live, cutouts);
}

/// The desktop's static picture background. false = none to paint.
pub unsafe fn erase(dc: HDC, _h: HWND) -> bool {
    let (bmp, cw, ch) = WALL.get();
    if bmp != 0 { wall::paint(dc, bmp, cw, ch); true } else { false }
}

/// Route context-menu keys on the desktop's native list without intercepting the rename editor.
pub unsafe fn context_key(msg: &MSG) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_APPS, VK_F10, VK_SHIFT};
    let down = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
    if !down && !matches!(msg.message, WM_KEYUP | WM_SYSKEYUP) { return false; }
    let vk = msg.wParam as u16;
    if vk != VK_APPS && !(vk == VK_F10 && GetKeyState(VK_SHIFT as i32) < 0) { return false; }

    let list = ST.with_borrow(|st| st.list);
    let desktop = GetParent(list);
    if msg.hwnd != list && msg.hwnd != desktop { return false; }
    if down && msg.lParam & (1 << 30) == 0 {
        SendMessageW(desktop, WM_CONTEXTMENU, msg.hwnd as usize, -1);
    }
    true
}

/// The desktop's own context menu. An empty click is not an item click even if a previous selection remains.
pub unsafe fn context_menu(h: HWND, list: HWND, lp: LPARAM) {
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let (row, at) = if lp == -1 {
        let mut row = -1;
        if IsWindowVisible(list) != 0 {
            row = put(list, LVM_GETNEXTITEM, usize::MAX, (LVNI_FOCUSED | LVNI_SELECTED) as isize);
            if row < 0 { row = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize); }
        }
        let mut rc = RECT { left: LVIR_LABEL as i32, ..Default::default() };
        let mut at = POINT { x: desk_sides().0 + ui::sc(12), y: desk_top() };
        if row >= 0 && put(list, LVM_GETITEMRECT, row as usize, &mut rc as *mut _ as isize) != 0 {
            at = POINT { x: rc.left, y: rc.bottom };
            ClientToScreen(list, &mut at);
        } else {
            ClientToScreen(h, &mut at);
        }
        (row, at)
    } else {
        let at = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
        let mut hit = LVHITTESTINFO { pt: at, ..Default::default() };
        ScreenToClient(list, &mut hit.pt);
        let row = if IsWindowVisible(list) != 0 {
            let index = put(list, LVM_HITTEST, 0, &mut hit as *mut _ as isize);
            if hit.flags & (LVHT_ONITEMICON | LVHT_ONITEMLABEL | LVHT_ONITEMSTATEICON) != 0 { index } else { -1 }
        } else { -1 };
        (row, at)
    };
    if row < 0 {
        bg_menu(h, Some(at));
    } else if let Some(name) = ST.with_borrow(|st| st.rows.get(row as usize).map(|r| r.name.clone())).filter(|n| is_special_row(n)) {
        // the namespace rows and the home folder: the Shell's own menu on the address; the bin's "properties" answers from ShellExecuteEx (#1106)
        if let Ok(sh::MenuChoice::Custom(MENU_PROPERTIES)) = sh::show(h, &[PathBuf::from(&name)], &[], Some(at), false) { properties(&PathBuf::from(&name)); }
    } else {
        if put(list, LVM_GETITEMSTATE, row as usize, LVIS_SELECTED as isize) == 0 {
            let mut item = LVITEMW { stateMask: LVIS_SELECTED | LVIS_FOCUSED, ..Default::default() };
            put(list, LVM_SETITEMSTATE, usize::MAX, &item as *const _ as isize);
            item.state = LVIS_SELECTED | LVIS_FOCUSED;
            put(list, LVM_SETITEMSTATE, row as usize, &item as *const _ as isize);
        }
        let (_, dir, paths) = selected();
        if !paths.is_empty() { item_menu(h, &dir, &paths, Some(at)); }
    }
}

/// WorkerW without a wallpaper in it shows the picture wallpaper, like the desktop behind it.
pub unsafe extern "system" fn workerw_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // the arrow over the desktop: neither this window nor a live wallpaper's window in it (Wallpaper Engine's) has a
    // cursor of its own, so the one left from the logon (the hourglass) stayed there for good
    if m == WM_SETCURSOR && (lp & 0xffff) as u32 == HTCLIENT {
        SetCursor(LoadCursorW(ptr::null_mut(), IDC_ARROW));
        return 1;
    }
    if m == WM_ERASEBKGND {
        // Top-level anchor WorkerWs (rs-wpe-host / rs-wpe-wall) are layered alpha-0 stand-ins for WE only:
        // never paint the static wallpaper onto them. Only the child WorkerW under rs-desktop paints WALL.
        if GetParent(h).is_null() { return 1; }
        let (bmp, cw, ch) = WALL.get();
        if bmp != 0 { wall::paint(wp as _, bmp, cw, ch); } else { let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); FillRect(wp as _, &r, windows_sys::Win32::Graphics::Gdi::GetSysColorBrush(1) as _); }
        return 1;
    }
    if m == WM_PAINT && GetParent(h).is_null() {
        // Validate without painting: DefWindowProc must never fill a top-level anchor's redirection surface with a solid brush.
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        BeginPaint(h, &mut ps);
        EndPaint(h, &ps);
        return 0;
    }
    DefWindowProcW(h, m, wp, lp)
}

thread_local! {
    static LIST_OFFSET: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static CHECK_WORK_AREA: Cell<bool> = const { Cell::new(true) };
    static WPE_POLL_LEFT: Cell<u8> = const { Cell::new(0) };
}

pub fn list_offset() -> (i32, i32) { LIST_OFFSET.get() }

fn work_bounds(areas: &[RECT], width: i32, height: i32) -> RECT {
    let mut b = RECT { left: width, top: height, right: 0, bottom: 0 };
    for a in areas {
        b.left = b.left.min(a.left);
        b.top = b.top.min(a.top);
        b.right = b.right.max(a.right);
        b.bottom = b.bottom.max(a.bottom);
    }
    if b.left >= b.right || b.top >= b.bottom {
        return RECT { left: 0, top: 0, right: width, bottom: height };
    }
    b
}

// Keep the bounding window and the native ListView's individual placement areas in sync.
// A shared top inset alone cannot represent a left bar next to a bottom bar.
pub fn place_list(list: HWND) {
    let (vx, vy, width, height) = virt();
    let mut monitors = super::wall::monitors(vx, vy);
    monitors.sort_by_key(|m| (m.left, m.top) != (-vx, -vy));
    let mut areas: Vec<_> = monitors.iter().map(|m| work_area(*m, (vx, vy))).collect();
    let b = work_bounds(&areas, width, height);
    LIST_OFFSET.set((b.left, b.top));
    unsafe { MoveWindow(list, b.left, b.top, b.right - b.left, b.bottom - b.top, 1) };
    for a in &mut areas {
        a.left -= b.left;
        a.right -= b.left;
        a.top -= b.top;
        a.bottom -= b.top;
    }
    if !areas.is_empty() && areas.len() <= 16 {
        put(list, LVM_SETWORKAREAS, areas.len(), areas.as_ptr() as isize);
    }
}

pub fn work_area_changed() { CHECK_WORK_AREA.set(true); }

pub fn check_work_area(list: HWND) {
    if !CHECK_WORK_AREA.get() || list.is_null() || DRAG_FROM.get().is_some() { return; }
    CHECK_WORK_AREA.set(false);
    super::place_desk_list(list);
}

#[test]
fn reserve_each_monitor_edge_before_native_placement() {
    let r = |left, top, right, bottom| RECT { left, top, right, bottom };
    let bounds = |v: &[RECT]| {
        let b = work_bounds(v, 4480, 1440);
        (b.left, b.top, b.right, b.bottom)
    };
    for edges in [(0,48,4480,1440), (0,0,4480,1392), (48,0,4480,1440), (0,0,4432,1440)] {
        let (l,t,x,y) = edges;
        assert_eq!(bounds(&[r(l,t,x,y)]), edges);
    }
    assert_eq!(bounds(&[r(0,48,1920,1080), r(1920,48,4480,1440)]), (0,48,4480,1440));
    assert_eq!(bounds(&[r(60,0,1920,1080), r(1920,72,4480,1440)]), (60,0,4480,1440));
    assert_eq!(bounds(&[r(0,0,1920,1080), r(1920,48,4480,1440)]), (0,0,4480,1440));
    assert_eq!(bounds(&[]), (0,0,4480,1440));
    assert_eq!(bounds(&[r(0,0,1920,1080)]), (0,0,1920,1080));
}

