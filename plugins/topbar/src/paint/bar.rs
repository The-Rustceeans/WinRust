//! Main horizontal bar paint routine.

use super::*;
use super::icons::battery_level;
use super::surface::{bg_layer, frame_buffer, layer_matches};
use super::vertical::paint_vert;

pub(crate) unsafe fn paint(hwnd: HWND) {
    let _t = liquid::Span::new("bar-frame");
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hwnd, &mut cr);
    let h = cr.bottom;
    if cr.right <= 0 || h <= 0 { EndPaint(hwnd, &ps); return; }
    let alpha = bar_alpha();
    let per_pixel = alpha < 255;
    let dib = style().glass() || per_pixel || crate::dim::enabled();
    let previous = FRAME.get().bmp;
    let (dc, bits) = FRAME.with(|slot| frame_buffer(slot, wdc, cr.right, h, dib));
    if dc.is_null() { EndPaint(hwnd, &ps); return; }
    // Keep the other pixels and the animation timers from the last full frame.
    if previous == FRAME.get().bmp && !vert() && layer_matches(hwnd, style().glass() || per_pixel) && super::strip::repaint(hwnd, wdc, dc, bits, cr, ps.rcPaint, alpha) { EndPaint(hwnd, &ps); return; }
    BUSY.set(false); super::strip::note_frame(cr, alpha);
    if style().glass() && !bits.is_null() {
        std::slice::from_raw_parts_mut(bits, (cr.right * h) as usize).fill(0);
    }
    let _frame = style().glass().then(|| liquid::frame(dc, bits, cr.right, h));
    if style().glass() {
        let _b = liquid::Span::new("  bar-base");
        // the glass is made for where the bar stands, also while it slides in or out
        liquid::home(mac_dock().then(|| (bar_x_w().0, bar_top())));
        liquid::base(hwnd, bits, cr.right, h, mac::radius(h), liquid::Mat::Bar, true);
        liquid::home(None);
    } else {
        // the background (gradient, facets, hairlines) is the same every frame: drawn once per size / style, then copied
        BitBlt(dc, 0, 0, cr.right, h, bg_layer(wdc, cr), 0, 0, SRCCOPY);
        if per_pixel { BG_SNAP.with(|s| background(bits, cr.right, h, &mut s.borrow_mut())); }
    }
    let _pm = winrust_common::dwrite::premultiplied_scope(!style().glass() && alpha < 255);
    SetBkMode(dc, TRANSPARENT as i32);
    let [f_txt, f_small, f_glyph, f_bold] = bar_fonts();
    let of = SelectObject(dc, f_txt);

    'horiz: {

    if vert() {
        paint_vert(dc, cr, [f_txt, f_small, f_glyph, f_bold]);
        break 'horiz;
    }
    if mac_dock() {
        {
            let _c = liquid::Span::new("  bar-content");
            mac::paint(dc, cr, [f_txt, f_small, f_glyph, f_bold]);
        }
        let _w = liquid::Span::new("  bar-follow");
        mac::follow_width(hwnd);
        break 'horiz;
    }
    winrust_common::dwrite::begin_text_frame(dc, cr.right, h); // the dock and the vertical bar see to their own
    let l = layout(cr.right);
    let fg = GetForegroundWindow();
    let inset = bar_btn_inset();
    let (top, bot) = (inset, h - inset);
    let mid = (top + bot) / 2;
    let cell = |x: i32, w: i32| RECT { left: x, top, right: x + w, bottom: bot };
    // a button being dragged follows the pointer (drawn last, on top); the others glide to their slots
    let dragging = BUTTON_DRAG.with_borrow(|d| d.as_ref().filter(|d| d.moved).map(|d| (d.button.clone(), d.cur_x - d.grab)));
    let hot = if dragging.is_some() { -1 } else { HOT.get() };
    let active_bg = mix(pal().active, pal().accent, 0.12); // the focused app's button: a hint of the accent, not plain grey
    let rad = bar_btn_rad();
    let win98 = style() == i18n::style::Style::Win98;
    let mark_gap = bar_mark_gap();

    paint_lead(dc, &l, hot, f_glyph, cell);

    // Start, pinned apps, open windows (center)
    SelectObject(dc, f_txt);
    BTNS.with_borrow(|btns| {
        let n = btns.len().min(PRIMARY_N.get());
        // Hover and clock repaints normally find every app already at its target.
        let settled = dragging.is_none() && SLIDE.with_borrow(|slides| PINS.with_borrow(|pins| {
            row_settled(&btns[..n], pins, slides, |i| l.btn_pos(i))
        }));
        let keys: Vec<Option<DragButton>> = if settled { Vec::new() } else {
            glide_frame(); (0..n).map(|i| if i == 0 { None } else { key_for_button(&btns[i]) }).collect()
        };
        let last = dragging.as_ref().and_then(|(d, _)| keys.iter().position(|k| k.as_ref() == Some(d)));
        for i in (0..n).filter(|&i| Some(i) != last).chain(last) {
            let b = &btns[i];
            let lifted = dragging.as_ref().is_some_and(|(d, _)| keys[i].as_ref() == Some(d));
            if lifted { winrust_common::dwrite::flush_text_frame(); }
            let x = if lifted {
                let x = dragging.as_ref().map_or(0, |d| d.1).clamp(l.x0, (l.apps.0 - l.bw).max(l.x0));
                SLIDE.with_borrow_mut(|v| if let Some(e) = v.iter_mut().find(|(k, _)| Some(k) == keys[i].as_ref()) { e.1 = x as f32 }); // dropping glides from here
                x
            } else if settled || i == 0 { l.btn_pos(i as i32) } else { slide_x(&keys[i], l.btn_pos(i as i32)) };
            let bw = l.btn_width(i as i32);
            let r = RECT { left: x, top, right: x + bw, bottom: bot };
            let labeled = show_labels() && i > 0 && !b.wins.is_empty() && bw > l.bw + sc(16);
            let act = b.wins.contains(&fg);
            let att = !act && flash_phase() && flashing_in(&b.wins); // flashing: blinks until it is activated (#129)
            let (th, ta, tp) = (if lifted { 1.0 } else { hv(i as i32, hot == i as i32) }, hv(2000 + i as i32, act), press_t(i as i32));
            if th > 0.01 || ta > 0.01 || tp > 0.0 {
                let base = if labeled { mix(pal().bg, pal().text, 0.05) } else { pal().bg };
                fill(dc, r, mix(mix(mix(base, pal().hover, th), active_bg, ta), pal().accent, 0.5 * tp), rad);
            } else if labeled || win98 || (win7_aero() && !b.wins.is_empty()) {
                // 98 buttons are always raised; 7 puts a glass tile under every running app
                let base = if win98 { pal().bg } else { mix(pal().bg, pal().text, 0.05) };
                fill(dc, r, base, rad);
            }
            if att {
                fill(dc, r, mix(pal().bg, pal().accent, 0.4), rad);
            }
            if i == 0 {
                // Windows logo in four tiles, lit from the top left; grows a little on hover, squeezes on click
                start_logo(dc, r, th, tp);
                continue;
            }
            let ic = match b.pin {
                Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
                None => b.icon,
            };
            let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic }; // a pin whose icon failed to load (#91)
            if labeled {
                let isz = (icon_px().min(labeled_icon_cap()).min((bot - top - sc(8)).max(sc(12))) as f32 * (1.0 - 0.10 * tp)) as i32;
                let (pl, gl) = bar_label_pad();
                let ix = x + pl;
                task_icon(dc, ic, ix, mid - isz / 2 - sc(1) - (sc(1) as f32 * th) as i32, isz, att, &b.wins);
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let tc = if act || att { pal().text } else if min { mix(pal().dim, pal().text, 0.3) } else { mix(pal().text, pal().dim, 0.15) };
                text(dc, &b.title, RECT { left: ix + isz + gl, top, right: x + bw - pl, bottom: bot - sc(2) }, tc, DT_LEFT);
                let pw = sc(8) + (sc(16) as f32 * ta) as i32;
                let py = bot - mark_gap;
                let col = if act || att { pal().accent } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                app_mark(dc, RECT { left: x + (bw - pw) / 2, top: py, right: x + (bw + pw) / 2, bottom: py + sc(3) }, bw, &b.wins, col, act || att, false);
            } else {
                // squeezes a little on click, lifts a pixel on hover; the size itself never changes
                let want = bar_compact_icon();
                let isz = (want.min(bw - sc(6)).min(bot - top - sc(4)) as f32 * (1.0 - 0.10 * tp)) as i32;
                task_icon(dc, ic, x + (bw - isz) / 2, mid - isz / 2 - sc(2) - (sc(1) as f32 * th) as i32, isz, att, &b.wins);
                if !b.wins.is_empty() {
                    let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                    let pw = sc(6) + (sc(12) as f32 * ta) as i32; // the running-app pill stretches when its window is active
                    let py = bot - mark_gap;
                    let col = if act || att { pal().accent } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                    app_pill(dc, RECT { left: x + (bw - pw) / 2, top: py, right: x + (bw + pw) / 2, bottom: py + sc(3) }, bw, &b.wins, col, act || att);
                }
            }
        }
        if !settled {
            SLIDE.with_borrow_mut(|v| {
                v.retain(|(k, _)| keys.iter().any(|x| x.as_ref() == Some(k)));
                // Restore slot order after a drag so the next settled frame can zip the rows.
                if dragging.is_none() { v.sort_unstable_by(|a, b| a.1.total_cmp(&b.1)); }
            });
        }
    });

    // a hairline between the app buttons and the tray side
    fill(dc, RECT { left: l.apps.0 - sc(5), top: mid - sc(9), right: l.apps.0 - sc(5) + 1, bottom: mid + sc(9) }, pal().line, 0);

    if win98 { // the notification area is one sunken field
        fill(dc, RECT { left: l.apps.0 - sc(2), top, right: l.clock.1, bottom: bot }, mix(pal().bg, 0, 0.06), rad);
    }

    // tray apps
    let has_chevron = tray::chevron_shown();
    if has_chevron {
        glow(dc, TAPP, hot == TAPP, cell(l.apps.0, sc(24)), pal().bg, pal().hover, sc(8));
        SelectObject(dc, f_glyph);
        let open_tf = IsWindowVisible(TRAYFLY.get()) != 0;
        let turn = hv(TF_KEY, open_tf); // the chevron turns over as the flyout opens, and back
        let cc = cell(l.apps.0, sc(24));
        chevron(dc, (cc.left + cc.right) / 2, mid, icon_sc(5), if at_top() { 180.0 } else { 0.0 } + 180.0 * turn, mix(pal().text, pal().accent, turn));
    }
    SelectObject(dc, f_txt);
    let bar = bar_idx();
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar.iter().enumerate() {
            let (id, ti) = (k + 1, &t[ix]);
            let x = l.apps.0 + tray::tray_slot(k, has_chevron) as i32 * sc(24);
            if tray::drag_is_dragging_bar_slot(k) { fill(dc, cell(x + sc(2), sc(20)), mix(pal().bg, pal().line, 0.55), sc(6)); continue; }
            glow(dc, TAPP + id as i32, hot == TAPP + id as i32, cell(x, sc(24)), pal().bg, pal().hover, sc(8));
            if !ti.icon.is_null() {
                let r = tray::main_icon_bounds(cr, x);
                let size = r.right - r.left;
                icon_contrast::draw_tray(dc, r.left, r.top, ti.icon, size);
                tray_attention(dc, ix, r.left, r.top, size);
            }
        }
    });
    tray::paint_bar_overlay(dc, &l, cr, has_chevron, false);

    draw_widgets(dc, &l, top, bot);
    argus::place_tray(l.sys.0, l.sys.1, top, bot); // the tray stand-in Argus measures its strip's place from
    tray::note_notify_span(argus::tray_start(l.apps.0, l.sys.0), l.clock.1, cr.right, false);
    // system group: language on its own, then one pill for wifi + volume + battery (like Windows 11: they open one panel)
    paint_power(dc, &l, hot, f_glyph, |s, len| RECT { left: s, top, right: s + len, bottom: bot });
    let tb = RECT { left: l.sys.0, top, right: l.sys.1, bottom: bot };
    if lang_slot() > 0 {
        glow(dc, LANG, hot == LANG, cell(tb.left, sc(lang_slot())), pal().bg, pal().hover, sc(8));
    }
    let (x, devs) = (tb.left + sc(lang_slot()), crate::devbat::list());
    let has_grp = net_slot() > 0 || vol_slot() > 0 || BAT.get().0 >= 0 || !devs.is_empty();
    let grp = RECT { left: tb.left + sc(lang_slot() + 2), top, right: tb.right, bottom: bot };
    let (tg, pg) = (hv(SYS_GRP, matches!(hot, WIFI_I | VOL_I | BAT_I | DEV_I) || matches!(fly::open_kind(), Some(fly::Kind::Quick | fly::Kind::Volume | fly::Kind::Wifi))), press_t(WIFI_I).max(press_t(VOL_I)).max(press_t(BAT_I)));
    if has_grp && (tg > 0.01 || pg > 0.0) { fill(dc, grp, mix(mix(pal().bg, tray::hover::color(), tg), pal().accent, 0.5 * pg), sc(8)); }
    SelectObject(dc, f_bold);
    if lang_slot() > 0 { paint_language(dc, cell(tb.left, sc(lang_slot())), pal().text); }
    if net_slot() > 0 { net_icon(dc, x + sc(SYS_WIFI) / 2, mid, icon_sc(17), f_glyph); }
    SelectObject(dc, f_glyph);
    let xv = x + sc(net_slot());
    if vol_slot() > 0 && !crate::status::themes::speaker(dc, xv + sc(SYS_VOL)/2, mid, icon_sc(19).min(sc(SYS_VOL)), pal().text) {
        let (vol, muted) = VOL.get();
        let vg = if muted || vol == 0 { "\u{E74F}" } else if vol < 34 { "\u{E993}" } else if vol < 67 { "\u{E994}" } else { "\u{E995}" };
        text(dc, vg, cell(xv, sc(SYS_VOL)), if muted { BAD } else { pal().text }, DT_CENTER);
    }
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let x = xv + sc(vol_slot());
        let col = battery_color(pct, ac, SAVER.load(Relaxed), pal().text);
        let (bw, bh) = (icon_sc(SYS_BAT_W), icon_sc(11));
        let by = mid - bh / 2;
        if !crate::status::themes::battery(dc, x + (bw + sc(3))/2, mid, bw + sc(1), col) {
            fill(dc, RECT { left: x, top: by, right: x + bw, bottom: by + bh }, col, sc(4)); // outline
            fill(dc, RECT { left: x + sc(1), top: by + sc(1), right: x + bw - sc(1), bottom: by + bh - sc(1) }, mix(pal().bg, pal().hover, tg), sc(3));
            battery_level(dc, RECT { left: x, top: by, right: x + bw, bottom: by + bh }, pct, ac, col);
            fill(dc, RECT { left: x + bw + sc(1), top: by + sc(3), right: x + bw + sc(3), bottom: by + bh - sc(3) }, col, sc(1)); // terminal nub
        }
        SelectObject(dc, f_txt);
        text(dc, &format!("{pct}%"), cell(x + bw + sc(8), sc(SYS_BAT_PCT)), pal().text, DT_LEFT);
    }
    // the connected devices' batteries (mouse, headset, controller) after the PC's own
    let mut xd = xv + sc(vol_slot()) + if pct >= 0 { sc(SYS_BAT) } else { 0 };
    for d in devs {
        SelectObject(dc, f_glyph);
        text(dc, d.glyph, cell(xd, sc(22)), pal().text, DT_CENTER);
        SelectObject(dc, f_txt);
        text(dc, &format!("{}%", d.pct), cell(xd + sc(24), sc(SYS_DEV - 24)), if d.pct <= 15 { BAD } else { pal().text }, DT_LEFT);
        xd += sc(SYS_DEV);
    }

    // time (semibold) over the date (dimmed); the cell is as wide as the wider line, so both get the same air
    if l.clock.1 > l.clock.0 {
        let cb = cell(l.clock.0, l.clock.1 - l.clock.0);
        glow(dc, CLOCK, hot == CLOCK || fly::is_open(fly::Kind::Cal) && !fly::month_only(), cb, pal().bg, pal().hover, sc(8));
        let (tm, dt) = clock_texts();
        SelectObject(dc, f_bold);
        text(dc, &tm, RECT { left: cb.left, top: cb.top, right: cb.right, bottom: if dt.is_empty() { cb.bottom } else { mid + sc(1) } }, pal().text, DT_CENTER);
        SelectObject(dc, f_small);
        text(dc, &dt, RECT { left: cb.left, top: mid - sc(1), right: cb.right, bottom: cb.bottom }, mix(pal().dim, pal().text, 0.35), DT_CENTER);
    }
    // Windows 7: the show-desktop strip at the bar's right end — layout() reserves sc(showdesk_w()) right of the
    // clock, and hit() sends a click there to SHOWDESK (#87's sliver, now wide enough to aim at)
    if win7() && !vert() {
        let sd = RECT { left: l.showdesk_x, top, right: cr.right, bottom: bot };
        let t = hv(SHOWDESK, hot == SHOWDESK);
        let p = pal();
        if t > 0.01 {
            fill(dc, sd, mix(mix(p.bg, p.text, 0.06), p.hover, t), 0);
        }
        let (hw, hx) = (sc(1).max(1), sd.left - sc(1).max(1));
        fill(dc, RECT { left: hx, top, right: hx + hw, bottom: bot }, mix(p.bg, p.line, 0.6 + 0.4 * t), 0);
    }
    winrust_common::dwrite::finish_text_frame();
    }

    if style().glass() {
        liquid::present(hwnd, dc, bits, cr.right, h);
    } else if per_pixel {
        BG_SNAP.with(|s| present(hwnd, wdc, dc, bits, s.borrow().as_slice(), cr, alpha, per_pixel, crate::dim::amount(hwnd)));
    } else {
        present(hwnd, wdc, dc, bits, &[], cr, alpha, per_pixel, crate::dim::amount(hwnd));
    }
    SelectObject(dc, of);
    if BUSY.get() {
        winrust_common::frames::next(hwnd, 4); // next animation frame
    } else {
        KillTimer(hwnd, 4);
    }
    // the charging icon pulses: a repaint per step, only while charging, visible, and animations are on
    let (pct, ac) = BAT.get();
    if battery_moves(pct, ac) && winrust_common::motion::enabled() && IsWindowVisible(hwnd) != 0 && !FULLSCREEN.load(Relaxed) {
        SetTimer(hwnd, 9, CHARGE_STEP_MS as u32, None);
    } else { KillTimer(hwnd, 9); }
    EndPaint(hwnd, &ps);
}

/// Compare borrowed identities in slot order, skipping Start. Even a fractional offset
/// needs slide_x to finish the glide before we can skip updating the slide list.
pub(super) fn row_settled(btns: &[Btn], pins: &[Pin], slides: &[(DragButton, f32)], target: impl Fn(i32) -> i32) -> bool {
    slides.len() == btns.len().saturating_sub(1) && btns.iter().skip(1).zip(slides).enumerate().all(|(i, (b, (key, x)))| {
        *x == target(i as i32 + 1) as f32 && match (b.pin, key) {
            (Some(p), DragButton::Pin(path)) => pins.get(p).is_some_and(|pin| pin.lnk == *path),
            (None, DragButton::Window(w)) => b.wins.first().is_some_and(|&hwnd| hwnd as isize == *w),
            _ => false,
        }
    })
}
