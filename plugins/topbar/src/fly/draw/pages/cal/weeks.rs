#![allow(unsafe_op_in_unsafe_fn)]
//! The month's six weeks in the calendar: its days, the grey days of the months before and after that fill them, and the
//! week numbers. While the weeks glide to another month (`cal_wheel::glide`), the ones in sight move with them.

use super::*;
use crate::fly::cal_wheel::glide;

/// Text centred in `r`, cut off where it leaves the month's `area`.
unsafe fn label(dc: HDC, s: &str, r: RECT, area: RECT, c: u32) {
    winrust_common::dwrite::draw_text_clipped(dc, s, r, area, c, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
}

/// The part of `r` inside `area`, and whether that is all of it.
fn cut(r: RECT, area: RECT) -> (RECT, bool) {
    let c = RECT { left: r.left.max(area.left), top: r.top.max(area.top), right: r.right.min(area.right), bottom: r.bottom.min(area.bottom) };
    (c, (c.top, c.bottom) == (r.top, r.bottom))
}

/// Paints the weeks of the shown month, whose grid starts `cy` below the top of the panel.
pub(super) unsafe fn paint(dc: HDC, cy: i32, g: &dyn Fn(Act, RECT, u32, u32, i32), picked: (i32, i32, i32), f_txt: HFONT, f_tiny: HFONT) {
    let ((y, m), p, n) = (CAL.get(), pal(), crate::rem::now());
    let go = glide::step();
    let moving = go.left != 0.0 || go.lit < 1.0;
    if moving {
        BUSY.set(true); // another frame, at the screen's pace
    }
    let area = rm(0, cy + 82, CAL_W, cy + 326);
    let off = (go.left * sc(mz(40)) as f64).round() as i32;
    let at = |l: i32, t: i32, r: i32, b: i32| {
        let c = rm(l, t, r, b);
        RECT { top: c.top + off, bottom: c.bottom + off, ..c }
    };
    let first = crate::lunar::days_from_civil(y, m as u32, 1);
    let monday = glide::week_day(glide::top_week((y, m)));
    // the rows in sight, counted from the month's first week
    let from = -(go.left.ceil() as i32) - 1;
    let rows = if go.left == 0.0 { 0..6 } else { from..from + 9 };
    let (page, lunar_ui, rule) = (calendar_page(), lunar_ui(), week_rule());
    // week numbers left of the rows, with the clock's; a row is one week only where weeks start on Monday
    let weeks = settings::clock_format::shows_week() && rule.first_day == 0;
    let grey = mix(p.dim, p.bg, 0.35);
    let red = mix(BAD, p.text, 0.2); // a day off, readable on the light and the dark ground
    let round = sc(mz(18));
    for row in rows {
        let (top, bottom) = (cy + 84 + 40 * row, cy + 120 + 40 * row);
        let band = at(0, top, CAL_W, bottom);
        if band.bottom <= area.top || band.top >= area.bottom {
            continue;
        }
        if weeks {
            let d = glide::day_date(monday + 7 * row);
            SelectObject(dc, f_tiny);
            label(dc, &crate::week::number(d.0, d.1, d.2, rule).to_string(), at(2, top, 18, bottom), area, p.dim);
        }
        SelectObject(dc, f_txt);
        for col in 0..7 {
            let day_no = monday + 7 * row + col;
            let date = glide::day_date(day_no);
            let cell = at(18 + 42 * col, top, 60 + 42 * col, bottom);
            let (seen, whole) = cut(cell, area);
            let today = (n.0, n.1, n.2) == date;
            if today {
                fill(dc, seen, p.accent, if whole { round } else { 0 });
            } else if picked == date {
                fill(dc, seen, mix(p.bg, p.text, 0.14), if whole { round } else { 0 }); // the day the reminders below are for
            } else if !moving {
                g(Act::CalDay(day_no - first + 1), cell, p.bg, mix(p.bg, p.text, 0.07), round);
            }
            if (date.0, date.1) != (y, m) {
                // a day of the month before or after; the one just left fades to grey
                let ink = if today { p.bg } else if (date.0, date.1) == go.was { mix(grey, p.text, 1.0 - go.lit) } else { grey };
                label(dc, &date.2.to_string(), cell, area, ink);
                continue;
            }
            let d = date.2;
            let mark = crate::days::find(&page.days, (y, m, d));
            // the user's own name for the day, else its lunar day
            let small = mark.map(|x| x.label.clone()).filter(|l| !l.is_empty()).or_else(|| lunar_ui.and_then(|tw| lunar_day(y, m, d, tw)));
            let off_day = mark.is_some_and(|x| x.off);
            let ink = if today { p.bg } else { mix(grey, if off_day { red } else { p.text }, go.lit) };
            if whole && mark.is_some() && !off_day {
                // a working day: a short bar above the number
                let (cx, t) = ((cell.left + cell.right) / 2, cell.top + sc(mz(2)));
                fill(dc, RECT { left: cx - sc(mz(7)), top: t, right: cx + sc(mz(7)), bottom: t + sc(mz(2)) }, ink, 0);
            }
            if let Some(lab) = &small {
                // solar day above; its name, lunar day (or month name on its 1st) in small print below
                label(dc, &d.to_string(), at(18 + 42 * col, top, 60 + 42 * col, top + 18), area, ink);
                SelectObject(dc, f_tiny);
                label(dc, lab, at(18 + 42 * col, top + 17, 60 + 42 * col, bottom), area, if today || off_day { ink } else { p.dim });
                SelectObject(dc, f_txt);
            } else {
                label(dc, &d.to_string(), cell, area, ink);
            }
            if whole && page.marks & (1 << d) != 0 {
                // a dot: something is set for this day; top-right when the small line uses the bottom
                let (cx, cy_dot) = if small.is_some() {
                    (cell.right - sc(mz(9)), cell.top + sc(mz(9)))
                } else {
                    ((cell.left + cell.right) / 2, cell.bottom - sc(mz(5)))
                };
                let dot = sc(mz(2));
                fill(dc, RECT { left: cx - dot, top: cy_dot - dot, right: cx + dot, bottom: cy_dot + dot }, if today { p.bg } else { p.accent }, 2 * dot);
            }
        }
    }
}
