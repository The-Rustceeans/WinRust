//! Permanent Windows 10 (`ClassicWorkerW`) host pair (`w_host` + `w_wall`) and `SHELLDLL_DefView` wndproc;
//! used by `wallpaper.rs`.

use crate::*;
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, FillRect, PAINTSTRUCT};
use winrust_common::desktop::sink_shell_app_runtime_below;

thread_local! {
    static PROGMAN: Cell<isize> = const { Cell::new(0) };
    /// Permanent top-level `WorkerW` holding the sole `SHELLDLL_DefView` on `ClassicWorkerW`.
    static WPE_HOST: Cell<isize> = const { Cell::new(0) };
    /// Permanent top-level `WorkerW` immediately below `WPE_HOST` (never reparented).
    static WPE_WALL: Cell<isize> = const { Cell::new(0) };
    static RESTACKING: Cell<bool> = const { Cell::new(false) };
    static LAST_CUTOUTS: RefCell<Vec<RECT>> = const { RefCell::new(Vec::new()) };
    static HAS_CUTOUT_RGN: Cell<bool> = const { Cell::new(false) };
    static LAST_RGN_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
}

const WS_EX_NOACTIVATE_U: u32 = 0x0800_0000;
const WS_EX_TRANSPARENT_U: u32 = 0x0000_0020;
pub(super) const WS_EX_NOREDIRECTIONBITMAP_U: u32 = 0x0020_0000;

struct RestackGuard;
impl Drop for RestackGuard {
    fn drop(&mut self) { RESTACKING.set(false); }
}

/// Guarantees Wallpaper Engine's `>= 257px` host height check even on degenerate screen metrics.
pub(super) fn classic_host_height(vh: i32) -> i32 { vh.max(300) }

fn rects_same(a: &[RECT], b: &[RECT]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.left == y.left && x.top == y.top && x.right == y.right && x.bottom == y.bottom)
}

