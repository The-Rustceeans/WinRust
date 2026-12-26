//! Clipboard history GDI card and DIB preview painting.

use super::*;
use super::pack::stretch;
use super::store::dib_dims;
use super::layout::*;
use super::panel::mk_font;

unsafe fn draw_card_border(dc: HDC, r: RECT, fill_c: u32, border_c: u32, border_px: i32, rad: i32) {
    if crate::style().light() && !crate::style().square() {
        crate::fill(dc, RECT { top: r.top + crate::sc(1), bottom: r.bottom + crate::sc(2), ..r }, crate::mix(crate::pal().bg, crate::pal().dim, 0.16), rad);
    }
    crate::fill(dc, r, border_c, rad);
    let inner = RECT {
        left: r.left + border_px,
        top: r.top + border_px,
        right: r.right - border_px,
        bottom: r.bottom - border_px,
    };
    if inner.right > inner.left && inner.bottom > inner.top {
        crate::fill(dc, inner, fill_c, (rad - border_px).max(0));
    }
}

/// `thumb`: the small picture of an image of `w` x `h`.
unsafe fn draw_dib_preview(dc: HDC, thumb: &[u8], w: i32, h: i32, dst: RECT) {
    let Some((tw, th)) = dib_dims(thumb) else { return };
    let (dw, dh) = fit_image(w, h, dst.right - dst.left, dst.bottom - dst.top);
    let left = dst.left;
    let top = dst.top + ((dst.bottom - dst.top) - dh) / 2;
    let img_rc = RECT { left, top, right: left + dw, bottom: top + dh };

    let saved = SaveDC(dc);
    if !crate::style().square() {
        let rgn = CreateRoundRectRgn(img_rc.left, img_rc.top, img_rc.right + 1, img_rc.bottom + 1, crate::sc(8), crate::sc(8));
        if !rgn.is_null() {
            ExtSelectClipRgn(dc, rgn, RGN_AND);
            DeleteObject(rgn);
        }
    }
    stretch(dc, thumb, tw, th, img_rc);
    RestoreDC(dc, saved);
}

