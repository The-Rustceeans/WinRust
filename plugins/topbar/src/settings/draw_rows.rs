//! Bar settings: row card rendering and Bar menu editor preview.

use super::*;

pub(super) struct RowFonts {
    pub body: HFONT,
    pub small: HFONT,
    pub head: HFONT,
    pub glyph: HFONT,
    pub menu: HFONT,
    pub gs: HFONT,
}

pub(super) unsafe fn paint_rows(
    dc: HDC,
    rs: &[Row],
    tops: &[i32],
    widths: &[(i32, Vec<i32>)],
    scroll: i32,
    cl: i32,
    crt: i32,
    ch: i32,
    card: u32,
    line: u32,
    hover_c: u32,
    hov: Option<(i32, i32)>,
    keys: bool,
    f: &RowFonts,
    hits: &mut Vec<(RECT, Hit)>,
) {
    let p = pal();
    let (f_body, f_small, f_head, f_glyph, f_menu, f_gs) = (f.body, f.small, f.head, f.glyph, f.menu, f.gs);
    let ring = |r: RECT, rad: i32| {
        fill(dc, r, p.accent, rad);
        fill(dc, RECT { left: r.left + sc(2), top: r.top + sc(2), right: r.right - sc(2), bottom: r.bottom - sc(2) }, card, rad - sc(4));
    };
    let note = |rc: RECT| RECT { left: cl + sc(4), top: rc.top + sc(10), right: crt - sc(4), bottom: rc.bottom };
    let hov = hov.filter(|&(_, y)| y >= sc(TOP - 8) && y < ch); // same clip as the content
    let y_of = |i: usize| sc(TOP + tops[i] - scroll);
    for (i, r) in rs.iter().enumerate() {
        let rc = RECT { left: cl, top: y_of(i), right: crt, bottom: y_of(i + 1) };
        if rc.bottom < 0 || rc.top > ch {
            continue;
        }
        if let Kind::Head = r.kind {
            SelectObject(dc, f_head);
            text(dc, &r.label, RECT { left: cl + sc(4), top: rc.bottom - sc(30), right: crt, bottom: rc.bottom - sc(6) }, p.dim, DT_LEFT);
            continue;
        }
        if let Kind::Note = r.kind {
            SelectObject(dc, f_small);
            SetTextColor(dc, p.dim);
            let ws = wide(&r.label);
            let mut nr = note(rc);
            DrawTextW(dc, ws.as_ptr(), -1, &mut nr, DT_WORDBREAK | DT_NOPREFIX | DT_LEFT);
            continue;
        }
        if let Kind::MenuList = r.kind {
            paint_menu_list(dc, rc, cl, crt, i, f_menu, f_small, f_gs, hits, hov);
            continue;
        }
        if let Kind::PosPicker = r.kind {
            paint_pos_picker(dc, rc, cl, crt, i, f_small, hits);
            continue;
        }
        // Reverse hit testing gives the choice chips priority over their enclosing row.
        hits.push((rc, Hit::Row(i)));
        if let Kind::Field = r.kind {
            // an inline text box: accent border, the text (or the selected text), a caret and a hint or the error
            let inner = RECT { left: rc.left + sc(8), top: rc.top + sc(5), right: rc.right - sc(8), bottom: rc.bottom - sc(5) };
            fill(dc, inner, p.accent, sc(10));
            let b = RECT { left: inner.left + sc(1), top: inner.top + sc(1), right: inner.right - sc(1), bottom: inner.bottom - sc(1) };
            fill(dc, b, mix(card, p.bg, 0.4), sc(9));
            let mut hint_w = 0;
            if !r.hint.is_empty() {
                SelectObject(dc, f_small);
                hint_w = text_size(dc, f_small, &r.hint).0.min((inner.right - inner.left) / 2) + sc(16);
                let err = FIELD.with_borrow(|fl| fl.as_ref().is_some_and(|f| !f.error.is_empty()));
                text(dc, &r.hint, RECT { left: inner.right - hint_w, right: inner.right - sc(10), ..inner }, if err { i18n::style::BAD } else { p.dim }, DT_RIGHT);
            }
            let tr = RECT { left: inner.left + sc(10), top: inner.top, right: (inner.right - hint_w - sc(4)).max(inner.left + sc(20)), bottom: inner.bottom };
            SelectObject(dc, f_body);
            FIELD.with_borrow_mut(|fl| {
                if let Some(f) = fl {
                    f.line.draw(dc, tr);
                }
            });
            continue;
        }
        // Reverse hit testing gives the choice chips priority over their enclosing row.
        if i > 0 && rs[i - 1].live() {
            fill(dc, RECT { left: cl + sc(16), top: rc.top, right: crt - sc(16), bottom: rc.top + 1 }, line, 0);
        }
        let focused = keys && !IN_SIDE.get() && FOCUS.get() == Some(i);
        let inner = RECT { left: rc.left + sc(4), top: rc.top + sc(3), right: rc.right - sc(4), bottom: rc.bottom - sc(3) };
        if focused {
            ring(inner, rr(12));
        }
        if over(&rc, hov) && !matches!(r.kind, Kind::Choice(..) | Kind::Field) {
            fill(dc, if focused { RECT { left: inner.left + sc(2), top: inner.top + sc(2), right: inner.right - sc(2), bottom: inner.bottom - sc(2) } } else { inner }, hover_c, sc(10));
        }
        let (mut lx, mut rx) = (rc.left + sc(16), rc.right - sc(16));
        let cy = (rc.top + rc.bottom) / 2;
        hits.push((rc, Hit::Row(i))); // first: hit() takes the last match, so the chips below win over their row
        if let Some(c) = r.swatch {
            let d = sc(9);
            fill(dc, RECT { left: lx, top: cy - d, right: lx + 2 * d, bottom: cy + d }, line, 2 * d); // ring: the dot shows on any background
            fill(dc, RECT { left: lx + 1, top: cy - d + 1, right: lx + 2 * d - 1, bottom: cy + d - 1 }, c, 2 * d);
            lx += sc(30);
        }
        let mut label_c = p.text;
        match &r.kind {
            Kind::Radio(on) => {
                let d = sc(9);
                fill(dc, RECT { left: rx - 2 * d, top: cy - d, right: rx, bottom: cy + d }, if *on { p.accent } else { mix(card, p.text, 0.35) }, 2 * d);
                fill(dc, RECT { left: rx - 2 * d + sc(2), top: cy - d + sc(2), right: rx - sc(2), bottom: cy + d - sc(2) }, card, 2 * d);
                if *on {
                    fill(dc, RECT { left: rx - d - sc(4), top: cy - sc(4), right: rx - d + sc(4), bottom: cy + sc(4) }, p.accent, sc(8));
                    label_c = p.accent;
                }
                rx -= sc(30);
            }
            Kind::Toggle(on) => {
                let (w, th) = (sc(40), sc(22));
                let tr = RECT { left: rx - w, top: cy - th / 2, right: rx, bottom: cy - th / 2 + th };
                fill(dc, tr, if *on { p.accent } else { mix(card, p.text, 0.2) }, th);
                let k = th - sc(6);
                let kx = if *on { tr.right - k - sc(3) } else { tr.left + sc(3) };
                fill(dc, RECT { left: kx, top: tr.top + sc(3), right: kx + k, bottom: tr.top + sc(3) + k }, if *on { on_accent() } else { p.text }, k);
                rx -= w + sc(14);
            }
            Kind::Choice(opts, cur) => {
                let (label_w, natural) = &widths[i];
                SelectObject(dc, f_small);
                let total: i32 = natural.iter().sum();
                // a narrow window shrinks the chips (their text ends in "…") instead of pushing the row's label out;
                // the reservation matches what the drawing below takes off `rx` (a gap after every chip, then 12 px)
                let room = rx - lx - label_w - sc(4) * natural.len() as i32 - sc(12);
                let avail = room.max(sc(48) * natural.len() as i32);
                let shrunk: Vec<i32>;
                let ws = if total <= avail { natural } else {
                    shrunk = natural.iter().map(|&w| (w * avail / total.max(1)).max(sc(48))).collect();
                    &shrunk
                };
                let mut x = rx - ws.iter().sum::<i32>() - sc(4) * (ws.len() as i32 - 1).max(0);
                let pill = sc(28);
                for (k, o) in opts.iter().enumerate() {
                    let pr = RECT { left: x, top: cy - pill / 2, right: x + ws[k], bottom: cy - pill / 2 + pill };
                    let on = *cur == Some(k);
                    let bg = if on { p.accent } else if over(&pr, hov) { mix(card, p.text, 0.12) } else { mix(card, p.text, 0.06) };
                    fill(dc, pr, bg, sc(14));
                    text(dc, o, pr, if on { on_accent() } else { p.text }, DT_CENTER);
                    hits.push((pr, Hit::Chip(i, k)));
                    x += ws[k] + sc(4);
                }
                rx -= ws.iter().sum::<i32>() + sc(4) * opts.len() as i32 + sc(12);
            }
            Kind::Action => {
                SelectObject(dc, f_glyph);
                text(dc, "\u{E76C}", RECT { left: rx - sc(16), right: rx, ..rc }, p.dim, DT_RIGHT);
                rx -= sc(26);
            }
            Kind::Danger => label_c = i18n::style::BAD,
            Kind::Head | Kind::Note | Kind::Field => {}
            Kind::MenuList | Kind::PosPicker => {} // drawn with their own hit targets above
        }
        let hint = if r.confirm && ARMED.get() { t!("Нажмите ещё раз, чтобы подтвердить", "Click again to confirm", ja: "もう一度クリックして確定", pt: "Clique de novo para confirmar", zh: "再次点击以确认", es: "Haz clic otra vez para confirmar", de: "Zum Bestätigen erneut klicken", fr: "Cliquez à nouveau pour confirmer", tr: "Onaylamak için tekrar tıklayın", tw: "再按一下以確認", ko: "한 번 더 눌러 확인", uk: "Натисніть ще раз, щоб підтвердити", ar: "انقر مرة أخرى للتأكيد", it: "Fai di nuovo clic per confermare") } else { r.hint.as_str() };
        let mut hint_w = 0;
        if !hint.is_empty() {
            SelectObject(dc, f_small);
            hint_w = text_size(dc, f_small, hint).0.min((rx - lx) / 2);
            text(dc, hint, RECT { left: rx - hint_w, right: rx, ..rc }, if hint == "BETA" { rgb(255, 59, 48) } else if r.confirm { i18n::style::BAD } else { p.dim }, DT_RIGHT);
            hint_w += sc(12);
        }
        SelectObject(dc, f_body);
        text(dc, &r.label, RECT { left: lx, right: rx - hint_w, ..rc }, label_c, DT_LEFT);
    }
}

