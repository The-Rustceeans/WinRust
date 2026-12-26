use super::*;

#[derive(Clone, Copy, Default, PartialEq)]
struct Format {
    hour: u8,
    date: u8,
    seconds: bool,
    weekday: bool,
    inline: bool,
    date_first: bool,
    week: bool,
}

const FILE: &str = "bar-clock.txt";

thread_local! {
    static CURRENT: Cell<Format> = Cell::new(load());
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join(FILE))
}

fn load() -> Format {
    let raw = path().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    match raw.as_slice() {
        [1, hour @ (0 | 12 | 24), date @ 0..=3, flags @ 0..=31] => Format {
            hour: *hour, date: *date, seconds: flags & 1 != 0, weekday: flags & 2 != 0,
            inline: flags & 4 != 0, date_first: flags & 8 != 0, week: flags & 16 != 0,
        },
        _ => Format::default(),
    }
}

fn save(f: Format) {
    let flags = f.seconds as u8 | (f.weekday as u8) << 1 | (f.inline as u8) << 2 | (f.date_first as u8) << 3 | (f.week as u8) << 4;
    let path = path();
    if !path.is_some_and(|p| std::fs::write(p, [1, f.hour, f.date, flags]).is_ok()) {
        unsafe { MessageBoxW(WIN.get(), wide(t!("Не удалось сохранить", "Could not save", ar: "تعذّر الحفظ", tw: "無法儲存", zh: "无法保存", ja: "保存できません", ko: "저장 실패", de: "Speichern fehlgeschlagen", fr: "Échec de l’enregistrement", es: "Error al guardar", pt: "Falha ao salvar", cs: "Nelze uložit", tr: "Kaydedilemedi", uk: "Не вдалося зберегти", it: "Impossibile salvare")).as_ptr(), wide(label()).as_ptr(), MB_ICONERROR); }
        return;
    }
    CURRENT.set(f);
    unsafe { relook(false); second::invalidate(); }
}

pub(crate) fn reload() -> bool {
    let next = load();
    CURRENT.replace(next) != next
}

pub(super) fn reset() {
    if CURRENT.get() != Format::default() { save(Format::default()); }
}

fn localized(t: &SYSTEMTIME, pattern: &str, date: bool) -> String {
    let mut buf = [0u16; 80];
    let pattern = wide(pattern);
    let n = unsafe {
        let format = if date { GetDateFormatW } else { GetTimeFormatW };
        format(0x0400, 0, t, pattern.as_ptr(), buf.as_mut_ptr(), buf.len() as i32)
    };
    String::from_utf16_lossy(&buf[..n.saturating_sub(1).max(0) as usize])
}

/// "W52", short enough for the bar, as the user's language writes it.
pub(crate) fn week_label(n: i32) -> String {
    tf!("нед. {n}", "W{n}", ar: "W{n}", tw: "第{n}週", zh: "第{n}周", ja: "第{n}週", ko: "{n}주차", de: "KW {n}", fr: "S{n}", es: "sem. {n}", pt: "sem. {n}", cs: "{n}. týden", tr: "{n}. hafta", uk: "тиж. {n}", it: "S{n}")
}

fn week_of(t: &SYSTEMTIME) -> i32 {
    crate::week::number(t.wYear.into(), t.wMonth.into(), t.wDay.into(), week_rule())
}

/// The week number of the day the clock shows, when the clock is set to show it.
pub(crate) fn week(t: &SYSTEMTIME) -> Option<i32> {
    CURRENT.get().week.then(|| week_of(t))
}

pub(crate) fn shows_week() -> bool { CURRENT.get().week }

