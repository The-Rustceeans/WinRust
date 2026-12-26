//! Bar menu, saved looks, text-file editors, OLED dimming, extra toggles, and reset for rust-settings.

use super::{FLAGS, appdata_dir, read_opt, reload_topbar, write_opt};
use crate::*;
use winrust_common::style as st;

const DIM_STRENGTHS: [u32; 6] = [40, 50, 60, 70, 80, 90];
const DIM_DELAYS: [u32; 5] = [1, 300, 0, 1500, 3000];
pub(super) const ISLAND_OPACITY_FILE: &str = "topbar-island-opacity.txt";

pub(super) fn decode_island_opacity(raw: u32) -> Option<u8> {
    raw.checked_sub(1).map(|v| v.min(100) as u8)
}

pub(super) fn encode_island_opacity(pct: Option<u8>) -> u32 {
    pct.map_or(0, |v| v.min(100) as u32 + 1)
}

pub(super) fn resolve_island_opacity(bar_opacity: u8, island_opt: u32, is_mac: bool) -> u8 {
    match decode_island_opacity(island_opt) {
        Some(explicit) => explicit,
        None if is_mac => 100,
        None => bar_opacity.clamp(40, 100),
    }
}

pub(super) fn island_opacity_index(raw: u32) -> Option<usize> {
    match decode_island_opacity(raw) {
        None => Some(0),
        Some(pct) => st::OPACITIES.iter().position(|&v| v == pct).map(|i| i + 1),
    }
}
const SHOT_TEMPLATE: &str = "# WinRust screenshots.\r\n# folder = D:\\Screenshots\r\nname = Screenshot %Y-%m-%d %H-%M-%S\r\n# Upload:\r\n# url = https://catbox.moe/user/api.php\r\n# file_field = fileToUpload\r\n# field.reqtype = fileupload\r\n";
const HIDE_TRAY_TEMPLATE: &str = "# Tray icons to hide, one per line: exe name (steam.exe) or 32-hex-digit GUID.\r\n# Restart topbar to apply.\r\n";

pub(super) fn with_kv_line(text: &str, key: &str, val: &str) -> String {
    let mut found = false;
    let mut out: Vec<String> = text.lines().map(|l| {
        if let Some((k, _)) = l.trim_start().split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                found = true;
                return format!("{key} = {val}");
            }
        }
        l.to_string()
    }).collect();
    if !found { out.push(format!("{key} = {val}")); }
    let mut res = out.join("\r\n");
    if !res.ends_with("\r\n") { res.push_str("\r\n"); }
    res
}

fn open_notepad(name: &str, template: &str) {
    let Some(dir) = appdata_dir() else { return };
    let path = dir.join(name);
    if !path.is_file() { let _ = std::fs::write(&path, template); }
    let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");
    let _ = winrust_common::launch::executable_args(&notepad, &[&path.to_string_lossy()]);
}

pub(crate) fn extra_flag_state(id: u8) -> Option<bool> {
    Some(match id {
        60 => read_opt("topbar-preview-glass.txt") != 0,
        61 => read_opt("topbar-dim-idle.txt") != 0,
        62 => st::tray_all(),
        63 => st::alttab_per_monitor(),
        64 => st::floating(),
        65 => winrust_common::settings::native(),
        66 => winrust_common::desktop::primary_only(),
        67 => read_opt("topbar-no-power.txt") == 0,
        68 => read_opt("topbar-primary-only.txt") == 0,
        69 => read_opt("topbar-stick.txt") != 0,
        _ => return None,
    })
}

pub(crate) fn extra_toggle_flag(id: u8) {
    match id {
        60 => write_opt("topbar-preview-glass.txt", (read_opt("topbar-preview-glass.txt") == 0) as u32, 0),
        61 => write_opt("topbar-dim-idle.txt", (read_opt("topbar-dim-idle.txt") == 0) as u32, 0),
        62 => st::set_tray_all(!st::tray_all()),
        63 => st::set_alttab_per_monitor(!st::alttab_per_monitor()),
        64 => st::set_floating(!st::floating()),
        65 => winrust_common::settings::set_native(!winrust_common::settings::native()),
        66 => winrust_common::desktop::set_primary_only(!winrust_common::desktop::primary_only()),
        67 => write_opt("topbar-no-power.txt", (read_opt("topbar-no-power.txt") == 0) as u32, 0),
        68 => write_opt("topbar-primary-only.txt", (read_opt("topbar-primary-only.txt") == 0) as u32, 0),
        69 => write_opt("topbar-stick.txt", (read_opt("topbar-stick.txt") == 0) as u32, 0),
        _ => return,
    }
    reload_topbar(0);
}

