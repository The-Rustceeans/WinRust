#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

// Scale each inset separately. The Size column ends inside the selection,
// even in the frame that the vertical scrollbar appears.
pub(crate) const CELL_LEFT: i32 = 10;
pub(crate) const CELL_RIGHT: i32 = 8;
pub(crate) const HEADER_RIGHT: i32 = 12;
const SIZE_GAP: i32 = 10;

pub(crate) fn size_inset() -> i32 { sc(CARD_X) + sc(SIZE_GAP) }

pub(crate) fn size_cell(pill: RECT, column_width: i32) -> RECT {
    let edge = pill.right - sc(SIZE_GAP);
    let room = (column_width - sc(CELL_LEFT) - size_inset()).max(0);
    rc((edge - room).max(pill.left), pill.top, edge, pill.bottom)
}

unsafe fn cell_width(dc: HDC, value: &str, right_px: i32) -> i32 {
    label_width(dc, value) + sc(CELL_LEFT) + right_px + sc(3)
}

// When a pane is open, let Name shrink before losing the entire Size column.
fn name_floor(avail: i32, size_min: i32) -> i32 {
    (avail - size_min).clamp(sc(86), sc(200))
}

/// Which columns stay in a list too narrow for all: Size, the date, the type; of the drives the free space, the capacity, the type.
fn column_order(drives: bool) -> [usize; 3] { if drives { [0, 2, 1] } else { [2, 0, 1] } }

/// Column widths for a list `avail` px wide (`want` is never below `min`): Name keeps at least `min_name` while the
/// list has that much room and takes what the other three leave; the other three keep their current widths while
/// there is room, else shrink together toward their minimums (the header and widest value they must show). In a list
/// too narrow for that a column is there with all its text or not at all, the first of `order` first, and Name takes
/// what is left. Rounding is settled so the four widths always sum to `avail`: the list never gets a
/// horizontal scrollbar.
pub(crate) fn column_widths(avail: i32, want: [i32; 3], min: [i32; 3], min_name: i32, order: [usize; 3]) -> [i32; 4] {
    let avail = avail.max(0);
    let sum: i32 = want.iter().sum();
    let (mut name, mut room) = if avail - sum >= min_name {
        (avail - sum, sum)
    } else if avail >= min_name {
        (min_name, avail - min_name)
    } else {
        (avail, 0)
    };
    let floor: i32 = min.iter().sum();
    let rest = if room >= sum {
        want
    } else if room >= floor {
        let spare = sum - floor;
        let take = room - floor;
        let mut r = [0i32; 3];
        for k in 0..3 {
            r[k] = min[k] + ((want[k] - min[k]) * take + spare / 2) / spare;
        }
        // rounding can leave the three a pixel over (or under) their room: move that pixel to a column with room
        let mut diff = room - r.iter().sum::<i32>();
        while diff != 0 {
            let step = diff.signum();
            let Some(k) = (0..3).find(|&k| if step > 0 { r[k] < want[k] } else { r[k] > min[k] }) else { break };
            r[k] += step;
            diff -= step;
        }
        r
    } else {
        let mut r = [0i32; 3];
        for k in order {
            if min[k] <= room { r[k] = min[k]; room -= min[k]; }
        }
        name += room;
        r
    };
    [name, rest[0], rest[1], rest[2]]
}

/// Name column takes what the other three leave, so the list never needs a horizontal scrollbar (Recycle Bin).
pub unsafe fn fit_columns(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let rest: i32 = (1..4).map(|k| SendMessageW(list, LVM_GETCOLUMNWIDTH, k, 0) as i32).sum();
    SendMessageW(list, LVM_SETCOLUMNWIDTH, 0, (cr.right - rest).max(sc(200)) as isize);
}

/// The native list already excludes its scrollbar from the client rectangle.
/// Details fill the client area. Only grouped icons keep a separate drag strip.
pub(crate) fn columns_right(client_width: i32) -> i32 { client_width.max(0) }
pub(crate) fn grid_right(client_width: i32) -> i32 { (client_width - sc(LIST_MARGIN)).max(0) }

