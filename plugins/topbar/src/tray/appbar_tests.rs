//! topbar: unit tests for third-party AppBar protocol handling and work-area stacking (#2706).

use super::*;
use super::appbar::*;

const MON1: [i32; 4] = [0, 0, 3840, 2160];
const MON2: [i32; 4] = [-1920, 0, 0, 1080];

fn pack_x64(hwnd: u32, cb: u32, edge: u32, rc: [i32; 4], lparam: i64, msg: u32, shared: usize, pid: u32) -> Vec<u8> {
    let mut d = vec![0u8; 0x40];
    d[0x00..0x04].copy_from_slice(&0x28u32.to_le_bytes());
    d[0x04..0x08].copy_from_slice(&hwnd.to_le_bytes());
    d[0x08..0x0C].copy_from_slice(&cb.to_le_bytes());
    d[0x0C..0x10].copy_from_slice(&edge.to_le_bytes());
    for (i, v) in rc.into_iter().enumerate() {
        d[0x10 + i * 4..0x14 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    d[0x20..0x28].copy_from_slice(&lparam.to_le_bytes());
    d[0x28..0x2C].copy_from_slice(&msg.to_le_bytes());
    d[0x30..0x38].copy_from_slice(&(shared as u64).to_le_bytes());
    d[0x38..0x3C].copy_from_slice(&pid.to_le_bytes());
    d
}

fn pack_wow64(hwnd: u32, cb: u32, edge: u32, rc: [i32; 4], lparam: i64, msg: u32, shared: u32, pid: u32) -> Vec<u8> {
    let mut d = vec![0u8; 0x38];
    d[0x00..0x04].copy_from_slice(&0x28u32.to_le_bytes());
    d[0x04..0x08].copy_from_slice(&hwnd.to_le_bytes());
    d[0x08..0x0C].copy_from_slice(&cb.to_le_bytes());
    d[0x0C..0x10].copy_from_slice(&edge.to_le_bytes());
    for (i, v) in rc.into_iter().enumerate() {
        d[0x10 + i * 4..0x14 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    d[0x20..0x28].copy_from_slice(&lparam.to_le_bytes());
    d[0x28..0x2C].copy_from_slice(&msg.to_le_bytes());
    d[0x2C..0x30].copy_from_slice(&shared.to_le_bytes());
    d[0x30..0x34].copy_from_slice(&pid.to_le_bytes());
    d
}

struct SharedBuf {
    h: HANDLE,
    pid: u32,
    free: unsafe extern "system" fn(HANDLE, u32) -> i32,
    lock: unsafe extern "system" fn(HANDLE, u32) -> *mut core::ffi::c_void,
    unlock: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
}

impl SharedBuf {
    unsafe fn new() -> Self {
        let lib = LoadLibraryW(wide("shlwapi.dll").as_ptr());
        assert!(!lib.is_null());
        let alloc: unsafe extern "system" fn(*const core::ffi::c_void, u32, u32) -> HANDLE =
            std::mem::transmute(GetProcAddress(lib, c"SHAllocShared".as_ptr().cast()).expect("SHAllocShared"));
        let free = std::mem::transmute(GetProcAddress(lib, c"SHFreeShared".as_ptr().cast()).expect("SHFreeShared"));
        let lock = std::mem::transmute(GetProcAddress(lib, c"SHLockShared".as_ptr().cast()).expect("SHLockShared"));
        let unlock = std::mem::transmute(GetProcAddress(lib, c"SHUnlockShared".as_ptr().cast()).expect("SHUnlockShared"));
        let pid = std::process::id();
        let h = alloc(core::ptr::null(), 0x28, pid);
        assert!(!h.is_null());
        Self { h, pid, free, lock, unlock }
    }

    unsafe fn read_edge_rc(&self) -> (u32, [i32; 4]) {
        let p = (self.lock)(self.h, self.pid);
        assert!(!p.is_null());
        let b = p as *const u8;
        let edge = b.add(0x0C).cast::<u32>().read_unaligned();
        let rc = std::array::from_fn(|i| b.add(0x10 + i * 4).cast::<i32>().read_unaligned());
        (self.unlock)(p);
        (edge, rc)
    }
}

impl Drop for SharedBuf {
    fn drop(&mut self) {
        unsafe { (self.free)(self.h, self.pid); }
    }
}

#[test]
fn parses_appbar_wire_messages_for_x64_and_wow64() {
    let high_bit = 0x8001_0020u32;
    let x = pack_x64(high_bit, 0x8001, ABE_TOP, [-1920, 0, 0, 50], -7, ABM_SETPOS, 0x1234_5678_9ABC, 4242);
    let mx = parse_appbar_msg(&x).expect("x64");
    assert_eq!(mx, AppBarMsg {
        cb_size: 0x28, hwnd: high_bit as isize, callback: 0x8001, edge: ABE_TOP,
        rc: [-1920, 0, 0, 50], lparam: -7, message: ABM_SETPOS, shared: 0x1234_5678_9ABC, pid: 4242,
    });
    assert!(mx.hwnd > 0, "bit 31 must be zero-extended, not sign-extended");

    let w = pack_wow64(high_bit, 0x400, ABE_LEFT, [0, 0, 48, 1080], 1, ABM_SETAUTOHIDEBAR, 0, 77);
    let mw = parse_appbar_msg(&w).expect("wow64");
    assert_eq!(mw, AppBarMsg {
        cb_size: 0x28, hwnd: high_bit as isize, callback: 0x400, edge: ABE_LEFT,
        rc: [0, 0, 48, 1080], lparam: 1, message: ABM_SETAUTOHIDEBAR, shared: 0, pid: 77,
    });
    assert!(mw.hwnd > 0);

    assert!(parse_appbar_msg(&w[..0x33]).is_none());
}

#[test]
fn yasb_top_bar_stacks_with_topbar_bottom_strip() {
    let mut reg = AppBarRegistry::default();
    let own = [0, 0, 3840, 2070]; // topbar owns 90px at bottom
    assert!(reg.register(101, 0x8001));
    assert!(!reg.register(101, 0x8001), "duplicate ABM_NEW returns false");
    assert!(!reg.register(0, 0x8001), "null HWND rejected");

    let q = reg.query_pos(101, MON1, own, ABE_TOP, [0, 0, 3840, 50]).unwrap();
    assert_eq!(q, [0, 0, 3840, 50]);
    let (adj, dirty, notify) = reg.set_pos(101, MON1, own, ABE_TOP, q).unwrap();
    assert_eq!(adj, [0, 0, 3840, 50]);
    assert_eq!(dirty, vec![MON1]);
    assert!(notify.is_empty());
    assert_eq!(reg.work_for(MON1, own), [0, 50, 3840, 2070]);

    // Removing restores topbar's own work area.
    let (mon, notify) = reg.remove(101);
    assert_eq!(mon, Some(MON1));
    assert!(notify.is_empty());
    assert_eq!(reg.work_for(MON1, own), own);
}

#[test]
fn same_edge_and_perpendicular_bars_stack_without_oscillation() {
    let mut reg = AppBarRegistry::default();
    let own = [0, 48, 3840, 2160]; // topbar at top (48px)
    assert!(reg.register(1, 0x9001));
    assert!(reg.register(2, 0x9002));
    assert!(reg.register(3, 0x9003));

    // Bar 1 on top stacks below topbar's 48px strip.
    let (r1, _, n1) = reg.set_pos(1, MON1, own, ABE_TOP, [0, 0, 3840, 50]).unwrap();
    assert_eq!(r1, [0, 48, 3840, 98]);
    assert!(n1.is_empty());

    // Bar 2 also on top stacks below bar 1.
    let (r2, _, _) = reg.set_pos(2, MON1, own, ABE_TOP, [0, 0, 3840, 30]).unwrap();
    assert_eq!(r2, [0, 98, 3840, 128]);

    // Bar 3 on left clips its top to bar 2's bottom.
    let (r3, _, _) = reg.set_pos(3, MON1, own, ABE_LEFT, [0, 0, 60, 2160]).unwrap();
    assert_eq!(r3, [0, 128, 60, 2160]);
    assert_eq!(reg.work_for(MON1, own), [60, 128, 3840, 2160]);

    // Bar 1 grows from 50px to 60px: stays ahead of bar 2, notifies bar 2 and bar 3.
    let (r1b, _, n1b) = reg.set_pos(1, MON1, own, ABE_TOP, [0, 0, 3840, 60]).unwrap();
    assert_eq!(r1b, [0, 48, 3840, 108]);
    assert_eq!(n1b, vec![(2, 0x9002), (3, 0x9003)]);

    // Bar 2 re-queries and shifts down; only bar 3 (after bar 2) is notified.
    let (r2b, _, n2b) = reg.set_pos(2, MON1, own, ABE_TOP, [0, 0, 3840, 30]).unwrap();
    assert_eq!(r2b, [0, 108, 3840, 138]);
    assert_eq!(n2b, vec![(3, 0x9003)]);

    // Re-confirming identical position produces zero notifications (no loop).
    let (r2c, _, n2c) = reg.set_pos(2, MON1, own, ABE_TOP, r2b).unwrap();
    assert_eq!(r2c, r2b);
    assert!(n2c.is_empty());
}

#[test]
fn monitor_move_zero_strip_degenerate_and_dead_pruning() {
    let mut reg = AppBarRegistry::default();
    assert!(reg.register(10, 0x8010));
    assert!(reg.register(20, 0x8020));

    // Place bar 10 and bar 20 on negative-coordinate monitor MON2.
    let (r10, _, _) = reg.set_pos(10, MON2, MON2, ABE_TOP, [-1920, 0, 0, 40]).unwrap();
    assert_eq!(r10, [-1920, 0, 0, 40]);
    let (r20, _, _) = reg.set_pos(20, MON2, MON2, ABE_TOP, [-1920, 0, 0, 30]).unwrap();
    assert_eq!(r20, [-1920, 40, 0, 70]);
    assert_eq!(reg.work_for(MON2, MON2), [-1920, 70, 0, 1080]);

    // Move bar 10 to MON1: both monitors become dirty, bar 20 on MON2 is notified.
    let (r10m, dirty, notify) = reg.set_pos(10, MON1, MON1, ABE_RIGHT, [3780, 0, 3840, 2160]).unwrap();
    assert_eq!(r10m, [3780, 0, 3840, 2160]);
    assert_eq!(dirty, vec![MON1, MON2]);
    assert_eq!(notify, vec![(20, 0x8020)]);
    assert_eq!(reg.work_for(MON1, MON1), [0, 0, 3780, 2160]);

    // Zero-thickness ABM_SETPOS releases the strip cleanly.
    let _ = reg.set_pos(10, MON1, MON1, ABE_RIGHT, [3840, 0, 3840, 2160]).unwrap();
    assert_eq!(reg.work_for(MON1, MON1), MON1);

    // A broken full-screen reservation cannot collapse work_for to an empty rect.
    let _ = reg.set_pos(10, MON1, MON1, ABE_TOP, MON1).unwrap();
    assert_eq!(reg.work_for(MON1, MON1), MON1);

    // Pruning dead bar 10 frees MON1 and leaves live bar 20 on MON2 intact.
    assert!(reg.set_autohide(MON1, ABE_BOTTOM, 10, true, |_| true));
    let (dirty, _) = reg.prune_dead(|h| h == 20);
    assert_eq!(dirty, vec![MON1]);
    assert_eq!(reg.get_autohide(MON1, ABE_BOTTOM, |h| h == 20), 0);
    assert_eq!(reg.work_for(MON2, MON2), [-1920, 70, 0, 1080]);
}

#[test]
fn autohide_bar_slot_enforces_one_live_owner_per_monitor_edge() {
    let mut reg = AppBarRegistry::default();
    assert!(!reg.set_autohide(MON1, 9, 1, true, |_| true));
    assert!(!reg.set_autohide(MON1, ABE_TOP, 0, true, |_| true));
    assert!(reg.set_autohide(MON1, ABE_TOP, 1, true, |_| true));
    assert_eq!(reg.get_autohide(MON1, ABE_TOP, |_| true), 1);
    assert_eq!(reg.get_autohide(MON2, ABE_TOP, |_| true), 0);
    assert!(!reg.set_autohide(MON1, ABE_TOP, 2, true, |_| true), "live bar 1 owns edge");
    assert!(reg.set_autohide(MON1, ABE_TOP, 2, true, |h| h == 2), "dead bar 1 can be replaced");
    assert_eq!(reg.get_autohide(MON1, ABE_TOP, |_| true), 2);
    assert!(reg.set_autohide(MON1, ABE_TOP, 2, false, |_| true));
    assert_eq!(reg.get_autohide(MON1, ABE_TOP, |_| true), 0);
}

struct MockHost {
    own_bar: isize,
    autohide_on: bool,
    applied: Vec<[i32; 4]>,
    notified: Vec<(isize, u32)>,
}

impl AppBarHost for MockHost {
    fn is_own_bar(&self, hwnd: isize) -> bool { hwnd == self.own_bar }
    fn monitor_of(&self, rc: [i32; 4]) -> [i32; 4] { if rc[0] < 0 { MON2 } else { MON1 } }
    fn primary_mon(&self) -> [i32; 4] { MON1 }
    fn own_work(&self, mon: [i32; 4]) -> [i32; 4] { if mon == MON1 { [0, 0, 3840, 2070] } else { MON2 } }
    fn apply_work(&mut self, mon: [i32; 4]) { self.applied.push(mon); }
    fn notify(&mut self, hwnd: isize, cb: u32) { self.notified.push((hwnd, cb)); }
    fn alive(&self, hwnd: isize) -> bool { hwnd != 0 }
    fn autohide(&self) -> bool { self.autohide_on }
    fn taskbar(&self) -> (u32, [i32; 4]) { (ABE_BOTTOM, [0, 2070, 3840, 2160]) }
}

#[test]
fn end_to_end_shared_memory_roundtrip_and_own_bar_exclusion() {
    unsafe {
        let own_bar: u32 = 0x1111;
        let yasb: u32 = 0x2222;
        let rain: u32 = 0x3333;
        let buf = SharedBuf::new();
        let mut reg = AppBarRegistry::default();
        let mut host = MockHost { own_bar: own_bar as isize, autohide_on: false, applied: Vec::new(), notified: Vec::new() };

        // Re-entrant own BAR calls succeed without registering or touching work area / shared memory.
        assert_eq!(answer_with(&mut reg, &pack_x64(own_bar, 0x8000, 0, [0; 4], 0, ABM_NEW, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(own_bar, 0, ABE_BOTTOM, [0, 2070, 3840, 2160], 0, ABM_SETPOS, 0, buf.pid), &mut host), 1);
        assert!(host.applied.is_empty());

        // ABM_GETSTATE reflects autohide().
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, 0, [0; 4], 0, ABM_GETSTATE, 0, buf.pid), &mut host), 0);
        host.autohide_on = true;
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, 0, [0; 4], 0, ABM_GETSTATE, 0, buf.pid), &mut host), ABS_AUTOHIDE as LRESULT);

        // ABM_GETTASKBARPOS works through SHAllocShared.
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, 0, [0; 4], 0, ABM_GETTASKBARPOS, buf.h as usize, buf.pid), &mut host), 1);
        assert_eq!(buf.read_edge_rc(), (ABE_BOTTOM, [0, 2070, 3840, 2160]));

        // ABM_ACTIVATE / ABM_WINDOWPOSCHANGED / ABM_SETSTATE succeed with shared == 0.
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, 0, [0; 4], 0, ABM_ACTIVATE, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, 0, [0; 4], 0, ABM_WINDOWPOSCHANGED, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, 0, [0; 4], 0, ABM_SETSTATE, 0, buf.pid), &mut host), 1);

        // Unregistered ABM_SETPOS is rejected.
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, ABE_TOP, [0, 0, 3840, 50], 0, ABM_SETPOS, buf.h as usize, buf.pid), &mut host), 0);

        // YASB registers with shared == 0, queries, and sets pos (x64 layout).
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0x8100, 0, [0; 4], 0, ABM_NEW, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, ABE_TOP, [0, 0, 3840, 50], 0, ABM_QUERYPOS, buf.h as usize, buf.pid), &mut host), 1);
        assert_eq!(buf.read_edge_rc().1, [0, 0, 3840, 50]);
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, ABE_TOP, [0, 0, 3840, 50], 0, ABM_SETPOS, buf.h as usize, buf.pid), &mut host), 1);
        assert_eq!(buf.read_edge_rc().1, [0, 0, 3840, 50]);
        assert_eq!(host.applied, vec![MON1]);
        assert_eq!(reg.work_for(MON1, [0, 0, 3840, 2070]), [0, 50, 3840, 2070]);

        // Second bar stacks below YASB using WoW64 layout if handle fits in 32 bits, else x64.
        assert_eq!(answer_with(&mut reg, &pack_x64(rain, 0x8200, 0, [0; 4], 0, ABM_NEW, 0, buf.pid), &mut host), 1);
        let q2 = if (buf.h as usize) <= u32::MAX as usize {
            pack_wow64(rain, 0, ABE_TOP, [0, 0, 3840, 30], 0, ABM_SETPOS, buf.h as u32, buf.pid)
        } else {
            pack_x64(rain, 0, ABE_TOP, [0, 0, 3840, 30], 0, ABM_SETPOS, buf.h as usize, buf.pid)
        };
        assert_eq!(answer_with(&mut reg, &q2, &mut host), 1);
        assert_eq!(buf.read_edge_rc().1, [0, 50, 3840, 80]);
        assert_eq!(reg.work_for(MON1, [0, 0, 3840, 2070]), [0, 80, 3840, 2070]);

        // ABM_SETAUTOHIDEBAR / ABM_GETAUTOHIDEBAREX roundtrip.
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, ABE_LEFT, [0; 4], 1, ABM_SETAUTOHIDEBAR, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, ABE_LEFT, [0; 4], 0, ABM_GETAUTOHIDEBAR, 0, buf.pid), &mut host), yasb as LRESULT);
        assert_eq!(answer_with(&mut reg, &pack_x64(rain, 0, ABE_RIGHT, MON2, 1, ABM_SETAUTOHIDEBAREX, 0, buf.pid), &mut host), 1);
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, ABE_RIGHT, MON2, 0, ABM_GETAUTOHIDEBAREX, 0, buf.pid), &mut host), rain as LRESULT);

        // Removing YASB updates MON1 work area and notifies Rainmeter.
        host.applied.clear();
        host.notified.clear();
        assert_eq!(answer_with(&mut reg, &pack_x64(yasb, 0, 0, [0; 4], 0, ABM_REMOVE, 0, buf.pid), &mut host), 1);
        assert_eq!(host.applied, vec![MON1]);
        assert_eq!(host.notified, vec![(rain as isize, 0x8200)]);
        assert_eq!(answer_with(&mut reg, &pack_x64(0, 0, ABE_LEFT, [0; 4], 0, ABM_GETAUTOHIDEBAR, 0, buf.pid), &mut host), 0);
    }
}

