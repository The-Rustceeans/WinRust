use crate::*;
use super::{DRAG_FROM, work_area};
use super::wallpaper_we::{
    WS_EX_NOREDIRECTIONBITMAP_U, destroy_classic_hosts, ensure_classic_hosts, invalidate_wall, is_classic_window,
    on_progman_poschanging_classic, restack_classic_hosts, size_classic_hosts, sync_progman_cutout_region, wall_hwnd,
};
pub(super) use super::wallpaper_we::wallpaper_region;
pub use super::wallpaper_we::{defview_proc, workerw_proc};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::{HDC, ScreenToClient};
use winrust_common::desktop::{DesktopTopology, desktop_topology, sink_shell_app_runtime_below};

thread_local! {
    static WORKERW: Cell<isize> = const { Cell::new(0) };
    static LIST_OFFSET: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static CHECK_WORK_AREA: Cell<bool> = const { Cell::new(true) };
}

pub fn desktop_ex_style() -> u32 {
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP_U,
        DesktopTopology::Raised => WS_EX_TOOLWINDOW,
    }
}

unsafe fn ensure_raised_workerw(h: HWND) {
    let ww = WORKERW.get() as HWND;
    if !ww.is_null() && IsWindow(ww) != 0 {
        SetWindowPos(ww, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        return;
    }
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let ww = CreateWindowExW(0, w("WorkerW").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, r.right, r.bottom, h, 0 as _, GetModuleHandleW(ptr::null()), ptr::null());
    if !ww.is_null() {
        SetWindowPos(ww, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); // under the icon list
        WORKERW.set(ww as isize);
    }
}

pub unsafe fn init_hosts(h: HWND) {
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => ensure_classic_hosts(h),
        DesktopTopology::Raised => { ensure_raised_workerw(h); sink_shell_app_runtime_below(h); }
    }
}

pub unsafe fn spawn_workerw(h: HWND) {
    init_hosts(h);
    SetTimer(h, 9, 150, None); // one-shot live check after a wallpaper app mounts
}

pub unsafe fn size_workerw(h: HWND, cw: i32, ch: i32) {
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => size_classic_hosts(h),
        DesktopTopology::Raised => {
            let ww = WORKERW.get() as HWND;
            if !ww.is_null() && IsWindow(ww) != 0 { MoveWindow(ww, 0, 0, cw, ch, 1); }
        }
    }
}

pub unsafe fn invalidate_wallpaper_host() {
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => invalidate_wall(),
        DesktopTopology::Raised => {
            let ww = WORKERW.get() as HWND;
            if !ww.is_null() && IsWindow(ww) != 0 { InvalidateRect(ww, ptr::null(), 1); }
        }
    }
}

pub unsafe fn destroy_hosts() {
    if desktop_topology() == DesktopTopology::ClassicWorkerW { destroy_classic_hosts(); }
}

pub fn is_desktop_hwnd(root: HWND, progman: HWND) -> bool {
    root == progman || is_classic_window(root)
}

pub unsafe fn on_windowposchanging(h: HWND, wp: *mut WINDOWPOS) {
    let wp = &mut *wp;
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => on_progman_poschanging_classic(h, wp),
        DesktopTopology::Raised => { wp.hwndInsertAfter = HWND_BOTTOM; wp.flags |= SWP_NOACTIVATE; }
    }
}

pub unsafe fn on_windowposchanged(h: HWND, wp: *const WINDOWPOS) {
    if ((*wp).flags & SWP_NOZORDER) != 0 { return; }
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => restack_classic_hosts(h),
        DesktopTopology::Raised => sink_shell_app_runtime_below(h),
    }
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

unsafe fn web_wallpaper(child: HWND) -> bool {
    // Wallpaper Engine's native DX11 scene already forwards context menus. Its Chromium child consumes them.
    let mut class = [0u16; 64];
    let len = GetClassNameW(child, class.as_mut_ptr(), class.len() as i32) as usize;
    class[..len].iter().copied().eq("WPEDesktopCEFWindow".encode_utf16())
}

