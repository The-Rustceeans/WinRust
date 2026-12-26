//! topbar: macOS dock paint pass.

use super::*;

/// Paints the bar over its glass.
pub(crate) unsafe fn paint(dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let [f_txt, f_small, f_glyph, _] = fonts;
    let h = cr.bottom;
    winrust_common::dwrite::begin_text_frame(dc, cr.right, h); // one pass for all the labels: each on its own cost 2 ms
    let _l = liquid::Span::new("    layout");
    let l = layout(cr.right);
    if !second::lent() {
        tray::note_notify_span(argus::tray_start(l.apps.0, l.sys.0), l.clock.1, cr.right, false);
    }
    drop(_l);
    let fg = GetForegroundWindow();
    let hot = HOT.get();
    let ink = pal().text;
    let rest = icon_rest();
    let mid = h / 2;
    let n = primary_n() as i32;
    let tile = |x: i32, w: i32| {
        let m = (w / 6).min(sc(4));
        RECT { left: x + m, top: sc(3), right: x + w - m, bottom: h - sc(3) }
    };
    let lit = |k: i32, on: bool| hv(k, on) * 0.1 + press_t(k) * 0.07;

    // Start
    let start_w = l.btn_width(0);
    if start_w > 0 {
        wash(dc, tile(l.start_x, start_w), lit(0, hot == 0 || fly::is_open(fly::Kind::Start)), sc(9));
        start_mark(dc, l.start_x as f32 + start_w as f32 / 2.0, mid as f32, (rest * 0.68).round(), ink, 0.9 - 0.3 * press_t(0));
    }

    // search: a pill, or just the magnifier
    let (sx, sw, pill) = search();
    if sw > 0 && !pill {
        wash(dc, tile(sx - sc(2), sw + sc(4)), lit(SEARCH, hot == SEARCH), sc(9));
        magnifier(dc, (sx + sw / 2) as f32, mid as f32, (rest * 0.6).round(), ink, 0.9 - 0.3 * press_t(SEARCH));
    }
    // Task View: two windows, one behind the other
    let (tx, tw) = taskview();
    if tw > 0 {
        wash(dc, tile(tx - sc(2), tw + sc(4)), lit(TASKVIEW, hot == TASKVIEW || IsWindowVisible(SWWND.get()) != 0), sc(9));
        windows_mark(dc, (tx + tw / 2) as f32, mid as f32, (rest * 0.62).round(), ink, 0.9 - 0.3 * press_t(TASKVIEW));
    }
    if sw > 0 && pill {
        let r = RECT { left: sx, top: sc(6), right: sx + sw, bottom: h - sc(6) };
        field(dc, r, hv(SEARCH, hot == SEARCH) + press_t(SEARCH), (r.bottom - r.top) / 2);
        magnifier(dc, (r.left + sc(19)) as f32, mid as f32, sc(13) as f32, ink, 0.6);
        SelectObject(dc, f_txt);
        text(dc, t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", tw: "搜尋", uk: "Пошук", fr: "Rechercher", de: "Suchen", tr: "Ara"), RECT { left: r.left + sc(34), right: r.right - sc(10), ..r }, pal().dim, DT_LEFT);
    }
    if n > 1 && apps_x0() > pad() {
        divider(dc, apps_x0() - divider_room() / 2, h);
    }
    let _a = liquid::Span::new("    apps");

    // the apps: a tile behind the one in front, a short line under each running one
    let a0 = apps_x0();
    let apps_limit = (l.apps.0 - divider_room()).max(a0);
    let app_rest = if l.bw >= cell() {
        rest
    } else {
        let air = (sc(18) as f32 * l.bw as f32 / cell().max(1) as f32).round().clamp(sc(4) as f32, sc(18) as f32);
        rest.min((l.bw as f32 - air).max(sc(10) as f32))
    };
    let saved = SaveDC(dc);
    IntersectClipRect(dc, a0, 0, apps_limit, h);
    BTNS.with_borrow(|btns| {
        for (i, b) in btns.iter().take(PRIMARY_N.get()).enumerate().skip(1) {
            let k = i as i32;
            let x = l.btn_pos(k);
            if x >= apps_limit {
                break;
            }
            let cx = x as f32 + l.bw as f32 / 2.0;
            let act = b.wins.contains(&fg);
            let tp = press_t(k);
            let key = b.pin.map(|p| -(p as isize) - 1).or_else(|| b.wins.first().map(|&w| w as isize)).unwrap_or(0);
            let att = !act && flash_phase() && flashing_in(&b.wins);
            wash(dc, tile(x, l.bw), if act { 0.13 } else { 0.0 } + lit(k, hot == k), sc(9));
            let s = (app_rest * (0.7 + 0.3 * appear(key))).round();
            let lift = hop(key, !b.wins.is_empty(), att && attention_mode() == attention::Mode::Blink) * sc(4) as f32;
            let ic = match b.pin {
                Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
                None => b.icon,
            };
            let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic };
            let ic = second::icon_for(b, ic);
            if !ic.is_null() {
                draw_icon(dc, ic, (cx - s / 2.0).round(), ((h as f32 - s) / 2.0 - sc(1) as f32 - lift).round(), s, tp);
                progress::paint(dc, (cx - s / 2.0).round() as i32, ((h as f32 - s) / 2.0 - sc(1) as f32 - lift).round() as i32, s as i32, &b.wins, true);
            }
            if !b.wins.is_empty() && i18n::style::glass_cfg().dots {
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let w = if act { sc(14).min((l.bw - sc(4)).max(sc(5))) } else { sc(5).min((l.bw - sc(2)).max(sc(3))) } as f32;
                let t = (sc(4) as f32 * 0.5).max(2.0);
                let (c, a) = if att { (pal().accent, 1.0) } else { (ink, if act { 0.78 } else if min { 0.3 } else { 0.46 }) };
                fill_round(dc, cx - w / 2.0, h as f32 - sc(5) as f32 * 0.5 - t, w, t, t / 2.0, c, a);
            }
        }
    });
    RestoreDC(dc, saved);
    let apps_right = if n > 1 { (a0 + (n - 1) * l.bw).min(apps_limit) } else { a0 - divider_room() };
    divider(dc, apps_right + divider_room() / 2, h);

    drop(_a);
    let _r = liquid::Span::new("    right");
    // the right group: the same pieces as the other styles, soft washes for hover
    let (top, bot) = (sc(6), h - sc(6));
    let cell = |x: i32, w: i32| RECT { left: x, top, right: x + w, bottom: bot };
    let has_chevron = tray::chevron_shown();
    if has_chevron {
        let open_tf = IsWindowVisible(TRAYFLY.get()) != 0;
        wash(dc, cell(l.apps.0, sc(24)), lit(TAPP, hot == TAPP || open_tf), sc(8));
        let turn = ease(hv(TF_KEY, open_tf));
        let cc = cell(l.apps.0, sc(24));
        chevron(dc, (cc.left + cc.right) / 2, mid, icon_sc(5), 180.0 + 180.0 * turn, mix(ink, pal().accent, turn));
    }
    let bar = bar_idx();
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar.iter().enumerate() {
            let (i, ti) = (k + 1, &t[ix]);
            let x = l.apps.0 + tray::tray_slot(k, has_chevron) as i32 * sc(24);
            if tray::drag_is_dragging_bar_slot(k) { wash(dc, cell(x + sc(2), sc(20)), 0.14, sc(6)); continue; }
            wash(dc, cell(x, sc(24)), lit(TAPP + i as i32, hot == TAPP + i as i32), sc(8));
            if !ti.icon.is_null() {
                let size = sc(tray::tray_px());
                let (dx, dy) = (x + (sc(24) - size) / 2, mid - size / 2);
                if !draw_tray_icon(dc, ti.icon, dx as f32, dy as f32, size as f32) {
                    DrawIconEx(dc, dx, dy, ti.icon, size, size, 0, null_mut(), DI_NORMAL);
                }
                tray_attention(dc, ix, dx, dy, size);
            }
        }
    });
    tray::paint_bar_overlay(dc, &l, cr, has_chevron, false);
    SelectObject(dc, f_txt);
    draw_widgets(dc, &l, top, bot);
    paint_power(dc, &l, hot, f_glyph, |s, len| RECT { left: s, top, right: s + len, bottom: bot });
    let tb = RECT { left: l.sys.0, top, right: l.sys.1, bottom: bot };
    let (st, vink) = status();
    wash(dc, cell(tb.left, st.lang), lit(LANG, hot == LANG), sc(8));
    let grp = RECT { left: tb.left + st.pill, top, right: tb.right, bottom: bot };
    let has_grp = net_slot() > 0 || vol_slot() > 0 || BAT.get().0 >= 0 || st.dev_n > 0;
    let tg = hv(SYS_GRP, matches!(hot, WIFI_I | VOL_I | BAT_I | DEV_I) || fly::is_open(fly::Kind::Quick));
    if has_grp { wash(dc, grp, tg * 0.1 + press_t(WIFI_I).max(press_t(VOL_I)).max(press_t(BAT_I)).max(press_t(DEV_I)) * 0.07, sc(8)); }
    SelectObject(dc, f_small);
    if st.lang > 0 { paint_language(dc, cell(tb.left, st.lang), mix(ink, pal().dim, 0.3)); }
    if net_slot() > 0 { net_icon(dc, tb.left + st.wifi.0, mid, st.wifi.1, f_glyph); }
    SelectObject(dc, f_glyph);
    if vol_slot() > 0 && !crate::status::themes::speaker(dc, tb.left + st.vol + vink[1]/2, mid, st.wifi.1, ink) {
        let (vol, muted) = VOL.get();
        let vg = if muted || vol == 0 { "\u{E74F}" } else if vol < 34 { "\u{E993}" } else if vol < 67 { "\u{E994}" } else { "\u{E995}" };
        SetTextColor(dc, if muted { BAD } else { ink });
        let vw = wide(vg);
        windows_sys::Win32::Graphics::Gdi::TextOutW(dc, tb.left + st.vol - vink[0], mid - vink[3] / 2 - vink[2], vw.as_ptr(), vw.len() as i32 - 1);
    }
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        // the battery: a rounded outline, the charge as a fill, the percentage beside it
        let x = tb.left + st.bat.0;
        let (bw, bh) = (st.bat.1, st.bat.2);
        let by = mid - bh / 2;
        if !crate::status::themes::battery(dc, x + bw/2, mid, bw, battery_color(pct, ac, SAVER.load(Relaxed), ink)) {
            let g = canvas(dc);
            if !g.is_null() {
                let mut pen: *mut GpPen = null_mut();
                GdipCreatePen1(argb(ink, 0.55), sc(1) as f32, UnitPixel, &mut pen);
                let o = round_path(x as f32 + 0.5, by as f32 + 0.5, bw as f32 - 1.0, bh as f32 - 1.0, sc(3) as f32);
                windows_sys::Win32::Graphics::GdiPlus::GdipDrawPath(g, pen, o);
                GdipDeletePen(pen);
                GdipDeletePath(o);
                let col = battery_color(pct, ac, SAVER.load(Relaxed), ink);
                let fw = ((bw - sc(4)) as f32 * pct as f32 / 100.0).max(sc(2) as f32);
                let f = round_path(x as f32 + sc(2) as f32, by as f32 + sc(2) as f32, fw, (bh - sc(4)) as f32, sc(1) as f32 + 0.5);
                let mut br: *mut GpSolidFill = null_mut();
                GdipCreateSolidFill(argb(col, 1.0), &mut br);
                GdipFillPath(g, br as *mut GpBrush, f);
                GdipDeletePath(f);
                let nub = round_path((x + bw) as f32 + sc(1) as f32 * 0.5, (by + bh / 2) as f32 - sc(2) as f32, sc(2) as f32, sc(4) as f32, sc(1) as f32);
                windows_sys::Win32::Graphics::GdiPlus::GdipSetSolidFillColor(br, argb(ink, 0.55));
                GdipFillPath(g, br as *mut GpBrush, nub);
                GdipDeletePath(nub);
                GdipDeleteBrush(br as *mut GpBrush);
                GdipDeleteGraphics(g);
            }
        }
        SelectObject(dc, f_small);
        text(dc, &format!("{pct}%"), RECT { left: tb.left + st.pct, top, right: tb.right + sc(40), bottom: bot }, ink, DT_LEFT | DT_NOCLIP);
    }
    if st.dev_n > 0 {
        let devs = crate::devbat::list();
        for (slot, d) in st.devs[..st.dev_n].iter().zip(&devs) {
            SelectObject(dc, f_glyph);
            text(dc, d.glyph, RECT { left: tb.left + slot.glyph, top, right: tb.left + slot.glyph + slot.glyph_w, bottom: bot }, ink, DT_CENTER);
            SelectObject(dc, f_small);
            text(dc, &format!("{}%", d.pct), RECT { left: tb.left + slot.pct, top, right: tb.right + sc(40), bottom: bot }, if d.pct <= 15 { BAD } else { ink }, DT_LEFT | DT_NOCLIP);
        }
    }
    // the bell: lit in the accent with their number when notifications wait
    let bw = bell_w();
    if bw > 0 {
        let b = cell(bell_x(&l), bw);
        let count = NOTES.get();
        wash(dc, b, lit(BELL, hot == BELL), sc(8));
        SelectObject(dc, f_glyph);
        let gl = RECT { right: if count > 0 { b.left + sc(30) } else { b.right }, ..b };
        text(dc, if quiet::on() { "\u{E7ED}" } else { "\u{EA8F}" }, gl, if count > 0 { ink } else { mix(ink, pal().dim, 0.5) }, DT_CENTER);
        if count > 0 {
            // the number in a small accent capsule
            let s = if count > 9 { "9+".to_string() } else { count.to_string() };
            let (pw, ph) = (sc(if count > 9 { 20 } else { 16 }) as f32, sc(16) as f32);
            let px = (b.left + sc(27)) as f32;
            fill_round(dc, px, mid as f32 - ph / 2.0, pw, ph, ph / 2.0, pal().accent, 1.0);
            SelectObject(dc, f_small);
            text(dc, &s, RECT { left: px as i32, top: b.top, right: (px + pw) as i32, bottom: b.bottom }, rgb(255, 255, 255), DT_CENTER);
        }
    }
    // the clock: the time and the date on one line
    if opt(Opt::NoClock) != 0 || second::hides().clock {
        return winrust_common::dwrite::finish_text_frame();
    }
    let cb = cell(l.clock.0, l.clock.1 - l.clock.0);
    wash(dc, cb, lit(CLOCK, hot == CLOCK || fly::is_open(fly::Kind::Cal) && !fly::month_only()), sc(8));
    SelectObject(dc, f_txt);
    text(dc, &clock_line(), cb, ink, DT_CENTER);
    winrust_common::dwrite::finish_text_frame();
}
