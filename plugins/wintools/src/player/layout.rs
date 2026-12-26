use super::media::{open_all, open_row, step, toggle};
use super::state::*;
use crate::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{style, t};

pub(super) fn fullscreen(h: HWND, on: bool) {
    use windows_sys::Win32::Graphics::Gdi::*;
    if on == FULL.get().is_some() {
        return;
    }
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        if on {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            let mut m: MONITORINFO = std::mem::zeroed();
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
            FULL.set(Some(r));
            SetWindowLongPtrW(h, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW as isize));
            let s = m.rcMonitor;
            SetWindowPos(h, HWND_TOP, s.left, s.top, s.right - s.left, s.bottom - s.top, SWP_FRAMECHANGED);
        } else if let Some(r) = FULL.take() {
            SetWindowLongPtrW(h, GWL_STYLE, style | WS_OVERLAPPEDWINDOW as isize);
            SetWindowPos(h, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOZORDER);
        }
    }
    layout(h);
}

pub(super) fn layout(h: HWND) {
    let screen = SCREEN_HWND.get() as HWND;
    if screen.is_null() {
        return;
    }
    let (cx, cy) = client(h);
    let full = FULL.get().is_some();
    let has_subs = !SUBS.with_borrow(Vec::is_empty);
    let list_shown = LIST_SHOWN.get() && !full;
    let sq = style::style().square();
    let pad = px(14);
    let mut g = EMPTY_GEOM;
    g.full = full;
    g.list_shown = list_shown;
    if full {
        let subs_h = if has_subs { px(110) } else { 0 };
        g.screen = r(0, 0, cx, cy - subs_h);
        g.subs = r(0, cy - subs_h, cx, cy);
    } else {
        let bar_h = px(38);
        g.bar = r(0, 0, cx, bar_h);
        unsafe {
            let dc = GetDC(h);
            let f = draw::Font::new(theme::ui_face(), 9, 400);
            let mut x = px(8);
            let (my, mh) = (px(6), px(26));
            for i in 0..g.menu.len() {
                let tw = TITLES.with_borrow(|v| v.get(i).map(|s| draw::width(dc, s, &f)).unwrap_or(0));
                let w = tw + px(24);
                g.menu[i] = r(x, my, x + w, my + mh);
                x += w + px(2);
            }
            ReleaseDC(h, dc);
        }
        let row_h = px(52);
        let row_top = cy - pad - row_h;
        let row_mid = row_top + row_h / 2;
        let seek_top = row_top - px(6) - px(26);
        let content_bottom = seek_top - px(8);
        let content_top = bar_h + px(4);
        let screen_right = if list_shown { cx - pad - px(264) - px(12) } else { cx - pad };
        let subs_h = if has_subs { px(56) } else { 0 };
        let screen_bottom = content_bottom - subs_h;
        g.screen = r(pad, content_top, screen_right.max(pad + px(80)), screen_bottom.max(content_top + px(60)));
        g.subs = r(pad, g.screen.bottom, screen_right.max(pad + px(80)), g.screen.bottom + subs_h);
        g.playlist = r(cx - pad - px(264), content_top, cx - pad, content_bottom);
        g.seek = r(pad, seek_top, cx - pad, seek_top + px(26));
        g.open_btn = r(pad, row_mid - px(19), pad + px(118), row_mid + px(19));
        // the transport sits in the middle of the window
        let mid = cx / 2;
        g.play_btn = r(mid - px(24), row_mid - px(24), mid + px(24), row_mid + px(24));
        g.prev_btn = r(g.play_btn.left - px(8) - px(38), row_mid - px(19), g.play_btn.left - px(8), row_mid + px(19));
        g.next_btn = r(g.play_btn.right + px(8), row_mid - px(19), g.play_btn.right + px(8) + px(38), row_mid + px(19));
        // right end: time, then volume
        g.time = r(cx - pad - px(112), row_top, cx - pad, row_top + row_h);
        let vol_right = g.time.left - px(10);
        g.vol = r(vol_right - px(92), row_mid - px(12), vol_right, row_mid + px(12));
        g.vol_icon = r(g.vol.left - px(6) - px(26), row_mid - px(14), g.vol.left - px(6), row_mid + px(14));
    }
    if list_shown {
        let top = g.playlist.top + px(45);
        g.visible = (((g.playlist.bottom - px(6) - top) / px(32)).max(0)) as usize;
        let count = LIST.with_borrow(Vec::len);
        let cur = CURRENT.get();
        let vis = g.visible;
        UI.with_borrow_mut(|u| {
            if let Some(i) = cur {
                if i < u.scroll {
                    u.scroll = i;
                } else if vis > 0 && i >= u.scroll + vis {
                    u.scroll = i + 1 - vis;
                }
            }
            u.scroll = u.scroll.min(count.saturating_sub(vis));
        });
    }
    GEOM.with_borrow_mut(|x| *x = g);
    place(screen, g.screen.left, g.screen.top, g.screen.right - g.screen.left, g.screen.bottom - g.screen.top);
    // rounded picture corners on the modern styles (the screen window itself is clipped to the region)
    let rad = if g.full || sq { 0 } else { px(16) };
    unsafe {
        let rgn = if rad > 0 && g.screen.right > g.screen.left && g.screen.bottom > g.screen.top {
            CreateRoundRectRgn(0, 0, g.screen.right - g.screen.left + 1, g.screen.bottom - g.screen.top + 1, rad, rad)
        } else {
            std::ptr::null_mut()
        };
        SetWindowRgn(screen, rgn, 1);
    }
    if let Some(p) = player() {
        unsafe {
            let _ = p.UpdateVideo();
        }
    }
    redraw(h);
    redraw(screen);
}


