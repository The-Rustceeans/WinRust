//! The Oxid dock on the other monitors: the main dock itself, drawn and hit-tested by the same code (mac.rs and
//! `layout`), with this monitor's scale, buttons, hover and fades lent to it for the call. So whatever the main dock
//! shows (search, tray, network, sound, the bell, the clock) is here too, on real glass.

use super::layout::{Entry, entries, pick};
use super::monitors::real_bar;
use super::*;
use crate::{HV, PRIMARY_N, PRESS, liquid, mac};

pub(super) const FOLLOW_TIMER: usize = 41;
pub(super) const FRAME_TIMER: usize = 4;
pub(super) const WALL_TIMER: usize = 43;
pub(super) const EDGE_TIMER: usize = 44;

/// The parts "Several monitors" leaves out of the other bars.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Hides {
    pub(crate) start: bool,
    pub(crate) search: bool,
    pub(crate) tray: bool,
    pub(crate) clock: bool,
    pub(crate) widgets: bool,
}

/// What a dock keeps between two frames: its hover fades, its last click, and the window last seen under it.
struct State {
    hv: HashMap<i32, (f32, u64)>,
    press: (i32, u64),
    under: (bool, [i32; 4]),
}

impl Default for State {
    fn default() -> Self {
        State { hv: HashMap::new(), press: (i32::MIN, 0), under: (false, [0; 4]) }
    }
}

thread_local! {
    static LENT: Cell<Option<Hides>> = const { Cell::new(None) }; // set while the main dock's code runs for another monitor
    static STATES: RefCell<HashMap<isize, State>> = RefCell::new(HashMap::new());
    static AGE: Cell<u32> = const { Cell::new(0) };
}

/// What the dock being drawn or measured leaves out: nothing on the main one.
pub(crate) fn hides() -> Hides {
    LENT.get().unwrap_or_default()
}

/// The dock being drawn or measured is another monitor's.
pub(crate) fn lent() -> bool {
    LENT.get().is_some()
}

/// The icon of `b` for the dock being drawn: at the monitor's own pixel size on another one.
pub(crate) unsafe fn icon_for(b: &Btn, ic: HICON) -> HICON {
    if lent() { crisp_icon(b, ic) } else { ic }
}

/// The BTNS indices of a dock's cells. Start always holds the first one (`Hides::start` gives it no width): the main
/// dock's code counts on it there.
fn cells(entries: &[Entry], own: Option<isize>, no_pins: bool) -> Vec<usize> {
    pick(entries, own, false, no_pins)
}

/// Runs `f` with the buttons of the monitor `mon` in place of the main dock's; `f` gets their BTNS indices.
unsafe fn with_cells<R>(mon: isize, f: impl FnOnce(&[usize]) -> R) -> R {
    let own = (crate::opt(crate::Opt::OwnMonitor) != 0).then_some(mon);
    let list = cells(&entries(), own, crate::opt(crate::Opt::SecondNoPins) != 0);
    let hides = Hides {
        start: crate::opt(crate::Opt::SecondNoStart) != 0,
        search: crate::opt(crate::Opt::SecondNoSearch) != 0,
        tray: crate::opt(crate::Opt::SecondNoTray) != 0,
        clock: crate::opt(crate::Opt::SecondNoClock) != 0,
        widgets: crate::opt(crate::Opt::SecondNoWidgets) != 0,
    };
    let mine: Vec<Btn> = BTNS.with_borrow(|b| list.iter().filter_map(|&i| b.get(i).cloned()).collect());
    let n = PRIMARY_N.replace(mine.len());
    let was = LENT.replace(Some(hides));
    let main = BTNS.replace(mine);
    let out = f(&list);
    BTNS.set(main);
    LENT.set(was);
    PRIMARY_N.set(n);
    out
}