/// The Bar menu editor's picture of the menu (the section's MenuList row): the menu drawn as a right click
/// shows it — the flyout's own panel, row heights, dividers, colours and words — with the edit chips on every
/// row, so the user edits what they are looking at. ✕ takes the row out, ↑↓ walk it past its neighbours, ─ puts
/// a divider over the row or takes it back (the chip is lit while one stands). A row the bar cannot show right
/// now (Oxid without the glass style, the junk row without the cleaner installed) stands dimmed and says so,
/// but keeps its place: it is the user's to arrange all the same.
unsafe fn paint_menu_list(dc: HDC, rc: RECT, cl: i32, crt: i32, ml_i: usize, f_menu: HFONT, f_small: HFONT, f_gs: HFONT, hits: &mut Vec<(RECT, Hit)>, hov: Option<(i32, i32)>) {
    let p = pal();
    let entries = MENU_ROWS.with_borrow(Rc::clone);
    let preview = crate::barmenu::shown(&entries, |_| true);
    let op = i18n::style::bar_opacity();
    let rh = sc(crate::fly::menu_row_h());
    let (x0, w) = (cl + sc(8), sc(crate::fly::menu_width() + 84).min(crt - cl - sc(16)));
    // the menu's own surface: the raised panel the flyout draws, its corners and hairline edge as well
    let panel = RECT { left: x0, top: rc.top, right: x0 + w, bottom: rc.top + sc(menu_preview_h()) };
    fill(dc, panel, if style().light() { mix(p.bg, p.dim, 0.3) } else { mix(p.bg, p.text, 0.12) }, sc(16));
    fill(dc, RECT { left: panel.left + 1, top: panel.top + 1, right: panel.right - 1, bottom: panel.bottom - 1 }, p.bg, sc(16));
    let (cw, gap) = (sc(24), sc(2));
    let mut y = panel.top + sc(6);
    for (e, (item, sep)) in preview.iter().enumerate() {
        if *sep {
            y += sc(9); // the room the divider takes above the row it breaks (the menu draws it 5 up)
            fill(dc, RECT { left: panel.left + sc(6), top: y - sc(5), right: panel.right - sc(6), bottom: y - sc(5) + 1 }, p.line, 0);
        }
        let row = RECT { left: panel.left + sc(6), top: y, right: panel.right - sc(6), bottom: y + rh };
        y += rh;
        let danger = matches!(item, crate::barmenu::Item::CloseBar);
        let shown_now = crate::fly::menus::available(*item);
        let hot_row = over(&row, hov);
        if hot_row {
            fill(dc, row, if danger { mix(p.bg, i18n::style::BAD, 0.22) } else { p.hover }, sc(8));
        }
        hits.push((row, Hit::MenuRow(e)));
        let cy = (row.top + row.bottom) / 2;
        let mut cx = row.right - sc(8) - cw * 4 - gap * 3;
        let chip_x0 = cx; // where the edit chips start: the words keep left of this
        for (a, glyph) in [(0usize, "\u{E711}"), (1, "\u{E70E}"), (2, "\u{E70D}"), (3, "\u{E921}")] {
            let chip = RECT { left: cx, top: cy - sc(11), right: cx + cw, bottom: cy + sc(11) };
            let hot_chip = over(&chip, hov);
            let on = a == 3 && crate::barmenu::has_divider_above(&entries, *item);
            if hot_chip {
                fill(dc, chip, if danger { mix(p.bg, i18n::style::BAD, 0.22) } else { mix(p.bg, p.text, 0.12) }, sc(7));
            } else if on {
                fill(dc, chip, mix(p.bg, p.accent, 0.14), sc(7));
            }
            SelectObject(dc, f_gs);
            text(dc, glyph, chip, if hot_chip { p.text } else if on { p.accent } else { mix(p.dim, p.bg, 0.2) }, DT_CENTER);
            hits.push((chip, Hit::Chip(ml_i, e * 4 + a)));
            cx += cw + gap;
        }
        // the check of Lock the taskbar, where the menu draws its own
        if matches!(item, crate::barmenu::Item::Lock) && crate::arrange::locked() {
            let d = sc(4);
            fill(dc, RECT { left: chip_x0 - sc(8) - 2 * d, top: cy - d, right: chip_x0 - sc(8), bottom: cy + d }, p.accent, 2 * d);
        }
        // the row's words: why the row is dimmed, at the right end, left of the chips. The menu's shortcut hints
        // (Win+D and friends) stay on the menu itself — beside these arrows they only stood in their way.
        let hint = if shown_now { String::new() } else { t!("на этой панели его нет", "not on this bar", ar: "ليس على هذا الشريط", ja: "このバーには表示されない", pt: "não nesta barra", zh: "此任务栏不显示", es: "no en esta barra", de: "nicht auf dieser Leiste", fr: "pas sur cette barre", tr: "bu çubukta yok", tw: "此工作列不顯示", ko: "이 작업 표시줄에는 없음", uk: "на цій панелі цього немає", it: "non su questa barra").to_string() };
        let mut right = chip_x0 - sc(8);
        if !hint.is_empty() {
            SelectObject(dc, f_small);
            right -= text_size(dc, f_small, &hint).0 + sc(8);
            text(dc, &hint, RECT { left: row.left + sc(14), right: chip_x0 - sc(8), ..row }, mix(p.dim, p.bg, 0.25), DT_RIGHT);
        }
        SelectObject(dc, f_menu);
        text(dc, &crate::fly::menus::bar_menu_label(*item, op), RECT { left: row.left + sc(14), right, ..row }, if danger { i18n::style::BAD } else if !shown_now { mix(p.text, p.bg, 0.55) } else { p.text }, DT_LEFT);
    }
}

