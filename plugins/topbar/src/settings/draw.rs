//! Bar settings: window painting (sidebar, search, header, scroll, and GDI frame lifecycle).

use super::*;

thread_local! { pub(super) static CANVAS: RefCell<crate::surface::Surface> = RefCell::default(); }
pub(super) unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(h, &mut cr);
    let (cw, ch) = (cr.right, cr.bottom);
    let mut canvas = CANVAS.take();
    if !canvas.resize(wdc, cw, ch, false) {
        EndPaint(h, &ps);
        return;
    }
    let dc = canvas.dc;
    winrust_common::dwrite::begin_text_frame(dc, cw, ch);
    SetBkMode(dc, TRANSPARENT as i32);
    let p = pal();
    let (card, side, line) = (card(), mix(p.bg, p.text, 0.03), mix(p.bg, p.text, 0.1));
    let hover_c = mix(card, p.text, 0.06);
    let (face, gface) = (ui_face(), winrust_common::style::icon_face());
    let mut font = |f, px, wt| canvas.font(f, sc(px), wt);
    let (f_body, f_title, f_small, f_head, f_glyph, f_menu) = (font(face, 14, 400), font(face, 24, 600), font(face, 12, 400), font(face, 13, 600), font(gface, 15, 400), font(face, 13, 400));
    let f_gs = font(gface, 11, 400); // the menu rows' own glyph size (the flyout draws its × and chevrons at 11)
    let of = SelectObject(dc, f_body);
    let hov = POINTER.get();
    let keys = KEYS.get();
    let mut hits = Vec::new();
    ANIM.set(false);
    fill(dc, cr, p.bg, 0);
    winrust_common::style::backdrop(dc, RECT { left: sc(SIDE_W), ..cr }, SCALE.get());
    fill(dc, RECT { right: sc(SIDE_W), ..cr }, side, 0);
    fill(dc, RECT { left: sc(SIDE_W), right: sc(SIDE_W) + 1, ..cr }, line, 0);

    // the section list
    let secs = sections();
    let nav_h = NAV_H.min((content_h(h) - NAV_TOP - 50) / secs.len() as i32); // a low window: they stay clear of the search
    for (i, (glyph, name, _)) in secs.iter().enumerate() {
        let r = RECT { left: sc(10), top: sc(NAV_TOP + nav_h * i as i32), right: sc(SIDE_W - 10), bottom: sc(NAV_TOP + nav_h * (i as i32 + 1) - 2) };
        let sel = i == SEC.get();
        if sel || over(&r, hov) {
            fill(dc, r, if sel { line } else { mix(side, p.text, 0.05) }, sc(16));
        }
        if sel {
            fill(dc, RECT { left: r.left, top: r.top + sc(10), right: r.left + sc(3), bottom: r.bottom - sc(10) }, p.accent, sc(3));
        }
        if sel && keys && IN_SIDE.get() {
            fill(dc, RECT { top: r.bottom - sc(2), ..r }, p.accent, 0);
        }
        SelectObject(dc, f_glyph);
        text(dc, glyph, RECT { left: r.left + sc(12), right: r.left + sc(36), ..r }, if sel { p.accent } else { p.dim }, DT_CENTER);
        SelectObject(dc, f_body);
        // a name longer than its place slides inside it while it is the one on stage (or under the pointer):
        // out to the end of its room and back, clipped, so it never steps out of its area
        let tr = RECT { left: r.left + sc(46), ..r };
        let (tw, _) = text_size(dc, f_body, name);
        let name_c = if sel { p.text } else { mix(p.dim, p.text, 0.5) };
        if tw > tr.right - tr.left && (sel || over(&r, hov)) {
            let off = slide_offset(tw - (tr.right - tr.left), SLIDE.get());
            ANIM.set(true);
            let csaved = SaveDC(dc);
            IntersectClipRect(dc, tr.left, tr.top, tr.right, tr.bottom);
            text(dc, name, RECT { left: tr.left - off, right: tr.left - off + tw + sc(2), ..tr }, name_c, DT_LEFT);
            RestoreDC(dc, csaved);
        } else {
            text(dc, name, tr, name_c, DT_LEFT);
        }
        hits.push((r, Hit::Side(i)));
    }

    // the settings search, at the foot of the section list: what is typed finds a setting in every section at once
    let q = Q.with_borrow(|q| q.text.clone());
    let sb = RECT { left: sc(10), top: ch - sc(46), right: sc(SIDE_W - 10), bottom: ch - sc(10) };
    fill(dc, sb, if SEARCH_F.get() { mix(side, p.text, 0.10) } else if over(&sb, hov) { mix(side, p.text, 0.06) } else { mix(side, p.text, 0.045) }, sc(18));
    SelectObject(dc, f_glyph);
    text(dc, "\u{E721}", RECT { left: sb.left + sc(8), right: sb.left + sc(34), ..sb }, if SEARCH_F.get() { p.accent } else { p.dim }, DT_CENTER);
    SelectObject(dc, f_body);
    let tx = RECT { left: sb.left + sc(40), right: sb.right - sc(10), ..sb };
    if q.is_empty() {
        text(dc, t!("Найти настройку", "Find a setting", ar: "البحث عن إعداد", ja: "設定を検索", pt: "Localizar uma configuração", zh: "查找设置", es: "Buscar una configuración", de: "Einstellung suchen", fr: "Rechercher un paramètre", tr: "Bir ayar bul", tw: "尋找設定", ko: "설정 검색", uk: "Знайти налаштування", it: "Trova un'impostazione"), tx, p.dim, DT_LEFT);
    } else if SEARCH_F.get() {
        Q.with_borrow_mut(|q| q.draw(dc, tx));
    } else {
        text(dc, &q, tx, p.text, DT_LEFT);
    }
    hits.push((sb, Hit::Search));

    // the chosen section (or, while the search has text, what it found)
    let (cl, crt) = (sc(SIDE_W + 28), cw - sc(28));
    let (name, sub) = if q.is_empty() {
        let (_, n, s) = secs[SEC.get().min(secs.len() - 1)];
        (n, s)
    } else {
        (t!("Найдено в настройках", "Search results", ar: "نتائج البحث", ja: "検索結果", pt: "Resultados da busca", zh: "搜索结果", es: "Resultados de la búsqueda", de: "Suchergebnisse", fr: "Résultats de la recherche", tr: "Arama sonuçları", tw: "搜尋結果", ko: "검색 결과", uk: "Знайдено в налаштуваннях", it: "Risultati della ricerca"), t!("Клик по строке открывает настройку в её разделе", "A click opens the setting in its section", ar: "النقر يفتح الإعداد في قسمه", ja: "クリックでその設定のセクションを開きます", pt: "Um clique abre a configuração em sua seção", zh: "点击后在对应分区中打开该设置", es: "Un clic abre la configuración en su sección", de: "Ein Klick öffnet die Einstellung in ihrem Bereich", fr: "Un clic ouvre le réglage dans sa section", tr: "Tıklama, ayarı kendi bölümünde açar", tw: "按一下即可在對應分類中開啟設定", ko: "클릭하면 해당 설정의 섹션에서 엽니다", uk: "Клацання по рядку відкриває налаштування в його розділі", it: "Un clic apre l'impostazione nella sua sezione"))
    };
    // the reset pill hugs its icon and word, with the same air on both sides and the same gap to the title
    let reset_label = t!("Сброс", "Reset", ar: "إعادة تعيين", ja: "リセット", pt: "Restaurar", zh: "重置", es: "Restablecer", de: "Zurücksetzen", fr: "Réinitialiser", tr: "Sıfırla", tw: "重設", ko: "초기화", uk: "Скидання", it: "Reimposta");
    let resets = q.is_empty() && SEC.get() != about::SECTION; // nothing to reset there
    let reset_pill = if resets { sc(32) + text_size(dc, f_small, reset_label).0 + sc(12) } else { 0 };
    let reset_w = if resets { reset_pill + sc(8) } else { 0 };
    SelectObject(dc, f_title);
    text(dc, name, RECT { left: cl, top: sc(14), right: crt - reset_w, bottom: sc(48) }, p.text, DT_LEFT);
    SelectObject(dc, f_small);
    text(dc, sub, RECT { left: cl, top: sc(46), right: crt, bottom: sc(66) }, p.dim, DT_LEFT);
    // the section's reset, at the top right corner: the first click asks (the pill turns red), the second puts
    // every setting of the section back to how a fresh install shows them. The search's list has no section.
    if resets {
        let armed = RESET_ARMED.get();
        let reset_rc = RECT { left: crt - reset_pill, top: sc(15), right: crt, bottom: sc(45) };
        let pill_c = if armed { mix(card, i18n::style::BAD, 0.18) } else if over(&reset_rc, hov) { mix(card, p.text, 0.09) } else { mix(side, p.text, 0.03) };
        fill(dc, reset_rc, pill_c, sc(15));
        SelectObject(dc, f_glyph);
        text(dc, "\u{E777}", RECT { left: reset_rc.left + sc(6), right: reset_rc.left + sc(30), ..reset_rc }, if armed { i18n::style::BAD } else { p.dim }, DT_CENTER);
        SelectObject(dc, f_small);
        text(dc, reset_label, RECT { left: reset_rc.left + sc(32), right: reset_rc.right - sc(12), ..reset_rc }, if armed { i18n::style::BAD } else { mix(p.dim, p.text, 0.4) }, DT_LEFT);
        hits.push((reset_rc, Hit::Reset));
    }
    let rs = page();
    // a note wraps to the width of the content and its row grows to fit; every other row is ROW high
    SelectObject(dc, f_small);
    let mut tops = TOPS.take();
    let mut widths = MEASURED.take();
    if tops.is_empty() {
        let heights: Vec<_> = rs.iter().map(|r| match r.kind {
            Kind::Note => ROW.max(wrapped_h(dc, &r.label, crt - cl - sc(8)) + 20),
            Kind::MenuList => menu_preview_h(),
            Kind::PosPicker => 104,
            _ => ROW,
        }).collect();
        tops = row_tops(&heights);
        widths = rs.iter().map(|r| match &r.kind {
            Kind::Choice(opts, _) => (text_size(dc, f_body, &r.label).0,
                opts.iter().map(|o| (text_size(dc, f_small, o).0 + sc(22)).max(sc(48))).collect()),
            _ => (0, Vec::new()),
        }).collect();
    }
    let scroll = SCROLL.get().min(max_scroll(tops[rs.len()], (ch as f32 / SCALE.get()) as i32));
    SCROLL.set(scroll);
    let saved = SaveDC(dc);
    IntersectClipRect(dc, sc(SIDE_W) + 1, sc(TOP - 8), cw, ch);
    let y_of = |i: usize| sc(TOP + tops[i] - scroll);
    // one card behind each run of rows between captions
    let mut i = 0;
    while i < rs.len() {
        if !rs[i].live() {
            i += 1;
            continue;
        }
        let s = i;
        while i < rs.len() && rs[i].live() {
            i += 1;
        }
        fill(dc, RECT { left: cl, top: y_of(s), right: crt, bottom: y_of(i) }, card, sc(16));
    }
    let row_fonts = draw_rows::RowFonts { body: f_body, small: f_small, head: f_head, glyph: f_glyph, menu: f_menu, gs: f_gs };
    draw_rows::paint_rows(dc, &rs, &tops, &widths, scroll, cl, crt, ch, card, line, hover_c, hov, keys, &row_fonts, &mut hits);
    RestoreDC(dc, saved);
    let top = sc(TOP - 8); // rows scrolled under the title take no clicks
    hits.retain(|(r, h)| matches!(h, Hit::Side(_) | Hit::Search | Hit::Reset) || r.bottom > top);
    scroll::push_hit(&mut hits, tops[rs.len()], cw, ch);
    // The wheel can put a different row under the same pointer without a WM_MOUSEMOVE.
    HOVER.set(hov.and_then(|(x, y)| pick(&hits, x, y)));
    // the autoscroll's mark: where the middle click anchored, its chevrons light in the direction it moves
    winrust_common::dwrite::finish_text_frame();
    scroll::paint(dc, cw, ch, tops[rs.len()]);
    if MID_ON.get() {
        let (ax, ay) = MIDS.get();
        let d = sc(16);
        let ar = RECT { left: ax - d, top: ay - d, right: ax + d, bottom: ay + d };
        fill(dc, ar, line, d);
        fill(dc, RECT { left: ar.left + 1, top: ar.top + 1, right: ar.right - 1, bottom: ar.bottom - 1 }, card, d - 1);
        let cy = (ar.top + ar.bottom) / 2;
        SelectObject(dc, f_glyph);
        text(dc, "\u{E70E}", RECT { left: ar.left, top: ar.top - sc(3), right: ar.right, bottom: cy }, if MID_V.get() < 0 { p.accent } else { p.dim }, DT_CENTER);
        text(dc, "\u{E70D}", RECT { left: ar.left, top: cy, right: ar.right, bottom: ar.bottom + sc(3) }, if MID_V.get() > 0 { p.accent } else { p.dim }, DT_CENTER);
    }
    // the slide timer runs only while a name is actually sliding (arm it or retire it once, not on every paint)
    if ANIM.get() != SLIDE_T.replace(ANIM.get()) {
        if ANIM.get() {
            SLIDE_AT.set(crate::now_ms());
            winrust_common::frames::next(h, SLIDE_TIMER);
        } else {
            KillTimer(h, SLIDE_TIMER);
        }
    }
    let seek = SEEK.replace(None).and_then(|i| match (tops.get(i), tops.get(i + 1)) {
        (Some(&t), Some(&b)) => Some(keep_visible(SCROLL.get(), t, b, content_h(h))),
        _ => None,
    });
    HITS.set(hits);
    MEASURED.set(widths);
    TOPS.set(tops);
    if let Some(to) = seek {
        if SCROLL.replace(to) != to {
            InvalidateRect(h, null(), 0); // the seeked row comes into view on the next frame
        }
    }
    BitBlt(wdc, 0, 0, cw, ch, dc, 0, 0, SRCCOPY);
    SelectObject(dc, of);
    CANVAS.set(canvas);
    EndPaint(h, &ps);
}
