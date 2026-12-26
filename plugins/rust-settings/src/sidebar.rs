//! rust-settings: the sidebar. The logo (it opens the overview), the search over every page's rows, the pages with their live
//! badges, and the signed-in user (opens About).

use super::*;

pub(super) const NAV_TOP: i32 = 138;
pub(super) const NAV_H: i32 = 32;
const FOOT: i32 = 62; // the user's strip at the bottom
/// Top and bottom of the search pill.
pub(super) const SEARCH: (i32, i32) = (92, 122);
pub(super) const NAV_SEARCH: i32 = 102;

/// What the pointer is over in the sidebar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Nav {
    Logo,
    Search,
    Item(usize),
    User,
}

/// The lines for `query`: every visible page when it is empty, else what the search finds.
pub(super) fn entries_with(pages: &[Page], query: &str, visible: impl Fn(usize) -> bool) -> Vec<find::Hit> {
    if query.trim().is_empty() {
        return (0..pages.len()).filter(|&i| visible(i)).map(|page| find::Hit { page, section: String::new(), name: String::new() }).collect();
    }
    find::hits_with(pages, query, visible)
}

pub(super) fn entries(pages: &[Page], query: &str) -> Vec<find::Hit> {
    entries_with(pages, query, page_visible)
}

/// The text of a line; rows with the same name are told apart by their section.
fn line_text(e: &find::Hit, list: &[find::Hit], pages: &[Page]) -> String {
    let title = &pages[e.page].title;
    if e.name.is_empty() {
        title.clone()
    } else if list.iter().filter(|o| o.name == e.name).count() > 1 {
        format!("{} · {}", e.name, if e.section.is_empty() { title } else { &e.section })
    } else {
        e.name.clone()
    }
}

pub(super) fn logo(dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(16), top: p(16), right: p(SIDE - 16), bottom: p(72) }
}

fn search_pill(dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(16), top: p(SEARCH.0), right: p(SIDE - 16), bottom: p(SEARCH.1) }
}

fn search_placeholder_for(l: winrust_common::Lang) -> &'static str {
    use winrust_common::Lang::*;
    match l {
        Ru => "Поиск настроек", En => "Search settings", Ja => "設定を検索", Pt => "Buscar configurações",
        Zh => "搜索设置", Cs => "Hledat v nastavení", Es => "Buscar ajustes", De => "Einstellungen suchen",
        Fr => "Rechercher", Tr => "Ayarlarda ara", ZhTw => "搜尋設定", Ko => "설정 검색", Uk => "Пошук налаштувань", Ar => "البحث في الإعدادات", Pl => "Szukaj w ustawieniach",
    }
}

fn search_placeholder_rect(dpi: i32) -> RECT {
    let (sp, p) = (search_pill(dpi), |v: i32| v * dpi / 96);
    RECT { left: sp.left + p(30), right: sp.right - p(52), ..sp }
}

fn search_hint_rect(dpi: i32) -> RECT {
    let (sp, p) = (search_pill(dpi), |v: i32| v * dpi / 96);
    RECT { left: sp.right - p(50), right: sp.right - p(10), ..sp }
}

/// The text field inside the pill.
fn field(dpi: i32) -> RECT {
    let (r, p) = (search_pill(dpi), |v: i32| v * dpi / 96);
    RECT { left: r.left + p(30), top: r.top + p(6), right: r.right - p(12), bottom: r.bottom - p(5) }
}

fn user_pill(ch: i32, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(16), top: ch - p(46), right: p(SIDE - 16), bottom: ch - p(14) }
}

/// How far the list can be scrolled (logical px) with `n` lines in a client area `ch` (logical px) high.
pub(super) fn max_scroll(n: usize, ch: i32) -> i32 {
    (NAV_TOP + NAV_H * n as i32 + 6 + FOOT - ch).max(0)
}

