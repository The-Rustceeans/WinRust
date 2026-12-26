//! Standalone desktop brightness OSD watcher when Explorer is absent and Dynamic Island alerts are inactive (#2636).

use super::*;

const POLL_MS: u64 = 500;
const NO_PANEL_BACKOFF_MS: u64 = 30_000;
const NO_PANEL_WP: usize = usize::MAX;

/// Whether the standalone desktop brightness OSD should poll and show.
/// Active only when Explorer is absent, Do Not Disturb is off, alerts are not muted (`IslandQuiet != 1`),
/// and Dynamic Island alerts are not already handling brightness changes.
pub(super) fn brightness_osd_enabled(explorer_up: bool, island_on: bool, island_quiet: u32, dnd: bool) -> bool {
    !explorer_up && !dnd && island_quiet != 1 && !crate::island::alerts_enabled(island_quiet, island_on)
}

fn enabled_now() -> bool {
    brightness_osd_enabled(
        EXPLORER_UP.load(Relaxed),
        crate::opt(Opt::Island) != 0,
        crate::opt(Opt::IslandQuiet),
        crate::quiet::on(),
    )
}

pub(super) struct BrightWatch {
    last: Option<i32>,
    ac: Option<bool>,
    next_poll: u64,
    in_flight: bool,
}

impl BrightWatch {
    pub(super) const fn new() -> Self {
        Self { last: None, ac: None, next_poll: 0, in_flight: false }
    }

    fn reset(&mut self) {
        self.last = None;
        self.ac = None;
        self.next_poll = 0;
    }

    pub(super) fn begin_poll(&mut self, now: u64, enabled: bool) -> bool {
        if !enabled {
            self.reset();
            return false;
        }
        if self.in_flight || now < self.next_poll {
            return false;
        }
        self.in_flight = true;
        true
    }

    pub(super) fn note_level(&mut self, level: i32) {
        if self.last.is_some() {
            self.last = Some(level.clamp(0, 100));
        }
    }

    pub(super) fn cancel_poll(&mut self) {
        self.in_flight = false;
    }

    pub(super) fn finish_poll(&mut self, now: u64, sample: Option<(i32, bool)>, enabled: bool, suppress_ui: bool) -> Option<i32> {
        self.in_flight = false;
        if !enabled {
            self.reset();
            return None;
        }
        let Some((level, ac)) = sample else {
            self.last = None;
            self.ac = None;
            self.next_poll = now.saturating_add(NO_PANEL_BACKOFF_MS);
            return None;
        };
        self.next_poll = now.saturating_add(POLL_MS);
        let power_changed = self.ac.is_some_and(|a| a != ac);
        let prev = self.last.replace(level);
        self.ac = Some(ac);
        (!power_changed && !suppress_ui && prev.is_some_and(|old| old != level)).then_some(level)
    }
}

thread_local! {
    static WATCH: RefCell<BrightWatch> = const { RefCell::new(BrightWatch::new()) };
}

fn encode_sample(sample: Option<(u8, bool)>) -> (WPARAM, LPARAM) {
    match sample {
        Some((level, ac)) => (level as WPARAM, ac as LPARAM),
        None => (NO_PANEL_WP, 0),
    }
}

fn decode_sample(wp: WPARAM, lp: LPARAM) -> Option<(i32, bool)> {
    (wp != NO_PANEL_WP && wp <= 100).then_some((wp as i32, lp != 0))
}

fn send_poll() -> bool {
    use std::sync::mpsc::{SyncSender, sync_channel};
    thread_local!(static ASK: RefCell<Option<SyncSender<()>>> = const { RefCell::new(None) });
    if ASK.with_borrow(Option::is_none) {
        let (tx, rx) = sync_channel::<()>(1);
        let started = crate::shared::spawn(move || {
            while rx.recv().is_ok() {
                let (wp, lp) = encode_sample(winrust_common::brightness::panel_with_power());
                let bar = BAR.load(Relaxed) as HWND;
                if !bar.is_null() {
                    unsafe { PostMessageW(bar, BRIGHTNESS_READ, wp, lp) };
                }
            }
        });
        if !started {
            return false;
        }
        ASK.set(Some(tx));
    }
    ASK.with_borrow(|a| a.as_ref().is_some_and(|tx| tx.try_send(()).is_ok()))
}

/// Schedules an off-UI-thread `\\.\LCD` panel query when standalone brightness OSD is active.
pub(crate) fn poll_brightness_osd() {
    let now = unsafe { GetTickCount64() };
    let enabled = enabled_now();
    if !WATCH.with_borrow_mut(|w| w.begin_poll(now, enabled)) {
        return;
    }
    if !send_poll() {
        WATCH.with_borrow_mut(BrightWatch::cancel_poll);
    }
}

/// Updates the watcher's baseline after topbar itself changes brightness so the poll does not re-pop the OSD.
pub(crate) fn note_brightness_level(level: i32) {
    WATCH.with_borrow_mut(|w| w.note_level(level));
}

