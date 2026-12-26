//! The month's weeks glide to the month turned to, however it was turned: the wheel, the arrows, the keys, Today or a
//! grey day of the month before or after. More turns while they move only move the goal, so nothing jumps or starts
//! over. With Windows' "Animation effects" off, or "Months glide in the calendar" (`Opt::CalJump`), the month is there
//! at once.

use super::*;
use std::time::Instant;

thread_local! {
    static POS: Cell<f64> = const { Cell::new(f64::NAN) }; // the week at the top of the grid; NaN: the panel has just opened
    static AT: Cell<Option<Instant>> = const { Cell::new(None) }; // the last frame on the way; None: the weeks are in place
    static SHOWN: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // the month of the last frame
    static WAS: Cell<((i32, i32), Option<Instant>)> = const { Cell::new(((0, 0), None)) }; // the month before it, and when it gave way
}

/// Where the weeks are in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::fly) struct Glide {
    /// How many weeks below their place the shown month's rows are drawn (above it when < 0).
    pub(in crate::fly) left: f64,
    /// How far the shown month's days have lit up, 0 to 1; the days of `was` go grey as they do.
    pub(in crate::fly) lit: f32,
    pub(in crate::fly) was: (i32, i32),
}

/// The weeks stand in their place: the panel opens.
pub(in crate::fly) fn rest() {
    POS.set(f64::NAN);
}

/// Moves the weeks on to this moment.
pub(in crate::fly) fn step() -> Glide {
    let month = CAL.get();
    let to = top_week(month) as f64;
    let (pos, now) = (POS.get(), Instant::now());
    let old = SHOWN.replace(month);
    if pos.is_nan() || !winrust_common::motion::enabled() || crate::opt(Opt::CalJump) != 0 {
        POS.set(to);
        AT.set(None);
        WAS.set(((0, 0), None));
        return Glide { left: 0.0, lit: 1.0, was: (0, 0) };
    }
    if old != month {
        WAS.set((old, Some(now)));
    }
    // a hitch must not make it jump; the first frame of a way moves as one at 60 Hz does
    let dt = AT.get().map_or(1.0 / 60.0, |t| (now - t).as_secs_f64().min(0.05));
    let next = glide(pos, to, dt);
    POS.set(next);
    AT.set((next != to).then_some(now));
    let (was, since) = WAS.get();
    let lit = since.map_or(1.0, |t| ((now - t).as_secs_f32() / 0.18).min(1.0));
    Glide { left: to - next, lit, was }
}

/// One frame's step from `pos` towards `to`, `dt` seconds after the last: fast at first, then ever softer. A far month
/// is not scrolled through whole, only the last weeks of the way.
pub(in crate::fly) fn glide(pos: f64, to: f64, dt: f64) -> f64 {
    let left = (to - pos).clamp(-14.0, 14.0) * (-dt / 0.07).exp();
    if left.abs() < 0.01 { to } else { to - left }
}

/// The week the month's grid begins with: Monday first, counted from the one of 1970-01-01.
pub(in crate::fly) fn top_week((y, m): (i32, i32)) -> i32 {
    (crate::lunar::days_from_civil(y, m as u32, 1) + 3).div_euclid(7)
}

/// The day number (days since 1970-01-01) of the Monday of `week`.
pub(in crate::fly) fn week_day(week: i32) -> i32 {
    week * 7 - 3
}

/// The date of a day number.
pub(in crate::fly) fn day_date(n: i32) -> (i32, i32, i32) {
    let z = n + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i32::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_and_dates_agree_with_the_month_grid() {
        assert_eq!(day_date(0), (1970, 1, 1));
        for (y, m) in [(1601, 1), (1970, 1), (2024, 2), (2026, 3), (2026, 12), (2027, 2), (9999, 12)] {
            let (first, dim) = cal_grid(y, m);
            let monday = week_day(top_week((y, m)));
            assert_eq!(day_date(monday + first), (y, m, 1));
            assert_eq!(day_date(monday + first + dim - 1), (y, m, dim));
            assert_eq!(crate::lunar::days_from_civil(y, m as u32, dim as u32), monday + first + dim - 1);
            let before = if m == 1 { 31 } else { cal_grid(y, m - 1).1 };
            assert_eq!(day_date(monday + first - 1).2, before); // the grey day left of the 1st
        }
    }

    #[test]
    fn the_weeks_glide_without_overshooting_at_any_frame_rate() {
        for hz in [30.0, 60.0, 165.0] {
            let (mut p, mut frames) = (0.0, 0);
            while p != 5.0 {
                let next = glide(p, 5.0, 1.0 / hz);
                assert!(next > p && next <= 5.0);
                (p, frames) = (next, frames + 1);
            }
            let s = frames as f64 / hz;
            assert!((0.35..0.6).contains(&s), "{s} s at {hz} Hz");
        }
        assert!(glide(0.0, 600.0, 0.0) >= 586.0); // ten years on: only the last weeks of the way
    }

    #[test]
    fn a_turned_month_glides_and_an_opened_one_stands() {
        CAL.set((2026, 3));
        rest();
        assert_eq!(step(), Glide { left: 0.0, lit: 1.0, was: (0, 0) });
        CAL.set((2026, 4));
        let g = step();
        if winrust_common::motion::enabled() {
            assert!(g.left > 0.0 && g.left < 5.0 && g.lit < 1.0 && g.was == (2026, 3), "{g:?}");
        } else {
            assert_eq!(g.left, 0.0);
        }
        rest();
        assert_eq!(step().left, 0.0);
    }
}