pub(super) unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hw, &mut cr);
    let (w, h) = (cr.right.max(1), cr.bottom.max(1));

    let dc = CreateCompatibleDC(wdc);
    let bmp = CreateCompatibleBitmap(wdc, w, h);
    let old_bmp = SelectObject(dc, bmp);
    SetBkMode(dc, TRANSPARENT as i32);
    winrust_common::dwrite::begin_text_frame(dc, w, h);

    let p = crate::pal();
    let light = crate::style().light();
    let bg = p.bg;
    let card_bg = winrust_common::style::card();
    let card_hover = if light { crate::mix(card_bg, p.accent, 0.06) } else { crate::mix(card_bg, p.text, 0.05) };
    let card_edge = if light { crate::mix(bg, p.line, 0.9) } else { crate::mix(card_bg, p.text, 0.08) };

    let outer_edge = if light { crate::mix(bg, p.dim, 0.3) } else { crate::mix(bg, p.text, 0.12) };
    crate::fill(dc, cr, outer_edge, 0);
    let inner_cr = RECT { left: 1, top: 1, right: (w - 1).max(1), bottom: (h - 1).max(1) };
    crate::fill(dc, inner_cr, bg, 0);
    winrust_common::style::backdrop(dc, inner_cr, crate::sc(100) as f32 / 100.0);

    let ui = winrust_common::style::ui_face();
    let ico = winrust_common::style::icon_face();
    let f_title = mk_font(15, FW_SEMIBOLD as i32, ui);
    let f_body = mk_font(13, FW_NORMAL as i32, ui);
    let f_small = mk_font(11, FW_NORMAL as i32, ui);
    let f_btn = mk_font(12, FW_MEDIUM as i32, ui);
    let f_glyph = mk_font(13, FW_NORMAL as i32, ico);
    let f_glyph_lg = mk_font(16, FW_NORMAL as i32, ico);

    let (scroll, sel, hover) = PANEL.with_borrow(|st| st.as_ref().map_or((0, 0, None), |s| (s.scroll, s.sel, s.hover)));
    let query = PANEL.with_borrow(|st| st.as_ref().map_or(String::new(), |s| s.query.clone()));

    // Top drag pill handle (matches Windows 11 clipboard flyout).
    crate::fill(dc, rc(PANEL_W / 2 - 18, 10, PANEL_W / 2 + 18, 13), crate::mix(bg, p.dim, 0.45), crate::sc(3));

    // Close × button at top-right.
    let close_rc = close_btn_rect();
    if hover == Some(Hit::Close) {
        crate::fill(dc, close_rc, crate::mix(bg, p.text, 0.10), crate::sc(6));
    }
    SelectObject(dc, f_glyph);
    crate::text(dc, "\u{E711}", close_rc, if hover == Some(Hit::Close) { p.text } else { p.dim }, DT_CENTER);

    // Header row: Clipboard icon + title on left, "Clear all" flush with card right edge. While a search is typed
    // (#3397) its text stands where the title is, under a magnifier.
    SelectObject(dc, f_glyph_lg);
    crate::text(dc, if query.is_empty() { "\u{E77F}" } else { "\u{E721}" }, rc(PAD_X, 30, PAD_X + 22, 56), p.accent, DT_CENTER);
    SelectObject(dc, f_title);
    let title = winrust_common::t!("Буфер обмена", "Clipboard", ar: "الحافظة", ja: "クリップボード", pt: "Área de transferência", zh: "剪贴板", es: "Portapapeles", de: "Zwischenablage", fr: "Presse-papiers", tr: "Pano", tw: "剪貼簿", uk: "Буфер обміну");
    crate::text(dc, if query.is_empty() { title } else { &query }, rc(PAD_X + 26, 30, PANEL_W - PAD_X - 96, 56), p.text, DT_LEFT | DT_END_ELLIPSIS);

    search::with_view(|v| {
        if !v.is_empty() {
            let clr_rc = clear_btn_rect();
            let has_unpinned = v.iter().any(|e| !e.kept());
            let clr_label = winrust_common::t!("Очистить всё", "Clear all", ar: "مسح الكل", ja: "すべてクリア", pt: "Limpar tudo", zh: "全部清除", es: "Borrar todo", de: "Alle löschen", fr: "Tout effacer", tr: "Hepsini temizle", tw: "全部清除", uk: "Очистити все");
            let hot = has_unpinned && hover == Some(Hit::Clear);
            let cfill = if hot { crate::mix(card_bg, p.text, 0.08) } else { card_bg };
            draw_card_border(dc, clr_rc, cfill, card_edge, 1, crate::sc(6));
            SelectObject(dc, f_btn);
            crate::text(dc, clr_label, clr_rc, if has_unpinned { p.text } else { p.dim }, DT_CENTER);
        }

        let (_, panel_h) = content_and_panel_h(v);
        if v.is_empty() && !query.is_empty() {
            SelectObject(dc, f_glyph_lg);
            crate::text(dc, "\u{E721}", rc(0, HEAD_H + 30, PANEL_W, HEAD_H + 62), p.dim, DT_CENTER);
            SelectObject(dc, f_title);
            let none = winrust_common::t!("Ничего не найдено", "No matches", ar: "لا توجد نتائج", ja: "一致する項目はありません", pt: "Nenhum resultado", zh: "没有匹配项", es: "Sin coincidencias", de: "Keine Treffer", fr: "Aucun résultat", tr: "Eşleşme yok", tw: "沒有相符的項目", uk: "Нічого не знайдено");
            crate::text(dc, none, rc(PAD_X, HEAD_H + 66, PANEL_W - PAD_X, HEAD_H + 92), p.text, DT_CENTER);
            return;
        }
        if v.is_empty() {
            SelectObject(dc, f_glyph_lg);
            crate::text(dc, "\u{E77F}", rc(0, HEAD_H + 30, PANEL_W, HEAD_H + 62), p.dim, DT_CENTER);
            SelectObject(dc, f_title);
            let empty_t = winrust_common::t!("Буфер обмена пуст", "Nothing here yet", ar: "لا شيء هنا بعد", ja: "履歴は空です", pt: "Nada aqui ainda", zh: "剪贴板为空", es: "El portapapeles está vacío", de: "Zwischenablage ist leer", fr: "Presse-papiers vide", tr: "Pano geçmişi boş", tw: "剪貼簿是空的", uk: "Буфер обміну порожній");
            crate::text(dc, empty_t, rc(PAD_X, HEAD_H + 66, PANEL_W - PAD_X, HEAD_H + 92), p.text, DT_CENTER);
            SelectObject(dc, f_small);
            let empty_s = empty_hint(winrust_common::shortcuts::get(winrust_common::shortcuts::Action::BarSnip));
            let sr = rc(PAD_X + 12, HEAD_H + 96, PANEL_W - PAD_X - 12, HEAD_H + 146);
            winrust_common::dwrite::draw_text(dc, &empty_s, sr, p.dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
            return;
        }

        // Clip card list strictly below the header so scrolling never bleeds over the title.
        let view_top = crate::sc(HEAD_H);
        let view_bot = h - crate::sc(6);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, view_top, w, view_bot);

        for (i, (top, bottom)) in card_spans(v).into_iter().enumerate() {
        let (card, rem_rc, pin_rc, lock_rc) = card_rects(top, bottom, scroll);
            if card.bottom <= view_top || card.top >= view_bot {
                continue;
            }
            let entry = &v[i];
            let is_sel = i == sel;
            let is_hot = matches!(hover, Some(Hit::Card(j) | Hit::Remove(j) | Hit::Pin(j) | Hit::Protect(j)) if j == i);
            let bg_c = if is_hot { card_hover } else { card_bg };
            let (b_col, b_px) = if is_sel { (p.accent, crate::sc(2).max(2)) } else { (card_edge, 1) };
            draw_card_border(dc, card, bg_c, b_col, b_px, crate::sc(10));

            let content_r = RECT {
                left: card.left + crate::sc(12),
                top: card.top + crate::sc(9),
            right: lock_rc.left - crate::sc(8),
                bottom: card.bottom - crate::sc(9),
            };
            match &entry.content {
                Content::Text(s) => {
                    SelectObject(dc, f_body);
                    winrust_common::dwrite::draw_text(dc, &preview_text(s), content_r, p.text, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
                }
                Content::Files(f) => {
                    // a file glyph, the name (and how many more), the folder under it; dim when the file is gone
                    let (ink, gone) = if files::gone(f) { (p.dim, true) } else { (p.text, false) };
                    SelectObject(dc, f_glyph_lg);
                    crate::text(dc, "\u{E8A5}", RECT { right: content_r.left + crate::sc(22), bottom: content_r.top + crate::sc(24), ..content_r }, if gone { p.dim } else { p.accent }, DT_CENTER);
                    let lines = RECT { left: content_r.left + crate::sc(30), ..content_r };
                    SelectObject(dc, f_body);
                    winrust_common::dwrite::draw_text(dc, &files::title(f), RECT { bottom: lines.top + crate::sc(24), ..lines }, ink, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                    SelectObject(dc, f_small);
                    winrust_common::dwrite::draw_text(dc, files::folder(f), RECT { top: lines.top + crate::sc(26), ..lines }, p.dim, DT_LEFT | DT_TOP | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX);
                }
                Content::Image { thumb, w: iw, h: ih, .. } => {
                    let img_area = RECT { bottom: content_r.bottom - crate::sc(16), ..content_r };
                    draw_dib_preview(dc, thumb, *iw, *ih, img_area);
                    SelectObject(dc, f_small);
                    let dim_rc = RECT { top: content_r.bottom - crate::sc(15), ..content_r };
                    let tag = winrust_common::t!("Изображение", "Image", ar: "صورة", ja: "画像", pt: "Imagem", zh: "图片", es: "Imagen", de: "Bild", fr: "Image", tr: "Görsel", tw: "圖片", uk: "Зображення");
                    crate::text(dc, &format!("{tag} · {iw}×{ih}"), dim_rc, p.dim, DT_LEFT);
                }
            }

            // Right-column action buttons: Remove (×) on top, Pin on bottom (matching Win11 layout).
            let rem_hot = hover == Some(Hit::Remove(i));
            if rem_hot {
                crate::fill(dc, rem_rc, crate::mix(bg_c, crate::BAD, 0.22), crate::sc(6));
            }
            SelectObject(dc, f_glyph);
            crate::text(dc, "\u{E711}", rem_rc, if rem_hot { crate::BAD } else { p.dim }, DT_CENTER);

            let pin_hot = hover == Some(Hit::Pin(i));
            if entry.pinned {
                crate::fill(dc, pin_rc, crate::mix(bg_c, p.accent, if pin_hot { 0.28 } else { 0.16 }), crate::sc(6));
            } else if pin_hot {
                crate::fill(dc, pin_rc, crate::mix(bg_c, p.text, 0.10), crate::sc(6));
            }
            // \u{E718} = Pin (angled), \u{E840} = Pinned (solid/upright) in Segoe MDL2 / Fluent Icons.
            crate::text(dc, if entry.pinned { "\u{E840}" } else { "\u{E718}" }, pin_rc, if entry.pinned { p.accent } else if pin_hot { p.text } else { p.dim }, DT_CENTER);
        let lock_hot = hover == Some(Hit::Protect(i));
        if entry.protected || lock_hot {
            crate::fill(dc, lock_rc, crate::mix(bg_c, p.accent, if lock_hot { 0.28 } else { 0.16 }), crate::sc(6));
        }
        let lock = if entry.protected { "\u{E72E}" } else { "\u{E785}" };
        crate::text(dc, lock, lock_rc, if entry.protected { p.accent } else { p.dim }, DT_CENTER);
        if lock_hot || pin_hot {
            let label = if lock_hot {
                winrust_common::t!("Защита от очистки", "Keep on clear", ar: "الاحتفاظ عند المسح", zh: "防清空，保留原位", tw: "清除時保留", ja: "クリア時に残す", pt: "Manter ao limpar", cs: "Ponechat při vymazání", es: "Conservar al borrar", de: "Beim Leeren behalten", fr: "Garder à l’effacement", tr: "Temizlerken koru", ko: "지울 때 유지", uk: "Захист від очищення")
            } else {
                winrust_common::t!("Закрепить вверху", "Pin to top", ar: "التثبيت في الأعلى", zh: "置顶并防清空", tw: "置頂並保留", ja: "先頭に固定", pt: "Fixar no topo", cs: "Připnout nahoru", es: "Fijar arriba", de: "Oben anheften", fr: "Épingler en haut", tr: "Üste sabitle", ko: "맨 위에 고정", uk: "Закріпити вгорі")
            };
            let hint = RECT { left: content_r.left, right: content_r.right, ..lock_rc };
            winrust_common::dwrite::flush_text_frame();
            crate::fill(dc, hint, p.text, crate::sc(6));
            SelectObject(dc, f_small);
            crate::text(dc, label, hint, bg_c, DT_CENTER);
        }
        }

        // Subtle scrollbar thumb when content exceeds viewport.
        let ms = max_scroll(v, panel_h);
        if ms > 0 {
            let (content_h, _) = content_and_panel_h(v);
            let track_t = view_top + crate::sc(4);
            let track_h = (view_bot - track_t - crate::sc(4)).max(1);
            let thumb_h = ((track_h as f32 * (panel_h - HEAD_H) as f32 / content_h.max(1) as f32) as i32).clamp(crate::sc(24), track_h);
            let thumb_y = track_t + ((track_h - thumb_h) as f32 * (scroll as f32 / ms as f32)) as i32;
            let bar_rc = RECT { left: w - crate::sc(6), top: thumb_y, right: w - crate::sc(3), bottom: thumb_y + thumb_h };
            crate::fill(dc, bar_rc, crate::mix(bg, p.dim, 0.55), crate::sc(3));
        }

        RestoreDC(dc, saved);
    });

    winrust_common::dwrite::finish_text_frame();
    BitBlt(wdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    for f in [f_title, f_body, f_small, f_btn, f_glyph, f_glyph_lg] {
        DeleteObject(f as _);
    }
    SelectObject(dc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hw, &ps);
}