#[test]
fn degenerate_full_span_set_pos_keeps_avail_for_and_work_for_consistent() {
    let own = [0, 0, 3840, 2070];
    for (edge, full_req) in [
        (ABE_TOP, MON1),
        (ABE_BOTTOM, MON1),
        (ABE_LEFT, MON1),
        (ABE_RIGHT, MON1),
    ] {
        let mut reg = AppBarRegistry::default();
        assert!(reg.register(10, 0x8010));
        assert!(reg.register(20, 0x8020));
        assert!(reg.register(30, 0x8030));

        // Bar 10 requests a degenerate full-span strip on `edge`.
        let _ = reg.set_pos(10, MON1, own, edge, full_req).unwrap();
        assert_eq!(reg.work_for(MON1, own), own);
        assert_eq!(reg.avail_for(20, MON1, own), own, "later bar must see uncollapsed avail for edge {edge}");

        // Bar 20 can still claim a normal 50px top strip cleanly.
        let (r20, _, _) = reg.set_pos(20, MON1, own, ABE_TOP, [0, 0, 3840, 50]).unwrap();
        assert_eq!(r20, [0, 0, 3840, 50]);
        assert_eq!(reg.work_for(MON1, own), [0, 50, 3840, 2070]);
        assert_eq!(reg.avail_for(30, MON1, own), reg.work_for(MON1, own));
    }

    // Cumulative collapse: bar 1 takes 1000px on left, bar 2 tries to take the remaining 920px on right.
    let mon = [0, 0, 1920, 1080];
    let mut reg = AppBarRegistry::default();
    assert!(reg.register(1, 0x8001));
    assert!(reg.register(2, 0x8002));
    assert!(reg.register(3, 0x8003));
    let _ = reg.set_pos(1, mon, mon, ABE_LEFT, [0, 0, 1000, 1080]).unwrap();
    let _ = reg.set_pos(2, mon, mon, ABE_RIGHT, [1000, 0, 1920, 1080]).unwrap();
    assert_eq!(reg.work_for(mon, mon), [1000, 0, 1920, 1080]);
    assert_eq!(reg.avail_for(3, mon, mon), [1000, 0, 1920, 1080]);
}