/// What is under (x, y) (device px).
pub(super) fn at(a: &App, x: i32, y: i32, ch: i32) -> Option<Nav> {
    let p = |v: i32| v * a.dpi / 96;
    let within = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if within(logo(a.dpi)) {
        return Some(Nav::Logo);
    }
    if within(search_pill(a.dpi)) {
        return Some(Nav::Search);
    }
    if within(user_pill(ch, a.dpi)) {
        return Some(Nav::User);
    }
    if x < p(12) || x >= p(SIDE - 12) || y < p(NAV_TOP) || y >= ch - p(FOOT) {
        return None;
    }
    let line = |i: usize| p(NAV_TOP + NAV_H * i as i32) - p(a.nav_scroll);
    (0..entries(&a.pages, &a.nav_query).len()).find(|&i| y >= line(i) && y < line(i + 1)).map(Nav::Item)
}

/// Opens line `i` of the list; a row the search found is scrolled to and marked.
pub(super) unsafe fn open(hwnd: HWND, i: usize) {
    let Some(e) = APP.with_borrow(|a| entries(&a.pages, &a.nav_query).into_iter().nth(i)) else { return };
    unsafe { find::open(hwnd, e.page, e.section, e.name) };
}

/// The scroll position (logical px) nearest to `scroll` that shows line `i` whole in a client area `ch` high.
fn scroll_to(i: usize, scroll: i32, ch: i32) -> i32 {
    let top = NAV_H * i as i32;
    scroll.max(NAV_TOP + top + NAV_H + 6 + FOOT - ch).min(top)
}

/// Keys of the search field: Up and Down pick a line, Enter opens the picked one, or the first; Enter and Esc end the search.
pub(super) unsafe fn key(hwnd: HWND, k: VIRTUAL_KEY) {
    let picked = APP.with_borrow(|a| if let Some(Nav::Item(i)) = a.nav_hover { Some(i) } else { None });
    unsafe {
        if matches!(k, VK_UP | VK_DOWN) {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            APP.with_borrow_mut(|a| {
                let Some(last) = entries(&a.pages, &a.nav_query).len().checked_sub(1) else { return };
                let to = picked.map_or(0, |i| if k == VK_UP { i.saturating_sub(1) } else { (i + 1).min(last) });
                (a.nav_hover, a.nav_scroll) = (Some(Nav::Item(to)), scroll_to(to, a.nav_scroll, rc.bottom * 96 / a.dpi.max(1)));
            });
            InvalidateRect(hwnd, null(), 0);
            return;
        }
        if k == VK_RETURN {
            open(hwnd, picked.unwrap_or(0));
        }
        close_search(hwnd);
    }
}

