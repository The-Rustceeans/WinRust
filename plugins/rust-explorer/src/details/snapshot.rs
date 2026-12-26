use super::*;
use crate::ui::sc;
use std::path::Path;

/// A text field of the pane: (caption, value).
pub(super) struct Field { pub(super) cap: &'static str, pub(super) val: String }

/// What the pane shows right now.
pub(super) struct Info {
    pub(super) path: PathBuf, // for the Properties button
    pub(super) name: String,
    pub(super) fields: Vec<Field>,
    pub(super) icon: i32, // system image-list index; -1 = no icon
    pub(super) can_props: bool,
    pub(super) pic: bool, // a picture or icon file: show its own image (and resolution) instead of the type icon
    pub(super) stamp: Stamp, // that file's size and time
}

fn type_label() -> &'static str { t!("Тип", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", fr: "Type", tr: "Tür", tw: "類型", ko: "유형", uk: "Тип", pl: "Typ") }
fn size_label() -> &'static str { t!("Размер", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір", pl: "Rozmiar") }
fn resolution_label() -> &'static str { t!("Разрешение", "Resolution", ar: "الدقة", ja: "解像度", pt: "Resolução", zh: "分辨率", es: "Resolución", de: "Auflösung", fr: "Résolution", tr: "Çözünürlük", tw: "解析度", ko: "해상도", uk: "Роздільна здатність", pl: "Rozdzielczość") }
pub(super) fn location_label() -> &'static str { t!("Расположение", "Location", ar: "الموقع", ja: "場所", pt: "Local", zh: "位置", es: "Ubicación", de: "Speicherort", fr: "Emplacement", tr: "Konum", tw: "位置", ko: "위치", uk: "Розташування", pl: "Lokalizacja") }
fn modified_label() -> &'static str { t!("Дата изменения", "Date modified", ar: "تاريخ التعديل", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", ko: "수정한 날짜", uk: "Дата змінення", pl: "Data modyfikacji") }

/// "3 items selected" title when more than one row is selected.
fn selected_title(n: usize) -> String {
    tf!("Выбрано: {}", "{} items selected", ar: "تم تحديد {} من العناصر", ja: "{} 個の項目を選択", pt: "{} itens selecionados", zh: "已选择 {} 项", es: "{} elementos seleccionados", de: "{} Elemente ausgewählt", fr: "{} éléments sélectionnés", tr: "{} öğe seçildi", tw: "已選取 {} 個項目", ko: "{}개 항목 선택됨", uk: "Вибрано елементів: {}", pl: "Zaznaczono elementów: {}", n)
}

/// The folder that holds `path`, or "This PC" for a drive root (there is no parent folder above it).
pub(super) fn location_of(path: &Path) -> String {
    path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| pc_label().to_string(), |p| p.to_string_lossy().into_owned())
}

/// What the pane tells about a drive: its kind, its size and what is left on it, if Windows can tell.
fn drive_fields(kind: &str, cap: Option<(u64, u64)>) -> Vec<Field> {
    let mut fields = vec![];
    if !kind.is_empty() { fields.push(Field { cap: type_label(), val: kind.to_string() }); }
    if let Some((free, total)) = cap {
        fields.push(Field { cap: size_label(), val: size_text(total) });
        fields.push(Field { cap: ui::free_label(), val: size_text(free) });
    }
    fields.push(Field { cap: location_label(), val: pc_label().to_string() });
    fields
}

/// System image-list index of `path`; an item inside a .zip takes the archive's icon.
fn info_icon(path: &PathBuf, is_dir: bool) -> i32 {
    let idx = icon_of(path, is_dir);
    if idx >= 0 { idx } else { zipx::split_zip(path).map_or(-1, |(arc, _)| icon_of(&arc, false)) }
}

/// Only the first item supplies metadata or an icon, even when thousands are selected.
#[derive(Default)]
struct SelectedRows {
    first: Option<(String, bool, u64, u64, i32)>,
    count: usize,
    bytes: u64, // a folder counts once its size is known, as in the status line
}

impl SelectedRows {
    fn include(&mut self, row: &Row, drive_view: bool) {
        if row.hdr { return; }
        if self.first.is_none() {
            self.first = Some((row.name.clone(), row.dir, row.size, row.shown_time(), row.icon));
        }
        self.count += 1;
        if !drive_view && row.size != SIZE_UNKNOWN { self.bytes += row.size; }
    }
}

