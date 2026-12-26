//! Screenshot notice bar labels, hit testing, icons, and thumbnail helpers.

use super::*;

/// What each button on the screenshot's notice says (the ‹ › arrows say nothing: they are glyphs).
pub(super) fn notice_label(b: shot::NoticeBtn) -> String {
    match b {
        shot::NoticeBtn::Folder => t!("Открыть папку", "Open folder", ar: "فتح المجلد", ja: "フォルダーを開く", pt: "Abrir pasta", zh: "打开文件夹", es: "Abrir carpeta", de: "Ordner öffnen", fr: "Ouvrir le dossier", tr: "Klasörü aç", tw: "開啟資料夾", ko: "폴더 열기", uk: "Відкрити теку", pl: "Otwórz folder").to_string(),
        shot::NoticeBtn::Copy => t!("Копировать", "Copy", ar: "نسخ", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати", pl: "Kopiuj").to_string(),
        shot::NoticeBtn::Edit if shot::notice_video() => t!("Открыть", "Open", ar: "فتح", ja: "開く", pt: "Abrir", zh: "打开", cs: "Otevřít", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити", pl: "Otwórz").to_string(),
        shot::NoticeBtn::Edit => t!("Изменить", "Edit", ar: "تحرير", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Modifier", tr: "Düzenle", tw: "編輯", ko: "편집", uk: "Змінити", pl: "Edytuj").to_string(),
        shot::NoticeBtn::Close => t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", ko: "닫기", uk: "Закрити", pl: "Zamknij").to_string(),
        shot::NoticeBtn::Prev | shot::NoticeBtn::Next => String::new(),
    }
}

/// The point a click arrived at, in the tip's client pixels (from WM_LBUTTONUP's lParam).
pub(super) fn tip_xy(lp: LPARAM) -> (i32, i32) {
    let l = lp as usize;
    (((l & 0xFFFF) as u16) as i16 as i32, (((l >> 16) & 0xFFFF) as u16) as i16 as i32)
}

/// The notice's button under the point, if any.
pub(super) fn notice_btn_at(x: i32, y: i32) -> Option<shot::NoticeBtn> {
    TIP_BTNS.with_borrow(|b| b.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(_, b)| *b))
}

/// The notice's button under the pointer right now: the bar styles it live as its fade line ticks.
pub(super) unsafe fn hot_notice_btn() -> Option<shot::NoticeBtn> {
    let tw = TIPWND.get();
    if tw.is_null() || IsWindowVisible(tw) == 0 {
        return None;
    }
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    ScreenToClient(tw, &mut p);
    notice_btn_at(p.x, p.y)
}

/// The pointer is over the tip window: a notice holds its fade while it is.
pub(crate) fn pointer_on_tip() -> bool {
    let tw = TIPWND.get();
    if tw.is_null() || unsafe { IsWindowVisible(tw) == 0 } {
        return false;
    }
    unsafe {
        let (mut pt, mut tr): (POINT, RECT) = (zeroed(), zeroed());
        GetCursorPos(&mut pt);
        GetWindowRect(tw, &mut tr);
        pt.x >= tr.left && pt.x < tr.right && pt.y >= tr.top && pt.y < tr.bottom
    }
}

/// The notice's bar repaints: its fade line and hover states move with time (timer 6's tick).
pub(crate) fn repaint_tip() {
    unsafe { InvalidateRect(TIPWND.get(), null(), 0) }; // no erase: the paint covers every pixel itself
}

/// The notice's picture as a bitmap: GDI+ reads the file once, GDI stretches it into the bar afterwards.
unsafe fn thumb_of(path: &str) -> Option<HBITMAP> {
    use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromFile, GdipCreateHBITMAPFromBitmap, GdipDisposeImage, GpBitmap};
    if let Some(hb) = TIP_THUMB.with_borrow(|t| t.as_ref().filter(|(p, _)| p == path).map(|(_, hb)| *hb)) {
        return Some(hb);
    }
    if let Some((_, hb)) = TIP_THUMB.with_borrow_mut(|t| t.take()) {
        DeleteObject(hb);
    }
    let mut bm: *mut GpBitmap = null_mut();
    if GdipCreateBitmapFromFile(wide(path).as_ptr(), &mut bm) != 0 || bm.is_null() {
        return None;
    }
    let mut hb: HBITMAP = null_mut();
    let ok = GdipCreateHBITMAPFromBitmap(bm as _, &mut hb, 0xFF00_0000) == 0 && !hb.is_null();
    GdipDisposeImage(bm as _);
    if !ok {
        return None;
    }
    TIP_THUMB.set(Some((path.to_string(), hb)));
    Some(hb)
}

/// The notice's picture is not on screen anymore: its bitmap goes too.
pub(super) fn thumb_drop() {
    TIP_THUMB.with_borrow_mut(|t| {
        if let Some((_, hb)) = t.take() {
            unsafe { DeleteObject(hb) };
        }
    });
}

/// The notice's icons: the prototype's SVGs, drawn as GDI+ paths — anti-aliased strokes with round caps and
/// joins, crisp at any DPI, palette-coloured. No icon font is asked for, so nothing can ever come out as a
/// missing-glyph box.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum NoticeIcon { ChevL, ChevR, Copy, Edit, Folder, Close, Camera }

/// One figure on the icon's path, in the glyph's 24-unit box mapped into the button (`o`: the box's top-left
/// in pixels, `k`: pixels per unit); `close` joins the last point back to the first.
unsafe fn icon_lines(path: *mut GpPath, o: (f32, f32), k: f32, pts: &[(f32, f32)], close: bool) {
    use windows_sys::Win32::Graphics::GdiPlus::{GdipAddPathLine2, GdipClosePathFigure, GdipStartPathFigure, PointF};
    let v: Vec<PointF> = pts.iter().map(|&(x, y)| PointF { X: o.0 + x * k, Y: o.1 + y * k }).collect();
    if close {
        GdipStartPathFigure(path);
    }
    GdipAddPathLine2(path, v.as_ptr(), v.len() as i32);
    if close {
        GdipClosePathFigure(path);
    }
}

/// A rounded rectangle figure on the icon's path, in the glyph's own units (the way paint.rs fills its pills).
unsafe fn icon_round_rect(path: *mut GpPath, o: (f32, f32), k: f32, x: f32, y: f32, w: f32, h: f32, d: f32) {
    use windows_sys::Win32::Graphics::GdiPlus::{GdipAddPathArc, GdipClosePathFigure, GdipStartPathFigure};
    let (x, y, w, h, d) = (o.0 + x * k, o.1 + y * k, w * k, h * k, d * k);
    GdipStartPathFigure(path);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
}

/// One icon of the notice's bar, drawn centred in `r`. `c` is a COLORREF; the stroke is its opaque ARGB.
pub(super) unsafe fn notice_icon(dc: HDC, i: NoticeIcon, r: RECT, c: u32) {
    use windows_sys::Win32::Graphics::GdiPlus::{FillModeAlternate, GdipAddPathEllipse, GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawPath, GdipSetPenEndCap, GdipSetPenLineJoin, GdipSetPenStartCap, GdipSetPixelOffsetMode, GdipSetSmoothingMode, GpGraphics, GpPath, GpPen, LineCapRound, LineJoinRound, PixelOffsetModeHalf, SmoothingModeAntiAlias, UnitPixel};
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf); // pixel i spans [i, i+1): straight edges stay crisp
    let (rw, rh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let s = rw.min(rh).max(1.0); // the glyphs keep their margins inside the 24-unit box
    let (o, k) = ((r.left as f32 + (rw - s) / 2.0, r.top as f32 + (rh - s) / 2.0), s / 24.0);
    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    if !path.is_null() {
        match i {
            NoticeIcon::ChevL => icon_lines(path, o, k, &[(15.0, 5.0), (8.5, 12.0), (15.0, 19.0)], false),
            NoticeIcon::ChevR => icon_lines(path, o, k, &[(9.0, 5.0), (15.5, 12.0), (9.0, 19.0)], false),
            NoticeIcon::Copy => {
                icon_round_rect(path, o, k, 9.5, 9.5, 12.0, 12.0, 2.5); // the page behind
                icon_lines(path, o, k, &[(15.0, 5.0), (4.0, 5.0), (2.5, 6.5), (2.5, 17.0), (4.0, 18.5), (15.0, 18.5)], false); // the page in front
            }
            NoticeIcon::Edit => {
                icon_lines(path, o, k, &[(16.5, 3.5), (19.5, 6.5), (7.0, 19.0), (3.0, 20.0), (4.0, 16.0)], true); // the pencil
                icon_lines(path, o, k, &[(12.0, 20.0), (21.0, 20.0)], false); // the line it writes on
            }
            NoticeIcon::Folder => icon_lines(path, o, k, &[(22.0, 18.5), (20.0, 20.5), (4.0, 20.5), (2.0, 18.5), (2.0, 5.0), (4.0, 3.0), (9.0, 3.0), (11.0, 6.0), (20.0, 6.0), (22.0, 8.0)], true),
            NoticeIcon::Close => {
                icon_lines(path, o, k, &[(6.5, 6.5), (17.5, 17.5)], false);
                icon_lines(path, o, k, &[(17.5, 6.5), (6.5, 17.5)], false);
            }
            NoticeIcon::Camera => {
                icon_round_rect(path, o, k, 2.5, 7.0, 19.0, 13.0, 2.5); // the body
                icon_lines(path, o, k, &[(8.0, 7.0), (9.5, 4.0), (14.5, 4.0), (16.0, 7.0)], false); // the top bump
                GdipAddPathEllipse(path, o.0 + 8.5 * k, o.1 + 9.5 * k, 7.0 * k, 7.0 * k); // the lens
            }
        }
        let argb = 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255); // COLORREF -> ARGB
        let mut pen: *mut GpPen = null_mut();
        GdipCreatePen1(argb, (2.2 * k).max(1.0), UnitPixel, &mut pen);
        if !pen.is_null() {
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
    }
    GdipDeleteGraphics(g);
}

/// Aspect-preserving rectangle centered inside `(dw, dh)` for a source bitmap of size `(sw, sh)`.
fn fit_thumb(sw: i32, sh: i32, dw: i32, dh: i32) -> (i32, i32, i32, i32) {
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
        return (0, 0, dw.max(0), dh.max(0));
    }
    let k = (dw as f64 / sw as f64).min(dh as f64 / sh as f64);
    let w = (sw as f64 * k).round().max(1.0) as i32;
    let h = (sh as f64 * k).round().max(1.0) as i32;
    ((dw - w) / 2, (dh - h) / 2, w.min(dw), h.min(dh))
}

