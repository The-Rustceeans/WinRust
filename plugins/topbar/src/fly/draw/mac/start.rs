use super::*;
pub(in crate::fly::draw) unsafe fn mac_start(dc: HDC, w: i32, h: i32, hot: &dyn Fn(Act) -> bool, [f_txt, f_small, f_glyph, f_gs, f_semi]: [HFONT; 5]) {
    let k = Kind::Start;
    let rs = rects(k);
    let white = rgb(255, 255, 255);
    let line = crate::mac::hair();
    let q = QUERY.with_borrow(|q| q.clone());
    if show_start_search() {
        // the search line
        let big = CreateFontW(-sc(20), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
        let gbig = CreateFontW(-sc(18), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::icon_face()).as_ptr());
        SelectObject(dc, gbig);
        text(dc, "\u{E721}", r(18, 18, 50, 58), pal().dim, DT_CENTER);
        SelectObject(dc, big);
        let field = r(58, 18, w - 64, 58);
        if !ime::paint(dc, &q, field) {
            text(dc, t!("Поиск приложений", "Search apps", ar: "البحث في التطبيقات", ja: "アプリを検索", pt: "Pesquisar apps", zh: "搜索应用", es: "Buscar aplicaciones", tw: "搜尋應用程式", uk: "Пошук програм", fr: "Rechercher des applications", de: "Apps suchen", tr: "Uygulama ara", pl: "Szukaj aplikacji"), field, mix(pal().dim, pal().bg, 0.2), DT_LEFT);
        }
        SelectObject(dc, f_txt);
        DeleteObject(big);
        DeleteObject(gbig);
        if let Some((kr, ka)) = rs.iter().copied().find(|(_, a)| *a == Act::Keyboard) {
            crate::mac::wash(dc, kr, if hot(ka) { 0.1 } else { 0.0 }, sc(8));
            SelectObject(dc, f_gs);
            text(dc, "\u{E765}", kr, if hot(ka) { pal().text } else { mix(pal().dim, pal().bg, 0.3) }, DT_CENTER);
        }
        fill(dc, r(0, 66 - 4, w, 66 - 4 + 1), line, 0);
    }
    let sel = SEL.get();
    // the mod store: a row like an app's, its tile in the accent
    if let Some((sr, sa)) = rs.iter().copied().find(|(_, a)| *a == Act::Store) {
        let sr = RECT { top: sr.top + sc(4), bottom: sr.bottom - sc(4), ..sr };
        crate::mac::wash(dc, sr, if hot(sa) { 0.08 } else { 0.0 }, sc(10));
        let tile = RECT { left: sr.left + sc(10), top: (sr.top + sr.bottom) / 2 - sc(14), right: sr.left + sc(38), bottom: (sr.top + sr.bottom) / 2 + sc(14) };
        fill(dc, tile, pal().accent, sc(14));
        SelectObject(dc, f_glyph);
        text(dc, "\u{E719}", tile, white, DT_CENTER);
        SelectObject(dc, f_semi);
        text(dc, t!("Магазин модов", "Mod store", ar: "متجر الإضافات", ja: "MOD ストア", pt: "Loja de mods", zh: "模组商店", es: "Tienda de mods", tw: "模組商店", uk: "Магазин модів", fr: "Boutique de mods", de: "Mod-Store", tr: "Mod mağazası", pl: "Sklep z modami"), RECT { left: sr.left + sc(50), top: sr.top, right: sr.right - sc(30), bottom: (sr.top + sr.bottom) / 2 + sc(1) }, pal().text, DT_LEFT);
        SelectObject(dc, f_small);
        text(dc, t!("Фишки от сообщества", "Features from the community", ar: "ميزات من المجتمع", ja: "コミュニティ製の機能", pt: "Recursos da comunidade", zh: "社区制作的功能", es: "Funciones de la comunidad", tw: "社群製作的功能", uk: "Фішки від спільноти", fr: "Des fonctions de la communauté", de: "Funktionen aus der Community", tr: "Topluluktan özellikler", pl: "Funkcje od społeczności"), RECT { left: sr.left + sc(50), top: (sr.top + sr.bottom) / 2 - sc(1), right: sr.right - sc(30), bottom: sr.bottom }, pal().dim, DT_LEFT);
        SelectObject(dc, f_gs);
        text(dc, "\u{E76C}", RECT { left: sr.right - sc(30), right: sr.right - sc(8), ..sr }, pal().dim, DT_CENTER);
    }
    let f = filtered();
    SelectObject(dc, f_txt);
    if f.is_empty() {
        let msg = if q.is_empty() { t!("Здесь пока пусто", "Nothing here yet", ar: "لا شيء هنا بعد", ja: "まだ何もありません", pt: "Nada aqui ainda", zh: "这里还什么都没有", es: "Todavía no hay nada aquí", tw: "這裡目前沒有任何項目", uk: "Тут поки порожньо", fr: "Rien ici pour l’instant", de: "Hier ist noch nichts", tr: "Burada henüz bir şey yok", pl: "Na razie nic tu nie ma") } else { t!("Приложения не найдены", "No apps found", ar: "لم يتم العثور على تطبيقات", ja: "アプリが見つかりません", pt: "Nenhum app encontrado", zh: "未找到应用", es: "No se encontraron aplicaciones", tw: "找不到應用程式", uk: "Програми не знайдено", fr: "Aucune application trouvée", de: "Keine Apps gefunden", tr: "Uygulama bulunamadı", pl: "Nie znaleziono aplikacji") };
        text(dc, msg, r(24, list_y() + 4, w - 24, list_y() + 40), pal().dim, DT_LEFT);
    }
    // quick access: the favourites as tiles, a hairline under them
    if fav_on() {
        let names: Vec<(String, Vec<u16>)> = { let a = APPS.lock().unwrap(); rs.iter().filter_map(|(_, x)| if let Act::Fav(i) = x { a.get(*i).map(|e| (e.name.clone(), e.path.clone())) } else { None }).collect() };
        let mut n = 0;
        for (rc, a) in &rs {
            let Act::Fav(_) = *a else { continue };
            let Some(app) = names.get(n) else { break };
            n += 1;
            crate::mac::wash(dc, *rc, if hot(*a) { 0.09 } else { 0.0 }, sc(14));
            let sz = sc(44);
            let ic = ICONS.with_borrow_mut(|m| *m.entry(app.1.clone()).or_insert_with(|| lnk_icon_at(&app.1, sz.max(sc(48)).max(icon_px()))));
            let ix = (rc.left + rc.right - sz) / 2;
            if !ic.is_null() {
                crate::mac::draw_icon(dc, ic, ix as f32, (rc.top + sc(10)) as f32, sz as f32, 0.0);
            }
            SelectObject(dc, f_small);
            text(dc, &app.0, RECT { left: rc.left + sc(4), top: rc.top + sc(58), right: rc.right - sc(4), bottom: rc.bottom - sc(4) }, pal().text, DT_CENTER | DT_END_ELLIPSIS);
        }
        let y = fav_y() + fav_h() - 3;
        fill(dc, r(20, y, w - 20, y + 1), line, 0);
    }
    let lead = favs_lead(); // until a row is explicitly chosen, the macOS-style favourites lead
    // the recent apps lead the list: a caption says which part is on top, a hairline closes it
    let seg = SEG.get();
    let top = SCROLL.get();
    if cap_h() > 0 && !f.is_empty() {
        let cap = if top < seg.at {
            t!("Закреплённые", "Pinned", ar: "المثبتة", tw: "已釘選", zh: "已固定", es: "Fijado", uk: "Закріплені", fr: "Épinglées", de: "Angeheftet", tr: "Sabitlenenler", pl: "Przypięte")
        } else if top < seg.at + seg.n {
            t!("Недавние", "Recent", ar: "الأخيرة", tw: "最近使用", zh: "最近使用", es: "Recientes", uk: "Нещодавні", fr: "Récentes", de: "Zuletzt verwendet", tr: "Son kullanılanlar", pl: "Ostatnie")
        } else {
            t!("Все приложения", "All apps", ar: "جميع التطبيقات", tw: "所有應用程式", zh: "所有应用", es: "Todas las aplicaciones", uk: "Усі програми", fr: "Toutes les applications", de: "Alle Apps", tr: "Tüm uygulamalar", pl: "Wszystkie aplikacje")
        };
        SelectObject(dc, f_small);
        text(dc, cap, r(24, list_y() - cap_h() + 4, w - 24, list_y() - 2), pal().dim, DT_LEFT);
    }
    // the places and tools at the right: a symbol and a name, lit under the pointer
    if links_on() {
        let side = w - SIDE_W;
        let f_link = CreateFontW(-sc(14), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::icon_face()).as_ptr());
        fill(dc, r(side - 5, fav_y() + fav_h() + 12, side - 4, h - 64 - 12), line, 0);
        for (rc, a) in &rs {
            let Act::Link(i) = *a else { continue };
            let Some(&(glyph, ru, en, ja, pt, zh, _)) = i18n::style::START_LINKS.get(i as usize) else { continue };
            let rc = RECT { top: rc.top + sc(1), bottom: rc.bottom - sc(1), ..*rc };
            crate::mac::wash(dc, rc, if hot(*a) { 0.08 } else { 0.0 }, sc(8));
            SelectObject(dc, f_link);
            text(dc, glyph, RECT { left: rc.left + sc(6), right: rc.left + sc(28), ..rc }, if hot(*a) { pal().text } else { mix(pal().text, pal().dim, 0.6) }, DT_CENTER);
            SelectObject(dc, f_small);
            text(dc, winrust_common::tables::extra(en, t!(ru, en, ja: ja, pt: pt, zh: zh)), RECT { left: rc.left + sc(34), right: rc.right - sc(4), ..rc }, if hot(*a) { pal().text } else { mix(pal().text, pal().dim, 0.25) }, DT_LEFT | DT_END_ELLIPSIS);
        }
        SelectObject(dc, f_txt);
        DeleteObject(f_link);
    }
    let apps = APPS.lock().unwrap();
    let open_group = OPEN_GROUP.lock().unwrap().clone();
    for (rc, a) in &rs {
        let Act::App(i) = *a else { continue };
        let Some(app) = f.get(i).and_then(|&ai| apps.get(ai)) else { continue };
        if q.is_empty() && i > top && (i == seg.at || i == seg.at + seg.n) {
            fill(dc, RECT { left: rc.left + sc(10), top: rc.top, right: rc.right - sc(10), bottom: rc.top + sc(1).max(1) }, line, 0);
        }
        let fresh = q.is_empty() && i >= seg.at && i < seg.at + seg.new; // installed lately, not opened yet
        let rc = RECT { top: rc.top + sc(2), bottom: rc.bottom - sc(2), ..*rc };
        let chosen = i == sel && !lead;
        let pulse = JUST.with_borrow(|j| {
            if !winrust_common::motion::enabled() {
                return 0.0; // no pulse with animation effects off
            }
            let age = now_ms().saturating_sub(j.1) as f32 / 1200.0;
            if age < 1.0 && !j.0.is_empty() && app.path == wide(&j.0) { (1.0 - age) * (1.0 - age) } else { 0.0 }
        });
        if pulse > 0.0 {
            BUSY.set(true);
        }
        if chosen {
            fill(dc, rc, mix(pal().accent, white, 0.25 * pulse), sc(12));
        } else {
            crate::mac::wash(dc, rc, if hot(*a) { 0.07 } else { 0.0 } + 0.2 * pulse, sc(12));
        }
        let ink = |c: u32| if chosen { white } else { c };
        let id = app.path_str.as_str();
        let icon = RECT { left: rc.left + sc(10), top: (rc.top + rc.bottom) / 2 - sc(12), right: rc.left + sc(34), bottom: (rc.top + rc.bottom) / 2 + sc(12) };
        if let Some(folder) = id.strip_prefix(GROUP) {
            // a Start menu folder: a folder glyph that turns when it is open
            SelectObject(dc, f_glyph);
            text(dc, if folder == open_group { "\u{E838}" } else { "\u{E8B7}" }, icon, ink(mix(pal().accent, white, 0.15)), DT_CENTER);
        } else {
            let ic = ICONS.with_borrow_mut(|m| {
                *m.entry(app.path.clone()).or_insert_with(|| {
                    let t = lnk_target(&app.path);
                    lnk_icon(&app.path, &t)
                })
            });
            if !ic.is_null() {
                crate::mac::draw_icon(dc, ic, icon.left as f32, icon.top as f32, sc(24) as f32, 0.0);
            }
        }
        // at the right: what Enter does, or that the app is new; the name has the rest of the row
        let kind = if chosen { "↵" } else if fresh { t!("Новое", "New", ar: "جديد", tw: "新增", zh: "新增", es: "Nuevo", uk: "Нове", fr: "Nouveau", de: "Neu", tr: "Yeni", pl: "Nowe") } else { "" };
        let tag = if kind.is_empty() { sc(14) } else { sc(58) };
        SelectObject(dc, f_txt);
        text(dc, &app.name, RECT { left: rc.left + sc(46), top: rc.top, right: rc.right - tag, bottom: rc.bottom }, ink(pal().text), DT_LEFT | DT_END_ELLIPSIS);
        SelectObject(dc, f_small);
        text(dc, kind, RECT { left: rc.right - tag, top: rc.top, right: rc.right - sc(14), bottom: rc.bottom }, if chosen { mix(white, pal().accent, 0.25) } else if fresh { pal().accent } else { pal().dim }, DT_RIGHT);
    }
    drop(apps);
    // the foot: who is signed in (or a note), and the power buttons, quiet until pointed at
    fill(dc, r(0, h - 64, w, h - 63), line, 0);
    let update = update_at_power();
    for (rc, a) in &rs {
        let Act::Power(p) = *a else { continue };
        let armed = CONFIRM.get() == p as i32;
        if armed {
            fill(dc, *rc, BAD, sc(10));
        } else {
            crate::mac::wash(dc, *rc, if hot(*a) { 0.1 } else { 0.0 }, sc(10));
        }
        SelectObject(dc, f_glyph);
        text(dc, power_face(p).0, *rc, if armed { white } else if hot(*a) { pal().text } else { pal().dim }, DT_CENTER);
        if update && matches!(p, 2 | 3) && !armed {
            // a Windows update waits for this button: a dot in the accent at its corner
            let d = sc(6) as f32;
            crate::mac::fill_round(dc, rc.right as f32 - sc(9) as f32 - d, rc.top as f32 + sc(7) as f32, d, d, d / 2.0, pal().accent, 1.0);
        }
    }
    SelectObject(dc, f_small);
    let note = NOTE.with_borrow(|n| n.clone());
    let hint = match CONFIRM.get() {
        2 if update => t!("Нажмите ещё раз: обновить и перезагрузить", "Click again to update and restart", ar: "انقر مرة أخرى للتحديث وإعادة التشغيل", tw: "再按一下即可更新並重新啟動", zh: "再次点击以更新并重启", es: "Haz clic de nuevo para actualizar y reiniciar", uk: "Натисніть ще раз: оновити та перезавантажити", fr: "Cliquez encore pour mettre à jour et redémarrer", de: "Zum Aktualisieren und Neustarten erneut klicken", tr: "Güncelleyip yeniden başlatmak için tekrar tıklayın", pl: "Kliknij ponownie, aby zaktualizować i uruchomić ponownie").to_string(),
        3 if update => t!("Нажмите ещё раз: обновить и выключить", "Click again to update and shut down", ar: "انقر مرة أخرى للتحديث وإيقاف التشغيل", tw: "再按一下即可更新並關機", zh: "再次点击以更新并关机", es: "Haz clic de nuevo para actualizar y apagar", uk: "Натисніть ще раз: оновити та вимкнути", fr: "Cliquez encore pour mettre à jour et arrêter", de: "Zum Aktualisieren und Herunterfahren erneut klicken", tr: "Güncelleyip kapatmak için tekrar tıklayın", pl: "Kliknij ponownie, aby zaktualizować i zamknąć system").to_string(),
        2 => t!("Нажмите ещё раз для перезагрузки", "Click again to restart", ar: "انقر مرة أخرى لإعادة التشغيل", ja: "もう一度クリックで再起動", pt: "Clique de novo para reiniciar", zh: "再次点击以重启", es: "Haz clic de nuevo para reiniciar", tw: "再按一下即可重新啟動", uk: "Натисніть ще раз для перезавантаження", fr: "Cliquez encore pour redémarrer", de: "Zum Neustarten erneut klicken", tr: "Yeniden başlatmak için tekrar tıklayın", pl: "Kliknij ponownie, aby uruchomić ponownie").to_string(),
        3 => t!("Нажмите ещё раз для выключения", "Click again to shut down", ar: "انقر مرة أخرى لإيقاف التشغيل", ja: "もう一度クリックでシャットダウン", pt: "Clique de novo para desligar", zh: "再次点击以关机", es: "Haz clic de nuevo para apagar", tw: "再按一下即可關機", uk: "Натисніть ще раз для вимкнення", fr: "Cliquez encore pour arrêter", de: "Zum Herunterfahren erneut klicken", tr: "Kapatmak için tekrar tıklayın", pl: "Kliknij ponownie, aby zamknąć system").to_string(),
        5 => t!("Нажмите ещё раз для выхода", "Click again to sign out", ar: "انقر مرة أخرى لتسجيل الخروج", ja: "もう一度クリックでサインアウト", pt: "Clique de novo para sair", zh: "再次点击以注销", es: "Haz clic de nuevo para cerrar sesión", tw: "再按一下即可登出", uk: "Натисніть ще раз для виходу", fr: "Cliquez encore pour vous déconnecter", de: "Zum Abmelden erneut klicken", tr: "Oturumu kapatmak için tekrar tıklayın", pl: "Kliknij ponownie, aby się wylogować").to_string(),
        _ if !note.is_empty() => note,
        // the buttons are bare icons: the one under the pointer says what it does
        _ => match rs.iter().find_map(|(_, a)| if let Act::Power(p) = *a { hot(*a).then_some(p) } else { None }) {
            Some(2) if update => t!("Обновить и перезагрузить", "Update and restart", ar: "التحديث وإعادة التشغيل", tw: "更新並重新啟動", zh: "更新并重启", es: "Actualizar y reiniciar", uk: "Оновити та перезавантажити", fr: "Mettre à jour et redémarrer", de: "Aktualisieren und neu starten", tr: "Güncelle ve yeniden başlat", pl: "Zaktualizuj i uruchom ponownie").to_string(),
            Some(3) if update => t!("Обновить и выключить", "Update and shut down", ar: "التحديث وإيقاف التشغيل", tw: "更新並關機", zh: "更新并关机", es: "Actualizar y apagar", uk: "Оновити та завершити роботу", fr: "Mettre à jour et arrêter", de: "Aktualisieren und herunterfahren", tr: "Güncelle ve kapat", pl: "Zaktualizuj i zamknij system").to_string(),
            Some(p) => power_face(p).1.to_string(),
            None => String::new(),
        },
    };
    // who is signed in: the account's picture (a plain disc without one) and its name; a click opens the account's
    // page. A hint (what a power button does, a note) takes the name's place while there is one.
    let named = hint.is_empty();
    let me = rs.iter().copied().find(|(_, a)| matches!(a, Act::Settings(_)));
    if named {
        if let Some((rc, a)) = me {
            crate::mac::wash(dc, rc, if hot(a) { 0.08 } else { 0.0 }, sc(12));
        }
        let (ax, ay, d) = (sc(20), sc(h - 32) - sc(14), sc(28));
        if !crate::mac::draw_avatar(dc, ax as f32, ay as f32, d as f32) {
            crate::mac::fill_round(dc, ax as f32, ay as f32, d as f32, d as f32, d as f32 / 2.0, pal().text, 0.12);
            SelectObject(dc, f_gs);
            text(dc, "\u{E77B}", RECT { left: ax, top: ay, right: ax + d, bottom: ay + d }, pal().dim, DT_CENTER);
        }
    }
    SelectObject(dc, if named { f_txt } else { f_small });
    let who = if named { crate::mac::user_name() } else { hint };
    // Hide the avatar while a power hint or confirmation is shown so long translations fit without truncation.
    text(dc, &who, r(if named { 58 } else { 20 }, h - 52, w - 16 - 44 * power_order().len() as i32 - 8, h - 12), if named { pal().text } else { pal().dim }, DT_LEFT | DT_END_ELLIPSIS);
}

