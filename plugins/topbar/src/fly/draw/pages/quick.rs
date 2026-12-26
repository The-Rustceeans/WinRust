#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

pub(in crate::fly::draw) unsafe fn paint_quick(dc: HDC, k: Kind, w: i32, h: i32, f_txt: HFONT, f_small: HFONT, f_glyph: HFONT, f_semi: HFONT, f_gs: HFONT, f_tiny: HFONT) {
    let card = card();
    let over = OVER.get();
    let hot = |a: Act| over == Some(a);
    let g = |a: Act, rc: RECT, from: u32, to: u32, rad: i32| glow(dc, rc.top * 4096 + rc.left + 1_000_000, hot(a), rc, from, to, rad);
    let (vol, muted) = VOL.get();
        let rs = rects(k);
        let (q, states, tiles) = tile_faces();
        let vis = visible_tiles();
        let drawn = tiles_drawn();
        let lifted = TILE_GRAB.get().filter(|&g| dragging(g) && vis.contains(&g.0)).map(|g| g.0 as usize);
        // the dragged tile last, so it passes over the others
        let mut ids: Vec<usize> = vis.into_iter().map(|i| i as usize).filter(|&i| Some(i) != lifted).collect();
        ids.extend(lifted);
        for i in ids {
            let (glyph, label, sub) = &tiles[i];
            let (tl, tt) = drawn[i];
            let full = r(tl, tt, tl + TILE_W, tt + TILE_H);
            if lifted == Some(i) {
                winrust_common::dwrite::flush_text_frame();
                // lifted off the grid: a soft shadow under it
                fill(dc, RECT { left: full.left - sc(2), top: full.top + sc(4), right: full.right + sc(2), bottom: full.bottom + sc(8) }, mix(pal().bg, 0, if style().light() { 0.12 } else { 0.5 }), sc(20));
            }
            let on = states[i];
            // the whole tile takes a hint of the accent when the switch is on, and its edge follows suit
            let (base, rim) = if on { lit(card) } else { (card, edge(card)) };
            panel(dc, full, base, rim, sc(20));
            g(Act::Tile(i as u8), inset(full, 2), base, mix(base, pal().text, 0.05), sc(18));
            // the round icon badge: lit in the accent when on
            let badge = r(tl + 10, tt + 10, tl + 44, tt + 44);
            fill(dc, badge, if on { pal().accent } else { mix(base, pal().text, 0.12) }, sc(34));
            let ink = if on { on_accent() } else { pal().text };
            if !crate::status::themes::tile(dc, i, q, badge, ink) {
                if i == 0 {
                    // the same arcs as the bar: lit by the signal, a cross when not connected
                    wifi_glyph(dc, (badge.left + badge.right) / 2, (badge.top + badge.bottom) / 2 - sc(1), sc(16), if q >= 0 { arcs_lit(q) } else { 0 }, ink, mix(ink, if on { pal().accent } else { card }, 0.55), if q < 0 { 1 } else { 0 });
                } else {
                    SelectObject(dc, f_glyph);
                    text(dc, glyph, badge, ink, DT_CENTER);
                }
            }
            if let Some(m) = more(i as u8) {
                // the corner button is quiet until the pointer is on it
                let mr = r(tl + 66, tt + 8, tl + 96, tt + 38);
                if over == Some(m) {
                    g(m, mr, base, mix(base, pal().text, 0.12), sc(28));
                }
                SelectObject(dc, f_gs);
                crate::status::themes::control(dc, "\u{E76C}", mr, if over == Some(m) { pal().text } else { mix(pal().text, base, 0.45) }, DT_CENTER);
            }
            if let Some((qr, qa)) = vpn_quit_rect(i as u8).filter(|_| lifted != Some(i)) {
                if over == Some(qa) {
                    g(qa, qr, base, mix(base, pal().text, 0.12), sc(22));
                }
                SelectObject(dc, f_gs);
                crate::status::themes::control(dc, "\u{E711}", qr, if over == Some(qa) { pal().text } else { mix(pal().text, base, 0.45) }, DT_CENTER);
            }
            SelectObject(dc, f_semi);
            text(dc, label.as_str(), r(tl + 12, tt + 47, tl + 100, tt + 63), pal().text, DT_LEFT);
            if !sub.is_empty() {
                SelectObject(dc, f_tiny);
                text(dc, sub, r(tl + 12, tt + 62, tl + 100, tt + 76), pal().dim, DT_LEFT);
            }
        }
        // sliders sit together on one card
        let n = sliders();
        let sl = sl_top();
        panel(dc, r(16, sl - 4, w - 16, sl + 4 + 44 * n + OUTPUT_H), card, edge(card), sc(24));
        let mut y = sl;
        let b = BRIGHT.get();
        if b >= 0 {
            SelectObject(dc, f_glyph);
            crate::status::themes::control(dc, "\u{E706}", r(24, y, 60, y + 40), mix(pal().dim, pal().text, 0.5), DT_CENTER);
            let brc = rs.iter().find(|(_, a)| *a == Act::BrightSlide).unwrap().0;
            track(dc, brc, b as f32 / 100.0);
            SelectObject(dc, f_semi);
            text(dc, &format!("{}%", b.clamp(0, 100)), RECT { left: brc.right - sc(SL_PCT_W), right: brc.right - sc(4), ..brc }, pal().dim, DT_RIGHT);
            y += 44;
        }
        g(Act::Mute, r(24, y + 2, 60, y + 38), card, mix(card, pal().text, 0.08), sc(36));
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, if muted || vol == 0 { "\u{E74F}" } else { "\u{E767}" }, r(24, y, 60, y + 40), if muted { BAD } else { mix(pal().dim, pal().text, 0.5) }, DT_CENTER);
        let vrc = rs.iter().find(|(_, a)| *a == Act::VolSlide).unwrap().0;
        let vpct = if muted { 0 } else { vol.max(0) };
        track(dc, vrc, vpct as f32 / 100.0);
        SelectObject(dc, f_semi);
        text(dc, &format!("{}%", vpct.clamp(0, 100)), RECT { left: vrc.right - sc(SL_PCT_W), right: vrc.right - sc(4), ..vrc }, pal().dim, DT_RIGHT);
        if let Some(&(mr, _)) = rs.iter().find(|(_, a)| *a == Act::Mixer) {
            g(Act::Mixer, RECT { top: mr.top + sc(2), bottom: mr.bottom - sc(2), ..mr }, card, mix(card, pal().text, 0.08), sc(36));
            SelectObject(dc, f_glyph);
            // Windows 11's own Volume mixer icon (sliders and a speaker); Segoe MDL2 Assets has only the sliders
            let mixer = if winrust_common::style::icon_face() == "Segoe Fluent Icons" { "\u{F4C3}" } else { "\u{E9E9}" };
            crate::status::themes::control(dc, mixer, mr, mix(pal().dim, pal().text, 0.5), DT_CENTER);
        }
        let row = rs.iter().find(|(_, a)| *a == Act::Outputs).unwrap().0;
        g(Act::Outputs, row, card, mix(card, pal().text, 0.08), sc(12));
        SelectObject(dc, f_txt);
        OUTPUT_NAME.with_borrow(|name| {
            let label = if name.is_empty() { output_title() } else { name.as_str() };
            text(dc, label, RECT { left: row.left + sc(10), right: row.right - sc(36), ..row }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
        });
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, "\u{E76C}", RECT { left: row.right - sc(36), ..row }, pal().dim, DT_CENTER);
        // the player: what plays now, previous / play-pause / next
        let mc = media_card(w);
        panel(dc, mc, card, edge(card), sc(24));
        let m = crate::quick::MEDIA.lock().unwrap().clone();
        let tr = RECT { left: mc.left + sc(16), top: mc.top + sc(9), right: mc.right - sc(16 + 40 * 3 + 4), bottom: mc.top + sc(29) };
        SelectObject(dc, f_semi);
        match &m {
            Some(m) => {
                text(dc, if m.title.is_empty() { t!("Без названия", "Untitled", ar: "بلا عنوان", ja: "タイトルなし", pt: "Sem título", zh: "无标题", es: "Sin título", de: "Ohne Titel", fr: "Sans titre", tr: "Başlıksız", tw: "未命名", uk: "Без назви", it: "Senza titolo") } else { m.title.as_str() }, tr, pal().text, DT_LEFT | DT_END_ELLIPSIS);
                SelectObject(dc, f_small);
                text(dc, &m.artist, RECT { top: tr.bottom, bottom: tr.bottom + sc(18), ..tr }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
            }
            None => text(dc, t!("Ничего не воспроизводится", "Nothing playing", ar: "لا شيء قيد التشغيل", ja: "再生中のメディアはありません", pt: "Nada em reprodução", zh: "没有正在播放的内容", es: "Nada en reproducción", de: "Keine Wiedergabe", fr: "Aucune lecture en cours", tr: "Bir şey çalmıyor", tw: "目前沒有播放任何內容", uk: "Нічого не відтворюється", it: "Nessuna riproduzione in corso"), RECT { bottom: mc.bottom - sc(9), ..tr }, pal().dim, DT_LEFT | DT_VCENTER | DT_SINGLELINE),
        }
        SelectObject(dc, f_glyph);
        let playing = m.as_ref().is_some_and(|m| m.playing);
        // with a track playing, the play / pause button is the one lit control of the card
        if let Some((rc, _)) = rs.iter().find(|(_, a)| *a == Act::Media(1)) {
            if playing {
                let (cx, cy) = ((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2);
                let d = sc(15);
                fill(dc, RECT { left: cx - d, top: cy - d, right: cx + d, bottom: cy + d }, pal().accent, 2 * d);
            }
        }
        for (rc, a) in rs.iter().filter(|(_, a)| matches!(a, Act::Media(_))) {
            let Act::Media(j) = *a else { continue };
            if m.is_some() && !(playing && j == 1) {
                g(*a, *rc, card, mix(card, pal().text, 0.08), sc(36));
            }
            let glyph = match j { 0 => "\u{E892}", 2 => "\u{E893}", _ if playing => "\u{E769}", _ => "\u{E768}" };
            let ink = match (m.is_some(), playing && j == 1) {
                (false, _) => pal().dim,
                (true, true) => on_accent(),
                (true, false) => pal().text,
            };
            crate::status::themes::control(dc, glyph, *rc, ink, DT_CENTER);
        }
        // footer: the battery in a pill, the settings gear in a circle
        let (pct, ac) = BAT.get();
        if pct >= 0 {
            let pill = r(16, h - 48, 102, h - 12);
            panel(dc, pill, card, edge(card), sc(36));
            SelectObject(dc, f_glyph);
            crate::status::themes::control(dc, if ac { "\u{E83E}" } else { "\u{E83F}" }, r(26, h - 48, 50, h - 12), battery_color(pct, ac, SAVER.load(Relaxed), pal().text), DT_CENTER);
            SelectObject(dc, f_semi);
            text(dc, &format!("{pct}%"), r(54, h - 48, 98, h - 12), pal().text, DT_LEFT);
        }
        let gear = r(w - 54, h - 50, w - 14, h - 10);
        let hg = over == Some(Act::Settings("ms-settings:"));
        panel(dc, gear, card, edge(card), sc(40));
        g(Act::Settings("ms-settings:"), inset(gear, 1), card, if hg { mix(card, pal().accent, 0.18) } else { mix(card, pal().text, 0.08) }, sc(38));
        SelectObject(dc, f_glyph);
        crate::status::themes::control(dc, "\u{E713}", gear, if hg { pal().accent } else { pal().text }, DT_CENTER);
}
