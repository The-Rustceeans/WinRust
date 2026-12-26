//! topbar: third-party AppBar registry and work-area coordination when Explorer is absent (#2706).

use super::*;
use std::sync::OnceLock;

type ShLockShared = unsafe extern "system" fn(HANDLE, u32) -> *mut core::ffi::c_void;
type ShUnlockShared = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;

/// Decoded `WM_COPYDATA` (`dwData == 0`) payload from `shell32!SHAppBarMessage` (`APPBARMSGDATAV2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppBarMsg {
    pub cb_size: u32, pub hwnd: isize, pub callback: u32, pub edge: u32,
    pub rc: [i32; 4], pub lparam: i64, pub message: u32, pub shared: usize, pub pid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppBarPos { pub monitor: [i32; 4], pub edge: u32, pub rect: [i32; 4] }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AppBarEntry { pub hwnd: isize, pub callback: u32, pub pos: Option<AppBarPos> }

/// Pure AppBar registry and edge-stacking state (no Win32 calls, host-testable).
#[derive(Default)]
pub(super) struct AppBarRegistry {
    bars: Vec<AppBarEntry>,
    autohide: Vec<([i32; 4], u32, isize)>,
}

thread_local! {
    static REGISTRY: RefCell<AppBarRegistry> = RefCell::new(AppBarRegistry::default());
}

/// Parses `APPBARMSGDATAV2` in both x64 (`>= 0x40` bytes: 8-byte handle at `0x30`, pid at `0x38`) and
/// WoW64 (`0x34..0x40` bytes: 4-byte handle at `0x2C`, pid at `0x30`). `APPBARDATAV2` is `0x28` bytes in both.
pub(super) fn parse_appbar_msg(d: &[u8]) -> Option<AppBarMsg> {
    if d.len() < 0x34 { return None; }
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let i = |o: usize| i32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let (shared, pid) = if d.len() >= 0x40 {
        (u64::from_le_bytes(d[0x30..0x38].try_into().unwrap()) as usize, u(0x38))
    } else {
        (u(0x2C) as usize, u(0x30))
    };
    Some(AppBarMsg {
        cb_size: u(0x00), hwnd: u(0x04) as isize, callback: u(0x08), edge: u(0x0C),
        rc: [i(0x10), i(0x14), i(0x18), i(0x1C)],
        lparam: i64::from_le_bytes(d[0x20..0x28].try_into().unwrap()),
        message: u(0x28), shared, pid,
    })
}

#[cfg(test)]
pub(super) fn appbar_request(d: &[u8]) -> Option<(u32, usize, u32)> {
    parse_appbar_msg(d).map(|m| (m.message, m.shared, m.pid))
}

/// Subtracts one positioned AppBar strip from `avail`, skipping strips that would collapse it to empty.
pub(super) fn subtract_strip(avail: [i32; 4], edge: u32, rect: [i32; 4]) -> [i32; 4] {
    let mut next = avail;
    match edge {
        ABE_LEFT if rect[2] > rect[0] => next[0] = next[0].max(rect[2]).min(next[2]),
        ABE_RIGHT if rect[2] > rect[0] => next[2] = next[2].min(rect[0]).max(next[0]),
        ABE_TOP if rect[3] > rect[1] => next[1] = next[1].max(rect[3]).min(next[3]),
        ABE_BOTTOM if rect[3] > rect[1] => next[3] = next[3].min(rect[1]).max(next[1]),
        _ => {}
    }
    if next[0] < next[2] && next[1] < next[3] { next } else { avail }
}

