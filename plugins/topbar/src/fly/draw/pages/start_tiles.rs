#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

pub(in crate::fly::draw) unsafe fn cached_icon(wpath: &[u16], px: i32) -> HICON {
    let load_px = px.max(sc(48));
    ICONS.with_borrow_mut(|m| {
        if let Some(&ic) = m.get(wpath) {
            if ic.is_null() && ICON_RETRY.with_borrow_mut(|r| r.insert(wpath.to_vec())) {
                enqueue_icon(wpath.to_vec(), load_px);
            }
            ic
        } else {
            m.insert(wpath.to_vec(), null_mut());
            enqueue_icon(wpath.to_vec(), load_px);
            null_mut()
        }
    })
}

pub(super) fn lerp_rect(a: RECT, b: RECT, t: f32) -> RECT {
    let lerp = |u: i32, v: i32| u + ((v - u) as f32 * t).round() as i32;
    RECT { left: lerp(a.left, b.left), top: lerp(a.top, b.top), right: lerp(a.right, b.right), bottom: lerp(a.bottom, b.bottom) }
}

pub(super) fn tile_inset(rc: RECT) -> RECT {
    RECT { left: rc.left + sc(4), top: rc.top + sc(3), right: rc.right - sc(4), bottom: rc.bottom - sc(3) }
}

pub(super) fn subtle_hover() -> u32 {
    if style().light() { mix(pal().bg, pal().dim, 0.09) } else { mix(pal().bg, pal().text, 0.06) }
}

pub(super) fn accent_argb(alpha: u32) -> u32 {
    let ac = pal().accent;
    let rgb = (ac & 255) << 16 | (ac & 0xFF00) | (ac >> 16 & 255);
    (alpha << 24) | rgb
}

pub(super) unsafe fn draw_stack_on_outline(dc: HDC, target_rc: RECT) {
    fill_outline_alpha(dc, inset(target_rc, sc(4)), accent_argb(0x26), accent_argb(0xCC), sc(2).max(1) as f32, sc(8));
}