/// Fits the browser list's columns to its width: Name takes what the other three leave; the other three never get
/// narrower than the header and widest value they must show, and the user can make them wider by dragging.
pub unsafe fn fit_browser_columns(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    if cr.right > 0 { fit_browser_columns_w(list, cr.right); }
}

pub(crate) unsafe fn fit_browser_columns_w(list: HWND, client_width: i32) {
    if client_width <= 0 { return; } // not sized yet: the columns wait for the first WM_SIZE
    let (mut want, mut min) = (COL_W.with(|c| c.get()), COL_MIN.with(|c| c.get()));
    if want == [0; 3] {
        want = [1, 2, 3].map(|k| SendMessageW(list, LVM_GETCOLUMNWIDTH, k, 0) as i32);
        min = want;
    }
    let avail = columns_right(client_width);
    let order = column_order(ST.with_borrow(|st| this_pc(&st.dir)) && !searching());
    let widths = column_widths(avail, want, min, name_floor(avail, min[order[0]]), order);
    let cur: [i32; 4] = [0, 1, 2, 3].map(|k| SendMessageW(list, LVM_GETCOLUMNWIDTH, k, 0) as i32);
    if widths == cur { return; }
    // all changed widths at once, then one complete repaint: a drag or a folder-size arrival never paints a column
    // beside an old layout or leaves an old divider line behind (that looked like ghosting on fast moves)
    SendMessageW(list, WM_SETREDRAW, 0, 0);
    for k in 0..4 {
        if widths[k] != cur[k] { SendMessageW(list, LVM_SETCOLUMNWIDTH, k, widths[k] as isize); }
    }
    SendMessageW(list, WM_SETREDRAW, 1, 0);
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    if !hdr.is_null() { InvalidateRect(hdr, ptr::null(), 0); }
    InvalidateRect(list, ptr::null(), 0);
}

/// Column widths after the user drags the divider right of column `k` to `target` px. A column never goes below
/// its minimum; a growing column takes the room from the columns to its right, which stop at their minimums (the
/// divider stops there); a shrinking column gives the freed room to the column right of the divider. The four
/// widths keep summing to the list width. None = nothing changes.
pub(crate) fn resized(cur: [i32; 4], mins: [i32; 4], k: usize, target: i32) -> Option<[i32; 4]> {
    if k >= 3 { return None; }
    let old = cur[k];
    let new = target.max(mins[k]);
    if new == old { return None; }
    let mut next = cur;
    if new > old {
        let (mut need, mut taken) = (new - old, 0);
        for j in k + 1..4 {
            let t = need.min(next[j] - mins[j]);
            next[j] -= t;
            need -= t;
            taken += t;
        }
        if taken == 0 { return None; } // everything to the right is at its minimum
        next[k] += taken;
    } else {
        next[k] = new;
        next[k + 1] += old - new;
    }
    Some(next)
}

/// The list is wide enough for every column minimum, so the user can resize the columns.
pub(crate) unsafe fn columns_resizable(list: HWND) -> bool {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let min = COL_MIN.with(|c| c.get());
    min != [0; 3] && columns_right(cr.right) >= sc(200) + min.iter().sum::<i32>()
}

/// Applies a divider drag on the list: column `k` goes to `target` px within the limits (see `resized`).
pub unsafe fn resize_column(list: HWND, k: usize, target: i32) {
    if k > 2 || !columns_resizable(list) { return; }
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let min_name = sc(200);
    let (want, min) = (COL_W.with(|c| c.get()), COL_MIN.with(|c| c.get()));
    let cur = column_widths(columns_right(cr.right), want, min, min_name, column_order(false)); // wide enough for all (columns_resizable)
    let mins = [min_name, min[0], min[1], min[2]];
    if let Some(next) = resized(cur, mins, k, target) {
        COL_W.set([next[1], next[2], next[3]]);
        fit_browser_columns(list);
    }
}

