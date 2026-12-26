//! Vertical bar painting layout.

use super::*;
use super::icons::battery_level;

/// The side bar: the same layout as the bottom one, run along the height (top to bottom: gear, search, Start, pins and windows,
/// tray, system, clock), icons only, or with the windows' titles (side_titles).
pub(super) unsafe fn paint_vert(dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let [f_txt, f_small, f_glyph, f_bold] = fonts;
    let l = layout(cr.bottom);
    tray::note_notify_span(argus::tray_start(l.apps.0, l.sys.0), l.clock.1, cr.bottom, true);
    let fg = GetForegroundWindow();
    let (lft, rgt) = (sc(6), cr.right - sc(6));
    let cx = (lft + rgt) / 2;
    let left = i18n::style::side() == i18n::style::Side::Left;
    let hot = HOT.get();
    let active_bg = mix(pal().active, pal().accent, 0.12);
    let cell = |y: i32, len: i32| RECT { left: lft, top: y, right: rgt, bottom: y + len };
    let titles = side_titles();

    paint_lead(dc, &l, hot, f_glyph, cell);

    BTNS.with_borrow(|btns| {
        for (i, b) in btns.iter().take(PRIMARY_N.get()).enumerate() {
            let y = l.btn_pos(i as i32);
            let r = cell(y, l.bw);
            let mid = y + l.bw / 2;
            let act = b.wins.contains(&fg);
            let att = !act && flash_phase() && flashing_in(&b.wins); // flashing: blinks until it is activated (#129)
            let (th, ta, tp) = (hv(i as i32, hot == i as i32), hv(2000 + i as i32, act), press_t(i as i32));
            if th > 0.01 || ta > 0.01 || tp > 0.0 {
                fill(dc, r, mix(mix(mix(pal().bg, pal().hover, th), active_bg, ta), pal().accent, 0.5 * tp), sc(8));
            }
            if att {
                fill(dc, r, mix(pal().bg, pal().accent, 0.4), sc(8));
            }
            if i == 0 {
                start_logo(dc, r, th, tp);
                continue;
            }
            let ic = match b.pin {
                Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
                None => b.icon,
            };
            let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic }; // a pin whose icon failed to load (#91)
            // no pop-in: an icon is always drawn at the size it was loaded at (the 260 ms zoom read as "the icons
            // changed size when the app opened")
            let full = if titles { fit::side_icon(l.bw, icon_px().min(labeled_icon_cap()), sc(2)) } else { icon_px().min(l.bw - sc(6)) };
            let isz = (full as f32 * (1.0 - 0.10 * tp)) as i32;
            let (pl, gl) = bar_label_pad();
            let icx = if titles { lft + pl + full / 2 } else { cx };
            task_icon(dc, ic, icx - isz / 2, mid - isz / 2, isz, att, &b.wins);
            if titles && !b.wins.is_empty() {
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let tc = if act || att { pal().text } else if min { mix(pal().dim, pal().text, 0.3) } else { mix(pal().text, pal().dim, 0.15) };
                SelectObject(dc, f_txt);
                text(dc, &b.title, RECT { left: lft + pl + full + gl, right: rgt - pl, ..r }, tc, DT_LEFT);
            }
            if !b.wins.is_empty() {
                // the running-app pill stands on the edge facing the screen's border
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let pl = sc(6) + (sc(12) as f32 * ta) as i32;
                let col = if act || att { pal().accent } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                let px = if left { sc(1) } else { cr.right - sc(4) };
                app_mark(dc, RECT { left: px, top: mid - pl / 2, right: px + sc(3), bottom: mid + pl / 2 }, l.bw, &b.wins, col, act || att, true);
            }
        }
    });

    fill(dc, RECT { left: cx - sc(9), top: l.apps.0 - sc(5), right: cx + sc(9), bottom: l.apps.0 - sc(5) + 1 }, pal().line, 0);

    let has_chevron = tray::chevron_shown();
    if has_chevron {
        glow(dc, TAPP, hot == TAPP, cell(l.apps.0, sc(24)), pal().bg, pal().hover, sc(8));
        let turn = hv(TF_KEY, IsWindowVisible(TRAYFLY.get()) != 0);
        chevron(dc, cx, l.apps.0 + sc(12), icon_sc(5), if left { 90.0 } else { 270.0 } + 180.0 * turn, mix(pal().text, pal().accent, turn));
    }
    SelectObject(dc, f_txt);
    let bar = bar_idx();
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar.iter().enumerate() {
            let (id, ti) = (k + 1, &t[ix]);
            let y = l.apps.0 + tray::tray_slot(k, has_chevron) as i32 * sc(24);
            if tray::drag_is_dragging_bar_slot(k) { fill(dc, cell(y + sc(2), sc(20)), mix(pal().bg, pal().line, 0.55), sc(6)); continue; }
            glow(dc, TAPP + id as i32, hot == TAPP + id as i32, cell(y, sc(24)), pal().bg, pal().hover, sc(8));
            if !ti.icon.is_null() {
                let r = tray::main_icon_bounds(cr, y);
                let size = r.right - r.left;
                icon_contrast::draw_tray(dc, r.left, r.top, ti.icon, size);
                tray_attention(dc, ix, r.left, r.top, size);
            }
        }
    });
    tray::paint_bar_overlay(dc, &l, cr, has_chevron, true);

    paint_power(dc, &l, hot, f_glyph, cell);
    if lang_slot() > 0 {
        glow(dc, LANG, hot == LANG, cell(l.sys.0, sc(lang_slot())), pal().bg, pal().hover, sc(8));
    }
    let has_grp = net_slot() > 0 || vol_slot() > 0 || BAT.get().0 >= 0;
    let grp = cell(l.sys.0 + sc(lang_slot() + 2), l.sys.1 - l.sys.0 - sc(lang_slot() + 2));
    let (tg, pg) = (hv(SYS_GRP, matches!(hot, WIFI_I | VOL_I | BAT_I | DEV_I) || matches!(fly::open_kind(), Some(fly::Kind::Quick | fly::Kind::Volume | fly::Kind::Wifi))), press_t(WIFI_I).max(press_t(VOL_I)).max(press_t(BAT_I)));
    if has_grp && (tg > 0.01 || pg > 0.0) {
        fill(dc, grp, mix(mix(pal().bg, tray::hover::color(), tg), pal().accent, 0.5 * pg), sc(8));
    }
    SelectObject(dc, f_bold);
    if lang_slot() > 0 {
        paint_language(dc, cell(l.sys.0, sc(lang_slot())), pal().text);
    }
    let y0 = l.sys.0 + sc(lang_slot());
    if net_slot() > 0 { net_icon(dc, cx, y0 + sc(SYS_WIFI) / 2, icon_sc(17), f_glyph); }
    SelectObject(dc, f_glyph);
    let y1 = y0 + sc(net_slot());
    if vol_slot() > 0 && !crate::status::themes::speaker(dc, cx, y1 + sc(SYS_VOL)/2, icon_sc(19).min(sc(SYS_VOL)), pal().text) {
        let (vol, muted) = VOL.get();
        let vg = if muted || vol == 0 { "\u{E74F}" } else if vol < 34 { "\u{E993}" } else if vol < 67 { "\u{E994}" } else { "\u{E995}" };
        text(dc, vg, cell(y1, sc(SYS_VOL)), if muted { BAD } else { pal().text }, DT_CENTER);
    }
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let col = battery_color(pct, ac, SAVER.load(Relaxed), pal().text);
        let (bw, bh) = (icon_sc(SYS_BAT_W), icon_sc(11));
        let (bx, by) = (cx - bw / 2 - sc(1), y1 + sc(vol_slot()));
        if !crate::status::themes::battery(dc, cx, by + bw/2, bw + sc(1), col) {
            fill(dc, RECT { left: bx, top: by, right: bx + bw, bottom: by + bh }, col, sc(4));
            fill(dc, RECT { left: bx + sc(1), top: by + sc(1), right: bx + bw - sc(1), bottom: by + bh - sc(1) }, mix(pal().bg, pal().hover, tg), sc(3));
            battery_level(dc, RECT { left: bx, top: by, right: bx + bw, bottom: by + bh }, pct, ac, col);
            fill(dc, RECT { left: bx + bw + sc(1), top: by + sc(3), right: bx + bw + sc(3), bottom: by + bh - sc(3) }, col, sc(1));
        }
        SelectObject(dc, f_small);
        text(dc, &format!("{pct}%"), cell(y1 + sc(vol_slot() + SYS_BAT_W + 8), sc(18)), pal().text, DT_CENTER);
    }

    if l.clock.1 <= l.clock.0 { return; }
    let cb = side_clock_rect(cr.right, l.clock.0, l.clock.1, titles, sc(NARROW_PAD_X), sc(6));
    glow(dc, CLOCK, hot == CLOCK || fly::is_open(fly::Kind::Cal) && !fly::month_only(), cb, pal().bg, pal().hover, sc(8));
    paint_vert_clock(dc, cb, f_bold, f_small);
}