pub(super) fn hit(g: &Geom, x: i32, y: i32) -> Part {
    if g.full {
        return Part::None;
    }
    let pt = (x, y);
    if y < g.bar.bottom {
        for i in 0..g.menu.len() {
            if draw::inside(&g.menu[i], pt) {
                return Part::Menu(i);
            }
        }
    }
    if draw::inside(&g.play_btn, pt) {
        return Part::Play;
    }
    if draw::inside(&g.prev_btn, pt) {
        return Part::Prev;
    }
    if draw::inside(&g.next_btn, pt) {
        return Part::Next;
    }
    if draw::inside(&g.open_btn, pt) {
        return Part::Open;
    }
    if draw::inside(&g.seek, pt) {
        return Part::Seek;
    }
    if draw::inside(&g.vol, pt) {
        return Part::Volume;
    }
    if draw::inside(&g.vol_icon, pt) {
        return Part::Speaker;
    }
    if g.list_shown && draw::inside(&g.playlist, pt) {
        let top = g.playlist.top + px(45);
        if y >= top {
            let idx = ((y - top) / px(32)) as usize;
            if idx < g.visible {
                let i = UI.with_borrow(|u| u.scroll) + idx;
                if i < LIST.with_borrow(Vec::len) {
                    return Part::Row(i);
                }
            }
        }
    }
    Part::None
}

