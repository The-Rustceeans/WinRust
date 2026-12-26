//! rust-settings: the current values shown as text.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;


mod picker;
pub(super) use picker::{choose, listed, open_pick, pick_geom, pick_item};

pub(super) fn lang_text() -> String {
    lang!().name().to_string()
}

pub(super) fn is_on(val: Option<u32>, on_when: u32, default: u32) -> bool {
    val.unwrap_or(default) == on_when
}

pub(super) fn os_name(product: &str, build: u32) -> String {
    // the registry still says "Windows 10" on Windows 11
    if build >= 22000 { product.replace("Windows 10", "Windows 11") } else { product.to_string() }
}

pub(super) fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

/// The page a name or an ms-settings: address points at; the first page when nothing matches or the page is hidden.
pub(super) fn page_for(arg: &str) -> usize {
    page_for_with(arg, topbar_installed())
}

pub(super) fn page_for_with(arg: &str, has_topbar: bool) -> usize {
    let a = arg.to_ascii_lowercase();
    // "ms-settings:defaultapps" also contains another page's word "apps"
    if a.contains("defaultapps") {
        return DEFAULT_APPS_PAGE;
    }
    // "winrust-update://..." and "ms-settings:winrust-updates" also contain Windows Update's word "update"
    if a.contains("winrust") {
        return WINRUST_UPDATE_PAGE;
    }
    if a.contains("personalization-background") || a.contains("lockscreen") {
        return WALL_PAGE; // "personalization-background" also says "personal"
    }
    let idx = PAGE_KEYS.iter().position(|ks| ks.iter().any(|k| a.contains(k))).unwrap_or(0);
    if page_visible_with(idx, has_topbar) { idx } else { 0 }
}

pub(super) fn res_text() -> String {
    display::current().map_or("?".into(), |m| format!("{} x {}", m.w, m.h))
}

pub(super) fn hz_text() -> String {
    display::current().map_or("?".into(), |m| format!("{} Hz", m.hz))
}

pub(super) fn monitor_text() -> String {
    match display::monitor_info() {
        Some((n, total, name, _)) if total > 1 => format!("{n}/{total} · {name}"),
        Some((_, _, name, _)) => name,
        None => "?".into(),
    }
}

pub(super) fn topo_text() -> String {
    if display::connected() < 2 {
        return t!("Один экран", "Single display", ar: "شاشة واحدة", ja: "単一ディスプレイ", pt: "Tela única", zh: "单显示器", es: "Una sola pantalla", de: "Einzelner Bildschirm", fr: "Écran unique", tr: "Tek ekran", tw: "單一顯示器", uk: "Один екран", it: "Schermo singolo").into();
    }
    display::topology().map_or("?".into(), |t| topo_name(t).into())
}

pub(super) fn topo_name(t: display::Topo) -> &'static str {
    use display::Topo::*;
    match t {
        Extend => t!("Расширить", "Extend", ar: "توسيع", ja: "拡張", pt: "Estender", zh: "扩展", es: "Extender", de: "Erweitern", fr: "Étendre", tr: "Genişlet", tw: "延伸", uk: "Розширити", it: "Estendi"),
        Duplicate => t!("Повторять", "Duplicate", ar: "تكرار", ja: "複製", pt: "Duplicar", zh: "复制", es: "Duplicar", de: "Duplizieren", fr: "Dupliquer", tr: "Çoğalt", tw: "同步顯示", uk: "Дублювати", it: "Duplica"),
        PcOnly => t!("Только этот ПК", "PC screen only", ar: "شاشة الكمبيوتر فقط", ja: "PC 画面のみ", pt: "Somente a tela do PC", zh: "仅电脑屏幕", es: "Solo la pantalla del PC", de: "Nur PC-Bildschirm", fr: "Écran du PC uniquement", tr: "Yalnızca bilgisayar ekranı", tw: "僅限電腦螢幕", uk: "Лише екран ПК", it: "Solo schermo PC"),
        SecondOnly => t!("Только второй экран", "Second screen only", ar: "الشاشة الثانية فقط", ja: "2 番目の画面のみ", pt: "Somente a segunda tela", zh: "仅第二屏幕", es: "Solo la segunda pantalla", de: "Nur zweiter Bildschirm", fr: "Second écran uniquement", tr: "Yalnızca ikinci ekran", tw: "僅限第二個螢幕", uk: "Лише другий екран", it: "Solo secondo schermo"),
    }
}

