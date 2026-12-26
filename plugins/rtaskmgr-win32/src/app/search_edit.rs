use super::{nwg, wide};
use std::ptr::{null, null_mut};
use winapi::{shared::windef::{HFONT, HWND}, um::winuser::*};
use winrust_common::Lang;

/// Horizontal padding inside the search box: 10 logical px on the left, 34 on the right for the icon, plus edit margins.
pub(crate) const SEARCH_PAD_LOGICAL: f64 = 58.0;
pub(crate) const SEARCH_MIN_LOGICAL: f64 = 160.0;
pub(crate) const SEARCH_MAX_LOGICAL: f64 = 440.0;

pub(crate) fn search_placeholder_for(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "Введите имя, издателя или PID для поиска",
        Lang::En => "Type a name, publisher or PID to search",
        Lang::Ja => "名前、発行元、または PID を入力して検索",
        Lang::Pt => "Digite um nome, editor ou PID para pesquisar",
        Lang::Zh => "输入名称、发布者或 PID 进行搜索",
        Lang::Cs => "Zadejte název, vydavatele nebo PID pro hledání",
        Lang::Es => "Escribe un nombre, editor o PID para buscar",
        Lang::De => "Namen, Herausgeber oder PID zum Suchen eingeben",
        Lang::Fr => "Saisissez un nom, un éditeur ou un PID pour rechercher",
        Lang::Tr => "Aramak için ad, yayıncı veya PID yazın",
        Lang::ZhTw => "輸入名稱、發行者或 PID 以搜尋",
        Lang::Ko => "이름, 게시자 또는 PID를 입력하여 검색",
        Lang::Uk => "Введіть назву, видавця або PID для пошуку",
        Lang::Ar => "اكتب اسمًا أو ناشرًا أو PID للبحث",
        Lang::Pl => "Wpisz nazwę, wydawcę lub PID, aby wyszukać",
    }
}

pub(crate) fn search_short_placeholder_for(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "Поиск…",
        Lang::En => "Search…",
        Lang::Ja => "検索…",
        Lang::Pt => "Pesquisar…",
        Lang::Zh => "搜索…",
        Lang::Cs => "Hledat…",
        Lang::Es => "Buscar…",
        Lang::De => "Suchen…",
        Lang::Fr => "Rechercher…",
        Lang::Tr => "Ara…",
        Lang::ZhTw => "搜尋…",
        Lang::Ko => "검색…",
        Lang::Uk => "Пошук…",
        Lang::Ar => "بحث…",
        Lang::Pl => "Szukaj…",
    }
}

pub(crate) fn search_placeholder() -> &'static str {
    search_placeholder_for(lang!())
}

/// Minimum width of the header search pill (physical px) so the placeholder fits without clipping.
pub(crate) fn search_min_w(placeholder_w: i32, s: f64) -> i32 {
    let px = |v: f64| (v * s).round() as i32;
    (placeholder_w + px(SEARCH_PAD_LOGICAL)).clamp(px(SEARCH_MIN_LOGICAL), px(SEARCH_MAX_LOGICAL))
}

/// Picks the full placeholder when it fits inside the search box, or the short one in very narrow windows so Win32's
/// EDIT cue banner never hard-clips mid-word.
pub(crate) fn search_cue_for_width(box_w: i32, full_w: i32, s: f64, l: Lang) -> &'static str {
    let pad = (SEARCH_PAD_LOGICAL * s).round() as i32;
    if box_w >= full_w + pad { search_placeholder_for(l) } else { search_short_placeholder_for(l) }
}

