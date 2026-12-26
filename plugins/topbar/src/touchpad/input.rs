//! topbar: the touchpad's contacts through Raw Input, and acting on the swipe they make.

use super::*;
use gesture::{Act, Tracker};
use ptp::{Axis, Frames};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HIDP_CAPS, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidP_GetCaps, HidP_GetUsageValue, HidP_GetUsages, HidP_GetValueCaps, HidP_Input,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWHID, RAWINPUTHEADER, RIDI_PREPARSEDDATA, RID_INPUT, RIM_TYPEHID,
};

const TIP_SWITCH: u16 = 0x42;
const CONTACT_COUNT: u16 = 0x54;
const GENERIC: u16 = 0x01; // HID usage page: generic desktop
const X: u16 = 0x30;
const Y: u16 = 0x31;
/// When no physical size is given: a common touchpad width, with square logical units.
const FALLBACK_WIDTH_MM: f32 = 100.0;

/// A precision touchpad reports continuously while a finger touches; this long without a report, every finger is gone
/// (the report saying so was lost) and the gesture ends as if they were lifted.
const QUIET_MS: u64 = 250;
const LIFT_TIMER: usize = 0x5450; // on the bar, with a procedure of its own

/// One touchpad: its HID report layout, the X and Y axes of each finger collection, its frame in the making and its gesture.
struct Pad {
    pp: Vec<u64>, // HIDP_PREPARSED_DATA, kept 8-byte aligned
    fingers: Vec<(u16, Axis, Axis)>, // (link collection, X, Y)
    frames: Frames,
    track: Tracker,
    last: u64, // GetTickCount64 at its last report
}

thread_local! {
    /// The pads seen, by device handle; None for a device that is no usable precision touchpad (not looked at again).
    static PADS: RefCell<Vec<(isize, Option<Pad>)>> = const { RefCell::new(Vec::new()) };
    static BUF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) }; // one WM_INPUT's data, kept between messages
    /// Our switcher is open for a swipe.
    static SWIPING: Cell<bool> = const { Cell::new(false) };
}

/// WM_INPUT_DEVICE_CHANGE: a pad that went away is forgotten (a new one is looked at on its first report).
pub(crate) fn device_change(wp: WPARAM, lp: LPARAM) {
    if wp == 2 {
        // GIDC_REMOVAL
        PADS.with_borrow_mut(|pads| pads.retain(|&(d, _)| d != lp));
    }
}

