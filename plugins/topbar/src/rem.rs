//! Reminders of the calendar flyout: added for a day with "HH:MM text", kept in `%APPDATA%\topbar-reminders.txt`
//! (one `yyyy-mm-dd hh:mm|text` per line). One that fell due is asked about: done, or remind again later. One that repeats says
//! so after the time: `hh:mm:daily`, `hh:mm:weekly`, `hh:mm:monthly31`; a bar that does not know this yet reads it as a single one.
//! One that fell due hours ago, while the PC was off or asleep, was missed: it stays in the calendar until it is deleted,
//! or moves on to its next time if it repeats.

use std::sync::{LazyLock, Mutex, atomic::{AtomicBool, Ordering}};

mod repeat;
mod text;
mod time;
pub use repeat::{Every, repeating};
use repeat::{day_rows, month_days, move_on, next_after, next_day, occurs};
use text::{line, to_line};
use time::clock;
pub(crate) use time::{bad_time, without_time};

type Day = (i32, i32, i32); // y, m, d
type When = (i32, i32, i32, i32, i32); // y, m, d, hh, mm

/// When a due reminder comes back.
#[derive(Clone, Copy)]
enum Snooze {
    Minutes(i32),
    Tomorrow, // at its own time of day
}

/// How many minutes late a reminder is still shown as one that is due now.
const GRACE: i32 = 4 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Rem {
    pub at: When, // of one that repeats: the next time
    pub text: String,
    pub every: Every,
}

static LIST: LazyLock<Mutex<Vec<Rem>>> = LazyLock::new(|| Mutex::new(load().unwrap_or_default()));
static SAVED: AtomicBool = AtomicBool::new(true); // LIST holds nothing that the file lacks
static ASKED: Mutex<Vec<Rem>> = Mutex::new(Vec::new()); // the due ones a dialog is open for; they stay in LIST until it is answered

fn file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("topbar-reminders.txt")
}

/// None: the file is there but cannot be read, so it must not be replaced.
fn load() -> Option<Vec<Rem>> {
    let text = match std::fs::read_to_string(file()) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return None,
    };
    let mut v: Vec<Rem> = text.trim_start_matches('\u{feff}').lines().filter_map(line).collect(); // Notepad may add a BOM
    v.sort_by_key(|r| r.at);
    Some(v)
}

/// The list to change: the file's, which may have been edited meanwhile, and what could not be saved before.
fn merged(file: Vec<Rem>, ours: Vec<Rem>, saved: bool) -> Vec<Rem> {
    let new: Vec<Rem> = ours.into_iter().filter(|r| !saved && !file.contains(r)).collect();
    file.into_iter().chain(new).collect()
}

fn change(f: impl FnOnce(&mut Vec<Rem>)) {
    let mut v = LIST.lock().unwrap();
    let file = load();
    let readable = file.is_some();
    if let Some(file) = file {
        *v = merged(file, std::mem::take(&mut *v), SAVED.load(Ordering::Relaxed));
    }
    f(&mut v);
    v.sort_by_key(|r| r.at);
    SAVED.store(readable && save(&v).is_ok(), Ordering::Relaxed);
}

fn save(v: &[Rem]) -> std::io::Result<()> {
    let s: String = v.iter().map(to_line).collect();
    winrust_common::style::write_atomic_bytes(&file(), s.as_bytes()) // never half a list
}

fn word() -> &'static str {
    t!("Напоминание", "Reminder", ar: "تذكير", ja: "リマインダー", pt: "Lembrete", zh: "提醒", es: "Recordatorio", de: "Erinnerung", fr: "Rappel", tr: "Anımsatıcı", tw: "提醒", ko: "알림", uk: "Нагадування", pl: "Przypomnienie")
}