#[test]
fn left_and_right_secondary_bars_stack_with_third_party_appbars() {
    use crate::workarea::{Edge, bar_rect_edge, pairs_drifted, strip_on_edge, work_edge};
    let side = [1920, 0, 3840, 1280];

    // Left secondary bar (60px) + third-party Top (50px) and Left (40px) AppBars.
    let left_bar = bar_rect_edge(side, 60, Edge::Left);
    let left_own = work_edge(side, strip_on_edge(side, left_bar, Edge::Left), Edge::Left);
    assert_eq!(left_own, [1980, 0, 3840, 1280]);
    let mut reg = AppBarRegistry::default();
    assert!(reg.register(1, 0x9001));
    assert!(reg.register(2, 0x9002));
    let (top_rc, _, _) = reg.set_pos(1, side, left_own, ABE_TOP, [1920, 0, 3840, 50]).unwrap();
    assert_eq!(top_rc, [1980, 0, 3840, 50]);
    let (left_rc, _, _) = reg.set_pos(2, side, left_own, ABE_LEFT, [1920, 0, 1960, 1280]).unwrap();
    assert_eq!(left_rc, [1980, 50, 2020, 1280]);
    let expected_left = reg.work_for(side, left_own);
    assert_eq!(expected_left, [2020, 50, 3840, 1280]);
    assert!(!pairs_drifted(None, &[(expected_left, expected_left)]));
    assert!(pairs_drifted(None, &[(expected_left, left_own)]));
    assert!(pairs_drifted(None, &[(expected_left, side)]));

    // Right secondary bar (60px) + third-party Right (40px) and Bottom (48px) AppBars.
    let right_bar = bar_rect_edge(side, 60, Edge::Right);
    let right_own = work_edge(side, strip_on_edge(side, right_bar, Edge::Right), Edge::Right);
    assert_eq!(right_own, [1920, 0, 3780, 1280]);
    let mut reg_r = AppBarRegistry::default();
    assert!(reg_r.register(3, 0x9003));
    assert!(reg_r.register(4, 0x9004));
    let (right_rc, _, _) = reg_r.set_pos(3, side, right_own, ABE_RIGHT, [3800, 0, 3840, 1280]).unwrap();
    assert_eq!(right_rc, [3740, 0, 3780, 1280]);
    let (bot_rc, _, _) = reg_r.set_pos(4, side, right_own, ABE_BOTTOM, [1920, 1232, 3840, 1280]).unwrap();
    assert_eq!(bot_rc, [1920, 1232, 3740, 1280]);
    let expected_right = reg_r.work_for(side, right_own);
    assert_eq!(expected_right, [1920, 0, 3740, 1232]);
    assert!(!pairs_drifted(None, &[(expected_right, expected_right)]));
    assert!(pairs_drifted(None, &[(expected_right, right_own)]));

    // Auto-hidden Left/Right secondary bar (zero strip) still preserves third-party AppBar strip.
    let hidden_own = work_edge(side, 0, Edge::Left);
    assert_eq!(hidden_own, side);
    assert_eq!(reg.work_for(side, hidden_own), [2020, 50, 3840, 1280]);
}