unsafe fn paint_pos_picker(dc: HDC, rc: RECT, cl: i32, crt: i32, row_i: usize, f_small: HFONT, hits: &mut Vec<(RECT, Hit)>) {
    use i18n::style::{self as st, Side};
    let p = pal();
    let cur = if crate::at_top() { Side::Top } else { st::side() };
    let sides = [Side::Bottom, Side::Top, Side::Left, Side::Right];
    let gap = sc(14);
    let cw = ((crt - cl - sc(32) - gap * 3) / 4).clamp(sc(64), sc(132));
    let (scr_bg, strip_c, dot_c) = if style().light() { (mix(p.bg, rgb(255, 255, 255), 0.7), mix(p.bg, p.text, 0.14), mix(p.text, p.bg, 0.35)) } else { (rgb(8, 10, 14), rgb(36, 40, 48), rgb(175, 182, 196)) };
    SelectObject(dc, f_small);
    for (k, &s) in sides.iter().enumerate() {
        let x0 = cl + sc(16) + k as i32 * (cw + gap);
        let mon = RECT { left: x0, top: rc.top + sc(12), right: x0 + cw, bottom: rc.top + sc(76) };
        let sel = s == cur;
        let b = sc(if sel { 2 } else { 1 });
        let inn = RECT { left: mon.left + b, top: mon.top + b, right: mon.right - b, bottom: mon.bottom - b };
        let (bar, horiz) = match s {
            Side::Bottom => (RECT { top: inn.bottom - sc(12), ..inn }, true),
            Side::Top => (RECT { bottom: inn.top + sc(12), ..inn }, true),
            Side::Left => (RECT { right: inn.left + sc(13), ..inn }, false),
            Side::Right => (RECT { left: inn.right - sc(13), ..inn }, false),
        };
        fill(dc, mon, if sel { p.accent } else { mix(p.text, p.bg, 0.72) }, rr(14));
        fill(dc, inn, scr_bg, rr(11));
        fill(dc, bar, strip_c, rr(6));
        let (d, dg) = (sc(4), sc(3));
        let span = d * 5 + dg * 4;
        for m in 0..5 {
            let (dx, dy) = if horiz { ((bar.left + bar.right - span) / 2 + m * (d + dg), (bar.top + bar.bottom - d) / 2) }
                else { ((bar.left + bar.right - d) / 2, (bar.top + bar.bottom - span) / 2 + m * (d + dg)) };
            fill(dc, RECT { left: dx, top: dy, right: dx + d, bottom: dy + d }, dot_c, d);
        }
        text(dc, side_name(s), RECT { left: x0, top: mon.bottom + sc(4), right: x0 + cw, bottom: rc.bottom - sc(4) }, if sel { p.text } else { p.dim }, DT_CENTER);
        hits.push((RECT { left: x0, top: rc.top, right: x0 + cw, bottom: rc.bottom }, Hit::Chip(row_i, k)));
    }
}
