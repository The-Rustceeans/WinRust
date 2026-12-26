//! The magnifier and eyedropper read the original, never the darkened overlay.
use super::*;

pub(super) fn enabled() -> bool { crate::opt(crate::Opt::ShotLens) != 0 }

fn value(c: u32, rgb: bool) -> String {
    let (r, g, b) = (c & 255, (c >> 8) & 255, (c >> 16) & 255);
    if rgb { format!("RGB({r}, {g}, {b})") } else { format!("#{r:02X}{g:02X}{b:02X}") }
}

fn adjust(r: Rect, bounds: Rect, (dx, dy): (i32, i32), ctrl: bool, shift: bool) -> Rect {
    if ctrl {
        Rect { left: (r.left + dx).clamp(bounds.left, r.right - 3), top: (r.top + dy).clamp(bounds.top, r.bottom - 3), ..r }
    } else if shift {
        Rect { right: (r.right + dx).clamp(r.left + 3, bounds.right), bottom: (r.bottom + dy).clamp(r.top + 3, bounds.bottom), ..r }
    } else { ui::apply_move(r, (0, 0), (dx, dy), bounds) }
}

pub(super) unsafe fn nudge(hw: HWND, key: u16, ctrl: bool, shift: bool) {
    let d = match key { VK_LEFT => (-1, 0), VK_RIGHT => (1, 0), VK_UP => (0, -1), _ => (0, 1) };
    let moved = ST.with_borrow_mut(|state| {
        let s = state.as_mut()?;
        let r = s.sel.filter(|r| s.drag.is_none() && r.w() >= 3 && r.h() >= 3)?;
        let next = adjust(r, Rect { left: 0, top: 0, right: s.w, bottom: s.h }, d, ctrl, shift);
        s.sel = Some(next);
        if !ctrl && !shift {
            let offset = |p: &mut (i32, i32)| { p.0 += next.left - r.left; p.1 += next.top - r.top; };
            for item in s.strokes.iter_mut().chain(&mut s.undone) {
                match &mut item.stroke {
                    Stroke::Pen(pts) => pts.iter_mut().for_each(offset),
                    Stroke::Ellipse(a, b) => { offset(a); offset(b); }
                    Stroke::Rect(a,b) | Stroke::Arrow(a,b) | Stroke::Blur(a,b) => { offset(a); offset(b); }
                    Stroke::Text(p, _) => offset(p),
                    Stroke::Redact(a, b, _) => { offset(a); offset(b); }
                }
            }
        }
        Some(())
    });
    if moved.is_none() {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetCursorPos(p.x + d.0, p.y + d.1);
    }
    InvalidateRect(hw, null(), 0);
}

unsafe fn sample(s: &St, f: impl FnOnce(POINT, i32, i32, HDC, u32)) {
    let mut p: POINT = zeroed();
    if GetCursorPos(&mut p) == 0 { return; }
    let (x, y) = (p.x - s.vx, p.y - s.vy);
    if !(0..s.w).contains(&x) || !(0..s.h).contains(&y) { return; }
    let src = CreateCompatibleDC(null_mut());
    let old = SelectObject(src, s.orig);
    let color = GetPixel(src, x, y);
    if color != CLR_INVALID { f(p, x, y, src, color); }
    SelectObject(src, old);
    DeleteDC(src);
}

fn visible(s: &St, x: i32, y: i32) -> bool {
    enabled() && !s.video && s.mode == Mode::Region && s.tool.is_none()
        && s.hover_top.is_none() && s.hover_sel.is_none()
        && !current_top_bar(s).bar.contains((x, y))
        && !current_sel_bar(s).is_some_and(|sb| sb.bar.contains((x, y)))
}
// Pass the sampled COLORREF and its format to the bar before the overlay
// closes. Reading the clipboard again could pick up a later copy.
fn feedback(color: u32, rgb: bool, copied: bool, setting: u32) -> Option<LPARAM> {
    (setting != 1).then_some(if copied { (color | ((rgb as u32) << 24)) as LPARAM } else { -1 })
}