/// Adjusts a requested AppBar rectangle to sit cleanly on `edge` inside `avail`, preserving requested thickness.
pub(super) fn adjust_rect(avail: [i32; 4], edge: u32, req: [i32; 4]) -> Option<[i32; 4]> {
    let ([al, at, ar, ab], [rl, rt, rr, rb]) = (avail, req);
    match edge {
        ABE_LEFT | ABE_RIGHT => {
            let w = (rr - rl).max(0).min((ar - al).max(0));
            let (top, bottom) = if rb > rt { let t = rt.max(at).min(ab); (t, rb.min(ab).max(t)) } else { (at, ab) };
            Some(if edge == ABE_LEFT { [al, top, al + w, bottom] } else { [ar - w, top, ar, bottom] })
        }
        ABE_TOP | ABE_BOTTOM => {
            let h = (rb - rt).max(0).min((ab - at).max(0));
            let (left, right) = if rr > rl { let l = rl.max(al).min(ar); (l, rr.min(ar).max(l)) } else { (al, ar) };
            Some(if edge == ABE_TOP { [left, at, right, at + h] } else { [left, ab - h, right, ab] })
        }
        _ => None,
    }
}

impl AppBarRegistry {
    pub(super) fn register(&mut self, hwnd: isize, callback: u32) -> bool {
        if hwnd == 0 || self.bars.iter().any(|b| b.hwnd == hwnd) { return false; }
        self.bars.push(AppBarEntry { hwnd, callback, pos: None });
        true
    }
    pub(super) fn remove(&mut self, hwnd: isize) -> (Option<[i32; 4]>, Vec<(isize, u32)>) {
        self.autohide.retain(|&(_, _, h)| h != hwnd);
        let Some(idx) = self.bars.iter().position(|b| b.hwnd == hwnd) else { return (None, Vec::new()); };
        let old_mon = self.bars.remove(idx).pos.map(|p| p.monitor);
        let notify = old_mon.map(|m| self.notify_on(m, 0, hwnd)).unwrap_or_default();
        (old_mon, notify)
    }
    pub(super) fn avail_for(&self, hwnd: isize, mon: [i32; 4], own_work: [i32; 4]) -> [i32; 4] {
        let mut avail = own_work;
        for b in &self.bars {
            if hwnd != 0 && b.hwnd == hwnd { break; }
            if let Some(p) = b.pos.filter(|p| p.monitor == mon) { avail = subtract_strip(avail, p.edge, p.rect); }
        }
        avail
    }
    pub(super) fn query_pos(&self, hwnd: isize, mon: [i32; 4], own_work: [i32; 4], edge: u32, req: [i32; 4]) -> Option<[i32; 4]> {
        adjust_rect(self.avail_for(hwnd, mon, own_work), edge, req)
    }
    pub(super) fn set_pos(&mut self, hwnd: isize, mon: [i32; 4], own_work: [i32; 4], edge: u32, req: [i32; 4]) -> Option<([i32; 4], Vec<[i32; 4]>, Vec<(isize, u32)>)> {
        let idx = self.bars.iter().position(|b| b.hwnd == hwnd)?;
        let adj = adjust_rect(self.avail_for(hwnd, mon, own_work), edge, req)?;
        let new_pos = AppBarPos { monitor: mon, edge, rect: adj };
        let old_pos = self.bars[idx].pos.replace(new_pos);
        let mut dirty = vec![mon];
        if old_pos == Some(new_pos) { return Some((adj, dirty, Vec::new())); }
        let mut notify = self.notify_on(mon, idx + 1, hwnd);
        if let Some(old_mon) = old_pos.map(|p| p.monitor).filter(|&m| m != mon) {
            dirty.push(old_mon);
            notify.extend(self.notify_on(old_mon, 0, hwnd));
        }
        Some((adj, dirty, notify))
    }
    pub(super) fn work_for(&self, mon: [i32; 4], own_work: [i32; 4]) -> [i32; 4] {
        self.avail_for(0, mon, own_work)
    }
    pub(super) fn get_autohide(&mut self, mon: [i32; 4], edge: u32, alive: impl Fn(isize) -> bool) -> isize {
        if edge > ABE_BOTTOM { return 0; }
        if let Some(idx) = self.autohide.iter().position(|&(m, e, _)| m == mon && e == edge) {
            let h = self.autohide[idx].2;
            if alive(h) { return h; }
            self.autohide.remove(idx);
        }
        0
    }
    pub(super) fn set_autohide(&mut self, mon: [i32; 4], edge: u32, hwnd: isize, enable: bool, alive: impl Fn(isize) -> bool) -> bool {
        if edge > ABE_BOTTOM { return false; }
        if !enable {
            self.autohide.retain(|&(m, e, h)| !(m == mon && e == edge && (h == hwnd || !alive(h))));
            return true;
        }
        if hwnd == 0 { return false; }
        if let Some(slot) = self.autohide.iter_mut().find(|(m, e, _)| *m == mon && *e == edge) {
            if slot.2 != hwnd && alive(slot.2) { return false; }
            slot.2 = hwnd;
        } else { self.autohide.push((mon, edge, hwnd)); }
        true
    }
    pub(super) fn prune_dead(&mut self, alive: impl Fn(isize) -> bool) -> (Vec<[i32; 4]>, Vec<(isize, u32)>) {
        self.autohide.retain(|&(_, _, h)| alive(h));
        let mut dirty = Vec::new();
        self.bars.retain(|b| {
            if alive(b.hwnd) { return true; }
            if let Some(m) = b.pos.map(|p| p.monitor) { if !dirty.contains(&m) { dirty.push(m); } }
            false
        });
        let notify = dirty.iter().flat_map(|&m| self.notify_on(m, 0, 0)).collect();
        (dirty, notify)
    }
    pub(super) fn notify_on(&self, mon: [i32; 4], start: usize, skip_hwnd: isize) -> Vec<(isize, u32)> {
        self.bars.iter().skip(start).filter(|b| b.hwnd != skip_hwnd && b.callback != 0 && b.pos.is_some_and(|p| p.monitor == mon)).map(|b| (b.hwnd, b.callback)).collect()
    }
    pub(super) fn notify_all(&self) -> Vec<(isize, u32)> { self.bars.iter().filter(|b| b.callback != 0).map(|b| (b.hwnd, b.callback)).collect() }
    pub(super) fn clear(&mut self) { self.bars.clear(); self.autohide.clear(); }
}

