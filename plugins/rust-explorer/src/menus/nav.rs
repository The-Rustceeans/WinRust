//! Left navigation pane context menu and Quick access pin persistence helpers.
use super::{cmd_label, copy_path_label, more_label, open_cmd, open_label, open_tab_label, open_term, path_text, properties_label, term_label, wt};
use crate::*;

pub(crate) fn edit_pin(h: HWND, path: &Path, action: pins::Action) {
    pins_saved(h, ui::save_pin(path, action), matches!(action, pins::Action::Pin));
}

/// A Quick access pin dragged to place `to` of the list without it.
pub(crate) fn move_pin(h: HWND, path: &Path, to: usize) {
    pins_saved(h, ui::save_pin_place(path, to), false);
}

/// After a change of the Quick access list: this pane and every other window show the new list, or the error.
/// A folder just pinned to a folded Quick access unfolds it, so the new pin is seen.
fn pins_saved(h: HWND, saved: std::io::Result<()>, unfold: bool) {
    if let Err(e) = saved {
        warn(h, &tf!("Не удалось сохранить быстрый доступ: {}", "Couldn't save Quick access: {}", ar: "تعذر حفظ الوصول السريع: {}", ja: "クイック アクセスを保存できませんでした: {}", pt: "Não foi possível salvar o Acesso rápido: {}", zh: "无法保存快速访问：{}", es: "No se pudo guardar Acceso rápido: {}", tw: "無法儲存快速存取：{}", uk: "Не вдалося зберегти швидкий доступ: {}", fr: "Impossible d’enregistrer l’Accès rapide : {}", de: "Der Schnellzugriff konnte nicht gespeichert werden: {}", tr: "Hızlı erişim kaydedilemedi: {}", pl: "Nie udało się zapisać Szybkiego dostępu: {}", e));
        return;
    }
    if unfold && ui::section_folded(ui::Section::Quick) {
        ui::set_section_folded(ui::Section::Quick, false);
        ui::nav_refresh();
    } else {
        ui::nav_refresh_pins();
    }
    jump_list::refresh();
    let message = pins::changed_msg();
    if message != 0 { unsafe { PostMessageW(HWND_BROADCAST, message, h as usize, 0); } }
}

/// The short menu for a row of the left pane: WinRust's own, so it shows at once; the Shell's long menu is one click away.
/// Returns the picked id (0: none).
fn quick_nav_menu(h: HWND, path: &Path, pinned: bool, onedrive: Option<(u32, &str)>, at: POINT) -> u32 {
    let real = path.is_absolute(); // no This PC / Recycle Bin: those have no folder of their own
    unsafe {
        let m = CreatePopupMenu();
        let add = |id: u32, glyph: &'static str, label: &str| menu::item(m, id as usize, glyph, label, false);
        add(MENU_OPEN, "\u{E8E5}", open_label());
        if real && !desk() { add(MENU_OPEN_TAB, "\u{E8A9}", open_tab_label()); }
        if pinned { add(MENU_PIN, "\u{E718}", pins::Action::Unpin.label()); }
        if let Some((id, label)) = onedrive { add(id, "\u{E753}", label); }
        let _spots = real.then(|| labels::append(m, path));
        menu::sep(m);
        if real {
            add(MENU_COPY_PATH, "\u{E71B}", copy_path_label());
            if wt().is_some() { add(MENU_TERM, "\u{E756}", term_label()); } else { add(MENU_CMD, "\u{E756}", cmd_label()); }
            add(MENU_PROPERTIES, "\u{E946}", properties_label());
        }
        menu::sep(m);
        add(MENU_MORE, "\u{E712}", more_label());
        menu::track_at(h, m, Some(at)) as u32
    }
}

/// The Shell's own long menu for a row of the left pane (Shift, "Show more options", or a disconnected pin).
fn shell_nav_menu(h: HWND, path: &Path, pinned: bool, onedrive: Option<(u32, &str)>, at: POINT) -> windows::core::Result<sh::MenuChoice> {
    let paths = [path.to_path_buf()];
    let mut extra = vec![];
    if pinned { extra.push((MENU_PIN, pins::Action::Unpin.label())); }
    extra.extend(onedrive);
    if path.is_absolute() { extra.push((MENU_LABEL, labels::menu_label())); }
    sh::show(h, &paths, &extra, (!extra.is_empty()).then_some(at), false)
}

fn open_nav(h: HWND, path: &Path) {
    if is_bin(path) { unsafe { activate(h, path.to_path_buf(), true) }; }
    else { go(h, path.to_path_buf()); }
}

