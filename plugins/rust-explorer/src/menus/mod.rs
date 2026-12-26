//! rust-explorer: the context menus and "open terminal here".
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

mod launch;
mod nav;
pub(super) use launch::*;
pub(super) use nav::*;

/// The toolbar's New menu. `at`: the screen point under the button (None: at the pointer).
pub(super) fn new_menu(h: HWND, at: Option<POINT>) {
    unsafe {
        let m = CreatePopupMenu();
        let choices = newfile::populate(m);
        let id = menu::track_at(h, m, at);
        choices.run(h, id);
    }
}

/// The menu for rows inside a zip. They are no shell items, so this is a small menu of our own.
pub(super) fn zip_menu(h: HWND, paths: &[PathBuf], at: Option<POINT>) {
    let id = unsafe {
        let m = CreatePopupMenu();
        let items = [
            (1usize, "\u{E8E5}", t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити", ar: "فتح", pl: "Otwórz")),
            (2, "\u{E8C8}", t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", uk: "Копіювати", ar: "نسخ", pl: "Kopiuj")),
            (3, "\u{E896}", t!("Извлечь сюда", "Extract here", ja: "ここに展開", pt: "Extrair aqui", zh: "解压到此处", es: "Extraer aquí", de: "Hier entpacken", fr: "Extraire ici", tr: "Buraya çıkar", tw: "解壓縮至此處", uk: "Розпакувати сюди", ar: "استخراج هنا", pl: "Wypakuj tutaj")),
        ];
        for (i, glyph, label) in items { menu::item(m, i, glyph, label, false); }
        menu::track_at(h, m, at)
    };
    let Some((arc, names)) = zip_names(paths) else { return };
    match id {
        1 => if let [p] = paths {
            let is_dir = ST.with_borrow(|st| st.rows.iter().any(|r| r.dir && crate::exact::row_path(&st.dir, &r.name) == *p));
            unsafe { activate(h, p.clone(), is_dir) };
        },
        2 => copy_paths(h, paths, false),
        3 => {
            // next to the archive, in a new folder named after it
            let (Some(parent), Some(stem)) = (arc.parent(), arc.file_stem()) else { return };
            let out = jobs::free_name(parent, &stem.to_string_lossy(), true);
            jobs::extract_names(h as isize, arc, names, out);
        }
        _ => {}
    }
}


/// The short menu for the selection: WinRust's own, so it shows at once. `extra` = the items the long menu has on top,
/// their labels are reused here. Returns `(picked_id, share_entries)` (id 0: none).
pub(super) fn quick_menu(h: HWND, paths: &[PathBuf], extra: &[(u32, &str)], shortcut: bool, at: Option<POINT>) -> (u32, Vec<share::ShareEntry>) {
    let single = paths.len() == 1;
    unsafe {
        let m = CreatePopupMenu();
        let add = |id: u32, glyph: &'static str, label: &str| menu::item(m, id as usize, glyph, label, false);
        let reuse = |id: u32, glyph: &'static str| if let Some(&(_, label)) = extra.iter().find(|e| e.0 == id) { add(id, glyph, label) };
        if paths.len() <= MOST || paths.iter().all(|p| p.is_file()) {
            add(MENU_OPEN, "\u{E8E5}", open_label());
        }
        // the short menu lacked what Windows' own offers on programs and scripts (#1376)
        let link_tgt = if single { link_target(&paths[0]) } else { None };
        if let [p] = paths {
            let (run, edit) = script_verbs(p);
            let run = run || link_tgt.as_deref().is_some_and(|t| t.is_file() && script_verbs(t).0);
            if run && p.is_file() {
                add(MENU_RUNAS, "\u{E7EF}", t!("Запуск от имени администратора", "Run as administrator", ar: "تشغيل كمسؤول", ja: "管理者として実行", pt: "Executar como administrador", zh: "以管理员身份运行", es: "Ejecutar como administrador", de: "Als Administrator ausführen", fr: "Exécuter en tant qu’administrateur", tr: "Yönetici olarak çalıştır", tw: "以系統管理員身分執行", ko: "관리자 권한으로 실행", uk: "Запуск від імені адміністратора", pl: "Uruchom jako administrator"));
            }
            if edit && p.is_file() {
                add(MENU_EDIT, "\u{E70F}", t!("Изменить", "Edit", ar: "تحرير", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Modifier", tr: "Düzenle", tw: "編輯", ko: "편집", uk: "Змінити", pl: "Edytuj"));
            }
            if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ps1")) {
                add(MENU_PS_RUN, "\u{E756}", t!("Выполнить с помощью PowerShell", "Run with PowerShell", ar: "تشغيل باستخدام PowerShell", ja: "PowerShell で実行", pt: "Executar com o PowerShell", zh: "使用 PowerShell 运行", cs: "Spustit pomocí PowerShellu", es: "Ejecutar con PowerShell", de: "Mit PowerShell ausführen", fr: "Exécuter avec PowerShell", tr: "PowerShell ile çalıştır", tw: "用 PowerShell 執行", ko: "PowerShell에서 실행", uk: "Запустити з PowerShell", pl: "Uruchom za pomocą programu PowerShell"));
            }
        }
        reuse(MENU_OPEN_TAB, "\u{E8A7}");
        if single && paths[0].is_file() {
            add(MENU_OPEN_WITH, "\u{E7AC}", t!("Открыть с помощью…", "Open with…", ar: "فتح باستخدام…", pt: "Abrir com…", zh: "打开方式…", es: "Abrir con…", de: "Öffnen mit…", fr: "Ouvrir avec…", tw: "開啟檔案…", uk: "Відкрити за допомогою…", pl: "Otwórz za pomocą…"));
        }
        reuse(MENU_WALLPAPER, "\u{E7F4}");
        for i in 0..WALLPAPER_SCREENS as u32 { reuse(MENU_WALLPAPER_SCREEN + i, "\u{E7F4}"); }
        if link_tgt.is_some() {
            add(MENU_LOCATION, "\u{E838}", t!("Открыть расположение файла", "Open file location", ar: "فتح موقع الملف", ja: "ファイルの場所を開く", pt: "Abrir local do arquivo", zh: "打开文件所在的位置", es: "Abrir ubicación del archivo", de: "Dateispeicherort öffnen", fr: "Ouvrir l’emplacement du fichier", tw: "開啟檔案位置", uk: "Відкрити розташування файлу", pl: "Otwórz lokalizację pliku"));
        }
        menu::sep(m);
        add(MENU_CUT, "\u{E8C6}", t!("Вырезать", "Cut", ar: "قص", ja: "切り取り", pt: "Recortar", zh: "剪切", es: "Cortar", de: "Ausschneiden", fr: "Couper", tw: "剪下", uk: "Вирізати", pl: "Wytnij"));
        add(MENU_COPY, "\u{E8C8}", t!("Копировать", "Copy", ar: "نسخ", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", uk: "Копіювати", pl: "Kopiuj"));
        add(MENU_COPY_PATH, "\u{E71B}", copy_path_label());
        let share_entries = share::append_submenu(m, paths);
        if shortcut {
            add(MENU_SHORTCUT, "\u{E71B}", create_shortcut_label()); // Windows' own is in the long menu only (#1888)
            add(MENU_SHORTCUT_DESKTOP, "\u{E71B}", send_to_desktop_label());
        }
        reuse(MENU_RENAME, "\u{E8AC}");
        add(MENU_DELETE, "\u{E74D}", t!("Удалить", "Delete", ar: "حذف", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", uk: "Видалити", pl: "Usuń"));
        menu::sep(m);
        reuse(MENU_EXTRACT, "\u{E896}");
        reuse(MENU_ZIP, "\u{E8B7}");
        reuse(if extra.iter().any(|e| e.0 == MENU_TERM) { MENU_TERM } else { MENU_CMD }, "\u{E756}");
        reuse(MENU_CODE, "\u{E943}");
        reuse(MENU_PIN, "\u{E718}");
        let _spots = extra.iter().any(|e| e.0 == MENU_LABEL).then(|| labels::append(m, &paths[0]));
        menu::sep(m);
        reuse(MENU_CALC_SIZE, "\u{E9D9}");
        reuse(MENU_CHECKSUM, "\u{E928}");
        add(MENU_PROPERTIES, "\u{E946}", properties_label());
        add(MENU_MORE, "\u{E712}", more_label());
        (menu::track_at(h, m, at) as u32, share_entries)
    }
}

pub(super) fn rename_label() -> &'static str { t!("Переименовать", "Rename", ar: "إعادة تسمية", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Cambiar nombre", de: "Umbenennen", fr: "Renommer", tr: "Yeniden adlandır", tw: "重新命名", ko: "이름 바꾸기", uk: "Перейменувати", pl: "Zmień nazwę") }

/// The switch in the folder menu and in the desktop's View menu (#1425).
pub(super) fn full_menu_label() -> &'static str {
    t!("Полное меню Windows по правому щелчку", "Show the full Windows menu on right-click", ar: "إظهار قائمة Windows الكاملة عند النقر بزر الماوس الأيمن", ja: "右クリックで Windows の完全なメニューを表示", pt: "Mostrar o menu completo do Windows ao clicar com o botão direito", zh: "右键单击时显示完整的 Windows 菜单", es: "Mostrar el menú completo de Windows al hacer clic derecho", de: "Beim Rechtsklick das vollständige Windows-Menü anzeigen", fr: "Afficher le menu Windows complet au clic droit", tr: "Sağ tıklamada tam Windows menüsünü göster", tw: "按一下滑鼠右鍵時顯示完整的 Windows 功能表", ko: "마우스 오른쪽 단추를 클릭하면 전체 Windows 메뉴 표시", uk: "Повне меню Windows за правим клацанням", pl: "Pokaż pełne menu Windows po kliknięciu prawym przyciskiem")
}

/// (offers "Run as administrator", offers "Edit"), by extension: the types Windows registers those verbs for.
fn script_verbs(path: &Path) -> (bool, bool) {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let script = matches!(ext.as_str(), "bat" | "cmd" | "ps1");
    (matches!(ext.as_str(), "bat" | "cmd" | "exe" | "msc"), script)
}

fn run_verb(h: HWND, path: &Path, verb: &str) {
    let (f, v) = (w(&path.to_string_lossy()), w(verb));
    let dir = path.parent().map(|d| w(&d.to_string_lossy()));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    if is_lnk(path) { sei.fMask = SEE_MASK_INVOKEIDLIST; } // resolve shell-link context verbs
    sei.hwnd = h;
    sei.lpVerb = v.as_ptr(); sei.lpFile = f.as_ptr(); sei.nShow = SW_SHOWNORMAL;
    sei.lpDirectory = dir.as_ref().map_or(ptr::null(), |d| d.as_ptr());
    unsafe { ShellExecuteExW(&mut sei) }; // failures and a refused UAC prompt are reported by the Shell itself
}

/// The folder `item` is worked on in. A search hit lies anywhere, not in `dir`, the folder the search started from. Elsewhere it
/// stays `dir`: the desktop also shows the public desktop's items, whose own folder needs an administrator.
fn item_folder<'a>(dir: &'a Path, item: &'a Path, searching: bool) -> &'a Path {
    if searching { item.parent().unwrap_or(dir) } else { dir }
}

#[cfg(test)]
#[test]
fn a_search_hit_is_worked_on_in_its_own_folder() {
    let (root, hit) = (Path::new(r"C:\"), Path::new(r"C:\Users\me\Downloads\photos.zip"));
    assert_eq!(item_folder(root, hit, true), Path::new(r"C:\Users\me\Downloads"));
    assert_eq!(item_folder(Path::new(THIS_PC), hit, true), Path::new(r"C:\Users\me\Downloads"));
    let (desktop, public) = (Path::new(r"C:\Users\me\Desktop"), Path::new(r"C:\Users\Public\Desktop\tool.zip"));
    assert_eq!(item_folder(desktop, public, false), desktop);
}

/// The menu for the selection: the short one first, the shell's own behind "Show more options".
pub(super) fn item_menu(h: HWND, dir: &Path, paths: &[PathBuf], at: Option<POINT>) {
    if zipx::split_zip(dir).is_some() { return zip_menu(h, paths, at); }
    let screens = match paths { [p] if is_wallpaper_image(p) => screen_wallpaper_items(), _ => Vec::new() };
    let mut extra = vec![
        (MENU_CMD, cmd_label()),
        (MENU_ZIP, t!("Сжать в ZIP", "Compress to ZIP", ar: "ضغط إلى ZIP", ja: "ZIP に圧縮", pt: "Compactar em ZIP", zh: "压缩为 ZIP", es: "Comprimir en ZIP", de: "In ZIP-Datei komprimieren", fr: "Compresser en ZIP", tr: "ZIP olarak sıkıştır", tw: "壓縮為 ZIP", uk: "Стиснути в ZIP", pl: "Skompresuj do ZIP")),
    ];
    if can_make_shortcuts(paths, dir) { extra.insert(0, (MENU_SHORTCUT_DESKTOP, send_to_desktop_label())); }
    if !desk() && matches!(paths, [p] if p.is_dir()) { extra.insert(0, (MENU_OPEN_TAB, open_tab_label())); }
    if !paths.is_empty() && code().is_some() && (paths.len() == 1 || paths.iter().all(|p| p.is_file())) {
        extra.insert(1, (MENU_CODE, code_label()));
    }
    let searching = ui::searching();
    let own = paths.first().map_or(dir, |p| item_folder(dir, p, searching));
    let here = match paths { [p] if p.is_dir() => p.as_path(), _ => own };
    if console_dir(here) {
        if wt().is_some() { extra.insert(1, (MENU_TERM, term_label())); }
        extra.splice(1..1, [(MENU_CMD_ADMIN, cmd_admin_label()), (MENU_PS_ADMIN, ps_admin_label())]);
    } else {
        extra.retain(|(id, _)| *id != MENU_CMD);
    }
    if paths.iter().all(|p| p.is_file() && jobs::is_archive(p)) {
        extra.insert(0, (MENU_EXTRACT, t!("Извлечь сюда", "Extract here", ar: "استخراج هنا", ja: "ここに展開", pt: "Extrair aqui", zh: "解压到此处", es: "Extraer aquí", de: "Hier entpacken", fr: "Extraire ici", tr: "Buraya çıkar", tw: "解壓縮至此處", uk: "Розпакувати сюди", pl: "Wypakuj tutaj")));
    }
    // the shell menu has no Rename here (it needs the shell's own folder view to answer it): the same command as F2
    if !paths.is_empty() { extra.push((MENU_RENAME, rename_label())); }
    // the shell's "Set as desktop background" needs Explorer's own verb handler (#571)
    if let [p] = paths { if is_wallpaper_image(p) { extra.push((MENU_WALLPAPER, t!("Сделать фоновым изображением рабочего стола", "Set as desktop background", ja: "デスクトップの背景に設定", pt: "Definir como plano de fundo da área de trabalho", zh: "设置为桌面背景", es: "Establecer como fondo de escritorio", de: "Als Desktophintergrund festlegen", fr: "Choisir comme arrière-plan du Bureau", tr: "Masaüstü arka planı olarak ayarla", tw: "設定為桌面背景", uk: "Зробити фоновим зображенням робочого стола", ar: "تعيين كخلفية لسطح المكتب", pl: "Ustaw jako tło pulpitu"))); } }
    extra.extend(screens.iter().map(|(id, label)| (*id, label.as_str())));
    let pin = match paths { [path] => ui::pin_action(path), _ => None };
    if let Some(action) = pin { extra.push((MENU_PIN, action.label())); }
    if matches!(paths, [p] if p.is_dir()) { extra.push((MENU_LABEL, labels::menu_label())); }
    if can_calc_folder_sizes(dir) && ST.with_borrow(|st| !folder_names_for(dir, &st.rows, paths).is_empty()) {
        extra.push((MENU_CALC_SIZE, calc_size_label()));
    }
    if matches!(paths, [p] if p.is_file()) { extra.push((MENU_CHECKSUM, checksum::label())); }
    let extra = if jobs::busy() || paths.iter().any(sh::is_portable) { &[][..] } else { &extra[..] };
    // where the click was: the long menu opens at the same spot as the short one
    let at = at.or_else(|| unsafe {
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        Some(pt)
    });
    // Windows' menu waits for every extension before it shows. It comes first only when there is nothing of ours to offer
    // (a phone, a running job), with Shift, which asks for its extended verbs, or when the user prefers it (#1425).
    let picked = if extra.is_empty() || unsafe { GetKeyState(0x10) } < 0 || full_menu_marker().exists() {
        sh::show(h, paths, extra, at, true)
    } else {
        let (id, share_entries) = quick_menu(h, paths, extra, can_make_shortcuts(paths, dir), at);
        match id {
            0 => return,
            MENU_MORE => sh::show(h, paths, extra, at, true),
            id if share::is_share_id(id) => {
                share::execute(h, id, &share_entries, paths);
                return;
            }
            id => Ok(sh::MenuChoice::Custom(id)),
        }
    };
    match picked {
        Ok(sh::MenuChoice::Custom(MENU_OPEN)) => unsafe { open_all(h, paths.iter().map(|p| (p.clone(), p.is_dir())).collect(), false) },
        Ok(sh::MenuChoice::Custom(MENU_OPEN_TAB)) => if let [p] = paths { tab_open(p.clone()); },
        Ok(sh::MenuChoice::Custom(MENU_OPEN_WITH)) => openwith::open_with(h, &paths[0]),
        Ok(sh::MenuChoice::Custom(MENU_RUNAS)) => run_verb(h, &paths[0], "runas"),
        Ok(sh::MenuChoice::Custom(MENU_EDIT)) => run_verb(h, &paths[0], "edit"),
        Ok(sh::MenuChoice::Custom(MENU_PS_RUN)) => run_verb(h, &paths[0], "Windows.PowerShell.Run"),
        Ok(sh::MenuChoice::Custom(id @ (MENU_CUT | MENU_COPY))) => if let Err(e) = sh::clip_set(h, paths, id == MENU_CUT) { warn(h, &e.message()) },
        Ok(sh::MenuChoice::Custom(MENU_COPY_PATH)) => if let Err(e) = sh::clip_text(h, &path_text(paths)) { warn(h, &e.message()) },
        Ok(sh::MenuChoice::Custom(MENU_DELETE)) | Ok(sh::MenuChoice::Delete) => {
            delete_in_background(h, paths);
        }
        Ok(sh::MenuChoice::Paste) => {
            let target = match sh::paste_target(dir, paths) { Ok(p) => p, Err(e) => return warn(h, &e.message()) };
            paste_here(h, &target.to_owned());
        }
        Ok(sh::MenuChoice::Shell { mutates }) => {
            if mutates { record_unsupported(); }
            after_job(h);
        }
        Ok(sh::MenuChoice::Custom(MENU_LOCATION)) => if let Some(t) = link_target(&paths[0]) { show_in_folder(&t) },
        Ok(sh::MenuChoice::Custom(MENU_CALC_SIZE)) => {
            let items = ST.with_borrow(|st| folder_names_for(dir, &st.rows, paths));
            if !items.is_empty() { folder_sizes(h, dir.to_path_buf(), items, None); }
        }
        Ok(sh::MenuChoice::Custom(MENU_CHECKSUM)) => checksum::start(paths[0].clone()),
        Ok(sh::MenuChoice::Custom(MENU_SHORTCUT)) => {
            let made = make_shortcuts(h, paths, dir);
            reload_then(h, move || if !desk() && !made.is_empty() { unsafe { select_paths(&made) } });
        }
        Ok(sh::MenuChoice::Custom(MENU_SHORTCUT_DESKTOP)) => {
            // WinRust's own SendTo-desktop action: the Shell's SendTo Desktop item is missing from the menu built off the
            // shell's folder view, so create the shortcut on the user's Desktop directly (the desktop watcher refreshes it).
            if let Some(desktop_dir) = sh::desktop_dirs().into_iter().next() {
                let made = make_shortcuts(h, paths, &desktop_dir);
                if desk() && !made.is_empty() { reload(h); }
            }
        }
        Ok(sh::MenuChoice::Custom(MENU_PROPERTIES)) => properties_many(h, paths),
        Ok(sh::MenuChoice::Custom(MENU_WALLPAPER)) => set_wallpaper(h, &paths[0]),
        Ok(sh::MenuChoice::Custom(id)) if screens.iter().any(|s| s.0 == id) => set_screen_wallpaper(h, (id - MENU_WALLPAPER_SCREEN) as usize, &paths[0]),
        Ok(sh::MenuChoice::Custom(MENU_CMD)) => open_cmd(here),
        Ok(sh::MenuChoice::Custom(MENU_TERM)) => open_term(h, here),
        Ok(sh::MenuChoice::Custom(MENU_CMD_ADMIN)) => open_admin(h, here, false),
        Ok(sh::MenuChoice::Custom(MENU_PS_ADMIN)) => open_admin(h, here, true),
        Ok(sh::MenuChoice::Custom(MENU_CODE)) => open_code(h, paths),
        Ok(sh::MenuChoice::Custom(MENU_PIN)) => { if let Some(action) = pin { edit_pin(h, &paths[0], action); } }
        Ok(sh::MenuChoice::Custom(MENU_LABEL)) => labels::ask(h, &paths[0], at),
        Ok(sh::MenuChoice::Custom(id)) if labels::is_color(id) => labels::pick(h, &paths[0], id),
        Ok(sh::MenuChoice::Custom(MENU_RENAME)) | Ok(sh::MenuChoice::Rename) => batch_rename::start(h),
        Ok(sh::MenuChoice::Custom(MENU_ZIP)) => {
            let base = if paths.len() == 1 { (if paths[0].is_dir() { paths[0].file_name() } else { paths[0].file_stem() }).unwrap_or_default().to_string_lossy().into_owned() } else { own.file_name().map_or("Archive".into(), |n| n.to_string_lossy().into_owned()) };
            let dest = jobs::free_name(own, &format!("{base}.zip"), false);
            jobs::zip(h as isize, paths.to_vec(), dest);
        }
        Ok(sh::MenuChoice::Custom(MENU_EXTRACT)) => _ = jobs::extract(h as isize, paths.iter().map(|p| (p.clone(), item_folder(dir, p, searching).to_path_buf())).collect()),
        Ok(sh::MenuChoice::Dismissed) | Err(_) if desk() => {} // keep the desktop selection when no command ran
        _ => after_job(h),
    }
}