fn shlwapi_shared() -> Option<(ShLockShared, ShUnlockShared)> {
    static FNS: OnceLock<Option<(ShLockShared, ShUnlockShared)>> = OnceLock::new();
    *FNS.get_or_init(|| unsafe {
        let lib = LoadLibraryW(wide("shlwapi.dll").as_ptr());
        if lib.is_null() { return None; }
        let (lock, unlock) = (GetProcAddress(lib, c"SHLockShared".as_ptr().cast())?, GetProcAddress(lib, c"SHUnlockShared".as_ptr().cast())?);
        Some((std::mem::transmute::<_, ShLockShared>(lock), std::mem::transmute::<_, ShUnlockShared>(unlock)))
    })
}

/// Writes `rc` (and optionally `edge`) into shell32's shared `APPBARDATAV2` copy.
pub(super) unsafe fn write_shared(shared: usize, pid: u32, edge: Option<u32>, rc: [i32; 4]) -> bool {
    if shared == 0 || pid == 0 { return false; }
    let Some((lock, unlock)) = shlwapi_shared() else { return false };
    let p = lock(shared as HANDLE, pid);
    if p.is_null() { return false; }
    let base = p as *mut u8;
    if let Some(e) = edge { base.add(0x0C).cast::<u32>().write_unaligned(e); }
    for (i, v) in rc.into_iter().enumerate() { base.add(0x10 + i * 4).cast::<i32>().write_unaligned(v); }
    unlock(p);
    true
}

