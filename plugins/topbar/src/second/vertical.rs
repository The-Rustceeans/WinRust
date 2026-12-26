//! Vertical secondary bar painting, tray geometry, and 4-edge popup positioning.

use super::*;
use super::HOT;
use super::layout::*;

/// Vertical space reserved at the bottom of a Left/Right secondary bar for the stacked clock (including 6 px bottom inset).
pub(super) fn clock_h() -> i32 {
    crate::paint::vert_clock_h() + sc(6)
}

/// Tray icon `slot` of `side`, `size` px square, on a vertical bar whose client area is `client`.
pub(super) fn tray_icon_bounds(client: RECT, side: &Side, slot: usize, size: i32) -> RECT {
    let left = client.right / 2 - size / 2;
    let top = side.tray_x(client.bottom, slot + 1) + (side.cell - size) / 2;
    RECT { left, top, right: left + size, bottom: top + size }
}

/// Screen y of the Start button's top edge on a vertical secondary bar, when Start is shown on it.
pub(crate) unsafe fn start_y(hwnd: HWND) -> Option<i32> {
    let (mut cr, mut wr): (RECT, RECT) = (zeroed(), zeroed());
    if GetClientRect(hwnd, &mut cr) == 0 || GetWindowRect(hwnd, &mut wr) == 0 {
        return None;
    }
    let list = shown(hwnd);
    let slot = list.iter().position(|&i| i == 0)?;
    let (sy, _) = *slots(cr.bottom, &list, right(hwnd).0.width()).get(slot)?;
    Some(wr.top + sy)
}

/// Vertical room in px available for a flyout next to a secondary bar (`pad` total top+bottom air).
pub(crate) fn panel_room(monitor: [i32; 4], bar: [i32; 4], pad: i32, edge: workarea::Edge) -> i32 {
    match edge {
        workarea::Edge::Top => monitor[3] - bar[3] - pad,
        workarea::Edge::Bottom => bar[1] - monitor[1] - pad,
        workarea::Edge::Left | workarea::Edge::Right => monitor[3] - monitor[1] - pad,
    }.max(1)
}

/// Screen `(x, y)` of a flyout panel (`w` x `h`) anchored to a secondary monitor's bar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn panel_pos(
    is_start: bool,
    monitor: Option<[i32; 4]>,
    bar: [i32; 4],
    w: i32,
    h: i32,
    start_left: bool,
    start_y: Option<i32>,
    margin: i32,
    edge: workarea::Edge,
) -> (i32, i32) {
    match edge {
        workarea::Edge::Top | workarea::Edge::Bottom => {
            let raw_x = if is_start && start_left { bar[0] } else if is_start { (bar[0] + bar[2] - w) / 2 } else { bar[2] - w - margin };
            let x = match monitor {
                Some(m) => raw_x.min(m[2] - w - margin).max(m[0] + margin),
                None => raw_x,
            };
            let raw_y = if edge == workarea::Edge::Top { bar[3] + margin } else { bar[1] - margin - h };
            let y = match monitor {
                Some(m) => raw_y.max(m[1] + margin),
                None => raw_y,
            };
            (x, y)
        }
        workarea::Edge::Left | workarea::Edge::Right => {
            let raw_x = if edge == workarea::Edge::Left { bar[2] + margin } else { bar[0] - margin - w };
            let x = match monitor {
                Some(m) => raw_x.min(m[2] - w - margin).max(m[0] + margin),
                None => raw_x,
            };
            let raw_y = if is_start {
                start_y.unwrap_or_else(|| if start_left { bar[1] + margin } else { (bar[1] + bar[3] - h) / 2 })
            } else {
                bar[3] - margin - h
            };
            let y = match monitor {
                Some(m) => raw_y.min(m[3] - h - margin).max(m[1] + margin),
                None => raw_y,
            };
            (x, y)
        }
    }
}

/// Screen `(x, y)` of a context menu or tray overflow (`w` x `h`) anchored at `anchor` (screen x for horizontal bars,
/// screen y for vertical bars) next to a secondary monitor's bar.
pub(crate) fn menu_pos(
    anchor: i32,
    monitor: Option<[i32; 4]>,
    bar: [i32; 4],
    w: i32,
    h: i32,
    margin: i32,
    edge: workarea::Edge,
) -> (i32, i32) {
    let m = monitor.unwrap_or(bar);
    match edge {
        workarea::Edge::Top | workarea::Edge::Bottom => {
            let x = (anchor - w / 2).min(m[2] - w - margin).max(m[0] + margin);
            let raw_y = if edge == workarea::Edge::Top { bar[3] + margin } else { bar[1] - margin - h };
            (x, raw_y.max(m[1] + margin))
        }
        workarea::Edge::Left | workarea::Edge::Right => {
            let raw_x = if edge == workarea::Edge::Left { bar[2] + margin } else { bar[0] - margin - w };
            let x = match monitor {
                Some(mon) => raw_x.min(mon[2] - w - margin).max(mon[0] + margin),
                None => raw_x,
            };
            let y = (anchor - h / 2).min(m[3] - h - margin).max(m[1] + margin);
            (x, y)
        }
    }
}

/// Screen `(x, y)` of a hover preview (`w` x `h`) anchored at `anchor` (screen x for horizontal bars, screen y for
/// vertical bars) next to a secondary monitor's bar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn preview_pos(
    monitor: [i32; 4],
    bar: [i32; 4],
    w: i32,
    h: i32,
    anchor: i32,
    gap: i32,
    margin: i32,
    edge: workarea::Edge,
) -> (i32, i32) {
    match edge {
        workarea::Edge::Top | workarea::Edge::Bottom => {
            let x = (anchor - w / 2).min(monitor[2] - w - margin).max(monitor[0] + margin);
            let y = if edge == workarea::Edge::Top { bar[3] + gap } else { bar[1] - h - gap };
            (x, y)
        }
        workarea::Edge::Left | workarea::Edge::Right => {
            let raw_x = if edge == workarea::Edge::Left { bar[2] + gap } else { bar[0] - w - gap };
            let x = raw_x.min(monitor[2] - w - margin).max(monitor[0] + margin);
            let y = (anchor - h / 2).min(monitor[3] - h - margin).max(monitor[1] + margin);
            (x, y)
        }
    }
}