pub(super) fn primary_text() -> String {
    match display::monitor_info() {
        Some((_, _, _, true)) => t!("Этот дисплей основной", "This is the main display", ar: "هذه هي الشاشة الرئيسية", ja: "これがメイン ディスプレイです", pt: "Esta é a tela principal", zh: "这是主显示器", es: "Esta es la pantalla principal", de: "Das ist der Hauptbildschirm", fr: "Ceci est l’écran principal", tr: "Bu ana ekran", tw: "這是主顯示器", uk: "Цей дисплей основний", it: "Questo è lo schermo principale").into(),
        Some(_) => t!("Сделать основным", "Make main", ar: "جعله الرئيسي", ja: "メインにする", pt: "Tornar principal", zh: "设为主显示器", es: "Convertir en principal", de: "Zum Hauptbildschirm machen", fr: "Définir comme écran principal", tr: "Ana ekran yap", tw: "設為主顯示器", uk: "Зробити основним", it: "Imposta come principale").into(),
        None => "?".into(),
    }
}

pub(super) fn scale_text() -> String {
    display::scale().map_or("?".into(), |p| format!("{p}%"))
}

/// The HDR switch: None (drawn disabled) when the display cannot do HDR.
pub(super) fn hdr_on() -> Option<bool> {
    display::hdr()
}

thread_local! {
    // (read at, selected display, the switch): the row is painted on every hover frame, the display list need not be read each time
    static BAR_HERE: std::cell::Cell<Option<(std::time::Instant, usize, Option<bool>)>> = const { std::cell::Cell::new(None) };
}

/// The taskbar switch of the selected display: None (drawn disabled) on the main display, which always keeps its bar.
pub(super) fn bar_here_on() -> Option<bool> {
    let sel = display::selected_index();
    if let Some(c) = BAR_HERE.get().filter(|c| c.1 == sel && c.0.elapsed().as_millis() < 500) {
        return c.2;
    }
    let on = display::selected_key().map(|k| !winrust_common::bar_displays::listed(&winrust_common::bar_displays::list(), &k));
    BAR_HERE.set(Some((std::time::Instant::now(), sel, on)));
    on
}

/// The switch was flipped: read it again at the next paint.
pub(super) fn bar_here_changed() {
    BAR_HERE.set(None);
}

pub(super) fn orient_text() -> String {
    display::orientation().and_then(|o| orient_names().get(o as usize).copied()).unwrap_or("?").into()
}

pub(super) fn orient_names() -> [&'static str; 4] {
    [t!("Альбомная", "Landscape", ar: "أفقي", ja: "横", pt: "Paisagem", zh: "横向", es: "Horizontal", de: "Querformat", fr: "Paysage", tr: "Yatay", tw: "橫向", uk: "Альбомна", it: "Orizzontale"), t!("Книжная", "Portrait", ar: "عمودي", ja: "縦", pt: "Retrato", zh: "纵向", es: "Vertical", de: "Hochformat", tr: "Dikey", tw: "直向", uk: "Книжкова", fr: "Portrait", de: "Hochformat", tr: "Dikey", it: "Verticale"), t!("Альбомная (перевёрнутая)", "Landscape (flipped)", ar: "أفقي (مقلوب)", ja: "横 (反転)", pt: "Paisagem (invertida)", zh: "横向（翻转）", es: "Horizontal (volteada)", de: "Querformat (umgedreht)", fr: "Paysage (retourné)", tr: "Yatay (ters)", tw: "橫向（翻轉）", uk: "Альбомна (перевернута)", it: "Orizzontale (capovolto)"), t!("Книжная (перевёрнутая)", "Portrait (flipped)", ar: "عمودي (مقلوب)", ja: "縦 (反転)", pt: "Retrato (invertido)", zh: "纵向（翻转）", es: "Vertical (volteada)", de: "Hochformat (umgedreht)", fr: "Portrait (retourné)", tr: "Dikey (ters)", tw: "直向（翻轉）", uk: "Книжкова (перевернута)", it: "Verticale (capovolto)")]
}

