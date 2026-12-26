//! `notify <title> <text> [--open <file or link>]` shows a card in the screen corner and records it; `notify` alone
//! opens the notification centre. "Do not disturb" there keeps the record and shows nothing.
//! Only its own notifications: reading other apps' toasts needs a Store package identity.
mod centre;
mod history;
mod toast;

use centre::centre_proc;
use crate::gui::*;
use history::{history, line, now, split_open};
use std::io::Write;
use toast::toast;
use winrust_common::{quiet, t};

pub fn run(args: &[String]) {
    let Some(title) = args.first() else {
        let h = window("wintools-notify", t!("Уведомления", "Notifications", ar: "الإشعارات", tw: "通知", uk: "Сповіщення", es: "Notificaciones", fr: "Notifications", de: "Benachrichtigungen", tr: "Bildirimler", pl: "Powiadomienia"), 520, 660, centre_proc, MAIN, 0);
        return crate::gui::run(h, &[]);
    };
    let (body, open) = split_open(&args[1..]);
    if let Some(p) = history() {
        let _ = p.parent().map(std::fs::create_dir_all);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = f.write_all(line(&now(), title, &body, open.as_deref()).as_bytes());
        }
    }
    if !quiet::on() {
        toast(title, &body, open);
    }
}

#[cfg(test)]
mod tests {
    use super::history::{Entry, entries, line, split_open};

    #[test]
    fn a_history_line_stays_one_line() {
        assert_eq!(line("t", "a\tb", "c\r\nd", None), "t\ta b\tc  d\t\n");
        let args = |a: &[&str]| split_open(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(args(&["a", "b", "--open", "c:/x"]), ("a b".into(), Some("c:/x".into())));
        assert_eq!(args(&["a", "--open"]), ("a".into(), None));
    }

    #[test]
    fn groups_by_day_newest_first() {
        let all = "2026-12-12 10:00\tOld\tx\n2026-12-13 09:00\tY\ty\tC:\\a\n2026-12-14 08:00\tNew\tz\t\n";
        let e = entries(all, "2026-12-14", "2026-12-13");
        let note = |t: &str, ti: &str, x: &str, o: &str| Entry::Note { time: t.into(), title: ti.into(), text: x.into(), open: o.into() };
        assert_eq!(e, [
            Entry::Day("Сегодня".into()), note("08:00", "New", "z", ""),
            Entry::Day("Вчера".into()), note("09:00", "Y", "y", "C:\\a"),
            Entry::Day("12.12.2026".into()), note("10:00", "Old", "x", ""),
        ]);
    }
}