/// The drop-downs of the top bar; drawn by theme.rs like the old native menu items.
pub(super) fn make_menus() {
    let defs: Vec<(String, Vec<(usize, String)>)> = vec![
        (t!("Файл", "File", tw: "檔案", uk: "Файл", ar: "ملف", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya", it: "File").to_string(), vec![(3, t!("Открыть…\tCtrl+O", "Open…\tCtrl+O", tw: "開啟…\tCtrl+O", uk: "Відкрити…\tCtrl+O", ar: "فتح…\tCtrl+O", es: "Abrir…\tCtrl+O", fr: "Ouvrir…\tCtrl+O", de: "Öffnen…\tStrg+O", tr: "Aç…\tCtrl+O", it: "Apri…\tCtrl+O").to_string()), (20, t!("Сохранить список…", "Save playlist…", tw: "儲存播放清單…", uk: "Зберегти список відтворення…", ar: "حفظ قائمة التشغيل…", es: "Guardar lista de reproducción…", fr: "Enregistrer la liste…", de: "Wiedergabeliste speichern…", tr: "Oynatma listesini kaydet…", it: "Salva playlist…").to_string())]),
        (t!("Вид", "View", tw: "檢視", uk: "Вигляд", ar: "عرض", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm", it: "Visualizza").to_string(), vec![(21, t!("Во весь экран\tF11", "Full screen\tF11", tw: "全螢幕\tF11", uk: "На весь екран\tF11", ar: "ملء الشاشة\tF11", es: "Pantalla completa\tF11", fr: "Plein écran\tF11", de: "Vollbild\tF11", tr: "Tam ekran\tF11", it: "Schermo intero\tF11").to_string()), (22, t!("Список воспроизведения\tL", "Playlist\tL", tw: "播放清單\tL", uk: "Список відтворення\tL", ar: "قائمة التشغيل\tL", es: "Lista de reproducción\tL", fr: "Liste de lecture\tL", de: "Wiedergabeliste\tL", tr: "Oynatma listesi\tL", it: "Playlist\tL").to_string())]),
        (t!("Скорость", "Speed", ar: "السرعة", tw: "速度", uk: "Швидкість", es: "Velocidad", fr: "Vitesse", de: "Geschwindigkeit", tr: "Hız", it: "Velocità").to_string(), vec![(30, "0.5×".to_string()), (31, "0.75×".to_string()), (32, "1×".to_string()), (33, "1.25×".to_string()), (34, "1.5×".to_string()), (35, "2×".to_string())]),
        (t!("Повтор", "Repeat", ar: "تكرار", ja: "リピート", pt: "Repetir", zh: "重复", es: "Repetir", de: "Wiederholen", fr: "Répéter", tr: "Yinele", tw: "重複播放", uk: "Повтор", it: "Ripeti").to_string(), vec![(50, t!("Выкл.", "Off", ar: "إيقاف", tw: "關閉", uk: "Вимк.", es: "Desactivado", fr: "Désactivé", de: "Aus", tr: "Kapalı", it: "Disattivato").to_string()), (51, t!("Этот файл", "This file", ar: "هذا الملف", ja: "このファイル", pt: "Este arquivo", zh: "此文件", es: "Este archivo", de: "Diese Datei", fr: "Ce fichier", tr: "Bu dosya", tw: "此檔案", uk: "Цей файл", it: "Questo file").to_string()), (52, t!("Весь список", "The whole list", ar: "القائمة كلها", ja: "リスト全体", pt: "A lista inteira", zh: "整个列表", es: "Toda la lista", de: "Die ganze Liste", fr: "Toute la liste", tr: "Tüm liste", tw: "整個清單", uk: "Увесь список", it: "Tutto l'elenco").to_string())]),
        (t!("Субтитры", "Subtitles", tw: "字幕", uk: "Субтитри", ar: "الترجمة المرئية", es: "Subtítulos", fr: "Sous-titres", de: "Untertitel", tr: "Altyazılar", it: "Sottotitoli").to_string(), vec![(23, t!("Загрузить .srt…", "Load .srt…", tw: "載入 .srt…", uk: "Завантажити .srt…", ar: "تحميل .srt…", es: "Cargar .srt…", fr: "Charger un .srt…", de: ".srt laden…", tr: ".srt yükle…", it: "Carica .srt…").to_string()), (24, t!("Выключить", "Off", tw: "關閉", uk: "Вимкнути", ar: "إيقاف", es: "Desactivado", fr: "Désactivés", de: "Aus", tr: "Kapalı", it: "Disattivati").to_string())]),
    ];
    unsafe {
        for (title, sub) in defs {
            let m = CreatePopupMenu();
            for (id, label) in sub {
                let kind = MF_OWNERDRAW | if id == 0 { MF_SEPARATOR } else { 0 };
                AppendMenuW(m, kind, id, theme::add_menu_label(&label) as *const u16);
            }
            if [30, 50].iter().any(|&id| GetMenuState(m, id, MF_BYCOMMAND) != u32::MAX) {
                theme::mark_checkable_menu(m); // the speeds and Repeat
            }
            MENUS.with_borrow_mut(|v| v.push(m as isize));
            TITLES.with_borrow_mut(|v| v.push(title));
        }
    }
}

pub(super) fn open_menu(h: HWND, i: usize) {
    let g = geom();
    let rc = g.menu[i];
    let mut pt = POINT { x: rc.left, y: rc.bottom + px(2) };
    unsafe { ClientToScreen(h, &mut pt) };
    let m = MENUS.with_borrow(|v| v.get(i).copied().unwrap_or(0)) as HMENU;
    if m.is_null() {
        return;
    }
    UI.with_borrow_mut(|u| u.open = Some(i));
    redraw(h);
    for (i, &rate) in RATES.iter().enumerate() {
        let mark = if rate == RATE.get() { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(m, 30 + i as u32, MF_BYCOMMAND | mark) }; // the other menus have no such command
    }
    for (id, repeat) in REPEATS {
        let mark = if repeat == REPEAT.get() { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(m, id as u32, MF_BYCOMMAND | mark) };
    }
    theme::menu_bg(m);
    let cmd = unsafe { TrackPopupMenu(m, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, h, std::ptr::null()) };
    UI.with_borrow_mut(|u| u.open = None);
    redraw(h);
    if cmd != 0 {
        unsafe { PostMessageW(h, WM_COMMAND, cmd as usize, 0) };
    }
}

pub(super) fn activate(h: HWND, part: Part) {
    match part {
        Part::Menu(i) => open_menu(h, i),
        Part::Open => {
            if let Some(p) = open_file(h, FILTER) {
                open_all(h, vec![p]);
            }
        }
        Part::Prev => step(h, -1),
        Part::Play => toggle(h),
        Part::Next => step(h, 1),
        Part::Speaker => {
            mute();
            redraw(h);
        }
        Part::Row(i) => open_row(h, i),
        _ => {}
    }
}

