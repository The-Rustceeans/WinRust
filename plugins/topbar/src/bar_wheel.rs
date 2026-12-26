//! topbar: split taskbar mouse-wheel target classification and non-blocking brightness adjustment (#3271).

use super::*;

/// Distinct wheel accumulator key for brightness so crossing between halves resets leftover fractional deltas.
pub(crate) const WHEEL_BRIGHT_KEY: i32 = i32::MIN;
/// Brightness change per whole wheel notch, in percentage points.
pub(crate) const BRIGHT_STEP: i32 = 5;
/// Reuse the recently written brightness for rapid consecutive wheel steps without slow DDC/CI re-reads.
const CACHE_MS: u64 = 2000;

/// What a mouse-wheel gesture on the taskbar adjusts when it is not over Task View or an app window action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WheelTarget {
    Volume,
    Brightness,
}

/// Classifies a screen-space wheel point `(x, y)` against `bar_rect`:
/// - When `split_enabled` is false, always returns `Volume`.
/// - When `split_enabled` is true on a horizontal bar, the left half (`x < midpoint`) adjusts `Brightness`, right half `Volume`.
/// - When `split_enabled` is true on a vertical bar, the top half (`y < midpoint`) adjusts `Brightness`, bottom half `Volume`.
pub(crate) fn wheel_target(x: i32, y: i32, bar_rect: RECT, vertical: bool, split_enabled: bool) -> WheelTarget {
    if !split_enabled {
        return WheelTarget::Volume;
    }
    if vertical {
        let mid = bar_rect.top + (bar_rect.bottom - bar_rect.top) / 2;
        if y < mid { WheelTarget::Brightness } else { WheelTarget::Volume }
    } else {
        let mid = bar_rect.left + (bar_rect.right - bar_rect.left) / 2;
        if x < mid { WheelTarget::Brightness } else { WheelTarget::Volume }
    }
}

/// Applies `steps` wheel notches to `current` brightness, clamping to `0..=100`.
pub(crate) fn step_brightness(current: i32, steps: i32) -> i32 {
    current.clamp(0, 100).saturating_add(steps.saturating_mul(BRIGHT_STEP)).clamp(0, 100)
}

/// Pure coalescing queue and short-lived cache for async brightness wheel steps.
struct BrightQueue {
    running: bool,
    pending: Option<(isize, i32)>,
    cache: Option<(isize, i32, u64)>,
}

impl BrightQueue {
    const fn new() -> Self {
        Self { running: false, pending: None, cache: None }
    }

    /// Queues `steps` for `hmon`, coalescing rapid wheel notches. Returns `true` when a worker needs to be spawned.
    fn push(&mut self, hmon: isize, steps: i32) -> bool {
        if steps == 0 {
            return false;
        }
        self.pending = match self.pending {
            Some((m, cur)) if m == hmon => {
                let sum = cur.saturating_add(steps);
                (sum != 0).then_some((hmon, sum))
            }
            _ => Some((hmon, steps)),
        };
        if self.pending.is_none() {
            return false;
        }
        !std::mem::replace(&mut self.running, true)
    }

    /// Pops the next coalesced batch; marks the worker idle when nothing remains.
    fn take_next(&mut self) -> Option<(isize, i32)> {
        match self.pending.take() {
            Some((hmon, steps)) if steps != 0 => Some((hmon, steps)),
            _ => {
                self.running = false;
                None
            }
        }
    }

    fn cached_level(&self, hmon: isize, now: u64) -> Option<i32> {
        let (m, level, at) = self.cache?;
        (m == hmon && now.saturating_sub(at) < CACHE_MS).then_some(level)
    }

    fn record_level(&mut self, hmon: isize, level: i32, now: u64) {
        self.cache = Some((hmon, level.clamp(0, 100), now));
    }

    fn abort_spawn(&mut self) {
        self.running = false;
    }
}

static QUEUE: Mutex<BrightQueue> = Mutex::new(BrightQueue::new());

fn read_monitor_brightness(hmon: isize) -> Option<i32> {
    let wmi_read = || crate::wmi::int(r"root\WMI", "SELECT CurrentBrightness FROM WmiMonitorBrightness", "CurrentBrightness");
    match winrust_common::brightness::is_internal_monitor(hmon) {
        Some(true) => winrust_common::brightness::panel().map(i32::from).or_else(wmi_read),
        Some(false) => winrust_common::brightness::monitor(hmon).map(i32::from),
        None => winrust_common::brightness::panel()
            .map(i32::from)
            .or_else(|| winrust_common::brightness::monitor(hmon).map(i32::from))
            .or_else(wmi_read),
    }
}

fn write_monitor_brightness(hmon: isize, level: u8) -> bool {
    match winrust_common::brightness::is_internal_monitor(hmon) {
        Some(true) => winrust_common::brightness::set_panel(level) || crate::wmi::set_brightness(level),
        Some(false) => winrust_common::brightness::set_monitor(hmon, level),
        None => {
            winrust_common::brightness::set_panel(level)
                || winrust_common::brightness::set_monitor(hmon, level)
                || crate::wmi::set_brightness(level)
        }
    }
}