/// Measures the header and the widest value of the Date modified, Type and Size columns: those widths are each
/// column's minimum, so a column never shrinks below the text it shows. With `keep` the widths the user dragged
/// stay (a sort, or a reload of the same folder); without it they fit the content again (another folder, another
/// style). Call after a load, a search, a sort, or a style / DPI change.
pub unsafe fn measure_columns(list: HWND, keep: bool) {
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    if hdr.is_null() { return; }
    let dc = GetDC(list);
    let (f_reg, f_bold) = (list_fonts().1 as HFONT, font(13, 600, ui_face()) as HFONT); // the detail font is cached
    let search = searching();
    let drives = ST.with_borrow(|st| this_pc(&st.dir)) && !search;
    let sorted = if drives { 4 } else { SORT_COL.load(Relaxed).min(3) }; // This PC draws no sort arrow
    let mut min = [0i32; 3];
    for (k, m) in min.iter_mut().enumerate() {
        let i = k + 1;
        let mut buf = [0u16; 128];
        let mut it: HDITEMW = std::mem::zeroed();
        it.mask = HDI_TEXT;
        it.pszText = buf.as_mut_ptr();
        it.cchTextMax = 128;
        SendMessageW(hdr, HDM_GETITEMW, i, &mut it as *mut _ as isize);
        let mut label = wstr(buf.as_ptr());
        if sorted == i { label.push_str(if SORT_ASC.load(Relaxed) { "  \u{2191}" } else { "  \u{2193}" }); }
        let old = SelectObject(dc, if sorted == i { f_bold } else { f_reg } as HGDIOBJ);
        *m = cell_width(dc, &label, if i == 3 { size_inset() } else { sc(HEADER_RIGHT) });
        SelectObject(dc, old);
    }
    let old = SelectObject(dc, f_reg as HGDIOBJ);
    let mut fit = |k: usize, s: &str| {
        let width = cell_width(dc, s, if k == 2 { size_inset() } else { sc(CELL_RIGHT) });
        min[k] = min[k].max(width.min(sc(280)));
    };
    let mut with_bar = 0; // free space with the bar beside it: wanted, and the first thing to go in a narrow list
    let days = days_now(); // one "today" for every row measured
    ST.with_borrow(|st| {
        // The expensive date/type sampling is bounded. Size can be determined
        // from the format and the largest number, even after 2,000 subfolders.
        if !drives {
            for example in ["1024 KB", "1024.0 MB", "9999.99 GB"] { fit(2, example); }
            if let Some(size) = st.rows.iter().filter(|r| !r.hdr && r.size != SIZE_UNKNOWN).map(|r| r.size).max() {
                fit(2, &size_text(size));
            }
        }
        for r in st.rows.iter().filter(|r| !r.hdr).take(2000) {
            if drives {
                let free = drive_text(&r.name, 1);
                fit(0, &free);
                if drive_info(&r.name).is_some_and(|d| d.2.is_some()) { with_bar = with_bar.max(label_width(dc, &free) + sc(32 + USAGE_W)); }
                fit(1, &drive_text(&r.name, 2));
                fit(2, &drive_text(&r.name, 3));
            } else {
                fit(0, &friendly_date_in(date_text(r.shown_time()), &days));
                fit(1, &type_text(&r.name, r.dir));
            }
        }
    });
    SelectObject(dc, old);
    ReleaseDC(list, dc);
    DeleteObject(f_bold as HGDIOBJ);
    let prev = COL_W.with(|c| c.get());
    COL_MIN.set(min);
    let want = [min[0].max(with_bar), min[1], min[2]];
    COL_W.set(if keep { [prev[0].max(want[0]), prev[1].max(want[1]), prev[2].max(want[2])] } else { want });
    fit_browser_columns(list);
}

