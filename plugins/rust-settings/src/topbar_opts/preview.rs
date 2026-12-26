//! Live miniature previews and dynamic row hints for the Topbar settings sub-pages.

use super::{ClockFormat, appdata_dir, clock_format, island_rest, read_opt};
use crate::*;
use winrust_common::style as st;

pub(super) fn has_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut sps: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut sps) != 0 && sps.BatteryFlag != 128 && sps.BatteryFlag != 255 }
}

pub(super) fn parse_upload_host(text: &str) -> Option<String> {
    for line in text.lines() {
        let s = line.trim();
        if s.starts_with('#') { continue; }
        let Some((k, v)) = s.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case("url") {
            let url = v.trim();
            if url.is_empty() { return None; }
            return url.split("://").nth(1).and_then(|r| r.split('/').next()).filter(|h| !h.is_empty()).map(Into::into);
        }
    }
    None
}

pub(super) fn upload_hint() -> String {
    let host = appdata_dir().and_then(|d| std::fs::read_to_string(d.join("topbar-shot.txt")).ok()).and_then(|s| parse_upload_host(&s));
    match host {
        Some(h) => tf!("Загружать на: {}", "Uploads to: {}", ar: "يُحمّل إلى: {}", zh: "上传至：{}", tw: "上傳至：{}", es: "Subir a: {}", ja: "アップロード先: {}", pt: "Enviar para: {}", uk: "Завантажувати на: {}", fr: "Envoi vers : {}", de: "Hochladen nach: {}", tr: "Yükleme adresi: {}", h),
        None => t!("URL загрузки ещё не задан (topbar-shot.txt)", "No upload URL set yet (topbar-shot.txt)", ar: "لم يُعيّن عنوان URL للتحميل بعد (topbar-shot.txt)", zh: "尚未设置上传 URL（topbar-shot.txt）", tw: "尚未設定上傳網址（topbar-shot.txt）", es: "Sin URL de subida aún (topbar-shot.txt)", ja: "アップロード URL 未設定 (topbar-shot.txt)", pt: "Sem URL de envio ainda (topbar-shot.txt)", uk: "URL завантаження ще не задано (topbar-shot.txt)", fr: "Aucune adresse d’envoi définie (topbar-shot.txt)", de: "Noch keine Upload-URL festgelegt (topbar-shot.txt)", tr: "Henüz yükleme adresi yok (topbar-shot.txt)").into(),
    }
}

fn day_of_week(y: i32, m: i32, d: i32) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + T[(m - 1).clamp(0, 11) as usize] + d).rem_euclid(7)) as usize
}

fn day_of_year(y: i32, m: i32, d: i32) -> i32 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let md = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    md[..(m - 1).clamp(0, 11) as usize].iter().sum::<i32>() + d
}

fn iso_week(y: i32, m: i32, d: i32) -> i32 {
    let dow = (day_of_week(y, m, d) as i32 + 6) % 7 + 1;
    let doy = day_of_year(y, m, d);
    ((doy - dow + 10) / 7).clamp(1, 53)
}

fn weekday_short(dow: usize) -> &'static str {
    [
        t!("Вс", "Sun", ar: "الأحد", zh: "周日", tw: "週日", es: "Dom", ja: "日", pt: "Dom", uk: "Нд", fr: "dim.", de: "So", tr: "Paz"),
        t!("Пн", "Mon", ar: "الاثنين", zh: "周一", tw: "週一", es: "Lun", ja: "月", pt: "Seg", uk: "Пн", fr: "lun.", de: "Mo", tr: "Pzt"),
        t!("Вт", "Tue", ar: "الثلاثاء", zh: "周二", tw: "週二", es: "Mar", ja: "火", pt: "Ter", uk: "Вт", fr: "mar.", de: "Di", tr: "Sal"),
        t!("Ср", "Wed", ar: "الأربعاء", zh: "周三", tw: "週三", es: "Mié", ja: "水", pt: "Qua", uk: "Ср", fr: "mer.", de: "Mi", tr: "Çar"),
        t!("Чт", "Thu", ar: "الخميس", zh: "周四", tw: "週四", es: "Jue", ja: "木", pt: "Qui", uk: "Чт", fr: "jeu.", de: "Do", tr: "Per"),
        t!("Пт", "Fri", ar: "الجمعة", zh: "周五", tw: "週五", es: "Vie", ja: "金", pt: "Sex", uk: "Пт", fr: "ven.", de: "Fr", tr: "Cum"),
        t!("Сб", "Sat", ar: "السبت", zh: "周六", tw: "週六", es: "Sáb", ja: "土", pt: "Sáb", uk: "Сб", fr: "sam.", de: "Sa", tr: "Cmt"),
    ][dow % 7]
}