/// Schedules a non-blocking brightness adjustment for the monitor hosting `hwnd`, coalescing rapid wheel events.
pub(crate) unsafe fn add_brightness(hwnd: HWND, steps: i32) {
    if steps == 0 {
        return;
    }
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) as isize;
    let spawn = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(hmon, steps);
    if !spawn {
        return;
    }
    let started = crate::shared::spawn(|| {
        loop {
            let (hmon, steps, cached) = {
                let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                let Some((hmon, steps)) = q.take_next() else { return };
                let now = unsafe { GetTickCount64() };
                (hmon, steps, q.cached_level(hmon, now))
            };
            let Some(cur) = cached.or_else(|| read_monitor_brightness(hmon)) else {
                continue; // display has no controllable brightness (e.g. desktop monitor with DDC/CI off)
            };
            let next = step_brightness(cur, steps);
            if next != cur && !write_monitor_brightness(hmon, next as u8) {
                continue;
            }
            let done_at = unsafe { GetTickCount64() };
            QUEUE.lock().unwrap_or_else(|e| e.into_inner()).record_level(hmon, next, done_at);
            let bar = BAR.load(Relaxed) as HWND;
            if !bar.is_null() {
                unsafe { PostMessageW(bar, BRIGHTNESS_SET, next as WPARAM, 0) };
            }
        }
    });
    if !started {
        QUEUE.lock().unwrap_or_else(|e| e.into_inner()).abort_spawn();
    }
}

/// Runs on the main bar UI thread after a wheel brightness adjustment completes.
pub(crate) unsafe fn on_brightness_set(bar: HWND, level: i32) {
    let level = level.clamp(0, 100);
    popups::note_brightness_level(level);
    island::brightness(level);
    popups::show_brightness_osd(bar, level);
    fly::brightness_changed();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn wheel_target_horizontal_bar_splits_at_midpoint() {
        let r = rect(0, 1032, 1920, 1080); // midpoint x = 960
        assert_eq!(wheel_target(0, 1050, r, false, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(959, 1050, r, false, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(960, 1050, r, false, true), WheelTarget::Volume);
        assert_eq!(wheel_target(1919, 1050, r, false, true), WheelTarget::Volume);
    }

    #[test]
    fn wheel_target_handles_negative_coordinates_on_left_secondary_monitor() {
        let r = rect(-1920, 1032, 0, 1080); // midpoint x = -960
        assert_eq!(wheel_target(-1920, 1050, r, false, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(-961, 1050, r, false, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(-960, 1050, r, false, true), WheelTarget::Volume);
        assert_eq!(wheel_target(-1, 1050, r, false, true), WheelTarget::Volume);
    }

    #[test]
    fn wheel_target_vertical_bar_splits_top_and_bottom() {
        let r = rect(0, 0, 60, 1080); // midpoint y = 540
        assert_eq!(wheel_target(20, 0, r, true, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(20, 539, r, true, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(20, 540, r, true, true), WheelTarget::Volume);
        assert_eq!(wheel_target(20, 1079, r, true, true), WheelTarget::Volume);

        // Monitor placed above primary (negative y)
        let upper = rect(0, -1080, 60, 0); // midpoint y = -540
        assert_eq!(wheel_target(20, -541, upper, true, true), WheelTarget::Brightness);
        assert_eq!(wheel_target(20, -540, upper, true, true), WheelTarget::Volume);
    }

    #[test]
    fn wheel_target_returns_volume_everywhere_when_split_disabled() {
        let horiz = rect(0, 1032, 1920, 1080);
        let vert = rect(0, 0, 60, 1080);
        assert_eq!(wheel_target(10, 1050, horiz, false, false), WheelTarget::Volume);
        assert_eq!(wheel_target(1900, 1050, horiz, false, false), WheelTarget::Volume);
        assert_eq!(wheel_target(20, 10, vert, true, false), WheelTarget::Volume);
        assert_eq!(wheel_target(20, 1000, vert, true, false), WheelTarget::Volume);
    }

    #[test]
    fn step_brightness_clamps_and_handles_multi_detents() {
        assert_eq!(step_brightness(50, 1), 55);
        assert_eq!(step_brightness(50, -1), 45);
        assert_eq!(step_brightness(50, 3), 65);
        assert_eq!(step_brightness(50, -4), 30);
        assert_eq!(step_brightness(98, 1), 100);
        assert_eq!(step_brightness(100, 5), 100);
        assert_eq!(step_brightness(3, -1), 0);
        assert_eq!(step_brightness(0, -5), 0);
        assert_eq!(step_brightness(50, 0), 50);
        assert_eq!(step_brightness(50, i32::MAX), 100);
        assert_eq!(step_brightness(50, i32::MIN), 0);
    }

    #[test]
    fn bright_queue_coalesces_steps_and_expires_cache() {
        let mut q = BrightQueue::new();
        assert!(!q.push(1, 0));
        assert!(q.push(1, 1)); // spawns worker
        assert!(!q.push(1, 2)); // coalesced while worker running
        assert_eq!(q.take_next(), Some((1, 3)));
        assert_eq!(q.take_next(), None); // worker becomes idle

        // Opposing steps cancel cleanly without spawning
        assert!(q.push(1, 2));
        assert!(!q.push(1, -2));
        assert_eq!(q.take_next(), None);

        // Switching monitors keeps latest monitor's steps
        assert!(q.push(1, 2));
        assert!(!q.push(2, -1));
        assert_eq!(q.take_next(), Some((2, -1)));
        assert_eq!(q.take_next(), None);

        // Cache hit within CACHE_MS, miss for other monitor or after expiry
        q.record_level(1, 75, 10_000);
        assert_eq!(q.cached_level(1, 10_500), Some(75));
        assert_eq!(q.cached_level(2, 10_500), None);
        assert_eq!(q.cached_level(1, 10_000 + CACHE_MS), None);
    }
}
