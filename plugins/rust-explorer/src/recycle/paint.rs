//! rust-explorer --bin: sorting, layout metrics, header painting, and row drawing.

use super::ui::selected;
use super::*;
use crate::{icon_of, name_key, put, size_text, sort_by};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::{Controls::*, Input::KeyboardAndMouse::GetFocus, Shell::{SHGSI_ICON, SHGSI_LARGEICON, SHGetStockIconInfo, SHSTOCKICONINFO, SIID_RECYCLER, SIID_RECYCLERFULL}, WindowsAndMessaging::*};
use winrust_common::{style::mix, t, tf};

/// Orders the items by the sorted column: 0 name, 1 original folder, 2 date deleted, 3 size.
pub(super) fn sort(v: &mut [Item], col: usize, asc: bool) {
    let name = |i: &Item| i.orig.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = |i: &Item| i.orig.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    match col {
        1 => sort_by(v, asc, |i| name_key(&dir(i))),
        2 => sort_by(v, asc, |i| i.deleted),
        3 => sort_by(v, asc, |i| i.size),
        _ => sort_by(v, asc, |i| name_key(&name(i))),
    }
}

/// The search: every word of `q` somewhere in the item's original path, case ignored.
pub(super) fn matches(it: &Item, q: &str) -> bool {
    let p = it.orig.to_string_lossy().to_lowercase();
    q.split_whitespace().all(|w| p.contains(&w.to_lowercase()))
}

// ---------- the window ----------

pub(super) fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT { RECT { left: l, top: t, right: r, bottom: b } }
pub(super) fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }
pub(super) fn title() -> &'static str { t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", it: "Cestino") }

pub(super) fn fonts() -> [HFONT; 4] {
    if FONTS.get()[0] == 0 {
        FONTS.set([crate::ui::font(22, 600, crate::ui::ui_face()), crate::ui::font(14, 500, crate::ui::ui_face()), crate::ui::font(13, 400, crate::ui::ui_face()), crate::ui::font(14, 400, winrust_common::style::icon_face())]);
    }
    FONTS.get().map(|f| f as HFONT)
}

pub(super) fn label(id: usize) -> &'static str {
    match id {
        RESTORE => t!("Восстановить", "Restore", ar: "استعادة", ja: "元に戻す", pt: "Restaurar", zh: "还原", es: "Restaurar", de: "Wiederherstellen", fr: "Restaurer", tr: "Geri yükle", tw: "還原", uk: "Відновити", it: "Ripristina"),
        DELETE => t!("Удалить", "Delete", ar: "حذف", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", uk: "Видалити", it: "Elimina"),
        // with a search it acts on what is shown, and says so
        RESTORE_ALL if !QUERY.with_borrow(|q| q.trim().is_empty()) => t!("Восстановить найденные", "Restore found", ar: "استعادة ما وُجد", ja: "見つかった項目を元に戻す", pt: "Restaurar encontrados", zh: "还原找到的项目", es: "Restaurar los encontrados", de: "Gefundene wiederherstellen", fr: "Restaurer les éléments trouvés", tr: "Bulunanları geri yükle", tw: "還原找到的項目", uk: "Відновити знайдені", it: "Ripristina gli elementi trovati"),
        RESTORE_ALL => t!("Восстановить все", "Restore all", ar: "استعادة الكل", ja: "すべて元に戻す", pt: "Restaurar tudo", zh: "全部还原", es: "Restaurar todo", de: "Alle wiederherstellen", fr: "Tout restaurer", tr: "Hepsini geri yükle", tw: "全部還原", uk: "Відновити всі", it: "Ripristina tutto"),
        _ => t!("Очистить корзину", "Empty Recycle Bin", ar: "إفراغ سلة المحذوفات", ja: "ごみ箱を空にする", pt: "Esvaziar Lixeira", zh: "清空回收站", es: "Vaciar la Papelera de reciclaje", de: "Papierkorb leeren", fr: "Vider la Corbeille", tr: "Geri Dönüşüm Kutusu'nu boşalt", tw: "清理資源回收筒", uk: "Очистити Кошик", it: "Svuota Cestino"),
    }
}

