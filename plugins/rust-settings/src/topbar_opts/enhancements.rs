//! Shared with the built-in bar settings and rust-explorer. Keep the existing DWORDs and defaults.
use super::sections::{ch, ch_h, sw};
use crate::*;
use winrust_common::reg;

const KEY: &str = r"HKCU\Software\WinRust\Enhancements";
const SWITCHES: [(&str, bool); 8] = [
    ("BlockF1", false),
    ("DragPreviews", false),
    ("SkipExtensionWarning", false),
    ("MixedBySize", false),
    ("PasteText", false),
    ("PasteImage", false),
    ("DetectFormat", true),
    ("RenamePasted", true),
];

struct Choice {
    key: &'static str,
    values: &'static [u32],
    default: usize,
}

const CHOICES: [Choice; 5] = [
    Choice { key: "IndexSizes", values: &[0, 1], default: 0 },
    Choice { key: "FolderDateMode", values: &[0, 1, 2], default: 0 },
    Choice { key: "IndexDates", values: &[0, 1], default: 0 },
    Choice { key: "FolderLimit", values: &[25, 50, 100, 200], default: 2 },
    Choice { key: "FolderCooldown", values: &[10, 30, 60, 120], default: 1 },
];

pub(crate) fn title() -> &'static str {
    t!("Модификации", "Enhancements", es: "Mejoras", ar: "التحسينات", tw: "增強功能", fr: "Améliorations", de: "Erweiterungen", tr: "İyileştirmeler")
}

fn save(key: &str, value: u32) {
    if !reg::set_dword(KEY, key, value) {
        let msg = t!("Не удалось сохранить параметр", "Could not save setting", es: "No se pudo guardar el ajuste", ar: "تعذّر حفظ الإعداد", tw: "無法儲存設定", fr: "Impossible d’enregistrer le réglage", de: "Einstellung konnte nicht gespeichert werden", tr: "Ayar kaydedilemedi");
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(msg).as_ptr(), wide(title()).as_ptr(), MB_ICONERROR); }
    }
}

pub(super) fn flag(id: u8) -> Option<bool> {
    let &(key, default) = SWITCHES.get(id.checked_sub(70)? as usize)?;
    Some(reg::get_dword(KEY, key).map_or(default, |v| v != 0))
}

pub(super) fn toggle(id: u8) {
    if let Some(on) = flag(id) { save(SWITCHES[(id - 70) as usize].0, u32::from(!on)); }
}

fn selected(c: &Choice, value: Option<u32>) -> usize {
    c.values.iter().position(|&n| Some(n) == value).unwrap_or(c.default)
}

fn names(id: u8, c: &Choice) -> Vec<String> {
    match id {
        80 | 82 => vec![t!("Без Everything", "Without Everything", es: "Sin Everything", ar: "دون Everything", tw: "不使用 Everything", fr: "Sans Everything", de: "Ohne Everything", tr: "Everything olmadan").into(),
                        t!("С Everything", "With Everything", es: "Con Everything", ar: "باستخدام Everything", tw: "使用 Everything", fr: "Avec Everything", de: "Mit Everything", tr: "Everything ile").into()],
        81 => vec![t!("Выключено", "Off", es: "Desactivado", ar: "إيقاف", tw: "關閉", fr: "Désactivé", de: "Aus", tr: "Kapalı").into(),
                   t!("Только отображение", "Display only", es: "Solo mostrar", ar: "العرض فقط", tw: "僅顯示", fr: "Affichage seul", de: "Nur anzeigen", tr: "Yalnızca göster").into(),
                   t!("Изменение даты", "Write to disk", es: "Escribir en el disco", ar: "الكتابة على القرص", tw: "寫入磁碟", fr: "Écrire sur le disque", de: "Auf den Datenträger schreiben", tr: "Diske yaz").into()],
        _ => c.values.iter().map(u32::to_string).collect(),
    }
}

pub(super) fn choices(id: u8) -> (Vec<String>, Option<usize>) {
    let c = &CHOICES[(id - 80) as usize];
    (names(id, c), Some(selected(c, reg::get_dword(KEY, c.key))))
}

pub(super) fn choose(id: u8, i: usize) {
    let c = &CHOICES[(id - 80) as usize];
    if let Some(&v) = c.values.get(i) { save(c.key, v); }
}

fn keys() -> impl Iterator<Item = &'static str> {
    SWITCHES.iter().map(|s| s.0).chain(CHOICES.iter().map(|c| c.key))
}

pub(super) fn reset() -> bool {
    let mut ok = true;
    for key in keys() { ok &= reg::delete_value(KEY, key); }
    ok
}

