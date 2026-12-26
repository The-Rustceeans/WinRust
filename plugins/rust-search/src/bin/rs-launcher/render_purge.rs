use crate::*;

// ---------------------------------------------------------------- drawing

pub(crate) struct View {
    pub(crate) scale: f32,
    pub(crate) fonts: [isize; 5],
    pub(crate) text: Vec<u16>,
    pub(crate) rows: Vec<(String, String, isize, String)>, // title, subtitle, icon, glyph (instant rows)
    pub(crate) total: usize,
    pub(crate) sel_f: f32,
    pub(crate) caret: bool,
    pub(crate) cursor: usize,
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) history: Vec<String>,
    pub(crate) offset: i32,
    pub(crate) composing: std::ops::Range<usize>, // the input method's unfinished text
    pub(crate) renaming: bool,
    pub(crate) menu: Option<(i32, i32, usize, usize)>, // left, top, hot item, number of actions
    pub(crate) menu_items: Vec<usize>, // the actions, as indexes into menu_labels()
    pub(crate) menu_pinned: bool, // the menu's file is already in Start: item 3 reads "Remove from Start"
    pub(crate) menu_search_pinned: bool, // the menu's file is pinned in search: item 4 reads "Unpin from search"
    pub(crate) purge: Option<PView>,
    pub(crate) run: bool,
    pub(crate) recent: bool, // rows are the search history (empty query)
}

