//! The rows of a page: their cards, texts, switches, sliders, fields and pictures.

use super::cache::{preview_picture, program_icon};
use super::values::{Value, groups, value, value_switch, value_text};
use super::video::walls_row;
use super::*;

pub(super) unsafe fn paint_rows(mem: HDC, a: &App, t: Theme, view: RECT, scroll: i32, hover: Option<usize>, ink: &mut Ink) {
    unsafe {
        let Some(pg) = a.pages.get(a.page) else { return };
        let cw = view.right;
        let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let body = a.fonts[0];
        let small = a.fonts[3];
        // a switch at the right end of `inner`: None is drawn disabled
        let switch = |i: usize, inner: RECT, r: RECT, on: Option<bool>| {
            let at = fx::FX.with_borrow_mut(|f| f.knob(i, on == Some(true))); // the knob glides
            glass::with_canvas(mem, |g| glass::switch(g, inner.right, (r.top + r.bottom) / 2, on.map(|_| at), &t, a.dpi, false));
        };
        let (cl, cr) = col(cw, a.dpi);
        let tops = row_tops(&pg.rows);
        let row_y = |i: usize| p(ROWS_TOP + tops[i]) - scroll;
        let heads: Vec<bool> = pg.rows.iter().map(|r| matches!(r, Row::Header(_))).collect();
        glass::with_canvas(mem, |g| {
            for (from, end) in groups(&heads) {
                let r = RECT { left: cl, top: row_y(from) + if heads[from] { p(HEAD_GAP) } else { 0 }, right: cr, bottom: row_y(end) };
                if r.bottom > view.top && r.top < view.bottom {
                    // a list of hundreds of rows: only its part near the window is a shape
                    glass::card(g, RECT { top: r.top.max(view.top - p(60)), bottom: r.bottom.min(view.bottom + p(60)), ..r }, &t, rd(28));
                }
            }
        });
        let mut playing: Option<winrust_common::live_wallpaper::Live> = None;
        let mut preview: Option<(Option<std::path::PathBuf>, Option<std::time::SystemTime>)> = None;
        let found = a.found.as_ref().and_then(|(section, name)| find::place(&pg.rows, section, name));
        let first_row = (0..pg.rows.len()).find(|&i| row_y(i) + p(row_height(&pg.rows[i])) > view.top).unwrap_or(pg.rows.len());
        for (i, row) in pg.rows.iter().enumerate().skip(first_row) {
            let y = row_y(i);
            if y > view.bottom {
                break;
            }
            let r = RECT { left: cl, top: y, right: cr, bottom: y + p(row_height(row)) };
            let inner = RECT { left: r.left + p(18), right: r.right - p(18), ..r };
            if let Row::Header(s) = row {
                ink.bold(14.5, s, RECT { top: r.top + p(HEAD_GAP + 4), ..inner }, t.fg, DT_LEFT);
                continue;
            }
            let first = i == 0 || heads[i - 1];
            glass::with_canvas(mem, |g| {
                if !first && !matches!(row, Row::Styles(_) | Row::Walls(..) | Row::Swatches(_) | Row::Preview(1..) | Row::Arrange(1..) | Row::BarPreview(_, 1..) | Row::BarPosition(1..) | Row::BarMenuItem(_, true, _) | Row::Detail(_)) {
                    glass::fill_rounded_on(g, RECT { bottom: r.top + 1, ..inner }, t.fg, 0.09, 0);
                }
                if found == Some(i) {
                    // the row a search result opened, until another page opens
                    glass::fill_rounded_on(g, inset(r, p(4)), t.fg, 0.1, rd(20));
                    glass::fill_rounded_on(g, RECT { left: r.left + p(6), top: r.top + p(14), right: r.left + p(9), bottom: r.bottom - p(14) }, t.accent, 1.0, rd(3));
                }
                if hover == Some(i) {
                    let k = fx::FX.with_borrow_mut(|f| f.row_hover(hover));
                    glass::fill_rounded_on(g, inset(r, p(4)), t.fg, 0.07 * k, rd(20));
                }
            });
            let (row, hint) = match row { Row::Hint(inner, h) => (inner.as_ref(), Some(h.as_str())), r => (r, None) };
            match row {
                Row::Header(_) | Row::Hint(..) => {}
                Row::Menu(e) => {
                    menu_row(ink, e, r, inner, &t, &p);
                    switch(i, inner, r, Some(e.on));
                }
                Row::Detail(d) => paint_detail(ink, mem, a, &t, d, r, inner, &p),
                Row::Optional(_, title, on) => {
                    ink.body(14.5, title, RECT { right: inner.right - p(60), ..inner }, t.fg, DT_LEFT);
                    switch(i, inner, r, Some(*on));
                }
                Row::Toggle { label, key, name, on_when, default } => {
                    ink.body(14.5, label, inner, t.fg, DT_LEFT);
                    switch(i, inner, r, value_switch(i, || Some(is_on(sys::dword(HKEY_CURRENT_USER, key, name), *on_when, *default))));
                }
                Row::Switch(label, value, _) => {
                    let v = value_switch(i, value);
                    let lr = if hint.is_some() { RECT { right: inner.right - p(58), ..inner } } else { inner };
                    row_label(ink, label, hint, r, lr, if v.is_some() { t.fg } else { t.dim }, t.dim, &p);
                    switch(i, inner, r, v);
                }
                Row::Info(label, value) => {
                    // the label keeps what it needs (up to half the row), the value gets the rest
                    let lw = text_width(mem, body, label).min((inner.right - inner.left) / 2);
                    ink.body(14.5, label, RECT { right: inner.left + lw, ..inner }, t.fg, DT_LEFT);
                    ink.body(14.5, value, RECT { left: inner.left + lw + p(16), ..inner }, t.dim, DT_RIGHT);
                }
                Row::State(label, value, tone) => {
                    let (color, check) = match tone {
                        Tone::Good => (sidebar::good(&t), true),
                        Tone::Todo => (t.accent, false),
                        Tone::Off => (t.dim, false),
                    };
                    let lw = text_width(mem, body, label).min((inner.right - inner.left) / 2);
                    ink.body(14.5, label, RECT { right: inner.left + lw, ..inner }, t.fg, DT_LEFT);
                    ink.body(14.5, value, RECT { left: inner.left + lw + p(16), right: inner.right - if check { p(22) } else { 0 }, ..inner }, color, DT_RIGHT);
                    if check {
                        ink.icon(13.0, "\u{E73E}", inner, color, DT_RIGHT);
                    }
                }
                Row::Progress(label, pct) => {
                    let pct_s = format!("{pct}%");
                    let pw = text_width(mem, body, &pct_s);
                    let top_r = RECT { top: r.top + p(6), bottom: r.top + p(28), ..inner };
                    ink.body(14.5, label, RECT { right: top_r.right - pw - p(12), ..top_r }, t.fg, DT_LEFT);
                    ink.body(14.5, &pct_s, top_r, t.accent, DT_RIGHT);
                    let bar = RECT { left: inner.left, top: r.bottom - p(14), right: inner.right, bottom: r.bottom - p(8) };
                    let w = (bar.right - bar.left) * i32::from((*pct).min(100)) / 100;
                    glass::with_canvas(mem, |g| {
                        glass::fill_rounded_on(g, bar, t.fg, 0.14, rd(6));
                        glass::fill_rounded_on(g, RECT { right: bar.left + w, ..bar }, t.accent, 1.0, rd(6));
                    });
                }
                Row::Cycle(label, value, op) => {
                    let chev = !matches!(op, Op::Nop | Op::Hidden) && (listed(*op) || !matches!(op, Op::Topology));
                    let vr = RECT { right: inner.right - if chev { p(22) } else { 0 }, ..inner };
                    let open = a.pick.as_ref().is_some_and(|pk| pk.row == i);
                    let value = value_text(i, || if let Op::AppOut(pid) = op { audio::app_out::text(*pid) } else { value() });
                    let list = listed(*op);
                    let fw = if list { (text_width(mem, body, &value) + p(42)).min((inner.right - inner.left) * 3 / 5) } else { 0 };
                    let lr = if hint.is_some() && list { RECT { right: (inner.right - fw - p(10)).max(inner.left), ..inner } } else { inner };
                    row_label(ink, label, hint, r, lr, if matches!(op, Op::Hidden) { t.accent } else { t.fg }, t.dim, &p);
                    if list {
                        let f = RECT { left: inner.right - fw, right: inner.right + p(6), top: r.top + p(10), bottom: r.bottom - p(10) };
                        glass::with_canvas(mem, |g| glass::field(g, f, &t, rd(16), if open { 1.0 } else { 0.0 }));
                    }
                    let vr = RECT { left: inner.right - (inner.right - inner.left) * 3 / 5 + p(12), right: vr.right - if list { p(4) } else { 0 }, ..vr };
                    ink.body(14.5, &value, vr, if open { t.accent } else if list { t.fg } else { t.dim }, DT_RIGHT);
                    if chev {
                        // a list opens (chevron down, up while open); other rows act on a click
                        let g = if !list { "\u{E76C}" } else if open { "\u{E70E}" } else { "\u{E70D}" };
                        ink.icon(13.0, g, inner, if open { t.accent } else { t.dim }, DT_RIGHT);
                    }
                }
                Row::Adapter(ad, open) => {
                    let lit = ad.up && ad.internet != Some(false);
                    let glyph = if ad.wifi { "\u{E701}" } else { "\u{E839}" };
                    ink.icon(16.0, glyph, RECT { right: inner.left + p(22), ..inner }, if lit { t.accent } else { t.dim }, DT_CENTER);
                    let tl = inner.left + p(34);
                    let st = ad.status(); let sw = text_width(mem, small, &st);
                    let right = inner.right - p(22) - sw - p(18);
                    row_label(ink, &ad.name, Some(&ad.summary()), r, RECT { left: tl, right, ..inner }, t.fg, t.dim, &p);
                    let sr = RECT { right: inner.right - p(22), ..inner };
                    ink.body(12.0, &st, sr, t.dim, DT_RIGHT);
                    let dot = p(7);
                    let (dx, cy) = (sr.right - sw - p(8) - dot, (r.top + r.bottom) / 2);
                    let dc = match (ad.up, ad.internet) {
                        (false, _) => t.off,
                        (_, Some(true)) => winrust_common::style::GOOD,
                        (_, Some(false)) => sidebar::warn(&t),
                        _ => t.accent,
                    };
                    shape(mem, RECT { left: dx, top: cy - dot / 2, right: dx + dot, bottom: cy - dot / 2 + dot }, dc, rd(dot));
                    ink.icon(13.0, if *open { "\u{E70D}" } else { "\u{E76C}" }, inner, t.dim, DT_RIGHT);
                }
                Row::Wifi(nw, note) => {
                    let busy = a.connecting.as_ref().is_some_and(|c| c.0 == nw.ssid);
                    // signal: four rising bars, the lit ones in the text colour (accent when connected)
                    let (bw, gap, bh) = (p(3), p(2), p(14));
                    let (bx, by) = (inner.left + p(2), (r.top + r.bottom + bh) / 2);
                    for k in 0..4 {
                        let h = bh * (k + 1) / 4;
                        let lit = (k as u32) < bars(nw.quality);
                        let c = if !lit { t.off } else if nw.connected { t.accent } else { t.fg };
                        let x = bx + k * (bw + gap);
                        shape(mem, RECT { left: x, top: by - h, right: x + bw, bottom: by }, c, rd(2));
                    }
                    let tl = inner.left + p(34);
                    ink.body(14.5, &nw.ssid, RECT { left: tl, top: r.top + p(7), right: inner.right - p(52), bottom: r.top + p(29) }, t.fg, DT_LEFT);
                    let sub = if busy { t!("Подключение…", "Connecting…", ar: "جارٍ الاتصال…", ja: "接続中…", pt: "Conectando…", zh: "正在连接…", es: "Conectando…", de: "Verbindung wird hergestellt …", fr: "Connexion…", tr: "Bağlanıyor…", tw: "正在連線…", uk: "Підключення…", it: "Connessione…").into() } else { note.clone() };
                    ink.body(12.0, &sub, RECT { left: tl, top: r.top + p(27), right: inner.right - p(52), bottom: r.bottom - p(7) }, if busy || nw.connected { t.accent } else { t.dim }, DT_LEFT);
                    if nw.connected {
                        ink.icon(13.0, "\u{E73E}", inner, t.accent, DT_RIGHT);
                    } else if nw.sec.is_none_or(|s| s.needs_key()) && nw.profile.is_none() {
                        ink.icon(13.0, "\u{E72E}", inner, t.dim, DT_RIGHT);
                    }
                }
                Row::Item(label, value, cmd) => paint_item(mem, ink, a, &t, r, inner, hint, label, value, cmd, &p),
                Row::Preview(k) => {
                    let top = r.top - p(ROW_H * *k as i32);
                    let (h, mid) = (p(ROW_H * 4 - 20), (r.left + r.right) / 2);
                    let w = (h * GetSystemMetrics(SM_CXSCREEN) / GetSystemMetrics(SM_CYSCREEN).max(1)).min(r.right - r.left - p(32));
                    let sv = SaveDC(mem);
                    IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                    let (path, mtime) = preview.get_or_insert_with(|| {
                        backdrop::shown(playing.get_or_insert_with(winrust_common::live_wallpaper::Live::load))
                    });
                    preview_picture(mem, RECT { left: mid - w / 2, top: top + p(10), right: mid - w / 2 + w, bottom: top + p(10) + h }, rd(12), (path.as_deref(), *mtime));
                    RestoreDC(mem, sv);
                }
                Row::PowerOrder => topbar_opts::position_ui::paint_power_order(mem, ink, r, &t, a.dpi),
                Row::BarMenuItem(ci, sep, first) => topbar_opts::barmenu_ui::paint_row(mem, ink, r, *ci, *sep, *first, &t, a.dpi),
                Row::BarPreview(_, k) | Row::BarPosition(k) => {
                    let (top, sv, whole) = (r.top - p(ROW_H * *k as i32), SaveDC(mem), ink.clip);
                    IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                    ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
                    let pr = RECT { left: r.left, top, right: r.right, bottom: top + p(ROW_H * 2) };
                    if let Row::BarPreview(kind, _) = row { topbar_opts::preview::paint(mem, ink, pr, *kind, &t, a.dpi); } else { topbar_opts::position_ui::paint_position(mem, ink, pr, &t, a.dpi); }
                    (ink.clip, _) = (whole, RestoreDC(mem, sv));
                }
                Row::Walls(line, half) => walls_row(mem, a, &t, ink, r, line, *half, &mut playing),
                Row::Styles(k) | Row::Swatches(k) => {
                    // drawn whole in each of its two rows, clipped to it
                    let top = r.top - p(ROW_H * (*k % 2) as i32);
                    let sv = SaveDC(mem);
                    IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                    let whole = ink.clip;
                    ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
                    if matches!(row, Row::Swatches(_)) {
                        look::swatches(mem, ink, RECT { top, ..r }, &t, a.dpi);
                    } else {
                        let w = (r.right - r.left) / look::GALLERY_COLS as i32;
                        for c in 0..look::GALLERY_COLS {
                            let x = r.left + w * c as i32;
                            look::card(mem, ink, RECT { left: x, top, right: x + w, bottom: top + p(ROW_H * 2) }, *k as usize / 2 * look::GALLERY_COLS + c, &t, a.dpi);
                        }
                    }
                    ink.clip = whole;
                    RestoreDC(mem, sv);
                }
                Row::Arrange(k) => {
                    // the whole picture is drawn in every slot, clipped to it: scrolling shows the right part of it
                    let top = r.top - p(ROW_H * *k as i32);
                    let bx = RECT { left: r.left + p(16), top: top + p(10), right: r.right - p(16), bottom: top + p(ROW_H * 4) - p(10) };
                    let sv = SaveDC(mem);
                    IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                    let whole = ink.clip;
                    ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
                    let map = arr_map(&a.layout, bx);
                    let sel = display::selected_index();
                    for (j, m) in a.layout.iter().enumerate() {
                        let (x, y) = match &a.arr {
                            Some(d) if d.idx == j => d.cur,
                            _ => (m.x, m.y),
                        };
                        let (x0, y0) = map.dev(x, y);
                        let (x1, y1) = map.dev(x + m.w, y + m.h);
                        let mr = RECT { left: x0, top: y0, right: x1, bottom: y1 };
                        let dragging = a.arr.as_ref().is_some_and(|d| d.idx == j);
                        shape(mem, mr, if j == sel { t.accent } else { t.off }, rd(6));
                        shape(mem, inset(mr, p(2)), if j == sel { mix(t.accent, t.bg, if dragging { 0.0 } else { 0.25 }) } else { mix(t.card, t.fg, 0.1) }, rd(5));
                        ink.bold(25.0, &(j + 1).to_string(), mr, if j == sel { rgb(255, 255, 255) } else { t.fg }, DT_CENTER);
                        if m.primary {
                            shape(mem, RECT { left: x0 + (x1 - x0) / 2 - p(14), top: y1 - p(10), right: x0 + (x1 - x0) / 2 + p(14), bottom: y1 - p(6) }, if j == sel { rgb(255, 255, 255) } else { t.dim }, rd(4));
                        }
                    }
                    ink.clip = whole;
                    RestoreDC(mem, sv);
                }
                Row::Slider(label, dial, icon) => {
                    let (l, rt) = track(cw, a.dpi);
                    let mut lab = RECT { right: l - p(64), ..inner };
                    if icon.is_some() {
                        // an app's icon on the left, like the Apps and Windows' own volume lists
                        let sz = p(24);
                        DrawIconEx(mem, lab.left, (r.top + r.bottom - sz) / 2, program_icon(icon, sz), sz, sz, 0, null_mut(), DI_NORMAL);
                        lab.left += sz + p(12);
                    }
                    ink.body(14.5, label, lab, t.fg, DT_LEFT);
                    let v = match value(i, || Value::Level(dial.level())) {
                        Value::Level(v) => v,
                        _ => None,
                    };
                    let colors = if matches!(dial, Dial::Bright) { glass::blue(&t) } else { glass::sound(&t) };
                    glass::with_canvas(mem, |g| glass::slider(g, l, rt, (r.top + r.bottom) / 2, v, colors, &t, a.dpi));
                    ink.body(14.5, &percent_text(v), RECT { left: l - p(64), right: l - p(16), ..inner }, t.dim, DT_RIGHT);
                }
            }
        }
    }
}
