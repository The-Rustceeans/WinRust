//! rust-explorer --bin: window creation, background reload, commands, and layout.

use super::paint::{buttons, count, inside, matches, rc, search_rect, title};
use super::{window, *};
use crate::{put, warn, SORT_ASC, SORT_COL};
use std::collections::HashSet;
use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::*, Input::KeyboardAndMouse::SetFocus, Shell::*, WindowsAndMessaging::*}};
use winrust_common::{t, tf};

pub fn run() {
    unsafe {
        SORT_COL.store(2, Relaxed); // the header's arrow: newest deletion first
        SORT_ASC.store(false, Relaxed);
        let inst = GetModuleHandleW(ptr::null());
        let cls = w("RxBin");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window::proc), hInstance: inst, lpszClassName: cls.as_ptr(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), hbrBackground: CreateSolidBrush(crate::ui::pal().bg), ..std::mem::zeroed() });
        let p = winrust_common::place::centered(crate::ui::sc(1040), crate::ui::sc(640));
        let h = CreateWindowExW(0, cls.as_ptr(), w(title()).as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, p.x, p.y, p.w, p.h, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
        crate::ui::dark_title(h);
        winrust_common::icons::apply(h, 1);
        crate::ui::show_painted(h, || { ShowWindow(h, SW_SHOWNORMAL); });
        let mut msg: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut msg) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub(super) unsafe fn create(h: HWND) {
    let inst = GetModuleHandleW(ptr::null());
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | LVS_REPORT | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS | LVS_OWNERDATA;
    let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), style, 0, 0, 0, 0, h, ptr::null_mut(), inst, ptr::null());
    put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    let mut fi: SHFILEINFOW = std::mem::zeroed();
    let il = SHGetFileInfoW(w("C:\\").as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON);
    put(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, il as isize);
    let cols = [
        (t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім'я", it: "Nome"), 300),
        (t!("Откуда удалено", "Deleted from", ar: "حُذف من", ja: "元の場所", pt: "Excluído de", zh: "原位置", es: "Eliminado de", de: "Gelöscht aus", fr: "Supprimé de", tr: "Silindiği konum", tw: "原位置", uk: "Звідки видалено", it: "Eliminato da"), 340),
        (t!("Удалено", "Deleted", ar: "تاريخ الحذف", ja: "削除日時", pt: "Excluído em", zh: "删除时间", es: "Eliminado", de: "Gelöscht", fr: "Supprimé", tr: "Silinme tarihi", tw: "刪除日期", uk: "Видалено", it: "Eliminato"), 170),
        (t!("Размер", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір", it: "Dimensione"), 110),
    ];
    for (i, (text, width)) in cols.into_iter().enumerate() {
        let mut s = w(text);
        let mut c: LVCOLUMNW = std::mem::zeroed();
        c.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT;
        c.fmt = if i == 3 { LVCFMT_RIGHT } else { LVCFMT_LEFT };
        c.pszText = s.as_mut_ptr();
        c.cx = crate::ui::sc(width);
        put(list, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
    }
    crate::ui::style_list(list);
    LIST.set(list);
    let edit = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, h, EDIT_ID as _, inst, ptr::null());
    EDIT.set(edit);
    style_edit(edit);
    SetWindowSubclass(edit, Some(edit_sub), 1, 0);
    reload(h);
}

/// Reads the bin again on a worker thread and shows it in the current order. The window is up at once and stays
/// responsive; the header shows the scan's progress. A result that arrives after a newer reload is dropped.
pub(super) unsafe fn reload(h: HWND) {
    let era = GEN.get().wrapping_add(1);
    GEN.set(era);
    LOADING.set(true);
    READ.store(0, Relaxed);
    TOTAL.store(0, Relaxed);
    PHASE.store(1, Relaxed);
    SetTimer(h, TIMER_LOAD, 100, None);
    invalidate_header(h);
    let hw = h as usize;
    std::thread::spawn(move || {
        let items = list();
        let p = Box::into_raw(Box::new(items));
        if PostMessageW(hw as HWND, WM_BIN_LOADED, era as usize, p as isize) == 0 { drop(Box::from_raw(p)); }
    });
}

pub(super) unsafe fn invalidate_header(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let head = rc(0, 0, cr.right, crate::ui::sc(HEAD_H));
    InvalidateRect(h, &head, 0);
}

/// The bin's own icon is full or empty: throw the cached one away when that may have changed.
pub(super) unsafe fn drop_big_icon() {
    let old = BIG_ICON.replace(0);
    if old != 0 { DestroyIcon(old as HICON); }
}

/// Shows what the search leaves of the bin, in the current order.
pub(super) unsafe fn apply(h: HWND) {
    let lst = LIST.get();
    let q = QUERY.with_borrow(|q| q.clone());
    let items: Vec<Item> = ALL.with_borrow(|v| v.iter().filter(|it| matches(it, &q)).cloned().collect());
    let n = items.len();
    ITEMS.set(items);
    let mut none: LVITEMW = std::mem::zeroed();
    none.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    put(lst, LVM_SETITEMSTATE, usize::MAX, &none as *const _ as isize); // rows moved: nothing stays selected
    put(lst, LVM_SETITEMCOUNT, n, 0);
    crate::ui::fit_columns(lst); // the vertical scroll bar came or went
    InvalidateRect(lst, ptr::null(), 0);
    InvalidateRect(h, ptr::null(), 0);
}

/// The search box: borderless, in the window's font and colours, with a hint while empty.
pub(super) unsafe fn style_edit(edit: HWND) {
    SendMessageW(edit, WM_SETFONT, crate::ui::font(14, 400, crate::ui::ui_face()) as usize, 1);
    let hint = w(t!("Поиск в корзине", "Search the Recycle Bin", ar: "البحث في سلة المحذوفات", ja: "ごみ箱を検索", pt: "Pesquisar na Lixeira", zh: "搜索回收站", es: "Buscar en la Papelera de reciclaje", de: "Papierkorb durchsuchen", fr: "Rechercher dans la Corbeille", tr: "Geri Dönüşüm Kutusu'nda ara", tw: "搜尋資源回收筒", uk: "Пошук у Кошику", it: "Cerca nel Cestino"));
    SendMessageW(edit, 0x1501, 1, hint.as_ptr() as isize); // EM_SETCUEBANNER, shown while focused too
    let old = EDIT_BRUSH.replace(0);
    if old != 0 { DeleteObject(old as _); }
}

/// Esc clears the search, Down / Enter go to the list.
unsafe extern "system" fn edit_sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if m == WM_KEYDOWN {
        match wp as u32 {
            0x1B => { SetWindowTextW(h, w("").as_ptr()); return 0; }
            0x28 | 0x0D => { SetFocus(LIST.get()); return 0; }
            _ => {}
        }
    }
    if m == WM_CHAR && (wp == 0x1B || wp == 0x0D) { return 0; } // no beep
    if m == WM_CHAR && wp == winrust_common::edits::CTRL_BACKSPACE { winrust_common::edits::delete_word(h); return 0; }
    DefSubclassProc(h, m, wp, lp)
}

pub(super) fn selected() -> Vec<usize> {
    let list = LIST.get();
    let (mut v, mut i) = (vec![], -1isize);
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 { return v; }
        v.push(i as usize);
    }
}

