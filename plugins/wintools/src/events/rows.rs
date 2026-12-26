//! What a row of the list shows, and the order of the rows: a click on a column's title sorts by it.
use super::{Evt, field};
use std::{cell::Cell, cmp::Ordering, ptr::null};
use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*};
use winrust_common::t;

const TIME: usize = 1;
thread_local!(static SORT: Cell<(usize, bool)> = const { Cell::new((TIME, false)) }); // column, ascending; the newest event first

/// The column to sort by and whether it goes up, once the title of `col` was clicked: the same column turns round, the time starts
/// with the newest, the level with the most severe.
fn next(now: (usize, bool), col: usize) -> (usize, bool) {
    if now.0 == col { (col, !now.1) } else { (col, col != TIME) }
}

pub(super) fn clicked(col: usize) {
    SORT.set(next(SORT.get(), col));
}

pub(super) fn sorted_by() -> (usize, bool) { SORT.get() }

/// Critical = 1 to verbose = 5; an event without a level is information.
fn severity(xml: &str) -> u32 {
    field(xml, "Level", None).and_then(|n| n.parse().ok()).filter(|n| (1..=5).contains(n)).unwrap_or(4)
}

fn id(xml: &str) -> u32 {
    field(xml, "EventID", None).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Sorts `rows`, numbers of `events`, which come with the newest first; equal ones stay so.
pub(super) fn sort(rows: &mut [usize], events: &[Evt]) {
    order(rows, SORT.get(), |i| (events[i].xml.as_str(), events[i].provider.as_str()));
}

fn order<'a>(rows: &mut [usize], (col, up): (usize, bool), at: impl Fn(usize) -> (&'a str, &'a str)) {
    let way = |o: Ordering| if up { o } else { o.reverse() };
    match col {
        0 => rows.sort_by_cached_key(|&i| if up { severity(at(i).0) } else { 9 - severity(at(i).0) }),
        2 => rows.sort_by(|&a, &b| way(at(a).1.to_lowercase().cmp(&at(b).1.to_lowercase()))),
        3 => rows.sort_by_cached_key(|&i| if up { id(at(i).0) } else { u32::MAX - id(at(i).0) }),
        _ => rows.sort_by(|a, b| way(b.cmp(a))),
    }
}

/// "2026-12-14T10:11:12.5Z" (UTC) -> local "2026-12-14 13:11:12".
pub(super) fn local_time(s: &str) -> String {
    let n: Vec<u16> = s.split(['-', 'T', ':', '.', 'Z']).filter_map(|p| p.parse().ok()).take(6).collect();
    let [y, mo, d, h, mi, sec] = n[..] else { return s.to_string() };
    let utc = SYSTEMTIME { wYear: y, wMonth: mo, wDayOfWeek: 0, wDay: d, wHour: h, wMinute: mi, wSecond: sec, wMilliseconds: 0 };
    let (mut ft, mut l): (FILETIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    unsafe {
        if SystemTimeToFileTime(&utc, &mut ft) == 0 || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut l) == 0 {
            return s.to_string();
        }
    }
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond)
}

pub(super) fn level(n: &str) -> &'static str {
    match n {
        "1" => t!("Критический", "Critical", ar: "حرج", tw: "重大", uk: "Критичний", es: "Crítico", fr: "Critique", de: "Kritisch", tr: "Kritik", pl: "Krytyczny"),
        "2" => t!("Ошибка", "Error", ar: "خطأ", tw: "錯誤", uk: "Помилка", es: "Error", fr: "Erreur", de: "Fehler", tr: "Hata", pl: "Błąd"),
        "3" => t!("Предупреждение", "Warning", ar: "تحذير", tw: "警告", uk: "Попередження", es: "Advertencia", fr: "Avertissement", de: "Warnung", tr: "Uyarı", pl: "Ostrzeżenie"),
        "5" => t!("Подробно", "Verbose", ar: "مفصّل", tw: "詳細", uk: "Докладно", es: "Detallado", fr: "Commentaires", de: "Ausführlich", tr: "Ayrıntılı", pl: "Szczegółowe"),
        _ => t!("Сведения", "Information", ar: "المعلومات", tw: "資訊", uk: "Відомості", es: "Información", fr: "Informations", de: "Informationen", tr: "Bilgi", pl: "Informacje"),
    }
}

#[cfg(test)]
mod tests {
    use super::{next, order};

    #[test]
    fn a_title_sorts_and_a_second_click_turns_it_round() {
        assert_eq!((next((1, false), 0), next((0, true), 0)), ((0, true), (0, false)));
        assert_eq!((next((1, false), 1), next((3, true), 1)), ((1, true), (1, false)));
    }

    #[test]
    fn equal_events_stay_with_the_newest_first() {
        let xml = |level: &str, id: &str| format!("<Event><EventID>{id}</EventID><Level>{level}</Level></Event>");
        let events = [(xml("4", "7036"), "Service"), (xml("2", "41"), "kernel"), (xml("0", "9"), "Disk"), (xml("2", "1001"), "Service")];
        let by = |col, up| {
            let mut rows = vec![0, 1, 2, 3];
            order(&mut rows, (col, up), |i| (events[i].0.as_str(), events[i].1));
            rows
        };
        assert_eq!((by(1, false), by(1, true)), (vec![0, 1, 2, 3], vec![3, 2, 1, 0]));
        assert_eq!((by(0, true), by(0, false)), (vec![1, 3, 0, 2], vec![0, 2, 1, 3]));
        assert_eq!((by(2, true), by(2, false)), (vec![2, 1, 0, 3], vec![0, 3, 1, 2]));
        assert_eq!((by(3, true), by(3, false)), (vec![2, 1, 3, 0], vec![0, 3, 1, 2]));
    }
}