/// The menu rows of the macOS style: plain text on the glass; the row under the pointer filled in the system blue with
/// white text (at once, as on a Mac), a check mark in front of the current choice, shortcuts in grey at the right. A row of
/// two lines has its icon where the check mark would be, so it is lit when current, as in the other styles.
pub(in crate::fly::draw) unsafe fn mac_menu_rows(dc: HDC, rs: &[(RECT, Act)], hot: &dyn Fn(Act) -> bool, [f_txt, f_small, f_gs, f_semi]: [HFONT; 4]) {
    menu_heads(dc, f_small, crate::mac::hair());
    MITEMS.with_borrow(|items| {
        let checks = items.iter().any(|it| it.on && it.sub.is_empty());
        let (ground, rim) = lit(card());
        for (rc, a) in rs.iter() {
            let Act::Menu(i) = *a else { continue };
            let it = &items[i as usize];
            let rc = RECT { left: rc.left, right: rc.right, top: rc.top + sc(1), bottom: rc.bottom - sc(1) };
            if it.sep {
                fill(dc, RECT { left: rc.left + sc(8), top: rc.top - sc(5), right: rc.right - sc(8), bottom: rc.top - sc(5) + sc(1).max(1) }, crate::mac::hair(), 0);
            }
            let lit = hot(*a) || hot(Act::MenuClose(i));
            if lit {
                fill(dc, rc, if it.danger { BAD } else { pal().accent }, sc(10));
            } else if it.on && !it.sub.is_empty() {
                panel(dc, rc, ground, rim, sc(10));
            }
            let ink = |c: u32| if lit { rgb(255, 255, 255) } else { c };
            if !it.sub.is_empty() {
                let dim = if lit { mix(rgb(255, 255, 255), pal().accent, 0.25) } else if it.on { lit_dim(pal().dim, pal().text) } else { pal().dim };
                menu_two_lines(dc, rc, it, (ink(pal().text), dim), [f_semi, f_small]);
                continue;
            }
            let mut lx = rc.left + if checks { sc(26) } else { sc(12) };
            if it.on {
                SelectObject(dc, f_gs);
                text(dc, "\u{E73E}", RECT { left: rc.left + sc(6), right: rc.left + sc(24), ..rc }, ink(pal().text), DT_CENTER);
            }
            if !it.icon.is_null() {
                crate::mac::draw_icon(dc, it.icon, lx as f32, ((rc.top + rc.bottom) / 2 - sc(8)) as f32, sc(16) as f32, 0.0);
                lx += sc(24);
            }
            let mut rx = rc.right - sc(12);
            if let Some(&(xr, xa)) = rs.iter().find(|(_, b)| *b == Act::MenuClose(i)) {
                if lit {
                    SelectObject(dc, f_gs);
                    text(dc, "\u{E711}", xr, if hot(xa) { rgb(255, 255, 255) } else { mix(rgb(255, 255, 255), pal().accent, 0.35) }, DT_CENTER);
                }
                rx = xr.left - sc(6);
            }
            SelectObject(dc, f_small);
            if !it.hint.is_empty() {
                text(dc, &it.hint, RECT { left: lx, right: rx, ..rc }, if lit { mix(rgb(255, 255, 255), pal().accent, 0.25) } else { pal().dim }, DT_RIGHT);
            }
            SelectObject(dc, f_txt);
            let col = if it.danger { BAD } else { pal().text };
            text(dc, &it.label, RECT { left: lx, right: rx - match it.hint.chars().count() { 0 => 0, 1..=2 => sc(20), _ => sc(96) }, ..rc }, ink(col), DT_LEFT);
        }
    });
}
