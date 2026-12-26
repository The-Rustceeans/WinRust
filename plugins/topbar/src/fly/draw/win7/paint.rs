use super::*;
use super::layout::{content_bottom, divider_x, footer_rect, rows_bottom, search_rect, shutdown_rect};

/// Draw the Win7-style Start menu: two columns on a sleek dark surface.
pub(crate) unsafe fn paint_start_win7(dc: HDC, _k: Kind, w: i32, h: i32, f_txt: HFONT, f_small: HFONT, f_glyph: HFONT, _f_semi: HFONT, f_title: HFONT) {
    let over = OVER.get();
    let q = QUERY.with_borrow(|q| q.clone());
    let p = pal();
    let q_empty = q.is_empty();

    // Sleek dark surface: near-black with a faint lift at the top. Square corners where it sits on the bar; the
    // window region clips the screen-side corners.
    let (pw, ph) = (sc(w), sc(h));
    let t = sc(1).max(1);
    fill(dc, RECT { left: 0, top: 0, right: pw, bottom: ph }, p.bg, 0);
    let lift = mix(p.bg, p.text, 0.05);
    let gh = sc(140).min(ph).max(1);
    for y in 0..gh {
        fill(dc, RECT { left: 0, top: y, right: pw, bottom: y + 1 }, mix(lift, p.bg, y as f32 / gh as f32), 0);
    }
    // a quiet border all round, a little lighter than the surface so the edge reads on dark desktops
    let line = mix(p.bg, p.text, 0.12);
    fill(dc, RECT { left: 0, top: 0, right: pw, bottom: t }, line, 0);
    fill(dc, RECT { left: 0, top: ph - t, right: pw, bottom: ph }, line, 0);
    fill(dc, RECT { left: 0, top: 0, right: t, bottom: ph }, line, 0);
    fill(dc, RECT { left: pw - t, top: 0, right: pw, bottom: ph }, line, 0);

    let sy = SCROLL_Y.get();
    // Get filtered list and warm UWP pin names BEFORE locking APPS to avoid reentrant lock deadlock
    let f = crate::fly::filtered();
    let pin_items = lock_pins().items.clone();
    warm_pin_names(&pin_items);
    let apps = lock_apps();
    // Pins show in the list only while nothing is typed: a search lists matches alone.
    let pin_n = visible_pin_count(q_empty).min(pin_items.len());

    // ---- Left column: pinned apps + all programs, clipped to the list area above the search box ----
    let clip = RECT { left: sc(MARGIN - 4), top: sc(TOP_MARGIN), right: sc(MARGIN + LEFT_W + 4), bottom: sc(rows_bottom(h)) };
    let saved = SaveDC(dc);
    IntersectClipRect(dc, clip.left, clip.top, clip.right, clip.bottom);
    SelectObject(dc, f_txt);
    for i in 0..pin_n {
        let Some(rc) = row_clip(left_row(i, sy), h) else { continue };
        let item = &pin_items[i];
        let sel = SEL.get() == i;
        let is_hot = over == Some(Act::PinItem(i));
        draw_row(dc, rc, sel, is_hot, p);
        draw_pinned_item(dc, rc, item, apps.as_ref(), f_txt, f_glyph);
    }
    for i in 0..f.len() {
        let Some(rc) = row_clip(left_row(pin_n + i, sy), h) else { continue };
        let Some(&ai) = f.get(i) else { continue };
        let Some(app) = apps.get(ai) else { continue };
        let sel = SEL.get() == pin_n + i;
        let is_hot = over == Some(Act::App(i));
        draw_row(dc, rc, sel, is_hot, p);
        draw_app_row(dc, rc, app);
    }
    RestoreDC(dc, saved);

    // Divider between the list and the right column.
    let dx = divider_x();
    fill(dc, RECT { left: dx, top: sc(TOP_MARGIN), right: dx + sc(1).max(1), bottom: sc(content_bottom(h)) }, mix(p.bg, p.text, 0.08), 0);

    if show_start_search() {
        // ---- Search box at the bottom of the left column ----
        let sr = search_rect(h);
        let search_hot = over == Some(Act::Keyboard);
        let field_base = mix(p.bg, 0, 0.20);
        panel(dc, sr, field_base, mix(field_base, p.text, 0.14), sc(8));
        SelectObject(dc, f_glyph);
        text(dc, "\u{E721}", RECT { left: sr.left + sc(14), top: sr.top, right: sr.left + sc(40), bottom: sr.bottom }, p.dim, DT_CENTER | DT_VCENTER);
        SelectObject(dc, f_txt);
        let field = RECT { left: sr.left + sc(52), top: sr.top, right: sr.right - sc(KEYBOARD_W), bottom: sr.bottom };
        if !ime::paint(dc, &q, field) {
            text(dc, t!("Введите для поиска", "Type to search apps", ja: "アプリを検索", pt: "Digite para pesquisar apps", zh: "输入以搜索应用", cs: "Vyhledejte aplikace", es: "Escribe para buscar aplicaciones", de: "Zum Suchen nach Apps tippen", fr: "Saisissez du texte pour rechercher des applications", tr: "Uygulama aramak için yazın", tw: "輸入以搜尋應用程式", ko: "앱 검색", uk: "Введіть для пошуку програм", ar: "اكتب للبحث في التطبيقات", pl: "Wpisz, aby wyszukać aplikacje"), field, p.dim, DT_LEFT | DT_VCENTER);
        }
        let kr = keyboard_rect(h);
        glow(dc, 1_009_900, search_hot, sr, field_base, p.hover, sc(8));
        SelectObject(dc, f_glyph);
        text(dc, "\u{E765}", kr, if search_hot { p.text } else { p.dim }, DT_CENTER | DT_VCENTER);
    }
    // ---- Right column: system links ----
    for (j, &li) in crate::fly::win7_links(h).iter().enumerate() {
        let rc = link_rect(j, w);
        let is_hot = over == Some(Act::Link(li as u8));
        draw_link_row(dc, rc, li, is_hot, p, f_txt, f_glyph);
    }

    // ---- Bottom right: shut-down split button, or the confirmation's two buttons in its place ----
    if asks_power() {
        let pv = CONFIRM.get() as u8;
        let (cancel, go) = confirm_rects(w, h);
        let rest = mix(p.bg, p.hover, 0.75);
        fill(dc, cancel, rest, sc(8));
        glow(dc, 1_009_901, over == Some(Act::PowerNo), cancel, rest, p.hover, sc(8));
        SelectObject(dc, f_small);
        text(dc, crate::power_cancel(), cancel, p.text, DT_CENTER | DT_VCENTER);
        let go_base = mix(rest, p.accent, 0.45);
        fill(dc, go, go_base, sc(8));
        glow(dc, 1_009_902, over == Some(Act::PowerGo(pv)), go, go_base, p.hover, sc(8));
        text(dc, crate::power_verb(pv), go, p.text, DT_CENTER | DT_VCENTER);
    } else {
        paint_shutdown_button(dc, w, h, over, p, f_txt, f_glyph);
    }

    draw_footer(dc, w, h, f_small, over, p);

    // The power menu popup sits above the shut-down button and over the right column.
    if POWER_MENU.get() && !asks_power() {
        let pw = power_order();
        let n = power_menu_rows(w, h, pw.len());
        if n > 0 {
            let menu = power_menu_rect(w, h, n);
            winrust_common::dwrite::flush_text_frame();
            surface(dc, menu, card(), sc(10));
            for (i, &pwr) in pw.iter().take(n).enumerate() {
                let rc = power_menu_row(menu, i);
                let hot = over == Some(Act::Power(pwr));
                if hot {
                    fill(dc, rc, mix(p.bg, p.accent, 0.24), sc(6));
                }
                SelectObject(dc, f_glyph);
                text(dc, power_face(pwr).0, RECT { left: rc.left + sc(8), right: rc.left + sc(38), ..rc }, if hot { p.text } else { p.dim }, DT_CENTER | DT_VCENTER);
                SelectObject(dc, f_txt);
                text(dc, crate::power_verb(pwr), RECT { left: rc.left + sc(44), right: rc.right - sc(8), ..rc }, p.text, DT_LEFT | DT_VCENTER);
            }
        }
    }

    // An open Pinned Group card sits over both columns, as it does over the tile grid in the other styles.
    if q_empty {
        paint_open_group(dc, w, h, apps.as_slice(), card(), f_small, f_txt, f_title, start_icon_sizes().pin, None);
    }
}