/// Puts the cursor in the search pill.
pub(super) unsafe fn focus_search(hwnd: HWND) {
    unsafe {
        let mut ed = GetDlgItem(hwnd, NAV_SEARCH);
        if ed.is_null() {
            let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.fonts[0]));
            let e = field(dpi);
            ed = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, e.left, e.top, e.right - e.left, e.bottom - e.top, hwnd, NAV_SEARCH as HMENU, GetModuleHandleW(null()), null());
            if ed.is_null() {
                return;
            }
            SendMessageW(ed, WM_SETFONT, font as usize, 0);
            SendMessageW(ed, EM_LIMITTEXT, 100, 0);
            EDIT_PROC.store(SetWindowLongPtrW(ed, GWLP_WNDPROC, edit_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        }
        SetFocus(ed);
        SendMessageW(ed, EM_SETSEL, 0, -1);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Empties the search and takes its field away: the list shows every page again.
pub(super) unsafe fn close_search(hwnd: HWND) {
    unsafe {
        let ed = GetDlgItem(hwnd, NAV_SEARCH);
        if !ed.is_null() {
            if GetFocus() == ed {
                SetFocus(hwnd);
            }
            DestroyWindow(ed);
        }
        APP.with_borrow_mut(|a| {
            a.nav_query.clear();
            (a.nav_scroll, a.nav_hover) = (0, None);
        });
        InvalidateRect(hwnd, null(), 0);
    }
}

fn user_name() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

pub(super) unsafe fn paint(mem: HDC, a: &App, t: &Theme, ch: i32, searching: bool, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let list = entries(&a.pages, &a.nav_query);
    let scroll = p(a.nav_scroll.clamp(0, max_scroll(list.len(), ch * 96 / a.dpi.max(1))));
    let hot = |n: Nav| if a.nav_hover == Some(n) { 1.0 } else { 0.0 };
    let (lg, sp, us, foot) = (logo(a.dpi), search_pill(a.dpi), user_pill(ch, a.dpi), ch - p(FOOT));
    let tint = |c: u32| if t.square { t.accent } else if t.light { c } else { mix(c, rgb(255, 255, 255), 0.3) };
    let row = |i: usize| RECT { left: p(16), top: p(NAV_TOP + NAV_H * i as i32) - scroll, right: p(SIDE - 16), bottom: p(NAV_TOP + NAV_H * (i as i32 + 1) - 3) - scroll };
    let shown = |r: &RECT| r.bottom > p(NAV_TOP) && r.top < foot;
    let current = |e: &find::Hit| !a.home && e.page == a.page && e.name.is_empty();
    unsafe {
        let badges: Vec<(usize, overview::Badge, i32)> = list.iter().enumerate().filter(|(i, e)| e.name.is_empty() && shown(&row(*i))).filter_map(|(i, e)| {
            let b = overview::badge(e.page)?;
            let w = match &b {
                overview::Badge::Good(s) | overview::Badge::Plain(s) => text_width(mem, a.fonts[3], s) + p(16),
                _ => p(18),
            };
            Some((i, b, w))
        }).collect();
        let pill = |i: usize, w: i32| {
            let r = row(i);
            RECT { left: r.right - p(8) - w, top: r.top + p(6), right: r.right - p(8), bottom: r.bottom - p(6) }
        };
        glass::with_canvas(mem, |g| {
            glass::card(g, lg, t, rd(24));
            if a.home {
                glass::chosen(g, lg, t, rd(24));
            } else {
                glass::fill_rounded_on(g, lg, t.fg, 0.05 * hot(Nav::Logo), rd(24));
            }
            let mark = RECT { left: lg.left + p(10), top: lg.top + p(12), right: lg.left + p(42), bottom: lg.top + p(44) };
            glass::fill_rounded_on(g, mark, if t.light { t.accent } else { mix(t.accent, rgb(255, 255, 255), 0.25) }, if t.square { 1.0 } else { 0.75 }, rd(16));
            glass::field(g, sp, t, rd(30), hot(Nav::Search));
            if searching {
                let r = RECT { left: sp.left + 1, top: sp.top + 1, right: sp.right - 1, bottom: sp.bottom - 1 };
                glass::fill_rounded_on(g, r, t.card, 1.0, rd(30) - 2); // the solid colour of the edit control in it
            }
            glass::fill_rounded_on(g, RECT { left: p(16), top: foot, right: p(SIDE - 16), bottom: foot + 1 }, t.fg, 0.13, 0);
            glass::field(g, us, t, rd(16), hot(Nav::User));
        });
        ink.icon(17.0, "\u{E713}", RECT { left: lg.left + p(10), top: lg.top + p(12), right: lg.left + p(42), bottom: lg.top + p(44) }, rgb(255, 255, 255), DT_CENTER);
        let tx = lg.left + p(52);
        ink.bold(14.0, t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", ko: "설정", uk: "Параметри", pl: "Ustawienia"), RECT { left: tx, top: lg.top + p(9), right: lg.right - p(8), bottom: lg.top + p(29) }, t.fg, DT_LEFT);
        ink.body(12.0, t!("Обзор системы", "System overview", ar: "نظرة عامة على النظام", ja: "システムの概要", pt: "Visão geral do sistema", zh: "系统概览", cs: "Přehled systému", es: "Resumen del sistema", de: "Systemübersicht", fr: "Vue d’ensemble", tr: "Sisteme genel bakış", tw: "系統概觀", ko: "시스템 개요", uk: "Огляд системи", pl: "Przegląd systemu"), RECT { left: tx, top: lg.top + p(28), right: lg.right - p(8), bottom: lg.top + p(47) }, t.dim, DT_LEFT);
        ink.icon(14.0, "\u{E721}", RECT { right: sp.left + p(30), ..sp }, t.dim, DT_CENTER);
        if !searching {
            ink.body(13.5, search_placeholder_for(lang!()), search_placeholder_rect(a.dpi), t.dim, DT_LEFT);
            ink.body(12.0, "Ctrl+K", search_hint_rect(a.dpi), t.dim, DT_RIGHT);
        }
        let user = user_name();
        let face = RECT { left: us.left + p(6), top: us.top + p(5), right: us.left + p(28), bottom: us.top + p(27) };
        glass::with_canvas(mem, |g| glass::fill_rounded_on(g, face, if t.square { t.accent } else { rgb(132, 120, 226) }, 1.0, rd(22)));
        ink.bold(12.0, &user.chars().next().map_or(String::new(), |c| c.to_uppercase().to_string()), face, rgb(255, 255, 255), DT_CENTER);
        ink.body(13.5, &user, RECT { left: face.right + p(9), right: us.right - p(10), ..us }, t.fg, DT_LEFT);

        // the list, cut at its top and at the user's strip
        let whole = std::mem::replace(&mut ink.clip, RECT { left: 0, top: p(NAV_TOP - 4), right: p(SIDE), bottom: foot });
        let saved = SaveDC(mem);
        IntersectClipRect(mem, 0, p(NAV_TOP - 4), p(SIDE), foot);
        glass::with_canvas(mem, |g| {
            for (i, e) in list.iter().enumerate().filter(|(i, _)| shown(&row(*i))) {
                if current(e) {
                    glass::chosen(g, row(i), t, rd(16));
                } else {
                    glass::fill_rounded_on(g, row(i), t.fg, 0.07 * hot(Nav::Item(i)), rd(16));
                }
            }
            for (i, b, w) in &badges {
                match b {
                    overview::Badge::Good(_) => glass::fill_rounded_on(g, pill(*i, *w), winrust_common::style::GOOD, 0.18, rd(20)),
                    overview::Badge::Plain(_) => glass::fill_rounded_on(g, pill(*i, *w), t.fg, 0.12, rd(20)),
                    _ => {}
                }
            }
        });
        for (i, e) in list.iter().enumerate().filter(|(i, _)| shown(&row(*i))) {
            let r = row(i);
            let (glyph, color) = ICONS[e.page];
            let on = current(e);
            ink.icon(16.0, glyph, RECT { left: r.left + p(8), right: r.left + p(28), ..r }, tint(color), DT_CENTER);
            let room = badges.iter().find(|b| b.0 == i).map_or(0, |b| b.2 + p(6));
            ink.body(13.5, &line_text(e, &list, &a.pages), RECT { left: r.left + p(36), right: r.right - p(8) - room, ..r }, if on || t.square { t.fg } else { mix(t.dim, t.fg, 0.8) }, DT_LEFT);
        }
        for (i, b, w) in &badges {
            let r = pill(*i, *w);
            match b {
                overview::Badge::Good(s) => ink.body(12.0, s, r, good(t), DT_CENTER),
                overview::Badge::Plain(s) => ink.body(12.0, s, r, mix(t.dim, t.fg, 0.5), DT_CENTER),
                overview::Badge::Ok => ink.icon(14.0, "\u{E73E}", r, good(t), DT_CENTER),
                overview::Badge::Warn => ink.icon(14.0, "\u{E7BA}", r, warn(t), DT_CENTER),
            }
        }
        if list.is_empty() {
            ink.body(13.5, t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "見つかりませんでした", pt: "Nada encontrado", zh: "未找到结果", cs: "Nic nenalezeno", es: "Sin resultados", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Sonuç yok", tw: "找不到結果", ko: "결과 없음", uk: "Нічого не знайдено", pl: "Nic nie znaleziono"), RECT { left: p(24), top: p(NAV_TOP), right: p(SIDE - 16), bottom: p(NAV_TOP + NAV_H) }, t.dim, DT_LEFT);
        }
        ink.clip = whole;
        RestoreDC(mem, saved);
    }
}

/// The green of "all is well" as text: darker on a light background.
pub(super) fn good(t: &Theme) -> u32 {
    if t.light { rgb(20, 128, 54) } else { mix(winrust_common::style::GOOD, rgb(255, 255, 255), 0.25) }
}

/// The yellow of "look at this", on a light background the amber that shows there.
pub(super) fn warn(t: &Theme) -> u32 {
    if t.light { rgb(176, 104, 0) } else { winrust_common::style::WARN }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<Page> {
        let info = |s: &str| Row::Info(s.into(), String::new());
        let mut v: Vec<Page> = (0..PAGE_KEYS.len()).map(|i| Page { title: format!("Page {i}"), rows: vec![] }).collect();
        v[0] = Page { title: "Экран".into(), rows: vec![Row::Header("Цвет".into()), info("Ночной свет"), info("Ночной свет")] };
        v[1] = Page { title: "Звук".into(), rows: (0..9).map(|i| info(&format!("Громкость {i}"))).collect() };
        v[APPS_PAGE].rows = vec![info("Ночной браузер")];
        v
    }

    #[test]
    fn an_empty_search_lists_every_page_and_equal_names_show_their_section() {
        let mut p = pages();
        assert_eq!(entries_with(&p, "  ", |_| true).len(), p.len());
        assert_eq!(entries_with(&p, "  ", |i| page_visible_with(i, false)).len(), p.len() - 1);
        p[1].rows = ["Вывод", "Ввод"].iter().flat_map(|h| [Row::Header((*h).into()), Row::Info("Громкость".into(), String::new())]).collect();
        let list = entries_with(&p, "громк", |i| i != TOPBAR_PAGE);
        assert_eq!(list.iter().map(|e| line_text(e, &list, &p)).collect::<Vec<_>>(), ["Громкость · Вывод", "Громкость · Ввод"]);
        let one = entries_with(&p, "цвет", |_| true);
        assert_eq!(line_text(&one[0], &one, &p), "Цвет");
    }

    #[test]
    fn a_picked_line_is_scrolled_into_view_only_when_it_is_outside() {
        assert_eq!((scroll_to(2, 0, 700), scroll_to(1, 500, 700)), (0, NAV_H));
        assert_eq!(scroll_to(19, 0, 500), max_scroll(20, 500));
    }

    #[test]
    fn the_sidebar_is_hit_where_it_is_drawn_at_every_scale() {
        for dpi in [96, 120, 144, 192] {
            let p = |v: i32| v * dpi / 96;
            let a = App { pages: pages(), dpi, ..App::default() };
            let (ch, n) = (p(720), entries(&a.pages, &a.nav_query).len());
            let hit = |y: i32| at(&a, p(SIDE / 2), y, ch);
            assert_eq!((hit(p(40)), hit(p(100)), hit(ch - p(30))), (Some(Nav::Logo), Some(Nav::Search), Some(Nav::User)));
            for i in 0..n as i32 {
                assert_eq!(hit(p(NAV_TOP + NAV_H * i) + p(NAV_H) / 2), Some(Nav::Item(i as usize)));
            }
            assert_eq!(at(&a, p(SIDE), p(NAV_TOP + 5), ch), None);
            assert_eq!(max_scroll(n, 720), 0);
            // a short window: the last line comes into view at the end of the scroll
            let a = App { nav_scroll: max_scroll(n, 440), ..a };
            assert!(a.nav_scroll > 0);
            assert_eq!(at(&a, p(SIDE / 2), p(440 - FOOT - 10), p(440)), Some(Nav::Item(n - 1)));
        }
    }

    #[test]
    fn sidebar_search_placeholder_fits_all_locales_without_clipping_across_dpi() {
        use winrust_common::Lang::*;
        let langs = [En, Ru, Ja, Pt, Zh, Cs, Es, De, Fr, Tr, ZhTw, Ko, Uk];
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            for dpi in [96, 120, 144, 192] {
                let pr = search_placeholder_rect(dpi);
                let hr = search_hint_rect(dpi);
                assert!(pr.right <= hr.left, "placeholder overlaps Ctrl+K at dpi={dpi}");
                let body_px = (13.5 * dpi as f32 / 96.0).round() as i32;
                let hint_px = (12.0 * dpi as f32 / 96.0).round() as i32;
                let body_font = CreateFontW(-body_px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as isize;
                let hint_font = CreateFontW(-hint_px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as isize;
                let hint_w = text_width(dc, hint_font, "Ctrl+K");
                assert!(hint_w <= hr.right - hr.left, "Ctrl+K clipped at dpi={dpi}: {hint_w} > {}", hr.right - hr.left);
                for l in langs {
                    let s = search_placeholder_for(l);
                    let w = text_width(dc, body_font, s);
                    let avail = pr.right - pr.left;
                    assert!(w <= avail, "{l:?} ({s:?}) clipped at dpi={dpi}: {w}px > {avail}px");
                }
                DeleteObject(body_font as _);
                DeleteObject(hint_font as _);
            }
            DeleteDC(dc);
        }
    }
}