/// A folder size arrived from the background walk: widen the Size column (and its minimum) when the new value
/// needs more room than any value before it, so folder sizes are never cut off.
pub unsafe fn folder_size_fits(list: HWND, size: u64) {
    if list.is_null() || COL_MIN.with(|c| c.get()) == [0; 3] { return; }
    let dc = GetDC(list);
    let f = list_fonts().1 as HFONT; // the cached detail font: one of these arrives per folder
    let old = SelectObject(dc, f as HGDIOBJ);
    let width = cell_width(dc, &size_text(size), size_inset()).min(sc(280));
    SelectObject(dc, old);
    ReleaseDC(list, dc);
    let mut min = COL_MIN.with(|c| c.get());
    if width <= min[2] { return; }
    min[2] = width;
    let mut want = COL_W.with(|c| c.get());
    want[2] = want[2].max(width);
    COL_MIN.set(min);
    COL_W.set(want);
    fit_browser_columns(list);
}

pub(crate) fn free_label() -> &'static str { t!("Свободно", "Free space", ja: "空き領域", pt: "Espaço livre", zh: "可用空间", es: "Espacio libre", tw: "可用空間", uk: "Вільно", fr: "Espace libre", de: "Freier Speicher", tr: "Boş alan") }

/// This PC shows free and total space where a folder shows date and size.
pub fn drive_columns(list: HWND, drives: bool) {
    let date = t!("Дата изменения", "Date modified", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", uk: "Дата змінення");
    let size = t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір");
    let cap = t!("Ёмкость", "Capacity", ja: "容量", pt: "Capacidade", zh: "容量", es: "Capacidad", tw: "容量", uk: "Місткість", fr: "Capacité", de: "Kapazität", tr: "Kapasite");
    for (i, txt) in [(1, if drives { free_label() } else if recent() { opened_label() } else { date }), (3, if drives { cap } else { size })] {
        let mut text = w(txt);
        let col = LVCOLUMNW { mask: LVCF_TEXT, pszText: text.as_mut_ptr(), ..Default::default() };
        put(list, LVM_SETCOLUMNW, i, &col as *const _ as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_end_at_the_scrollbar_with_no_trailing_column() {
        for dpi in [96, 120, 144, 168, 192, 216, 240] {
            set_dpi(dpi);
            for scrollbar in [0, sc(17)] {
                let client = sc(675) - scrollbar;
                let side = [sc(118), sc(96), sc(100)];
                let widths = column_widths(columns_right(client), side, side, sc(200), column_order(false));
                assert_eq!(widths.into_iter().sum::<i32>(), client);
                let area = rc(0, 0, client, sc(32));
                let card = card_rect(area, area);
                let size = size_cell(card, widths[3]);
                assert_eq!(client - card.right, sc(CARD_X));
                assert_eq!(client - size.right, size_inset());
                assert_eq!(client - grid_right(client), sc(LIST_MARGIN));
            }
        }
        set_dpi(96);
    }

    #[test]
    fn size_measurement_covers_both_rounded_insets_and_units() {
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            assert!(!dc.is_null());
            for dpi in [96, 120, 144, 168, 192, 216, 240] {
                set_dpi(dpi);
                let font = font(13, 400, ui_face()) as HFONT;
                let old = SelectObject(dc, font);
                let width = ["1024 KB", "1024.0 MB", "9999.99 GB"].map(|s| cell_width(dc, s, size_inset())).into_iter().max().unwrap();
                for s in ["750 KB", "7.2 MB", "7.4 MB", "101.0 MB", "999.9 MB", "1023.99 GB", "1.25 TB", "1024.00 TB"] {
                    for scrollbar in [0, sc(17)] {
                        let pill = rc(sc(CARD_X), 0, columns_right(sc(800) - scrollbar) - sc(CARD_X), sc(28));
                        let cell = size_cell(pill, width);
                        assert_eq!(pill.right - cell.right, sc(SIZE_GAP));
                        assert!(cell.right - cell.left >= label_width(dc, s), "{s} at {dpi}");
                    }
                }
                let avail = sc(220);
                let sides = [sc(140), sc(80), width];
                let cols = column_widths(avail, sides, sides, name_floor(avail, width), column_order(false));
                assert_eq!(cols[3], width);
                assert_eq!(cols.into_iter().sum::<i32>(), avail);
                SelectObject(dc, old);
                DeleteObject(font);
            }
            DeleteDC(dc);
            set_dpi(96);
        }
    }
}