pub(super) fn glyph(id: usize) -> &'static str {
    match id { RESTORE => "\u{E7A7}", DELETE => "\u{E74D}", RESTORE_ALL => "\u{E777}", _ => "\u{E894}" }
}

pub(super) fn count() -> usize { ITEMS.with_borrow(|v| v.len()) }

pub(super) fn enabled(id: usize) -> bool {
    if LOADING.get() { return false; }
    match id {
        RESTORE | DELETE => !selected().is_empty(),
        EMPTY => ALL.with_borrow(|v| !v.is_empty()), // the whole bin, whatever the search shows
        _ => count() > 0,
    }
}

/// The header buttons, in a row under the title, as wide as their labels.
pub(super) unsafe fn buttons(h: HWND) -> Vec<(usize, RECT)> {
    let dc = GetDC(h);
    let of = SelectObject(dc, fonts()[1] as _);
    let (y0, y1) = (crate::ui::sc(84), crate::ui::sc(120));
    let mut x = crate::ui::sc(20);
    let v: Vec<(usize, RECT)> = BTNS.iter().map(|&id| {
        let s: Vec<u16> = label(id).encode_utf16().collect();
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut sz);
        let width = crate::ui::sc(14) + crate::ui::sc(16) + crate::ui::sc(8) + sz.cx + crate::ui::sc(16);
        let r = rc(x, y0, x + width, y1);
        x += width + crate::ui::sc(8);
        (id, r)
    }).collect();
    SelectObject(dc, of);
    ReleaseDC(h, dc);
    v
}

/// The search pill, top right.
pub(super) unsafe fn search_rect(h: HWND) -> RECT {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let right = cr.right - crate::ui::sc(20);
    rc((right - crate::ui::sc(360)).max(crate::ui::sc(300)), crate::ui::sc(28), right, crate::ui::sc(64))
}

/// "Scanning the Recycle Bin…" while the folders are listed, then "Loading 12,400 / 27,259 (45%)".
pub(super) fn progress_text() -> String {
    let (done, total) = (READ.load(Relaxed), TOTAL.load(Relaxed));
    if PHASE.load(Relaxed) == 2 && total > 0 {
        let (n, pct) = (done.min(total), done.min(total) * 100 / total);
        tf!("Загрузка {} из {} ({}%)", "Loading {} of {} ({}%)", ar: "جارٍ التحميل {} من {} ({}%)", ja: "読み込み中 {} / {} ({}%)", pt: "Carregando {} de {} ({}%)", zh: "正在加载 {} / {}（{}%）", es: "Cargando {} de {} ({}%)", de: "Lade {} von {} ({}%)", fr: "Chargement de {} sur {} ({}%)", tr: "{} / {} yükleniyor (%{})", tw: "正在載入 {} / {}（{}%）", cs: "Načítání {} z {} ({}%)", ko: "{} / {} 불러오는 중 ({}%)", uk: "Завантаження {} із {} ({}%)", it: "Caricamento di {} di {} ({}%)", n, total, pct)
    } else {
        t!("Сканирование корзины…", "Scanning the Recycle Bin…", ar: "جارٍ فحص سلة المحذوفات…", ja: "ごみ箱をスキャンしています…", pt: "Verificando a Lixeira…", zh: "正在扫描回收站…", es: "Analizando la Papelera de reciclaje…", de: "Papierkorb wird durchsucht…", fr: "Analyse de la Corbeille…", tr: "Geri Dönüşüm Kutusu taranıyor…", tw: "正在掃描資源回收筒…", cs: "Prohledávání koše…", ko: "휴지통을 살펴보는 중…", uk: "Сканування Кошика…", it: "Analisi del Cestino…").to_string()
    }
}

