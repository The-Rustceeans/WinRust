//! A clock button inside the flyout. The menu edits the existing draft without
//! creating a window or taking keyboard / IME focus from the reminder field.
use super::*;

#[derive(Clone, Copy)]
enum Preset {
    After(i32),
    Tomorrow(i32),
}
use Preset::*;

const TIMES: [Preset; 7] = [After(30), After(60), After(240), After(720), After(1440), Tomorrow(9), Tomorrow(15)];

impl Preset {
    fn label(self) -> String {
        match self {
            After(30) => t!("+30 мин", "+30 min", ar: "+30 دقيقة", ja: "30分後", pt: "+30 min", zh: "半小时后", tw: "半小時後",
                cs: "+30 min", es: "+30 min", de: "+30 Min.", fr: "+30 min", tr: "+30 dk.", ko: "30분 후", uk: "+30 хв", pl: "+30 min").into(),
            After(minutes) => {
                let h = minutes / 60;
                tf!("+{h} ч", "+{h} h", ar: "+{h} س", ja: "{h}時間後", pt: "+{h} h", zh: "{h} 小时后", tw: "{h} 小時後",
                    cs: "+{h} h", es: "+{h} h", de: "+{h} Std.", fr: "+{h} h", tr: "+{h} sa.", ko: "{h}시간 후", uk: "+{h} год", pl: "+{h} godz.")
            }
            Tomorrow(h) => tf!("Завтра, {h}:00", "Tomorrow, {h}:00", ar: "غدًا، {h}:00", ja: "明日 {h}:00", pt: "Amanhã, {h}:00",
                zh: "明天 {h}:00", tw: "明天 {h}:00", cs: "Zítra v {h}:00", es: "Mañana, {h}:00", de: "Morgen, {h}:00",
                fr: "Demain, {h}:00", tr: "Yarın {h}:00", ko: "내일 {h}:00", uk: "Завтра, {h}:00", pl: "Jutro, {h}:00"),
        }
    }

    // Reminders store local wall time to the minute. At most one midnight can pass.
    fn target(self, (mut y, mut m, mut d, hour, minute): (i32, i32, i32, i32, i32)) -> (i32, i32, i32, i32, i32) {
        let mut time = match self {
            After(n) => hour * 60 + minute + n,
            Tomorrow(h) => (24 + h) * 60,
        };
        if time >= 1440 {
            time -= 1440;
            d += 1;
            if d > cal_grid(y, m).1 {
                d = 1;
                m += 1;
                if m == 13 { y += 1; m = 1; }
            }
        }
        (y, m, d, time / 60, time % 60)
    }
}

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn dismiss() -> bool { OPEN.replace(false) }

fn apply(index: usize, now: (i32, i32, i32, i32, i32)) {
    let (y, m, d, h, min) = TIMES[index].target(now);
    REM_TEXT.with_borrow_mut(|draft| {
        let body = crate::rem::without_time(draft);
        *draft = format!("{h:02}:{min:02} {body}");
    });
    CAL.set((y, m));
    SELDAY.set((y, m, d));
    REM_PAST.set(false);
}

pub(super) fn activate(choice: Option<usize>) {
    if let Some(i) = choice {
        dismiss();
        if enabled() { apply(i, crate::rem::now()); }
    } else {
        OPEN.set(!OPEN.get());
    }
}

fn top() -> i32 { cal_metrics().rem_y + 28 - CTX_ROW * TIMES.len() as i32 }

fn button() -> RECT { let y = cal_metrics().rem_y; r(CAL_W - 102, y + 38, CAL_W - 72, y + 68) }

fn row(i: usize) -> RECT {
    let y = top() + i as i32 * CTX_ROW;
    r(CAL_W - 211, y, CAL_W - 72, y + CTX_ROW)
}

fn enabled() -> bool {
    // Never truncate a full draft to fit the six-character time prefix.
    REM_TEXT.with_borrow(|draft| crate::rem::without_time(draft).chars().count() <= 74)
}