pub(super) fn ask(h: HWND, text: &str) -> bool {
    unsafe { MessageBoxW(h, w(text).as_ptr(), w(title()).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
}

/// The items at rows `idx`, by their `$I` file: rows move when a scan ends behind a question.
fn picked(idx: &[usize]) -> HashSet<PathBuf> {
    ITEMS.with_borrow(|v| idx.iter().filter_map(|&i| v.get(i)).map(|it| it.info.clone()).collect())
}

/// Runs `op` on the items `which`; the ones that failed are named in one message. The ones that succeeded leave the
/// list right here: rescanning the bin after restoring one item of a full one would read every `$I` file again.
pub(super) unsafe fn each(h: HWND, which: &HashSet<PathBuf>, op: impl Fn(&Item) -> io::Result<()>) {
    let (done, failed): (HashSet<PathBuf>, Vec<String>) = ALL.with_borrow(|v| {
        let (mut done, mut failed) = (HashSet::new(), vec![]);
        for it in v.iter().filter(|it| which.contains(&it.info)) {
            match op(it) {
                Ok(()) => { done.insert(it.info.clone()); }
                Err(e) => failed.push(format!("{}: {e}", it.orig.display())),
            }
        }
        (done, failed)
    });
    if !done.is_empty() {
        ALL.with_borrow_mut(|v| v.retain(|it| !done.contains(&it.info)));
        drop_big_icon(); // full / empty may have changed
        apply(h);
    }
    if !failed.is_empty() { warn(h, &failed.join("\n")); }
}

pub(super) unsafe fn command(h: HWND, id: usize) {
    match id {
        RESTORE => each(h, &picked(&selected()), |it| restore(it).map(|_| ())),
        RESTORE_ALL => {
            let all = picked(&(0..count()).collect::<Vec<_>>());
            if !all.is_empty() && ask(h, &tf!("Восстановить все объекты ({}) на прежние места?", "Restore all {} item(s) to where they were?", ar: "استعادة جميع العناصر ({}) إلى أماكنها السابقة؟", ja: "{} 個の項目をすべて元の場所に戻しますか?", pt: "Restaurar todos os {} itens para onde estavam?", zh: "将全部 {} 个项目还原到原位置？", es: "¿Restaurar los {} elemento(s) a su ubicación original?", de: "Alle {} Elemente an ihren ursprünglichen Ort wiederherstellen?", fr: "Restaurer les {} élément(s) à leur emplacement d’origine ?", tr: "{} öğe eski konumlarına geri yüklensin mi?", tw: "要將全部 {} 個項目還原到原位置嗎？", uk: "Відновити всі об'єкти ({}) на попередні місця?", it: "Ripristinare tutti i {} elementi nella posizione originale?", all.len())) {
                each(h, &all, |it| restore(it).map(|_| ()));
            }
        }
        DELETE => {
            let sel = picked(&selected());
            if !sel.is_empty() && ask(h, &tf!("Удалить навсегда ({})? Это нельзя отменить.", "Delete {} item(s) permanently? This cannot be undone.", ar: "حذف {} عنصر نهائيًا؟ لا يمكن التراجع عن هذا الإجراء.", ja: "{} 個の項目を完全に削除しますか? 元に戻せません。", pt: "Excluir {} item(ns) permanentemente? Isso não pode ser desfeito.", zh: "永久删除 {} 个项目？此操作无法撤消。", es: "¿Eliminar {} elemento(s) de forma permanente? No se puede deshacer.", de: "{} Elemente endgültig löschen? Das kann nicht rückgängig gemacht werden.", fr: "Supprimer définitivement {} élément(s) ? Cette action est irréversible.", tr: "{} öğe kalıcı olarak silinsin mi? Bu işlem geri alınamaz.", tw: "確定要永久刪除 {} 個項目嗎？此動作無法復原。", uk: "Видалити назавжди ({})? Цю дію не можна скасувати.", it: "Eliminare definitivamente {} elementi? L'operazione non può essere annullata.", sel.len())) {
                each(h, &sel, purge);
            }
        }
        EMPTY => {
            let all: Vec<usize> = (0..ALL.with_borrow(|v| v.len())).collect(); // the whole bin, whatever the search shows
            if !all.is_empty() && ask(h, &tf!("Очистить корзину ({})? Это нельзя отменить.", "Empty the Recycle Bin ({} item(s))? This cannot be undone.", ar: "إفراغ سلة المحذوفات ({} عنصر)؟ لا يمكن التراجع عن هذا الإجراء.", ja: "ごみ箱を空にしますか ({} 個)? 元に戻せません。", pt: "Esvaziar a Lixeira ({} item(ns))? Isso não pode ser desfeito.", zh: "清空回收站（{} 个项目）？此操作无法撤消。", es: "¿Vaciar la Papelera de reciclaje ({} elemento(s))? No se puede deshacer.", de: "Papierkorb leeren ({} Elemente)? Das kann nicht rückgängig gemacht werden.", fr: "Vider la Corbeille ({} élément(s)) ? Cette action est irréversible.", tr: "Geri Dönüşüm Kutusu boşaltılsın mı ({} öğe)? Bu işlem geri alınamaz.", tw: "確定要清理資源回收筒（{} 個項目）嗎？此動作無法復原。", uk: "Очистити Кошик ({})? Цю дію неможливо скасувати.", it: "Svuotare il Cestino ({} elementi)? L'operazione non può essere annullata.", all.len())) {
                if SHEmptyRecycleBinW(h, ptr::null(), SHERB_NOCONFIRMATION) >= 0 {
                    ALL.with_borrow_mut(|v| v.clear());
                    drop_big_icon();
                    apply(h);
                } else {
                    reload(h); // the shell could not empty it: show what is really there
                }
            }
        }
        _ => {}
    }
}

pub(super) unsafe fn layout(h: HWND) {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let (pad, top) = (crate::ui::sc(12), crate::ui::sc(HEAD_H));
    let list = LIST.get();
    MoveWindow(list, pad, top, (r.right - 2 * pad).max(0), (r.bottom - top - pad).max(0), 1);
    crate::ui::fit_columns(list);
    let sr = search_rect(h);
    let eh = crate::ui::sc(20);
    MoveWindow(EDIT.get(), sr.left + crate::ui::sc(42), (sr.top + sr.bottom - eh) / 2, (sr.right - sr.left - crate::ui::sc(56)).max(0), eh, 1);
    InvalidateRect(h, ptr::null(), 0);
}

pub(super) unsafe fn hit(h: HWND, lp: LPARAM) -> usize {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    buttons(h).into_iter().find(|(_, r)| inside(r, x, y)).map_or(0, |(id, _)| id)
}

