//! rust-explorer: date buckets, type groups, headings and folding of the grouped rows.

use super::{Group, group_by, sort_rows, type_text};
use crate::*;

#[derive(Clone, Copy)]
pub(crate) struct BucketCtx { pub(crate) today: i64, pub(crate) off: i64, pub(crate) week_start: i64, pub(crate) last_week_start: i64, pub(crate) month_start: i64, pub(crate) prev_month_start: i64, pub(crate) year_start: i64 }

thread_local! {
    // (today's local day number, local - UTC in ticks, and the local day numbers the headings start at)
    pub(crate) static BCTX: std::cell::Cell<BucketCtx> = const { std::cell::Cell::new(BucketCtx { today: 0, off: 0, week_start: 0, last_week_start: 0, month_start: 0, prev_month_start: 0, year_start: 0 }) };
}

/// The date headings of "Group by date", in bucket order: shown above the rows of each group.
fn bucket_name(i: usize) -> &'static str {
    [
        t!("Сегодня", "Today", ar: "اليوم", ja: "今日", pt: "Hoje", zh: "今天", es: "Hoy", de: "Heute", fr: "Aujourd’hui", tr: "Bugün", tw: "今天", uk: "Сьогодні", it: "Oggi"),
        t!("Вчера", "Yesterday", ar: "أمس", ja: "昨日", pt: "Ontem", zh: "昨天", es: "Ayer", de: "Gestern", fr: "Hier", tr: "Dün", tw: "昨天", uk: "Учора", it: "Ieri"),
        t!("Ранее на этой неделе", "Earlier this week", ar: "في وقت سابق من هذا الأسبوع", ja: "今週", pt: "No início desta semana", zh: "本周早些时候", es: "Anteriormente esta semana", de: "Früher in dieser Woche", fr: "Plus tôt cette semaine", tr: "Bu hafta", tw: "本週較早", uk: "Раніше цього тижня", it: "All'inizio di questa settimana"),
        t!("На прошлой неделе", "Last week", ar: "الأسبوع الماضي", ja: "先週", pt: "Semana passada", zh: "上周", es: "La semana pasada", de: "Letzte Woche", fr: "La semaine dernière", tr: "Geçen hafta", tw: "上週", uk: "Минулого тижня", it: "La settimana scorsa"),
        t!("Ранее в этом месяце", "Earlier this month", ar: "في وقت سابق من هذا الشهر", ja: "今月", pt: "No início deste mês", zh: "本月早些时候", es: "Anteriormente este mes", de: "Früher in diesem Monat", fr: "Plus tôt ce mois-ci", tr: "Bu ay", tw: "本月較早", uk: "Раніше цього місяця", it: "All'inizio di questo mese"),
        t!("В прошлом месяце", "Last month", ar: "الشهر الماضي", ja: "先月", pt: "Mês passado", zh: "上个月", es: "El mes pasado", de: "Letzter Monat", fr: "Le mois dernier", tr: "Geçen ay", tw: "上個月", uk: "Минулого місяця", it: "Il mese scorso"),
        t!("Ранее в этом году", "Earlier this year", ar: "في وقت سابق من هذا العام", ja: "今年", pt: "No início deste ano", zh: "今年早些时候", es: "Anteriormente este año", de: "Früher in diesem Jahr", fr: "Plus tôt cette année", tr: "Bu yıl", tw: "今年較早", uk: "Раніше цього року", it: "All'inizio di quest'anno"),
        t!("Давно", "A long time ago", ar: "منذ زمن طويل", ja: "ずっと前", pt: "Há muito tempo", zh: "很久以前", es: "Hace mucho tiempo", de: "Vor langer Zeit", fr: "Il y a longtemps", tr: "Uzun zaman önce", tw: "很久以前", uk: "Давно", it: "Molto tempo fa"),
    ][i]
}