/// Consumes a completed background brightness query on the bar's UI thread.
pub(crate) unsafe fn brightness_osd_read(bar: HWND, wp: WPARAM, lp: LPARAM) {
    let now = GetTickCount64();
    let enabled = enabled_now();
    let suppress_ui = fly::is_open(fly::Kind::Quick) || osd_suppressed();
    let sample = decode_sample(wp, lp);
    if let Some(level) = WATCH.with_borrow_mut(|w| w.finish_poll(now, sample, enabled, suppress_ui)) {
        show_brightness_osd(bar, level);
    }
}

#[cfg(test)]
mod tests {
    use super::{BrightWatch, NO_PANEL_BACKOFF_MS, POLL_MS, brightness_osd_enabled, decode_sample, encode_sample};

    #[test]
    fn policy_truth_table() {
        for explorer_up in [false, true] {
            for island_on in [false, true] {
                for island_quiet in 0..=2 {
                    for dnd in [false, true] {
                        let expected = !explorer_up && !dnd && island_quiet == 0 && !island_on;
                        assert_eq!(
                            brightness_osd_enabled(explorer_up, island_on, island_quiet, dnd),
                            expected,
                            "explorer_up={explorer_up} island_on={island_on} island_quiet={island_quiet} dnd={dnd}",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sample_encoding_round_trips_and_rejects_invalid() {
        assert_eq!(decode_sample(encode_sample(None).0, encode_sample(None).1), None);
        for (level, ac) in [(0u8, false), (45, true), (100, false)] {
            let (wp, lp) = encode_sample(Some((level, ac)));
            assert_eq!(decode_sample(wp, lp), Some((i32::from(level), ac)));
        }
        assert_eq!(decode_sample(101, 1), None);
    }

    #[test]
    fn seeds_silently_then_reports_only_manual_changes() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1010, Some((50, true)), true, false), None);

        // throttled before POLL_MS elapses
        assert!(!w.begin_poll(1010 + POLL_MS - 1, true));
        assert!(w.begin_poll(1010 + POLL_MS, true));
        assert_eq!(w.finish_poll(1520, Some((50, true)), true, false), None);

        assert!(w.begin_poll(1520 + POLL_MS, true));
        assert_eq!(w.finish_poll(2030, Some((60, true)), true, false), Some(60));
    }

    #[test]
    fn ac_battery_transition_updates_baseline_without_popup() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1000, Some((75, true)), true, false), None);

        // unplugged: level switches to battery preset, must not pop OSD
        assert!(w.begin_poll(1000 + POLL_MS, true));
        assert_eq!(w.finish_poll(1500, Some((40, false)), true, false), None);

        // next change on battery triggers normally
        assert!(w.begin_poll(1500 + POLL_MS, true));
        assert_eq!(w.finish_poll(2000, Some((50, false)), true, false), Some(50));
    }

    #[test]
    fn suppress_ui_updates_baseline_silently() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1000, Some((30, true)), true, false), None);

        // Quick Settings or fullscreen active while brightness changes
        assert!(w.begin_poll(1500, true));
        assert_eq!(w.finish_poll(1500, Some((80, true)), true, true), None);

        // once suppression ends, same level does not flash
        assert!(w.begin_poll(2000, true));
        assert_eq!(w.finish_poll(2000, Some((80, true)), true, false), None);
    }

    #[test]
    fn no_panel_backs_off_then_recovers_silently() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1000, Some((50, true)), true, false), None);

        assert!(w.begin_poll(1500, true));
        assert_eq!(w.finish_poll(1500, None, true, false), None);

        assert!(!w.begin_poll(1500 + NO_PANEL_BACKOFF_MS - 1, true));
        assert!(w.begin_poll(1500 + NO_PANEL_BACKOFF_MS, true));
        // first reading after panel returns re-seeds silently even if value differs
        assert_eq!(w.finish_poll(31_510, Some((70, false)), true, false), None);

        assert!(w.begin_poll(31_510 + POLL_MS, true));
        assert_eq!(w.finish_poll(32_020, Some((65, false)), true, false), Some(65));
    }

    #[test]
    fn in_flight_blocks_overlap_and_cancel_unblocks() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert!(!w.begin_poll(2000, true));
        w.cancel_poll();
        assert!(w.begin_poll(2000, true));
    }

    #[test]
    fn disabling_resets_baseline_and_drops_in_flight() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1000, Some((40, true)), true, false), None);

        // start poll while enabled, then disable before completion arrives
        assert!(w.begin_poll(1500, true));
        assert_eq!(w.finish_poll(1510, Some((90, true)), false, false), None);

        // re-enabling starts immediately (next_poll reset) and seeds silently
        assert!(w.begin_poll(1520, true));
        assert_eq!(w.finish_poll(1520, Some((90, true)), true, false), None);

        // disabling while idle also clears baseline
        assert!(!w.begin_poll(2100, false));
        assert!(w.begin_poll(2100, true));
        assert_eq!(w.finish_poll(2100, Some((20, true)), true, false), None);
    }

    #[test]
    fn note_level_prevents_duplicate_osd_after_self_adjustment() {
        let mut w = BrightWatch::new();
        assert!(w.begin_poll(1000, true));
        assert_eq!(w.finish_poll(1000, Some((50, true)), true, false), None);

        w.note_level(55);
        assert!(w.begin_poll(1000 + POLL_MS, true));
        assert_eq!(w.finish_poll(1500, Some((55, true)), true, false), None);
    }
}
