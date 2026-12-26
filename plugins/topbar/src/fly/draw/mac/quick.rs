use super::*;
/// Start in the macOS style, laid out like Spotlight: a big search line over a hairline, the apps as plain rows on the
/// glass with their icons scaled smoothly, the chosen row filled in the system blue, quiet power buttons at the foot.
/// The rows sit where rects() puts them, so clicks, keys and scrolling work as in the other styles.
/// The Control Center on glass (the layout is described at QW).
pub(in crate::fly::draw) unsafe fn mac_quick(dc: HDC, w: i32, h: i32, hot: &dyn Fn(Act) -> bool, [f_txt, f_small, f_glyph, f_gs, f_semi]: [HFONT; 5]) {
    use crate::mac::{fill_round, wash};
    let rs = rects(Kind::Quick);
    let at = |a: Act| rs.iter().find(|x| x.1 == a).map(|x| x.0);
    let (q, states, tiles) = { let _t = crate::liquid::Span::new("    q-state"); tile_faces() };
    let light = style().light();
    let white = rgb(255, 255, 255);
    let soft = mix(pal().text, pal().dim, 0.45); // names under the round buttons, icons that do nothing
    let f_tiny = CreateFontW(-sc(11), 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
    // a round icon button: lit in the accent when on, a patch of lighter glass when off
    let badge = |rc: RECT, on: bool, over: bool| {
        if on {
            fill(dc, rc, if over { mix(pal().accent, white, 0.1) } else { pal().accent }, rc.right - rc.left);
        } else {
            wash(dc, rc, if over { 0.2 } else { 0.12 }, (rc.right - rc.left) / 2);
        }
    };

    let drawn = tiles_drawn();
    let vis = visible_tiles();
    let grab = TILE_GRAB.get().filter(|&g| dragging(g) && vis.contains(&g.0));
    let lifted = grab.map(|g| g.0 as usize);
    // the place each tile is in, or is making for while one is dragged over the others; the dragged one keeps the
    // shape of the place it was taken from until it is dropped
    let to = visible_order(
        match grab {
            Some((t, _, (x, y))) => tile_under(x, y).map_or(order(), |u| moved(order(), t, u)),
            None => order(),
        },
        tile_caps(),
    );
    let mut ids: Vec<usize> = vis.into_iter().map(|i| i as usize).filter(|&i| Some(i) != lifted).collect();
    ids.extend(lifted); // last, so it passes over the others
    for i in ids {
        let (glyph, label, sub) = &tiles[i];
        let up = lifted == Some(i);
        if up { winrust_common::dwrite::flush_text_frame(); }
        let p = if up { place_of(i as u8) } else { to.iter().position(|&x| x as usize == i).unwrap_or(0) };
        let ((tl, tt), (tw, th)) = (drawn[i], slot_size(p));
        let (on, over) = (states[i], hot(Act::Tile(i as u8)) && lifted.is_none());
        let ink = if on { on_accent() } else { pal().text };
        let icon = |rc: RECT| {
            if !crate::status::themes::tile(dc, i, q, rc, ink) {
                if i == 0 {
                    // the same arcs as the dock: lit by the signal, a cross when not connected
                    let faint = mix(ink, if on { pal().accent } else if light { rgb(225, 227, 232) } else { rgb(70, 72, 80) }, 0.55);
                    wifi_glyph(dc, (rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2 - sc(1), sc(15), if q >= 0 { arcs_lit(q) } else { 0 }, ink, faint, if q < 0 { 1 } else { 0 });
                } else {
                    SelectObject(dc, f_glyph);
                    text(dc, glyph, rc, ink, DT_CENTER);
                }
            }
        };
        if p < 4 {
            let full = r(tl, tt, tl + tw, tt + th);
            wash(dc, full, if up { 0.22 } else if over { 0.14 } else { 0.09 }, sc(20));
            let b = r(tl + 10, tt + 12, tl + 46, tt + 48);
            badge(b, on, false);
            icon(b);
            let arrow = if up { None } else { more_rect(i as u8) };
            let right = tl + tw - if arrow.is_some() { 36 } else { 10 };
            SelectObject(dc, f_semi);
            if sub.is_empty() {
                text(dc, label.as_str(), r(tl + 54, tt, right, tt + th), pal().text, DT_LEFT);
            } else {
                text(dc, label.as_str(), r(tl + 54, tt + 12, right, tt + 30), pal().text, DT_LEFT);
                SelectObject(dc, f_small);
                text(dc, sub, r(tl + 54, tt + 30, right, tt + 47), pal().dim, DT_LEFT);
            }
            if let Some((mr, ma)) = arrow {
                wash(dc, mr, if hot(ma) { 0.14 } else { 0.0 }, sc(15));
                SelectObject(dc, f_gs);
                crate::status::themes::control(dc, "\u{E76C}", mr, if hot(ma) { pal().text } else { pal().dim }, DT_CENTER);
            }
        } else {
            let cx = tl + tw / 2;
            let b = r(cx - 22, tt + 2, cx + 22, tt + 46);
            if up {
                wash(dc, RECT { left: b.left - sc(3), top: b.top - sc(3), right: b.right + sc(3), bottom: b.bottom + sc(3) }, 0.14, sc(25));
            }
            badge(b, on, over);
            icon(b);
            // the name in up to two lines, centred under the button
            SelectObject(dc, f_tiny);
            SetTextColor(dc, if on || over { pal().text } else { soft });
            let mut lr = r(tl + 1, tt + 50, tl + tw - 1, tt + 80);
            DrawTextW(dc, wide(label).as_ptr(), -1, &mut lr, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS | 0x2000 /* DT_EDITCONTROL: no half line */);
        }
    }

    // the sliders: a capsule that fills up to a white knob, the icon in a round button at its left
    let (vol, muted) = VOL.get();
    let slider = |y: i32, frac: f32, glyph: &str, ink: u32, press: Option<Act>| {
        let b = r(QM, y + 4, QM + 32, y + 36);
        if let Some(a) = press {
            wash(dc, b, if hot(a) { 0.18 } else { 0.09 }, sc(16));
        }
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, glyph, b, ink, DT_CENTER);
        let c = r(QM + 38, y + 5, w - QM, y + 35);
        let (cw, kd) = ((c.right - c.left) as f32, (c.bottom - c.top) as f32);
        wash(dc, c, 0.12, (kd / 2.0) as i32);
        let end = kd + (cw - kd) * frac.clamp(0.0, 1.0);
        let (x, yy) = (c.left as f32, c.top as f32);
        fill_round(dc, x, yy, end, kd, kd / 2.0, if light { pal().accent } else { rgb(236, 237, 240) }, 1.0);
        // the knob: white, with a faint dark ring that sets it off from the fill
        fill_round(dc, x + end - kd - 1.0, yy - 1.0, kd + 2.0, kd + 2.0, kd / 2.0 + 1.0, rgb(0, 0, 0), 0.16);
        fill_round(dc, x + end - kd, yy, kd, kd, kd / 2.0, white, 1.0);
    };
    let mut y = sl_top();
    let b = BRIGHT.get();
    if b >= 0 {
        slider(y, b as f32 / 100.0, "\u{E706}", soft, None);
        y += 44;
    }
    slider(y, if muted { 0.0 } else { vol.max(0) as f32 / 100.0 }, if muted || vol == 0 { "\u{E74F}" } else { "\u{E767}" }, if muted { BAD } else { pal().text }, Some(Act::Mute));
    // where the sound goes: the device's name in a capsule, a click lists the others to switch to
    if let Some(row) = at(Act::Outputs) {
        wash(dc, row, if hot(Act::Outputs) { 0.17 } else { 0.08 }, (row.bottom - row.top) / 2);
        SelectObject(dc, f_gs);
        crate::status::themes::control(dc, "\u{E7F5}", RECT { right: row.left + sc(38), ..row }, soft, DT_CENTER);
        SelectObject(dc, f_small);
        crate::OUTPUT_NAME.with_borrow(|name| {
            let label = if name.is_empty() { output_title() } else { name.as_str() };
            text(dc, label, RECT { left: row.left + sc(38), right: row.right - sc(32), ..row }, pal().text, DT_LEFT);
        });
        SelectObject(dc, f_gs);
        crate::status::themes::control(dc, "\u{E76C}", RECT { left: row.right - sc(32), ..row }, soft, DT_CENTER);
    }

    // the player: what plays now, previous / play or pause / next
    let mc = media_card(w);
    wash(dc, mc, 0.09, sc(20));
    let m = crate::quick::MEDIA.lock().unwrap().clone();
    let tr = RECT { left: mc.left + sc(16), top: mc.top + sc(11), right: mc.right - sc(12 + 40 * 3 + 6), bottom: mc.top + sc(31) };
    match &m {
        Some(m) => {
            SelectObject(dc, f_semi);
            let named = !m.artist.is_empty();
            let title = if m.title.is_empty() { t!("Без названия", "Untitled", ar: "بلا عنوان", ja: "タイトルなし", pt: "Sem título", zh: "无标题", es: "Sin título", tw: "未命名", uk: "Без назви", fr: "Sans titre", de: "Ohne Titel", tr: "Adsız", it: "Senza titolo") } else { m.title.as_str() };
            text(dc, title, if named { tr } else { RECT { top: mc.top, bottom: mc.bottom, ..tr } }, pal().text, DT_LEFT);
            SelectObject(dc, f_small);
            text(dc, &m.artist, RECT { top: tr.bottom, bottom: tr.bottom + sc(18), ..tr }, pal().dim, DT_LEFT);
        }
        None => {
            SelectObject(dc, f_txt);
            text(dc, t!("Ничего не воспроизводится", "Nothing playing", ar: "لا شيء قيد التشغيل", ja: "再生中のメディアはありません", pt: "Nada em reprodução", zh: "没有正在播放的内容", es: "Nada en reproducción", tw: "目前沒有播放任何內容", uk: "Нічого не відтворюється", fr: "Aucune lecture en cours", de: "Keine Wiedergabe", tr: "Çalan bir şey yok", it: "Nessuna riproduzione in corso"), RECT { top: mc.top, bottom: mc.bottom, ..tr }, pal().dim, DT_LEFT);
        }
    }
    SelectObject(dc, f_glyph);
    for (rc, a) in rs.iter().filter(|(_, a)| matches!(a, Act::Media(_))) {
        let Act::Media(j) = *a else { continue };
        if m.is_some() && hot(*a) {
            wash(dc, *rc, 0.16, (rc.right - rc.left) / 2);
        }
        let glyph = match j { 0 => "\u{E892}", 2 => "\u{E893}", _ if m.as_ref().is_some_and(|m| m.playing) => "\u{E769}", _ => "\u{E768}" };
        crate::status::themes::control(dc, glyph, *rc, if m.is_some() { pal().text } else { mix(pal().dim, pal().bg, 0.35) }, DT_CENTER);
    }

    // the foot: the battery in a capsule, the gear in a circle
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let pill = r(QM, h - QM - 36, QM + 94, h - QM);
        wash(dc, pill, 0.09, sc(18));
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, if ac { "\u{E83E}" } else { "\u{E83F}" }, r(QM + 10, h - QM - 36, QM + 38, h - QM), battery_color(pct, ac, SAVER.load(Relaxed), pal().text), DT_CENTER);
        SelectObject(dc, f_semi);
        text(dc, &format!("{pct}%"), r(QM + 44, h - QM - 36, QM + 90, h - QM), pal().text, DT_LEFT);
    }
    if let Some(gear) = at(Act::Settings("ms-settings:")) {
        wash(dc, gear, if hot(Act::Settings("ms-settings:")) { 0.18 } else { 0.09 }, sc(18));
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, "\u{E713}", gear, pal().text, DT_CENTER);
    }
    SelectObject(dc, f_txt);
    DeleteObject(f_tiny);
}