/// "15:30 call mum" → 15:30 on `day`; without a time: 09:00, or an hour from now when the day is today. None: nothing, or a `bad_time`.
pub fn parse(input: &str, day: (i32, i32, i32), now: (i32, i32, i32, i32, i32)) -> Option<Rem> {
    let s: String = input.chars().map(|c| if c == '|' || c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();
    if s.is_empty() || bad_time(s) {
        return None;
    }
    let (first, rest) = s.split_once(' ').unwrap_or((s, ""));
    let timed = clock(first);
    let ((h, m), text) = match timed {
        Some(hm) => (hm, if rest.trim().is_empty() { word() } else { rest.trim() }),
        None => {
            let later = (now.3 * 60 + now.4 + 60).min(23 * 60 + 59);
            (if day == (now.0, now.1, now.2) { (later / 60, later % 60) } else { (9, 0) }, s)
        }
    };
    Some(Rem { at: (day.0, day.1, day.2, h, m), text: text.to_string(), every: Every::Once })
}

pub fn now() -> (i32, i32, i32, i32, i32) {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (t.wYear as i32, t.wMonth as i32, t.wDay as i32, t.wHour as i32, t.wMinute as i32)
}

pub fn add(r: Rem) {
    change(|v| v.push(r));
}

pub fn remove(r: &Rem) {
    change(|v| {
        if let Some(i) = v.iter().position(|x| x == r) {
            v.remove(i);
        }
    });
}

fn day_mask(rows: &[Rem], (year, month): (i32, i32)) -> u32 {
    (1..=month_days(year, month)).filter(|&d| rows.iter().any(|r| occurs(r, (year, month, d)))).fold(0, |bits, d| bits | (1 << d))
}

pub fn marked_days(month: (i32, i32)) -> u32 {
    day_mask(&LIST.lock().unwrap(), month)
}
/// The reminders of one day, in time order.
pub fn on_day(d: (i32, i32, i32)) -> Vec<Rem> {
    day_rows(&LIST.lock().unwrap(), d)
}

/// When a reminder of `at` comes back if it is put off at `n`. By the clock on the wall: in the hour that daylight saving
/// skips it comes when the clock jumps, in the one it repeats up to an hour late, never at once.
fn snoozed(at: When, by: Snooze, n: When) -> When {
    let (minutes, day) = match by {
        Snooze::Minutes(m) => (n.3 * 60 + n.4 + m, (n.0, n.1, n.2)),
        Snooze::Tomorrow => (at.3 * 60 + at.4 + 24 * 60, (n.0, n.1, n.2)),
    };
    let (y, m, d) = if minutes >= 24 * 60 { next_day(day) } else { day };
    (y, m, d, minutes / 60 % 24, minutes % 60)
}

/// The answer for the `due` ones: put off, or done (None) and dropped. Those that repeat go on with their next
/// time either way, putting off is for this one time only. One deleted in the calendar meanwhile stays deleted.
fn settle(rows: &mut Vec<Rem>, due: &[Rem], by: Option<Snooze>, n: When) {
    for r in due {
        if let Some(i) = rows.iter().position(|x| x == r) {
            let r = rows.remove(i);
            let next = next_after(&r, n);
            if r.every != Every::Once {
                rows.push(Rem { at: next, ..r.clone() });
            }
            let again = by.map(|by| snoozed(r.at, by, n)).filter(|&at| r.every == Every::Once || at != next);
            rows.extend(again.map(|at| Rem { at, text: r.text, every: Every::Once }));
        }
    }
    rows.sort_by_key(|r| r.at);
}

/// Shows the due ones in one dialog and waits. Only its Done button ends them: Enter or Space from somebody who was typing,
/// and Esc, put them off for five minutes.
fn ask(due: &[Rem]) -> Option<Snooze> {
    use crate::{Button, on_accent, pal};
    const SHOWN: usize = 5;
    let mut lines: Vec<String> = due.iter().take(SHOWN).map(|r| format!("{:02}:{:02}  {}", r.at.3, r.at.4, r.text)).collect();
    if due.len() > SHOWN {
        lines.push(format!("+{}", due.len() - SHOWN));
    }
    let buttons = [
        Button { id: 101, label: t!("Через 5 мин", "In 5 min", ar: "بعد 5 دقائق", ja: "5分後", pt: "Em 5 min", zh: "5 分钟后", es: "En 5 min", de: "In 5 Min.", fr: "Dans 5 min", tr: "5 dk sonra", tw: "5 分鐘後", ko: "5분 후", uk: "Через 5 хв", pl: "Za 5 min"), color: None },
        Button { id: 102, label: t!("Через 1 час", "In 1 hour", ar: "بعد ساعة واحدة", ja: "1時間後", pt: "Em 1 hora", zh: "1 小时后", es: "En 1 hora", de: "In 1 Std.", fr: "Dans 1 h", tr: "1 saat sonra", tw: "1 小時後", ko: "1시간 후", uk: "Через 1 годину", pl: "Za 1 godzinę"), color: None },
        Button { id: 103, label: t!("Завтра", "Tomorrow", ar: "غدًا", ja: "明日", pt: "Amanhã", zh: "明天", es: "Mañana", de: "Morgen", fr: "Demain", tr: "Yarın", tw: "明天", ko: "내일", uk: "Завтра", pl: "Jutro"), color: None },
        Button { id: 104, label: t!("Готово", "Done", ar: "تم", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo", de: "Erledigt", fr: "Terminé", tr: "Tamam", tw: "完成", ko: "완료", uk: "Готово", pl: "Gotowe"), color: Some((pal().accent, on_accent())) },
    ];
    let title = word();
    match unsafe { crate::ask_choice(std::ptr::null_mut(), ("\u{EA8F}", pal().accent), title, &lines.join("\n"), &buttons) } {
        104 => None,
        103 => Some(Snooze::Tomorrow),
        102 => Some(Snooze::Minutes(60)),
        _ => Some(Snooze::Minutes(5)),
    }
}

/// Is a reminder for `at` too late at `n` to be shown as due?
pub fn missed(at: When, n: When) -> bool {
    let minutes = |w: When| crate::lunar::days_from_civil(w.0, w.1 as u32, w.2 as u32) * 1440 + w.3 * 60 + w.4;
    at <= n && minutes(n) - minutes(at) > GRACE
}

/// Due at `n` and not too late for it.
fn is_due(at: When, n: When) -> bool {
    at <= n && !missed(at, n)
}

/// The missed ones nobody was told about: they fell due after `told`, the last look before `n`.
fn missed_since(rows: &[Rem], told: When, n: When) -> Vec<String> {
    rows.iter().filter(|r| r.at > told && missed(r.at, n)).map(|r| format!("{:04}-{:02}-{:02} {:02}:{:02}  {}", r.at.0, r.at.1, r.at.2, r.at.3, r.at.4, r.text)).collect()
}

/// Says by the clock, for a few seconds and without taking the keyboard, which reminders were missed: after the start of the
/// bar and after a long sleep. Returns the time up to which they were told.
fn tell_missed(n: When) -> When {
    use std::sync::atomic::Ordering::Relaxed;
    thread_local! { static TOLD: std::cell::Cell<When> = const { std::cell::Cell::new((0, 0, 0, 0, 0)) }; }
    let mut lines = missed_since(&LIST.lock().unwrap(), TOLD.get(), n);
    if !lines.is_empty() {
        // not while nobody would see it: the bar is starting, a panel is open, the screen is locked or a program fills it
        let mut quns = 0;
        let away = unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut quns) } >= 0 && matches!(quns, 1..=4); // QUNS_NOT_PRESENT..=QUNS_PRESENTATION_MODE
        if away || crate::BAR.load(Relaxed) == 0 || crate::FULLSCREEN.load(Relaxed) || crate::fly::any_open() {
            return TOLD.get(); // asked again the next second
        }
    }
    TOLD.set(n);
    if lines.is_empty() {
        return n;
    }
    let more = lines.len().saturating_sub(5);
    if more > 0 {
        lines.drain(..more); // the latest ones
        lines.push(format!("+{more}"));
    }
    let title = t!("Пропущенные напоминания", "Missed reminders", ar: "التذكيرات الفائتة", ja: "見逃したリマインダー", pt: "Lembretes perdidos", zh: "错过的提醒", es: "Recordatorios perdidos", de: "Verpasste Erinnerungen", fr: "Rappels manqués", tr: "Kaçırılan anımsatıcılar", tw: "錯過的提醒", ko: "놓친 알림", uk: "Пропущені нагадування", pl: "Pominięte przypomnienia");
    crate::notif::FRESH.lock().unwrap().push(crate::notif::Note { id: 0, aumid: String::new(), app: title.into(), text: lines.join("\n") });
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(crate::BAR.load(Relaxed) as _, crate::TOAST, 0, 0) };
    n
}

