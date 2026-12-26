//! Win+. / Win+; without Explorer (#581): borderless Windows 11 Fluent emoji & symbol picker.
//! Captures the foreground window, anchors near the caret (falling back to cursor), and injects the picked
//! UTF-16 code units via `SendInput(KEYEVENTF_UNICODE)` without touching the clipboard.
use super::*;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, FillRect, HBITMAP, SelectObject,
};

#[path = "emoji_data.rs"]
mod emoji_data;
use emoji_data::EMOJIS;
#[path = "emoji_tw.rs"]
mod emoji_tw;
use emoji_tw::{EMOJIS_TW, SYMBOLS_TW};

mod font;
mod input;
mod keys;
mod recent;
mod state;
mod symbols;
use state::*;
use symbols::SYMBOLS;
pub use keys::{forward_key, is_open, wants_key};
pub use state::{close_picker as close, show};

fn labels_tw(sym_mode: bool) -> &'static [(&'static str, &'static str, &'static str)] {
    if sym_mode { SYMBOLS_TW } else { EMOJIS_TW }
}

const W_DP: i32 = 340;
const H_DP: i32 = 428;
const COLS: usize = 7;
const MRU_CAP: usize = 14;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub ch: &'static str,
    pub name: &'static str,
    pub kw: &'static str,
    pub cat: u8,
}

const CATS: [(&str, &str); 10] = [
    ("🕘", "Most recently used"),
    ("😀", "Smileys & emotion"),
    ("👍", "People & body"),
    ("🦊", "Animals & nature"),
    ("🍕", "Food & drink"),
    ("🚀", "Travel & places"),
    ("⚽", "Activities"),
    ("💻", "Objects"),
    ("✨", "Symbols"),
    ("🏁", "Flags"),
];


unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hw, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hw, &mut rc);
    let (w, h) = (rc.right, rc.bottom);

    let mem = CreateCompatibleDC(hdc);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bmp: HBITMAP = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let ob = SelectObject(mem, bmp as _);
    SetBkMode(mem, TRANSPARENT as i32);

    let p = pal();
    let bg_br = CreateSolidBrush(p.bg);
    FillRect(mem, &rc, bg_br);
    DeleteObject(bg_br as _);

    let f_ui = make_font(sc(12), ui_face(), 400);
    let f_sec = make_font(sc(11), ui_face(), 600);
    let f_sym = make_font(sc(16), ui_face(), 500);
    let f_emoji = make_font(sc(20), "Segoe UI Emoji", 400);
    let f_tab = make_font(sc(14), "Segoe UI Emoji", 400);

    HITS.with_borrow_mut(|v| v.clear());
    let push_hit = |r: RECT, hit: Hit| {
        HITS.with_borrow_mut(|v| v.push((r, hit)));
    };

    let hov = HOVER.get();
    let sym_mode = SYM_MODE.get();
    let cat = CAT.get();
    let sel = SEL.get();
    let scroll = SCROLL.get();

    // Drag grip pill + Close button
    let grip = RECT { left: (w - sc(36)) / 2, top: sc(8), right: (w + sc(36)) / 2, bottom: sc(12) };
    fill(mem, grip, mix(p.bg, p.dim, 0.55), sc(4));
    push_hit(RECT { left: 0, top: 0, right: w - sc(36), bottom: sc(20) }, Hit::Grip);

    let close_r = RECT { left: w - sc(32), top: sc(6), right: w - sc(8), bottom: sc(28) };
    if hov == Some(Hit::Close) {
        fill(mem, close_r, p.hover, sc(6));
    }
    SelectObject(mem, f_ui as _);
    text(mem, "✕", close_r, p.dim, DT_CENTER);
    push_hit(close_r, Hit::Close);

    let mut color_draws: Vec<(&str, RECT, bool, u32)> = Vec::new();

    // Mode tabs: Emoji (color icon via Direct2D) / Symbols
    let tab_y = sc(24);
    let tab_h = sc(28);
    let tab_w = sc(92);
    let t1 = RECT { left: w / 2 - tab_w - sc(4), top: tab_y, right: w / 2 - sc(4), bottom: tab_y + tab_h };
    let t2 = RECT { left: w / 2 + sc(4), top: tab_y, right: w / 2 + tab_w + sc(4), bottom: tab_y + tab_h };
    for (r, is_sym) in [(t1, false), (t2, true)] {
        let active = sym_mode == is_sym;
        let col = if active { p.text } else { p.dim };
        if hov == Some(Hit::Mode(is_sym)) {
            fill(mem, r, p.hover, sc(6));
        }
        SelectObject(mem, f_ui as _);
        if !is_sym {
            let icon_r = RECT { left: r.left + sc(14), top: r.top, right: r.left + sc(34), bottom: r.bottom - sc(2) };
            let txt_r = RECT { left: r.left + sc(36), top: r.top, right: r.right - sc(8), bottom: r.bottom - sc(2) };
            color_draws.push(("😊", icon_r, true, col));
            text(mem, t!("Эмодзи", "Emoji", ar: "رموز تعبيرية", zh: "表情", es: "Emoji", tw: "表情符號", uk: "Емодзі", it: "Emoji"), txt_r, col, DT_LEFT);
        } else {
            text(mem, t!("Ω  Символы", "Ω  Symbols", ar: "Ω  الرموز", zh: "Ω  符号", es: "Ω  Símbolos", tw: "Ω  符號", uk: "Ω  Символи", fr: "Ω  Symboles", de: "Ω  Symbole", tr: "Ω  Simgeler", it: "Ω  Simboli"), r, col, DT_CENTER);
        }
        if active {
            let pill = RECT { left: (r.left + r.right) / 2 - sc(10), top: r.bottom - sc(3), right: (r.left + r.right) / 2 + sc(10), bottom: r.bottom };
            fill(mem, pill, p.accent, sc(3));
        }
        push_hit(r, Hit::Mode(is_sym));
    }

    // WinUI 3 Search Box (subtle hairline + 2px accent bottom stroke + caret/selection)
    let sr = RECT { left: sc(12), top: sc(58), right: w - sc(12), bottom: sc(88) };
    fill(mem, sr, mix(p.bg, p.text, 0.06), sc(6));
    let accent_line = RECT { left: sr.left + sc(2), top: sr.bottom - sc(2), right: sr.right - sc(2), bottom: sr.bottom };
    fill(mem, accent_line, p.accent, sc(2));
    push_hit(sr, Hit::Search);
    SelectObject(mem, f_ui as _);
    let sel_all = SEL_ALL.get();
    QUERY.with_borrow(|q| {
        let txt_r = RECT { left: sr.left + sc(10), top: sr.top, right: sr.right - sc(28), bottom: sr.bottom - sc(2) };
        let caret_top = sr.top + sc(6);
        let caret_bot = sr.bottom - sc(7);
        if q.is_empty() {
            let ph = if sym_mode { t!("Поиск символов", "Search symbols", ar: "البحث في الرموز", zh: "搜索符号", es: "Buscar símbolos", tw: "搜尋符號", uk: "Пошук символів", fr: "Rechercher un symbole", de: "Symbole suchen", tr: "Simge ara", it: "Cerca simboli") } else { t!("Поиск эмодзи", "Search emoji", ar: "البحث في الرموز التعبيرية", zh: "搜索表情", es: "Buscar emoji", tw: "搜尋表情符號", uk: "Пошук емодзі", fr: "Rechercher un emoji", de: "Emoji suchen", tr: "Emoji ara", it: "Cerca emoji") };
            text(mem, ph, txt_r, p.dim, DT_LEFT);
            fill(mem, RECT { left: txt_r.left, top: caret_top, right: txt_r.left + sc(1).max(1), bottom: caret_bot }, p.text, 0);
        } else {
            let tw = text_size(mem, f_ui, q).0.min((txt_r.right - txt_r.left).max(0));
            if sel_all {
                fill(mem, RECT { left: txt_r.left - sc(1), top: caret_top - sc(1), right: txt_r.left + tw + sc(1), bottom: caret_bot + sc(1) }, mix(p.bg, p.accent, 0.45), sc(3));
            }
            text(mem, q, txt_r, p.text, DT_LEFT);
            if !sel_all {
                let cx = (txt_r.left + tw + sc(1)).min(txt_r.right - sc(1));
                fill(mem, RECT { left: cx, top: caret_top, right: cx + sc(1).max(1), bottom: caret_bot }, p.text, 0);
            }
        }
    });
    text(mem, "⌕", RECT { left: sr.right - sc(24), top: sr.top, right: sr.right - sc(6), bottom: sr.bottom }, p.dim, DT_CENTER);

    // Content area
    let mut y = sc(98);
    let status_h = sc(20);
    let strip_top = if sym_mode { h } else { h - sc(40) };
    let footer_top = strip_top - status_h;
    let pad_x = sc(12);
    let cell_w = (w - pad_x * 2) / COLS as i32;
    let cell_h = sc(38);
    let query_empty = QUERY.with_borrow(|q| q.is_empty());

    if !sym_mode && query_empty && cat != 0 {
        SelectObject(mem, f_sec as _);
        text(mem, t!("Недавно использованные", "Most recently used", ar: "الأحدث استخدامًا", zh: "最近使用", es: "Usados recientemente", tw: "最近使用", uk: "Нещодавно використані", fr: "Utilisés récemment", de: "Zuletzt verwendet", tr: "Son kullanılanlar", it: "Usati di recente"), RECT { left: pad_x + sc(4), top: y, right: w - pad_x, bottom: y + sc(18) }, p.dim, DT_LEFT);
        y += sc(20);
        MRU.with_borrow(|mru| {
            for (i, ch) in mru.iter().take(COLS).enumerate() {
                let cx = pad_x + i as i32 * cell_w;
                let cr = RECT { left: cx, top: y, right: cx + cell_w, bottom: y + cell_h };
                if hov == Some(Hit::Quick(i)) {
                    fill(mem, cr, p.hover, sc(6));
                }
                color_draws.push((ch, cr, false, p.text));
                push_hit(cr, Hit::Quick(i));
            }
        });
        y += cell_h + sc(8);
    }

    let sec_title = if !query_empty {
        t!("Результаты поиска", "Search results", ar: "نتائج البحث", zh: "搜索结果", es: "Resultados de la búsqueda", tw: "搜尋結果", uk: "Результати пошуку", fr: "Résultats de la recherche", de: "Suchergebnisse", tr: "Arama sonuçları", it: "Risultati della ricerca")
    } else if sym_mode {
        t!("Общая пунктуация и символы", "General punctuation & symbols", ar: "علامات الترقيم والرموز العامة", zh: "常用标点与符号", es: "Puntuación y símbolos generales", tw: "常用標點與符號", uk: "Загальна пунктуація та символи", fr: "Ponctuation générale et symboles", de: "Allgemeine Satzzeichen und Symbole", tr: "Genel noktalama ve simgeler", it: "Punteggiatura generale e simboli")
    } else {
        let category = CATS[cat as usize].1;
        winrust_common::tables::extra(category, category)
    };
    SelectObject(mem, f_sec as _);
    text(mem, sec_title, RECT { left: pad_x + sc(4), top: y, right: w - pad_x, bottom: y + sc(18) }, p.dim, DT_LEFT);
    y += sc(20);

    let items = current_items();
    let max_rows = ((footer_top - y) / cell_h).max(1) as usize;
    VISIBLE_ROWS.set(max_rows);
    let start_idx = scroll * COLS;
    SelectObject(mem, if sym_mode { f_sym } else { f_emoji } as _);
    if items.is_empty() {
        SelectObject(mem, f_ui as _);
        text(mem, t!("Ничего не найдено", "No results", ar: "لا توجد نتائج", zh: "未找到匹配项", es: "Sin resultados", tw: "找不到符合的項目", uk: "Немає результатів", fr: "Aucun résultat", de: "Keine Ergebnisse", tr: "Sonuç yok", it: "Nessun risultato"), RECT { left: pad_x, top: y + sc(16), right: w - pad_x, bottom: y + sc(44) }, p.dim, DT_CENTER);
    } else {
        for (slot, ch) in items.iter().skip(start_idx).take(max_rows * COLS).enumerate() {
            let idx = start_idx + slot;
            let row = slot / COLS;
            let col = slot % COLS;
            let cx = pad_x + col as i32 * cell_w;
            let cy = y + row as i32 * cell_h;
            let cr = RECT { left: cx, top: cy, right: cx + cell_w, bottom: cy + cell_h };
            if idx == sel || hov == Some(Hit::Pick(idx)) {
                fill(mem, cr, p.hover, sc(6));
            }
            if sym_mode {
                text(mem, ch, cr, p.text, DT_CENTER);
            } else {
                color_draws.push((ch, cr, false, p.text));
            }
            push_hit(cr, Hit::Pick(idx));
        }
    }

    // Subtle 1-line hovered/selected name readout (especially helpful for Windows 2-letter flag codes)
    let active_ch = match hov {
        Some(Hit::Quick(i)) => MRU.with_borrow(|m| m.get(i).copied()),
        Some(Hit::Pick(i)) => items.get(i).copied(),
        _ => items.get(sel).copied(),
    };
    if let Some(ch) = active_ch {
        let label = entry_name(sym_mode, ch);
        if !label.is_empty() {
            SelectObject(mem, f_sec as _);
            text(mem, label, RECT { left: pad_x + sc(4), top: footer_top, right: w - pad_x, bottom: strip_top }, p.dim, DT_LEFT);
        }
    }

    // Bottom category strip (Emoji mode)
    if !sym_mode {
        let strip = RECT { left: 0, top: strip_top, right: w, bottom: h };
        fill(mem, strip, mix(p.bg, p.text, 0.03), 0);
        let cw = (w - sc(16)) / CATS.len() as i32;
        SelectObject(mem, f_tab as _);
        for (i, (icon, _)) in CATS.iter().enumerate() {
            let ci = i as u8;
            let r = RECT { left: sc(8) + i as i32 * cw, top: strip_top + sc(4), right: sc(8) + (i as i32 + 1) * cw, bottom: h - sc(4) };
            let active = query_empty && cat == ci;
            if hov == Some(Hit::Cat(ci)) {
                fill(mem, r, p.hover, sc(6));
            }
            color_draws.push((icon, r, true, if active { p.text } else { p.dim }));
            if active {
                let pill = RECT { left: (r.left + r.right) / 2 - sc(8), top: r.bottom - sc(3), right: (r.left + r.right) / 2 + sc(8), bottom: r.bottom };
                fill(mem, pill, p.accent, sc(3));
            }
            push_hit(r, Hit::Cat(ci));
        }
    }

    if !draw_color_emojis(mem, &rc, &color_draws) {
        for &(ch, r, is_tab, col) in &color_draws {
            SelectObject(mem, if is_tab { f_tab } else { f_emoji } as _);
            text(mem, ch, r, col, DT_CENTER);
        }
    }

    BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, ob);
    DeleteObject(bmp as _);
    DeleteDC(mem);
    for f in [f_ui, f_sec, f_sym, f_emoji, f_tab] {
        DeleteObject(f as _);
    }
    EndPaint(hw, &ps);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_keywords_and_names() {
        let mru = ["🔥", "👍"];
        let r = filter_items(false, 1, "crab", &mru);
        assert_eq!(r, vec!["🦀"]);
        assert_eq!(filter_items(false, 0, "", &mru), vec!["🔥", "👍"]);
        assert!(filter_items(true, 0, "arrow", &mru).contains(&"→"));
    }

    #[test]
    fn the_words_of_a_search_match_in_any_order() {
        for q in ["red heart", "heart red", "  Red   HEART "] {
            assert_eq!(filter_items(false, 1, q, &[]), vec!["❤\u{FE0F}"], "{q}");
        }
        assert!(filter_items(false, 1, "heart eyes", &[]).contains(&"😍"));
        assert!(filter_items(false, 1, "heart pizza", &[]).is_empty());
    }

    #[test]
    fn traditional_chinese_labels_match_and_keep_english_search() {
        for (items, labels) in [(EMOJIS, EMOJIS_TW), (SYMBOLS, SYMBOLS_TW)] {
            assert_eq!(items.len(), labels.len());
            for (item, label) in items.iter().zip(labels) {
                assert_eq!(item.ch, label.0);
                assert!(!label.1.is_empty());
            }
        }
        assert!(filter_localized(false, 0, "螃蟹", &[], true).contains(&"🦀"));
        assert!(filter_localized(false, 0, "crab", &[], true).contains(&"🦀"));
        assert!(filter_localized(false, 0, "螃蟹", &[], false).is_empty());
        assert!(filter_localized(true, 0, "箭頭", &[], true).contains(&"→"));
    }

    #[test]
    fn mru_dedupes_and_caps() {
        let mut v = vec!["🔥", "👍", "😂"];
        push_mru(&mut v, "👍");
        assert_eq!(v, vec!["👍", "🔥", "😂"]);
        for i in 0..EMOJIS.len().min(20) {
            push_mru(&mut v, EMOJIS[i].ch);
        }
        assert_eq!(v.len(), MRU_CAP);
    }

    #[test]
    fn an_arrow_key_keeps_the_selected_emoji_in_view() {
        // seven to a row, five rows on screen: key, (selection, first row) before and after
        for (key, from, to) in [
            (VK_RIGHT, (34, 0), (35, 1)), // past the last visible row
            (VK_RIGHT, (33, 0), (34, 0)),
            (VK_LEFT, (7, 3), (6, 0)),    // the wheel had scrolled below the selection
            (VK_UP, (42, 0), (35, 1)),    // the wheel had scrolled above it
            (VK_DOWN, (14, 6), (21, 3)),
            (VK_DOWN, (28, 0), (35, 1)),
        ] {
            assert_eq!(arrow(key, from.0, from.1, 5, 200), to, "key {key:#x} from {from:?}");
        }
    }

    #[test]
    fn utf16_inputs_handles_surrogate_pairs() {
        let inputs = utf16_inputs("🦀"); // U+1F980 -> 2 UTF-16 code units -> 4 key events
        assert_eq!(inputs.len(), 4);
        assert_eq!(unsafe { inputs[0].Anonymous.ki.dwFlags }, KEYEVENTF_UNICODE);
        assert_eq!(unsafe { inputs[1].Anonymous.ki.dwFlags }, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
    }

    #[test]
    fn clamp_to_work_area_stays_on_screen() {
        let work = RECT { left: 0, top: 40, right: 1920, bottom: 1080 };
        assert_eq!(clamp_to_work(1850, 900, 340, 412, work), (1572, 660));
        assert_eq!(clamp_to_work(-20, 0, 340, 412, work), (8, 48));
    }
}
