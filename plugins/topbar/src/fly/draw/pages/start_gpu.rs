#![allow(unsafe_op_in_unsafe_fn)]
#![allow(clippy::too_many_arguments)]

use super::*;
use super::start_tiles::{cached_icon, subtle_hover, tile_inset, draw_start_footer};

/// Builds the Start list as GPU draw commands and alpha-blits the rendered strip into the frame DIB. The scene reads
/// the same layout as the GDI loop in start.rs, so hit-testing, keyboard selection and search keep working unchanged.
/// Returns false when rust-glass has no adapter (or draw refused): the caller then runs the GDI loop.
pub(super) unsafe fn paint_start_gpu(
    dc: HDC, bits: *mut u32, w: i32, h: i32, layout: &StartLayout,
    apps: &[AppEntry], pin_items: &[crate::start_pins::StartItem], sy: i32,
    card: u32, f_glyph: HFONT, f_small: HFONT, over: Option<Act>, t_ps: std::time::Instant,
) -> bool {
    let m_pre = t_ps.elapsed().as_micros() as u64;
    let q = QUERY.with_borrow(|q| q.clone());
    let chosen = CHOSEN.get();
    let active_drag = PIN_DRAG.get().filter(|d| d.active);
    let drag_on = active_drag.is_some();
    let vp_top = list_y();
    let vp_bot = start_vp_bottom();
    let hov = subtle_hover();
    let px = icon_px();
    let gpu_ui = q.is_empty();
    let hot = |a: Act| over == Some(a);
    let mut cmds: Vec<gpu_panel::Cmd> = Vec::new();
    let argb = |a: u32, c: u32| (a << 24) | ((c & 255) << 16) | (c & 0xFF00) | ((c >> 16) & 255);
    // the scene's own clear is opaque, so the scene carries the panel colour across its whole canvas
    let (gw, gh) = ((w as f32 * crate::SCALE.get()) as i32, (h as f32 * crate::SCALE.get()) as i32);
    cmds.push(gpu_panel::Cmd::Fill { r: [0, 0, gw, gh], color: argb(255, pal().bg), rad: 0 });
    let m0 = t_ps.elapsed().as_micros() as u64;
    if gpu_ui {
        // the search bar and the mod-store banner, as scene commands: their GDI DWrite text cost ~11-13 ms a frame
        if show_start_search() {
            let sb = r(20, 20, w - 20, 56);
            if style().light() {
                cmds.push(gpu_panel::Cmd::Fill { r: [sb.left, sb.top + sc(1), sb.right, sb.bottom + sc(2)], color: argb(255, mix(pal().bg, pal().dim, 0.16)), rad: sc(36) });
            }
            cmds.push(gpu_panel::Cmd::Fill { r: [sb.left, sb.top, sb.right, sb.bottom], color: argb(255, if style().light() { mix(pal().bg, pal().line, 0.9) } else { mix(card, pal().text, 0.07) }), rad: sc(36) });
            cmds.push(gpu_panel::Cmd::Fill { r: [sb.left + 1, sb.top + 1, sb.right - 1, sb.bottom - 1], color: argb(255, card), rad: sc(34) });
            let gs = sc(36);
            cmds.push(gpu_panel::Cmd::Glyph { ch: '\u{E721}', x: sc(42) - gs / 2, y: sc(20), size: gs, color: argb(255, pal().dim) });
            let field = r(64, 20, w - 64, 56);
            cmds.push(gpu_panel::Cmd::Text { r: [field.left, field.top, field.right, field.bottom], text: t!("Введите для поиска", "Type to search apps", ar: "اكتب للبحث في التطبيقات", ja: "アプリを検索", pt: "Digite para pesquisar apps", zh: "输入以搜索应用", es: "Escribe para buscar aplicaciones", de: "Zum Suchen nach Apps tippen", fr: "Saisissez du texte pour rechercher des applications", tr: "Uygulama aramak için yazın", tw: "輸入以搜尋應用程式", uk: "Введіть для пошуку програм").to_string(), font: gpu_panel::Font::Txt, color: argb(255, pal().dim), align: 0 });
            let (kr, ka) = (r(w - 58, 24, w - 26, 52), Act::Keyboard);
            if hot(ka) {
                cmds.push(gpu_panel::Cmd::Fill { r: [kr.left, kr.top, kr.right, kr.bottom], color: argb(255, mix(card, pal().text, 0.1)), rad: sc(14) });
            }
            let ks = sc(28);
            cmds.push(gpu_panel::Cmd::Glyph { ch: '\u{E765}', x: (kr.left + kr.right) / 2 - ks / 2, y: kr.top, size: ks, color: argb(255, if hot(ka) { pal().text } else { pal().dim }) });
        }
        if store_on() {
            let (sr, sa) = (r(20, start_top(), w - 20, start_top() + 52), Act::Store);
            let tint = mix(card, pal().accent, 0.16);
            if hot(sa) {
                cmds.push(gpu_panel::Cmd::Fill { r: [sr.left, sr.top, sr.right, sr.bottom], color: argb(255, mix(tint, pal().accent, 0.12)), rad: sc(12) });
            }
            cmds.push(gpu_panel::Cmd::Fill { r: [sr.left, sr.top + sc(12), sr.left + sc(3), sr.bottom - sc(12)], color: argb(255, pal().accent), rad: sc(3) });
            cmds.push(gpu_panel::Cmd::Glyph { ch: '\u{E719}', x: sr.left + sc(14), y: sr.top + sc(10), size: sc(32), color: argb(255, pal().accent) });
            cmds.push(gpu_panel::Cmd::Text { r: [sr.left + sc(56), sr.top + sc(6), sr.right - sc(40), sr.top + sc(28)], text: t!("Магазин модов", "Mod store", ar: "متجر الإضافات", ja: "MOD ストア", pt: "Loja de mods", zh: "模组商店", es: "Tienda de mods", de: "Mod-Store", fr: "Boutique de mods", tr: "Mod mağazası", tw: "模組商店", uk: "Магазин модів").to_string(), font: gpu_panel::Font::Txt, color: argb(255, pal().text), align: 0 });
            cmds.push(gpu_panel::Cmd::Text { r: [sr.left + sc(56), sr.top + sc(27), sr.right - sc(40), sr.bottom - sc(6)], text: t!("Фишки от сообщества, проверенные модератором", "Features from the community, checked by a moderator", ar: "ميزات من المجتمع، فحصها مشرف", ja: "コミュニティ製の機能、モデレーター確認済み", pt: "Recursos da comunidade, verificados por um moderador", zh: "社区制作的功能，经审核员审核", es: "Funciones de la comunidad, revisadas por un moderador", de: "Funktionen aus der Community, von einem Moderator geprüft", fr: "Fonctionnalités proposées par la communauté et vérifiées par un modérateur", tr: "Topluluk özellikleri, moderatör kontrolünden geçmiş", tw: "社群製作的功能，經審核員審查", uk: "Фішки від спільноти, перевірені модератором").to_string(), font: gpu_panel::Font::Small, color: argb(255, pal().dim), align: 0 });
            cmds.push(gpu_panel::Cmd::Text { r: [sr.right - sc(36), sr.top, sr.right - sc(12), sr.bottom], text: "›".to_string(), font: gpu_panel::Font::Txt, color: argb(255, pal().dim), align: 1 });
        }
    }
    let list_start = cmds.len();
    let now = std::time::Instant::now();
    let f = &layout.filtered;
    for node in &layout.nodes {
        match node {
            StartNode::SectionHeader { text: heading, top, bottom } => {
                let rc = start_node_rect(24, *top + 2, w - 24, *bottom - 6, sy);
                cmds.push(gpu_panel::Cmd::Text { r: [rc.left, rc.top, rc.right, rc.bottom], text: heading.to_string(), font: gpu_panel::Font::Semi, color: argb(255, pal().text), align: 0 });
            }
            StartNode::LetterHeader { label, top, bottom } => {
                let rc = start_node_rect(24, *top, w - 24, *bottom, sy);
                cmds.push(gpu_panel::Cmd::Text { r: [rc.left, rc.top, rc.right, rc.bottom], text: label.to_string(), font: gpu_panel::Font::Label, color: argb(255, pal().text), align: 0 });
            }
            StartNode::PinTile { idx, left, top, right, bottom } => {
                if active_drag.is_some_and(|d| d.src == PinDragSrc::Top(*idx)) {
                    continue;
                }
                let Some(item) = pin_items.get(*idx) else { continue };
                let (gx, gy) = tile_glide_offset(&pin_item_glide_key(item), now);
                let rc0 = start_node_rect(*left, *top, *right, *bottom, sy);
                let rc = RECT { left: rc0.left + gx, top: rc0.top + gy, right: rc0.right + gx, bottom: rc0.bottom + gy };
                if rc.bottom <= sc(vp_top) || rc.top >= sc(vp_bot) {
                    continue;
                }
                let box_rc = tile_inset(rc);
                let sel = chosen && *idx == SEL.get() && OPEN_PIN_GROUP.get().is_none();
                let is_hot = !drag_on && over == Some(Act::PinItem(*idx));
                if sel {
                    cmds.push(gpu_panel::Cmd::Fill { r: [box_rc.left, box_rc.top, box_rc.right, box_rc.bottom], color: argb(255, mix(pal().bg, pal().accent, 0.12)), rad: sc(8) });
                }
                if is_hot {
                    cmds.push(gpu_panel::Cmd::Fill { r: [box_rc.left, box_rc.top, box_rc.right, box_rc.bottom], color: argb(255, hov), rad: sc(8) });
                }
                match item {
                    crate::start_pins::StartItem::App(path) => {
                        let ic = cached_icon(&wide(path), px);
                        if !ic.is_null() {
                            cmds.push(gpu_panel::Cmd::Icon { key: path.clone(), ic: ic as isize, x: (rc.left + rc.right - px) / 2, y: rc.top + sc(12), size: px });
                        }
                        cmds.push(gpu_panel::Cmd::Text { r: [rc.left + sc(6), rc.top + sc(16) + px, rc.right - sc(6), rc.bottom - sc(6)], text: app_name_for_path(apps, path), font: gpu_panel::Font::Small, color: argb(255, pal().text), align: 1 });
                    }
                    crate::start_pins::StartItem::Group { name, apps: members } => {
                        // match draw_pin_tile: a raised box with up to four miniature app icons and the group name below
                        let box_sz = (px + sc(8)).clamp(sc(36), sc(46));
                        let bx = (rc.left + rc.right - box_sz) / 2;
                        let by = rc.top + sc(8);
                        let box_rc = RECT { left: bx, top: by, right: bx + box_sz, bottom: by + box_sz };
                        cmds.push(gpu_panel::Cmd::Fill { r: [box_rc.left, box_rc.top, box_rc.right, box_rc.bottom], color: argb(255, mix(card, pal().text, 0.04)), rad: sc(10) });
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
                                cmds.push(gpu_panel::Cmd::Icon { key: format!("mini:{mpath}:{mini}"), ic: ic as isize, x: mx, y: my, size: mini });
                            }
                        }
                        cmds.push(gpu_panel::Cmd::Text { r: [rc.left + sc(6), box_rc.bottom + sc(4), rc.right - sc(6), rc.bottom - sc(6)], text: name.clone(), font: gpu_panel::Font::Small, color: argb(255, pal().text), align: 1 });
                    }
                }
            }
            StartNode::AppRow { idx, left, top, right, bottom, tile } => {
                let rc = start_node_rect(*left, *top, *right, *bottom, sy);
                if rc.bottom <= sc(vp_top) || rc.top >= sc(vp_bot) {
                    continue;
                }
                let Some(app) = f.get(*idx).and_then(|&ai| apps.get(ai)) else { continue };
                let box_rc = if *tile { tile_inset(rc) } else { rc };
                let sel = chosen && (layout.pin_count + *idx) == SEL.get() && OPEN_PIN_GROUP.get().is_none();
                let is_hot = !drag_on && over == Some(Act::App(*idx));
                if sel {
                    cmds.push(gpu_panel::Cmd::Fill { r: [box_rc.left, box_rc.top, box_rc.right, box_rc.bottom], color: argb(255, mix(pal().bg, pal().accent, 0.12)), rad: sc(8) });
                }
                if is_hot {
                    cmds.push(gpu_panel::Cmd::Fill { r: [box_rc.left, box_rc.top, box_rc.right, box_rc.bottom], color: argb(255, hov), rad: sc(8) });
                }
                if sel && !*tile {
                    cmds.push(gpu_panel::Cmd::Fill { r: [rc.left, rc.top + sc(10), rc.left + sc(3), rc.bottom - sc(10)], color: argb(255, pal().accent), rad: sc(3) });
                }
                let recent = layout.horizontal_recent && *idx < layout.recent_count;
                let icon_size = if recent { px.min(sc(28)).min((rc.right - rc.left - sc(8)).max(1)) } else { px };
                let folder = app.path_str.strip_prefix(GROUP);
                let (ix, iy) = if *tile { ((rc.left + rc.right - icon_size) / 2, rc.top + sc(if recent { 7 } else { 12 })) } else { (rc.left + sc(13), (rc.top + rc.bottom - icon_size) / 2) };
                if let Some(name) = folder {
                    // the group rows draw a folder glyph from the icon font, like the GDI loop does
                    let ch = if name == lock_open_group().as_str() { '\u{E70D}' } else { '\u{E8B7}' };
                    let gs = if recent { icon_size } else { px };
                    cmds.push(gpu_panel::Cmd::Glyph { ch, x: ix, y: iy, size: gs, color: argb(255, pal().accent) });
                } else {
                    let ic = cached_icon(&app.path, px);
                    if !ic.is_null() {
                        let key = if icon_size == px { app.path_str.clone() } else { format!("{}@{icon_size}", app.path_str) };
                        cmds.push(gpu_panel::Cmd::Icon { key, ic: ic as isize, x: ix, y: iy, size: icon_size });
                    }
                }
                if *tile {
                    let inset = sc(6).min((rc.right - rc.left) / 4);
                    let label_top = rc.top + sc(if recent { 12 } else { 16 }) + icon_size;
                    cmds.push(gpu_panel::Cmd::Text { r: [rc.left + inset, label_top, rc.right - inset, rc.bottom - sc(6)], text: app.name.clone(), font: gpu_panel::Font::Small, color: argb(255, pal().text), align: 1 });
                } else {
                    cmds.push(gpu_panel::Cmd::Text { r: [rc.left + sc(52), rc.top, rc.right - sc(110), rc.bottom], text: app.name.clone(), font: gpu_panel::Font::Txt, color: argb(255, pal().text), align: 0 });
                    let kind = if sel && !q.is_empty() { "Enter ↵".to_string() } else if app.is_store { t!("Приложение", "App", zh: "应用", tw: "應用程式").to_string() } else { String::new() };
                    if !kind.is_empty() {
                        cmds.push(gpu_panel::Cmd::Text { r: [rc.right - sc(110), rc.top, rc.right - sc(14), rc.bottom], text: kind, font: gpu_panel::Font::Small, color: argb(255, pal().dim), align: 2 });
                    }
                }
            }
        }
    }
    let list_end = cmds.len();
    // the fixed first-letter rail goes into the GPU scene as well: its GDI text draws are costly per frame
    if !layout.rail.is_empty() {
        let max_y = max_scroll_y(layout.content_h);
        if let Some(active) = active_rail(&layout.rail, sy, max_y) {
            for (i, item) in layout.rail.iter().enumerate() {
                let rc = r(item.left, item.top, item.right, item.bottom);
                if rc.bottom <= sc(vp_top) || rc.top >= sc(vp_bot) { continue; }
                let is_active = i == active;
                let is_hot = over == Some(Act::StartLetter(i));
                if is_active || is_hot {
                    let bg = RECT { left: rc.left + sc(1), top: rc.top + sc(1), right: rc.right - sc(1), bottom: rc.bottom - sc(1) };
                    let c = if is_active { mix(card, pal().accent, 0.22) } else { mix(card, pal().hover, 0.82) };
                    cmds.push(gpu_panel::Cmd::Fill { r: [bg.left, bg.top, bg.right, bg.bottom], color: argb(255, c), rad: sc(6) });
                }
                let color = if is_active { pal().accent } else if is_hot { pal().text } else { pal().dim };
                cmds.push(gpu_panel::Cmd::Text {
                    r: [rc.left, rc.top, rc.right, rc.bottom],
                    text: item.label.clone(),
                    font: if is_active { gpu_panel::Font::Semi } else { gpu_panel::Font::Small },
                    color: argb(255, color),
                    align: 1,
                });
            }
        }
    }
    // the resting footer goes into the scene too: a confirm dialog or a hovered power button keeps the GDI footer
    let gpu_footer = !asks_power() && !matches!(over, Some(Act::Power(_)));
    if gpu_footer {
        for (rc, a) in power_rects(w, h) {
            if let Act::Power(p) = a {
                if let Some(ch) = power_face(p).0.chars().next() {
                    cmds.push(gpu_panel::Cmd::Glyph { ch, x: rc.left, y: rc.top, size: rc.right - rc.left, color: argb(255, pal().text) });
                }
            }
        }
        let note = NOTE.with_borrow(|n| n.clone());
        let hint = if !note.is_empty() { note } else { std::env::var("USERNAME").unwrap_or_default() };
        let room = 16 + 44 * power_order().len() as i32 + 8;
        let hr = r(24, h - 52, w - room, h - 12);
        cmds.push(gpu_panel::Cmd::Text { r: [hr.left, hr.top, hr.right, hr.bottom], text: hint, font: gpu_panel::Font::Small, color: argb(255, pal().dim), align: 0 });
    }
    // the scene canvas is physical: the layout rects come out sc-scaled, the strip rows too
    let m1 = t_ps.elapsed().as_micros() as u64;
    let y0 = if gpu_ui { 0 } else { sc(vp_top) };
    let y1 = if gpu_footer { sc(h) } else { sc(vp_bot) };
    let clip = if gpu_ui { Some((list_start, list_end, [0, sc(vp_top), gw, sc(vp_bot)])) } else { None };
    if gpu_panel::draw(&cmds, bits, gw, gh, y0, y1, clip) {
        let m2 = t_ps.elapsed().as_micros() as u64;
        if !gpu_footer {
            draw_start_footer(dc, w, h, f_glyph, f_small, over); // confirm dialog / hovered power: GDI footer
        }
        let m3 = t_ps.elapsed().as_micros() as u64;
        gpu_panel::ps_note([m_pre, m0.saturating_sub(m_pre), m1.saturating_sub(m0), m2.saturating_sub(m1), m3.saturating_sub(m2), 0]);
        return true;
    }
    false
}