/// Called every second: the ones that fell due are asked about, one dialog for all; the missed ones stay. A full-screen
/// program is not interrupted: they wait until it is left, however long that takes, only the island may show them.
pub fn check() {
    thread_local! {
        static TOLD: std::cell::Cell<When> = const { std::cell::Cell::new((0, 0, 0, 0, 0)) };
        static WAITING: std::cell::RefCell<Vec<Rem>> = const { std::cell::RefCell::new(Vec::new()) }; // for the full-screen program to be left
    }
    let n = now();
    let told = tell_missed(n);
    let due: Vec<Rem> = {
        let asked = ASKED.lock().unwrap();
        let waited = |r: &Rem| WAITING.with_borrow(|w| w.contains(r));
        let keep = |r: &Rem| asked.contains(r) || waited(r);
        let moved = move_on(&mut LIST.lock().unwrap().clone(), told, n, keep);
        if moved {
            change(|v| _ = move_on(v, told, n, keep)); // the file's list: never written over one that cannot be read
        }
        let v = LIST.lock().unwrap();
        v.iter().filter(|r| (is_due(r.at, n) || waited(r)) && !asked.contains(r)).cloned().collect()
    };
    if due.is_empty() {
        return;
    }
    let told = TOLD.replace(n);
    for r in due.iter().filter(|r| r.at > told) {
        crate::island::remind(&r.text); // the island shows it too, without taking the keyboard
    }
    if unsafe { crate::tip_suppressed() } {
        WAITING.set(due);
        return;
    }
    WAITING.take();
    ASKED.lock().unwrap().extend(due.iter().cloned());
    let asked = due.clone();
    let started = crate::shared::spawn(move || {
        let by = ask(&due);
        change(|v| settle(v, &due, by, now()));
        ASKED.lock().unwrap().retain(|r| !due.contains(r));
    });
    if !started {
        ASKED.lock().unwrap().retain(|r| !asked.contains(r)); // no memory for a thread: tried again the next second
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: (i32, i32, i32, i32, i32) = (2026, 12, 9, 14, 30);

    #[test]
    fn timed_untimed_and_junk() {
        assert_eq!(parse("15:30 call mum", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 15, 30));
        assert_eq!(parse("buy milk", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 9, 0)); // other day: 09:00
        assert_eq!(parse("buy milk", (2026, 12, 9), NOW).unwrap().at, (2026, 12, 9, 15, 30)); // today: in an hour
        assert!(["25:00 x", "9:75", "24:00 x"].iter().all(|s| parse(s, (2026, 12, 10), NOW).is_none() && bad_time(s))); // never quietly another time
        assert_eq!(parse("http://x y", (2026, 12, 10), NOW).unwrap().text, "http://x y"); // not a time: all text
        assert!(parse("   ", (2026, 12, 10), NOW).is_none());
        assert_eq!(parse("9:05 a|b", (2026, 12, 10), NOW).unwrap().text, "a b");
    }

    #[test]
    fn file_line_round_trip() {
        let r = Rem { at: (2026, 1, 2, 3, 4), text: "x y".into(), every: Every::Once };
        assert_eq!(line("2026-01-02 03:04|x y"), Some(r.clone()));
        assert_eq!(to_line(&r), "2026-01-02 03:04|x y\n"); // a single one is written as before
        for (every, l) in [(Every::Day, "2026-01-02 03:04:daily|x y"), (Every::Week, "2026-01-02 03:04:weekly|x y"), (Every::Month(31), "2026-01-02 03:04:monthly31|x y")] {
            let r = Rem { every, ..r.clone() };
            assert_eq!(to_line(&r), format!("{l}\n"));
            assert_eq!(line(l), Some(r));
        }
        for l in ["2026-01-02 03:04:yearly|x y", "2026-01-02 03:04:monthly0|x y"] {
            assert_eq!(line(l), Some(r.clone())); // not known: once
        }
        assert_eq!(line("2026-13-02 03:04:monthly2|x y").unwrap().every, Every::Once); // no such date
    }

    fn rem(at: When, every: Every) -> Rem {
        Rem { at, text: String::new(), every }
    }

    #[test]
    fn a_day_goes_by_the_hour() {
        let rows = [rem((2026, 12, 9, 18, 0), Every::Day), rem((2026, 12, 12, 9, 0), Every::Once), rem((2026, 12, 13, 8, 0), Every::Once)];
        assert_eq!(day_rows(&rows, (2026, 12, 12)), [rows[1].clone(), rows[0].clone()]);
    }

    #[test]
    fn repeats_skip_what_was_missed() {
        assert_eq!(next_after(&rem((2026, 12, 9, 14, 30), Every::Day), NOW), (2026, 12, 10, 14, 30)); // just due
        assert_eq!(next_after(&rem((2026, 12, 1, 9, 0), Every::Day), NOW), (2026, 12, 10, 9, 0)); // eight days off
        assert_eq!(next_after(&rem((2026, 12, 1, 18, 0), Every::Day), NOW), (2026, 12, 9, 18, 0)); // still to come today
        assert_eq!(next_after(&rem((2026, 12, 31, 9, 0), Every::Day), (2026, 12, 31, 9, 0)), (2027, 1, 1, 9, 0));
        assert_eq!(next_after(&rem((2026, 12, 2, 14, 30), Every::Week), NOW), (2026, 12, 16, 14, 30)); // Wednesday stays Wednesday
        assert_eq!(next_after(&rem((2026, 12, 28, 9, 0), Every::Week), (2026, 12, 28, 9, 0)), (2027, 1, 4, 9, 0));
        assert_eq!(next_after(&rem((2026, 12, 9, 9, 0), Every::Once), NOW), (2026, 12, 9, 9, 0));
    }

    #[test]
    fn the_31st_is_the_last_day_of_a_shorter_month_and_comes_back() {
        let mut r = rem((2028, 1, 31, 9, 0), Every::Month(31));
        for day in [(2028, 2, 29), (2028, 3, 31), (2028, 4, 30), (2028, 5, 31)] {
            r.at = next_after(&r, r.at);
            assert_eq!((r.at.0, r.at.1, r.at.2), day);
        }
        assert_eq!(next_after(&rem((2026, 12, 31, 9, 0), Every::Month(31)), (2027, 2, 3, 0, 0)), (2027, 2, 28, 9, 0));
    }

    #[test]
    fn an_answered_repeating_one_goes_on_and_is_put_off_only_once() {
        let daily = rem((2026, 10, 25, 2, 30), Every::Day);
        let answer = |by| {
            let mut rows = vec![daily.clone()];
            settle(&mut rows, std::slice::from_ref(&daily), by, (2026, 10, 25, 2, 31));
            rows
        };
        let next = rem((2026, 10, 26, 2, 30), Every::Day); // not again at 2:30 when the clock goes back at 3:00
        assert_eq!(answer(None), std::slice::from_ref(&next));
        assert_eq!(answer(Some(Snooze::Minutes(5))), [rem((2026, 10, 25, 2, 36), Every::Once), next.clone()]);
        assert_eq!(answer(Some(Snooze::Tomorrow)), [next]); // it comes tomorrow anyway: one, not two
    }

    #[test]
    fn a_missed_repeating_one_moves_on_once_told_or_when_it_is_due_again() {
        let old = (2026, 12, 2, 14, 30);
        let mut rows = [rem((2026, 12, 1, 9, 0), Every::Day), rem(old, Every::Week), rem(old, Every::Once)];
        assert!(move_on(&mut rows, (0, 0, 0, 0, 0), NOW, |_| false));
        assert_eq!(rows.each_ref().map(|r| r.at), [(2026, 12, 1, 9, 0), NOW, old]); // the weekly one is due this very minute
        assert!(move_on(&mut rows, NOW, NOW, |_| false));
        assert_eq!(rows.each_ref().map(|r| r.at), [(2026, 12, 10, 9, 0), NOW, old]); // today's 9:00 is missed too
        assert!(!move_on(&mut rows, NOW, NOW, |_| false));
        let mut rows = [rem((2026, 12, 1, 9, 0), Every::Day)];
        assert!(!move_on(&mut rows, NOW, NOW, |_| true)); // its dialog is still open
    }

    #[test]
    fn a_new_repeating_one_starts_at_its_next_time() {
        let r = parse("9:00 water", (2026, 12, 9), NOW).unwrap(); // gone for today
        assert_eq!(repeating(r.clone(), Every::Once, NOW).at, r.at); // a single one is left for the caller to refuse
        assert_eq!(repeating(r.clone(), Every::Day, NOW).at, (2026, 12, 10, 9, 0));
        assert_eq!(repeating(r.clone(), Every::Week, NOW).at, (2026, 12, 16, 9, 0));
        let r = repeating(r, Every::Month(0), NOW);
        assert_eq!((r.at, r.every), ((2027, 1, 9, 9, 0), Every::Month(9)));
    }

    #[test]
    fn the_calendar_marks_repeats_from_their_next_time_on() {
        assert_eq!(day_mask(&[rem((2026, 2, 26, 9, 0), Every::Day)], (2026, 2)), 1 << 26 | 1 << 27 | 1 << 28);
        assert_eq!(day_mask(&[rem((2026, 12, 9, 9, 0), Every::Week)], (2026, 12)), 1 << 9 | 1 << 16 | 1 << 23 | 1 << 30);
        assert_eq!(day_mask(&[rem((2026, 12, 31, 9, 0), Every::Month(31))], (2027, 2)), 1 << 28);
        assert_eq!(day_mask(&[rem((2026, 12, 31, 9, 0), Every::Month(31))], (2026, 11)), 0);
    }

    #[test]
    fn edits_of_the_file_and_what_was_not_saved_are_both_kept() {
        let at = |d| Rem { at: (2026, 12, d, 9, 0), text: "x".into(), every: Every::Once };
        assert_eq!(merged(vec![at(1), at(2)], vec![at(1), at(3)], true), [at(1), at(2)]); // 3 was deleted in the file
        assert_eq!(merged(vec![at(1), at(2)], vec![at(1), at(3)], false), [at(1), at(2), at(3)]);
    }

    #[test]
    fn snoozing_crosses_midnight_months_and_years() {
        let at = (2026, 12, 9, 14, 0);
        assert_eq!(snoozed(at, Snooze::Minutes(5), NOW), (2026, 12, 9, 14, 35)); // from the answer, not from the reminder
        assert_eq!(snoozed(at, Snooze::Minutes(60), (2026, 12, 31, 23, 30)), (2027, 1, 1, 0, 30));
        assert_eq!(snoozed(at, Snooze::Minutes(5), (2026, 4, 30, 23, 55)), (2026, 5, 1, 0, 0));
        assert_eq!(snoozed(at, Snooze::Tomorrow, NOW), (2026, 12, 10, 14, 0)); // its own time of day
        assert_eq!(snoozed(at, Snooze::Tomorrow, (2028, 2, 28, 18, 0)), (2028, 2, 29, 14, 0));
        assert_eq!(snoozed(at, Snooze::Tomorrow, (2026, 2, 28, 18, 0)), (2026, 3, 1, 14, 0));
    }

    #[test]
    fn an_answer_moves_or_drops_only_the_due_ones() {
        let at = |d, text: &str| Rem { at: (2026, 12, d, 14, 0), text: text.into(), every: Every::Once };
        let all = [at(9, "a"), at(9, "b"), at(10, "c")];
        let mut rows = all.to_vec();
        settle(&mut rows, &all[..2], None, NOW);
        assert_eq!(rows, [at(10, "c")]);
        let mut rows = all[1..].to_vec(); // "a" was deleted in the calendar while the dialog was open
        settle(&mut rows, &all[..2], Some(Snooze::Minutes(5)), NOW);
        assert_eq!(rows, [Rem { at: (2026, 12, 9, 14, 35), text: "b".into(), every: Every::Once }, at(10, "c")]);
    }

    #[test]
    fn hours_late_is_missed_and_a_little_late_is_due() {
        assert!(is_due((2026, 12, 9, 14, 30), NOW)); // this very minute
        assert!(is_due((2026, 12, 9, 10, 30), NOW)); // the last minute of the grace period
        assert!(missed((2026, 12, 9, 10, 29), NOW) && !is_due((2026, 12, 9, 10, 29), NOW));
        assert!(!missed((2026, 12, 9, 14, 31), NOW) && !is_due((2026, 12, 9, 14, 31), NOW)); // still to come
        assert!(is_due((2025, 12, 31, 23, 0), (2026, 1, 1, 1, 0))); // over the new year
        assert!(missed((2024, 2, 28, 23, 0), (2024, 3, 1, 1, 0))); // February 29 lies between
        assert!(is_due((2026, 2, 28, 23, 0), (2026, 3, 1, 1, 0)));
    }

    #[test]
    fn missed_reminders_are_told_once() {
        let at = |d, h, text: &str| Rem { at: (2026, 12, d, h, 0), text: text.into(), every: Every::Once };
        let rows = [at(7, 9, "a"), at(8, 9, "b"), at(9, 14, "due"), at(10, 9, "later")];
        assert_eq!(missed_since(&rows, (0, 0, 0, 0, 0), NOW), ["2026-12-07 09:00  a", "2026-12-08 09:00  b"]); // at the start
        assert_eq!(missed_since(&rows, (2026, 12, 7, 20, 0), NOW), ["2026-12-08 09:00  b"]); // asleep since the 7th
        assert!(missed_since(&rows, NOW, NOW).is_empty());
    }
}

#[test]
fn month_marks_ignore_other_months_and_combine_duplicates() {
    let at = |y, m, d| Rem { at: (y, m, d, 8, 30), text: String::new(), every: Every::Once };
    let rows = [at(2026, 1, 1), at(2026, 1, 31), at(2026, 1, 1), at(2026, 2, 9), at(2025, 1, 2)];
    assert_eq!(day_mask(&rows, (2026, 1)), 2 | (1 << 31));
    assert_eq!(day_mask(&rows, (2026, 3)), 0);
}
