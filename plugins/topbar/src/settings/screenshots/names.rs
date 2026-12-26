//! Simple file names use the same template as the advanced text editor and the capture path.
use super::*;

const STYLES: [&str; 3] = ["%Y-%m-%d %H-%M-%S", "%Y%m%d_%H%M%S", "%window %Y-%m-%d %H-%M-%S"];

/// Only split the literal prefix. Keep any custom placeholders and escaped percent signs intact.
fn parts(name: &str) -> (String, &str) {
    let name = if name.is_empty() { shotcfg::DEFAULT_NAME } else { name };
    let mut rest = name;
    while let Some((_, tail)) = rest.split_once('%') {
        if let Some(next) = tail.strip_prefix('%') {
            rest = next;
        } else {
            let cut = name.len() - tail.len() - 1;
            return (name[..cut].replace("%%", "%"), &name[cut..]);
        }
    }
    (name.replace("%%", "%"), "")
}

fn template(prefix: &str, suffix: &str) -> String {
    let mut result = prefix.replace('%', "%%");
    result.push_str(suffix);
    result
}

fn save(prefix: &str, suffix: &str) -> Result<(), String> {
    let name = template(prefix, suffix);
    let error = || t!("Не удалось сохранить настройки снимков", "Could not save screenshot settings", ar: "تعذّر حفظ إعدادات لقطة الشاشة", zh: "无法保存截图设置", tw: "無法儲存螢幕擷取設定", ja: "スクリーンショット設定を保存できません", pt: "Não foi possível salvar as configurações de captura", cs: "Nastavení snímků se nepodařilo uložit", es: "No se pudo guardar la configuración de capturas", de: "Screenshot-Einstellungen konnten nicht gespeichert werden", fr: "Impossible d’enregistrer les paramètres de capture", tr: "Ekran görüntüsü ayarları kaydedilemedi", ko: "스크린샷 설정을 저장할 수 없습니다", uk: "Не вдалося зберегти налаштування знімків", it: "Impossibile salvare le impostazioni degli screenshot").to_string();
    let text = shot_text().ok_or_else(error)?;
    std::fs::write(shot::cfg_file(), shotcfg::with_line(&text, "name", &name)).map_err(|_| error())
}

pub(in crate::settings) fn save_prefix(prefix: &str) -> Result<(), String> {
    save(prefix, parts(&shot::cfg().name).1)
}

pub(super) unsafe fn rows(rows: &mut Vec<Row>, name: &str) {
    let (mut prefix, suffix) = parts(name);
    let mut t: SYSTEMTIME = zeroed();
    GetLocalTime(&mut t);
    let date = [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond];
    let ext = ["png", "jpg", "webp"][crate::opt(Opt::ShotFormat).min(2) as usize];
    rows.push(head(t!("Имя файла снимка", "Screenshot file name", ar: "اسم ملف لقطة الشاشة", zh: "截图文件名", tw: "螢幕擷取檔名", ja: "スクリーンショットのファイル名", pt: "Nome do arquivo da captura", cs: "Název souboru snímku", es: "Nombre de archivo de la captura", de: "Dateiname für Screenshots", fr: "Nom du fichier de capture", tr: "Ekran görüntüsü dosya adı", ko: "스크린샷 파일 이름", uk: "Ім’я файлу знімка", it: "Nome del file dello screenshot")));
    for style in STYLES {
        let current = prefix.clone();
        rows.push(radio(shotcfg::file_name(style, date, "WinRust"), style == suffix, move || {
            let _ = save(&current, style);
        }));
    }
    let editing = FIELD.with_borrow(|f| {
        f.as_ref().filter(|f| f.mode == FieldMode::ShotPrefix).map(|f| (f.line.text.clone(), f.error.clone()))
    });
    if let Some((text, error)) = editing {
        prefix = text;
        let hint = if error.is_empty() { t!("Enter: сохранить, Esc: отмена", "Enter: save, Esc: cancel", ar: "Enter: حفظ، Esc: إلغاء", zh: "Enter 保存，Esc 取消", tw: "Enter 儲存，Esc 取消", ja: "Enter で保存、Esc でキャンセル", pt: "Enter: salvar, Esc: cancelar", cs: "Enter: uložit, Esc: zrušit", es: "Enter: guardar, Esc: cancelar", de: "Enter: speichern, Esc: abbrechen", fr: "Entrée : enregistrer, Échap : annuler", tr: "Enter: kaydet, Esc: iptal", ko: "Enter: 저장, Esc: 취소", uk: "Enter: зберегти, Esc: скасувати", it: "Invio: salva, Esc: annulla").to_string() } else { error };
        rows.push(Row::new(prefix.clone(), Kind::Field, |_| {}).hint(hint));
    } else {
        let edit = prefix.clone();
        rows.push(Row::new(t!("Префикс имени файла", "File name prefix", ar: "بادئة اسم الملف", zh: "文件名前缀", tw: "檔名前綴", ja: "ファイル名の接頭辞", pt: "Prefixo do nome do arquivo", cs: "Předpona názvu souboru", es: "Prefijo del nombre de archivo", de: "Dateinamenpräfix", fr: "Préfixe du nom de fichier", tr: "Dosya adı öneki", ko: "파일 이름 접두사", uk: "Префікс імені файлу", it: "Prefisso del nome file"), Kind::Action, move |_| open_field(FieldMode::ShotPrefix, edit.clone())).hint(&prefix));
    }
    let example = shotcfg::file_name(&template(&prefix, suffix), date, "WinRust");
    rows.push(Row::new(format!("{example}.{ext}"), Kind::Note, |_| {}));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_follows_the_open_prefix_editor() {
        open_field(FieldMode::ShotPrefix, "旧".into());
        FIELD.with_borrow_mut(|f| {
            let line = &mut f.as_mut().unwrap().line;
            for unit in "新% ".encode_utf16() {
                line.character(unit, 60);
            }
        });
        let mut page = Vec::new();
        unsafe { rows(&mut page, "旧%window"); }
        FIELD.take();
        assert!(page.iter().any(|r| matches!(r.kind, Kind::Field) && r.label == "新% "));
        assert!(page.last().unwrap().label.starts_with("新% WinRust."));
    }

    #[test]
    fn editing_a_prefix_keeps_placeholders_and_treats_percent_as_text() {
        let (prefix, suffix) = parts("");
        assert_eq!(template(&prefix, suffix), shotcfg::DEFAULT_NAME);
        let name = template("100% ", "%window-%H");
        assert_eq!(parts(&name), ("100% ".into(), "%window-%H"));
        assert_eq!(shotcfg::file_name(&name, [2026, 12, 24, 9, 0, 0], "Editor"), "100% Editor-09");
        assert_eq!(parts("literal").1, "");
        assert_eq!(parts(STYLES[1]).0, "");
    }
}