pub(crate) fn color_notice(data: LPARAM) -> String {
    if data < 0 {
        return t!("Не удалось скопировать цвет", "Could not copy the color", ar: "تعذّر نسخ اللون", zh: "复制色值失败，请重试", tw: "無法複製色碼，請重試", ja: "色をコピーできませんでした", pt: "Não foi possível copiar a cor", cs: "Barvu se nepodařilo zkopírovat", es: "No se pudo copiar el color", de: "Farbe konnte nicht kopiert werden", fr: "Impossible de copier la couleur", tr: "Renk kopyalanamadı", ko: "색상을 복사하지 못했습니다", uk: "Не вдалося скопіювати колір", pl: "Nie udało się skopiować koloru").into();
    }
    let color = value(data as u32, data & (1 << 24) != 0);
    tf!("Цвет скопирован: {color}", "Copied color: {color}", ar: "اللون المنسوخ: {color}", zh: "已复制色值 {color}", tw: "已複製色碼 {color}", ja: "色をコピーしました: {color}", pt: "Cor copiada: {color}", cs: "Barva zkopírována: {color}", es: "Color copiado: {color}", de: "Farbe kopiert: {color}", fr: "Couleur copiée : {color}", tr: "Renk kopyalandı: {color}", ko: "색상 복사됨: {color}", uk: "Колір скопійовано: {color}", pl: "Skopiowano kolor: {color}")
}

pub(super) unsafe fn copy_color(hw: HWND) -> bool {
    let mut copied = false;
    ST.with_borrow(|slot| if let Some(s) = slot {
        sample(s, |_, x, y, _, c| {
            if !visible(s, x, y) { return; }
            let rgb = crate::opt(crate::Opt::ColorRgb) != 0;
            copied = crate::hist::set_text(hw, &value(c, rgb));
            if let Some(data) = feedback(c, rgb, copied, crate::opt(crate::Opt::ShotHint)) {
                PostMessageW(crate::BAR.load(Relaxed) as HWND, crate::SNIP, 13, data);
            }
        });
    });
    copied
}

