use super::*;

pub(crate) const SEARCH_GLYPH: &str = "\u{E721}";

/// Draws the power buttons; `cell(start, len)` is the button's rectangle along the bar.
pub(crate) unsafe fn paint_power(dc: HDC, l: &Layout, hot: i32, f_glyph: HFONT, cell: impl Fn(i32, i32) -> RECT) {
    let button_font = if mac_dock() { f_glyph } else { navigation_font(cell(0, sc(32)), f_glyph) };
    SelectObject(dc, button_font);
    for (i, &k) in power_keys().iter().enumerate() {
        let rc = cell(l.power.0 + i as i32 * sc(32), sc(32));
        if style().glass() {
            // the Oxid bar is glass: a solid pill hides the blur, so use the same soft hover wash as the other dock buttons (#1074)
            let lit = hv(k, hot == k) * 0.1 + press_t(k) * 0.07;
            crate::mac::wash(dc, rc, lit, sc(8));
        } else {
            // No resting pill: every other bar button stays clear at rest, so translucent bars never show an opaque backdrop or dark AA corners (#2637).
            glow(dc, k, hot == k, rc, pal().bg, mix(pal().hover, pal().accent, 0.35), sc(8));
        }
        text(dc, match k { POW_R => "\u{E777}", POW_S => "\u{E7E8}", POW_H => hibernate_glyph(), _ => "\u{E765}" }, rc, pal().text, DT_CENTER);
    }
    SelectObject(dc, f_glyph);
}

/// The tools in the Win7 dropdown, in order: the ones switched on in the settings (Search, Task View, Recycle Bin, gear).
pub(crate) fn tools_keys() -> Vec<i32> {
    let mut v = Vec::new();
    if opt(Opt::NoSearch) == 0 { v.push(SEARCH); }
    if opt(Opt::NoTaskView) == 0 { v.push(TASKVIEW); }
    if opt(Opt::RecycleBin) != 0 { v.push(TRASH); }
    if opt(Opt::NoGear) == 0 { v.push(GEAR); }
    v
}

/// The buttons that share the row with Start and the apps, without the hidden ones (#277).
pub(crate) fn lead_keys() -> &'static [i32] {
    if win7() {
        // Windows 7: the tools sit behind one dropdown button next to Start; none of them takes a bar slot.
        return if tools_keys().is_empty() { &[] } else { &[TOOLS] };
    }
    if mac_dock() {
        return &[]; // shortcut: no Recycle Bin button in the Oxid dock either, it needs a tile of its own there
    }
    lead_row(search_slots(), opt(Opt::NoTaskView) == 0, opt(Opt::RecycleBin) != 0)
}

/// The slots Search takes in a row of buttons: the wide field takes four (#228); Windows 7 has no wide field.
pub(crate) fn search_slots() -> usize {
    match opt(Opt::NoSearch) {
        0 if opt(Opt::SearchPill) != 0 && !vert() && !win7() => 4,
        0 => 1,
        _ => 0,
    }
}

fn lead_row(search: usize, taskview: bool, trash: bool) -> &'static [i32] {
    const ALL: [i32; 6] = [SEARCH, SEARCH, SEARCH, SEARCH, TASKVIEW, TRASH];
    match (taskview, trash) {
        (true, true) => &ALL[4 - search..],
        (true, false) => &ALL[4 - search..5],
        (false, false) => &ALL[..search],
        (false, true) => [&[TRASH][..], &[SEARCH, TRASH], &[], &[], &[SEARCH, SEARCH, SEARCH, SEARCH, TRASH]][search],
    }
}

/// The gear, compressed buttons and power group can have three different slot sizes.
/// Each caller restores the original font before the next lookup.
unsafe fn navigation_font(cell: RECT, fallback: HFONT) -> HFONT {
    let Some(px) = crate::paint::navigation_px(cell) else { return fallback };
    symbol_font(px, fallback)
}