pub(super) fn format_clock(f: ClockFormat, y: u16, m: u16, d: u16, h: u16, min: u16, sec: u16, sys: (&str, &str)) -> (String, String) {
    let mut time = match f.hour {
        12 => {
            let (h12, ap) = match h { 0 => (12, "AM"), 1..=11 => (h, "AM"), 12 => (12, "PM"), _ => (h - 12, "PM") };
            if f.seconds { format!("{h12:02}:{min:02}:{sec:02} {ap}") } else { format!("{h12:02}:{min:02} {ap}") }
        }
        24 => if f.seconds { format!("{h:02}:{min:02}:{sec:02}") } else { format!("{h:02}:{min:02}") },
        _ => sys.0.to_string(),
    };
    let mut date = match f.date {
        1 => format!("{y:04}-{m:02}-{d:02}"),
        2 => format!("{d:02}/{m:02}/{y:04}"),
        3 => format!("{}/{m:02}/{d:02}", if y > 1911 { y - 1911 } else { y }),
        _ => sys.1.to_string(),
    };
    if f.weekday {
        date.push(' ');
        date.push_str(weekday_short(day_of_week(y.into(), m.into(), d.into())));
    }
    if f.week {
        let w = iso_week(y.into(), m.into(), d.into());
        date.push(' ');
        date.push_str(&tf!("нед. {}", "W{}", ar: "W{}", zh: "第{}周", tw: "第{}週", es: "sem. {}", ja: "第{}週", pt: "sem. {}", uk: "тиж. {}", fr: "S{}", de: "KW{}", tr: "H{}", w));
    }
    if f.date_first { std::mem::swap(&mut time, &mut date); }
    if f.inline { (format!("{time}  {date}"), String::new()) } else { (time, date) }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTimeFormatW(locale: u32, flags: u32, t: *const windows_sys::Win32::Foundation::SYSTEMTIME, fmt: *const u16, out: *mut u16, len: i32) -> i32;
    fn GetDateFormatW(locale: u32, flags: u32, d: *const windows_sys::Win32::Foundation::SYSTEMTIME, fmt: *const u16, out: *mut u16, len: i32) -> i32;
}

fn sys_24h() -> bool {
    let Some(pd) = std::env::var_os("ProgramData") else { return false };
    let rd = |n| std::fs::read_to_string(std::path::Path::new(&pd).join("WinRust").join(n)).unwrap_or_default();
    match rd("clock-24h.txt").trim().to_ascii_lowercase().as_str() {
        "0" | "false" | "no" | "off" => false,
        "" => rd("clock-offset.txt").trim().trim_start_matches("UTC").trim_start_matches("GMT").trim().parse::<i32>().is_ok_and(|n| (-12..=14).contains(&n)),
        _ => true,
    }
}

fn local_clock(secs: bool) -> (windows_sys::Win32::Foundation::SYSTEMTIME, String, String) {
    let mut s: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut s) };
    let (mut tb, mut db) = ([0u16; 40], [0u16; 40]);
    let ts = if sys_24h() {
        if secs { format!("{:02}:{:02}:{:02}", s.wHour, s.wMinute, s.wSecond) } else { format!("{:02}:{:02}", s.wHour, s.wMinute) }
    } else {
        let n = unsafe { GetTimeFormatW(0x0400, if secs { 0 } else { 2 }, &s, std::ptr::null(), tb.as_mut_ptr(), 40) };
        if n > 1 { String::from_utf16_lossy(&tb[..(n as usize - 1).min(40)]) } else { format!("{:02}:{:02}", s.wHour, s.wMinute) }
    };
    let dn = unsafe { GetDateFormatW(0x0400, 1, &s, std::ptr::null(), db.as_mut_ptr(), 40) };
    let ds = if dn > 1 { String::from_utf16_lossy(&db[..(dn as usize - 1).min(40)]) } else { format!("{:02}/{:02}/{:04}", s.wMonth, s.wDay, s.wYear) };
    (s, ts, ds)
}

fn frame_tag() -> &'static str {
    t!("Предпросмотр", "Live preview", ar: "معاينة حية", zh: "实时预览", tw: "即時預覽", es: "Vista previa", ja: "プレビュー", pt: "Prévia ao vivo", uk: "Попередній перегляд", fr: "Aperçu en direct", de: "Live-Vorschau", tr: "Canlı önizleme")
}