impl Format {
    fn render(self, t: &SYSTEMTIME, (mut time, mut date): (String, String)) -> (String, String) {
        let (y, m, d) = (t.wYear, t.wMonth, t.wDay);
        if self.hour == 12 {
            time = localized(t, if self.seconds { "hh:mm:ss tt" } else { "hh:mm tt" }, false);
        } else if self.hour == 24 {
            time = format!("{:02}:{:02}", t.wHour, t.wMinute);
            if self.seconds { time.push_str(&format!(":{:02}", t.wSecond)); }
        }
        date = match self.date {
            1 => format!("{y:04}-{m:02}-{d:02}"),
            2 => format!("{d:02}/{m:02}/{y:04}"),
            3 => format!("{}/{m:02}/{d:02}", if y > 1911 { y - 1911 } else { y }),
            _ => date,
        };
        if self.weekday { date.push_str(&format!(" {}", localized(t, "ddd", true))); }
        if self.week { date.push_str(&format!(" {}", week_label(week_of(t)))); }
        if self.date_first { std::mem::swap(&mut time, &mut date); }
        if self.inline { return (format!("{time}  {date}"), String::new()); }
        (time, date)
    }
}

pub(crate) fn render(t: &SYSTEMTIME, original: (String, String), side: bool) -> (String, String) {
    let f = CURRENT.get();
    Format { week: f.week && !side, inline: f.inline && !(side && !crate::side_titles()), ..f }.render(t, original)
}

pub(crate) fn custom() -> bool { CURRENT.get() != Format::default() }

pub(crate) fn custom_time() -> bool { CURRENT.get().hour != 0 }

pub(crate) fn hour_mode() -> u8 { CURRENT.get().hour }

pub(crate) fn toggle_seconds() {
    let f = CURRENT.get();
    save(Format { seconds: !f.seconds, ..f });
}

pub(crate) fn seconds() -> bool {
    if custom_time() { CURRENT.get().seconds } else { SHOW_SECONDS.get() }
}

pub(super) fn label() -> &'static str {
    t!("Часы", "Clock", ar: "الساعة", tw: "時鐘", zh: "时钟", ja: "時計", ko: "시계", de: "Uhr", fr: "Horloge", es: "Reloj", pt: "Relógio", cs: "Hodiny", tr: "Saat", uk: "Годинник", it: "Orologio")
}

