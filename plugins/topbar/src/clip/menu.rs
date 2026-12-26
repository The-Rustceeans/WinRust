//! Windows 11-style tool group dropdown menu and floating hover tooltip for the Photo selection bar.

use super::*;
use super::draw::{draw_bar_frame, draw_rrect_f};

fn px(v: i32, scale: f32) -> i32 {
    ((v as f32) * scale.max(1.0)).round() as i32
}

pub(super) struct ToolMenu {
    pub(super) rect: Rect,
    items: Vec<(Tool, Rect)>,
}

pub(super) fn remember(s: &mut St, tool: Tool) {
    match ToolGroup::of(tool) {
        Some(ToolGroup::Shapes) => s.shape_tool = tool,
        Some(ToolGroup::Privacy) => s.privacy_tool = tool,
        None => {}
    }
    s.open_menu = None;
    s.hover_menu = None;
}

pub(super) fn dismiss(s: &mut St) -> bool {
    s.hover_menu = None;
    s.open_menu.take().is_some()
}

pub(super) fn current(s: &St) -> Option<ToolMenu> {
    if s.video { return None; }
    let group = s.open_menu?;
    let tools = ui::group_tools(group, &s.toolbar);
    if tools.is_empty() { return None; }
    let sel = s.sel?;
    let sb = current_sel_bar(s)?;
    let anchor = sb.items.iter().find(|(a, _)| *a == SelAction::Group(group))?.1;
    let (bounds, _) = draw::sel_bounds(s, sel);
    Some(ToolMenu::at(anchor, sb.bar, sb.above, bounds, &tools, s.scale))
}

impl ToolMenu {
    fn at(anchor: Rect, bar: Rect, above: bool, bounds: Rect, tools: &[Tool], scale: f32) -> Self {
        let pad = px(6, scale);
        let gap = px(2, scale);
        let row_h = px(32, scale);
        let margin = px(6, scale);
        let w = px(160, scale).min((bounds.w() - margin * 2).max(px(96, scale)));
        let n = tools.len() as i32;
        let h = pad * 2 + n * row_h + (n - 1).max(0) * gap;
        let max_l = (bounds.right - w - margin).max(bounds.left + margin);
        let left = anchor.left.clamp(bounds.left + margin, max_l);
        let below = bar.bottom + margin;
        let above_y = bar.top - margin - h;
        let top = if (!above && below + h <= bounds.bottom - margin) || above_y < bounds.top + margin {
            below.clamp(bounds.top + margin, (bounds.bottom - h - margin).max(bounds.top + margin))
        } else {
            above_y
        };
        let rect = Rect { left, top, right: left + w, bottom: top + h };
        let mut items = Vec::with_capacity(tools.len());
        let mut y = top + pad;
        for &tool in tools {
            items.push((tool, Rect { left: left + pad, top: y, right: left + w - pad, bottom: y + row_h }));
            y += row_h + gap;
        }
        Self { rect, items }
    }

    pub(super) fn hit(&self, pt: (i32, i32)) -> Option<Tool> {
        self.items.iter().find(|(_, r)| r.contains(pt)).map(|(t, _)| *t)
    }

    pub(super) unsafe fn paint(&self, dc: HDC, s: &St) {
        let p = pal();
        let rad = (12.0 * s.scale).round() as i32;
        let row_rad = (8.0 * s.scale).round() as i32;
        draw_bar_frame(dc, self.rect, p.bg, p.line, rad);
        SetBkMode(dc, TRANSPARENT as i32);
        let ico_x = px(10, s.scale);
        let ico_w = px(20, s.scale);
        let lbl_x = px(34, s.scale);
        let pad_r = px(10, s.scale);
        for &(tool, r) in &self.items {
            let active = s.tool == Some(tool);
            let hover = s.hover_menu == Some(tool);
            if active {
                draw_rrect(dc, r, p.active, Some(p.line), row_rad);
                let pill_h = (16.0 * s.scale).min(r.h() as f32 - 6.0).max(8.0);
                let pill_w = (3.0 * s.scale).max(2.0);
                let py = (r.top + r.bottom) as f32 * 0.5 - pill_h * 0.5;
                let px_l = r.left as f32 + (3.0 * s.scale).max(2.0);
                draw_rrect_f(dc, RectF { left: px_l, top: py, right: px_l + pill_w, bottom: py + pill_h }, p.accent, None, pill_w);
            } else if hover {
                draw_rrect(dc, r, p.hover, None, row_rad);
            }
            let (glyph, label) = sel_item_meta(SelAction::Tool(tool));
            SetTextColor(dc, p.text);
            let old = SelectObject(dc, s.f_ico);
            let mut ir = RECT { left: r.left + ico_x, top: r.top, right: r.left + ico_x + ico_w, bottom: r.bottom };
            DrawTextW(dc, crate::wide(glyph).as_ptr(), -1, &mut ir, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, s.f_ui);
            let mut lr = RECT { left: r.left + lbl_x, top: r.top, right: r.right - pad_r, bottom: r.bottom };
            DrawTextW(dc, crate::wide(label).as_ptr(), -1, &mut lr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        }
    }
}

fn tooltip_label(act: SelAction) -> &'static str {
    match act {
        SelAction::Group(ToolGroup::Shapes) => t!("Фигуры", "Shapes", ar: "أشكال", tw: "形狀", zh: "形状", es: "Formas", uk: "Фігури", ja: "図形", pt: "Formas", cs: "Tvary", de: "Formen", fr: "Formes", tr: "Şekiller", ko: "도형", pl: "Kształty"),
        SelAction::Group(ToolGroup::Privacy) => t!("Скрытие", "Blur & Redact", ar: "تمويه وحجب", tw: "模糊與遮蔽", zh: "模糊与遮蔽", es: "Desenfocar", uk: "Приховування", ja: "ぼかし・墨消し", pt: "Desfocar", cs: "Rozmazat", de: "Weichzeichnen", fr: "Flouter", tr: "Bulanıklaştır", ko: "흐림 및 가리기", pl: "Rozmycie i zakrywanie"),
        SelAction::Undo => t!("Отменить", "Undo", ar: "تراجع", tw: "復原", zh: "撤销", es: "Deshacer", uk: "Скасувати", ja: "元に戻す", pt: "Desfazer", cs: "Zpět", de: "Rückgängig", fr: "Annuler", tr: "Geri al", ko: "실행 취소", pl: "Cofnij"),
        SelAction::Clear => t!("Сбросить", "Clear", ar: "مسح", tw: "清除", zh: "清除", es: "Borrar", uk: "Очистити", ja: "クリア", pt: "Limpar", cs: "Vymazat", de: "Leeren", fr: "Effacer", tr: "Temizle", ko: "지우기", pl: "Wyczyść"),
        _ => sel_item_meta(act).1,
    }
}