/// "5 275 items · 12.4 GB", or that the bin is empty.
pub(super) fn summary() -> String {
    if LOADING.get() { return progress_text(); }
    ALL.with_borrow(|v| {
        if v.is_empty() { return t!("Пусто", "Empty", ar: "إفراغ", ja: "空です", pt: "Vazia", zh: "空", es: "Vacía", de: "Leer", fr: "Vide", tr: "Boş", tw: "空", uk: "Порожньо", it: "Vuoto").to_string(); }
        let shown = ITEMS.with_borrow(|s| s.len());
        if shown != v.len() { return tf!("Найдено: {} из {}", "{} of {} items", ar: "{} من {} عنصر", ja: "{} / {} 個の項目", pt: "{} de {} itens", zh: "{} / {} 个项目", es: "{} de {} elementos", de: "{} von {} Elementen", fr: "{} sur {} éléments", tr: "{} / {} öğe", tw: "{} / {} 個項目", uk: "Знайдено: {} із {}", it: "{} di {} elementi", shown, v.len()); }
        let total: u64 = v.iter().map(|i| i.size).sum();
        tf!("Объектов: {} · {}", "{} items · {}", ar: "{} عنصر · {}", ja: "{} 個の項目 · {}", pt: "{} itens · {}", zh: "{} 个项目 · {}", es: "{} elementos · {}", de: "{} Elemente · {}", fr: "{} éléments · {}", tr: "{} öğe · {}", tw: "{} 個項目 · {}", uk: "Елементів: {} · {}", it: "{} elementi · {}", v.len(), size_text(total))
    })
}

pub(super) unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = FRAME.with(|f| f.get(wdc, cr.right, cr.bottom));
    if dc.is_null() { EndPaint(h, &ps); return; }
    let pal = crate::ui::pal();
    crate::ui::fill_rect_solid(dc, &cr, pal.bg);
    winrust_common::style::backdrop(dc, cr, crate::ui::sc(100) as f32 / 100.0);
    SetBkMode(dc, TRANSPARENT as i32);
    let [f_title, f_body, f_small, f_glyph] = fonts();
    // the bin's own icon, full or empty, on a soft tile
    let tile = rc(crate::ui::sc(20), crate::ui::sc(24), crate::ui::sc(20) + crate::ui::sc(44), crate::ui::sc(68));
    crate::ui::fill(dc, tile, mix(pal.bg, pal.text, 0.07), crate::ui::sc(12));
    if BIG_ICON.get() == 0 {
        let mut si: SHSTOCKICONINFO = std::mem::zeroed();
        si.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
        let id = if ALL.with_borrow(|v| !v.is_empty()) { SIID_RECYCLERFULL } else { SIID_RECYCLER };
        if SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_LARGEICON, &mut si) >= 0 { BIG_ICON.set(si.hIcon as isize); }
    }
    let isz = crate::ui::sc(32);
    DrawIconEx(dc, tile.left + (crate::ui::sc(44) - isz) / 2, tile.top + (crate::ui::sc(44) - isz) / 2, BIG_ICON.get() as HICON, isz, isz, 0, ptr::null_mut(), DI_NORMAL);
    let tx = tile.right + crate::ui::sc(14);
    let of = SelectObject(dc, f_title as _);
    crate::ui::text(dc, title(), rc(tx, crate::ui::sc(22), cr.right, crate::ui::sc(48)), pal.text, DT_LEFT);
    SelectObject(dc, f_small as _);
    crate::ui::text(dc, &summary(), rc(tx, crate::ui::sc(48), cr.right, crate::ui::sc(70)), pal.dim, DT_LEFT);
    // a thin bar along the header while the bin is being scanned, so a full bin shows how far it is
    if LOADING.get() {
        let bar = rc(crate::ui::sc(20), crate::ui::sc(126), cr.right - crate::ui::sc(20), crate::ui::sc(130));
        crate::ui::fill(dc, bar, mix(pal.bg, pal.text, 0.08), crate::ui::sc(2));
        let total = TOTAL.load(Relaxed);
        if total > 0 {
            let done = READ.load(Relaxed).min(total);
            let w = (bar.right - bar.left) as i64 * done as i64 / total as i64;
            if w > 0 { crate::ui::fill(dc, rc(bar.left, bar.top, bar.left + w as i32, bar.bottom), pal.accent, crate::ui::sc(2)); }
        }
    }
    // the search pill around the edit box: an accent ring while it has the focus
    let sr = search_rect(h);
    if GetFocus() == EDIT.get() { crate::ui::fill(dc, sr, pal.accent, crate::ui::sc(12)); }
    crate::ui::fill(dc, rc(sr.left + 2, sr.top + 2, sr.right - 2, sr.bottom - 2), crate::ui::pill(), crate::ui::sc(10));
    SelectObject(dc, f_glyph as _);
    crate::ui::text(dc, "\u{E721}", rc(sr.left + crate::ui::sc(14), sr.top, sr.left + crate::ui::sc(34), sr.bottom), pal.dim, DT_LEFT);
    // pill buttons: restore in the accent colour, the rest plain; greyed when they have nothing to act on
    for (id, r) in buttons(h) {
        let (en, hot) = (enabled(id), HOT.get() == id);
        let (bg, fg) = match id {
            _ if !en => (mix(pal.bg, pal.text, 0.04), crate::ui::off()),
            RESTORE => (if hot { mix(pal.accent, 0xFF_FFFF, 0.12) } else { pal.accent }, winrust_common::style::on_accent()),
            _ => (mix(pal.bg, pal.text, if hot { 0.13 } else { 0.08 }), pal.text),
        };
        crate::ui::fill(dc, r, bg, crate::ui::sc(10));
        SelectObject(dc, f_glyph as _);
        crate::ui::text(dc, glyph(id), rc(r.left + crate::ui::sc(14), r.top, r.left + crate::ui::sc(30), r.bottom), fg, DT_LEFT);
        SelectObject(dc, f_body as _);
        crate::ui::text(dc, label(id), rc(r.left + crate::ui::sc(38), r.top, r.right - crate::ui::sc(12), r.bottom), fg, DT_LEFT);
    }
    SelectObject(dc, of);
    BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    EndPaint(h, &ps);
}