/// Takes "now" and the time zone offset once, so bucket() is plain arithmetic while a folder is sorted and painted.
pub(crate) fn bucket_refresh() {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};
    let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100) as i64) + 116_444_736_000_000_000;
    let (utc, mut local) = (FILETIME { dwLowDateTime: now as u32, dwHighDateTime: (now >> 32) as u32 }, FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 });
    let local_ticks = if unsafe { FileTimeToLocalFileTime(&utc, &mut local) } != 0 { (local.dwHighDateTime as i64) << 32 | local.dwLowDateTime as i64 } else { now };
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { FileTimeToSystemTime(&local, &mut st) };
    if st.wYear == 0 { unsafe { FileTimeToSystemTime(&utc, &mut st) }; }
    let (y, m, d) = (st.wYear as i64, st.wMonth as i64, st.wDay as i64);
    let today = local_ticks / DAY;
    // day 0 (1601-01-01) was a Monday; the locale decides which day starts the week
    let weekday = today.rem_euclid(7);
    let week_start = today - (weekday - first_day_of_week()).rem_euclid(7);
    let month_start = today - (d - 1).max(0);
    let (py, pm) = if m <= 1 { (y - 1, 12) } else { (y, m - 1) };
    BCTX.set(BucketCtx {
        today,
        off: local_ticks - now,
        week_start,
        last_week_start: week_start - 7,
        month_start,
        prev_month_start: ymd_day(py, pm, 1),
        year_start: ymd_day(y, 1, 1),
    });
}

/// Days from 1970-01-01 to y-m-d (Howard Hinnant's days_from_civil).
fn civil_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The same in FILETIME day numbers (since 1601-01-01).
fn ymd_day(y: i64, m: i64, d: i64) -> i64 { civil_days(y, m, d) + 134_774 }

/// First day of the week in the user's locale: 0 = Monday ... 6 = Sunday.
fn first_day_of_week() -> i64 {
    let mut buf = [0u16; 16];
    let n = unsafe { windows_sys::Win32::Globalization::GetLocaleInfoW(0x0400, 0x0000_100C, buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 { (buf[0] as i64 - '0' as i64).clamp(0, 6) } else { 0 }
}

/// Which heading a local day number falls under: Today, Yesterday, Earlier this week, Last week, Earlier this month,
/// Last month, Earlier this year, A long time ago.
pub(crate) fn bucket_of_day(day: i64, c: &BucketCtx) -> i32 {
    if day >= c.today { 0 }
    else if day >= c.today - 1 { 1 }
    else if day >= c.week_start { 2 }
    else if day >= c.last_week_start { 3 }
    else if day >= c.month_start { 4 }
    else if day >= c.prev_month_start { 5 }
    else if day >= c.year_start { 6 }
    else { 7 }
}

/// Index into BUCKETS of a FILETIME (UTC ticks).
pub(crate) fn bucket(time: u64) -> i32 {
    let c = BCTX.get();
    bucket_of_day((time as i64 + c.off) / DAY, &c)
}

/// Numbers the rows' groups by type; rows of one type must follow each other.
pub(crate) fn number_types(rows: &mut [Row]) {
    let (mut n, mut last) = (-1, String::new());
    for r in rows {
        let t = type_text(&r.name, r.dir);
        if n < 0 || t != last { n += 1; last = t; }
        r.grp = n;
    }
}

/// The headings of `rows` (sorted by `by`), by group number: the date buckets, or the texts of the Type column.
pub(crate) fn group_titles(rows: &[Row], by: Option<Group>) -> Vec<String> {
    match by {
        None => vec![],
        Some(Group::Date) => (0..8).map(|b| bucket_name(b).to_string()).collect(),
        Some(Group::Type) => {
            let mut titles = Vec::new();
            for r in rows { if r.grp.max(0) as usize >= titles.len() { titles.push(type_text(&r.name, r.dir)); } }
            titles
        }
    }
}

/// Puts the heading rows (`titles`) before the first row of each group and moves the rows of folded groups into `hidden`.
/// The rows must already be sorted by group (`sort_rows(.., by)`). Without titles nothing changes.
pub(crate) fn insert_headers(rows: &mut Vec<Row>, titles: &[String], collapsed: &std::collections::BTreeSet<String>) -> Vec<Vec<Row>> {
    let mut hidden: Vec<Vec<Row>> = titles.iter().map(|_| Vec::new()).collect();
    if titles.is_empty() { return hidden; }
    bucket_refresh();
    let mut out = Vec::with_capacity(rows.len() + titles.len());
    let mut last = None;
    for mut r in rows.drain(..) {
        let b = (if r.grp >= 0 { r.grp } else { bucket(r.shown_time()) } as usize).min(titles.len() - 1);
        r.grp = b as i32;
        if last != Some(b) {
            last = Some(b);
            out.push(Row { display_date: None, name: format!("?{}", titles[b]), dir: false, size: 0, time: 0, icon: -1, thumb: -1, hdr: true, grp: b as i32 });
        }
        if collapsed.contains(&titles[b]) { hidden[b].push(r); } else { out.push(r); }
    }
    *rows = out;
    hidden
}

/// Moves the rows of group `b` (not its heading) out of `rows` in one pass; both keep their order.
/// One `Vec::remove` per row shifted the rest of the list each time: quadratic when a big group is folded.
fn take_group(rows: &mut Vec<Row>, b: usize) -> Vec<Row> {
    rows.extract_if(.., |r| !r.hdr && r.grp as usize == b).collect()
}

#[test]
fn take_group_moves_only_the_group_rows_and_keeps_both_orders() {
    let row = |name: &str, hdr, grp| Row { display_date: None, name: name.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr, grp };
    let mut rows = vec![row("Today", true, 0), row("a", false, 0), row("Old", true, 7), row("b", false, 7), row("c", false, 0), row("d", false, 7), row("e", false, -1)];
    let moved = take_group(&mut rows, 7);
    let names = |v: &[Row]| v.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&moved), ["b", "d"]);
    assert_eq!(names(&rows), ["Today", "a", "Old", "c", "e"]);
    assert!(take_group(&mut rows, 3).is_empty());
    assert_eq!(rows.len(), 5);
}

