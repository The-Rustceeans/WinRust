use super::codec::{place_after, replace_all};
use super::{moves, print::print};
use super::session::{enabled as session_enabled, on_session_sync, persist_session, schedule_save, toggle_restore_session};
use super::state::*;
use super::tabs::{WM_SHOW_ME, close_all, close_tab, new_tab, open, open_request, save, switch};
use crate::{gui::*, richedit::*};
use std::path::PathBuf;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::Dialogs::*,
        Shell::{DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
    },
};
use winrust_common::{t, tf};

pub(super) fn ask_find() -> bool {
    let last = FIND.with_borrow(|f| f.0.clone());
    let Some(s) = prompt(main_h(), t!("Найти", "Find", ar: "بحث", tw: "尋找", uk: "Знайти", es: "Buscar", fr: "Rechercher", de: "Suchen", tr: "Bul"), &last) else { return false };
    FIND.with_borrow_mut(|f| f.0 = s);
    true
}

pub(super) fn replace() {
    if !ask_find() {
        return;
    }
    let last = FIND.with_borrow(|f| f.1.clone());
    let Some(with) = prompt(main_h(), t!("Заменить на", "Replace with", ar: "استبدال بـ", tw: "取代為", uk: "Замінити на", es: "Reemplazar por", fr: "Remplacer par", de: "Ersetzen durch", tr: "Yeni metin"), &last) else { return };
    FIND.with_borrow_mut(|f| f.1 = with.clone());
    let e = edit();
    let old = text(e).replace("\r\n", "\n").replace('\r', "\n");
    let (new, n) = replace_all(&old, &FIND.with_borrow(|f| f.0.clone()), &with);
    if n == 0 {
        return info(main_h(), t!("Не найдено", "Not found", ar: "غير موجود", tw: "找不到", uk: "Не знайдено", es: "No encontrado", fr: "Introuvable", de: "Nicht gefunden", tr: "Bulunamadı"));
    }
    if confirm(main_h(), &tf!("Заменить совпадений: {n}?", "Replace {n} matches?", tw: "要取代 {n} 個符合項目嗎？", uk: "Замінити збігів: {n}?", ar: "استبدال {n} تطابقات؟", es: "¿Reemplazar las {n} coincidencias?", fr: "Remplacer {n} occurrences ?", de: "{n} Treffer ersetzen?", tr: "{n} eşleşme değiştirilsin mi?")) {
        let (mut sel, mut view): (CHARRANGE, POINT) = unsafe { std::mem::zeroed() };
        send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
        send(e, EM_GETSCROLLPOS, 0, &mut view as *mut _ as isize);
        // one replacement of everything, so one Ctrl+Z takes it all back
        send(e, EM_SETSEL, 0, -1);
        send(e, EM_REPLACESEL, 1, w(&new).as_ptr() as isize);
        invalidate_place();
        // it leaves the caret after the last letter of the file: back to the place the user was at
        let at = place_after(&old, sel.cpMin as usize, &FIND.with_borrow(|f| f.0.clone()), &with);
        send(e, EM_SETSEL, at, at as isize);
        send(e, EM_SETSCROLLPOS, 0, &view as *const _ as isize);
        send(e, EM_SCROLLCARET, 0, 0);
        titles();
    }
}

pub(super) fn choose_font() {
    let mut lf: LOGFONTW = FACE.with_borrow(|f| *f).unwrap_or_else(|| {
        let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
        unsafe {
            let tmp = crate::gui::font("Consolas", 11);
            GetObjectW(tmp, size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast());
            DeleteObject(tmp);
        }
        lf
    });
    let mut c: CHOOSEFONTW = unsafe { std::mem::zeroed() };
    c.lStructSize = size_of::<CHOOSEFONTW>() as u32;
    c.hwndOwner = main_h();
    c.lpLogFont = &mut lf;
    c.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT;
    if unsafe { ChooseFontW(&mut c) } != 0 && set_editor_font(lf) {
        super::face::keep(&lf);
    }
}