unsafe fn draw_bitmap_thumb(dc: HDC, r: RECT, hb: HBITMAP, preserve_aspect: bool) -> bool {
    let mut bm: BITMAP = zeroed();
    if GetObjectW(hb as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) <= 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
        return false;
    }
    let (rw, rh) = (r.right - r.left, r.bottom - r.top);
    let (dx, dy, dw, dh) = if preserve_aspect {
        fill(dc, r, mix(pal().bg, pal().hover, 0.6), 0);
        fit_thumb(bm.bmWidth, bm.bmHeight, rw, rh)
    } else {
        (0, 0, rw, rh)
    };
    let mdc = CreateCompatibleDC(dc);
    if mdc.is_null() {
        return false;
    }
    let old = SelectObject(mdc, hb as _);
    SetStretchBltMode(dc, HALFTONE);
    SetBrushOrgEx(dc, 0, 0, null_mut());
    let ok = StretchBlt(dc, r.left + dx, r.top + dy, dw, dh, mdc, 0, 0, bm.bmWidth, bm.bmHeight, SRCCOPY) != 0;
    SelectObject(mdc, old);
    DeleteDC(mdc);
    ok
}

/// The notice's picture card: the shot scaled into a rounded frame, or a camera glyph when the file is gone.
pub(super) unsafe fn draw_thumb(dc: HDC, r: RECT, path: &str) {
    let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, rr(8), rr(8));
    SelectClipRgn(dc, rgn);
    let drew = if let Some(hb) = shot::notice_bmp() {
        draw_bitmap_thumb(dc, r, hb, true)
    } else if let Some(hb) = thumb_of(path) {
        draw_bitmap_thumb(dc, r, hb, false)
    } else {
        false
    };
    SelectClipRgn(dc, null_mut());
    DeleteObject(rgn);
    if !drew {
        fill(dc, r, mix(pal().bg, pal().hover, 0.6), sc(8));
        notice_icon(dc, NoticeIcon::Camera, RECT { left: (r.left + r.right - sc(26)) / 2, top: (r.top + r.bottom - sc(26)) / 2, right: (r.left + r.right + sc(26)) / 2, bottom: (r.top + r.bottom + sc(26)) / 2 }, pal().dim); // the camera: the file did not read
    }
    let b = CreateSolidBrush(pal().line);
    FrameRect(dc, &r, b);
    DeleteObject(b);
}

/// One word's width in the bar's font (already selected on `dc`).
pub(super) unsafe fn text_w(dc: HDC, s: &str) -> i32 {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_NOPREFIX | DT_SINGLELINE);
    r.right
}

#[cfg(test)]
mod tests {
    use super::fit_thumb;

    #[test]
    fn fit_thumb_preserves_aspect_ratio_and_centers() {
        assert_eq!(fit_thumb(100, 100, 72, 44), (14, 0, 44, 44));
        assert_eq!(fit_thumb(1920, 1080, 72, 44), (0, 1, 72, 41));
        assert_eq!(fit_thumb(0, 100, 72, 44), (0, 0, 72, 44));
    }
}

