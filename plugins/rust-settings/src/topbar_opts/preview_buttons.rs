//! Miniature Buttons & widgets live preview with real Segoe Fluent/MDL2 icons and dividers.

use super::read_opt;
use crate::*;
use winrust_common::style as st;

pub(super) unsafe fn paint_buttons(dc: HDC, ink: &mut Ink, b: RECT, t: &Theme, p: &dyn Fn(i32) -> i32, rd: &dyn Fn(i32) -> i32) {
    let (sl, al, sf) = (st::start_left(), st::align_left(), read_opt("topbar-start-first.txt") != 0);
    let (ss, stv, rb) = (read_opt("topbar-no-search.txt") == 0, read_opt("topbar-no-taskview.txt") == 0, read_opt("topbar-recycle-bin.txt") != 0);
    let wide = ss && read_opt("topbar-search-pill.txt") != 0;
    let (cpu, mem, gpu, net) = (read_opt("topbar-widget-cpu.txt"), read_opt("topbar-widget-memory.txt") != 0, read_opt("topbar-widget-gpu.txt") != 0, read_opt("topbar-widget-network.txt") != 0);
    let (compact, show_net, show_vol) = (read_opt("topbar-compact-stats.txt") != 0, read_opt("topbar-no-network.txt") == 0, read_opt("topbar-no-sound.txt") == 0);
    let order = super::position_ui::POWER_ORDERS[read_opt("topbar-power-order.txt").min(5) as usize];
    let p_glyphs = ["\u{E777}", "\u{E823}", "\u{E7E8}"];
    let bar = RECT { left: b.left + p(20), top: b.bottom - p(48), right: b.right - p(20), bottom: b.bottom - p(12) };
    let cy = (bar.top + bar.bottom) / 2;
    let mut seq: Vec<(&str, i32, u32)> = Vec::new();
    let add_start = |v: &mut Vec<_>| if !sl { v.push(("ST", p(22), rgb(10, 132, 255))); };
    if sf { add_start(&mut seq); }
    if ss { seq.push((if wide { "SW" } else { "SC" }, p(if wide { 66 } else { 22 }), t.fg)); }
    if stv { seq.push(("TV", p(22), rgb(88, 86, 214))); }
    if rb { seq.push(("RB", p(22), mix(t.fg, t.card, 0.25))); }
    if !sf { add_start(&mut seq); }
    seq.push(("A1", p(22), rgb(48, 209, 88)));
    seq.push(("A2", p(22), rgb(255, 159, 10)));
    let gap = p(5);
    let gw = seq.iter().map(|x| x.1).sum::<i32>() + gap * (seq.len().saturating_sub(1) as i32);
    let left_gx = bar.left + p(if sl { 36 } else { 10 });
    let ctr_gx = (bar.left + bar.right - gw) / 2;
    let al_t = fx::FX.with_borrow_mut(|f| f.preview(6, al as u8 as f32, 15.0));
    let mut gx = ctr_gx + ((left_gx - ctr_gx) as f32 * al_t).round() as i32;
    let rx_end = bar.right - p(8);
    let show_hib = read_opt("topbar-no-bar-hibernate.txt") == 0;
    let vis_pwr: Vec<u8> = order.into_iter().filter(|&id| show_hib || id != 1).collect();
    let pwr_n = vis_pwr.len() as i32;
    let pwr: Vec<(RECT, &str, u32)> = vis_pwr.iter().map(|&id| {
        let target = vis_pwr.iter().position(|&x| x == id).unwrap_or(0) as f32;
        let cur = fx::FX.with_borrow_mut(|f| f.preview(11 + id as usize, target, 18.0)).clamp(0.0, (pwr_n - 1).max(0) as f32);
        let right = rx_end - (((pwr_n - 1) as f32 - cur) * p(20) as f32).round() as i32;
        (RECT { left: right - p(18), top: cy - p(9), right, bottom: cy + p(9) }, p_glyphs[id as usize], if id == 2 { winrust_common::style::BAD } else { t.fg })
    }).collect();
    let mut rx = rx_end - p(20 * pwr_n);
    let sep1 = rx - p(2);
    rx -= p(7);
    let mut sys_icons: Vec<(RECT, &str)> = Vec::new();
    if show_vol { sys_icons.push((RECT { left: rx - p(16), top: cy - p(9), right: rx, bottom: cy + p(9) }, "\u{E767}")); rx -= p(18); }
    if show_net { sys_icons.push((RECT { left: rx - p(16), top: cy - p(9), right: rx, bottom: cy + p(9) }, "\u{E839}")); rx -= p(18); }
    let sep2 = (!sys_icons.is_empty() && (net || gpu || mem || cpu != 0)).then_some(rx - p(2));
    if sep2.is_some() { rx -= p(6); }
    let mut wids: Vec<(RECT, u8)> = Vec::new();
    if net { wids.push((RECT { left: rx - p(34), top: cy - p(10), right: rx, bottom: cy + p(10) }, 0)); rx -= p(38); }
    if gpu { wids.push((RECT { left: rx - p(30), top: cy - p(10), right: rx, bottom: cy + p(10) }, 1)); rx -= p(34); }
    if compact && (cpu != 0 || mem) {
        wids.push((RECT { left: rx - p(36), top: cy - p(13), right: rx, bottom: cy + p(13) }, 5));
    } else {
        if mem { wids.push((RECT { left: rx - p(32), top: cy - p(10), right: rx, bottom: cy + p(10) }, 2)); rx -= p(36); }
        if cpu != 0 { wids.push((RECT { left: rx - p(34), top: cy - p(10), right: rx, bottom: cy + p(10) }, if cpu == 2 { 4 } else { 3 })); }
    }
    let mut drawn: Vec<(RECT, &str, u32)> = Vec::new();
    unsafe {
        glass::with_canvas(dc, |g| {
            glass::fill_rounded_on(g, bar, t.card, 0.94, rd(12));
            if sl {
                let sr = RECT { left: bar.left + p(8), top: cy - p(11), right: bar.left + p(30), bottom: cy + p(11) };
                glass::fill_rounded_on(g, sr, rgb(10, 132, 255), 0.92, rd(6));
                drawn.push((sr, "ST", rgb(255, 255, 255)));
            }
            for &(tag, w, col) in &seq {
                let hr = p(if tag == "SW" { 20 } else { 22 });
                let rr = RECT { left: gx, top: cy - hr / 2, right: gx + w, bottom: cy + hr / 2 };
                let alpha = if tag == "SW" || tag == "SC" { 0.14 } else if tag == "RB" { 0.16 } else { 0.88 };
                glass::fill_rounded_on(g, rr, col, alpha, rd(if tag == "SW" { 18 } else { 6 }));
                if tag == "A1" { glass::fill_rounded_on(g, RECT { left: gx + p(6), top: rr.bottom + p(1), right: gx + w - p(6), bottom: rr.bottom + p(3) }, t.accent, 1.0, rd(2)); }
                drawn.push((rr, tag, if matches!(tag, "SW" | "SC" | "RB") { t.fg } else { rgb(255, 255, 255) }));
                gx += w + gap;
            }
            glass::fill_rounded_on(g, RECT { left: sep1, top: cy - p(8), right: sep1 + 1, bottom: cy + p(8) }, t.fg, 0.16, 0);
            if let Some(s2) = sep2 { glass::fill_rounded_on(g, RECT { left: s2, top: cy - p(8), right: s2 + 1, bottom: cy + p(8) }, t.fg, 0.16, 0); }
            for &(cr, _, _) in &pwr { glass::fill_rounded_on(g, cr, t.fg, 0.1, rd(6)); }
            for &(wr, kind) in &wids {
                glass::fill_rounded_on(g, wr, t.accent, 0.18, rd(8));
                if kind == 4 {
                    for (k, h) in [4, 7, 5, 9].into_iter().enumerate() {
                        let x = wr.left + p(7 + k as i32 * 5);
                        glass::fill_rounded_on(g, RECT { left: x, top: wr.bottom - p(4 + h), right: x + p(3), bottom: wr.bottom - p(4) }, t.accent, 0.95, rd(2));
                    }
                }
            }
        });
        for (rr, tag, col) in drawn {
            match tag {
                "ST" => ink.icon(11.0, "\u{E8A9}", rr, col, DT_CENTER),
                "SC" => ink.icon(11.0, "\u{E721}", rr, col, DT_CENTER),
                "SW" => { ink.icon(10.5, "\u{E721}", RECT { left: rr.left + p(5), right: rr.left + p(21), ..rr }, col, DT_CENTER); ink.body(9.5, t!("Поиск", "Search", ar: "البحث", zh: "搜索", tw: "搜尋", es: "Buscar", ja: "検索", pt: "Busca", uk: "Пошук", fr: "Rechercher", de: "Suchen", tr: "Ara", pl: "Szukaj"), RECT { left: rr.left + p(21), right: rr.right - p(4), ..rr }, t.dim, DT_LEFT); }
                "TV" => ink.icon(11.0, "\u{E7C4}", rr, col, DT_CENTER),
                "RB" => ink.icon(11.0, "\u{E74D}", rr, col, DT_CENTER),
                _ => ink.icon(10.5, "\u{E737}", rr, col, DT_CENTER),
            }
        }
        for (sr, g) in sys_icons { ink.icon(10.5, g, sr, t.fg, DT_CENTER); }
        for (cr, g, col) in pwr { ink.icon(10.0, g, cr, col, DT_CENTER); }
        for (wr, kind) in wids {
            match kind {
                0 => ink.body(9.5, "Net", wr, t.fg, DT_CENTER),
                1 => ink.body(9.5, "GPU", wr, t.fg, DT_CENTER),
                2 => ink.body(9.5, "RAM", wr, t.fg, DT_CENTER),
                3 => ink.body(9.5, "CPU%", wr, t.fg, DT_CENTER),
                5 => { ink.body(8.5, "CPU", RECT { top: wr.top + p(1), bottom: cy + p(1), ..wr }, t.fg, DT_CENTER); ink.body(8.5, "RAM", RECT { top: cy - p(1), bottom: wr.bottom - p(1), ..wr }, t.dim, DT_CENTER); }
                _ => {}
            }
        }
    }
}