unsafe fn create_classic_pair_at(vx: i32, vy: i32, vw: i32, vh: i32) -> Option<(HWND, HWND)> {
    let inst = GetModuleHandleW(ptr::null());
    let vh = classic_host_height(vh);
    let style = WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    let host_ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE_U | WS_EX_TRANSPARENT_U | WS_EX_NOREDIRECTIONBITMAP_U;
    let host = CreateWindowExW(host_ex, w("WorkerW").as_ptr(), w("rs-wpe-host").as_ptr(), style, vx, vy, vw, vh, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
    if host.is_null() { return None; }
    let wall_ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE_U;
    let wall = CreateWindowExW(wall_ex, w("WorkerW").as_ptr(), w("rs-wpe-wall").as_ptr(), style, vx, vy, vw, vh, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
    if wall.is_null() { DestroyWindow(host); return None; }
    CreateWindowExW(0, w("SHELLDLL_DefView").as_ptr(), ptr::null(), WS_CHILD, 0, 0, 64, 64, host, 0 as _, inst, ptr::null());
    Some((host, wall))
}

unsafe fn create_classic_pair(progman: HWND) {
    let (vx, vy, vw, vh) = virt();
    let Some((host, wall)) = create_classic_pair_at(vx, vy, vw, vh) else { return };
    PROGMAN.set(progman as isize);
    WPE_HOST.set(host as isize);
    WPE_WALL.set(wall as isize);
    restack_classic_hosts(progman);
}

unsafe fn sync_rect(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    let mut r: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut r) == 0 || r.left != x || r.top != y || (r.right - r.left) != w || (r.bottom - r.top) != h {
        SetWindowPos(hwnd, ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub(super) unsafe fn ensure_classic_hosts(progman: HWND) {
    PROGMAN.set(progman as isize);
    let (host, wall) = (WPE_HOST.get() as HWND, WPE_WALL.get() as HWND);
    let host_ok = !host.is_null() && IsWindow(host) != 0;
    let wall_ok = !wall.is_null() && IsWindow(wall) != 0;
    if !host_ok || !wall_ok {
        if host_ok { DestroyWindow(host); }
        if wall_ok { DestroyWindow(wall); }
        WPE_HOST.set(0);
        WPE_WALL.set(0);
        create_classic_pair(progman);
        return;
    }
    if IsWindowVisible(host) == 0 { ShowWindow(host, SW_SHOWNOACTIVATE); }
    if IsWindowVisible(wall) == 0 { ShowWindow(wall, SW_SHOWNOACTIVATE); }
    let (vx, vy, vw, vh) = virt();
    let vh = classic_host_height(vh);
    sync_rect(host, vx, vy, vw, vh);
    sync_rect(wall, vx, vy, vw, vh);
    if GetWindow(progman, GW_HWNDNEXT) != host || GetWindow(host, GW_HWNDNEXT) != wall {
        restack_classic_hosts(progman);
    } else {
        sink_shell_app_runtime_below(wall);
    }
}

pub(super) unsafe fn size_classic_hosts(progman: HWND) {
    let (host, wall) = (WPE_HOST.get() as HWND, WPE_WALL.get() as HWND);
    if host.is_null() || IsWindow(host) == 0 || wall.is_null() || IsWindow(wall) == 0 {
        ensure_classic_hosts(progman);
        return;
    }
    let (vx, vy, vw, vh) = virt();
    let vh = classic_host_height(vh);
    sync_rect(host, vx, vy, vw, vh);
    sync_rect(wall, vx, vy, vw, vh);
    restack_classic_hosts(progman);
}

pub(super) unsafe fn restack_classic_hosts(progman: HWND) {
    if RESTACKING.replace(true) { return; }
    let _guard = RestackGuard;
    let (host, wall) = (WPE_HOST.get() as HWND, WPE_WALL.get() as HWND);
    if progman.is_null() || IsWindow(progman) == 0 || host.is_null() || IsWindow(host) == 0 || wall.is_null() || IsWindow(wall) == 0 {
        return;
    }
    if GetWindow(progman, GW_HWNDNEXT) != host {
        SetWindowPos(host, progman, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    if GetWindow(host, GW_HWNDNEXT) != wall {
        SetWindowPos(wall, host, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    sink_shell_app_runtime_below(wall);
}

unsafe fn has_visible_app_below(wall: HWND) -> bool {
    let mut cur = GetWindow(wall, GW_HWNDNEXT);
    for _ in 0..64 {
        if cur.is_null() { break; }
        if IsWindowVisible(cur) != 0 {
            let mut cls = [0u16; 32];
            let n = GetClassNameW(cur, cls.as_mut_ptr(), cls.len() as i32) as usize;
            let name = String::from_utf16_lossy(&cls[..n]);
            if name != "Progman" && name != "WorkerW" { return true; }
        }
        cur = GetWindow(cur, GW_HWNDNEXT);
    }
    false
}

pub(super) unsafe fn on_progman_poschanging_classic(progman: HWND, wp: &mut WINDOWPOS) {
    wp.flags |= SWP_NOACTIVATE;
    if (wp.flags & SWP_NOZORDER) != 0 { return; }
    let (host, wall) = (WPE_HOST.get() as HWND, WPE_WALL.get() as HWND);
    let stacked = !host.is_null() && IsWindow(host) != 0 && !wall.is_null() && IsWindow(wall) != 0
        && GetWindow(progman, GW_HWNDNEXT) == host
        && GetWindow(host, GW_HWNDNEXT) == wall
        && !has_visible_app_below(wall);
    if stacked {
        wp.flags |= SWP_NOZORDER;
    } else {
        wp.hwndInsertAfter = HWND_BOTTOM;
    }
}

pub(super) unsafe fn on_worker_poschanging(h: HWND, wp: &mut WINDOWPOS) -> bool {
    let (host, wall) = (WPE_HOST.get() as HWND, WPE_WALL.get() as HWND);
    if h != host && h != wall { return false; }
    wp.flags |= SWP_NOACTIVATE;
    if !RESTACKING.get() && (wp.flags & SWP_NOZORDER) == 0 {
        let progman = PROGMAN.get() as HWND;
        if h == host && !progman.is_null() && IsWindow(progman) != 0 {
            wp.hwndInsertAfter = progman;
        } else if h == wall && !host.is_null() && IsWindow(host) != 0 {
            wp.hwndInsertAfter = host;
        }
    }
    true
}

/// Punches non-fullscreen widget cutouts out of `Progman` so interactive widgets inside `w_wall` receive clicks,
/// while clicks everywhere else (including over fullscreen WE wallpapers when icons are hidden) hit `Progman`/`list`.
pub(super) unsafe fn sync_progman_cutout_region(progman: HWND, cutouts: &[RECT]) {
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, SetWindowRgn};
    let mut rc = RECT::default();
    GetClientRect(progman, &mut rc);
    let extent = (rc.right, rc.bottom);
    let unchanged = LAST_CUTOUTS.with_borrow(|last| rects_same(last, cutouts))
        && HAS_CUTOUT_RGN.get() == !cutouts.is_empty()
        && (cutouts.is_empty() || LAST_RGN_SIZE.get() == extent);
    if unchanged { return; }
    if cutouts.is_empty() {
        SetWindowRgn(progman, ptr::null_mut(), 1);
        HAS_CUTOUT_RGN.set(false);
        LAST_RGN_SIZE.set((0, 0));
        LAST_CUTOUTS.with_borrow_mut(|v| v.clear());
        return;
    }
    let rgn = wallpaper_region(&[rc], cutouts);
    if rgn.is_null() { return; }
    if SetWindowRgn(progman, rgn, 1) == 0 {
        DeleteObject(rgn);
        return;
    }
    HAS_CUTOUT_RGN.set(true);
    LAST_RGN_SIZE.set(extent);
    LAST_CUTOUTS.with_borrow_mut(|v| { v.clear(); v.extend_from_slice(cutouts); });
}

pub(super) fn wall_hwnd() -> HWND { WPE_WALL.get() as HWND }
pub(super) fn is_host_hwnd(h: HWND) -> bool { !h.is_null() && h == WPE_HOST.get() as HWND }
pub(super) fn is_classic_window(h: HWND) -> bool { !h.is_null() && (h == WPE_HOST.get() as HWND || h == WPE_WALL.get() as HWND) }
pub(super) fn progman_hwnd() -> HWND { PROGMAN.get() as HWND }

pub(super) unsafe fn invalidate_wall() {
    let wall = WPE_WALL.get() as HWND;
    if !wall.is_null() && IsWindow(wall) != 0 { InvalidateRect(wall, ptr::null(), 1); }
}

pub(super) unsafe fn destroy_classic_hosts() {
    for cell in [&WPE_HOST, &WPE_WALL] {
        let h = cell.replace(0) as HWND;
        if !h.is_null() && IsWindow(h) != 0 { DestroyWindow(h); }
    }
    PROGMAN.set(0);
    HAS_CUTOUT_RGN.set(false);
    LAST_RGN_SIZE.set((0, 0));
    LAST_CUTOUTS.with_borrow_mut(|v| v.clear());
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

/// WorkerW paints the static wallpaper (clipped by `WS_CLIPCHILDREN` around live wallpaper children); `w_host` never paints.
pub unsafe extern "system" fn workerw_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_SETCURSOR && (lp & 0xffff) as u32 == HTCLIENT {
        SetCursor(LoadCursorW(ptr::null_mut(), IDC_ARROW));
        return 1;
    }
    if m == WM_WINDOWPOSCHANGING && on_worker_poschanging(h, &mut *(lp as *mut WINDOWPOS)) {
        return 0;
    }
    let host_like = is_host_hwnd(h) || (GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP_U) != 0;
    if m == WM_ERASEBKGND {
        if host_like { return 1; }
        let (bmp, cw, ch) = WALL.get();
        if bmp != 0 { wall::paint(wp as _, bmp, cw, ch); } else { let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); FillRect(wp as _, &r, windows_sys::Win32::Graphics::Gdi::GetSysColorBrush(1) as _); }
        return 1;
    }
    if m == WM_PAINT && host_like {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        BeginPaint(h, &mut ps);
        EndPaint(h, &ps);
        return 0;
    }
    if m == WM_CONTEXTMENU && h == wall_hwnd() && (wp as HWND) == h {
        let pm = progman_hwnd();
        if !pm.is_null() { PostMessageW(pm, WM_CONTEXTMENU, h as WPARAM, lp); }
        return 0;
    }
    DefWindowProcW(h, m, wp, lp)
}

/// WndProc of `SHELLDLL_DefView`: forwards `WM_CONTEXTMENU` to `Progman` (via `progman_hwnd()` when hosted in `w_host`,
/// or `GetParent(h)` on Win11 `Raised`) so right-clicking over live wallpapers opens our desktop context menu (#1306).
pub unsafe extern "system" fn defview_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => return 1,
        WM_SETCURSOR => {
            if (lp & 0xffff) as u32 == HTCLIENT {
                SetCursor(LoadCursorW(ptr::null_mut(), IDC_ARROW));
                return 1;
            }
        }
        WM_CONTEXTMENU => {
            let parent = GetParent(h);
            let target = if is_host_hwnd(parent) { progman_hwnd() } else { parent };
            if !target.is_null() {
                PostMessageW(target, WM_CONTEXTMENU, h as WPARAM, lp);
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects_same_compares_length_and_coordinates() {
        let a = RECT { left: 10, top: 20, right: 300, bottom: 200 };
        let b = RECT { left: 10, top: 20, right: 300, bottom: 201 };
        assert!(rects_same(&[], &[]));
        assert!(rects_same(&[a], &[a]));
        assert!(!rects_same(&[a], &[b]));
        assert!(!rects_same(&[a], &[a, a]));
    }

    #[test]
    fn classic_host_height_enforces_wpe_minimum() {
        assert_eq!(classic_host_height(0), 300);
        assert_eq!(classic_host_height(-10), 300);
        assert_eq!(classic_host_height(256), 300);
        assert_eq!(classic_host_height(257), 300);
        assert_eq!(classic_host_height(1080), 1080);
    }

    #[test]
    fn classic_pair_matches_wpe_topology_contract() {
        struct Cleanup {
            inst: HINSTANCE,
            worker_cls: Vec<u16>,
            defview_cls: Vec<u16>,
            worker_reg: bool,
            defview_reg: bool,
            host: HWND,
            wall: HWND,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe {
                    if !self.wall.is_null() { DestroyWindow(self.wall); }
                    if !self.host.is_null() { DestroyWindow(self.host); }
                    if self.defview_reg { UnregisterClassW(self.defview_cls.as_ptr(), self.inst); }
                    if self.worker_reg { UnregisterClassW(self.worker_cls.as_ptr(), self.inst); }
                }
            }
        }
        unsafe {
            let inst = GetModuleHandleW(ptr::null());
            let worker_cls = w("WorkerW");
            let defview_cls = w("SHELLDLL_DefView");
            let worker_reg = RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: inst, lpszClassName: worker_cls.as_ptr(), ..std::mem::zeroed() }) != 0;
            let defview_reg = RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(defview_proc), hInstance: inst, lpszClassName: defview_cls.as_ptr(), ..std::mem::zeroed() }) != 0;
            let mut guard = Cleanup { inst, worker_cls, defview_cls, worker_reg, defview_reg, host: ptr::null_mut(), wall: ptr::null_mut() };

            let (host, wall) = create_classic_pair_at(-32000, -32000, 320, 300).expect("classic pair should be created");
            guard.host = host;
            guard.wall = wall;
            SetWindowPos(wall, host, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);

            let dv = FindWindowExW(host, ptr::null_mut(), guard.defview_cls.as_ptr(), ptr::null());
            assert!(!dv.is_null(), "w_host must contain SHELLDLL_DefView");
            let hex = GetWindowLongW(host, GWL_EXSTYLE) as u32;
            assert_eq!(hex & (WS_EX_NOREDIRECTIONBITMAP_U | WS_EX_TRANSPARENT_U), WS_EX_NOREDIRECTIONBITMAP_U | WS_EX_TRANSPARENT_U);

            let found_wall = FindWindowExW(ptr::null_mut(), host, guard.worker_cls.as_ptr(), ptr::null());
            assert_eq!(found_wall, wall, "w_wall must sit immediately after w_host in WorkerW Z-order");
            let wst = GetWindowLongW(wall, GWL_STYLE) as u32;
            assert_eq!(wst & (WS_CLIPCHILDREN | WS_CLIPSIBLINGS), WS_CLIPCHILDREN | WS_CLIPSIBLINGS);
            let mut wr: RECT = std::mem::zeroed();
            assert_ne!(GetWindowRect(wall, &mut wr), 0);
            assert!(wr.bottom - wr.top >= 257, "w_wall height must be >= 257px");
            assert!(GetParent(wall).is_null(), "w_wall must remain a top-level WorkerW");
        }
    }
}
