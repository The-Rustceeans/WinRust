//! rust-explorer: what is drawn over the items of a list: shortcut arrows and, when switched on, check boxes (#2759).
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

/// The rows that can be on screen now, by number.
pub(super) unsafe fn in_view(list: HWND) -> std::ops::Range<isize> {
    let n = SendMessageW(list, LVM_GETITEMCOUNT, 0, 0);
    let top = SendMessageW(list, LVM_GETTOPINDEX, 0, 0).max(0);
    let per_page = SendMessageW(list, LVM_GETCOUNTPERPAGE, 0, 0).max(16);
    top..(top + per_page * 2 + 8).min(n)
}

/// The square of item `i`'s picture in the icon views, while a part of it shows. The grouped view puts transparent rows above it.
pub(super) unsafe fn picture(list: HWND, i: usize, cr: RECT) -> Option<RECT> {
    let mut r = RECT { left: LVIR_ICON as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) == 0 { return None; }
    if r.bottom <= 0 || r.right <= 0 || r.top >= cr.bottom || r.left >= cr.right { return None; }
    if r.bottom - r.top > r.right - r.left + 2 { r.top = r.bottom - (r.right - r.left); }
    Some(r)
}

/// Where a details row's icon starts, from the row's left edge: after its check box, if there are any.
pub(crate) fn icon_x() -> i32 { sc(if checks::on() { 38 } else { 16 }) }