pub(super) fn night_labels() -> Vec<String> {
    ext::NIGHT_STEPS
        .iter()
        .map(|&k| match k {
            0 => t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", uk: "Вимк.", it: "Disattivato").to_string(),
            5500 => tf!("Слабый · {} K", "Low · {} K", ar: "منخفض · {} K", ja: "弱 · {} K", pt: "Fraco · {} K", zh: "弱 · {} K", es: "Baja · {} K", de: "Schwach · {} K", fr: "Faible · {} K", tr: "Düşük · {} K", tw: "低 · {} K", uk: "Слабкий · {} K", it: "Bassa · {} K", k),
            4800 => tf!("Средний · {} K", "Medium · {} K", ar: "متوسط · {} K", ja: "中 · {} K", pt: "Médio · {} K", zh: "中 · {} K", es: "Media · {} K", de: "Mittel · {} K", fr: "Moyen · {} K", tr: "Orta · {} K", tw: "中 · {} K", uk: "Середній · {} K", it: "Media · {} K", k),
            4200 => tf!("Сильный · {} K", "Strong · {} K", ar: "قوي · {} K", ja: "強 · {} K", pt: "Forte · {} K", zh: "强 · {} K", es: "Fuerte · {} K", de: "Stark · {} K", fr: "Fort · {} K", tr: "Güçlü · {} K", tw: "強 · {} K", uk: "Сильний · {} K", it: "Forte · {} K", k),
            3600 => tf!("Очень сильный · {} K", "Very strong · {} K", ar: "قوي جدًا · {} K", ja: "とても強 · {} K", pt: "Muito forte · {} K", zh: "很强 · {} K", es: "Muy fuerte · {} K", de: "Sehr stark · {} K", fr: "Très fort · {} K", tr: "Çok güçlü · {} K", tw: "很強 · {} K", uk: "Дуже сильний · {} K", it: "Molto forte · {} K", k),
            _ => tf!("Максимальный · {} K", "Maximum · {} K", ar: "الحد الأقصى · {} K", ja: "最大 · {} K", pt: "Máximo · {} K", zh: "最高 · {} K", es: "Máxima · {} K", de: "Maximal · {} K", fr: "Maximal · {} K", tr: "En yüksek · {} K", tw: "最高 · {} K", uk: "Максимальний · {} K", it: "Massima · {} K", k),
        })
        .collect()
}

/// "72%", a dash when there is no value.
pub(super) fn percent_text(v: Option<f32>) -> String {
    v.map_or("—".into(), |v| format!("{}%", (v * 100.0).round() as u32))
}

pub(super) fn brightness_text() -> &'static str {
    t!("Яркость", "Brightness", ar: "السطوع", ja: "明るさ", pt: "Brilho", zh: "亮度", cs: "Jas", es: "Brillo", de: "Helligkeit", fr: "Luminosité", tr: "Parlaklık", tw: "亮度", ko: "밝기", uk: "Яскравість", it: "Luminosità")
}

pub(super) fn out_dev_text() -> String {
    audio::default_name(false)
}

pub(super) fn in_dev_text() -> String {
    audio::default_name(true)
}

pub(super) fn bt_on() -> Option<bool> {
    bt::state().bt
}

pub(super) fn air_on() -> Option<bool> {
    bt::state().air
}

pub(super) fn hot_on() -> Option<bool> {
    hotspot::state().on
}

pub(super) fn hot_name() -> String {
    hotspot::state().ssid
}

pub(super) fn hot_pass() -> String {
    hotspot::state().pass
}

pub(super) fn screen_text() -> String {
    power::timeout_text(power::Timeout::Screen)
}

pub(super) fn sleep_text() -> String {
    power::timeout_text(power::Timeout::Sleep)
}

/// The Wi-Fi switch: None (drawn disabled) without an adapter or with the hardware switch off.
pub(super) fn radio_on() -> Option<bool> {
    RADIO.get().filter(|r| r.1).map(|r| r.0)
}

pub(super) fn sound_muted() -> Option<bool> {
    audio::muted(false)
}

pub(super) fn mic_muted() -> Option<bool> {
    audio::muted(true)
}