/// The rows, painted like the file manager's: accent pill for the selection, a soft one under the pointer.
pub(super) unsafe fn draw(lp: LPARAM) -> LRESULT {
    let cd = &*(lp as *const NMLVCUSTOMDRAW);
    let list = cd.nmcd.hdr.hwndFrom;
    let dc = cd.nmcd.hdc;
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let pal = crate::ui::pal();
    let [_, f_body, f_small, _] = fonts();
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
        CDDS_POSTPAINT => {
            crate::ui::clear_below_rows(list, dc, cr, count() as isize);
            if count() == 0 && LOADING.get() {
                let mid = cr.bottom / 3;
                SetBkMode(dc, TRANSPARENT as i32);
                let of = SelectObject(dc, f_body as _);
                crate::ui::text(dc, &progress_text(), rc(0, mid - crate::ui::sc(10), cr.right, mid + crate::ui::sc(14)), pal.dim, DT_CENTER);
                SelectObject(dc, of);
            } else if count() == 0 {
                let big = crate::ui::kept_font(44, 400, winrust_common::style::icon_face()) as HFONT;
                SetBkMode(dc, TRANSPARENT as i32);
                let mid = cr.bottom / 3;
                let of = SelectObject(dc, big as _);
                crate::ui::text(dc, "\u{E74D}", rc(0, mid - crate::ui::sc(44), cr.right, mid + crate::ui::sc(10)), mix(crate::ui::listbg(), pal.dim, 0.5), DT_CENTER);
                SelectObject(dc, f_body as _);
                let msg = if QUERY.with_borrow(|q| q.trim().is_empty()) { t!("Корзина пуста", "The Recycle Bin is empty", ar: "سلة المحذوفات فارغة", ja: "ごみ箱は空です", pt: "A Lixeira está vazia", zh: "回收站为空", es: "La Papelera de reciclaje está vacía", de: "Der Papierkorb ist leer", fr: "La Corbeille est vide", tr: "Geri Dönüşüm Kutusu boş", tw: "資源回收筒是空的", uk: "Кошик порожній", it: "Il Cestino è vuoto") } else { t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "何も見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何項目", ko: "검색 결과가 없습니다", uk: "Нічого не знайдено", it: "Nessun risultato") };
                crate::ui::text(dc, msg, rc(0, mid + crate::ui::sc(16), cr.right, mid + crate::ui::sc(42)), pal.dim, DT_CENTER);
                SelectObject(dc, of);
            }
            CDRF_DODEFAULT as isize
        }
        CDDS_ITEMPREPAINT => {
            let i = cd.nmcd.dwItemSpec;
            let row = ITEMS.with(|c| {
                let v = c.try_borrow().ok()?;
                let it = v.get(i)?;
                let fetch = (it.icon < 0).then(|| (it.orig.clone(), it.dir));
                let name = it.orig.file_name().map_or_else(|| it.orig.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
                Some((name, it.orig.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), it.deleted, it.size, it.icon, fetch))
            });
            let Some((name, from, deleted, size, mut icon, fetch)) = row else { return CDRF_DODEFAULT as isize };
            if let Some((orig, dir)) = fetch {
                icon = icon_of(&orig, dir);
                ITEMS.with(|c| if let Ok(mut v) = c.try_borrow_mut() {
                    if let Some(it) = v.get_mut(i).filter(|it| it.orig == orig && it.dir == dir && it.icon < 0) {
                        it.icon = icon;
                    }
                });
            }
            let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            put(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize);
            crate::ui::fill_rect_solid(dc, &rc(0, r.top, cr.right, r.bottom), crate::ui::listbg());
            let sel = put(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0;
            let hot = crate::ui::row_hot() == i as isize;
            let focus = GetFocus() == list;
            let pill = rc(crate::ui::sc(6), r.top + crate::ui::sc(2), cr.right - crate::ui::sc(6), r.bottom - crate::ui::sc(2));
            let bg = match (sel, focus) {
                (true, true) => mix(crate::ui::listbg(), pal.accent, if hot { 0.26 } else { 0.20 }),
                (true, false) => mix(crate::ui::listbg(), pal.text, 0.10),
                _ if hot => mix(crate::ui::listbg(), pal.text, 0.055),
                _ => crate::ui::listbg(),
            };
            if bg != crate::ui::listbg() { crate::ui::fill(dc, pill, bg, crate::ui::sc(10)); }
            if sel { crate::ui::fill(dc, rc(pill.left, pill.top + crate::ui::sc(8), pill.left + crate::ui::sc(3), pill.bottom - crate::ui::sc(8)), if focus { pal.accent } else { pal.dim }, crate::ui::sc(3)); }
            let cw = [
                put(list, LVM_GETCOLUMNWIDTH, 0, 0) as i32,
                put(list, LVM_GETCOLUMNWIDTH, 1, 0) as i32,
                put(list, LVM_GETCOLUMNWIDTH, 2, 0) as i32,
                put(list, LVM_GETCOLUMNWIDTH, 3, 0) as i32,
            ];
            let x = [r.left, r.left + cw[0], r.left + cw[0] + cw[1], r.left + cw[0] + cw[1] + cw[2]];
            let himl = put(list, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
            let (mut iw, mut ih) = (0, 0);
            ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
            if icon >= 0 { ImageList_Draw(himl as _, icon, dc, x[0] + crate::ui::sc(16), (r.top + r.bottom - ih) / 2, ILD_TRANSPARENT); }
            SetBkMode(dc, TRANSPARENT as i32);
            let of = SelectObject(dc, f_body as _);
            crate::ui::text(dc, &name, rc(x[0] + crate::ui::sc(16) + iw + crate::ui::sc(12), r.top, x[1] - crate::ui::sc(8), r.bottom), pal.text, DT_LEFT);
            SelectObject(dc, f_small as _);
            let dim = if sel { mix(pal.dim, pal.text, 0.45) } else { pal.dim };
            crate::ui::text(dc, &from, rc(x[1] + crate::ui::sc(10), r.top, x[2] - crate::ui::sc(8), r.bottom), dim, DT_LEFT | DT_PATH_ELLIPSIS);
            crate::ui::text(dc, &crate::ui::friendly_date(deleted), rc(x[2] + crate::ui::sc(10), r.top, x[3] - crate::ui::sc(8), r.bottom), dim, DT_LEFT);
            crate::ui::text(dc, &size_text(size), rc(x[3], r.top, x[3] + cw[3] - crate::ui::sc(14), r.bottom), dim, DT_RIGHT);
            SelectObject(dc, of);
            CDRF_SKIPDEFAULT as isize
        }
        _ => CDRF_DODEFAULT as isize,
    }
}