unsafe fn record_live_child(child: HWND, h: HWND, mons: &[RECT], live: &mut bool, cutouts: &mut Vec<RECT>, screens: &mut Vec<RECT>) {
    if IsWindowVisible(child) == 0 { return; }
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

unsafe fn scan_live_host(host: HWND, h: HWND, mons: &[RECT], live: &mut bool, cutouts: &mut Vec<RECT>, screens: &mut Vec<RECT>) {
    if host.is_null() || IsWindow(host) == 0 { return; }
    let mut child = GetWindow(host, GW_CHILD);
    while !child.is_null() {
        record_live_child(child, h, mons, live, cutouts, screens);
        child = GetWindow(child, GW_HWNDNEXT);
    }
}

unsafe fn scan_direct_progman_children(h: HWND, list: HWND, mons: &[RECT], live: &mut bool, cutouts: &mut Vec<RECT>, screens: &mut Vec<RECT>) {
    let ww = WORKERW.get() as HWND;
    let mut child = GetWindow(h, GW_CHILD);
    while !child.is_null() {
        if child != list && child != ww {
            let mut cls = [0u16; 32];
            let n = GetClassNameW(child, cls.as_mut_ptr(), cls.len() as i32) as usize;
            if !cls[..n].iter().copied().eq("SHELLDLL_DefView".encode_utf16()) {
                record_live_child(child, h, mons, live, cutouts, screens);
            }
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
}

/// Checks for visible children inside the wallpaper host and updates live-alpha mode + non-fullscreen widget cutouts.
pub unsafe fn check_live(h: HWND, list: HWND) {
    let (vx, vy, ..) = virt();
    let mons = super::wall::monitors(vx, vy);
    let (mut live, mut cutouts, mut screens) = (false, vec![], vec![]);
    let (dx, dy) = list_offset();
    match desktop_topology() {
        DesktopTopology::ClassicWorkerW => {
            ensure_classic_hosts(h);
            scan_live_host(wall_hwnd(), h, &mons, &mut live, &mut cutouts, &mut screens);
            sync_progman_cutout_region(h, &cutouts);
            for r in &mut cutouts { r.left -= dx; r.right -= dx; r.top -= dy; r.bottom -= dy; }
            desk_alpha::set_live(h, list, true, cutouts);
        }
        DesktopTopology::Raised => {
            sink_shell_app_runtime_below(h);
            let ww = WORKERW.get() as HWND;
            if !ww.is_null() && IsWindow(ww) != 0 {
                if !GetWindow(ww, GW_HWNDNEXT).is_null() {
                    SetWindowPos(ww, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                scan_live_host(ww, h, &mons, &mut live, &mut cutouts, &mut screens);
            }
            scan_direct_progman_children(h, list, &mons, &mut live, &mut cutouts, &mut screens);
            if live && !list.is_null() && IsWindowVisible(list) != 0 && GetWindow(h, GW_CHILD) != list {
                SetWindowPos(list, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            wallpaper_input(h, list, &screens, &cutouts);
            for r in &mut cutouts { r.left -= dx; r.right -= dx; r.top -= dy; r.bottom -= dy; }
            desk_alpha::set_live(h, list, live, cutouts);
        }
    }
}

/// The desktop's static picture background. false = none to paint.
pub unsafe fn erase(dc: HDC, _h: HWND) -> bool {
    if desktop_topology() == DesktopTopology::ClassicWorkerW { return true; }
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
        } else { ClientToScreen(h, &mut at); }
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
    if row < 0 { bg_menu(h, Some(at)); }
    else if ST.with_borrow(|st| st.rows.get(row as usize).is_some_and(|r| r.name == BIN)) {
        if let Ok(sh::MenuChoice::Custom(MENU_PROPERTIES)) = sh::show(h, &[BIN.into()], &[], Some(at), false) { properties(&BIN.into()); }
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

pub fn list_offset() -> (i32, i32) { LIST_OFFSET.get() }

fn work_bounds(areas: &[RECT], width: i32, height: i32) -> RECT {
    let mut b = RECT { left: width, top: height, right: 0, bottom: 0 };
    for a in areas {
        b.left = b.left.min(a.left); b.top = b.top.min(a.top);
        b.right = b.right.max(a.right); b.bottom = b.bottom.max(a.bottom);
    }
    if b.left >= b.right || b.top >= b.bottom { RECT { left: 0, top: 0, right: width, bottom: height } } else { b }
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
    for a in &mut areas { a.left -= b.left; a.right -= b.left; a.top -= b.top; a.bottom -= b.top; }
    if !areas.is_empty() && areas.len() <= 16 { put(list, LVM_SETWORKAREAS, areas.len(), areas.as_ptr() as isize); }
}

pub fn work_area_changed() { CHECK_WORK_AREA.set(true); }

pub fn check_work_area(list: HWND) {
    if !CHECK_WORK_AREA.get() || list.is_null() || DRAG_FROM.get().is_some() { return; }
    CHECK_WORK_AREA.set(false);
    super::place_desk_list(list);
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