/// `with_cells` for the dock `hwnd`, at its monitor's scale.
pub(super) unsafe fn as_dock<R>(hwnd: HWND, f: impl FnOnce(&[usize]) -> R) -> R {
    let mon = super::monitor_of(hwnd).unwrap_or_else(|| MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
    at_monitor(hwnd, || with_cells(crate::mon_id(mon), f))
}

/// A dock `w` wide and `h` high in the middle of the monitor's bottom edge, `gap` above it.
fn centered([l, _, r, b]: [i32; 4], w: i32, h: i32, gap: i32) -> [i32; 4] {
    let x = l + (r - l - w) / 2;
    [x, b - gap - h, x + w, b - gap]
}

/// Where the dock of the monitor `m` (`id`: its `mon_id`) stands, at the scale in effect.
pub(super) unsafe fn place_of(m: [i32; 4], id: isize) -> [i32; 4] {
    let w = with_cells(id, |_| mac::fitted_w(m[2] - m[0]));
    centered(m, w, bar_h(), crate::dock_gap())
}

/// Paints a dock: its glass, then `content` over it.
unsafe fn glass_bar(hwnd: HWND, content: impl FnOnce(HDC, RECT, [HFONT; 4])) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hwnd, &mut cr);
    let (w, h) = (cr.right, cr.bottom);
    let (dc, bits) = if w > 1 && h > 1 {
        FRAMES.with_borrow_mut(|frames| {
            let slot = frames.entry(hwnd).or_insert_with(|| Cell::new(FrameBuf::EMPTY));
            frame_buffer(slot, wdc, w, h, true)
        })
    } else {
        (null_mut(), null_mut())
    };
    if !dc.is_null() && !bits.is_null() {
        std::slice::from_raw_parts_mut(bits, (w * h) as usize).fill(0);
        let _frame = liquid::frame(dc, bits, w, h);
        liquid::home(super::dock_anim::home_pos(hwnd));
        liquid::base(hwnd, bits, w, h, mac::radius(h), liquid::Mat::Bar, true);
        liquid::home(None);
        SetBkMode(dc, TRANSPARENT as i32);
        let fonts = bar_fonts();
        let of = SelectObject(dc, fonts[0]);
        content(dc, cr, fonts);
        liquid::present(hwnd, dc, bits, w, h);
        SelectObject(dc, of);
        super::dock_anim::note_painted(hwnd);
    }
    EndPaint(hwnd, &ps);
}

/// Where the dock's window stands at rest, shown or not.
pub(super) unsafe fn stands(hwnd: HWND) -> [i32; 4] {
    if let Some(r) = super::dock_anim::home_rect(hwnd) { return r; }
    let mut r: RECT = zeroed();
    GetWindowRect(hwnd, &mut r);
    [r.left, r.top, r.right, r.bottom]
}

/// The pointer calls the dock `b` of the monitor `m`, or keeps it: anywhere on the bottom edge, as the main dock, and
/// once it is `shown` down from its top, the gap under it included.
pub(super) fn over([l, _, r, bottom]: [i32; 4], b: [i32; 4], (x, y): (i32, i32), shown: bool) -> bool {
    x >= l && x < r && y < bottom && (y == bottom - 1 || (shown && y >= b[1]))
}

/// While the dock may hide, the pointer at the edge is looked for often: no window event tells of it.
pub(super) unsafe fn watch(hwnd: HWND, on: bool) {
    thread_local! { static WATCHED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) }; }
    let id = hwnd as isize;
    if WATCHED.with_borrow(|w| w.contains(&id)) == on {
        return;
    }
    if on {
        SetTimer(hwnd, EDGE_TIMER, 50, None);
        WATCHED.with_borrow_mut(|w| w.push(id));
    } else {
        KillTimer(hwnd, EDGE_TIMER);
        WATCHED.with_borrow_mut(|w| w.retain(|&x| x != id));
    }
}

/// Moves the dock to where its contents want it.
pub(super) unsafe fn follow(hwnd: HWND) {
    KillTimer(hwnd, FOLLOW_TIMER);
    let Some((_, m)) = bars().into_iter().find(|b| b.0 == hwnd) else { return };
    let b = real_bar(m);
    at_monitor(hwnd, || {
        let (px, py) = super::dock_anim::update_home(hwnd, b, m[3]);
        SetWindowPos(hwnd, null_mut(), px, py, b[2] - b[0], b[3] - b[1], SWP_NOZORDER | SWP_NOACTIVATE);
        InvalidateRect(hwnd, null(), 0);
    });
}

