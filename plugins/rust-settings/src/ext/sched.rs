//! Night Light schedule (#1831): the time window saved here and applied by the rs-shell overlay.
//!
//! Stored next to the filter's `Kelvin` as `SchedFrom`/`SchedTo` (minutes since midnight); both absent or equal = off.
//! `SchedApplied` is the state the overlay last set: it is cleared on every change so the overlay looks again at once.

use crate::sys;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW};

const NIGHT: &str = r"Software\WinRust\NightLight";
const FROM: &str = "SchedFrom";
const TO: &str = "SchedTo";
const APPLIED: &str = "SchedApplied";

/// Minutes since midnight as "HH:MM".
fn clock(m: u32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Minutes since midnight of "HH:MM" (one or two digits for the hour); None when it is not a clock time.
fn parse_clock(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Parses "HH:MM-HH:MM" (a hyphen or an en dash); an empty text means no schedule.
pub fn parse(text: &str) -> Result<Option<(u32, u32)>, ()> {
    let s = text.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let (a, b) = s.split_once('-').or_else(|| s.split_once('\u{2013}')).ok_or(())?;
    let (from, to) = (parse_clock(a).ok_or(())?, parse_clock(b).ok_or(())?);
    if from == to {
        return Err(()); // an empty window is no schedule: say so instead of storing nothing
    }
    Ok(Some((from, to)))
}

/// The saved window, None when the schedule is off or the values are not valid.
pub fn window() -> Option<(u32, u32)> {
    let (from, to) = (sys::dword(HKEY_CURRENT_USER, NIGHT, FROM)?, sys::dword(HKEY_CURRENT_USER, NIGHT, TO)?);
    (from < 1440 && to < 1440 && from != to).then_some((from, to))
}

/// What the Display page shows on the row: "22:00-07:00" or "Off".
pub fn schedule_text() -> String {
    match window() {
        Some((from, to)) => format!("{}-{}", clock(from), clock(to)),
        None => t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关闭", cs: "Vypnuto", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимк.", it: "Disattivato").into(),
    }
}

fn delete(name: &str) {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, sys::wide(NIGHT).as_ptr(), sys::wide(name).as_ptr()) };
}

/// Saves what was typed in the prompt: empty turns the schedule off, "HH:MM-HH:MM" sets it. Err = the text to show.
pub fn submit_schedule(text: &str) -> Result<(), String> {
    let w = match parse(text) {
        Ok(w) => w,
        Err(()) => {
            return Err(t!("Время в виде ЧЧ:ММ-ЧЧ:ММ, например 22:00-07:00", "Times like HH:MM-HH:MM, e.g. 22:00-07:00", ar: "أوقات مثل HH:MM-HH:MM، مثال 22:00-07:00", ja: "HH:MM-HH:MM の形式で入力してください (例: 22:00-07:00)", pt: "Horários como HH:MM-HH:MM, por exemplo 22:00-07:00", zh: "时间格式为 HH:MM-HH:MM，例如 22:00-07:00", cs: "Časy ve tvaru HH:MM-HH:MM, např. 22:00-07:00", es: "Horas como HH:MM-HH:MM, por ejemplo 22:00-07:00", de: "Zeiten wie HH:MM-HH:MM, z. B. 22:00-07:00", fr: "Des heures comme HH:MM-HH:MM, par exemple 22:00-07:00", tr: "SS:DD-SS:DD biçiminde saatler, ör. 22:00-07:00", tw: "時間格式為 HH:MM-HH:MM，例如 22:00-07:00", ko: "HH:MM-HH:MM 형식의 시각, 예: 22:00-07:00", uk: "Час у вигляді ГГ:ХХ-ГГ:ХХ, наприклад 22:00-07:00", it: "Orari nel formato HH:MM-HH:MM, es. 22:00-07:00").into());
        }
    };
    match w {
        Some((from, to)) => {
            sys::set_hkcu_dword(NIGHT, FROM, from);
            sys::set_hkcu_dword(NIGHT, TO, to);
        }
        None => {
            delete(FROM);
            delete(TO);
        }
    }
    // the overlay must re-read the window instead of keeping the state it set for the old one
    delete(APPLIED);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_times_the_prompt_takes() {
        assert_eq!(parse("22:00-07:00"), Ok(Some((22 * 60, 7 * 60))));
        assert_eq!(parse(" 8:30 - 17:05 "), Ok(Some((8 * 60 + 30, 17 * 60 + 5))));
        assert_eq!(parse("22:00\u{2013}07:00"), Ok(Some((22 * 60, 7 * 60))));
        assert_eq!(parse("  "), Ok(None)); // empty: schedule off
    }

    #[test]
    fn rejects_what_is_not_a_time_window() {
        for bad in ["22", "22:00", "22:00-", "-07:00", "24:00-07:00", "22:60-07:00", "22:0-07:00", "22:00-07:00-06:00", "22:00-07:00 x", "ab:cd-07:00"] {
            assert_eq!(parse(bad), Err(()), "{bad}");
        }
        assert_eq!(parse("07:00-07:00"), Err(())); // an empty window is not a schedule
    }

    #[test]
    fn shows_a_window_as_clock_times() {
        assert_eq!(format!("{}-{}", clock(22 * 60), clock(7 * 60)), "22:00-07:00");
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(23 * 60 + 59), "23:59");
    }
}
