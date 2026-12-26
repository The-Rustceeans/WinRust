//! rust-explorer: smooth wheel scrolling for folder lists (#2773), supporting pixel-exact Icon/Thumbnail views and
//! row-snapped Details view with vblank-paced exponential easing.
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use std::{sync::OnceLock, time::Instant};

const FILE: &str = "smooth-scroll";
const TAU_MS: f32 = 45.0;
const FINISH_PX: f32 = 0.5;
const MK_SHIFT: u32 = 0x0004;
const MK_CONTROL: u32 = 0x0008;

/// High timer id on the list HWND so it never collides with SysListView32's internal low timer ids.
pub(crate) const SMOOTH_TIMER: usize = 0x534D;

static ON: AtomicBool = AtomicBool::new(false);
static INIT: OnceLock<()> = OnceLock::new();

thread_local! {
    static SCROLLS: RefCell<HashMap<isize, SmoothScroll>> = RefCell::new(HashMap::new());
}

fn dir() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("rust-explorer") }

/// Reads the persisted smooth-scrolling flag from `dir` (default false when absent).
pub(crate) fn load_in(dir: &Path) -> bool { dir.join(FILE).exists() }

/// Persists the smooth-scrolling flag inside `dir`.
pub(crate) fn set_in(dir: &Path, on: bool) {
    let p = dir.join(FILE);
    if on {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(p, "1");
    } else {
        let _ = fs::remove_file(p);
    }
}

fn ensure_loaded() { INIT.get_or_init(|| { ON.store(load_in(&dir()), Relaxed); }); }

/// Smooth wheel scrolling is switched on.
pub(crate) fn on() -> bool {
    ensure_loaded();
    ON.load(Relaxed)
}

/// Flips smooth scrolling, persists it, and stops any in-flight scroll animation when turned off.
pub(crate) fn toggle() {
    ensure_loaded();
    let next = !ON.fetch_xor(true, Relaxed);
    set_in(&dir(), next);
    if !next { cancel_all(); }
}

pub(crate) fn label() -> &'static str {
    t!("Плавная прокрутка", "Smooth scrolling", ja: "スムーズ スクロール", pt: "Rolagem suave", zh: "平滑滚动", cs: "Plynulé posouvání", es: "Desplazamiento suave", de: "Sanftes Scrollen", fr: "Défilement fluide", tr: "Yumuşak kaydırma", tw: "平滑捲動", ko: "부드러운 스크롤", uk: "Плавне прокручування", it: "Scorrimento fluido")
}

/// Pure exponential smooth-scroll accumulator for one list control.
#[derive(Clone, Debug, Default)]
pub(crate) struct SmoothScroll {
    remaining_px: f32,
    carry_px: f32,
    last_at: Option<Instant>,
}

impl SmoothScroll {
    pub(crate) fn is_active(&self) -> bool {
        self.remaining_px.abs() > 0.0 || self.carry_px.abs() >= FINISH_PX
    }

    #[cfg(test)]
    pub(crate) fn remaining_px(&self) -> f32 { self.remaining_px }

    /// Clears all pending scroll distance immediately.
    pub(crate) fn cancel(&mut self) {
        self.remaining_px = 0.0;
        self.carry_px = 0.0;
        self.last_at = None;
    }

    /// Accumulates a vertical `WM_MOUSEWHEEL` delta (`delta > 0` scrolls up / negative pixels; `delta < 0` scrolls
    /// down / positive pixels). Reversing direction resets opposite momentum immediately.
    pub(crate) fn add(&mut self, delta: i32, lines_per_notch: i32, row_h: i32) {
        if delta == 0 || lines_per_notch <= 0 || row_h <= 0 { return; }
        let px = -(delta as f32 / 120.0) * (lines_per_notch as f32) * (row_h as f32);
        let cur = self.remaining_px + self.carry_px;
        if (cur > 0.0 && px < 0.0) || (cur < 0.0 && px > 0.0) {
            self.remaining_px = 0.0;
            self.carry_px = 0.0;
        }
        self.remaining_px += px;
    }