/// Paints a Left/Right secondary bar: stacked buttons, tray chevron/icons, and 2-line (or 3-line with week) clock.
pub(super) unsafe fn paint_vert(hwnd: HWND, dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let [f_txt, f_small, f_glyph, f_bold] = fonts;
    let (lft, rgt) = (sc(6), cr.right - sc(6));
    let cx = (lft + rgt) / 2;
    let left = i18n::style::side() == i18n::style::Side::Left;
    let titles = side_titles();
    let hot = if HOT.get().0 == hwnd { HOT.get().1 } else { NONE };
    let fg = GetForegroundWindow();
    let list = shown(hwnd);
    let (side, kept) = right(hwnd);
    let slots = slots(cr.bottom, &list, side.width());
    let rad = bar_btn_rad();

    BTNS.with_borrow(|btns| {
        for (slot, &i) in list.iter().enumerate() {
            let Some(b) = btns.get(i) else { continue };
            let (y, bh) = slots[slot];
            let r = RECT { left: lft, top: y, right: rgt, bottom: y + bh };
            let mid = y + bh / 2;
            let away = crate::opt(crate::Opt::OwnMonitor) != 0 && b.mon == 0;
            let act = !away && b.wins.contains(&fg);
            let att = !act && flash_phase() && flashing_in(&b.wins);
            if att {
                fill(dc, r, mix(pal().bg, pal().accent, 0.4), rad);
            } else if act {
                fill(dc, r, mix(pal().active, pal().accent, 0.12), rad);
            } else if hot == i as i32 {
                fill(dc, r, pal().hover, rad);
            } else if titles && !away && !b.wins.is_empty() {
                fill(dc, r, mix(pal().bg, pal().text, 0.05), rad);
            }
            if i == 0 {
                crate::paint::start_logo(dc, r, 0.0, 0.0);
                continue;
            }
            let ic = match b.pin {
                Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
                None => b.icon,
            };
            let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic };
            let ic = crisp_icon(b, ic);
            if titles {
                let full = fit::side_icon(bh, icon_px().min(labeled_icon_cap()), sc(2));
                let (pl, gl) = bar_label_pad();
                task_icon(dc, ic, lft + pl, mid - full / 2, full, att, &b.wins);
                if !away && !b.wins.is_empty() {
                    let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                    let tc = if act || att { pal().text } else if min { mix(pal().dim, pal().text, 0.3) } else { mix(pal().text, pal().dim, 0.15) };
                    SelectObject(dc, f_txt);
                    text(dc, &b.title, RECT { left: lft + pl + full + gl, right: rgt - pl, ..r }, tc, DT_LEFT);
                }
            } else {
                let isz = bar_compact_icon().min(bh - sc(6)).min(rgt - lft - sc(4)).max(sc(12));
                task_icon(dc, ic, cx - isz / 2, mid - isz / 2, isz, att, &b.wins);
            }
            if !away && !b.wins.is_empty() {
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let pl = if act { sc(18) } else { sc(6) };
                let col = if act || att { pal().accent } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                let px = if left { sc(1) } else { cr.right - sc(4) };
                app_mark(dc, RECT { left: px, top: mid - pl / 2, right: px + sc(3), bottom: mid + pl / 2 }, bh, &b.wins, col, act || att, true);
            }
        }
    });
    if let Some((top, len)) = search::span(&list, &slots) {
        search::paint(dc, RECT { left: lft, top, right: rgt, bottom: top + len }, hot == SEARCH, f_glyph);
    }

    if side.width() > 0 {
        let sep_y = cr.bottom - side.width() - sc(3);
        fill(dc, RECT { left: cx - sc(9), top: sep_y, right: cx + sc(9), bottom: sep_y + 1 }, pal().line, 0);
    }

    if side.tray {
        let cell = |k: usize| {
            let top = side.tray_x(cr.bottom, k);
            RECT { left: lft, top, right: rgt, bottom: top + side.cell }
        };
        let c0 = cell(0);
        if hot == CHEV {
            fill(dc, c0, tray::hover::color(), sc(8));
        }
        chevron(dc, cx, (c0.top + c0.bottom) / 2, icon_sc(5), if left { 90.0 } else { 270.0 }, pal().dim);
        let size = sc(crate::tray::tray_px());
        TAPPS.with_borrow(|t| {
            for (k, &i) in kept.iter().enumerate() {
                let Some(app) = t.get(i) else { continue };
                if hot == TAPP + k as i32 {
                    fill(dc, cell(k + 1), tray::hover::color(), sc(8));
                }
                let bounds = tray_icon_bounds(cr, &side, k, size);
                icon_contrast::draw_tray(dc, bounds.left, bounds.top, app.icon, size);
                tray_attention(dc, i, bounds.left, bounds.top, size);
            }
        });
    }

    if side.clock {
        let cb = crate::paint::side_clock_rect(cr.right, cr.bottom - side.clock_w, cr.bottom - sc(6), titles, sc(crate::paint::NARROW_PAD_X), sc(6));
        if hot == CLOCK {
            fill(dc, cb, tray::hover::color(), sc(8));
        }
        crate::paint::paint_vert_clock(dc, cb, f_bold, f_small);
    }
}