pub(crate) fn rows() -> Vec<Row> {
    vec![
        Row::Header(t!("Клавиатура и окна", "Keyboard and windows", es: "Teclado y ventanas", ar: "لوحة المفاتيح والنوافذ", tw: "鍵盤與視窗", fr: "Clavier et fenêtres", de: "Tastatur und Fenster", tr: "Klavye ve pencereler").into()),
        sw::<70>(t!("Блокировать одиночную F1", "Block F1 pressed alone", es: "Bloquear F1 pulsada sola", ar: "حظر الضغط على F1 وحده", tw: "封鎖單獨按下的 F1", fr: "Bloquer F1 seule", de: "F1 allein blockieren", tr: "Tek başına F1'i engelle")),
        sw::<71>(t!("Перетаскивать миниатюры окон в группе", "Drag to reorder window previews", es: "Arrastrar para reordenar las vistas previas de ventanas", ar: "اسحب لإعادة ترتيب معاينات النوافذ", tw: "拖曳以重新排列視窗預覽", fr: "Réorganiser les aperçus de fenêtres en les faisant glisser", de: "Fenstervorschauen durch Ziehen anordnen", tr: "Pencere önizlemelerini sürükleyerek sırala")),
        Row::Header(t!("Переименование", "Rename", es: "Cambiar nombre", ar: "إعادة تسمية", tw: "重新命名", fr: "Renommer", de: "Umbenennen", tr: "Yeniden adlandır").into()),
        sw::<72>(t!("Менять расширение без предупреждения", "Skip the file extension warning", es: "Omitir el aviso al cambiar la extensión", ar: "تخطّي تحذير ملحق الملف", tw: "略過變更副檔名的警告", fr: "Ne pas avertir au changement d’extension", de: "Warnung zur Dateierweiterung überspringen", tr: "Dosya uzantısı uyarısını atla")),
        Row::Header(t!("Размеры папок", "Folder sizes", es: "Tamaño de las carpetas", ar: "أحجام المجلدات", tw: "資料夾大小", fr: "Taille des dossiers", de: "Ordnergrößen", tr: "Klasör boyutları").into()),
        ch_h::<80>(t!("Расчёт размеров папок", "Folder size calculation", es: "Cálculo del tamaño de las carpetas", ar: "حساب حجم المجلد", tw: "資料夾大小計算方式", fr: "Calcul de la taille des dossiers", de: "Berechnung der Ordnergrößen", tr: "Klasör boyutu hesaplama"),
            t!("Если индекс Everything недоступен, используется обычный расчёт.", "Falls back to normal calculation if Everything is unavailable.", es: "Si Everything no está disponible, se usa el cálculo normal.", ar: "يرجع إلى الحساب العادي إذا كان Everything غير متوفر.", tw: "Everything 無法使用時，會採用一般計算方式。", fr: "Le calcul normal est utilisé si Everything n’est pas disponible.", de: "Ohne Everything wird normal berechnet.", tr: "Everything yoksa normal hesaplama kullanılır.")),
        sw::<73>(t!("Сортировать файлы и папки вместе по размеру", "Sort files and folders together by size", es: "Ordenar archivos y carpetas juntos por tamaño", ar: "فرز الملفات والمجلدات معًا حسب الحجم", tw: "依大小混合排序檔案與資料夾", fr: "Trier fichiers et dossiers ensemble par taille", de: "Dateien und Ordner gemeinsam nach Größe sortieren", tr: "Dosya ve klasörleri birlikte boyuta göre sırala")),
        Row::Header(t!("Даты папок", "Folder dates", es: "Fechas de las carpetas", ar: "تواريخ المجلدات", tw: "資料夾日期", fr: "Dates des dossiers", de: "Ordnerdaten", tr: "Klasör tarihleri").into()),
        ch_h::<81>(t!("Дата папки по последнему файлу", "Newest file date in subtree", es: "Fecha del archivo más reciente de la carpeta", ar: "تاريخ أحدث ملف في الشجرة الفرعية", tw: "子目錄中最新檔案的日期", fr: "Date du fichier le plus récent du dossier", de: "Datum der neuesten Datei im Ordner", tr: "Klasördeki en yeni dosyanın tarihi"),
            t!("Только «Изменение даты» пишет на диск. Отключение не отменяет запись.", "Only Write to disk changes timestamps. Turning it off cannot undo writes.", es: "Solo «Escribir en el disco» cambia las fechas. Desactivarlo no deshace lo ya escrito.", ar: "خيار «الكتابة على القرص» وحده يغيّر الطوابع الزمنية. وإيقافه لا يمكنه التراجع عن الكتابات.", tw: "停用不會還原已寫入的日期。", fr: "Seul « Écrire sur le disque » change les dates. Le désactiver n’annule pas ce qui a été écrit.", de: "Nur „Auf den Datenträger schreiben“ ändert Zeitstempel. Ausschalten macht das nicht rückgängig.", tr: "Zaman damgalarını yalnızca \"Diske yaz\" değiştirir. Kapatmak yazılanları geri almaz.")),
        ch_h::<82>(t!("Источник дат папок", "Folder date source", es: "Origen de la fecha de las carpetas", ar: "مصدر تاريخ المجلد", tw: "資料夾日期來源", fr: "Source de la date des dossiers", de: "Quelle der Ordnerdaten", tr: "Klasör tarihinin kaynağı"),
            t!("Для режима «С Everything» нужен доступный индекс.", "With Everything selected, dates require its index.", es: "Con Everything, las fechas necesitan su índice.", ar: "عند تحديد Everything، تتطلب التواريخ فهرسه.", tw: "選用 Everything 時，日期需要其索引。", fr: "Avec Everything, les dates demandent son index.", de: "Mit Everything ist für die Daten dessen Index nötig.", tr: "Everything seçiliyken tarihler için dizini gerekir.")),
        ch::<83>(t!("Обрабатывать, если подпапок меньше", "Process fewer than this many folders", es: "Procesar si hay menos carpetas que este número", ar: "معالجة عدد من المجلدات أقل من هذا", tw: "子資料夾數量少於此值時才處理", fr: "Traiter moins de dossiers que ce nombre", de: "Weniger als so viele Ordner verarbeiten", tr: "Bundan az sayıda klasör işle")),
        ch::<84>(t!("Повторная проверка, с", "Recheck interval, s", es: "Intervalo de comprobación, s", ar: "فترة إعادة التحقق، ث", tw: "重新檢查間隔（秒）", fr: "Intervalle de vérification, s", de: "Prüfintervall, s", tr: "Yeniden denetleme aralığı, sn")),
        Row::Header(t!("Вставка из буфера", "Paste from clipboard", es: "Pegar desde el portapapeles", ar: "اللصق من الحافظة", tw: "從剪貼簿貼上", fr: "Coller depuis le presse-papiers", de: "Aus der Zwischenablage einfügen", tr: "Panodan yapıştır").into()),
        sw::<74>(t!("Вставлять текст как файл UTF-8", "Paste text as a UTF-8 file", es: "Pegar texto como archivo UTF-8", ar: "لصق النص كملف UTF-8", tw: "將文字貼上為 UTF-8 檔案", fr: "Coller le texte dans un fichier UTF-8", de: "Text als UTF-8-Datei einfügen", tr: "Metni UTF-8 dosyası olarak yapıştır")),
        sw::<75>(t!("Вставлять изображения как PNG", "Paste images as PNG", es: "Pegar imágenes como PNG", ar: "لصق الصور بصيغة PNG", tw: "將圖片貼上為 PNG", fr: "Coller les images en PNG", de: "Bilder als PNG einfügen", tr: "Resimleri PNG olarak yapıştır")),
        sw::<76>(t!("Определять формат вставленного текста", "Detect pasted text format", es: "Detectar el formato del texto pegado", ar: "اكتشاف تنسيق النص الملصق", tw: "偵測貼上文字的格式", fr: "Détecter le format du texte collé", de: "Format des eingefügten Texts erkennen", tr: "Yapıştırılan metnin biçimini algıla")),
        sw::<77>(t!("Переименовывать файл сразу после вставки", "Rename after pasting", es: "Cambiar el nombre después de pegar", ar: "إعادة التسمية بعد اللصق", tw: "貼上後重新命名", fr: "Renommer après le collage", de: "Nach dem Einfügen umbenennen", tr: "Yapıştırdıktan sonra yeniden adlandır")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_round_trip_and_unknown_dates_stay_off() {
        for (i, c) in CHOICES.iter().enumerate() {
            assert_eq!(names(80 + i as u8, c).len(), c.values.len());
            assert_eq!(selected(c, None), c.default);
            assert_eq!(selected(c, Some(u32::MAX)), c.default);
            for (j, &v) in c.values.iter().enumerate() { assert_eq!(selected(c, Some(v)), j); }
        }
        assert_eq!(CHOICES.each_ref().map(|c| c.values[c.default]), [0, 0, 0, 100, 30]);
    }

    #[test]
    fn card_covers_each_setting_once() {
        let mut ids = Vec::new();
        for row in rows() {
            let item = if let Row::Hint(inner, _) = row { *inner } else { row };
            match item {
                Row::Switch(_, _, Op::BarFlag(id)) | Row::Cycle(_, _, Op::BarOpt(id)) => ids.push(id),
                Row::Header(_) => {}
                _ => panic!("unexpected row"),
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, (70..=77).chain(80..=84).collect::<Vec<_>>());
        assert_eq!(keys().collect::<std::collections::HashSet<_>>().len(), ids.len());
    }
}