    /// Advances the scroll by `dt_ms` milliseconds and returns the signed pixel scroll to pass to `LVM_SCROLL(0, dy)`.
    /// Pass `row_snap = Some(row_h)` in Details view so every step is a whole multiple of `row_h`, or `None` in
    /// Icon/Thumbnail views for pixel-exact scrolling.
    pub(crate) fn step(&mut self, dt_ms: f32, row_snap: Option<i32>) -> i32 {
        if !self.is_active() || dt_ms <= 0.0 { return 0; }
        let alpha = 1.0 - (-dt_ms / TAU_MS).exp();
        let raw = if self.remaining_px.abs() < FINISH_PX { self.remaining_px } else { self.remaining_px * alpha };
        self.remaining_px -= raw;
        self.carry_px += raw;
        if self.remaining_px.abs() < FINISH_PX {
            self.carry_px += self.remaining_px;
            self.remaining_px = 0.0;
        }
        match row_snap.filter(|&rh| rh > 0) {
            Some(row_h) => {
                let rh = row_h as f32;
                let total_left = self.remaining_px + self.carry_px;
                let max_rows = (total_left / rh + 1e-4 * total_left.signum()).trunc() as i32;
                let rows = if self.remaining_px == 0.0 {
                    self.carry_px = 0.0;
                    max_rows
                } else {
                    let want = (self.carry_px / rh).round() as i32;
                    let clamped = if max_rows >= 0 { want.clamp(0, max_rows) } else { want.clamp(max_rows, 0) };
                    self.carry_px -= (clamped * row_h) as f32;
                    if (self.remaining_px + self.carry_px).abs() < FINISH_PX {
                        self.remaining_px = 0.0;
                        self.carry_px = 0.0;
                    }
                    clamped
                };
                rows * row_h
            }
            None => {
                if self.remaining_px == 0.0 {
                    let v = self.carry_px.round() as i32;
                    self.carry_px = 0.0;
                    v
                } else {
                    let v = self.carry_px.trunc() as i32;
                    self.carry_px -= v as f32;
                    v
                }
            }
        }
    }
}

/// Returns `(row_h, row_snap)` for the list's current view mode.
unsafe fn scroll_metrics(h: HWND) -> (i32, Option<i32>) {
    let details = SendMessageW(h, LVM_GETVIEW, 0, 0) == LV_VIEW_DETAILS as isize;
    if details {
        let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
        let rh = if SendMessageW(h, LVM_GETITEMRECT, 0, &mut r as *mut _ as isize) != 0 && r.bottom > r.top {
            r.bottom - r.top
        } else {
            sc(compact::cur().details_row_h)
        }.max(1);
        (rh, Some(rh))
    } else {
        (sc(compact::cur().details_row_h).max(1), None)
    }
}

/// Stops any active smooth scroll on `h` and cancels its frame timer.
pub(crate) unsafe fn cancel(h: HWND) {
    if h.is_null() { return; }
    SCROLLS.with_borrow_mut(|m| { if let Some(mut s) = m.remove(&(h as isize)) { s.cancel(); } });
    KillTimer(h, SMOOTH_TIMER);
}

/// Stops smooth scrolling on every tracked list HWND.
pub(crate) fn cancel_all() {
    let handles: Vec<isize> = SCROLLS.with_borrow_mut(|m| m.drain().map(|(h, _)| h).collect());
    for h in handles {
        unsafe { KillTimer(h as HWND, SMOOTH_TIMER) };
    }
}

/// Intercepts vertical `WM_MOUSEWHEEL` on a folder list when smooth scrolling is enabled.
/// Returns `true` when consumed; returns `false` for Ctrl/Shift modifiers, desktop, disabled state or zero lines.
pub(crate) unsafe fn on_wheel(h: HWND, wp: WPARAM) -> bool {
    if !on() || desk() || SendMessageW(h, LVM_GETVIEW, 0, 0) == LV_VIEW_LIST as isize { return false; }
    let keys = (wp & 0xFFFF) as u32;
    if keys & (MK_CONTROL | MK_SHIFT) != 0 {
        cancel(h);
        return false;
    }
    let delta = ((wp >> 16) & 0xFFFF) as u16 as i16 as i32;
    if delta == 0 { return false; }
    let mut raw_lines = 3u32;
    SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &mut raw_lines as *mut _ as *mut _, 0);
    if raw_lines == 0 { return false; }
    let lines = if raw_lines == u32::MAX {
        (SendMessageW(h, LVM_GETCOUNTPERPAGE, 0, 0) as i32).max(1)
    } else {
        (raw_lines as i32).clamp(1, 20)
    };
    let (row_h, _) = scroll_metrics(h);
    let active = SCROLLS.with_borrow_mut(|m| {
        let s = m.entry(h as isize).or_default();
        s.add(delta, lines, row_h);
        if s.last_at.is_none() { s.last_at = Some(Instant::now()); }
        s.is_active()
    });
    if active { winrust_common::frames::next(h, SMOOTH_TIMER); }
    true
}