/// The taskbar strip the bar itself occupies on its monitor, for `ABM_GETTASKBARPOS`.
pub(super) unsafe fn taskbar_strip() -> (u32, RECT) {
    let [l, t, r, b] = crate::barmon::rect();
    let (cx, cy, h) = (r - l, b - t, bar_h());
    if vert() {
        if i18n::style::side() == i18n::style::Side::Left { (ABE_LEFT, RECT { left: l, top: t, right: l + h, bottom: t + cy }) }
        else { (ABE_RIGHT, RECT { left: l + cx - h, top: t, right: l + cx, bottom: t + cy }) }
    } else if at_top() { (ABE_TOP, RECT { left: l, top: t, right: l + cx, bottom: t + h }) }
    else { let bottom = t + cy - dock_gap(); (ABE_BOTTOM, RECT { left: l, top: bottom - h, right: l + cx, bottom }) }
}

pub(super) trait AppBarHost {
    fn is_own_bar(&self, hwnd: isize) -> bool;
    fn monitor_of(&self, rc: [i32; 4]) -> [i32; 4];
    fn primary_mon(&self) -> [i32; 4];
    fn own_work(&self, mon: [i32; 4]) -> [i32; 4];
    fn apply_work(&mut self, mon: [i32; 4]);
    fn notify(&mut self, hwnd: isize, cb: u32);
    fn alive(&self, hwnd: isize) -> bool;
    fn autohide(&self) -> bool;
    fn taskbar(&self) -> (u32, [i32; 4]);
}

pub(super) unsafe fn answer_with(reg: &mut AppBarRegistry, d: &[u8], host: &mut impl AppBarHost) -> LRESULT {
    let Some(m) = parse_appbar_msg(d) else { return 0 };
    if host.is_own_bar(m.hwnd) && matches!(m.message, ABM_NEW | ABM_REMOVE | ABM_QUERYPOS | ABM_SETPOS | ABM_ACTIVATE | ABM_WINDOWPOSCHANGED) { return 1; }
    match m.message {
        ABM_NEW => LRESULT::from(reg.register(m.hwnd, m.callback)),
        ABM_REMOVE => {
            let (mon, notify) = reg.remove(m.hwnd);
            if let Some(mon) = mon { host.apply_work(mon); }
            for (h, cb) in notify { host.notify(h, cb); }
            1
        }
        ABM_QUERYPOS => {
            let mon = host.monitor_of(m.rc);
            reg.query_pos(m.hwnd, mon, host.own_work(mon), m.edge, m.rc).map_or(0, |adj| LRESULT::from(write_shared(m.shared, m.pid, None, adj)))
        }
        ABM_SETPOS => {
            let mon = host.monitor_of(m.rc);
            let own = host.own_work(mon);
            let Some(adj) = reg.query_pos(m.hwnd, mon, own, m.edge, m.rc) else { return 0 };
            if !reg.bars.iter().any(|b| b.hwnd == m.hwnd) || !write_shared(m.shared, m.pid, None, adj) { return 0; }
            let Some((_, dirty, notify)) = reg.set_pos(m.hwnd, mon, own, m.edge, m.rc) else { return 0 };
            for dm in dirty { host.apply_work(dm); }
            for (h, cb) in notify { host.notify(h, cb); }
            1
        }
        ABM_GETSTATE => if host.autohide() { ABS_AUTOHIDE as LRESULT } else { 0 },
        ABM_GETTASKBARPOS => { let (edge, rc) = host.taskbar(); LRESULT::from(write_shared(m.shared, m.pid, Some(edge), rc)) }
        ABM_ACTIVATE | ABM_WINDOWPOSCHANGED | ABM_SETSTATE => 1,
        ABM_GETAUTOHIDEBAR => reg.get_autohide(host.primary_mon(), m.edge, |h| host.alive(h)) as LRESULT,
        ABM_GETAUTOHIDEBAREX => reg.get_autohide(host.monitor_of(m.rc), m.edge, |h| host.alive(h)) as LRESULT,
        ABM_SETAUTOHIDEBAR => LRESULT::from(reg.set_autohide(host.primary_mon(), m.edge, m.hwnd, m.lparam != 0, |h| host.alive(h))),
        ABM_SETAUTOHIDEBAREX => LRESULT::from(reg.set_autohide(host.monitor_of(m.rc), m.edge, m.hwnd, m.lparam != 0, |h| host.alive(h))),
        _ => 0,
    }
}