/// Draws a centered, up-to-2-line wrapped label inside a Pinned/All-grid tile with ellipsis trimming.
pub(super) unsafe fn draw_tile_label(dc: HDC, label: &str, rc: RECT) {
    winrust_common::dwrite::draw_text(dc, label, rc, pal().text, DT_CENTER | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
}

/// Draws an All-apps or search row label, reserving right-hand space for `kind` only when `kind` is non-empty.
pub(super) unsafe fn draw_list_row_text(dc: HDC, rc: RECT, text_left: i32, name: &str, kind: &str, f_txt: HFONT, f_small: HFONT) {
    let right_pad = sc(12);
    let badge_w = if kind.is_empty() {
        0
    } else {
        SelectObject(dc, f_small);
        winrust_common::dwrite::measure_text(dc, kind, 0, DT_SINGLELINE | DT_NOPREFIX).0
    };
    let (name_right, badge_left) = row_text_bounds(rc.right, text_left, badge_w, right_pad, sc(8), sc(60));
    SelectObject(dc, f_txt);
    text(dc, name, RECT { left: text_left, top: rc.top, right: name_right, bottom: rc.bottom }, pal().text, DT_LEFT);
    if let Some(bl) = badge_left {
        SelectObject(dc, f_small);
        text(dc, kind, RECT { left: bl, top: rc.top, right: rc.right - right_pad, bottom: rc.bottom }, pal().dim, DT_RIGHT);
        SelectObject(dc, f_txt);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_store_banner(dc: HDC, w: i32, card: u32, hot: bool, f_glyph: HFONT, f_txt: HFONT, f_small: HFONT) {
    let sr = r(20, start_top(), w - 20, start_top() + 52);
    if RectVisible(dc, &sr) == 0 {
        return;
    }
    let tint = mix(card, pal().accent, 0.16);
    glow(dc, sr.top * 4096 + sr.left + 1_000_000, hot, sr, tint, mix(tint, pal().accent, 0.12), sc(12));
    fill(dc, RECT { left: sr.left, top: sr.top + sc(12), right: sr.left + sc(3), bottom: sr.bottom - sc(12) }, pal().accent, sc(3));
    SelectObject(dc, f_glyph);
    text(dc, "\u{E719}", RECT { left: sr.left + sc(14), right: sr.left + sc(46), ..sr }, pal().accent, DT_CENTER);
    SelectObject(dc, f_txt);
    text(dc, t!("Магазин модов", "Mod store", ja: "MOD ストア", pt: "Loja de mods", zh: "模组商店", es: "Tienda de mods", de: "Mod-Store", fr: "Boutique de mods", tr: "Mod mağazası", tw: "模組商店", uk: "Магазин модів", it: "Store delle mod"), RECT { left: sr.left + sc(56), top: sr.top + sc(6), right: sr.right - sc(40), bottom: sr.top + sc(28) }, pal().text, DT_LEFT);
    SelectObject(dc, f_small);
    text(dc, t!("Фишки от сообщества, проверенные модератором", "Features from the community, checked by a moderator", ja: "コミュニティ製の機能、モデレーター確認済み", pt: "Recursos da comunidade, verificados por um moderador", zh: "社区制作的功能，经审核员审核", es: "Funciones de la comunidad, revisadas por un moderador", de: "Funktionen aus der Community, von einem Moderator geprüft", fr: "Fonctionnalités proposées par la communauté et vérifiées par un modérateur", tr: "Topluluk özellikleri, moderatör kontrolünden geçmiş", tw: "社群製作的功能，經審核員審查", uk: "Фішки від спільноти, перевірені модератором", it: "Funzionalità della community, verificate da un moderatore"), RECT { left: sr.left + sc(56), top: sr.top + sc(27), right: sr.right - sc(40), bottom: sr.bottom - sc(6) }, pal().dim, DT_LEFT);
    SelectObject(dc, f_txt);
    text(dc, "›", RECT { left: sr.right - sc(36), right: sr.right - sc(12), ..sr }, pal().dim, DT_CENTER);
}

pub(super) unsafe fn draw_pin_tile(dc: HDC, rc: RECT, item: &crate::start_pins::StartItem, apps: &[AppEntry], card: u32, f_small: HFONT, f_txt: HFONT, px: i32) {
    match item {
        crate::start_pins::StartItem::App(path) => {
            let wpath = wide(path);
            let ic = cached_icon(&wpath, px);
            let icon_top = rc.top + sc(10);
            if !ic.is_null() {
                crate::mac::draw_icon(dc, ic, ((rc.left + rc.right - px) / 2) as f32, icon_top as f32, px as f32, 0.0);
            }
            SelectObject(dc, f_small);
            draw_tile_label(dc, &app_name_for_path(apps, path), RECT { left: rc.left + sc(4), top: icon_top + px + sc(4), right: rc.right - sc(4), bottom: rc.bottom - sc(4) });
            SelectObject(dc, f_txt);
        }
        crate::start_pins::StartItem::Group { name, apps: members } => {
            let box_sz = (px + sc(8)).clamp(sc(36), sc(46));
            let bx = (rc.left + rc.right - box_sz) / 2;
            let by = rc.top + sc(6);
            let box_rc = RECT { left: bx, top: by, right: bx + box_sz, bottom: by + box_sz };
            surface(dc, box_rc, mix(card, pal().text, 0.04), sc(10));
            let pad = sc(4);
            let gap = sc(2).max(1);
            let mini = ((box_sz - pad * 2 - gap) / 2).max(sc(10));
            for (m, mpath) in members.iter().take(4).enumerate() {
                let wpath = wide(mpath);
                let ic = cached_icon(&wpath, px);
                if !ic.is_null() {
                    let (mc, mr) = ((m % 2) as i32, (m / 2) as i32);
                    let mx = box_rc.left + pad + mc * (mini + gap);
                    let my = box_rc.top + pad + mr * (mini + gap);
                    crate::mac::draw_icon(dc, ic, mx as f32, my as f32, mini as f32, 0.0);
                }
            }
            SelectObject(dc, f_small);
            draw_tile_label(dc, name, RECT { left: rc.left + sc(4), top: box_rc.bottom + sc(3), right: rc.right - sc(4), bottom: rc.bottom - sc(4) });
            SelectObject(dc, f_txt);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_drag_ghost(dc: HDC, d: PinDrag, pin_items: &[crate::start_pins::StartItem], apps: &[AppEntry], card: u32, f_small: HFONT, f_txt: HFONT, px: i32) {
    let dragged_item = match d.src {
        PinDragSrc::Top(idx) => pin_items.get(idx).cloned(),
        PinDragSrc::Member { group, member } => pin_items.get(group).and_then(|it| match it {
            crate::start_pins::StartItem::Group { apps, .. } => apps.get(member).map(|p| crate::start_pins::StartItem::App(p.clone())),
            _ => None,
        }),
    };
    let Some(item) = dragged_item else { return };
    // Read live cursor position at paint time so the held icon tracks the pointer without queue lag.
    let mut cur = POINT { x: d.cur.0, y: d.cur.1 };
    if GetCursorPos(&mut cur) == 0 || ScreenToClient(FH.get(), &mut cur) == 0 {
        cur = POINT { x: d.cur.0, y: d.cur.1 };
    }
    let (gw, gh) = (sc(86), sc(PIN_H));
    let ghost = RECT { left: cur.x - gw / 2, top: cur.y - gh / 2, right: cur.x + gw / 2, bottom: cur.y + gh / 2 };
    winrust_common::dwrite::flush_text_frame();
    fill_alpha(dc, RECT { left: ghost.left - sc(2), top: ghost.top + sc(4), right: ghost.right + sc(2), bottom: ghost.bottom + sc(8) }, 0x5500_0000, sc(12));
    surface(dc, ghost, mix(card, pal().accent, 0.14), sc(10));
    draw_pin_tile(dc, ghost, &item, apps, card, f_small, f_txt, px);
}

pub(super) unsafe fn draw_start_footer(dc: HDC, w: i32, h: i32, f_glyph: HFONT, f_small: HFONT, over: Option<Act>) {
    let n = power_order().len() as i32;
    for (rc, a) in power_rects(w, h) {
        let key = rc.top * 4096 + rc.left + 1_000_000;
        match a {
            Act::Power(p) => {
                glow(dc, key, over == Some(a), rc, pal().bg, pal().hover, sc(8));
                SelectObject(dc, f_glyph);
                text(dc, power_face(p).0, rc, pal().text, DT_CENTER);
            }
            // the question after a power button: the red button does it (red even at rest), the other leaves it
            Act::PowerGo(p) => {
                let rest = mix(pal().bg, BAD, 0.45);
                fill(dc, rc, rest, sc(8));
                glow(dc, key, over == Some(a), rc, rest, BAD, sc(8));
                SelectObject(dc, f_small);
                text(dc, crate::power_verb(p), rc, pal().text, DT_CENTER);
            }
            Act::PowerNo => {
                let rest = mix(pal().bg, pal().hover, 0.6);
                fill(dc, rc, rest, sc(8));
                glow(dc, key, over == Some(a), rc, rest, pal().hover, sc(8));
                SelectObject(dc, f_small);
                text(dc, crate::power_cancel(), rc, pal().text, DT_CENTER);
            }
            _ => {}
        }
    }
    SelectObject(dc, f_small);
    let note = NOTE.with_borrow(|n| n.clone());
    let hint = power_hint(over, CONFIRM.get(), &note, || std::env::var("USERNAME").unwrap_or_default());
    let (room, ink) = if asks_power() { (274, pal().text) } else { (16 + 44 * n + 8, pal().dim) }; // what the buttons take
    text(dc, &hint, r(24, h - 52, w - room, h - 12), ink, DT_LEFT);
}

fn power_hint(over: Option<Act>, confirm: i32, note: &str, user: impl FnOnce() -> String) -> String {
    if let Some(Act::Power(p)) = over {
        return power_face(p).1.to_string();
    }
    match confirm {
        p @ 0..=6 => crate::power_question(p as u8).to_string(),
        _ if !note.is_empty() => note.to_string(),
        _ => user(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_power_hint_labels_all_buttons_including_switch_user() {
        let labels: Vec<String> = (0..=6u8).map(|p| power_hint(Some(Act::Power(p)), -1, "", || panic!("user lookup"))).collect();
        for (i, a) in labels.iter().enumerate() {
            assert_eq!(a, power_face(i as u8).1);
            assert!(labels.iter().skip(i + 1).all(|b| a != b), "duplicate hover hint: {labels:?}");
        }
        for p in 0..=6i32 {
            assert_eq!(power_hint(None, p, "note", || panic!("user lookup")), crate::power_question(p as u8));
        }
        assert_eq!(power_hint(None, -1, "note", || panic!("user lookup")), "note");
        assert_eq!(power_hint(None, -1, "", || "u".into()), "u");
    }
}