/// The BTNS index or the element at `x`.
pub(super) unsafe fn hit(hwnd: HWND, x: i32) -> i32 {
    as_dock(hwnd, |list| match crate::buttons::hit(hwnd, x, 0) {
        k if k >= 0 => list.get(k as usize).map_or(NONE, |&i| i as i32),
        k => k,
    })
}

/// Screen x of the middle of the button with the BTNS index `i`, None when it is not here.
pub(super) unsafe fn button_cx(hwnd: HWND, i: i32) -> Option<i32> {
    let (mut c, mut b): (RECT, RECT) = (zeroed(), zeroed());
    GetClientRect(hwnd, &mut c);
    GetWindowRect(hwnd, &mut b);
    as_dock(hwnd, |list| {
        let k = list.iter().position(|&x| x as i32 == i)? as i32;
        let l = crate::layout(c.right);
        Some(b.left + l.btn_pos(k) + l.btn_width(k) / 2)
    })
}

/// Where the tray icon `index` (into TAPPS) is drawn, None when only the flyout shows it.
pub(super) unsafe fn tray_rect(hwnd: HWND, index: usize) -> Option<RECT> {
    let mut c: RECT = zeroed();
    GetClientRect(hwnd, &mut c);
    as_dock(hwnd, |_| {
        let k = crate::tray::bar_idx().iter().position(|&i| i == index)?;
        let size = sc(crate::tray::tray_px());
        let x = crate::layout(c.right).apps.0 + crate::tray::tray_slot(k, crate::tray::chevron_shown()) as i32 * sc(24);
        let (left, top) = (x + (sc(24) - size) / 2, c.bottom / 2 - size / 2);
        Some(RECT { left, top, right: left + size, bottom: top + size })
    })
}

/// The tray icon under the slot `h` of `hit` (None for the chevron) and the slot itself.
pub(super) unsafe fn tray_cell(hwnd: HWND, h: i32) -> Option<(Option<usize>, RECT)> {
    let mut c: RECT = zeroed();
    GetClientRect(hwnd, &mut c);
    as_dock(hwnd, |_| {
        let chevron = crate::tray::chevron_shown();
        let (index, slot) = match (h - TAPP) as usize {
            0 => (None, 0),
            k => (Some(*crate::tray::bar_idx().get(k - 1)?), crate::tray::tray_slot(k - 1, chevron)),
        };
        let left = crate::layout(c.right).apps.0 + slot as i32 * sc(24);
        Some((index, RECT { left, right: left + sc(24), ..c }))
    })
}

pub(super) unsafe fn paint(hwnd: HWND) {
    let hot = if HOT.get().0 == hwnd { HOT.get().1 } else { NONE };
    as_dock(hwnd, |list| {
        let state = STATES.with_borrow_mut(|s| s.remove(&(hwnd as isize))).unwrap_or_default();
        let key = if hot >= 0 { list.iter().position(|&i| i as i32 == hot).map_or(NONE, |k| k as i32) } else { hot };
        let main = (crate::HOT.replace(key), HV.replace(state.hv), PRESS.replace(state.press), crate::BUSY.replace(false));
        glass_bar(hwnd, |dc, cr, fonts| mac::paint(dc, cr, fonts));
        let mut c: RECT = zeroed();
        GetClientRect(hwnd, &mut c);
        let room = bars().iter().find(|b| b.0 == hwnd).map_or(0, |b| b.1[2] - b.1[0]);
        if room > 0 && c.right != mac::fitted_w(room) {
            SetTimer(hwnd, FOLLOW_TIMER, 1, None); // after the frame, not inside it
        }
        if crate::BUSY.get() {
            winrust_common::frames::next(hwnd, FRAME_TIMER); // as the main dock: a 16 ms timer armed per frame can take two ticks (31 ms)
        } else {
            KillTimer(hwnd, FRAME_TIMER);
        }
        crate::HOT.set(main.0);
        let hv = HV.replace(main.1);
        let press = PRESS.replace(main.2);
        crate::BUSY.set(main.3);
        STATES.with_borrow_mut(|s| s.insert(hwnd as isize, State { hv, press, ..state_rest(state.under) }));
    });
}

fn state_rest(under: (bool, [i32; 4])) -> State {
    State { under, ..State::default() }
}

