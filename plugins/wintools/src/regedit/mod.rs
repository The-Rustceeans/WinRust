//! Keys on the left, values on the right. Every change asks or takes explicit input; every delete is backed up to .reg first.
//! HKLM needs "run as administrator" (the File menu restarts elevated).
use crate::{gui::*, regsearch::Search};
use std::sync::atomic::{AtomicBool, Ordering};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::System::Registry::KEY_QUERY_VALUE;
use winrust_common::{reg, t};

mod address;
mod context;
mod multi;
mod ops;
mod value;

use ops::{delete, edit_value, export, import, new_key, new_value, rename};
use value::{ROOTS, UNSET, kind, listed, readable, same_name, show};

thread_local! {
    pub(super) static TREE: Cell<isize> = const { Cell::new(0) };
    pub(super) static LIST: Cell<isize> = const { Cell::new(0) };
    pub(super) static PATH: Cell<isize> = const { Cell::new(0) };
    pub(super) static SHOWN: RefCell<Vec<(String, u32, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    pub(super) static SEARCH: RefCell<Option<Search>> = const { RefCell::new(None) };
    pub(super) static NEEDLE: RefCell<String> = const { RefCell::new(String::new()) };
    pub(super) static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub(super) static STOP: AtomicBool = AtomicBool::new(false);
pub(super) const FOUND: u32 = WM_APP + 1;

pub(super) fn tree_h() -> HWND {
    TREE.get() as HWND
}
pub(super) fn list_h() -> HWND {
    LIST.get() as HWND
}

/// The full path of a tree node; the labels are the key names, so no side table is kept.
pub(super) fn path_of(mut item: HTREEITEM) -> String {
    let mut parts = vec![];
    while item != 0 {
        let mut b = [0u16; 260];
        let mut it: TVITEMW = unsafe { std::mem::zeroed() };
        it.mask = TVIF_TEXT;
        it.hItem = item;
        it.pszText = b.as_mut_ptr();
        it.cchTextMax = b.len() as i32;
        send(tree_h(), TVM_GETITEMW, 0, &mut it as *mut _ as isize);
        parts.push(from_w(&b));
        item = tree_next(tree_h(), TVGN_PARENT, item);
    }
    parts.reverse();
    parts.join("\\")
}

pub(super) fn current() -> (HTREEITEM, String) {
    let item = tree_next(tree_h(), TVGN_CARET, 0);
    (item, path_of(item))
}


pub(super) fn fill_children(item: HTREEITEM) {
    if tree_next(tree_h(), TVGN_CHILD, item) != 0 {
        return;
    }
    let mut names = reg::subkeys(&readable(&path_of(item)));
    names.sort_by_key(|n| n.to_lowercase());
    for n in names {
        node(tree_h(), item, &n, 0, true); // shortcut: every key shows [+]; asking each one for subkeys is slow
    }
}

pub(super) fn show_values() {
    let (item, path) = current();
    set_text(PATH.get() as HWND, &path);
    clear(list_h());
    let mut v = if item == 0 { vec![] } else { reg::values(&readable(&path)) };
    v.sort_by_key(|v| v.0.to_lowercase());
    if item != 0 && v.first().is_none_or(|v| !v.0.is_empty()) && value::open(&path, KEY_QUERY_VALUE).is_ok() {
        v.insert(0, (String::new(), UNSET, vec![])); // every key has a default value, set or not
    }
    for (name, ty, data) in &v {
        let shown = if *ty == UNSET { t!("(значение не присвоено)", "(value not set)", ar: "(لم يتم تعيين القيمة)", ja: "(値の設定なし)", pt: "(valor não definido)", zh: "(数值未设置)", es: "(valor no establecido)", de: "(Wert nicht festgelegt)", fr: "(valeur non définie)", tr: "(değer atanmamış)", tw: "(值未設定)", uk: "(значення не встановлено)", it: "(valore non impostato)").to_string() } else { listed(*ty, data) };
        row(list_h(), &[if name.is_empty() { t!("(по умолчанию)", "(Default)", ar: "(افتراضي)", tw: "(預設值)", uk: "(за замовчуванням)", es: "(Predeterminado)", fr: "(par défaut)", de: "(Standard)", tr: "(Varsayılan)", it: "(predefinito)") } else { name }, kind(*ty), &shown]);
    }
    SHOWN.set(v);
}

/// The keys after and below the selected one, in the order the search visits them (next one last).
pub(super) fn rest_of_registry() -> Vec<String> {
    let mut item = current().0;
    if item == 0 {
        return ROOTS.iter().rev().map(|r| r.0.to_string()).collect();
    }
    let mut ahead = vec![path_of(item)];
    loop {
        let parent = tree_next(tree_h(), TVGN_PARENT, item);
        let mut c = tree_next(tree_h(), TVGN_NEXT, item);
        while c != 0 {
            ahead.push(path_of(c));
            c = tree_next(tree_h(), TVGN_NEXT, c);
        }
        if parent == 0 {
            break;
        }
        item = parent;
    }
    ahead.reverse();
    ahead
}

pub(super) fn find(h: HWND, ask: bool) {
    if BUSY.get() {
        return;
    }
    if ask || SEARCH.with_borrow(Option::is_none) {
        let last = NEEDLE.with_borrow(Clone::clone);
        let Some(needle) = prompt(h, t!("Найти в реестре", "Find in the registry", ar: "البحث في السجل", tw: "在登錄檔中尋找", uk: "Знайти в реєстрі", es: "Buscar en el Registro", fr: "Rechercher dans le Registre", de: "In der Registrierung suchen", tr: "Kayıt defterinde bul", it: "Trova nel registro"), &last).filter(|s| !s.is_empty()) else { return };
        NEEDLE.set(needle.clone());
        SEARCH.set(Some(Search::new(&needle, rest_of_registry())));
    }
    let Some(mut search) = SEARCH.take() else { return };
    BUSY.set(true);
    STOP.store(false, Ordering::Relaxed);
    set_text(PATH.get() as HWND, t!("Поиск… (Esc — остановить)", "Searching… (Esc stops)", ar: "جارٍ البحث… (Esc للإيقاف)", tw: "搜尋中… (按 Esc 停止)", uk: "Пошук… (Esc — зупинити)", es: "Buscando… (Esc detiene)", fr: "Recherche… (Échap pour arrêter)", de: "Suche läuft… (Esc bricht ab)", tr: "Aranıyor… (Esc durdurur)", it: "Ricerca… (Esc interrompe)"));
    let window = h as isize;
    std::thread::spawn(move || {
        let values = |p: &str| reg::values(&readable(p)).into_iter().map(|(n, ty, d)| (n, show(ty, &d))).collect();
        let hit = search.step(|p| reg::subkeys(&readable(p)), values, &STOP);
        let done = Box::into_raw(Box::new((search, hit)));
        unsafe { PostMessageW(window as HWND, FOUND, 0, done as isize) };
    });
}

/// Opens the tree down to `path` and selects the value in the list.
pub(super) fn go_to(path: &str, value: Option<&str>) {
    let (mut item, mut reached) = (0, true);
    for part in path.split('\\') {
        if item != 0 {
            fill_children(item);
            expand(tree_h(), item);
        }
        let mut c = tree_next(tree_h(), if item == 0 { TVGN_ROOT } else { TVGN_CHILD }, item);
        while c != 0 && !path_of(c).rsplit('\\').next().is_some_and(|n| same_name(n, part)) {
            c = tree_next(tree_h(), TVGN_NEXT, c);
        }
        if c == 0 && item != 0 && let Some(actual) = reg::subkeys(&readable(&path_of(item))).into_iter().find(|n| same_name(n, part)) {
            c = node(tree_h(), item, &actual, 0, true); // made after its parent was opened here
        }
        if c == 0 {
            reached = false; // the value belongs to another key than the one selected now
            break;
        }
        item = c;
    }
    send(tree_h(), TVM_SELECTITEM, TVGN_CARET as usize, item);
    show_values();
    if value.filter(|_| reached).is_some_and(select_value) {
        unsafe { SetFocus(list_h()) };
    } else {
        unsafe { SetFocus(tree_h()) };
    }
}

/// Selects the value `name` of the list and scrolls to it; false when it is not there.
pub(super) fn select_value(name: &str) -> bool {
    let at = SHOWN.with_borrow(|v| v.iter().position(|v| v.0.eq_ignore_ascii_case(name)));
    if let Some(i) = at {
        let mut state: LVITEMW = unsafe { std::mem::zeroed() };
        (state.state, state.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
        send(list_h(), LVM_SETITEMSTATE, i, &state as *const _ as isize);
        send(list_h(), LVM_ENSUREVISIBLE, i, 0);
    }
    at.is_some()
}


unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            TREE.set(tree(h, 2) as isize);
            LIST.set(list(h, 3, &[(t!("Имя", "Name", ar: "الاسم", tw: "名稱", uk: "Ім'я", es: "Nombre", fr: "Nom", de: "Name", tr: "Ad", it: "Nome"), 200), (t!("Тип", "Type", ar: "النوع", tw: "類型", uk: "Тип", es: "Tipo", fr: "Type", de: "Typ", tr: "Tür", it: "Tipo"), 130), (t!("Значение", "Data", ar: "البيانات", tw: "資料", uk: "Значення", es: "Datos", fr: "Données", de: "Daten", tr: "Veri", it: "Dati"), 420)]) as isize);
            PATH.set(address::create(h) as isize); // after the tree: that one has the focus at the start
            for (name, _) in ROOTS {
                node(tree_h(), 0, name, 0, true);
            }
            menu(h, &[
                (t!("Файл", "File", tw: "檔案", uk: "Файл", ar: "ملف", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya", it: "File"), &[(1, t!("Перезапустить от администратора", "Restart as administrator", ar: "إعادة التشغيل كمسؤول", tw: "以系統管理員身分重新啟動", uk: "Перезапустити від адміністратора", es: "Reiniciar como administrador", fr: "Redémarrer en tant qu’administrateur", de: "Als Administrator neu starten", tr: "Yönetici olarak yeniden başlat", it: "Riavvia come amministratore")), (2, t!("Обновить\tF5", "Refresh\tF5", ar: "تحديث\tF5", tw: "重新整理\tF5", uk: "Оновити\tF5", es: "Actualizar\tF5", fr: "Actualiser\tF5", de: "Aktualisieren\tF5", tr: "Yenile\tF5", it: "Aggiorna\tF5")), (3, t!("Импорт .reg…", "Import .reg…", tw: "匯入 .reg…", uk: "Імпорт .reg…", ar: "استيراد .reg…", es: "Importar .reg…", fr: "Importer un .reg…", de: ".reg importieren…", tr: ".reg içe aktar…", it: "Importa .reg…")), (4, t!("Экспорт раздела…", "Export key…", tw: "匯出機碼…", uk: "Експорт розділу…", ar: "تصدير المفتاح…", es: "Exportar clave…", fr: "Exporter la clé…", de: "Schlüssel exportieren…", tr: "Anahtarı dışa aktar…", it: "Esporta chiave…"))]),
                (t!("Правка", "Edit", tw: "編輯", uk: "Редагування", ar: "تحرير", es: "Editar", fr: "Édition", de: "Bearbeiten", tr: "Düzen", it: "Modifica"), &[(10, t!("Изменить…\tEnter", "Modify…\tEnter", tw: "修改…\tEnter", uk: "Змінити…\tEnter", ar: "تعديل…\tEnter", es: "Modificar…\tEnter", fr: "Modifier…\tEntrée", de: "Ändern…\tEnter", tr: "Değiştir…\tEnter", it: "Modifica…\tEnter")), (11, t!("Удалить\tDel", "Delete\tDel", tw: "刪除\tDel", uk: "Видалити\tDel", ar: "حذف\tDel", es: "Eliminar\tSupr", fr: "Supprimer\tSuppr", de: "Löschen\tEntf", tr: "Sil\tDel", it: "Elimina\tDel")), (19, t!("Переименовать…\tF2", "Rename…\tF2", tw: "重新命名…\tF2", uk: "Перейменувати…\tF2", ar: "إعادة تسمية…\tF2", es: "Cambiar nombre…\tF2", fr: "Renommer…\tF2", de: "Umbenennen…\tF2", tr: "Yeniden adlandır…\tF2", it: "Rinomina…\tF2")), (20, t!("Разрешения…", "Permissions…", tw: "權限…", uk: "Дозволи…", ar: "الأذونات…", es: "Permisos…", fr: "Autorisations…", de: "Berechtigungen…", tr: "İzinler…", it: "Autorizzazioni…")), (25, t!("Копировать имя раздела", "Copy key name", tw: "複製機碼名稱", uk: "Копіювати ім'я розділу", ar: "نسخ اسم المفتاح", es: "Copiar nombre de clave", fr: "Copier le nom de la clé", de: "Schlüsselnamen kopieren", tr: "Anahtar adını kopyala", it: "Copia nome chiave")), (26, t!("Копировать данные\tCtrl+C", "Copy data\tCtrl+C", ar: "نسخ البيانات\tCtrl+C", ja: "データをコピー\tCtrl+C", pt: "Copiar dados\tCtrl+C", zh: "复制数据\tCtrl+C", es: "Copiar datos\tCtrl+C", de: "Daten kopieren\tStrg+C", fr: "Copier les données\tCtrl+C", tr: "Verileri kopyala\tCtrl+C", tw: "複製資料\tCtrl+C", uk: "Копіювати дані\tCtrl+C", it: "Copia dati\tCtrl+C")), (0, ""), (21, t!("Найти…\tCtrl+F", "Find…\tCtrl+F", tw: "尋找…\tCtrl+F", uk: "Знайти…\tCtrl+F", ar: "بحث…\tCtrl+F", es: "Buscar…\tCtrl+F", fr: "Rechercher…\tCtrl+F", de: "Suchen…\tStrg+F", tr: "Bul…\tCtrl+F", it: "Trova…\tCtrl+F")), (22, t!("Найти далее\tF3", "Find next\tF3", tw: "找下一個\tF3", uk: "Знайти далі\tF3", ar: "البحث عن التالي\tF3", es: "Buscar siguiente\tF3", fr: "Rechercher le suivant\tF3", de: "Weitersuchen\tF3", tr: "Sonrakini bul\tF3", it: "Trova successivo\tF3")), (0, ""), (12, t!("Новый раздел…", "New key…", tw: "新增機碼…", uk: "Новий розділ…", ar: "مفتاح جديد…", es: "Nueva clave…", fr: "Nouvelle clé…", de: "Neuer Schlüssel…", tr: "Yeni anahtar…", it: "Nuova chiave…")), (13, t!("Новая строка…", "New string…", tw: "新增字串值…", uk: "Новий рядок…", ar: "قيمة سلسلة جديدة…", es: "Nueva cadena…", fr: "Nouvelle valeur chaîne…", de: "Neue Zeichenfolge…", tr: "Yeni dize…", it: "Nuovo valore stringa…")), (14, "DWORD…"), (15, "QWORD…"), (16, t!("Новая многострочная…", "New multi-string…", tw: "新增多字串值…", uk: "Новий багаторядковий…", ar: "قيمة متعددة السلاسل جديدة…", es: "Nueva cadena múltiple…", fr: "Nouvelle valeur de chaînes multiples…", de: "Neue mehrteilige Zeichenfolge…", tr: "Yeni çoklu dize…", it: "Nuovo valore multistringa…")), (17, t!("Новая раскрываемая…", "New expandable string…", tw: "新增可擴充字串值…", uk: "Новий розширюваний…", ar: "قيمة سلسلة قابلة للتوسيع جديدة…", es: "Nueva cadena expandible…", fr: "Nouvelle valeur de chaîne extensible…", de: "Neue erweiterbare Zeichenfolge…", tr: "Yeni genişletilebilir dize…", it: "Nuovo valore stringa espandibile…")), (18, t!("Новое двоичное…", "New binary…", tw: "新增二進位值…", uk: "Нове двійкове…", ar: "قيمة ثنائية جديدة…", es: "Nuevo binario…", fr: "Nouvelle valeur binaire…", de: "Neuer Binärwert…", tr: "Yeni ikili değer…", it: "Nuovo valore binario…"))]),
            ]);
        }
        WM_SIZE => {
            let (cx, cy) = client(h);
            let (top, left) = (px(26), cx / 3);
            place(PATH.get() as HWND, 0, 0, cx, top);
            place(tree_h(), 0, top, left, cy - top);
            place(list_h(), left, top, cx - left, cy - top);
        }
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            if id == 2 && (code == TVN_SELCHANGEDW || code == TVN_ITEMEXPANDINGW) {
                let n = unsafe { &*(lp as *const NMTREEVIEWW) };
                if code == TVN_SELCHANGEDW {
                    show_values();
                } else if n.action == TVE_EXPAND {
                    fill_children(n.itemNew.hItem);
                }
            } else if id == 3 && code == NM_DBLCLK {
                edit_value(h);
            } else if id == 3 && code == LVN_KEYDOWN {
                let key = unsafe { (*(lp as *const NMLVKEYDOWN)).wVKey };
                match key {
                    VK_DELETE => delete(h),
                    VK_RETURN => edit_value(h),
                    _ => {}
                }
            } else if id == 2 && code == TVN_KEYDOWN && unsafe { (*(lp as *const NMTVKEYDOWN)).wVKey } == VK_DELETE {
                delete(h);
            }
        }
        WM_CONTEXTMENU if [tree_h(), list_h()].contains(&(wp as HWND)) => context::open(h, wp as HWND, lp),
        // menu and keys only: a control with the same id (the path field, the details box) sends WM_COMMAND too
        WM_COMMAND if lp == 0 => match wp & 0xffff {
            1 => elevate(h, "regedit"),
            2 => {
                let item = current().0;
                let mut c = tree_next(tree_h(), TVGN_CHILD, item);
                if item != 0 && c != 0 {
                    while c != 0 {
                        send(tree_h(), TVM_DELETEITEM, 0, c as isize);
                        c = tree_next(tree_h(), TVGN_CHILD, item);
                    }
                    fill_children(item);
                }
                show_values();
            }
            10 => edit_value(h),
            11 => delete(h),
            12 => new_key(h),
            13 => new_value(h, 1),
            14 => new_value(h, 4),
            15 => new_value(h, 11),
            16 => new_value(h, 7),
            17 => new_value(h, 2),
            18 => new_value(h, 3),
            3 => import(h),
            4 => export(h),
            19 => rename(h),
            20 => {
                let (item, path) = current();
                if item != 0 {
                    crate::regperm::dialog(h, &path);
                }
            }
            21 => find(h, true),
            22 => find(h, false),
            23 => {
                STOP.store(true, Ordering::Relaxed);
                address::restore();
            }
            24 => address::focus(),
            25 => context::copy_name(),
            26 => context::copy_data(h),
            27 => context::copy(h),
            _ => {}
        },
        FOUND => {
            let (search, hit) = *unsafe { Box::from_raw(lp as *mut (Search, Option<crate::regsearch::Hit>)) };
            BUSY.set(false);
            match hit {
                Some((path, value)) => {
                    SEARCH.set(Some(search));
                    go_to(&path, value.as_deref());
                }
                None => {
                    // stopped: keep the place for "find next"; finished: forget it
                    let stopped = STOP.load(Ordering::Relaxed);
                    SEARCH.set(stopped.then_some(search));
                    show_values();
                    if !stopped {
                        info(h, t!("Поиск по реестру завершён", "Finished searching the registry", ar: "انتهى البحث في السجل", tw: "已完成登錄檔搜尋", uk: "Пошук у реєстрі завершено", es: "Búsqueda en el Registro finalizada", fr: "Recherche terminée dans le Registre", de: "Die Suche in der Registrierung ist beendet", tr: "Kayıt defterindeki arama bitti", it: "Ricerca nel registro completata"));
                    }
                }
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn run() {
    let h = window("wintools-regedit", t!("Редактор реестра", "Registry Editor", ar: "محرر السجل", tw: "登錄編輯程式", uk: "Редактор реєстру", es: "Editor del Registro", fr: "Éditeur du Registre", de: "Registrierungs-Editor", tr: "Kayıt Defteri Düzenleyicisi", it: "Editor del Registro di sistema"), 960, 600, proc, MAIN, 0);
    keep_focus(h);
    crate::gui::run(h, &[(false, VK_F5, 2), (true, b'F' as u16, 21), (true, b'L' as u16, 24), (true, b'C' as u16, 27), (false, VK_F3, 22), (false, VK_ESCAPE, 23), (false, VK_F2, 19)]);
}

#[cfg(test)]
mod tests {
    use super::value::{listed, parse, preview, show};

    #[test]
    fn typed_values_round_trip() {
        for (ty, s) in [(1, "a b"), (2, "%TEMP%\\x"), (7, "a"), (7, ""), (4, "0x1f"), (11, "0xffffffffff"), (3, "00 ff 10")] {
            assert_eq!(show(ty, &parse(ty, s).unwrap()), s);
        }
        assert_eq!(show(7, &parse(7, "a\r\nb").unwrap()), "a|b");
        assert_eq!(parse(4, "10"), Some(vec![10, 0, 0, 0]));
        assert_eq!(parse(4, "0x100000000"), None);
        assert_eq!(parse(3, "abc"), None);
        assert_eq!(parse(3, "ёё"), None);
    }

    #[test]
    fn the_list_tells_numbers_in_decimal_too() {
        assert_eq!(listed(4, &4_294_967_295u32.to_le_bytes()), "0xffffffff (4294967295)");
        assert_eq!(listed(11, &90u64.to_le_bytes()), "0x5a (90)");
        assert_eq!(listed(4, &[1, 2]), "01 02"); // damaged: not a number
        assert_eq!(listed(1, &parse(1, "0x10|a").unwrap()), "0x10|a");
        assert_eq!(listed(7, &parse(7, "a\r\nb").unwrap()), "a b");
    }

    #[test]
    fn preview_is_the_start_of_show() {
        let bytes: Vec<u8> = (0..5000u32).map(|i| (i * 37) as u8).collect();
        let text: Vec<u8> = "aé😀|b\0c\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        for n in [0, 1, 2, 4, 8, 99, 100, 101, 102, 300, 5000] {
            for ty in [0, 3, 4, 8, 11] {
                for max in [0, 1, 2, 3, 299, 300, 301] {
                    assert_eq!(preview(ty, &bytes[..n], max), show(ty, &bytes[..n]).chars().take(max).collect::<String>(), "{ty} {n} {max}");
                }
            }
        }
        for ty in [1, 2, 7] {
            assert_eq!(preview(ty, &text, 3), show(ty, &text).chars().take(3).collect::<String>());
        }
        assert_eq!(show(3, &[0x0a, 0xff, 0x10]), "0a ff 10");
        assert_eq!(preview(3, &vec![0xab; 1 << 20], 300).len(), 300);
    }
}