pub(super) fn rows() -> Vec<Row> {
    let f = CURRENT.get();
    let system = t!("Системный", "System default", ar: "افتراضي النظام", tw: "系統預設", zh: "系统默认", ja: "システム既定", ko: "시스템 기본값", de: "Systemstandard", fr: "Système", es: "Predeterminado", pt: "Padrão", cs: "Výchozí", tr: "Sistem", uk: "Системний", it: "Predefinito di sistema");
    let (a, b) = unsafe { clock_texts() };
    let hidden = crate::opt(Opt::NoClock) != 0;
    let preview = if hidden { t!("Часы скрыты на панели", "Clock hidden on the taskbar", ar: "الساعة مخفية على شريط المهام", zh: "任务栏上的时钟已隐藏", tw: "工作列上的時鐘已隱藏", es: "Reloj oculto en la barra", ja: "タスクバーの時計は非表示です", pt: "Relógio oculto na barra", uk: "Годинник приховано на панелі", fr: "Horloge masquée sur la barre des tâches", de: "Uhr in der Taskleiste ausgeblendet", tr: "Saat görev çubuğunda gizli", it: "Orologio nascosto sulla barra").into() } else if b.is_empty() { a } else { format!("{a}\n{b}") };
    let mut rows = vec![
        head(t!("Пример", "Preview", ar: "معاينة", tw: "預覽", zh: "预览", ja: "プレビュー", ko: "미리 보기", de: "Vorschau", fr: "Aperçu", es: "Vista previa", pt: "Prévia", cs: "Náhled", tr: "Önizleme", uk: "Перегляд", it: "Anteprima")),
        Row::new(preview, Kind::Note, |_| {}),
        toggle(t!("Показывать часы на панели", "Show clock on the taskbar", ar: "إظهار الساعة على شريط المهام", zh: "在任务栏显示时钟", tw: "在工作列顯示時鐘", es: "Mostrar el reloj en la barra", ja: "タスクバーに時計を表示", pt: "Mostrar relógio na barra", uk: "Показувати годинник на панелі", fr: "Afficher l’horloge sur la barre des tâches", de: "Uhr in der Taskleiste anzeigen", tr: "Saati görev çubuğunda göster", it: "Mostra l'orologio sulla barra"), !hidden, || {
            flip(Opt::NoClock);
            unsafe { relook(true); }
        }),
        choice(t!("Время", "Time", ar: "الوقت", tw: "時間", zh: "时间", ja: "時刻", ko: "시간", de: "Zeit", fr: "Heure", es: "Hora", pt: "Hora", cs: "Čas", tr: "Zaman", uk: "Час", it: "Ora"), &[(0, system.into()), (12, "12 h".into()), (24, "24 h".into())], f.hour,
            move |hour| save(Format { hour, ..f })),
        choice(t!("Дата", "Date", ar: "التاريخ", tw: "日期", zh: "日期", ja: "日付", ko: "날짜", de: "Datum", fr: "Date", es: "Fecha", pt: "Data", cs: "Datum", tr: "Tarih", uk: "Дата", it: "Data"), &[(0, system.into()), (1, "Y-M-D".into()), (2, "D/M/Y".into()), (3, t!("ROC (Миньго)", "ROC (Minguo)", ar: "ROC (Minguo)", tw: "民國", zh: "民国", ja: "民国", ko: "ROC", de: "ROC", fr: "ROC", es: "ROC (Minguo)", pt: "ROC (Minguo)", cs: "ROC", tr: "ROC", uk: "ROC (Міньґо)", it: "ROC (Minguo)").into())], f.date,
            move |date| save(Format { date, ..f })),
    ];
    if f.hour != 0 {
        rows.push(toggle(t!("Секунды", "Seconds", ar: "الثواني", tw: "顯示秒數", zh: "显示秒数", ja: "秒を表示", ko: "초 표시", de: "Sekunden", fr: "Secondes", es: "Segundos", pt: "Segundos", cs: "Sekundy", tr: "Saniye", uk: "Секунди", it: "Secondi"), f.seconds, move || save(Format { seconds: !f.seconds, ..f })));
    }
    rows.extend([
        toggle(t!("День недели", "Weekday", ar: "يوم الأسبوع", tw: "顯示星期", zh: "显示星期", ja: "曜日", ko: "요일", de: "Wochentag", fr: "Jour de la semaine", es: "Día de la semana", pt: "Dia da semana", cs: "Den v týdnu", tr: "Haftanın günü", uk: "День тижня", it: "Giorno della settimana"), f.weekday, move || save(Format { weekday: !f.weekday, ..f })),
        toggle(t!("Номер недели", "Week number", ar: "رقم الأسبوع", tw: "顯示週數", zh: "显示周数", ja: "週番号", ko: "주 번호", de: "Kalenderwoche", fr: "Numéro de semaine", es: "Número de semana", pt: "Número da semana", cs: "Číslo týdne", tr: "Hafta numarası", uk: "Номер тижня", it: "Numero della settimana"), f.week, move || save(Format { week: !f.week, ..f })),
        toggle(t!("Сначала дата", "Date first", ar: "التاريخ أولًا", tw: "日期在前", zh: "日期在前", ja: "日付を先に表示", ko: "날짜 먼저", de: "Datum zuerst", fr: "Date en premier", es: "Fecha primero", pt: "Data primeiro", cs: "Nejdříve datum", tr: "Önce tarih", uk: "Спочатку дата", it: "Prima la data"), f.date_first, move || save(Format { date_first: !f.date_first, ..f })),
        toggle(t!("В одну строку", "Single line", ar: "سطر واحد", tw: "合併成一行", zh: "合并为一行", ja: "1 行で表示", ko: "한 줄", de: "Eine Zeile", fr: "Une ligne", es: "Una línea", pt: "Uma linha", cs: "Jeden řádek", tr: "Tek satır", uk: "Один рядок", it: "Riga singola"), f.inline, move || save(Format { inline: !f.inline, ..f })),
        head(t!("Календарь", "Calendar", ja: "カレンダー", pt: "Calendário", zh: "日历", cs: "Kalendář", es: "Calendario", de: "Kalender", fr: "Calendrier", tr: "Takvim", tw: "行事曆", ko: "달력", uk: "Календар", it: "Calendario")),
        toggle(t!("Крупные часы с секундами в календаре", "Live clock with seconds in calendar", ja: "カレンダーに秒付きデジタル時計を表示", pt: "Relógio ao vivo com segundos no calendário", zh: "在日历顶部显示带秒的实时时钟", cs: "Živé hodiny se sekundami v kalendáři", es: "Reloj en vivo con segundos en el calendario", de: "Große Live-Uhr mit Sekunden im Kalender", fr: "Horloge en direct avec secondes dans le calendrier", tr: "Takvimde saniyeli canlı saat", tw: "在行事曆頂部顯示含秒數的即時時鐘", ko: "달력에 초가 포함된 실시간 시계 표시", uk: "Великий живий годинник із секундами в календарі", it: "Orologio in tempo reale con i secondi nel calendario"), crate::opt(Opt::CalClock) != 0, || flip(Opt::CalClock)),
        toggle(t!("Скрыть напоминания в календаре", "Hide reminders in calendar", ja: "カレンダーのリマインダーを非表示", pt: "Ocultar lembretes no calendário", zh: "隐藏日历中的提醒", cs: "Skrýt připomenutí v kalendáři", es: "Ocultar recordatorios en el calendario", de: "Erinnerungen im Kalender ausblenden", fr: "Masquer les rappels dans le calendrier", tr: "Takvimde anımsatıcıları gizle", tw: "隱藏行事曆中的提醒", ko: "달력에서 알림(리마인더) 숨기기", uk: "Приховати нагадування в календарі", it: "Nascondi i promemoria nel calendario"), crate::opt(Opt::CalNoReminders) != 0, || flip(Opt::CalNoReminders)),
        toggle(t!("Скрыть уведомления в календаре", "Hide notifications in calendar", ja: "カレンダーの通知を非表示", pt: "Ocultar notificações no calendário", zh: "隐藏日历中的通知", cs: "Skrýt oznámení v kalendáři", es: "Ocultar notificaciones en el calendario", de: "Benachrichtigungen im Kalender ausblenden", fr: "Masquer les notifications dans le calendrier", tr: "Takvimde bildirimleri gizle", tw: "隱藏行事曆中的通知", ko: "달력에서 알림 센터 숨기기", uk: "Приховати сповіщення в календарі", it: "Nascondi le notifiche nel calendario"), crate::opt(Opt::CalNoNotifs) != 0, || flip(Opt::CalNoNotifs)),
    ]);
    rows
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midnight_leap_day_and_era() {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        t.wYear = 2024;
        t.wMonth = 2;
        t.wDay = 29;
        let f = Format { hour: 12, date: 3, seconds: true, ..Format::default() };
        let (time, date) = f.render(&t, ("old".into(), "old".into()));
        assert!(time.contains("12:00:00"));
        assert_eq!(date, "113/02/29");
        t.wYear = 1911;
        assert_eq!(f.render(&t, Default::default()).1, "1911/02/29");
    }
    #[test]
    fn default_and_compact() {
        let t = unsafe { std::mem::zeroed() };
        let old = ("08:12".into(), "date".into());
        assert_eq!(Format::default().render(&t, old.clone()), old);
        let f = Format { inline: true, ..Format::default() };
        assert_eq!(f.render(&t, old), ("08:12  date".into(), String::new()));
    }
    #[test]
    fn week_follows_the_date() {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        (t.wYear, t.wMonth, t.wDay) = (2026, 6, 17); // mid-year: any region's rule gives 24 or 25
        let old = ("08:12".to_string(), "date".to_string());
        let week = week_label(week_of(&t));
        assert!(week == "нед. 24" || week == "нед. 25", "{week}");
        let f = Format { week: true, ..Format::default() };
        assert_eq!(f.render(&t, old.clone()), ("08:12".into(), format!("date {week}")));
        let f = Format { inline: true, date_first: true, ..f };
        assert_eq!(f.render(&t, old), (format!("date {week}  08:12"), String::new()));
    }
}