pub(super) fn extra_choices(id: u8) -> Option<(Vec<String>, Option<usize>)> {
    match id {
        26 => {
            let cur = match read_opt("topbar-dim-strength.txt") { 0 => 70, v => v };
            Some((DIM_STRENGTHS.iter().map(|s| format!("{s} %")).collect(), DIM_STRENGTHS.iter().position(|&v| v == cur)))
        }
        27 => {
            let labels = vec![
                t!("Сразу", "Immediately", ar: "فورًا", zh: "立即", tw: "立即", es: "Inmediatamente", ja: "すぐ", pt: "Imediatamente", uk: "Одразу", fr: "Immédiatement", de: "Sofort", tr: "Hemen").into(),
                "0.3 s".into(), "0.6 s".into(), "1.5 s".into(), "3 s".into(),
            ];
            let cur = read_opt("topbar-dim-delay.txt");
            Some((labels, DIM_DELAYS.iter().position(|&v| v == cur)))
        }
        28 => Some((vec![
            t!("Выкл.", "Off", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", tw: "關閉", ko: "끔", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı").into(),
            t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动", es: "Automático", tw: "自動", ko: "자동", uk: "Авто", fr: "Auto", de: "Auto", tr: "Otomatik").into(),
            "MB/s".into(),
            "Mb/s".into(),
        ], Some(match read_opt("topbar-widget-network.txt") { 0 => 0, 2 => 2, 3 => 3, _ => 1 }))),
        31 => {
            let mut labels = vec![t!("Как у панели", "Follow taskbar", ar: "مثل شريط المهام", ja: "タスクバーに合わせる", pt: "Seguir a barra", zh: "跟随任务栏", cs: "Podle panelu", es: "Seguir la barra", de: "Wie Taskleiste", fr: "Comme la barre", tr: "Çubukla aynı", tw: "跟隨工作列", ko: "작업 표시줄 따름", uk: "Як у панелі").into()];
            labels.extend(st::OPACITIES.iter().map(|v| format!("{v} %")));
            Some((labels, island_opacity_index(read_opt(ISLAND_OPACITY_FILE))))
        }
        _ => None,
    }
}

pub(super) fn extra_choose(id: u8, i: usize) -> bool {
    match id {
        26 => if let Some(&s) = DIM_STRENGTHS.get(i) { write_opt("topbar-dim-strength.txt", if s == 70 { 0 } else { s }, 0); },
        27 => if let Some(&v) = DIM_DELAYS.get(i) { write_opt("topbar-dim-delay.txt", v, 0); },
        28 => write_opt("topbar-widget-network.txt", i.min(3) as u32, 0),
        31 => if i == 0 { write_opt(ISLAND_OPACITY_FILE, 0, 0); } else if let Some(&v) = st::OPACITIES.get(i - 1) { write_opt(ISLAND_OPACITY_FILE, encode_island_opacity(Some(v)), 0); },
        _ => return false,
    }
    true
}