/// Flashes the element `h` (as `hit` gives it), as a click on the main dock does.
pub(super) unsafe fn press(hwnd: HWND, h: i32) {
    let key = if h >= 0 { as_dock(hwnd, |list| list.iter().position(|&i| i as i32 == h).map_or(NONE, |k| k as i32)) } else { h };
    let now = crate::now_ms();
    STATES.with_borrow_mut(|s| s.entry(hwnd as isize).or_default().press = (key, now));
    InvalidateRect(hwnd, null(), 0);
}

/// Forgets the dock `hwnd`, which closes.
pub(super) unsafe fn forget(hwnd: HWND) {
    watch(hwnd, false);
    super::dock_anim::forget(hwnd);
    STATES.with_borrow_mut(|s| s.remove(&(hwnd as isize)));
    liquid::forget(hwnd);
}

/// The glass copies the screen again.
pub(super) unsafe fn refresh(hwnd: HWND) {
    KillTimer(hwnd, WALL_TIMER);
    liquid::refresh(hwnd);
    InvalidateRect(hwnd, null(), 0);
}

/// Once a second, as `mac::tick` for the main dock: the glass is made anew when what lies under it moved.
pub(crate) unsafe fn tick() {
    let fg = GetForegroundWindow();
    let every = i18n::style::glass_cfg().look as u32;
    let age = AGE.get().wrapping_add(1);
    AGE.set(age);
    for (w, _) in bars() {
        if IsWindowVisible(w) == 0 || super::dock_anim::is_sliding(w) {
            continue;
        }
        let now = mac::under(fg, w);
        let was = STATES.with_borrow_mut(|s| std::mem::replace(&mut s.entry(w as isize).or_default().under, now));
        let due = now.0 && every > 0 && age.is_multiple_of(every) && HOT.get().1 == NONE && !fly::any_open();
        if due || now.0 != was.0 || (now.0 && now.1 != was.1) {
            refresh(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dock_stands_in_the_middle_above_the_edge() {
        assert_eq!(centered([-1920, 0, 0, 1080], 900, 48, 4), [-1410, 1028, -510, 1076]);
        assert_eq!(centered([1920, -200, 3000, 1720], 1000, 60, 6), [1960, 1654, 2960, 1714]);
    }

    #[test]
    fn the_edge_calls_the_dock_and_the_gap_keeps_it() {
        let (m, b) = ([-1920, 0, 0, 1080], [-1410, 1028, -510, 1076]);
        assert!(over(m, b, (-1900, 1079), false)); // the whole edge
        assert!(!over(m, b, (-900, 1050), false)); // hidden: only the edge
        assert!(over(m, b, (-900, 1050), true));
        assert!(over(m, b, (-900, 1077), true)); // between the dock and the edge
        assert!(!over(m, b, (100, 1079), true)); // the other monitor
        assert!(!over(m, b, (-900, 900), true));
    }

    #[test]
    fn start_keeps_its_cell_whatever_is_left_out() {
        let e = |mon, pin, running| Entry { mon, pin, running };
        let v = [e(0, None, false), e(0, Some(0), false), e(0, Some(1), true), e(7, None, true)];
        assert_eq!(cells(&v, None, false), [0, 1, 2, 3]);
        assert_eq!(cells(&v, None, true), [0, 2, 3]); // the pin with no window goes
        assert_eq!(cells(&v, Some(7), true), [0, 3]);
    }

    #[test]
    fn nothing_is_left_out_of_the_main_dock() {
        assert_eq!(hides(), Hides::default());
        assert!(!lent());
    }

    #[test]
    fn the_main_buttons_come_back_after_the_loan() {
        let btn = |w: isize| Btn { pin: None, wins: vec![w as HWND], icon: null_mut(), mon: 0, title: String::new() };
        BTNS.set(vec![btn(0), btn(1), btn(2)]);
        PRIMARY_N.set(3);
        unsafe { with_cells(0, |list| {
            assert!(lent());
            assert_eq!(PRIMARY_N.get(), list.len());
        }) };
        assert!(!lent());
        assert_eq!(PRIMARY_N.get(), 3);
        assert_eq!(BTNS.with_borrow(|b| b.len()), 3);
    }
}
