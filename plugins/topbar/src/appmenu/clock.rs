//! Clock right-click menu and shared string/plural helpers for `appmenu`.

use super::*;

pub(crate) fn wstr_of(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

/// "1 окно", "3 окна", "5 окон"; "1 window", "2 windows"; "3 个窗口" (no plural in Chinese).
pub(crate) fn windows_ru(n: usize) -> String {
    use i18n::Lang;
    let w = match lang!() {
        Lang::En | Lang::Cs => if n == 1 { "window" } else { "windows" },
        Lang::Pt => if n == 1 { "janela" } else { "janelas" },
        Lang::Ja => "ウィンドウ",
        Lang::Zh => "个窗口",
        Lang::ZhTw => "個視窗",
        Lang::Tr => "pencere",
        Lang::Ko => "개 창",
        Lang::Fr => if n == 1 { "fenêtre" } else { "fenêtres" },
        Lang::De => "Fenster",
        Lang::Es => if n == 1 { "ventana" } else { "ventanas" },
        Lang::Ru => match (n % 10, n % 100) {
            (1, x) if x != 11 => "окно",
            (2..=4, x) if !(12..=14).contains(&x) => "окна",
            _ => "окон",
        },
        Lang::Uk => match (n % 10, n % 100) {
            (1, x) if x != 11 => "вікно",
            (2..=4, x) if !(12..=14).contains(&x) => "вікна",
            _ => "вікон",
        },
        Lang::Pl => match (n, n % 10, n % 100) {
            (1, _, _) => "okno",
            (_, 2..=4, x) if !(12..=14).contains(&x) => "okna",
            _ => "okien",
        },
        Lang::Ar => match (n, n % 100) {
            (1, _) => "نافذة",
            (2, _) => "نافذتان",
            (_, 3..=10) => "نوافذ",
            (_, 11..=99) => "نافذةً",
            _ => "نافذة",
        },
    };
    format!("{n} {w}")
}

/// Right-click menu of the clock: the date and time and the notification settings (#126), opening at screen x `cx`.
pub(crate) unsafe fn clock_menu(cx: i32) {
    let mut items = vec![
        fly::MItem::new(t!("Настройка даты и времени", "Adjust date and time", ar: "ضبط التاريخ والوقت", ja: "日付と時刻を調整する", pt: "Ajustar data e hora", es: "Ajustar fecha y hora", de: "Datum und Uhrzeit anpassen", fr: "Régler la date et l’heure", tr: "Tarih ve saati ayarla", tw: "調整日期和時間", zh: "调整日期和时间", uk: "Налаштування дати й часу", pl: "Dostosuj datę i godzinę")),
        fly::MItem::new(t!("Параметры уведомлений", "Notification settings", ar: "إعدادات الإشعارات", ja: "通知の設定", pt: "Configurações de notificação", es: "Configuración de notificaciones", de: "Benachrichtigungseinstellungen", fr: "Paramètres des notifications", tr: "Bildirim ayarları", tw: "通知設定", zh: "通知设置", uk: "Параметри сповіщень", pl: "Ustawienia powiadomień")),
    ];
    if !mac() {
        items.push(fly::MItem::new(t!("Показывать секунды", "Show seconds", ar: "إظهار الثواني", ja: "秒を表示", pt: "Mostrar segundos", zh: "显示秒数", es: "Mostrar segundos", de: "Sekunden anzeigen", fr: "Afficher les secondes", tr: "Saniyeleri göster", tw: "顯示秒數", ko: "초 표시", uk: "Показувати секунди", pl: "Pokaż sekundy")).on(settings::clock_format::seconds()));
    }
    fly::menu(cx, None, items, |i| {
        if i == 0 {
            // the classic applet opens at once with or without Explorer; the Settings page needs Explorer started first
            let _ = Command::new("control.exe").arg("timedate.cpl").creation_flags(NO_WINDOW).spawn();
        } else if i == 2 {
            toggle_seconds();
        } else {
            open(&wide("ms-settings:notifications"));
        }
    });
}