pub(crate) fn nav_menu(h: HWND, path: PathBuf, pinned_row: bool, row: usize, at: POINT) {
    if sh::is_portable(&path) { return; }
    // the fixed OneDrive row can be hidden; Home's menu brings it back
    let onedrive = if !pinned_row && !ui::onedrive_hidden() && ui::onedrive().is_some_and(|p| p == path) {
        Some((MENU_HIDE_ONEDRIVE, t!("Скрыть из быстрого доступа", "Hide from Quick access", ar: "إخفاء من الوصول السريع", ja: "クイック アクセスから非表示にする", pt: "Ocultar do Acesso rápido", zh: "从快速访问中隐藏", es: "Ocultar de Acceso rápido", de: "Aus Schnellzugriff ausblenden", fr: "Masquer de l’accès rapide", tr: "Hızlı erişimden gizle", tw: "從快速存取隱藏", uk: "Приховати зі швидкого доступу", pl: "Ukryj w Szybkim dostępie")))
    } else if row == ui::HOME_ROW && ui::onedrive_hidden() && ui::onedrive().is_some() {
        Some((MENU_SHOW_ONEDRIVE, t!("Показать OneDrive в быстром доступе", "Show OneDrive in Quick access", ar: "إظهار OneDrive في الوصول السريع", ja: "OneDrive をクイック アクセスに表示する", pt: "Mostrar o OneDrive no Acesso rápido", zh: "在快速访问中显示 OneDrive", es: "Mostrar OneDrive en Acceso rápido", de: "OneDrive im Schnellzugriff anzeigen", fr: "Afficher OneDrive dans l’accès rapide", tr: "OneDrive’ı hızlı erişimde göster", tw: "在快速存取中顯示 OneDrive", uk: "Показати OneDrive у швидкому доступі", pl: "Pokaż OneDrive w Szybkim dostępie")))
    } else { None };
    // Windows' menu waits for every extension it has. Ours shows at once; Shift asks the Shell for its extended verbs.
    // The full menu at once (#1425) is for real folders: the Shell may have none for the other rows.
    let picked = if unsafe { GetKeyState(0x10) } < 0 || (path.is_absolute() && full_menu_marker().exists()) {
        shell_nav_menu(h, &path, pinned_row, onedrive, at)
    } else {
        match quick_nav_menu(h, &path, pinned_row, onedrive, at) {
            0 => return,
            MENU_MORE => shell_nav_menu(h, &path, pinned_row, onedrive, at),
            id => Ok(sh::MenuChoice::Custom(id)),
        }
    };
    match picked {
        Ok(sh::MenuChoice::Custom(MENU_OPEN)) => open_nav(h, &path),
        Ok(sh::MenuChoice::Custom(MENU_OPEN_TAB)) => tab_open(path.clone()),
        Ok(sh::MenuChoice::Custom(MENU_LABEL)) => labels::ask(h, &path, Some(at)),
        Ok(sh::MenuChoice::Custom(id)) if labels::is_color(id) => labels::pick(h, &path, id),
        Ok(sh::MenuChoice::Custom(MENU_PIN)) => edit_pin(h, &path, pins::Action::Unpin),
        Ok(sh::MenuChoice::Custom(c @ (MENU_HIDE_ONEDRIVE | MENU_SHOW_ONEDRIVE))) => {
            if let Err(e) = ui::set_onedrive_hidden(c == MENU_HIDE_ONEDRIVE) {
                warn(h, &tf!("Не удалось сохранить быстрый доступ: {}", "Couldn't save Quick access: {}", ar: "تعذر حفظ الوصول السريع: {}", ja: "クイック アクセスを保存できませんでした: {}", pt: "Não foi possível salvar o Acesso rápido: {}", zh: "无法保存快速访问：{}", es: "No se pudo guardar Acceso rápido: {}", tw: "無法儲存快速存取：{}", uk: "Не вдалося зберегти швидкий доступ: {}", fr: "Impossible d’enregistrer l’Accès rapide : {}", de: "Der Schnellzugriff konnte nicht gespeichert werden: {}", tr: "Hızlı erişim kaydedilemedi: {}", pl: "Nie udało się zapisać Szybkiego dostępu: {}", e));
            }
            let message = pins::changed_msg(); // other windows rebuild their pane now, not only when activated
            if message != 0 { unsafe { PostMessageW(HWND_BROADCAST, message, h as usize, 0); } }
        }
        Ok(sh::MenuChoice::Custom(MENU_COPY_PATH)) => if let Err(e) = sh::clip_text(h, &path_text(std::slice::from_ref(&path))) { warn(h, &e.message()) },
        Ok(sh::MenuChoice::Custom(MENU_TERM)) => open_term(h, &path),
        Ok(sh::MenuChoice::Custom(MENU_CMD)) => open_cmd(&path),
        Ok(sh::MenuChoice::Custom(MENU_PROPERTIES)) => properties(&path),
        Ok(_) => ui::nav_refresh(), // e.g. a drive was ejected
        Err(_) if pinned_row => unsafe {
            // The Shell may not have a menu for a disconnected folder. Its shortcut can still be removed.
            let menu = CreatePopupMenu();
            AppendMenuW(menu, MF_STRING, MENU_PIN as usize, w(pins::Action::Unpin.label()).as_ptr());
            let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, h, ptr::null());
            DestroyMenu(menu);
            if picked == MENU_PIN as i32 { edit_pin(h, &path, pins::Action::Unpin); }
        },
        _ => {}
    }
}