struct LiveHost { apply: Vec<[i32; 4]>, notify: Vec<(isize, u32)> }
unsafe fn monitor_rect_from(hmon: HMONITOR) -> [i32; 4] {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(hmon, &mut mi) != 0 { let r = mi.rcMonitor; [r.left, r.top, r.right, r.bottom] } else { barmon::rect() }
}
impl AppBarHost for LiveHost {
    fn is_own_bar(&self, hwnd: isize) -> bool { let h = hwnd as HWND; !h.is_null() && (hwnd == BAR.load(Relaxed) || second::is_bar(h)) }
    fn monitor_of(&self, rc: [i32; 4]) -> [i32; 4] { unsafe { monitor_rect_from(MonitorFromRect(&RECT { left: rc[0], top: rc[1], right: rc[2], bottom: rc[3] }, MONITOR_DEFAULTTONEAREST)) } }
    fn primary_mon(&self) -> [i32; 4] { unsafe { monitor_rect_from(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)) } }
    fn own_work(&self, mon: [i32; 4]) -> [i32; 4] { unsafe { placement::own_work_for(mon) } }
    fn apply_work(&mut self, mon: [i32; 4]) { self.apply.push(mon); }
    fn notify(&mut self, hwnd: isize, cb: u32) { self.notify.push((hwnd, cb)); }
    fn alive(&self, hwnd: isize) -> bool { hwnd != 0 && unsafe { IsWindow(hwnd as HWND) != 0 } }
    fn autohide(&self) -> bool { i18n::style::autohide() }
    fn taskbar(&self) -> (u32, [i32; 4]) { let (e, r) = unsafe { taskbar_strip() }; (e, [r.left, r.top, r.right, r.bottom]) }
}

unsafe fn post_pos_changed(hwnd: isize, cb: u32) { if hwnd != 0 && cb != 0 && IsWindow(hwnd as HWND) != 0 { PostMessageW(hwnd as HWND, cb, ABN_POSCHANGED as WPARAM, 0); } }

/// Answers `SHAppBarMessage` (`WM_COPYDATA`, `dwData == 0`) when Explorer's taskbar is absent (`rs-shell`).
pub(super) unsafe fn appbar_answer(d: &[u8]) -> LRESULT {
    let mut host = LiveHost { apply: Vec::new(), notify: Vec::new() };
    let res = REGISTRY.with_borrow_mut(|reg| answer_with(reg, d, &mut host));
    for mon in host.apply { placement::apply_appbar_work(mon); }
    for (h, cb) in host.notify { post_pos_changed(h, cb); }
    res
}

pub(crate) fn work_for(mon: [i32; 4], own_work: [i32; 4]) -> [i32; 4] { REGISTRY.with_borrow(|reg| reg.work_for(mon, own_work)) }
pub(crate) unsafe fn prune_dead() {
    let (dirty, notify) = REGISTRY.with_borrow_mut(|reg| reg.prune_dead(|h| h != 0 && IsWindow(h as HWND) != 0));
    for mon in dirty { placement::apply_appbar_work(mon); }
    for (h, cb) in notify { post_pos_changed(h, cb); }
}
pub(crate) unsafe fn notify_all() { for (h, cb) in REGISTRY.with_borrow(|reg| reg.notify_all()) { post_pos_changed(h, cb); } }
pub(crate) unsafe fn on_bar_destroy(mon: [i32; 4]) -> [i32; 4] {
    REGISTRY.with_borrow_mut(|reg| { let _ = reg.prune_dead(|h| h != 0 && IsWindow(h as HWND) != 0); reg.work_for(mon, mon) })
}
pub(super) fn clear() { REGISTRY.with_borrow_mut(AppBarRegistry::clear); }