/// Floating Windows 11-style hover tooltip pill for the compact icon-only Photo selection bar.
pub(super) unsafe fn draw_tooltip(dc: HDC, s: &St, sb: &SelBarLayout) {
    if s.video || s.open_menu.is_some() { return; }
    let Some(act) = s.hover_sel else { return };
    let label = tooltip_label(act);
    if label.is_empty() { return; }
    let Some((_, anchor)) = sb.items.iter().find(|(a, _)| *a == act) else { return };
    let Some(sel) = s.sel else { return };
    let (bounds, _) = draw::sel_bounds(s, sel);

    let wt = crate::wide(label);
    let old = SelectObject(dc, s.f_dim);
    let mut sz: SIZE = zeroed();
    GetTextExtentPoint32W(dc, wt.as_ptr(), wt.len().saturating_sub(1) as i32, &mut sz);
    let w = sz.cx + px(16, s.scale);
    let h = px(26, s.scale);
    let gap = px(6, s.scale);
    let margin = px(8, s.scale);
    let max_l = (bounds.right - w - margin).max(bounds.left + margin);
    let left = ((anchor.left + anchor.right - w) / 2).clamp(bounds.left + margin, max_l);
    // Sit on the side opposite the ink palette so the tooltip never covers color swatches.
    let above_y = sb.bar.top - gap - h;
    let below_y = sb.bar.bottom + gap;
    let top = if (!sb.above && above_y >= bounds.top + margin) || below_y + h > bounds.bottom - margin {
        above_y.clamp(bounds.top + margin, (bounds.bottom - h - margin).max(bounds.top + margin))
    } else {
        below_y
    };
    let tip = Rect { left, top, right: left + w, bottom: top + h };
    let p = pal();
    draw_bar_frame(dc, tip, p.bg, p.line, px(8, s.scale));
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, p.text);
    let mut tr = to_win_rect(tip);
    DrawTextW(dc, wt.as_ptr(), -1, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);
}

/// Draws a grouped dropdown toolbar button: active tool icon + crisp Windows 11 chevron.
pub(super) unsafe fn draw_group_btn(dc: HDC, r: Rect, glyph: &str, f_ico: HFONT, st: draw::BtnStyle, scale: f32, open: bool) {
    if let Some(c) = st.bg {
        draw_rrect(dc, r, c, None, px(10, scale));
    }
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, st.fg);
    let chev_w = px(14, scale);
    let old = SelectObject(dc, f_ico);
    let mut ir = RECT { left: r.left + px(2, scale), top: r.top, right: r.right - chev_w, bottom: r.bottom };
    DrawTextW(dc, crate::wide(glyph).as_ptr(), -1, &mut ir, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);

    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let mut pen: *mut GpPen = null_mut();
        if GdipCreatePen1(argb(st.fg, 220), (1.25 * scale).max(1.1), UnitPixel, &mut pen) == 0 && !pen.is_null() {
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            let cx = (r.right - px(8, scale)) as f32;
            let cy = (r.top + r.bottom) as f32 * 0.5;
            let dx = 3.0 * scale;
            let dy = 1.6 * scale * if open { -1.0 } else { 1.0 };
            GdipDrawLine(g, pen, cx - dx, cy - dy, cx, cy + dy);
            GdipDrawLine(g, pen, cx, cy + dy, cx + dx, cy - dy);
            GdipDeletePen(pen);
        }
        GdipDeleteGraphics(g);
    }
}

#[test]
fn tool_menu_positions_within_bounds_and_hits_rows() {
    let bounds = Rect { left: 0, top: 0, right: 800, bottom: 600 };
    let bar = Rect { left: 100, top: 520, right: 540, bottom: 564 };
    let anchor = Rect { left: 140, top: 526, right: 184, bottom: 558 };
    let m = ToolMenu::at(anchor, bar, false, bounds, ToolGroup::Shapes.tools(), 1.0);
    assert!(m.rect.bottom <= bar.top, "near bottom edge should flip above bar");
    assert!(m.rect.left >= bounds.left && m.rect.right <= bounds.right);
    for &(tool, r) in &m.items {
        assert_eq!(m.hit(((r.left + r.right) / 2, (r.top + r.bottom) / 2)), Some(tool));
    }
    assert_eq!(m.hit((0, 0)), None);
}