/// Folds or unfolds the group of heading row `b` (details view): the rows move between the list and `hidden`.
pub(crate) fn toggle_collapse(h: HWND, b: usize) {
    if ST.with_borrow(|st| b >= st.groups.len() || b >= st.hidden.len()) { return; }
    let (list, n) = ST.with_borrow_mut(|st| {
        if st.collapsed.insert(st.groups[b].clone()) {
            st.hidden[b] = take_group(&mut st.rows, b);
        } else {
            st.collapsed.remove(&st.groups[b]);
            if let Some(pos) = st.rows.iter().position(|r| r.hdr && r.grp as usize == b) {
                let hidden = std::mem::take(&mut st.hidden[b]);
                st.rows.splice(pos + 1..pos + 1, hidden);
            }
        }
        (st.list, st.rows.len())
    });
    unsafe {
        let mut none: LVITEMW = std::mem::zeroed();
        none.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        put(list, LVM_SETITEMSTATE, usize::MAX, &none as *const _ as isize);
        put(list, LVM_SETITEMCOUNT, n, 2); // LVSICF_NOSCROLL
        InvalidateRect(list, ptr::null(), 0);
        ui::status_dirty(h);
        details::refresh();
    }
}

/// Folds or unfolds a group in the grouped icon list: the list view's own group is collapsed or expanded, and
/// `State.collapsed` follows so the other view and a reload agree with it.
pub(crate) fn toggle_icon_group(list: HWND, b: usize) {
    if ST.with_borrow(|st| b >= st.groups.len()) { return; }
    let folded = ST.with_borrow_mut(|st| {
        let fold = st.collapsed.insert(st.groups[b].clone());
        if !fold { st.collapsed.remove(&st.groups[b]); }
        fold
    });
    unsafe {
        let mut g: LVGROUP = std::mem::zeroed();
        g.cbSize = size_of::<LVGROUP>() as u32;
        g.mask = LVGF_STATE;
        g.iGroupId = b as i32 + 1;
        g.stateMask = LVGS_COLLAPSED;
        g.state = LVGS_COLLAPSIBLE | if folded { LVGS_COLLAPSED } else { 0 };
        put(list, LVM_SETGROUPINFO, b + 1, &g as *const _ as isize);
        let mut none: LVITEMW = std::mem::zeroed();
        none.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        put(list, LVM_SETITEMSTATE, usize::MAX, &none as *const _ as isize); // a heading click is not a file selection
        InvalidateRect(list, ptr::null(), 0);
        details::refresh();
    }
}

/// Sorts the rows for a column click, keeping folded groups folded and the rows of folded groups in the sort.
pub(crate) fn sort_and_regroup(st: &mut State, col: usize, asc: bool) -> usize {
    for v in st.hidden.iter_mut() { st.rows.append(v); }
    st.rows.retain(|r| !r.hdr);
    let by = group_by(&st.dir);
    sort_rows(&mut st.rows, col, asc, by);
    st.groups = group_titles(&st.rows, by);
    st.hidden = insert_headers(&mut st.rows, &st.groups, &st.collapsed);
    st.rows.iter_mut().filter(|r| r.thumb == -1).for_each(|r| r.thumb = -2); // asked for by its old number
    st.rows.len()
}