/// Draw the Win7 split shut-down button: a main part with the power glyph and label, and the arrow that opens the
/// power menu.
unsafe fn paint_shutdown_button(dc: HDC, w: i32, h: i32, over: Option<Act>, p: &Pal, f_txt: HFONT, f_glyph: HFONT) {
    let full = shutdown_rect(w, h);
    let main = shutdown_main_rect(w, h);
    let arrow = shutdown_arrow_rect(w, h);
    let base = mix(p.bg, p.hover, 0.7);
    fill(dc, full, base, sc(10));
    if over == Some(Act::Power(3)) {
        fill(dc, RECT { right: arrow.left, ..full }, mix(p.bg, p.accent, 0.30), sc(10));
    } else if over == Some(Act::PowerMenu) {
        fill(dc, RECT { left: arrow.left, ..full }, p.hover, sc(10));
    }
    // Separator between the main part and the arrow.
    let gap = sc(8);
    fill(dc, RECT { left: arrow.left, top: full.top + gap, right: arrow.left + sc(1).max(1), bottom: full.bottom - gap }, mix(p.bg, p.text, 0.16), 0);
    SelectObject(dc, f_glyph);
    text(dc, "\u{F04D}", RECT { left: main.left + sc(10), top: main.top, right: main.left + sc(40), bottom: main.bottom }, p.text, DT_CENTER | DT_VCENTER);
    SelectObject(dc, f_txt);
    text(dc, crate::power_verb(3), RECT { left: main.left + sc(46), top: main.top, right: main.right - sc(4), bottom: main.bottom }, p.text, DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS);
    SelectObject(dc, f_glyph);
    text(dc, "\u{E70E}", arrow, p.text, DT_CENTER | DT_VCENTER);
}