/// Draws the shortcut arrow over the visible .lnk/.url rows, after the list painted them: details rows keep their icon
/// at the column's offset, the other views are asked for the icon's rect (scrolling, grouping, zoom).
pub(crate) unsafe fn draw_link_arrows(list: HWND, dc: HDC, cr: RECT, details: bool) {
    let (mut iw, mut ih) = (0, 0);
    if details {
        let himl = SendMessageW(list, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
        if himl != 0 { ImageList_GetIconSize(himl as _, &mut iw, &mut ih); }
    }
    let spacing = compact::cur();
    for i in in_view(list) {
        let link = ST.with(|c| c.try_borrow().ok().and_then(|st| {
            let r = st.rows.get(i as usize)?;
            (!r.hdr && !(this_pc(&st.dir) && !searching()) && crate::desk_arrow::is_shortcut_name(&r.name)).then_some(())
        }).is_some());
        if !link { continue; }
        if details {
            let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            if iw > 0 && ih > 0 && SendMessageW(list, LVM_GETITEMRECT, i as usize, &mut r as *mut _ as isize) != 0
                && r.bottom > 0 && r.right > 0 && r.top < cr.bottom && r.left < cr.right
            {
                // same placement as the row painter in CDDS_ITEMPREPAINT
                let (pt, pb) = (r.top + sc(spacing.card_top), r.bottom - sc(spacing.card_bottom));
                let px = iw.min(ih);
                crate::desk_arrow::draw_overlay(dc, r.left + icon_x(), (pt + pb - ih) / 2 + (ih - px), px);
            }
        } else if let Some(r) = picture(list, i as usize, cr) {
            let px = (r.right - r.left).min(r.bottom - r.top);
            if px > 0 { crate::desk_arrow::draw_overlay(dc, r.left, r.top, px); }
        }
    }
}

/// "Item check boxes" (#2759): a box on the selected items and the one under the pointer; a click on it adds the item to the
/// selection or takes it out, without Ctrl.
pub(crate) mod checks {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;

    static ON: AtomicBool = AtomicBool::new(false);
    /// Present: folder windows show check boxes, as last picked.
    fn marker() -> std::path::PathBuf { crate::compact_marker().with_file_name("folder-checks") }
    pub(crate) fn load() { ON.store(marker().exists(), Relaxed); }
    #[cfg(test)]
    pub(crate) fn set(on: bool) { ON.store(on, Relaxed); }
    pub(crate) fn on() -> bool { ON.load(Relaxed) }

    /// Remembers the choice for the next windows; this one shows it at once.
    pub(crate) fn toggle() {
        crate::flip_marker(&marker());
        load();
        let (main, grouped) = ST.with_borrow(|st| (st.main_list, st.glist));
        for l in [main, grouped] {
            let hdr = unsafe { SendMessageW(l, LVM_GETHEADER, 0, 0) } as HWND;
            for h in [l, hdr].into_iter().filter(|h| !h.is_null()) { unsafe { InvalidateRect(h, ptr::null(), 0) }; }
        }
    }

    pub(crate) fn label() -> &'static str { t!("Флажки элементов", "Item check boxes", ja: "項目チェック ボックス", pt: "Caixas de seleção de item", zh: "项目复选框", es: "Casillas de elemento", de: "Elementkontrollkästchen", fr: "Cases à cocher des éléments", tr: "Öğe onay kutuları", tw: "項目核取方塊", ko: "항목 확인란", uk: "Прапорці елементів", ar: "مربعات اختيار العناصر", it: "Caselle di controllo elementi") }

    const PX: i32 = 16;

    /// The box of a details row that starts at `left`, on its card `pill`.
    pub(crate) fn row_box(left: i32, pill: RECT) -> RECT {
        let (x, y) = (left + sc(14), (pill.top + pill.bottom - sc(PX)) / 2);
        rc(x, y, x + sc(PX), y + sc(PX))
    }

    /// The box of item `i` in `list`, in any view; None = it has none.
    unsafe fn of(list: HWND, i: usize) -> Option<RECT> {
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(list, &mut cr);
        let file = ST.with(|c| c.try_borrow().is_ok_and(|st| (!this_pc(&st.dir) || searching()) && st.rows.get(i).is_some_and(|r| !r.hdr)));
        if !on() || !file { return None; }
        if custom_rows(list) {
            let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            if SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) == 0 { return None; }
            return Some(row_box(r.left, card_rect(r, cr)));
        }
        let r = picture(list, i, cr)?;
        let (x, y) = (r.left + sc(GRID_CARD_X), r.top + sc(GRID_CARD_TOP)); // on the card: a press beside it goes to the window
        Some(rc(x, y, x + sc(PX), y + sc(PX)))
    }

    /// The box over the whole list, in the header `r` of the Name column; None = the list has no boxes.
    pub(crate) fn all_box(r: RECT) -> Option<RECT> {
        let files = ST.with(|c| c.try_borrow().is_ok_and(|st| !this_pc(&st.dir) || searching()));
        (on() && files).then(|| row_box(r.left, r))
    }

    /// Whether every file and folder of `list` is selected. A group heading does not count.
    pub(crate) unsafe fn all_marked(list: HWND) -> bool {
        let Some((n, headings)) = ST.with(|c| c.try_borrow().ok().map(|st| (st.rows.len(), st.rows.iter().enumerate().filter(|(_, r)| r.hdr).map(|(i, _)| i).collect::<Vec<_>>()))) else { return false };
        let marked = headings.iter().filter(|&&i| SendMessageW(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0).count();
        n > headings.len() && SendMessageW(list, LVM_GETSELECTEDCOUNT, 0, 0) as usize - marked == n - headings.len()
    }

    /// Selects everything in `list`, or nothing.
    pub(crate) unsafe fn mark_all(list: HWND, mark: bool) {
        let mut it: LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED;
        it.state = if mark { LVIS_SELECTED } else { 0 };
        SendMessageW(list, LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
    }

    /// A press at `pt` on the header `hdr` of `list`: true if it was on the box, which then took all or none.
    pub(crate) unsafe fn press_all(list: HWND, hdr: HWND, pt: POINT) -> bool {
        let mut r: RECT = std::mem::zeroed();
        SendMessageW(hdr, HDM_GETITEMRECT, 0, &mut r as *mut _ as isize);
        let Some(r) = all_box(r).filter(|&r| near(r, pt)) else { return false };
        SetFocus(list);
        mark_all(list, !all_marked(list));
        InvalidateRect(hdr, &r, 0);
        true
    }

    /// A finger is not that exact.
    fn near(r: RECT, pt: POINT) -> bool {
        let d = sc(3);
        pt.x >= r.left - d && pt.x < r.right + d && pt.y >= r.top - d && pt.y < r.bottom + d
    }

    pub(crate) unsafe fn draw(dc: HDC, r: RECT, checked: bool) {
        fill(dc, r, if checked { pal().accent } else { pal().dim }, sc(4));
        if !checked { return fill(dc, rc(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1), listbg(), sc(3)); }
        let f = kept_font(11, 400, winrust_common::style::icon_face()) as HFONT;
        let old = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        text(dc, "\u{E73E}", r, listbg(), DT_CENTER);
        SelectObject(dc, old);
    }

    /// The boxes of the icon views, once the list painted its items.
    pub(crate) unsafe fn draw_all(list: HWND, dc: HDC) {
        if !on() { return; }
        for i in in_view(list) {
            let sel = SendMessageW(list, LVM_GETITEMSTATE, i as usize, LVIS_SELECTED as isize) != 0;
            if !sel && row_hot() != i { continue; }
            if let Some(r) = of(list, i as usize) { draw(dc, r, sel); }
        }
    }

    /// A press at `pt`: true if it was on a box, whose item then changed sides.
    pub(crate) unsafe fn press(list: HWND, pt: POINT) -> bool {
        let mut ht: LVHITTESTINFO = std::mem::zeroed();
        ht.pt = pt;
        let Ok(i) = usize::try_from(SendMessageW(list, LVM_HITTEST, 0, &mut ht as *mut _ as isize)) else { return false };
        if !of(list, i).is_some_and(|r| near(r, pt)) { return false; }
        SetFocus(list); // this also ends an open name box
        let sel = SendMessageW(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0;
        let mut it: LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        it.state = LVIS_FOCUSED | if sel { 0 } else { LVIS_SELECTED };
        SendMessageW(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
        SendMessageW(list, LVM_SETSELECTIONMARK, 0, i as isize);
        redraw_row(list, i as isize);
        true
    }
}