pub(super) fn zoom(step: i32) {
    ZOOM.set(if step == 0 { 100 } else { (ZOOM.get() as i32 + step).clamp(20, 500) as u32 });
    for d in DOCS.with_borrow(Clone::clone) {
        send(d.edit as HWND, EM_SETZOOM, ZOOM.get() as usize, 100);
    }
    status_redraw();
}

/// Ctrl + wheel is our own zoom, not the edit control's: the status line and Ctrl + "+" would not know about that one.
/// The right-click menu is ours too: the control has none.
pub(super) unsafe extern "system" fn wheel_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    const CONTROL: usize = 8; // MK_CONTROL
    if msg == WM_MOUSEWHEEL && wp & CONTROL != 0 {
        zoom(if (wp >> 16) as i16 > 0 { 10 } else { -10 });
        return 0;
    }
    if msg == WM_CONTEXTMENU {
        super::context::open(h, lp);
        return 0;
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

fn sync_view_menu() {
    for (id, on) in [(19, session_enabled()), (28, super::wrap::on())] {
        unsafe { CheckMenuItem(BAR.get() as HMENU, id, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }) };
    }
}

pub(super) fn command(id: usize) {
    match id {
        1 => new_tab(),
        2 => {
            if let Some(p) = open_file(main_h(), "*.txt|*.txt|*.*|*.*|") {
                open(p);
            }
        }
        3 => {
            save(false);
        }
        4 => {
            save(true);
        }
        5 => close_all(),
        6 => {
            if ask_find() {
                moves::search(false);
            }
        }
        7 => moves::search(unsafe { GetKeyState(VK_SHIFT as i32) } < 0), // Shift+F3 comes as F3
        25 => moves::search(true),
        26 => moves::go_to_line(),
        27 => moves::insert_now(),
        8 => {
            send(edit(), EM_SETSEL, 0, -1);
        }
        9 => print(),
        10 => close_tab(),
        29 => super::closed::reopen(),
        11 => {
            send(edit(), EM_UNDO, 0, 0);
        }
        12 => {
            send(edit(), EM_REDO, 0, 0);
        }
        13 => replace(),
        14 => choose_font(),
        15 => zoom(10),
        16 => zoom(-10),
        17 => zoom(0),
        18 => {
            let n = DOCS.with_borrow(Vec::len);
            switch((CUR.get() + 1) % n);
        }
        21..=24 => {
            send(edit(), [WM_CUT, WM_COPY, WM_PASTE, WM_CLEAR][id - 21], 0, 0);
        }
        20 => {
            let n = DOCS.with_borrow(Vec::len);
            switch((CUR.get() + n - 1) % n);
        }
        19 => {
            toggle_restore_session();
            sync_view_menu();
        }
        28 => {
            super::wrap::toggle();
            sync_view_menu();
        }
        _ => {}
    }
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            set_kind(ctl(h, "BUTTON", "+", BS_PUSHBUTTON as u32, 0, 90), KIND_FLAT_STRIP);
            unsafe { SetPropW(h, w("wr-strip").as_ptr(), 1 as HANDLE) };
            menu(h, &[
                (t!("Файл", "File", ar: "ملف", tw: "檔案", uk: "Файл", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya"), &[(1, t!("Новая вкладка\tCtrl+N", "New tab\tCtrl+N", tw: "新增索引標籤\tCtrl+N", uk: "Нова вкладка\tCtrl+N", ar: "علامة تبويب جديدة\tCtrl+N", es: "Nueva pestaña\tCtrl+N", fr: "Nouvel onglet\tCtrl+N", de: "Neuer Tab\tStrg+N", tr: "Yeni sekme\tCtrl+N")), (2, t!("Открыть…\tCtrl+O", "Open…\tCtrl+O", tw: "開啟…\tCtrl+O", uk: "Відкрити…\tCtrl+O", ar: "فتح…\tCtrl+O", es: "Abrir…\tCtrl+O", fr: "Ouvrir…\tCtrl+O", de: "Öffnen…\tStrg+O", tr: "Aç…\tCtrl+O")), (3, t!("Сохранить\tCtrl+S", "Save\tCtrl+S", tw: "儲存\tCtrl+S", uk: "Зберегти\tCtrl+S", ar: "حفظ\tCtrl+S", es: "Guardar\tCtrl+S", fr: "Enregistrer\tCtrl+S", de: "Speichern\tStrg+S", tr: "Kaydet\tCtrl+S")), (4, t!("Сохранить как…\tCtrl+Shift+S", "Save as…\tCtrl+Shift+S", tw: "另存新檔…\tCtrl+Shift+S", uk: "Зберегти як…", ar: "حفظ باسم…\tCtrl+Shift+S", es: "Guardar como…", fr: "Enregistrer sous…\tCtrl+Shift+S", de: "Speichern unter…\tStrg+Umschalt+S", tr: "Farklı kaydet…\tCtrl+Shift+S")), (9, t!("Печать…\tCtrl+P", "Print…\tCtrl+P", tw: "列印…\tCtrl+P", uk: "Друк…\tCtrl+P", ar: "طباعة…\tCtrl+P", es: "Imprimir…\tCtrl+P", fr: "Imprimer…\tCtrl+P", de: "Drucken…\tStrg+P", tr: "Yazdır…\tCtrl+P")), (0, ""), (10, t!("Закрыть вкладку\tCtrl+W", "Close tab\tCtrl+W", tw: "關閉索引標籤\tCtrl+W", uk: "Закрити вкладку\tCtrl+W", ar: "إغلاق علامة التبويب\tCtrl+W", es: "Cerrar pestaña\tCtrl+W", fr: "Fermer l’onglet\tCtrl+W", de: "Tab schließen\tStrg+W", tr: "Sekmeyi kapat\tCtrl+W")),
                    (29, t!("Открыть закрытую вкладку\tCtrl+Shift+T", "Reopen closed tab\tCtrl+Shift+T", ar: "إعادة فتح علامة التبويب المغلقة\tCtrl+Shift+T", ja: "閉じたタブを開く\tCtrl+Shift+T", pt: "Reabrir aba fechada\tCtrl+Shift+T", zh: "重新打开关闭的标签页\tCtrl+Shift+T", tw: "重新開啟關閉的索引標籤\tCtrl+Shift+T", uk: "Відкрити закриту вкладку\tCtrl+Shift+T", es: "Reabrir pestaña cerrada\tCtrl+Shift+T", fr: "Rouvrir l’onglet fermé\tCtrl+Shift+T", de: "Geschlossenen Tab wieder öffnen\tStrg+Umschalt+T", tr: "Kapatılan sekmeyi yeniden aç\tCtrl+Shift+T")), (5, t!("Выход", "Exit", tw: "結束", uk: "Вихід", ar: "خروج", es: "Salir", fr: "Quitter", de: "Beenden", tr: "Çıkış"))]),
                (t!("Правка", "Edit", ar: "تحرير", tw: "編輯", uk: "Редагування", es: "Editar", fr: "Édition", de: "Bearbeiten", tr: "Düzen"), &[(11, t!("Отменить\tCtrl+Z", "Undo\tCtrl+Z", tw: "復原\tCtrl+Z", uk: "Скасувати\tCtrl+Z", ar: "تراجع\tCtrl+Z", es: "Deshacer\tCtrl+Z", fr: "Annuler\tCtrl+Z", de: "Rückgängig\tStrg+Z", tr: "Geri al\tCtrl+Z")), (12, t!("Повторить\tCtrl+Y", "Redo\tCtrl+Y", tw: "重做\tCtrl+Y", uk: "Повторити\tCtrl+Y", ar: "إعادة\tCtrl+Y", es: "Rehacer\tCtrl+Y", fr: "Rétablir\tCtrl+Y", de: "Wiederholen\tStrg+Y", tr: "Yinele\tCtrl+Y")), (0, ""),
                    (21, t!("Вырезать\tCtrl+X", "Cut\tCtrl+X", ja: "切り取り\tCtrl+X", pt: "Recortar\tCtrl+X", zh: "剪切\tCtrl+X", tw: "剪下\tCtrl+X", uk: "Вирізати\tCtrl+X", ar: "قص\tCtrl+X", es: "Cortar\tCtrl+X", fr: "Couper\tCtrl+X", de: "Ausschneiden\tStrg+X", tr: "Kes\tCtrl+X")),
                    (22, t!("Копировать\tCtrl+C", "Copy\tCtrl+C", ar: "نسخ\tCtrl+C", ja: "コピー\tCtrl+C", pt: "Copiar\tCtrl+C", zh: "复制\tCtrl+C", tw: "複製\tCtrl+C", uk: "Копіювати\tCtrl+C", es: "Copiar\tCtrl+C", fr: "Copier\tCtrl+C", de: "Kopieren\tStrg+C", tr: "Kopyala\tCtrl+C")),
                    (23, t!("Вставить\tCtrl+V", "Paste\tCtrl+V", ja: "貼り付け\tCtrl+V", pt: "Colar\tCtrl+V", zh: "粘贴\tCtrl+V", tw: "貼上\tCtrl+V", uk: "Вставити\tCtrl+V", ar: "لصق\tCtrl+V", es: "Pegar\tCtrl+V", fr: "Coller\tCtrl+V", de: "Einfügen\tStrg+V", tr: "Yapıştır\tCtrl+V")),
                    (24, t!("Удалить\tDel", "Delete\tDel", ja: "削除\tDel", pt: "Excluir\tDel", zh: "删除\tDel", tw: "刪除\tDel", uk: "Видалити\tDel", ar: "حذف\tDel", es: "Eliminar\tSupr", fr: "Supprimer\tSuppr", de: "Löschen\tEntf", tr: "Sil\tDel")),
                    (0, ""), (6, t!("Найти…\tCtrl+F", "Find…\tCtrl+F", tw: "尋找…\tCtrl+F", uk: "Знайти…\tCtrl+F", ar: "بحث…\tCtrl+F", es: "Buscar…\tCtrl+F", fr: "Rechercher…\tCtrl+F", de: "Suchen…\tStrg+F", tr: "Bul…\tCtrl+F")), (7, t!("Найти далее\tF3", "Find next\tF3", tw: "找下一個\tF3", uk: "Знайти далі\tF3", ar: "البحث عن التالي\tF3", es: "Buscar siguiente\tF3", fr: "Rechercher le suivant\tF3", de: "Weitersuchen\tF3", tr: "Sonrakini bul\tF3")), (25, t!("Найти ранее\tShift+F3", "Find previous\tShift+F3", ja: "前を検索\tShift+F3", pt: "Localizar anterior\tShift+F3", zh: "查找上一个\tShift+F3", tw: "找上一個\tShift+F3", uk: "Знайти раніше\tShift+F3", ar: "البحث عن السابق\tShift+F3", es: "Buscar anterior\tMayús+F3", fr: "Rechercher le précédent\tShift+F3", de: "Vorheriges suchen\tUmschalt+F3", tr: "Öncekini bul\tShift+F3")), (13, t!("Заменить…\tCtrl+H", "Replace…\tCtrl+H", tw: "取代…\tCtrl+H", uk: "Замінити…\tCtrl+H", ar: "استبدال…\tCtrl+H", es: "Reemplazar…\tCtrl+H", fr: "Remplacer…\tCtrl+H", de: "Ersetzen…\tStrg+H", tr: "Değiştir…\tCtrl+H")), (26, t!("Перейти к строке…\tCtrl+G", "Go to line…\tCtrl+G", ja: "行へ移動…\tCtrl+G", pt: "Ir para a linha…\tCtrl+G", zh: "转到行…\tCtrl+G", tw: "移至行…\tCtrl+G", uk: "Перейти до рядка…\tCtrl+G", ar: "الانتقال إلى سطر…\tCtrl+G", es: "Ir a la línea…\tCtrl+G", fr: "Atteindre la ligne…\tCtrl+G", de: "Gehe zu Zeile…\tStrg+G", tr: "Satıra git…\tCtrl+G")), (8, t!("Выделить всё\tCtrl+A", "Select all\tCtrl+A", tw: "全選\tCtrl+A", uk: "Виділити все\tCtrl+A", ar: "تحديد الكل\tCtrl+A", es: "Seleccionar todo\tCtrl+A", fr: "Tout sélectionner\tCtrl+A", de: "Alles auswählen\tStrg+A", tr: "Tümünü seç\tCtrl+A")),
                    (27, t!("Время и дата\tF5", "Time and date\tF5", ja: "日付と時刻\tF5", pt: "Hora e data\tF5", zh: "时间/日期\tF5", tw: "時間/日期\tF5", uk: "Час і дата\tF5", ar: "الوقت والتاريخ\tF5", es: "Hora y fecha\tF5", fr: "Heure et date\tF5", de: "Uhrzeit und Datum\tF5", tr: "Saat ve tarih\tF5"))]),
                (t!("Вид", "View", ar: "عرض", tw: "檢視", uk: "Вигляд", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm"), &[(14, t!("Шрифт…", "Font…", tw: "字型…", uk: "Шрифт…", ar: "الخط…", es: "Fuente…", fr: "Police…", de: "Schriftart…", tr: "Yazı tipi…")), (15, t!("Крупнее\tCtrl++", "Zoom in\tCtrl++", tw: "放大\tCtrl++", uk: "Збільшити\tCtrl++", ar: "تكبير\tCtrl++", es: "Acercar\tCtrl++", fr: "Zoom avant\tCtrl++", de: "Vergrößern\tStrg++", tr: "Yakınlaştır\tCtrl++")), (16, t!("Мельче\tCtrl+-", "Zoom out\tCtrl+-", tw: "縮小\tCtrl+-", uk: "Зменшити\tCtrl+-", ar: "تصغير\tCtrl+-", es: "Alejar\tCtrl+-", fr: "Zoom arrière\tCtrl+-", de: "Verkleinern\tStrg+-", tr: "Uzaklaştır\tCtrl+-")), (17, t!("Обычный размер\tCtrl+0", "Reset zoom\tCtrl+0", tw: "重設縮放\tCtrl+0", uk: "Звичайний розмір\tCtrl+0", ar: "إعادة تعيين التكبير\tCtrl+0", es: "Restablecer zoom\tCtrl+0", fr: "Zoom par défaut\tCtrl+0", de: "Zoom zurücksetzen\tStrg+0", tr: "Yakınlaştırmayı sıfırla\tCtrl+0")), (28, t!("Перенос по словам", "Word wrap", ja: "右端で折り返す", pt: "Quebra automática de linha", zh: "自动换行", tw: "自動換行", uk: "Перенос по словах", ar: "التفاف النص", es: "Ajuste de línea", fr: "Retour automatique à la ligne", de: "Zeilenumbruch", tr: "Sözcük kaydır")),
                    (0, ""), (19, t!("Восстанавливать предыдущую сессию", "Restore previous session", tw: "還原上一次的工作階段", uk: "Відновлювати попередню сесію", ar: "استعادة الجلسة السابقة", es: "Restaurar sesión anterior", fr: "Rouvrir la session précédente", de: "Letzte Sitzung wiederherstellen", tr: "Önceki oturumu geri yükle"))]),
            ]);
            // the menus open from buttons under the tabs, not from a bar above them
            unsafe {
                BAR.set(GetMenu(h) as isize);
                crate::theme::mark_checkable_menu(GetSubMenu(BAR.get() as HMENU, 2));
                SetMenu(h, std::ptr::null_mut());
            }
            sync_view_menu();
            for (i, name) in [t!("Файл", "File", ar: "ملف", tw: "檔案", uk: "Файл", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya"), t!("Правка", "Edit", ar: "تحرير", tw: "編輯", uk: "Редагування", es: "Editar", fr: "Édition", de: "Bearbeiten", tr: "Düzen"), t!("Вид", "View", ar: "عرض", tw: "檢視", uk: "Вигляд", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm")].into_iter().enumerate() {
                set_kind(ctl(h, "BUTTON", name, BS_PUSHBUTTON as u32, 0, MENUS + i), KIND_FLAT);
            }
            unsafe { DragAcceptFiles(h, 1) };
        }
        WM_SIZE => layout(),
        WM_PAINT => paint(h),
        WM_NOTIFY if unsafe { (*(lp as *const NMHDR)).code } == RE_SELCHANGE => status_redraw(),
        WM_SETFOCUS if DOCS.with_borrow(|d| !d.is_empty()) => {
            unsafe { SetFocus(edit()) };
        }
        WM_COMMAND if lp != 0 => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            if code == EN_CHANGE && id == 1 {
                invalidate_place();
                DOCS.with_borrow_mut(|all| if let Some(d) = all.iter_mut().find(|d| d.edit == lp) { d.text_id = 0; });
                titles();
                schedule_save();
            } else if code == BN_CLICKED && id == 90 {
                new_tab();
            } else if code == BN_CLICKED && (MENUS..MENUS + 3).contains(&id) {
                if id == MENUS + 2 {
                    sync_view_menu();
                }
                drop_menu(id - MENUS);
            } else if code == BN_CLICKED {
                if let Some(i) = DOCS.with_borrow(|d| d.iter().position(|d| d.tab == lp)) {
                    // the cross at the tab's right end closes it
                    let mut at = POINT { x: 0, y: 0 };
                    unsafe {
                        GetCursorPos(&mut at);
                        ScreenToClient(lp as HWND, &mut at);
                    }
                    let width = client(lp as HWND).0;
                    let cross = crate::theme::tab_cross(width, i == CUR.get()); // before it becomes the current one
                    switch(i);
                    if cross && at.x > width - px(30) {
                        close_tab();
                    }
                }
            }
        }
        WM_COMMAND => command(wp & 0xffff),
        // sent while the button still handles the press: the tab goes once that is over
        WM_PARENTNOTIFY if wp as u32 & 0xffff == WM_MBUTTONDOWN => if let Some(tab) = super::closed::tab_under(h, lp) {
            unsafe { PostMessageW(h, WM_CLOSE_TAB, tab as usize, 0) };
        },
        WM_CLOSE_TAB => super::closed::close(wp as isize),
        WM_COPYDATA => return open_request(h, lp),
        WM_SHOW_ME => winrust_common::fg::force_restore(h),
        WM_SESSION_SYNC => on_session_sync(wp != 0),
        WM_DROPFILES => {
            let mut b = vec![0u16; 32768];
            let drop = wp as HDROP;
            let count = unsafe { DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) };
            let files: Vec<PathBuf> = (0..count)
                .filter_map(|i| (unsafe { DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32) } > 0).then(|| from_w(&b).into()))
                .collect();
            unsafe { DragFinish(drop) };
            files.into_iter().for_each(open);
        }
        WM_TIMER if wp == SAVE_TIMER => {
            unsafe { KillTimer(h, SAVE_TIMER) };
            persist_session();
        }
        WM_CLOSE => close_all(),
        WM_QUERYENDSESSION => {
            if OWNS_SESSION.get() && session_enabled() {
                unsafe { KillTimer(h, SAVE_TIMER) };
                if persist_session() {
                    return 1;
                }
            }
            return DOCS.with_borrow(|d| d.clone()).iter().all(|d| !modified(d.edit as HWND)) as LRESULT;
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        WM_NCDESTROY => {
            // Every child RichEdit is already destroyed here, so deleting the shared editor font is safe.
            drop_editor_font();
            invalidate_place();
            DOCS.with_borrow_mut(Vec::clear);
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