/// Draw one row of the left column: highlight when selected or hovered.
unsafe fn draw_row(dc: HDC, rc: RECT, sel: bool, hot: bool, p: &Pal) {
    if sel {
        fill(dc, rc, mix(p.bg, p.accent, 0.26), sc(6));
    } else if hot {
        fill(dc, rc, mix(p.bg, p.text, 0.08), sc(6));
    }
}

/// Draw icon + label for a pinned item row. A group row shows its own name, the first member's icon and a chevron:
/// a click on it opens the group card.
unsafe fn draw_pinned_item(dc: HDC, rc: RECT, item: &crate::start_pins::StartItem, apps: &[crate::fly::start::AppEntry], f_txt: HFONT, f_glyph: HFONT) {
    let px = start_icon_sizes().list;
    let icon_of = |path: &str| -> HICON {
        apps.iter().find(|a| a.path_str.eq_ignore_ascii_case(path)).map_or_else(|| cached_icon(&wide(path), px), |a| cached_icon(&a.path, px))
    };
    let label = |right: i32| RECT { left: rc.left + sc(52), top: rc.top, right: rc.right - sc(right), bottom: rc.bottom };
    match item {
        crate::start_pins::StartItem::App(path) => {
            // a pinned file or program need not be in the app list
            draw_row_icon(dc, rc, icon_of(path), px);
            text(dc, &app_name_for_path(apps, path), label(12), pal().text, DT_LEFT | DT_VCENTER);
        }
        crate::start_pins::StartItem::Group { name, apps: members } => {
            draw_row_icon(dc, rc, members.first().map_or(null_mut(), |p| icon_of(p)), px);
            let title = if name.trim().is_empty() { t!("Группа", "Group", ar: "مجموعة", ja: "グループ", pt: "Grupo", zh: "组", cs: "Skupina", es: "Grupo", de: "Gruppe", fr: "Groupe", tr: "Grup", tw: "群組", ko: "그룹", uk: "Група", pl: "Grupa") } else { name.as_str() };
            text(dc, title, label(30), pal().text, DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS);
            SelectObject(dc, f_glyph);
            text(dc, "\u{E76C}", RECT { left: rc.right - sc(30), top: rc.top, right: rc.right - sc(10), bottom: rc.bottom }, pal().dim, DT_CENTER | DT_VCENTER);
            SelectObject(dc, f_txt);
        }
    }
}

/// Draw a row's icon at the left, centred in the row.
unsafe fn draw_row_icon(dc: HDC, rc: RECT, ic: HICON, px: i32) {
    if ic.is_null() {
        return;
    }
    let isz = px.min(rc.bottom - rc.top - sc(8)).max(sc(16));
    let ix = rc.left + sc(12);
    let iy = rc.top + (rc.bottom - rc.top - isz) / 2;
    draw_icon(dc, ic, ix as f32, iy as f32, isz as f32, 0.0);
}

