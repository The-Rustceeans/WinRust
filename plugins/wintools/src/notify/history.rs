use crate::gui::*;
use std::path::PathBuf;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::{FileTimeToSystemTime, SystemTimeToFileTime},
    UI::Shell::ShellExecuteW,
};
use winrust_common::t;

pub(super) fn history() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\notifications.tsv"))
}

/// (body, what the Open button opens).
pub fn split_open(args: &[String]) -> (String, Option<String>) {
    match args.iter().position(|a| a == "--open") {
        Some(i) => (args[..i].join(" "), args.get(i + 1).cloned()),
        None => (args.join(" "), None),
    }
}

/// One history line; tabs and newlines in the texts become spaces.
pub fn line(time: &str, title: &str, text: &str, open: Option<&str>) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    format!("{}\t{}\t{}\t{}\n", clean(time), clean(title), clean(text), clean(open.unwrap_or("")))
}

pub(super) fn local() -> SYSTEMTIME {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    t
}

pub(super) fn stamp(t: &SYSTEMTIME) -> String {
    format!("{}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

pub(super) fn now() -> String {
    stamp(&local())
}

pub(super) fn yesterday() -> String {
    let (mut ft, mut st): (FILETIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    unsafe {
        SystemTimeToFileTime(&local(), &mut ft);
        let day = ((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64) - 864_000_000_000;
        ft = FILETIME { dwLowDateTime: day as u32, dwHighDateTime: (day >> 32) as u32 };
        FileTimeToSystemTime(&ft, &mut st);
    }
    stamp(&st)[..10].to_string()
}

pub(super) fn open_target(h: HWND, target: &str) {
    unsafe { ShellExecuteW(h, w("open").as_ptr(), w(target).as_ptr(), null(), null(), SW_SHOW) };
}

// ---------------------------------------------------------------- the card in the corner


#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Day(String),
    Note { time: String, title: String, text: String, open: String },
}

/// "2026-12-14" -> Today / Yesterday / 14.12.2026.
pub fn date_label(date: &str, today: &str, yesterday: &str) -> String {
    if date == today {
        return t!("Сегодня", "Today", ar: "اليوم", tw: "今天", uk: "Сьогодні", es: "Hoy", fr: "Aujourd’hui", de: "Heute", tr: "Bugün", pl: "Dzisiaj").into();
    }
    if date == yesterday {
        return t!("Вчера", "Yesterday", ar: "أمس", tw: "昨天", uk: "Учора", es: "Ayer", fr: "Hier", de: "Gestern", tr: "Dün", pl: "Wczoraj").into();
    }
    let mut f = date.split('-');
    match (f.next(), f.next(), f.next()) {
        (Some(y), Some(m), Some(d)) => format!("{d}.{m}.{y}"),
        _ => date.into(),
    }
}

/// The newest 300 lines of the history, a day heading before each day.
pub fn entries(all: &str, today: &str, yesterday: &str) -> Vec<Entry> {
    let mut out = vec![];
    let mut day = None;
    for l in all.lines().rev().filter(|l| !l.trim().is_empty()).take(300) {
        let mut f = l.splitn(4, '\t');
        let time = f.next().unwrap_or("");
        let date = time.get(..10).unwrap_or("");
        if day != Some(date) {
            day = Some(date);
            out.push(Entry::Day(date_label(date, today, yesterday)));
        }
        let (title, text, open) = (f.next().unwrap_or(""), f.next().unwrap_or(""), f.next().unwrap_or(""));
        out.push(Entry::Note { time: time.get(11..).unwrap_or(time).into(), title: title.into(), text: text.into(), open: open.into() });
    }
    out
}