pub(crate) fn new_search_edit(parent: HWND, cue: &str, font: Option<HFONT>) -> nwg::TextInput {
    // NWG's builder forces WS_BORDER and paints part of the non-client area itself.
    // The header already draws the frame, so create the edit without a border from the start.
    let hwnd = unsafe {
        CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
            0, 0, 0, 0, parent, null_mut(), null_mut(), null_mut())
    };
    assert!(!hwnd.is_null(), "could not create search edit: {}", std::io::Error::last_os_error());

    let mut edit = nwg::TextInput::default();
    edit.handle = nwg::ControlHandle::Hwnd(hwnd);
    if let Some(f) = font {
        unsafe { SendMessageW(hwnd, WM_SETFONT, f as usize, 1) };
    } else {
        edit.set_font(nwg::Font::global_default().as_ref());
    }
    edit.set_placeholder_text(Some(cue));
    edit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Font, Fonts, G, theme};
    use winapi::shared::windef::RECT;
    use winapi::um::wingdi::{CreateBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject};

    const ALL_LANGS: [Lang; 14] = [
        Lang::En, Lang::Ru, Lang::Ja, Lang::Pt, Lang::Zh, Lang::Cs, Lang::Es,
        Lang::De, Lang::Fr, Lang::Tr, Lang::ZhTw, Lang::Ko, Lang::Uk, Lang::Pl,
    ];

    #[test]
    fn search_edit_has_no_frame_and_keeps_native_editing() {
        unsafe {
            let parent = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), 0,
                0, 0, 300, 100, HWND_MESSAGE, null_mut(), null_mut(), null_mut());
            assert!(!parent.is_null());
            let edit = new_search_edit(parent, "Search", None);
            let hwnd = edit.handle.hwnd().unwrap();
            edit.set_size(240, 20);

            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            assert_eq!(style & WS_BORDER, 0);
            let edit_styles = WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL;
            assert_eq!(style & edit_styles, edit_styles);
            assert_eq!(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & (WS_EX_CLIENTEDGE | WS_EX_STATICEDGE), 0);

            let mut client: RECT = std::mem::zeroed();
            let mut window: RECT = std::mem::zeroed();
            assert_ne!(GetClientRect(hwnd, &mut client), 0);
            assert_ne!(GetWindowRect(hwnd, &mut window), 0);
            assert_eq!((client.right, client.bottom), (window.right - window.left, window.bottom - window.top));

            edit.set_text("old");
            SendMessageW(hwnd, u32::from(EM_SETSEL), 0, -1);
            SendMessageW(hwnd, u32::from(EM_REPLACESEL), 1, wide("日本語").as_ptr() as isize);
            assert_eq!(edit.text(), "日本語");
            assert_ne!(SendMessageW(hwnd, WM_UNDO, 0, 0), 0);
            assert_eq!(edit.text(), "old");

            drop(edit);
            DestroyWindow(parent);
        }
    }

    #[test]
    fn all_locale_placeholders_fit_within_reserved_width_across_dpi_scales() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let fonts = Fonts::new(scale);
            unsafe {
                let dc = CreateCompatibleDC(null_mut());
                let bmp = CreateBitmap(16, 16, 1, 32, null_mut());
                let old = SelectObject(dc, bmp as _);
                let g = G { dc, seen: std::ptr::null_mut(), s: scale, th: theme(true), fonts: &fonts };
                let pad = (SEARCH_PAD_LOGICAL * scale).round() as i32;
                for l in ALL_LANGS {
                    let full = search_placeholder_for(l);
                    let short = search_short_placeholder_for(l);
                    let fw = g.text_w(full, Font::Ui);
                    let sw = g.text_w(short, Font::Ui);
                    let reserved = search_min_w(fw, scale);
                    assert!(reserved >= fw + pad, "{l:?} @ {scale}x: reserved {reserved} < needed {}", fw + pad);
                    assert_eq!(search_cue_for_width(reserved, fw, scale, l), full);
                    // Narrow window falls back cleanly to the short placeholder, which always fits the minimum box.
                    let min_box = (SEARCH_MIN_LOGICAL * scale).round() as i32;
                    assert!(min_box >= sw + pad, "{l:?} short cue @ {scale}x: {min_box} < {}", sw + pad);
                    assert_eq!(search_cue_for_width(min_box, fw, scale, l), short);
                }
                SelectObject(dc, old);
                DeleteObject(bmp as _);
                DeleteDC(dc);
            }
        }
    }
}