/// What the purge panel shows, snapshotted for one paint.
pub(crate) struct PView {
    pub(crate) glyph: (&'static str, Rgb),
    pub(crate) title: (String, Rgb),
    pub(crate) path: String,
    pub(crate) lines: Vec<(String, Rgb, bool)>, // text, colour, small
    pub(crate) note: String,
    pub(crate) buttons: Vec<((i32, i32, i32, i32), &'static str, bool, bool)>, // rect, label, danger, hot
}

pub(crate) fn purge_view(s: &St) -> Option<PView> {
    let rects = purge_buttons(s);
    let btn = |labels: &[(&'static str, bool)], hot: usize| rects.iter().zip(labels).enumerate().map(|(i, (r, (l, d)))| (*r, *l, *d, i == hot)).collect::<Vec<_>>();
    Some(match s.purge.as_ref()? {
        Purge::Scanning(path) => PView {
            glyph: ("\u{E721}", c_dim()),
            title: (winrust_common::t!("Проверяю, что будет удалено…", "Checking what will be removed\u{2026}", ar: "جارٍ التحقق مما سيتم إزالته…", ja: "削除される内容を確認しています…", pt: "Verificando o que será removido…", zh: "正在检查要删除的内容…", es: "Comprobando qué se eliminará\u{2026}", de: "Es wird geprüft, was entfernt wird …", fr: "Vérification des éléments à supprimer…", tr: "Nelerin kaldırılacağı kontrol ediliyor…", tw: "正在檢查將移除的項目…", uk: "Перевіряю, що буде видалено…", it: "Verifica di ciò che verrà rimosso…").into(), c_text()),
            path: path.clone(),
            lines: vec![(winrust_common::t!("Считаю файлы и ищу записи в реестре. Пока ничего не удалено.", "Counting files and searching the registry. Nothing is deleted yet.", ar: "جارٍ عدّ الملفات والبحث في السجل. لم يُحذف شيء بعد.", ja: "ファイルを数え、レジストリを検索しています。まだ何も削除していません。", pt: "Contando arquivos e procurando no registro. Nada foi excluído ainda.", zh: "正在统计文件并搜索注册表，尚未删除任何内容。", es: "Contando archivos y buscando en el registro. Todavía no se elimina nada.", de: "Dateien werden gezählt und die Registrierung wird durchsucht. Noch wird nichts gelöscht.", fr: "Comptage des fichiers et recherche dans le registre. Rien n’a encore été supprimé.", tr: "Dosyalar sayılıyor, kayıt defteri aranıyor. Henüz hiçbir şey silinmedi.", tw: "正在統計檔案並搜尋登錄檔，尚未刪除任何項目。", uk: "Рахую файли та шукаю записи в реєстрі. Поки нічого не видалено.", it: "Conteggio dei file e ricerca nel registro. Non viene ancora eliminato nulla.").into(), c_dim(), false)],
            note: String::new(),
            buttons: vec![],
        },
        Purge::Working(path) => PView {
            glyph: ("\u{E74D}", DANGER),
            title: (winrust_common::t!("Удаляю…", "Deleting\u{2026}", ar: "جارٍ الحذف…", ja: "削除しています…", pt: "Excluindo…", zh: "正在删除…", es: "Eliminando\u{2026}", de: "Wird gelöscht …", fr: "Suppression…", tr: "Siliniyor…", tw: "正在刪除…", uk: "Видаляю…", it: "Eliminazione…").into(), c_text()),
            path: path.clone(),
            lines: vec![(purge_working_hint(winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchOpen), winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchWinS)), c_dim(), false)],
            note: String::new(),
            buttons: vec![],
        },
        Purge::Confirm { path, files, bytes, hits, hot } => {
            let mut lines = vec![(format!("{}  \u{00B7}  {}", files_text(*files as usize), size_text(*bytes)), c_text(), false)];
            if hits.is_empty() {
                lines.push((winrust_common::t!("В реестре нет записей, указывающих на него.", "No registry entries point to it.", ar: "لا توجد إدخالات سجل تشير إليه.", ja: "これを指すレジストリ エントリはありません。", pt: "Nenhuma entrada do registro aponta para ele.", zh: "没有指向它的注册表项。", es: "Ninguna entrada del registro apunta a él.", de: "Keine Registrierungseinträge verweisen darauf.", fr: "Aucune entrée du registre ne pointe vers cet élément.", tr: "Buna işaret eden kayıt defteri girdisi yok.", tw: "沒有指向它的登錄項目。", uk: "У реєстрі немає записів, які вказують на нього.", it: "Nessuna voce del registro punta a questo elemento.").into(), c_dim(), false));
            } else {
                lines.push((winrust_common::tf!("{} указывают на него и будут удалены:", "{} point to it and will be removed:", ar: "يشير {} إليه وسيتم إزالته:", ja: "{} がこれを指しており、削除されます:", pt: "{} apontam para ele e serão removidas:", zh: "{} 指向它，将被删除：", es: "{} apuntan a él y se eliminarán:", de: "{} verweisen darauf und werden entfernt:", fr: "{} éléments du registre y font référence et seront supprimés :", tr: "{} girdi buna işaret ediyor ve kaldırılacak:", tw: "{} 個項目指向它，將會被移除：", uk: "{} вказують на нього та будуть видалені:", it: "{} puntano a questo elemento e verranno rimosse:", entries_text(hits.len())), c_dim(), false));
                lines.extend(hits.iter().take(LIST_MAX).map(|h| (h.describe(), c_faint(), true)));
                if hits.len() > LIST_MAX {
                    lines.push((winrust_common::tf!("+ ещё {}", "+ {} more", ar: "+ {} أخرى", ja: "ほか {} 件", pt: "+ {} mais", zh: "另有 {} 项", es: "+ {} más", de: "+ {} weitere", fr: "+ {} de plus", tr: "+ {} tane daha", tw: "另有 {} 項", uk: "+ ще {}", it: "+ altri {}", hits.len() - LIST_MAX), c_faint(), true));
                }
            }
            PView {
                glyph: ("\u{E74D}", DANGER),
                title: (winrust_common::t!("Удалить навсегда?", "Delete forever?", ar: "الحذف نهائيًا؟", ja: "完全に削除しますか?", pt: "Excluir para sempre?", zh: "永久删除？", es: "¿Eliminar para siempre?", de: "Endgültig löschen?", fr: "Supprimer définitivement ?", tr: "Kalıcı olarak silinsin mi?", tw: "永久刪除？", uk: "Видалити назавжди?", it: "Eliminare per sempre?").into(), DANGER),
                path: path.clone(),
                lines,
                note: if hits.is_empty() {
                    winrust_common::t!("Файлы минуют корзину, восстановить их будет нельзя.", "Files skip the Recycle Bin and cannot be restored.", ar: "تتجاوز الملفات سلة المحذوفات ولا يمكن استعادتها.", ja: "ファイルはごみ箱を経由せず、復元できません。", pt: "Os arquivos não vão para a Lixeira e não podem ser restaurados.", zh: "文件不会进入回收站，且无法恢复。", es: "Los archivos no pasan por la Papelera y no se pueden restaurar.", de: "Dateien umgehen den Papierkorb und können nicht wiederhergestellt werden.", fr: "Les fichiers ne passent pas par la Corbeille et ne peuvent pas être restaurés.", tr: "Dosyalar Geri Dönüşüm Kutusu'na uğramaz; geri getirilemez.", tw: "檔案將略過資源回收筒且無法還原。", uk: "Файли оминають Кошик, відновити їх буде неможливо.", it: "I file non passano dal Cestino e non possono essere ripristinati.").into()
                } else {
                    winrust_common::t!("Файлы минуют корзину. Записи реестра сначала сохраняются в резервную копию .reg.", "Files skip the Recycle Bin. Registry entries are saved to a .reg backup first.", ar: "تتجاوز الملفات سلة المحذوفات. تُحفظ إدخالات السجل أولًا في نسخة احتياطية .reg.", ja: "ファイルはごみ箱を経由しません。レジストリ エントリは先に .reg バックアップへ保存されます。", pt: "Os arquivos não vão para a Lixeira. As entradas do registro são salvas antes em um backup .reg.", zh: "文件不会进入回收站。注册表项会先保存为 .reg 备份。", es: "Los archivos no pasan por la Papelera. Antes, las entradas del registro se guardan en una copia .reg.", de: "Dateien umgehen den Papierkorb. Registrierungseinträge werden zuvor in einer .reg-Sicherung gespeichert.", fr: "Les fichiers ne passent pas par la Corbeille. Les entrées du registre sont d’abord enregistrées dans une sauvegarde .reg.", tr: "Dosyalar Geri Dönüşüm Kutusu'na uğramaz. Önce kayıt defteri girdileri .reg dosyasına yedeklenir.", tw: "檔案將略過資源回收筒。登錄項目會先儲存為 .reg 備份。", uk: "Файли оминають Кошик. Записи реєстру спочатку зберігаються до резервної копії .reg.", it: "I file non passano dal Cestino. Le voci del registro vengono prima salvate in un backup .reg.").into()
                },
                buttons: btn(&[
                    (winrust_common::t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати", it: "Annulla"), false),
                    (winrust_common::t!("Удалить навсегда", "Delete forever", ar: "الحذف نهائيًا", ja: "完全に削除", pt: "Excluir para sempre", zh: "永久删除", es: "Eliminar para siempre", de: "Endgültig löschen", fr: "Supprimer définitivement", tr: "Kalıcı sil", tw: "永久刪除", uk: "Видалити назавжди", it: "Elimina per sempre"), true),
                ], *hot),
            }
        }
        Purge::Done { path, title, lines, ok, backup, hot } => PView {
            glyph: if *ok { ("\u{E73E}", c_accent()) } else { ("\u{E7BA}", DANGER) },
            title: (title.clone(), if *ok { c_text() } else { DANGER }),
            path: path.clone(),
            lines: lines.iter().enumerate().map(|(i, l)| (l.clone(), if i == 0 { c_text() } else { c_dim() }, false)).collect(),
            note: backup.as_ref().map_or(String::new(), |b| winrust_common::tf!("Копия (двойной щелчок — восстановить): {}", "Backup (double-click to restore): {}", ja: "バックアップ（ダブルクリックで復元）: {}", pt: "Backup (clique duplo para restaurar): {}", zh: "备份（双击可还原）：{}", es: "Copia de seguridad (doble clic para restaurar): {}", de: "Sicherung (Doppelklick zum Wiederherstellen): {}", fr: "Sauvegarde (double-cliquez pour restaurer) : {}", tr: "Yedek (geri yüklemek için çift tıklayın): {}", tw: "備份（按兩下即可還原）：{}", uk: "Копія (подвійне клацання — відновити): {}", ar: "النسخة الاحتياطية (انقر نقرًا مزدوجًا للاستعادة): {}", it: "Backup (doppio clic per ripristinare): {}", b)),
            buttons: if backup.is_some() {
                btn(&[
                    (winrust_common::t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", it: "Chiudi"), false),
                    (winrust_common::t!("Показать копию", "Show backup", ar: "إظهار النسخة الاحتياطية", ja: "バックアップを表示", pt: "Mostrar backup", zh: "显示备份", es: "Mostrar copia", de: "Sicherung anzeigen", fr: "Afficher la sauvegarde", tr: "Yedeği göster", tw: "顯示備份", uk: "Показати копію", it: "Mostra backup"), false),
                ], *hot)
            } else {
                btn(&[(winrust_common::t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", it: "Chiudi"), false)], 0)
            },
        },
    })
}

pub(crate) unsafe fn draw_purge(dc: HDC, w: i32, v: &View, pv: &PView) {
    let s = v.scale;
    let p = |x: i32| (x as f32 * s).round() as i32;
    let top = p(if v.history.is_empty(){0}else{editor::HISTORY_H})+p(INPUT_H + PAD);
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    for ((l, t, r, b), _, danger, hot) in &pv.buttons {
        let (rad, l, t, bw, bh) = (8.0 * s, *l as f32, *t as f32, (*r - *l) as f32, (*b - *t) as f32);
        if *danger {
            // the destructive button stays an outline until it is the chosen one
            round_rect(g, l, t, bw, bh, rad, DANGER);
            if !*hot {
                round_rect(g, l + 1.5 * s, t + 1.5 * s, bw - 3.0 * s, bh - 3.0 * s, rad - 1.5 * s, c_bg());
            }
        } else {
            round_rect(g, l, t, bw, bh, rad, if *hot { c_menu_hot() } else { c_menu_bg() });
        }
    }
    GdipDeleteGraphics(g);
    let left = p(58);
    text(dc, v.fonts[F_ICON], pv.glyph.1, RECT { left: p(22), top: top + p(12), right: p(52), bottom: top + p(40) }, pv.glyph.0, DT_SINGLELINE | DT_VCENTER);
    text(dc, v.fonts[F_NAME], pv.title.1, RECT { left, top: top + p(12), right: w - p(22), bottom: top + p(40) }, &pv.title.0, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    text(dc, v.fonts[F_PATH], c_dim(), RECT { left, top: top + p(40), right: w - p(22), bottom: top + p(60) }, &pv.path, DT_SINGLELINE | DT_PATH_ELLIPSIS);
    let mut y = top + p(74);
    for (line, c, small) in &pv.lines {
        let hgt = p(if *small { 18 } else { 22 });
        let (font, indent) = if *small { (v.fonts[F_HINT], p(12)) } else { (v.fonts[F_PATH], 0) };
        text(dc, font, *c, RECT { left: left + indent, top: y, right: w - p(22), bottom: y + hgt }, line, DT_SINGLELINE | DT_VCENTER | DT_PATH_ELLIPSIS);
        y += hgt;
    }
    let bottom = top + p(PANEL_H);
    if !pv.note.is_empty() {
        text(dc, v.fonts[F_HINT], c_faint(), RECT { left: p(22), top: bottom - p(20 + 36 + 30), right: w - p(22), bottom: bottom - p(20 + 36 + 8) }, &pv.note, DT_SINGLELINE | DT_VCENTER | DT_PATH_ELLIPSIS);
    }
    for ((l, t, r, b), label, danger, hot) in &pv.buttons {
        let c = if *danger && *hot { (20, 20, 24) } else if *danger { DANGER } else { c_text() };
        text(dc, v.fonts[F_PATH], c, RECT { left: *l, top: *t, right: *r, bottom: *b }, label, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    }
}