pub(super) fn hit(x: i32, y: i32) -> Option<(RECT, Act)> {
    if !cal_reminders_on() { return None; }
    let contains = |rc: RECT| x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom;
    if OPEN.get() {
        let i = (0..TIMES.len()).find(|&i| contains(row(i)))?;
        return Some((row(i), Act::RemTime(Some(i))));
    }
    (contains(button()) && enabled()).then(|| (button(), Act::RemTime(None)))
}

pub(super) fn open() -> bool { OPEN.get() }

pub(super) unsafe fn paint(dc: HDC, glyph: HFONT, label: HFONT) {
    if !cal_reminders_on() { return; }
    let hot = |choice| OVER.get() == Some(Act::RemTime(choice));
    let base = card();
    let accent = mix(base, pal().accent, 0.18);
    let active = open() || hot(None);
    fill(dc, button(), if active { accent } else { mix(base, pal().text, 0.06) }, sc(10));
    SelectObject(dc, glyph);
    text(dc, "\u{E823}", button(), if enabled() { pal().text } else { pal().dim }, DT_CENTER);
    if !open() { return; }
    // The grid text batch has already been flushed, so its numbers stay under this surface.
    draw::surface(dc, r(CAL_W - 217, top() - 6, CAL_W - 66, cal_metrics().rem_y + 34), base, sc(12));
    SelectObject(dc, label);
    for (i, preset) in TIMES.iter().enumerate() {
        let rc = row(i);
        if hot(Some(i)) { fill(dc, rc, accent, sc(8)); }
        text(dc, &preset.label(), RECT { left: rc.left + sc(12), ..rc }, pal().text, DT_LEFT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_targets_use_local_minutes_and_roll_over_once() {
        let now = (2024, 2, 28, 23, 45);
        assert_eq!(TIMES.map(|p| p.target(now)), [
            (2024, 2, 29, 0, 15), (2024, 2, 29, 0, 45), (2024, 2, 29, 3, 45),
            (2024, 2, 29, 11, 45), (2024, 2, 29, 23, 45), (2024, 2, 29, 9, 0), (2024, 2, 29, 15, 0),
        ]);
        assert_eq!(After(30).target((2023, 2, 28, 23, 30)), (2023, 3, 1, 0, 0));
        assert_eq!(After(30).target((2024, 2, 29, 8, 15)), (2024, 2, 29, 8, 45));
        assert_eq!(Tomorrow(9).target((2024, 12, 31, 8, 15)), (2025, 1, 1, 9, 0));
    }

    #[test]
    fn preset_replaces_only_the_clock_and_selects_the_target_day() {
        let now = (2026, 12, 31, 23, 55);
        REM_PAST.set(true);
        REM_TEXT.set("9:05 Позвонить 家人".into());
        apply(0, now);
        assert_eq!(CAL.get(), (2027, 1));
        assert_eq!(pick_day(), (2027, 1, 1));
        assert!(!REM_PAST.get());
        assert_eq!(REM_TEXT.take(), "00:25 Позвонить 家人");
        REM_TEXT.set("Plan: tomorrow".into());
        apply(6, now);
        assert_eq!(REM_TEXT.take(), "15:00 Plan: tomorrow");
        apply(1, now);
        assert_eq!(REM_TEXT.take(), "00:55 ");
        REM_TEXT.set("字".repeat(75));
        assert!(!enabled());
    }

    #[test]
    fn preset_menu_hits_only_visible_rows() {
        activate(None);
        for i in 0..TIMES.len() {
            let r = row(i);
            assert!(hit(r.left, r.top).unwrap().1 == Act::RemTime(Some(i)));
        }
        assert!(hit(0, 0).is_none());
        assert!(dismiss());
        assert!(hit(row(0).left, row(0).top).is_none());
    }
}