pub(super) unsafe fn paint(dc: HDC, s: &St) {
    sample(s, |p, x, y, src, c| {
        if !visible(s, x, y) { return; }
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info);
        let m = info.rcMonitor;
        let pal = pal();
        let px = |n: i32| (n as f32 * s.scale).round() as i32;
        let k = px(9).max(5);
        let pad = px(7);
        let (gw, gh) = (k * 17, k * 11);
        let (w, h) = (gw + pad * 2, gh + pad * 2 + px(58));
        let axis = |n: i32, end: i32, size: i32| if n + size + px(22) > end { n - size - px(18) } else { n + px(18) };
        let (l, t) = (axis(x, m.right - s.vx, w), axis(y, m.bottom - s.vy, h));
        let r = Rect { left: l, top: t, right: l + w, bottom: t + h };
        draw::draw_bar_frame(dc, r, pal.bg, pal.line, px(10));

        // Clip the zoomed pixel grid inside a cleanly framed rounded inset box (device coords for partial repaints).
        let grid = Rect { left: l + pad, top: t + pad, right: l + pad + gw, bottom: t + pad + gh };
        let mut dp = [POINT { x: grid.left, y: grid.top }, POINT { x: grid.right, y: grid.bottom }];
        LPtoDP(dc, dp.as_mut_ptr(), 2);
        let rad = if crate::style().square() { 0 } else { px(6) };
        let rgn = CreateRoundRectRgn(dp[0].x, dp[0].y, dp[1].x + 1, dp[1].y + 1, rad, rad);
        SelectClipRgn(dc, rgn);
        let (cx, cy) = (grid.left + 8 * k, grid.top + 5 * k);
        let (sx, sy) = ((x - 8).max(0), (y - 5).max(0));
        let (sw, sh) = ((x + 9).min(s.w) - sx, (y + 6).min(s.h) - sy);
        SetStretchBltMode(dc, COLORONCOLOR);
        StretchBlt(dc, cx + (sx - x) * k, cy + (sy - y) * k, sw * k, sh * k, src, sx, sy, sw, sh, SRCCOPY);
        let mut center = RECT { left: cx, top: cy, right: cx + k, bottom: cy + k };
        FrameRect(dc, &center, GetStockObject(WHITE_BRUSH) as _);
        InflateRect(&mut center, 1, 1);
        FrameRect(dc, &center, GetStockObject(BLACK_BRUSH) as _);
        SelectClipRgn(dc, null_mut());
        DeleteObject(rgn);
        let frame = RECT { left: grid.left, top: grid.top, right: grid.right, bottom: grid.bottom };
        let border = CreateSolidBrush(pal.line);
        FrameRect(dc, &frame, border);
        DeleteObject(border);

        let old = SelectObject(dc, s.f_dim);
        SetBkMode(dc, TRANSPARENT as i32);
        let row_h = px(18);
        let y0 = grid.bottom + px(5);
        SetTextColor(dc, pal.dim);
        let mut r0 = RECT { left: l + pad, top: y0, right: l + w - pad, bottom: y0 + row_h };
        let coords = crate::wide(&format!("X {} \u{00B7} Y {}", p.x, p.y));
        DrawTextW(dc, coords.as_ptr(), -1, &mut r0, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // Live color swatch dot beside the primary color value + C copy hint.
        let use_rgb = crate::opt(crate::Opt::ColorRgb) != 0;
        let primary = crate::wide(&format!("{} \u{00B7} C", value(c, use_rgb)));
        let mut sz: SIZE = zeroed();
        GetTextExtentPoint32W(dc, primary.as_ptr(), primary.len().saturating_sub(1) as i32, &mut sz);
        let dot = px(10);
        let dgap = px(6);
        let start_x = l + (w - (dot + dgap + sz.cx)) / 2;
        let y1 = y0 + row_h;
        let dot_r = Rect { left: start_x, top: y1 + (row_h - dot) / 2, right: start_x + dot, bottom: y1 + (row_h + dot) / 2 };
        draw_rrect(dc, dot_r, c, Some(pal.line), dot);
        SetTextColor(dc, pal.text);
        let mut r1 = RECT { left: dot_r.right + dgap, top: y1, right: l + w - pad, bottom: y1 + row_h };
        DrawTextW(dc, primary.as_ptr(), -1, &mut r1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        SetTextColor(dc, pal.dim);
        let mut r2 = RECT { left: l + pad, top: y1 + row_h, right: l + w - pad, bottom: y1 + row_h * 2 };
        let alt = crate::wide(&value(c, !use_rgb));
        DrawTextW(dc, alt.as_ptr(), -1, &mut r2, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feedback_keeps_the_copied_format_and_respects_silent_mode() {
        assert!(color_notice(feedback(0x562A01, false, true, 0).unwrap()).contains("#012A56"));
        assert!(color_notice(feedback(0x562A01, true, true, 2).unwrap()).contains("RGB(1, 42, 86)"));
        assert_eq!(feedback(0, true, false, 2), Some(-1));
        for copied in [true, false] { assert_eq!(feedback(0, false, copied, 1), None); }
    }

    #[test]
    fn pixel_and_edges() {
        assert_eq!(value(0x562A01, false), "#012A56");
        assert_eq!(value(0x562A01, true), "RGB(1, 42, 86)");
        let b = Rect { left: 0, top: 0, right: 100, bottom: 100 };
        let r = Rect { left: 5, top: 2, right: 100, bottom: 55 };
        assert_eq!(adjust(r, b, (1,0), false, false), r);
        assert_eq!(adjust(r, b, (0,-1), true, false).top, 1);
        assert_eq!(adjust(r, b, (-1,0), false, true).right, 99);
    }
}
