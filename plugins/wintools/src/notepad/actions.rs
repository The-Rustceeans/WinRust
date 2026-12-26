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
    let last = moves::selected_words(edit()).unwrap_or_else(|| FIND.with_borrow(|f| f.0.clone()));
    let Some(s) = prompt(main_h(), t!("Найти", "Find", ar: "بحث", ja: "検索", pt: "Localizar", zh: "查找", cs: "Najít", ko: "찾기", tw: "尋找", uk: "Знайти", es: "Buscar", fr: "Rechercher", de: "Suchen", tr: "Bul", it: "Trova"), &last) else { return false };
    FIND.with_borrow_mut(|f| f.0 = s);
    true
}
pub(super) fn replace() {
    if !ask_find() {
        return;
    }
    let last = FIND.with_borrow(|f| f.1.clone());
    let Some(with) = prompt(main_h(), t!("Заменить на", "Replace with", ar: "استبدال بـ", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", cs: "Nahradit za", ko: "바꿀 내용", tw: "取代為", uk: "Замінити на", es: "Reemplazar por", fr: "Remplacer par", de: "Ersetzen durch", tr: "Yeni metin", it: "Sostituisci con"), &last) else { return };
    FIND.with_borrow_mut(|f| f.1 = with.clone());
    let e = edit();
    let old = text(e).replace("\r\n", "\n").replace('\r', "\n");
    let (new, n) = replace_all(&old, &FIND.with_borrow(|f| f.0.clone()), &with, CASE.get());
    if n == 0 {
        return info(main_h(), t!("Не найдено", "Not found", ar: "غير موجود", ja: "見つかりませんでした", pt: "Não encontrado", zh: "未找到", cs: "Nenalezeno", ko: "찾을 수 없음", tw: "找不到", uk: "Не знайдено", es: "No encontrado", fr: "Introuvable", de: "Nicht gefunden", tr: "Bulunamadı", it: "Non trovato"));
    }
    if confirm(main_h(), &tf!("Заменить совпадений: {n}?", "Replace {n} matches?", ja: "{n} 件の一致を置換しますか?", pt: "Substituir {n} ocorrências?", zh: "替换 {n} 个匹配项？", cs: "Nahradit {n} výskytů?", ko: "{n}개의 일치 항목을 바꾸시겠습니까?", tw: "要取代 {n} 個符合項目嗎？", uk: "Замінити збігів: {n}?", ar: "استبدال {n} تطابقات؟", es: "¿Reemplazar las {n} coincidencias?", fr: "Remplacer {n} occurrences ?", de: "{n} Treffer ersetzen?", tr: "{n} eşleşme değiştirilsin mi?", it: "Sostituire {n} occorrenze?")) {
        let (mut sel, mut view): (CHARRANGE, POINT) = unsafe { std::mem::zeroed() };
        send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
        send(e, EM_GETSCROLLPOS, 0, &mut view as *mut _ as isize);
        // one replacement of everything, so one Ctrl+Z takes it all back
        send(e, EM_SETSEL, 0, -1);
        send(e, EM_REPLACESEL, 1, w(&new).as_ptr() as isize);
        invalidate_place();
        // it leaves the caret after the last letter of the file: back to the place the user was at
        let at = place_after(&old, sel.cpMin as usize, &FIND.with_borrow(|f| f.0.clone()), &with, CASE.get());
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
    for (id, on) in [(19, session_enabled()), (28, super::wrap::on()), (30, CASE.get())] {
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
        3 => { save(false); }
        4 => { save(true); }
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
        8 => { send(edit(), EM_SETSEL, 0, -1); }
        9 => print(),
        10 => close_tab(CUR.get()),
        11 => { send(edit(), EM_UNDO, 0, 0); }
        12 => { send(edit(), EM_REDO, 0, 0); }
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
        30 => {
            CASE.set(!CASE.get());
            sync_view_menu();
        }
        28 => {
            super::wrap::toggle();
            sync_view_menu();
        }
        _ => {}
    }
}

pub(super) const WM_CLOSE_TAB: u32 = WM_APP + 23;

fn tab_index(tab: isize) -> Option<usize> {
    DOCS.with_borrow(|d| d.iter().position(|d| d.tab == tab))
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            set_kind(ctl(h, "BUTTON", "+", BS_PUSHBUTTON as u32, 0, 90), KIND_FLAT_STRIP);
            unsafe { SetPropW(h, w("wr-strip").as_ptr(), 1 as HANDLE) };
            menu(h, &[
                (t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", cs: "Soubor", ko: "파일", tw: "檔案", uk: "Файл", ar: "ملف", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya", it: "File"), &[(1, t!("Новая вкладка\tCtrl+N", "New tab\tCtrl+N", ja: "新しいタブ\tCtrl+N", pt: "Nova guia\tCtrl+N", zh: "新建标签页\tCtrl+N", cs: "Nová karta\tCtrl+N", ko: "새 탭\tCtrl+N", tw: "新增索引標籤\tCtrl+N", uk: "Нова вкладка\tCtrl+N", ar: "علامة تبويب جديدة\tCtrl+N", es: "Nueva pestaña\tCtrl+N", fr: "Nouvel onglet\tCtrl+N", de: "Neuer Tab\tStrg+N", tr: "Yeni sekme\tCtrl+N", it: "Nuova scheda\tCtrl+N")), (2, t!("Открыть…\tCtrl+O", "Open…\tCtrl+O", ja: "開く…\tCtrl+O", pt: "Abrir…\tCtrl+O", zh: "打开…\tCtrl+O", cs: "Otevřít…\tCtrl+O", ko: "열기…\tCtrl+O", tw: "開啟…\tCtrl+O", uk: "Відкрити…\tCtrl+O", ar: "فتح…\tCtrl+O", es: "Abrir…\tCtrl+O", fr: "Ouvrir…\tCtrl+O", de: "Öffnen…\tStrg+O", tr: "Aç…\tCtrl+O", it: "Apri…\tCtrl+O")), (3, t!("Сохранить\tCtrl+S", "Save\tCtrl+S", ja: "保存\tCtrl+S", pt: "Salvar\tCtrl+S", zh: "保存\tCtrl+S", cs: "Uložit\tCtrl+S", ko: "저장\tCtrl+S", tw: "儲存\tCtrl+S", uk: "Зберегти\tCtrl+S", ar: "حفظ\tCtrl+S", es: "Guardar\tCtrl+S", fr: "Enregistrer\tCtrl+S", de: "Speichern\tStrg+S", tr: "Kaydet\tCtrl+S", it: "Salva\tCtrl+S")), (4, t!("Сохранить как…\tCtrl+Shift+S", "Save as…\tCtrl+Shift+S", ja: "名前を付けて保存…\tCtrl+Shift+S", pt: "Salvar como…\tCtrl+Shift+S", zh: "另存为…\tCtrl+Shift+S", cs: "Uložit jako…\tCtrl+Shift+S", ko: "다른 이름으로 저장…\tCtrl+Shift+S", tw: "另存新檔…\tCtrl+Shift+S", uk: "Зберегти як…", ar: "حفظ باسم…\tCtrl+Shift+S", es: "Guardar como…", fr: "Enregistrer sous…\tCtrl+Shift+S", de: "Speichern unter…\tStrg+Umschalt+S", tr: "Farklı kaydet…\tCtrl+Shift+S", it: "Salva con nome…\tCtrl+Shift+S")), (9, t!("Печать…\tCtrl+P", "Print…\tCtrl+P", ja: "印刷…\tCtrl+P", pt: "Imprimir…\tCtrl+P", zh: "打印…\tCtrl+P", cs: "Tisk…\tCtrl+P", ko: "인쇄…\tCtrl+P", tw: "列印…\tCtrl+P", uk: "Друк…\tCtrl+P", ar: "طباعة…\tCtrl+P", es: "Imprimir…\tCtrl+P", fr: "Imprimer…\tCtrl+P", de: "Drucken…\tStrg+P", tr: "Yazdır…\tCtrl+P", it: "Stampa…\tCtrl+P")), (0, ""), (10, t!("Закрыть вкладку\tCtrl+W", "Close tab\tCtrl+W", ja: "タブを閉じる\tCtrl+W", pt: "Fechar guia\tCtrl+W", zh: "关闭标签页\tCtrl+W", cs: "Zavřít kartu\tCtrl+W", ko: "탭 닫기\tCtrl+W", tw: "關閉索引標籤\tCtrl+W", uk: "Закрити вкладку\tCtrl+W", ar: "إغلاق علامة التبويب\tCtrl+W", es: "Cerrar pestaña\tCtrl+W", fr: "Fermer l’onglet\tCtrl+W", de: "Tab schließen\tStrg+W", tr: "Sekmeyi kapat\tCtrl+W", it: "Chiudi scheda\tCtrl+W")), (5, t!("Выход", "Exit", ja: "終了", pt: "Sair", zh: "退出", cs: "Ukončit", ko: "끝내기", tw: "結束", uk: "Вихід", ar: "خروج", es: "Salir", fr: "Quitter", de: "Beenden", tr: "Çıkış", it: "Esci"))]),
                (t!("Правка", "Edit", ja: "編集", pt: "Editar", zh: "编辑", cs: "Úpravy", ko: "편집", tw: "編輯", uk: "Редагування", ar: "تحرير", es: "Editar", fr: "Édition", de: "Bearbeiten", tr: "Düzen", it: "Modifica"), &[(11, t!("Отменить\tCtrl+Z", "Undo\tCtrl+Z", ja: "元に戻す\tCtrl+Z", pt: "Desfazer\tCtrl+Z", zh: "撤销\tCtrl+Z", cs: "Zpět\tCtrl+Z", ko: "실행 취소\tCtrl+Z", tw: "復原\tCtrl+Z", uk: "Скасувати\tCtrl+Z", ar: "تراجع\tCtrl+Z", es: "Deshacer\tCtrl+Z", fr: "Annuler\tCtrl+Z", de: "Rückgängig\tStrg+Z", tr: "Geri al\tCtrl+Z", it: "Annulla\tCtrl+Z")), (12, t!("Повторить\tCtrl+Y", "Redo\tCtrl+Y", ja: "やり直し\tCtrl+Y", pt: "Refazer\tCtrl+Y", zh: "重做\tCtrl+Y", cs: "Znovu\tCtrl+Y", ko: "다시 실행\tCtrl+Y", tw: "重做\tCtrl+Y", uk: "Повторити\tCtrl+Y", ar: "إعادة\tCtrl+Y", es: "Rehacer\tCtrl+Y", fr: "Rétablir\tCtrl+Y", de: "Wiederholen\tStrg+Y", tr: "Yinele\tCtrl+Y", it: "Ripeti\tCtrl+Y")), (0, ""),
                    (21, t!("Вырезать\tCtrl+X", "Cut\tCtrl+X", ja: "切り取り\tCtrl+X", pt: "Recortar\tCtrl+X", zh: "剪切\tCtrl+X", cs: "Vyjmout\tCtrl+X", ko: "잘라내기\tCtrl+X", tw: "剪下\tCtrl+X", uk: "Вирізати\tCtrl+X", ar: "قص\tCtrl+X", es: "Cortar\tCtrl+X", fr: "Couper\tCtrl+X", de: "Ausschneiden\tStrg+X", tr: "Kes\tCtrl+X", it: "Taglia\tCtrl+X")),
                    (22, t!("Копировать\tCtrl+C", "Copy\tCtrl+C", ja: "コピー\tCtrl+C", pt: "Copiar\tCtrl+C", zh: "复制\tCtrl+C", cs: "Kopírovat\tCtrl+C", ko: "복사\tCtrl+C", tw: "複製\tCtrl+C", uk: "Копіювати\tCtrl+C", ar: "نسخ\tCtrl+C", es: "Copiar\tCtrl+C", fr: "Copier\tCtrl+C", de: "Kopieren\tStrg+C", tr: "Kopyala\tCtrl+C", it: "Copia\tCtrl+C")),
                    (23, t!("Вставить\tCtrl+V", "Paste\tCtrl+V", ja: "貼り付け\tCtrl+V", pt: "Colar\tCtrl+V", zh: "粘贴\tCtrl+V", cs: "Vložit\tCtrl+V", ko: "붙여넣기\tCtrl+V", tw: "貼上\tCtrl+V", uk: "Вставити\tCtrl+V", ar: "لصق\tCtrl+V", es: "Pegar\tCtrl+V", fr: "Coller\tCtrl+V", de: "Einfügen\tStrg+V", tr: "Yapıştır\tCtrl+V", it: "Incolla\tCtrl+V")),
                    (24, t!("Удалить\tDel", "Delete\tDel", ja: "削除\tDel", pt: "Excluir\tDel", zh: "删除\tDel", cs: "Odstranit\tDel", ko: "삭제\tDel", tw: "刪除\tDel", uk: "Видалити\tDel", ar: "حذف\tDel", es: "Eliminar\tSupr", fr: "Supprimer\tSuppr", de: "Löschen\tEntf", tr: "Sil\tDel", it: "Elimina\tDel")),
                    (0, ""), (6, t!("Найти…\tCtrl+F", "Find…\tCtrl+F", ja: "検索…\tCtrl+F", pt: "Localizar…\tCtrl+F", zh: "查找…\tCtrl+F", cs: "Najít…\tCtrl+F", ko: "찾기…\tCtrl+F", tw: "尋找…\tCtrl+F", uk: "Знайти…\tCtrl+F", ar: "بحث…\tCtrl+F", es: "Buscar…\tCtrl+F", fr: "Rechercher…\tCtrl+F", de: "Suchen…\tStrg+F", tr: "Bul…\tCtrl+F", it: "Trova…\tCtrl+F")), (7, t!("Найти далее\tF3", "Find next\tF3", ja: "次を検索\tF3", pt: "Localizar próxima\tF3", zh: "查找下一个\tF3", cs: "Najít další\tF3", ko: "다음 찾기\tF3", tw: "找下一個\tF3", uk: "Знайти далі\tF3", ar: "البحث عن التالي\tF3", es: "Buscar siguiente\tF3", fr: "Rechercher le suivant\tF3", de: "Weitersuchen\tF3", tr: "Sonrakini bul\tF3", it: "Trova successivo\tF3")), (25, t!("Найти ранее\tShift+F3", "Find previous\tShift+F3", ja: "前を検索\tShift+F3", pt: "Localizar anterior\tShift+F3", zh: "查找上一个\tShift+F3", cs: "Najít předchozí\tShift+F3", ko: "이전 찾기\tShift+F3", tw: "找上一個\tShift+F3", uk: "Знайти раніше\tShift+F3", ar: "البحث عن السابق\tShift+F3", es: "Buscar anterior\tMayús+F3", fr: "Rechercher le précédent\tShift+F3", de: "Vorheriges suchen\tUmschalt+F3", tr: "Öncekini bul\tShift+F3", it: "Trova precedente\tShift+F3")), (13, t!("Заменить…\tCtrl+H", "Replace…\tCtrl+H", ja: "置換…\tCtrl+H", pt: "Substituir…\tCtrl+H", zh: "替换…\tCtrl+H", cs: "Nahradit…\tCtrl+H", ko: "바꾸기…\tCtrl+H", tw: "取代…\tCtrl+H", uk: "Замінити…\tCtrl+H", ar: "استبدال…\tCtrl+H", es: "Reemplazar…\tCtrl+H", fr: "Remplacer…\tCtrl+H", de: "Ersetzen…\tStrg+H", tr: "Değiştir…\tCtrl+H", it: "Sostituisci…\tCtrl+H")), (30, t!("Учитывать регистр", "Match case", ja: "大文字と小文字を区別する", pt: "Diferenciar maiúsculas de minúsculas", zh: "区分大小写", ar: "مطابقة حالة الأحرف", es: "Coincidir mayúsculas y minúsculas", de: "Groß-/Kleinschreibung beachten", fr: "Respecter la casse", tr: "Büyük/küçük harf eşleştir", tw: "大小寫須相符", uk: "Враховувати регістр", it: "Maiuscole/minuscole")), (26, t!("Перейти к строке…\tCtrl+G", "Go to line…\tCtrl+G", ja: "行へ移動…\tCtrl+G", pt: "Ir para a linha…\tCtrl+G", zh: "转到行…\tCtrl+G", cs: "Přejít na řádek…\tCtrl+G", ko: "줄 이동…\tCtrl+G", tw: "移至行…\tCtrl+G", uk: "Перейти до рядка…\tCtrl+G", ar: "الانتقال إلى سطر…\tCtrl+G", es: "Ir a la línea…\tCtrl+G", fr: "Atteindre la ligne…\tCtrl+G", de: "Gehe zu Zeile…\tStrg+G", tr: "Satıra git…\tCtrl+G", it: "Vai alla riga…\tCtrl+G")), (8, t!("Выделить всё\tCtrl+A", "Select all\tCtrl+A", ja: "すべて選択\tCtrl+A", pt: "Selecionar tudo\tCtrl+A", zh: "全选\tCtrl+A", cs: "Vybrat vše\tCtrl+A", ko: "모두 선택\tCtrl+A", tw: "全選\tCtrl+A", uk: "Виділити все\tCtrl+A", ar: "تحديد الكل\tCtrl+A", es: "Seleccionar todo\tCtrl+A", fr: "Tout sélectionner\tCtrl+A", de: "Alles auswählen\tStrg+A", tr: "Tümünü seç\tCtrl+A", it: "Seleziona tutto\tCtrl+A")),
                    (27, t!("Время и дата\tF5", "Time and date\tF5", ja: "日付と時刻\tF5", pt: "Hora e data\tF5", zh: "时间/日期\tF5", cs: "Čas a datum\tF5", ko: "시간/날짜\tF5", tw: "時間/日期\tF5", uk: "Час і дата\tF5", ar: "الوقت والتاريخ\tF5", es: "Hora y fecha\tF5", fr: "Heure et date\tF5", de: "Uhrzeit und Datum\tF5", tr: "Saat ve tarih\tF5", it: "Ora e data\tF5"))]),
                (t!("Вид", "View", ja: "表示", pt: "Exibir", zh: "查看", cs: "Zobrazení", ko: "보기", tw: "檢視", uk: "Вигляд", ar: "عرض", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm", it: "Visualizza"), &[(14, t!("Шрифт…", "Font…", ja: "フォント…", pt: "Fonte…", zh: "字体…", cs: "Písmo…", ko: "글꼴…", tw: "字型…", uk: "Шрифт…", ar: "الخط…", es: "Fuente…", fr: "Police…", de: "Schriftart…", tr: "Yazı tipi…", it: "Carattere…")), (15, t!("Крупнее\tCtrl++", "Zoom in\tCtrl++", ja: "拡大\tCtrl++", pt: "Ampliar\tCtrl++", zh: "放大\tCtrl++", cs: "Přiblížit\tCtrl++", ko: "확대\tCtrl++", tw: "放大\tCtrl++", uk: "Збільшити\tCtrl++", ar: "تكبير\tCtrl++", es: "Acercar\tCtrl++", fr: "Zoom avant\tCtrl++", de: "Vergrößern\tStrg++", tr: "Yakınlaştır\tCtrl++", it: "Zoom avanti\tCtrl++")), (16, t!("Мельче\tCtrl+-", "Zoom out\tCtrl+-", ja: "縮小\tCtrl+-", pt: "Reduzir\tCtrl+-", zh: "缩小\tCtrl+-", cs: "Oddálit\tCtrl+-", ko: "축소\tCtrl+-", tw: "縮小\tCtrl+-", uk: "Зменшити\tCtrl+-", ar: "تصغير\tCtrl+-", es: "Alejar\tCtrl+-", fr: "Zoom arrière\tCtrl+-", de: "Verkleinern\tStrg+-", tr: "Uzaklaştır\tCtrl+-", it: "Zoom indietro\tCtrl+-")), (17, t!("Обычный размер\tCtrl+0", "Reset zoom\tCtrl+0", ja: "ズームをリセット\tCtrl+0", pt: "Restaurar zoom\tCtrl+0", zh: "重置缩放\tCtrl+0", cs: "Výchozí přiblížení\tCtrl+0", ko: "확대/축소 재설정\tCtrl+0", tw: "重設縮放\tCtrl+0", uk: "Звичайний розмір\tCtrl+0", ar: "إعادة تعيين التكبير\tCtrl+0", es: "Restablecer zoom\tCtrl+0", fr: "Zoom par défaut\tCtrl+0", de: "Zoom zurücksetzen\tStrg+0", tr: "Yakınlaştırmayı sıfırla\tCtrl+0", it: "Reimposta zoom\tCtrl+0")), (28, t!("Перенос по словам", "Word wrap", ja: "右端で折り返す", pt: "Quebra automática de linha", zh: "自动换行", cs: "Zalamování řádků", ko: "자동 줄 바꿈", tw: "自動換行", uk: "Перенос по словах", ar: "التفاف النص", es: "Ajuste de línea", fr: "Retour automatique à la ligne", de: "Zeilenumbruch", tr: "Sözcük kaydır", it: "A capo automatico")),
                    (0, ""), (19, t!("Восстанавливать предыдущую сессию", "Restore previous session", ja: "前回のセッションを復元", pt: "Restaurar sessão anterior", zh: "恢复上次会话", cs: "Obnovit předchozí relaci", ko: "이전 세션 복원", tw: "還原上一次的工作階段", uk: "Відновлювати попередню сесію", ar: "استعادة الجلسة السابقة", es: "Restaurar sesión anterior", fr: "Rouvrir la session précédente", de: "Letzte Sitzung wiederherstellen", tr: "Önceki oturumu geri yükle", it: "Ripristina la sessione precedente"))]),
            ]);
            // the menus open from buttons under the tabs, not from a bar above them
            unsafe {
                BAR.set(GetMenu(h) as isize);
                for i in [1, 2] {
                    crate::theme::mark_checkable_menu(GetSubMenu(BAR.get() as HMENU, i));
                }
                SetMenu(h, std::ptr::null_mut());
            }
            sync_view_menu();
            for (i, name) in [t!("Файл", "File", ar: "ملف", ja: "ファイル", pt: "Arquivo", zh: "文件", cs: "Soubor", ko: "파일", tw: "檔案", uk: "Файл", ar: "ملف", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya", it: "File"), t!("Правка", "Edit", ar: "تحرير", ja: "編集", pt: "Editar", zh: "编辑", cs: "Úpravy", ko: "편집", tw: "編輯", uk: "Редагування", ar: "تحرير", es: "Editar", fr: "Édition", de: "Bearbeiten", tr: "Düzen", it: "Modifica"), t!("Вид", "View", ar: "عرض", ja: "表示", pt: "Exibir", zh: "查看", cs: "Zobrazení", ko: "보기", tw: "檢視", uk: "Вигляд", ar: "عرض", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm", it: "Visualizza")].into_iter().enumerate() {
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
        WM_COMMAND if lp != 0 && wp & 0xffff == 1 && (wp >> 16) as u32 == EN_CHANGE => {
            invalidate_place();
            DOCS.with_borrow_mut(|all| if let Some(d) = all.iter_mut().find(|d| d.edit == lp) { d.text_id = 0; });
            titles();
            schedule_save();
        }
        // A modal prompt pumps queued messages. Its answer must still apply to the same document.
        WM_COMMAND | WM_CLOSE_TAB | WM_CLOSE | WM_DROPFILES | WM_PARENTNOTIFY if unsafe { IsWindowEnabled(h) } == 0 => {
            if msg == WM_DROPFILES {
                unsafe { DragFinish(wp as HDROP) };
            }
        }
        WM_COMMAND if lp != 0 => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            if code == BN_CLICKED && id == 90 {
                new_tab();
            } else if code == BN_CLICKED && (MENUS..MENUS + 3).contains(&id) {
                if id == MENUS + 2 {
                    sync_view_menu();
                }
                drop_menu(id - MENUS);
            } else if code == BN_CLICKED {
                if let Some(i) = tab_index(lp) {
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
                        close_tab(i);
                    }
                }
            }
        }
        WM_COMMAND => command(wp & 0xffff),
        WM_PARENTNOTIFY if wp as u32 & 0xffff == WM_MBUTTONDOWN => {
            let (x, y) = crate::draw::point(lp);
            let hit = unsafe { ChildWindowFromPointEx(h, POINT { x, y }, CWP_SKIPINVISIBLE) } as isize;
            if tab_index(hit).is_some() {
                // Let the button finish handling the press before destroying it.
                unsafe { PostMessageW(h, WM_CLOSE_TAB, hit as usize, 0) };
            }
        }
        WM_CLOSE_TAB => {
            if let Some(i) = tab_index(wp as isize) {
                close_tab(i);
            }
        }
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