/// Drives one vblank-paced smooth-scroll frame for `h`.
pub(crate) unsafe fn on_timer(h: HWND) {
    let (_, row_snap) = scroll_metrics(h);
    let now = Instant::now();
    let (step_px, still_active) = SCROLLS.with_borrow_mut(|m| {
        let Some(s) = m.get_mut(&(h as isize)) else { return (0, false) };
        if !s.is_active() {
            m.remove(&(h as isize));
            return (0, false);
        }
        let dt_ms = s.last_at.map_or(16.0, |t| (now.saturating_duration_since(t).as_secs_f32() * 1000.0).clamp(0.5, 50.0));
        s.last_at = Some(now);
        let step_px = s.step(dt_ms, row_snap);
        let active = s.is_active();
        if !active { m.remove(&(h as isize)); }
        (step_px, active)
    });
    if step_px != 0 {
        SendMessageW(h, LVM_SCROLL, 0, step_px as isize);
    }
    if still_active {
        winrust_common::frames::next(h, SMOOTH_TIMER);
    } else {
        KillTimer(h, SMOOTH_TIMER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_to_idle(s: &mut SmoothScroll, dt_ms: f32, row_snap: Option<i32>) -> Vec<i32> {
        let mut steps = Vec::new();
        for _ in 0..200 {
            if !s.is_active() { break; }
            steps.push(s.step(dt_ms, row_snap));
        }
        assert!(!s.is_active(), "scroll must finish in finite frames: {s:?}");
        steps
    }

    #[test]
    fn pixel_mode_converges_exactly_without_overshoot() {
        for (delta, lines, row_h, expected) in [(-120, 3, 40, 120i32), (120, 3, 40, -120), (-240, 3, 40, 240)] {
            let mut s = SmoothScroll::default();
            s.add(delta, lines, row_h);
            let steps = run_to_idle(&mut s, 16.0, None);
            assert!(steps.len() > 2, "must animate across multiple frames: {steps:?}");
            let mut sum = 0;
            for v in &steps {
                assert!(*v == 0 || v.signum() == expected.signum(), "no wrong-way step: {v} in {steps:?}");
                sum += *v;
                assert!(sum.abs() <= expected.abs(), "no overshoot: partial {sum} vs {expected}");
            }
            assert_eq!(sum, expected, "exact convergence: {steps:?}");
        }
    }

    #[test]
    fn details_row_snap_steps_whole_rows_to_exact_target() {
        for (delta, expected_rows) in [(-120, 3), (120, -3), (-240, 6)] {
            let row_h = 40;
            let expected_px = expected_rows * row_h;
            let mut s = SmoothScroll::default();
            s.add(delta, 3, row_h);
            let steps = run_to_idle(&mut s, 16.0, Some(row_h));
            let non_zero: Vec<i32> = steps.iter().copied().filter(|&v| v != 0).collect();
            assert!(non_zero.len() >= 3, "must step across multiple frames, not one hop: {steps:?}");
            let mut sum = 0;
            for v in &steps {
                assert_eq!(*v % row_h, 0, "every Details step is a whole row: {v}");
                assert!(*v == 0 || v.signum() == expected_px.signum(), "no wrong-way step: {v}");
                sum += *v;
                assert!(sum.abs() <= expected_px.abs(), "no overshoot: {sum} vs {expected_px}");
            }
            assert_eq!(sum, expected_px, "exact row convergence: {steps:?}");
        }
    }

    #[test]
    fn direction_reversal_resets_opposite_momentum_immediately() {
        let mut s = SmoothScroll::default();
        s.add(-120, 3, 40);
        let first = s.step(16.0, None);
        assert!(first > 0);
        assert!(s.remaining_px() > 0.0);

        // reverse upward: old downward momentum is dropped immediately
        s.add(120, 3, 40);
        assert_eq!(s.remaining_px(), -120.0);
        let steps = run_to_idle(&mut s, 16.0, None);
        assert!(steps[0] < 0, "first frame after reversal moves upward: {steps:?}");
        assert_eq!(steps.iter().sum::<i32>(), -120);

        // same in Details row-snap mode
        let mut d = SmoothScroll::default();
        d.add(-120, 3, 40);
        assert_eq!(d.step(16.0, Some(40)), 40);
        d.add(120, 3, 40);
        let d_steps = run_to_idle(&mut d, 16.0, Some(40));
        assert_eq!(d_steps[0], -40);
        assert_eq!(d_steps.iter().sum::<i32>(), -120);
    }

    #[test]
    fn cancel_clears_pending_motion_and_small_deltas_finish_cleanly() {
        let mut s = SmoothScroll::default();
        s.add(-120, 3, 40);
        assert!(s.is_active());
        s.cancel();
        assert!(!s.is_active());
        assert_eq!(s.remaining_px(), 0.0);
        assert_eq!(s.step(16.0, None), 0);

        // sub-row touchpad delta terminates cleanly without overshoot or drift
        let mut small = SmoothScroll::default();
        small.add(-20, 3, 40);
        let steps = run_to_idle(&mut small, 16.0, Some(40));
        assert_eq!(steps.iter().sum::<i32>(), 0);
        assert!(!small.is_active());
    }

    #[test]
    fn persistence_round_trips_in_temp_dir() {
        let tmp = std::env::temp_dir().join(format!("winrust-smooth-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(!load_in(&tmp), "defaults to off when missing");
        set_in(&tmp, true);
        assert!(load_in(&tmp));
        set_in(&tmp, false);
        assert!(!load_in(&tmp));
        let _ = fs::remove_dir_all(&tmp);
    }
}
