#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::{Cell};

/// The grouped view's pictures are padded by a DPI-scaled amount, so its image list follows the DPI. A new list
/// replaces the old one: `reset_thumbs` has the rows ask again.
pub(crate) unsafe fn resize_group_images() {
    let (himl, glist) = ST.with_borrow(|s| (s.ghiml, s.glist));
    let (mut cx, mut cy) = (0, 0);
    let (w, h) = (thumb(), thumb() + sc(GROUP_HEAD_PAD));
    if himl == 0 || ImageList_GetIconSize(himl as _, &mut cx, &mut cy) == 0 || (cx, cy) == (w, h) { return; }
    let new = crate::replace_normal_imagelist(glist, himl, w, h);
    ST.with_borrow_mut(|s| s.ghiml = new);
    reset_thumbs();
}

/// How many group numbers the grouped icon list can hold: the eight dates, or one for each type of the folder.
fn group_count() -> usize { ST.with(|c| c.try_borrow().map_or(8, |s| s.groups.len().max(8))) }

/// Sizes the native group boxes so a heading row is one ROW_H tall in every state, folded or not, like the details
/// view's rows. The control's heading band is shorter than ROW_H; the difference is added as a blank bottom border
/// (`LVM_SETGROUPMETRICS`), which is the one group height knob the list view offers. It applies to every group, so an
/// unfolded group simply gets that much blank space under its last row; the border draws no line.
pub(crate) unsafe fn fit_group_metrics(list: HWND) {
    let mut band = 0;
    for b in 0..group_count() {
        let mut g: LVGROUP = std::mem::zeroed();
        g.cbSize = size_of::<LVGROUP>() as u32;
        g.mask = LVGF_ITEMS;
        g.iGroupId = b as i32 + 1;
        if SendMessageW(list, LVM_GETGROUPINFO, b + 1, &mut g as *mut _ as isize) < 0 || g.cItems == 0 { continue; }
        let mut r: RECT = std::mem::zeroed();
        if SendMessageW(list, LVM_GETGROUPRECT, b + 1, &mut r as *mut _ as isize) == 0 { continue; }
        let mut ir = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
        if SendMessageW(list, LVM_GETITEMRECT, g.iFirstItem as usize, &mut ir as *mut _ as isize) != 0 && ir.top > r.top {
            band = ir.top - r.top;
            break;
        }
    }
    if band <= 0 { band = HDR_H.get(); }
    if band <= 0 { return; }
    HDR_H.set(band);
    let bg = listbg();
    let mut gm: LVGROUPMETRICS = std::mem::zeroed();
    gm.cbSize = size_of::<LVGROUPMETRICS>() as u32;
    gm.mask = LVGMF_BORDERSIZE | LVGMF_BORDERCOLOR;
    gm.Bottom = (sc(ROW_H) - band).max(0) as u32;
    (gm.crLeft, gm.crTop, gm.crRight, gm.crBottom) = (bg, bg, bg, bg);
    SendMessageW(list, LVM_SETGROUPMETRICS, 0, &gm as *const _ as isize);
}

/// The grouped icon view is the system list view with real groups; its headings sit in a band at the top of each
/// group. Returns each present heading as (group number, heading row rect, folded), reading the real layout from the list.
/// After `fit_group_metrics` every group, folded or not, is at least one ROW_H tall, so every heading row is ROW_H
/// tall too (never past the next heading or the bottom of the view).
pub(crate) unsafe fn icon_heading_bands(list: HWND) -> Vec<(usize, RECT, bool)> {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let mut header_h = HDR_H.get();
    let fallback = if header_h > 0 { header_h } else { sc(26) };
    let mut found: Vec<(usize, i32, bool, i32)> = Vec::new(); // bucket, top, folded, band bottom
    for b in 0..group_count() {
        let mut g: LVGROUP = std::mem::zeroed();
        g.cbSize = size_of::<LVGROUP>() as u32;
        g.mask = LVGF_STATE | LVGF_ITEMS;
        g.stateMask = LVGS_COLLAPSED;
        g.iGroupId = b as i32 + 1;
        if SendMessageW(list, LVM_GETGROUPINFO, b + 1, &mut g as *mut _ as isize) < 0 { continue; }
        let mut r: RECT = std::mem::zeroed();
        if SendMessageW(list, LVM_GETGROUPRECT, b + 1, &mut r as *mut _ as isize) == 0 { continue; }
        let folded = g.state & LVGS_COLLAPSED != 0;
        let mut item_top = None;
        if !folded && g.cItems > 0 {
            // an unfolded group's first item sits right under its heading: the gap is the heading band
            let mut ir = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            if SendMessageW(list, LVM_GETITEMRECT, g.iFirstItem as usize, &mut ir as *mut _ as isize) != 0 && ir.bottom > ir.top && ir.top > r.top {
                item_top = Some(ir.top);
                header_h = ir.top - r.top;
            }
        }
        let bottom = item_top.unwrap_or(r.top + fallback);
        if bottom > r.top { found.push((b, r.top, folded, bottom)); }
    }
    if header_h <= 0 { header_h = sc(26); }
    HDR_H.set(header_h);
    // small icons have no blank strip above their first row, as the pictures do: the heading keeps to its own band
    heading_rows(found, grid_right(cr.right), cr.bottom, if viewmode::small() { header_h } else { sc(ROW_H) })
}