pub(crate) unsafe fn paint(dc: HDC, ink: &mut Ink, r: RECT, kind: u8, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let box_r = RECT { left: r.left + p(16), top: r.top + p(12), right: r.right - p(16), bottom: r.bottom - p(12) };
    let bg = if t.light { mix(t.bg, rgb(255, 255, 255), 0.35) } else { mix(t.bg, rgb(0, 0, 0), 0.25) };
    unsafe {
        glass::with_canvas(dc, |g| {
            glass::fill_rounded_on(g, box_r, bg, 0.85, rd(18));
        });
        ink.body(11.5, frame_tag(), RECT { left: box_r.left + p(14), top: box_r.top + p(6), right: box_r.left + p(140), bottom: box_r.top + p(24) }, t.dim, DT_LEFT);
        match kind {
            0 => paint_clock(dc, ink, box_r, t, &p, &rd),
            1 => paint_island(dc, ink, box_r, t, &p, &rd),
            2 => paint_bar(dc, ink, box_r, t, &p, &rd),
            _ => super::preview_buttons::paint_buttons(dc, ink, box_r, t, &p, &rd),
        }
    }
}

unsafe fn paint_clock(dc: HDC, ink: &mut Ink, b: RECT, t: &Theme, p: &dyn Fn(i32) -> i32, rd: &dyn Fn(i32) -> i32) {
    let hidden = read_opt("topbar-no-clock.txt") != 0;
    let f = clock_format();
    let show_sec = if f.hour == 0 { winrust_common::reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSecondsInSystemClock") == Some(1) } else { f.seconds };
    let (now, sys_t, sys_d) = local_clock(show_sec);
    let (top_s, bot_s) = format_clock(f, now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, (&sys_t, &sys_d));
    let pw = if hidden { p(190) } else if f.inline { p(290) } else { p(190) }.min((b.right - b.left) - p(40));
    let cx = (b.left + b.right) / 2;
    let cy = (b.top + b.bottom) / 2 + p(4);
    let pill = RECT { left: cx - pw / 2, top: cy - p(24), right: cx + pw / 2, bottom: cy + p(24) };
    unsafe {
        glass::with_canvas(dc, |g| {
            glass::fill_rounded_on(g, pill, t.card, if hidden { 0.45 } else { 0.92 }, rd(18));
            glass::fill_rounded_on(g, RECT { bottom: pill.top + 1, ..pill }, t.fg, 0.08, 0);
        });
        if hidden {
            ink.body(12.5, t!("Скрыто на панели", "Hidden on taskbar", ar: "مخفي في شريط المهام", zh: "在任务栏上隐藏", tw: "於工作列上隱藏", es: "Oculto en la barra", ja: "タスクバーで非表示", pt: "Oculto na barra", uk: "Приховано на панелі", fr: "Masquée sur la barre", de: "In der Leiste ausgeblendet", tr: "Çubukta gizli"), pill, t.dim, DT_CENTER);
        } else if bot_s.is_empty() {
            ink.bold(15.0, &top_s, pill, t.fg, DT_CENTER);
        } else {
            ink.bold(15.0, &top_s, RECT { top: pill.top + p(4), bottom: pill.top + p(26), ..pill }, t.fg, DT_CENTER);
            ink.body(12.0, &bot_s, RECT { top: pill.top + p(24), bottom: pill.bottom - p(4), ..pill }, t.dim, DT_CENTER);
        }
    }
}

unsafe fn paint_island(dc: HDC, ink: &mut Ink, b: RECT, t: &Theme, p: &dyn Fn(i32) -> i32, rd: &dyn Fn(i32) -> i32) {
    let on = read_opt("topbar-island.txt") != 0;
    let notch = read_opt("topbar-island-notch.txt") != 0;
    let rest = island_rest();
    let f = clock_format();
    let (now, sys_t, _) = local_clock(false);
    let island_time = match f.hour {
        12 => format_clock(ClockFormat { hour: 12, seconds: false, date_first: false, inline: false, ..f }, now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, ("", "")).0,
        24 => format!("{:02}:{:02}", now.wHour, now.wMinute),
        _ => sys_t,
    };
    let cx = (b.left + b.right) / 2;
    let scr = RECT { left: b.left + p(28), top: b.top + p(26), right: b.right - p(28), bottom: b.bottom - p(10) };
    let (notch_t, on_t, w_t) = fx::FX.with_borrow_mut(|f| (
        f.preview(1, notch as u8 as f32, 16.0),
        f.preview(0, on as u8 as f32, 16.0),
        f.preview(7, if rest == 2 && on { 120.0 } else { 96.0 }, 16.0),
    ));
    let pw = p(w_t.round() as i32);
    let ph = p(26);
    let top = scr.top + (p(7) as f32 * (1.0 - notch_t)).round() as i32;
    let pill = RECT { left: cx - pw / 2, top, right: cx + pw / 2, bottom: top + ph };
    let pill_col = if on_t > 0.05 { mix(mix(t.fg, t.card, 0.72), rgb(14, 15, 19), on_t) } else { mix(t.fg, t.card, 0.72) };
    let edge_col = if t.light { mix(t.fg, t.card, 0.55) } else { mix(t.fg, t.bg, 0.75) };
    let island_op = super::editors::resolve_island_opacity(st::bar_opacity(), read_opt(super::editors::ISLAND_OPACITY_FILE), st::bar_style() == st::Style::Mac);
    let pill_alpha = if on { (island_op as f32 / 100.0).clamp(0.0, 0.98) } else { 0.75 };
    let ink_col = if on && island_op < 35 && t.light { t.fg } else { rgb(255, 255, 255) };
    unsafe {
        if on {
            ink.body(11.5, &format!("{island_op}%"), RECT { left: b.right - p(80), top: b.top + p(6), right: b.right - p(14), bottom: b.top + p(24) }, t.dim, DT_RIGHT);
        }
        glass::with_canvas(dc, |g| {
            glass::fill_rounded_on(g, scr, t.card, 0.6, rd(12));
            glass::fill_rounded_on(g, RECT { left: scr.left - 1, top: scr.top - 1, right: scr.right + 1, bottom: scr.bottom + 1 }, edge_col, 0.35, rd(12));
            glass::fill_rounded_on(g, scr, t.card, 0.92, rd(12));
            if pill_alpha > 0.01 {
                glass::fill_rounded_on(g, pill, pill_col, pill_alpha, rd(if notch { 14 } else { ph }));
                if notch {
                    glass::fill_rounded_on(g, RECT { bottom: pill.top + ph / 2, ..pill }, pill_col, pill_alpha, 0);
                }
            }
            if on {
                let dot = RECT { left: pill.left + p(10), top: top + ph / 2 - p(3), right: pill.left + p(16), bottom: top + ph / 2 + p(3) };
                glass::fill_rounded_on(g, dot, winrust_common::style::GOOD, 1.0, rd(6));
                if rest == 0 {
                    let line = RECT { left: cx - p(18), top: top + ph / 2 - p(1), right: cx + p(18), bottom: top + ph / 2 + p(2) };
                    glass::fill_rounded_on(g, line, ink_col, 0.78, rd(3));
                }
            }
        });
        if on && rest == 2 {
            ink.bold(12.0, &island_time, RECT { left: pill.left + p(18), ..pill }, ink_col, DT_CENTER);
        } else if !on {
            ink.body(11.5, t!("Выкл.", "Off", ar: "إيقاف", zh: "已关闭", tw: "已關閉", es: "Off", ja: "オフ", pt: "Off", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı"), pill, t.fg, DT_CENTER);
        }
    }
}

unsafe fn paint_bar(dc: HDC, ink: &mut Ink, b: RECT, t: &Theme, p: &dyn Fn(i32) -> i32, rd: &dyn Fn(i32) -> i32) {
    let fit = read_opt("topbar-fit-content.txt") != 0;
    let spacing = match read_opt("topbar-spacing.txt") { 1 => 3, 2 => 5, 3 => 13, 4 => 18, _ => 8 };
    let ind = read_opt("topbar-indicator-style.txt");
    let attn = read_opt("topbar-attention.txt");
    let icon_px = match read_opt("topbar-app-icon-px.txt") { 16..=32 => (read_opt("topbar-app-icon-px.txt") as i32 * 3 / 4).clamp(13, 22), _ => (st::icon_size() as i32 * 18 / 100).clamp(13, 20) };
    let alpha = (st::bar_opacity() as f32 / 100.0).clamp(0.2, 1.0);
    let side_txt = match if st::tiling_top() { st::Side::Top } else { st::side() } {
        st::Side::Top => t!("Сверху", "Top", ar: "الأعلى", zh: "顶部", tw: "頂端", es: "Arriba", ja: "上", pt: "Em cima", uk: "Зверху", fr: "Haut", de: "Oben", tr: "Üst"),
        st::Side::Left => t!("Слева", "Left", ar: "اليسار", zh: "左侧", tw: "左側", es: "Izquierda", ja: "左", pt: "Esquerda", uk: "Ліворуч", fr: "Gauche", de: "Links", tr: "Sol"),
        st::Side::Right => t!("Справа", "Right", ar: "اليمين", zh: "右侧", tw: "右側", es: "Derecha", ja: "右", pt: "Direita", uk: "Праворуч", fr: "Droite", de: "Rechts", tr: "Sağ"),
        st::Side::Bottom => t!("Снизу", "Bottom", ar: "الأسفل", zh: "底部", tw: "底部", es: "Abajo", ja: "下", pt: "Embaixo", uk: "Знизу", fr: "Bas", de: "Unten", tr: "Alt"),
    };
    let (sp_t, ic_t, alpha, fit_t) = fx::FX.with_borrow_mut(|f| (
        f.preview(3, spacing as f32, 16.0),
        f.preview(5, icon_px as f32, 16.0),
        f.preview(4, alpha, 14.0),
        f.preview(2, fit as u8 as f32, 14.0),
    ));
    let ic = p(ic_t.round() as i32);
    let sp = p(sp_t.round() as i32);
    let group_w = ic * 4 + sp * 3;
    let max_w = (b.right - b.left) - p(40);
    let fit_w = (group_w + p(36)).min(max_w);
    let bar_w = max_w + ((fit_w - max_w) as f32 * fit_t).round() as i32;
    let cx = (b.left + b.right) / 2;
    let bh = p(36);
    let top = b.bottom - p(12) - bh;
    let bar = RECT { left: cx - bar_w / 2, top, right: cx + bar_w / 2, bottom: top + bh };
    let colors = [rgb(10, 132, 255), rgb(255, 159, 10), rgb(48, 209, 88), rgb(191, 90, 242)];
    unsafe {
        ink.body(11.5, &format!("{side_txt} · {}%", st::bar_opacity()), RECT { left: b.right - p(140), top: b.top + p(6), right: b.right - p(14), bottom: b.top + p(24) }, t.dim, DT_RIGHT);
        glass::with_canvas(dc, |g| {
            glass::fill_rounded_on(g, bar, t.card, alpha, rd(if fit { 18 } else { 10 }));
            for (i, c) in colors.iter().enumerate() {
                let x = cx - group_w / 2 + i as i32 * (ic + sp);
                let y = top + (bh - ic) / 2 - p(2);
                glass::fill_rounded_on(g, RECT { left: x, top: y, right: x + ic, bottom: y + ic }, *c, 0.9, rd(6));
                if i == 0 {
                    let (mw, mh) = match ind { 1 => (p(4), p(4)), 2 => (ic, p(3)), 3 => (0, 0), _ => (p(10), p(3)) };
                    if mw > 0 {
                        let mx = x + (ic - mw) / 2;
                        glass::fill_rounded_on(g, RECT { left: mx, top: bar.bottom - p(5), right: mx + mw, bottom: bar.bottom - p(5) + mh }, t.accent, 1.0, rd(4));
                    }
                } else if i == 1 && attn != 2 {
                    let ac = if attn == 1 { winrust_common::style::WARN } else { rgb(255, 168, 40) };
                    glass::fill_rounded_on(g, RECT { left: x + p(2), top: bar.bottom - p(6), right: x + ic - p(2), bottom: bar.bottom - p(3) }, ac, 0.95, rd(3));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_preview_formats_options_correctly() {
        let sys = format_clock(ClockFormat::default(), 2026, 12, 25, 14, 55, 0, ("2:55 PM", "12/25/2026"));
        assert_eq!(sys, ("2:55 PM".into(), "12/25/2026".into()));
        let f = ClockFormat { hour: 24, date: 1, seconds: true, weekday: true, inline: false, date_first: false, week: true };
        let (tm, dt) = format_clock(f, 2026, 12, 25, 13, 45, 9, ("1:45 PM", "12/25/2026"));
        assert_eq!(tm, "13:45:09");
        assert!(dt.starts_with("2026-12-25 "));
        assert!(dt.contains("нед. 52"));
        let roc = ClockFormat { hour: 12, date: 3, seconds: false, weekday: false, inline: true, date_first: true, week: false };
        let (one, two) = format_clock(roc, 2026, 12, 25, 13, 5, 0, ("1:05 PM", "12/25/2026"));
        assert!(one.contains("115/12/25") && one.contains("01:05 PM") && two.is_empty());
    }

    #[test]
    fn upload_host_ignores_comments_and_empty_url() {
        assert_eq!(parse_upload_host("# url = https://ignored.test/\nurl = https://catbox.moe/user/api.php\n"), Some("catbox.moe".into()));
        assert_eq!(parse_upload_host("url = \n"), None);
        assert_eq!(parse_upload_host("# nothing configured\n"), None);
    }
}