/// Reads the selection and the current folder into what the pane paints. Never call with ST borrowed.
pub(super) fn snapshot() -> Info {
    let (list, dir, drive_view) = ST.with_borrow(|st| (st.list, st.dir.clone(), this_pc(&st.dir) && !ui::searching()));
    let mut sel = SelectedRows::default();
    let mut i = -1isize;
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 { break; }
        ST.with_borrow(|st| {
            if let Some(row) = st.rows.get(i as usize) { sel.include(row, drive_view); }
        });
    }
    if drive_view {
        if let Some((root, _, _, _, icon)) = sel.first.as_ref().filter(|_| sel.count == 1) {
            let (title, kind, cap) = ui::drive_info(root).unwrap_or_else(|| (root.clone(), "", None));
            let fields = drive_fields(kind, cap);
            let path = PathBuf::from(root);
            let icon = if *icon >= 0 { *icon } else { info_icon(&path, true) };
            return Info { path, name: title, fields, icon, can_props: true, pic: false, stamp: (0, 0) };
        }
        let name = if sel.count == 0 { pc_label().to_string() } else { selected_title(sel.count) };
        return Info { path: PathBuf::from(THIS_PC), name, fields: vec![], icon: ui::stock_icon(SIID_DESKTOPPC), can_props: false, pic: false, stamp: (0, 0) };
    }
    if let Some((name, is_dir, size, time, icon)) = &sel.first {
        if sel.count > 1 {
            let mut fields = vec![];
            if sel.bytes > 0 { fields.push(Field { cap: size_label(), val: size_text(sel.bytes) }); }
            let icon = if *icon >= 0 { *icon } else { info_icon(&dir.join(name), *is_dir) };
            return Info { path: dir, name: selected_title(sel.count), fields, icon, can_props: false, pic: false, stamp: (0, 0) };
        }
        let path = dir.join(name);
        let display = shown_name(name, false);
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(display);
        // pictures and icons show their own image; never decode virtual (zip / portable) entries
        let pic = !icons_only::on() && !*is_dir && !in_zip() && !sh::is_portable(&dir) && is_picture(&path);
        let mut fields = vec![Field { cap: type_label(), val: type_text(name, *is_dir) }];
        if pic {
            if let Some((w, h)) = preview_dims(&path) { fields.push(Field { cap: resolution_label(), val: format!("{w} × {h}") }); }
        }
        if (!*is_dir || *size > 0) && *size != SIZE_UNKNOWN { fields.push(Field { cap: size_label(), val: size_text(*size) }); }
        fields.push(Field { cap: location_label(), val: location_of(&path) });
        let date = date_text(*time);
        if !date.is_empty() { fields.push(Field { cap: if ui::recent() { opened_label() } else { modified_label() }, val: date }); }
        return Info {
            path: path.clone(),
            name: file,
            fields,
            icon: if *icon >= 0 { *icon } else { info_icon(&path, *is_dir) },
            can_props: name != BIN && !in_zip() && !sh::is_portable(&dir),
            pic,
            stamp: (*size, *time),
        };
    }
    // nothing selected: the current folder itself
    if this_pc(&dir) {
        return Info { path: dir, name: pc_label().to_string(), fields: vec![], icon: ui::stock_icon(SIID_DESKTOPPC), can_props: false, pic: false, stamp: (0, 0) };
    }
    let zip_or_portable = in_zip() || sh::is_portable(&dir);
    let (name, mut fields) = match ui::drive_info(&dir.to_string_lossy()) {
        Some((title, kind, cap)) => (title, drive_fields(kind, cap)),
        None => (label(&dir), vec![Field { cap: type_label(), val: type_text(&dir.to_string_lossy(), true) }, Field { cap: location_label(), val: location_of(&dir) }]),
    };
    let there = !listing::loading(); // a slow disk is not asked while it reads the folder
    if there && !zip_or_portable && !dir.to_string_lossy().starts_with(r"\\") {
        let date = fs::metadata(&dir).map(|m| date_text(m.last_write_time())).unwrap_or_default();
        if !date.is_empty() { fields.push(Field { cap: modified_label(), val: date }); }
    }
    Info { path: dir.clone(), name, fields, icon: if there { info_icon(&dir, true) } else { general_icon(&dir.to_string_lossy(), true) }, can_props: !zip_or_portable, pic: false, stamp: (0, 0) }
}