pub(crate) fn run_action(hwnd: HWND, id: u8) -> Option<String> {
    match id {
        0 => {
            if let Some(d) = appdata_dir() { let _ = std::fs::remove_file(d.join("topbar-barmenu.txt")); }
            Some(t!("Меню панели сброшено к порядку Windows 10", "Bar menu reset to Windows 10 order", ar: "أُعيد تعيين قائمة الشريط إلى ترتيب Windows 10", zh: "任务栏菜单已恢复 Windows 10 顺序", tw: "工作列選單已恢復 Windows 10 順序", es: "Menú de la barra restablecido al orden de Windows 10", ja: "バーメニューを Windows 10 の順序に戻しました", pt: "Menu da barra restaurado para a ordem do Windows 10", uk: "Меню панелі скинуто до порядку Windows 10", fr: "Menu de la barre remis dans l’ordre de Windows 10", de: "Leistenmenü auf Windows-10-Reihenfolge zurückgesetzt", tr: "Çubuk menüsü Windows 10 sırasına döndürüldü").into())
        }
        2 => { open_notepad("topbar-shot.txt", SHOT_TEMPLATE); None }
        3 => { open_notepad("topbar-hide-tray-icons.txt", HIDE_TRAY_TEMPLATE); None }
        30..=45 => { super::barmenu_ui::restore((id - 30) as usize); None }
        4 => {
            if let Some(folder) = sys::pick_folder(hwnd) {
                if let Some(d) = appdata_dir() {
                    let f = d.join("topbar-shot.txt");
                    let cur = std::fs::read_to_string(&f).unwrap_or_else(|_| SHOT_TEMPLATE.into());
                    let _ = std::fs::write(&f, with_kv_line(&cur, "folder", &folder));
                }
                return Some(tf!("Папка снимков: {}", "Screenshot folder: {}", ar: "مجلد لقطات الشاشة: {}", zh: "截图文件夹：{}", tw: "截圖資料夾：{}", es: "Carpeta de capturas: {}", ja: "保存先: {}", pt: "Pasta de capturas: {}", uk: "Тека знімків: {}", fr: "Dossier des captures d’écran : {}", de: "Ordner für Bildschirmfotos: {}", tr: "Ekran görüntüsü klasörü: {}", folder));
            }
            None
        }
        5 => {
            let mut list = st::themes();
            let n = (1..).find(|&k| !list.iter().any(|t| t.name == format!("Look {k}"))).unwrap_or(1);
            list.push(st::Theme::current(&format!("Look {n}")));
            st::save_themes(&list);
            Some(tf!("Вид сохранён: Look {}", "Saved look: Look {}", ar: "المظهر المحفوظ: المظهر {}", zh: "已保存外观：Look {}", tw: "已儲存外觀：Look {}", es: "Aspecto guardado: Look {}", ja: "外観を保存しました: Look {}", pt: "Aparência salva: Look {}", uk: "Вигляд збережено: Look {}", fr: "Apparence enregistrée : Apparence {}", de: "Design gespeichert: Design {}", tr: "Görünüm kaydedildi: Görünüm {}", n))
        }
        6 => {
            if let Some(d) = appdata_dir() {
                for &(_, f, _) in FLAGS { let _ = std::fs::remove_file(d.join(f)); }
                for f in [
                    "topbar-island.txt", "topbar-island-quiet.txt", "topbar-island-notch.txt", "topbar-island-rest.txt",
                    "topbar-island-slim.txt", "topbar-island-keep-open.txt", "topbar-island-alert-size.txt", "topbar-island-speed.txt",
                    "topbar-island-delay.txt", "topbar-island-opacity.txt", "topbar-hide-delay.txt", "topbar-hide-slide.txt", "topbar-navigation-icon-px.txt", "topbar-tray-icon-px.txt",
                    "topbar-app-icon-px.txt", "topbar-spacing.txt", "topbar-attention.txt", "topbar-indicator-style.txt",
                    "topbar-font-percent.txt", "topbar-widget-cpu.txt", "topbar-widget-network.txt", "topbar-start-recent.txt", "topbar-power-order.txt",
                    "topbar-preview-delay.txt", "topbar-group-click.txt", "topbar-mid-click.txt", "topbar-drag-cancel.txt",
                    "topbar-shot-color-rgb.txt", "topbar-shot-hint.txt", "topbar-shot-format.txt", "topbar-shot-quality.txt",
                    "topbar-prtsc-region.txt", "topbar-shot-no-clipboard.txt", "topbar-shot-no-file.txt", "bar-clock.txt",
                    "topbar-barmenu.txt", "topbar-preview-glass.txt", "topbar-dim-idle.txt", "topbar-dim-strength.txt",
                    "topbar-dim-delay.txt", "topbar-no-power.txt", "topbar-primary-only.txt", "topbar-stick.txt",
                    "topbar-second-no-widgets.txt", "topbar-island-all-screens.txt", "topbar-alttab-pointer.txt",
                    "topbar-record-mic.txt", "topbar-start-program.txt", "topbar-flat.txt", "topbar-hide-start-power.txt", "topbar-start-icon.txt",
                ] {
                    let _ = std::fs::remove_file(d.join(f));
                }
            }
            st::reset_all();
            if !super::enhancements::reset() {
                reload_topbar(0);
                return Some(t!("Не удалось сбросить часть модификаций", "Some enhancements could not be reset", ar: "تعذّرت إعادة تعيين بعض التحسينات", tw: "部分增強功能無法重設", fr: "Certaines améliorations n’ont pas pu être réinitialisées", de: "Einige Erweiterungen konnten nicht zurückgesetzt werden", tr: "Bazı iyileştirmeler sıfırlanamadı").into());
            }
            reload_topbar(0);
            Some(t!("Настройки панели сброшены", "Topbar settings reset to defaults", ar: "أُعيد تعيين إعدادات Topbar إلى الافتراضيات", zh: "任务栏设置已恢复默认", tw: "工作列設定已恢復預設", es: "Configuración restablecida", ja: "設定を既定値に戻しました", pt: "Configurações restauradas", uk: "Налаштування панелі скинуто", fr: "Réglages de Topbar réinitialisés", de: "Topbar-Einstellungen zurückgesetzt", tr: "Topbar ayarları varsayılana döndürüldü").into())
        }
        10..=25 => {
            if let Some(th) = st::themes().get((id - 10) as usize) {
                th.apply();
                reload_topbar(0);
                return Some(tf!("Применён вид: {}", "Applied look: {}", ar: "المظهر المطبّق: {}", zh: "已应用外观：{}", tw: "已套用外觀：{}", es: "Aspecto aplicado: {}", ja: "外観を適用しました: {}", pt: "Aparência aplicada: {}", uk: "Застосовано вигляд: {}", fr: "Apparence appliquée : {}", de: "Design angewendet: {}", tr: "Görünüm uygulandı: {}", th.name));
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_line_replaces_existing_or_appends() {
        let s = "# comment\r\nfolder = C:\\Old\r\nname = Shot\r\n";
        assert_eq!(with_kv_line(s, "folder", "D:\\New"), "# comment\r\nfolder = D:\\New\r\nname = Shot\r\n");
        assert!(with_kv_line("name = Shot\r\n", "folder", "D:\\New").contains("folder = D:\\New"));
    }
}