/// Draw an app row: icon + name.
unsafe fn draw_app_row(dc: HDC, rc: RECT, app: &crate::fly::start::AppEntry) {
    let px = start_icon_sizes().list;
    draw_row_icon(dc, rc, cached_icon(&app.path, px), px);
    text(dc, &app.name, RECT { left: rc.left + sc(52), top: rc.top, right: rc.right - sc(12), bottom: rc.bottom }, pal().text, DT_LEFT | DT_VCENTER);
}

/// Draw one link row in the right column: icon + label.
unsafe fn draw_link_row(dc: HDC, rc: RECT, li: usize, hot: bool, p: &Pal, f_txt: HFONT, f_glyph: HFONT) {
    let Some(&(glyph, _, label, _, _, _, _)) = i18n::style::START_LINKS.get(li) else { return };
    let ink = if hot { p.text } else { p.dim };
    if hot {
        fill(dc, rc, mix(p.bg, p.text, 0.08), sc(6));
    }
    SelectObject(dc, f_glyph);
    text(dc, glyph, RECT { left: rc.left + sc(8), top: rc.top, right: rc.left + sc(34), bottom: rc.bottom }, ink, DT_CENTER | DT_VCENTER);
    SelectObject(dc, f_txt);
    text(dc, label, RECT { left: rc.left + sc(44), top: rc.top, right: rc.right - sc(8), bottom: rc.bottom }, ink, DT_LEFT | DT_VCENTER);
}

/// The footer hint: the question while Start asks "really?", the hovered power action's name, a note, or the user name.
unsafe fn draw_footer(dc: HDC, w: i32, h: i32, f_small: HFONT, over: Option<Act>, p: &Pal) {
    let hint = if let Some(Act::Power(power)) = over {
        crate::power_verb(power).to_string()
    } else if let Some(Act::PowerGo(power)) = over {
        crate::power_verb(power).to_string()
    } else if let pv @ 0..=6 = CONFIRM.get() {
        crate::power_question(pv as u8).to_string()
    } else {
        let note = NOTE.with_borrow(|n| n.clone());
        if !note.is_empty() {
            note
        } else {
            let user = std::env::var("USERNAME").unwrap_or_default();
            if user.is_empty() {
                t!("Войдите как", "Log on as", ar: "تسجيل الدخول باسم", ja: "ユーザーとしてログオン", pt: "Logar como", zh: "以此用户身份登录", cs: "Přihlásit se jako", es: "Iniciar sesión como", de: "Anmelden als", fr: "Ouvrir une session en tant que", tr: "Oturum aç", tw: "以此使用者身分登入", ko: "다음으로 로그인", uk: "Увійдіть як", pl: "Zaloguj jako").to_string()
            } else {
                user
            }
        }
    };
    // Hairline above the footer strip.
    let line = sc(h - FOOTER_H);
    fill(dc, RECT { left: sc(MARGIN), top: line, right: sc(w - MARGIN), bottom: line + sc(1).max(1) }, mix(p.bg, p.text, 0.08), 0);
    SelectObject(dc, f_small);
    text(dc, &hint, footer_rect(w, h), p.dim, DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS);
}

/// Draw the Win7 tools dropdown: a compact dark strip of tool glyphs in one row above the bar.
pub(crate) unsafe fn paint_tools(dc: HDC, w: i32, h: i32, f_glyph: HFONT) {
    let over = OVER.get();
    let p = pal();
    fill(dc, r(0, 0, w, h), mix(p.bg, p.text, 0.18), 0);
    fill(dc, RECT { left: 1, top: 1, right: sc(w) - 1, bottom: sc(h) - 1 }, card(), 0);
    SelectObject(dc, f_glyph);
    for (i, &key) in crate::tools_keys().iter().enumerate() {
        let rc = tool_rect(i);
        let hot = over == Some(Act::Tool(key));
        if hot {
            fill(dc, rc, mix(p.bg, p.accent, 0.26), sc(8));
        }
        let glyph = match key {
            GEAR => "\u{E713}",
            SEARCH => "\u{E721}",
            TASKVIEW => "\u{E7C4}",
            TRASH => "\u{E74D}",
            _ => continue,
        };
        text(dc, glyph, rc, if hot { p.text } else { mix(p.dim, p.text, 0.45) }, DT_CENTER | DT_VCENTER);
    }
}