/// The Properties button: a fixed-width button at the bottom left, whatever the pane width.
pub(super) fn btn_rect(cr: RECT) -> RECT {
    let pad = sc(16);
    let bh = sc(32);
    let top = (cr.bottom - pad - bh).max(pad);
    let right = (pad + sc(BTN_W_DIP)).min(cr.right - pad);
    RECT { left: pad, top, right, bottom: top + bh }
}

/// The built-in HBITMAP of image-list icon `icon` at `px` pixels (cached for the one shown, uncached in desk_icons).
unsafe fn icon_bmp(icon: i32, px: i32) -> HBITMAP {
    if icon < 0 { return ptr::null_mut(); }
    let hit = ICON.with_borrow(|c| c.as_ref().filter(|c| c.0 == icon && c.1 == px).map(|c| c.2));
    if let Some(b) = hit { return b as HBITMAP; }
    let b = desk_icons::icon_hbitmap(icon, px) as isize;
    ICON.with_borrow_mut(|c| {
        if let Some((_, _, old)) = c.take() { if old != 0 { DeleteObject(old as HGDIOBJ); } }
        *c = Some((icon, px, b));
    });
    b as HBITMAP
}

/// Draws the item's type icon into the `px` square at (x, y).
pub(super) unsafe fn paint_icon(dc: HDC, icon: i32, x: i32, y: i32, px: i32) {
    let ib = icon_bmp(icon, px);
    if ib.is_null() { return; }
    let src = CreateCompatibleDC(dc);
    let o = SelectObject(src, ib as _);
    AlphaBlend(dc, x, y, px, px, src, 0, 0, px, px, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
    SelectObject(src, o);
    DeleteDC(src);
}

/// Draws a preview bitmap (the picture's content) fitted and centered in the `bw` × `bh` box at (x, y), scaled down
/// if needed.
pub(super) unsafe fn paint_image(dc: HDC, bmp: HBITMAP, x: i32, y: i32, bw: i32, bh: i32) {
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _) == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 { return; }
    let (w, h) = (bm.bmWidth, bm.bmHeight);
    let s = (bw as f32 / w as f32).min(bh as f32 / h as f32).min(1.0);
    let (dw, dh) = (((w as f32 * s).round() as i32).max(1), ((h as f32 * s).round() as i32).max(1));
    let src = CreateCompatibleDC(dc);
    let o = SelectObject(src, bmp as _);
    AlphaBlend(dc, x + (bw - dw) / 2, y + (bh - dh) / 2, dw, dh, src, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
    SelectObject(src, o);
    DeleteDC(src);
}

pub(super) fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_tells_its_size_and_what_is_left() {
        let told: Vec<_> = drive_fields("Local disk", Some((3 << 30, 8 << 30))).into_iter().map(|f| (f.cap, f.val)).collect();
        let place = (location_label(), pc_label().to_string());
        assert_eq!(told, [(type_label(), "Local disk".to_string()), (size_label(), size_text(8 << 30)), (ui::free_label(), size_text(3 << 30)), place]);
        assert_eq!(drive_fields("", None).len(), 1, "an empty card reader");
    }

    #[test]
    fn selection_skips_headers_keeps_first_item_and_totals_known_sizes() {
        let mut sel = SelectedRows::default();
        let mut row = Row { display_date: None, name: "folder".into(), dir: true, size: SIZE_UNKNOWN, time: 12, icon: 7, thumb: -2, hdr: true, grp: 0 };
        sel.include(&row, false);
        assert!(sel.first.is_none());
        row.hdr = false;
        sel.include(&row, false);
        row.size = 100; // the background walk has found it
        sel.include(&row, false);
        row.dir = false;
        row.name = "file".into();
        for size in [9, 15] {
            row.size = size;
            sel.include(&row, false);
        }
        assert_eq!(sel.count, 4);
        assert_eq!(sel.bytes, 124);
        assert_eq!(sel.first, Some(("folder".into(), true, SIZE_UNKNOWN, 12, 7)));
    }
}