/// The icon font at `px` device pixels, or `fallback`.
pub(crate) unsafe fn symbol_font(px: i32, fallback: HFONT) -> HFONT {
    thread_local! {
        static NAV_FONTS: Cell<[(u64, HFONT); 4]> = const { Cell::new([(0, null_mut()); 4]) };
    }
    let face = winrust_common::style::icon_face();
    let key = key_of((px, face));
    let cache = NAV_FONTS.get();
    if let Some((_, font)) = cache.iter().find(|(k, _)| *k == key) { return *font; }
    let font = CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr());
    if font.is_null() { return fallback; }
    let [first, second, third, (_, old)] = cache;
    NAV_FONTS.set([(key, font), first, second, third]);
    if !old.is_null() { DeleteObject(old); }
    font
}

/// The `glyph` of a one-slot button in `cell`, over its highlight.
pub(crate) unsafe fn lead_icon(dc: HDC, glyph: &str, cell: RECT, hot: bool, f_glyph: HFONT) {
    SelectObject(dc, navigation_font(cell, f_glyph));
    text(dc, glyph, cell, if hot { pal().text } else { mix(pal().dim, pal().text, 0.5) }, DT_CENTER);
    SelectObject(dc, f_glyph);
}

/// The wide search field in `rc`, over its highlight: the glass, then what is typed into Start or the field's name (#228).
pub(crate) unsafe fn search_field(dc: HDC, rc: RECT, f_glyph: HFONT) {
    let glass = RECT { right: rc.left + sc(36), ..rc };
    SelectObject(dc, navigation_font(glass, f_glyph));
    text(dc, SEARCH_GLYPH, glass, pal().dim, DT_CENTER);
    SelectObject(dc, bar_fonts()[0]);
    let at = RECT { left: rc.left + sc(38), right: rc.right - sc(8), ..rc };
    match fly::typed().filter(|q| !q.is_empty()) {
        Some(q) => text(dc, &pill_text(&q), at, pal().text, DT_LEFT),
        None => text(dc, t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук"), at, pal().dim, DT_LEFT),
    }
    SelectObject(dc, f_glyph);
}

/// The gear, Search, Task View and Recycle Bin; `cell(start, len)` is a button's rectangle along the bar.
pub(crate) unsafe fn paint_lead(dc: HDC, l: &Layout, hot: i32, f_glyph: HFONT, cell: impl Fn(i32, i32) -> RECT) {
    let all = [
        (GEAR, gear_on_bar().then_some(l.gear_x), sc(GEAR_X.1), "\u{E713}"),
        (SEARCH, l.lead_pos(SEARCH), l.bw, SEARCH_GLYPH),
        (TASKVIEW, l.lead_pos(TASKVIEW), l.bw, "\u{E7C4}"),
        (TRASH, l.lead_pos(TRASH), l.bw, "\u{E74D}"),
    ];
    if let Some(at) = l.lead_pos(TOOLS) {
        // Windows 7 tools dropdown: one chevron next to Start, turned over while its strip is open.
        let rc = cell(at, l.bw);
        let open = fly::is_open(fly::Kind::Tools);
        glow(dc, TOOLS, hot == TOOLS || open, rc, mix(pal().bg, pal().hover, 0.5), pal().hover, sc(8));
        let turn = hv(900_001, open);
        let deg = if at_top() { 180.0 } else { 0.0 } + 180.0 * turn;
        let ink = mix(mix(pal().dim, pal().text, 0.6), pal().accent, turn);
        chevron(dc, (rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2, icon_sc(5), deg, ink);
        SelectObject(dc, f_glyph);
    }
    for (k, at, len, glyph) in all {
        let Some(at) = at else { continue };
        let slots = lead_keys().iter().filter(|&&x| x == k).count() as i32;
        if slots > 1 {
            let rc = cell(at, slots * (l.bw + l.gap) - l.gap);
            glow(dc, k, hot == k, rc, mix(pal().bg, pal().hover, 0.7), pal().hover, sc(16));
            search_field(dc, rc, f_glyph);
            continue;
        }
        let rc = cell(at, len);
        glow(dc, k, hot == k, rc, pal().bg, pal().hover, sc(8));
        lead_icon(dc, glyph, rc, hot == k, f_glyph);
    }
}