/// Builds the heading rows from the groups' boxes: `found` holds (bucket, group top, folded, band bottom) in any order.
/// Each row starts at its group's top and is one `row_h` tall, clamped by the next group and the view's bottom.
pub(crate) fn heading_rows(mut found: Vec<(usize, i32, bool, i32)>, right: i32, client_bottom: i32, row_h: i32) -> Vec<(usize, RECT, bool)> {
    found.sort_by_key(|f| f.1);
    let mut out = Vec::with_capacity(found.len());
    for i in 0..found.len() {
        let (b, top, folded, natural) = found[i];
        let limit = found.get(i + 1).map_or(client_bottom, |n| n.1).min(client_bottom);
        let bottom = (top + row_h).min(limit).max(natural.min(limit));
        if bottom > top { out.push((b, rc(0, top, right, bottom), folded)); }
    }
    out
}

/// Number of the group whose heading is at client point (x, y) of the grouped icon list, if any.
pub(crate) unsafe fn heading_at(list: HWND, x: i32, y: i32) -> Option<usize> {
    icon_heading_bands(list).into_iter().find(|(_, band, _)| y >= band.top && y < band.bottom && x < band.right).map(|(b, _, _)| b)
}

/// Paints a group heading in one style for both views: a chevron (folded / unfolded), the title in the accent colour,
/// a hairline underneath and the soft hover tint; the chevron and title sit exactly like the details view's rows.
pub(crate) unsafe fn draw_group_heading(dc: HDC, area: RECT, title: &str, folded: bool, hot: bool) {
    let bg = listbg();
    fill_rect_solid(dc, &area, bg);
    if hot { fill(dc, area, mix(bg, pal().text, 0.055), 0); }
    SetBkMode(dc, TRANSPARENT as i32);
    let x0 = area.left + sc(14);
    let glyph = kept_font(11, 400, winrust_common::style::icon_face()) as HFONT;
    let ofg = SelectObject(dc, glyph);
    text(dc, if folded { "\u{E76C}" } else { "\u{E70D}" }, rc(x0, area.top + sc(7).min((area.bottom - area.top - sc(23)).max(0)), x0 + sc(18), area.bottom), pal().dim, DT_LEFT);
    SelectObject(dc, ofg);
    let of = SelectObject(dc, list_fonts().0 as HFONT);
    text(dc, title, rc(x0 + sc(20), area.top + sc(8).min((area.bottom - area.top - sc(22)).max(0)), area.right, area.bottom), pal().accent, DT_LEFT);
    SelectObject(dc, of);
    fill(dc, rc(area.left + sc(16), area.bottom - 1, area.right - sc(16), area.bottom), pal().line, 0);
}

/// Custom draw of the grouped icon list: the list paints groups and items; its headings are painted over in the
/// same style as the details view's heading rows once the list is done.
pub(crate) unsafe fn grouped_icons_draw(lp: LPARAM) -> LRESULT {
    let cd = &*(lp as *const NMLVCUSTOMDRAW);
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => CDRF_NOTIFYPOSTPAINT as isize,
        CDDS_POSTPAINT => {
            let (list, dc) = (cd.nmcd.hdr.hwndFrom, cd.nmcd.hdc);
            let hot = HDRHOT.get();
            for (b, band, folded) in icon_heading_bands(list) {
                let title = ST.with(|c| c.try_borrow().ok().and_then(|s| s.groups.get(b).cloned())).unwrap_or_default();
                draw_group_heading(dc, band, &title, folded, hot == b as isize);
            }
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(list, &mut cr);
            draw_link_arrows(list, dc, cr, false);
            checks::draw_all(list, dc);
            CDRF_DODEFAULT as isize
        }
        _ => CDRF_DODEFAULT as isize,
    }
}

/// An image-list icon at about 45 % strength over what is already painted (the row's background).
pub(crate) unsafe fn draw_dimmed(himl: isize, icon: i32, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
    let (mdc, bmp) = (CreateCompatibleDC(dc), CreateCompatibleBitmap(dc, w, h));
    let old = SelectObject(mdc, bmp);
    BitBlt(mdc, 0, 0, w, h, dc, x, y, SRCCOPY);
    ImageList_Draw(himl as _, icon, mdc, 0, 0, ILD_TRANSPARENT);
    let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 115, AlphaFormat: 0 };
    AlphaBlend(dc, x, y, w, h, mdc, 0, 0, w, h, bf);
    SelectObject(mdc, old);
    DeleteObject(bmp);
    DeleteDC(mdc);
}

thread_local! {
    pub(crate) static COL_W: Cell<[i32; 3]> = const { Cell::new([0; 3]) }; // current widths of Date modified, Type, Size (0: not measured yet)
    pub(crate) static COL_MIN: Cell<[i32; 3]> = const { Cell::new([0; 3]) }; // their smallest widths: the header and the widest value must fit
    pub(crate) static COLDIM: Cell<Option<(usize, i32)>> = const { Cell::new(None) }; // divider drag: column and its left edge
}