impl Pad {
    unsafe fn open(dev: isize) -> Option<Pad> {
        let mut n = 0u32;
        GetRawInputDeviceInfoW(dev as _, RIDI_PREPARSEDDATA, null_mut(), &mut n);
        if n == 0 {
            return None;
        }
        let mut pp = vec![0u64; (n as usize).div_ceil(8)];
        if GetRawInputDeviceInfoW(dev as _, RIDI_PREPARSEDDATA, pp.as_mut_ptr() as _, &mut n) == u32::MAX {
            return None;
        }
        let ppd = pp.as_ptr() as isize;
        let mut caps: HIDP_CAPS = zeroed();
        if HidP_GetCaps(ppd, &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        let mut len = caps.NumberInputValueCaps;
        let mut vc: Vec<HIDP_VALUE_CAPS> = vec![zeroed(); len as usize];
        if len == 0 || HidP_GetValueCaps(HidP_Input, vc.as_mut_ptr(), &mut len, ppd) != HIDP_STATUS_SUCCESS {
            return None;
        }
        vc.truncate(len as usize);
        let usage = |c: &HIDP_VALUE_CAPS| if c.IsRange { c.Anonymous.Range.UsageMin } else { c.Anonymous.NotRange.Usage };
        let cap = |link: u16, u: u16| vc.iter().find(|c| c.UsagePage == GENERIC && c.LinkCollection == link && usage(c) == u);
        let mm = |c: &HIDP_VALUE_CAPS| ptp::mm_per_unit((c.LogicalMin, c.LogicalMax), (c.PhysicalMin, c.PhysicalMax), c.Units, c.UnitsExp);
        let fingers: Vec<(u16, Axis, Axis)> = vc
            .iter()
            .filter(|c| c.UsagePage == GENERIC && usage(c) == X && c.LogicalMax > c.LogicalMin)
            .filter_map(|cx| {
                let cy = cap(cx.LinkCollection, Y).filter(|c| c.LogicalMax > c.LogicalMin)?;
                let fallback = FALLBACK_WIDTH_MM / (cx.LogicalMax - cx.LogicalMin) as f32;
                let (mx, my) = match (mm(cx), mm(cy)) {
                    (Some(x), Some(y)) => (x, y),
                    (Some(x), None) => (x, x),
                    (None, Some(y)) => (y, y),
                    (None, None) => (fallback, fallback),
                };
                Some((cx.LinkCollection, Axis { min: cx.LogicalMin, mm: mx }, Axis { min: cy.LogicalMin, mm: my }))
            })
            .collect();
        (!fingers.is_empty()).then(|| Pad { pp, fingers, frames: Frames::default(), track: Tracker::default(), last: 0 })
    }

    /// One HID report: its fingers go into the frame being built; each complete frame goes to the gesture.
    unsafe fn report(&mut self, report: *const u8, len: u32, take: [Take; 4], acts: &mut Vec<Act>) {
        let Pad { pp, fingers, frames, track, last } = self;
        let pp = pp.as_ptr() as isize;
        let mut cc = 0u32;
        let count = (HidP_GetUsageValue(HidP_Input, DIGITIZER, 0, CONTACT_COUNT, &mut cc, pp, report, len) == HIDP_STATUS_SUCCESS).then_some(cc);
        // read lazily: the fingers of slots past the frame's contact count are not looked at
        let read = fingers.iter().filter_map(|&(link, ax, ay)| {
            let (mut x, mut y) = (0u32, 0u32);
            if HidP_GetUsageValue(HidP_Input, GENERIC, link, X, &mut x, pp, report, len) != HIDP_STATUS_SUCCESS
                || HidP_GetUsageValue(HidP_Input, GENERIC, link, Y, &mut y, pp, report, len) != HIDP_STATUS_SUCCESS
            {
                return None;
            }
            let mut us = [0u16; 8];
            let mut ul = us.len() as u32;
            let tip = HidP_GetUsages(HidP_Input, DIGITIZER, link, us.as_mut_ptr(), &mut ul, pp, report as _, len) == HIDP_STATUS_SUCCESS
                && us[..ul as usize].contains(&TIP_SWITCH);
            Some((tip, (ax.at(x), ay.at(y))))
        });
        frames.report(count, read, |pts| acts.extend(track.frame(pts, take)));
        *last = GetTickCount64();
    }
}

/// WM_INPUT on the bar: the pad's reports go into frames and gestures; a recognized swipe is acted on.
pub(crate) unsafe fn input(lp: LPARAM) {
    let head = size_of::<RAWINPUTHEADER>() as u32;
    let mut n = 0u32;
    if GetRawInputData(lp as HRAWINPUT, RID_INPUT, null_mut(), &mut n, head) != 0 || n < head + 8 {
        return;
    }
    let take = TAKE.get();
    let mut acts = vec![];
    let mut busy = false;
    BUF.with_borrow_mut(|buf| {
        buf.clear();
        buf.resize((n as usize).div_ceil(8), 0);
        if GetRawInputData(lp as HRAWINPUT, RID_INPUT, buf.as_mut_ptr() as _, &mut n, head) == u32::MAX {
            return;
        }
        let base = buf.as_ptr() as *const u8;
        let h = &*(base as *const RAWINPUTHEADER);
        if h.dwType != RIM_TYPEHID {
            return;
        }
        let hid = &*(base.add(head as usize) as *const RAWHID);
        let (size, count) = (hid.dwSizeHid as usize, hid.dwCount as usize);
        if size == 0 || head as usize + 8 + size * count > n as usize {
            return;
        }
        let data = base.add(head as usize + 8); // RAWHID's bRawData
        let dev = h.hDevice as isize;
        PADS.with_borrow_mut(|pads| {
            let i = pads.iter().position(|&(d, _)| d == dev).unwrap_or_else(|| {
                pads.push((dev, Pad::open(dev)));
                pads.len() - 1
            });
            if let Some(pad) = pads[i].1.as_mut() {
                for r in 0..count {
                    pad.report(data.add(r * size), size as u32, take, &mut acts);
                }
                busy = pad.track.busy();
            }
        });
    });
    if busy {
        SetTimer(BAR.load(Relaxed) as HWND, LIFT_TIMER, QUIET_MS as u32, Some(lift)); // each report pushes it back
    }
    acts.into_iter().for_each(|a| act(a));
}

/// The pad went quiet mid-gesture: the fingers are taken as lifted (the switcher switches, the gesture ends).
unsafe extern "system" fn lift(bar: HWND, _: u32, id: usize, _: u32) {
    let now = GetTickCount64();
    let take = TAKE.get();
    let mut acts = vec![];
    let mut busy = false;
    PADS.with_borrow_mut(|pads| {
        for pad in pads.iter_mut().filter_map(|(_, p)| p.as_mut()) {
            if pad.track.busy() && now.saturating_sub(pad.last) >= QUIET_MS {
                pad.frames = Frames::default();
                acts.extend(pad.track.frame(&[], take));
            }
            busy |= pad.track.busy();
        }
    });
    if !busy {
        KillTimer(bar, id);
    }
    acts.into_iter().for_each(|a| act(a));
}

/// A shell surface in front (Task View, Windows' Start or search: CoreWindows of their own; apps sit in an ApplicationFrameWindow).
/// A swipe down closes Task View there; it must not also show the desktop.
unsafe fn shell_surface_in_front() -> bool {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(GetForegroundWindow(), cls.as_mut_ptr(), cls.len() as i32);
    String::from_utf16_lossy(&cls[..n.max(0) as usize]) == "Windows.UI.Core.CoreWindow"
}

/// Our switcher, opened by this swipe, is still open (a click or the last window closing ends it early).
fn swipe_switching() -> bool {
    SWIPING.get() && SWITCHING.load(Relaxed)
}

unsafe fn act(a: Act) {
    let bar = BAR.load(Relaxed) as HWND;
    match a {
        Act::ShowDesktop => {
            if SWITCHING.load(Relaxed) {
                SWITCHING.store(false, Relaxed);
                SWIPING.set(false);
                PostMessageW(bar, ALT_UP, 1, 0);
            } else if !shell_surface_in_front() {
                crate::shared::spawn(i18n::desktop::toggle_shortcut);
            }
        }
        Act::TaskView => {
            if !SWITCHING.load(Relaxed) || !SWIPING.get() {
                PostMessageW(bar, WIN_TAB, 0, 0);
            }
        }
        // the same messages the keyboard hook posts for Alt+Tab, its arrows and the Alt release
        Act::Switch { back } => {
            if !SWITCHING.load(Relaxed) {
                SWIPING.set(true);
                SWITCHING.store(true, Relaxed);
                PostMessageW(bar, ALT_TAB, back as usize, 0);
            }
        }
        Act::Step { back } => {
            if swipe_switching() {
                PostMessageW(bar, ALT_TAB, back as usize, 0);
            }
        }
        Act::Commit | Act::Cancel => {
            if swipe_switching() {
                SWITCHING.store(false, Relaxed);
                PostMessageW(bar, ALT_UP, (a == Act::Cancel) as usize, 0);
            }
            SWIPING.set(false);
        }
    }
}
