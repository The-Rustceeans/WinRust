use super::*;

// ---------- menus ----------

pub(crate) const M_SHEET: usize = 1; // new sheet
pub(crate) const M_DELSHEET: usize = 2;
pub(crate) const M_MAP: usize = 3;
pub(crate) const M_UNMAP: usize = 4;
pub(crate) const M_ICONS: usize = 5;
pub(crate) const M_LIST: usize = 6;
pub(crate) const M_DELETE: usize = 11;
pub(crate) const M_RENAME: usize = 22;
pub(crate) const M_SORT_NAME: usize = 30;
pub(crate) const M_SORT_DATE: usize = 31;
pub(crate) const M_SORT_SIZE: usize = 32;
/// Top entry added to the Shell's own file menu for members of a WinRust item sheet (not a mirrored folder).
pub(crate) const SHELL_RELEASE_ID: u32 = 0x901C;

/// The icon size menu ids in desktop preset order (7..=10).
pub(crate) const SIZES: [(usize, u32); 4] = [(7, 75), (8, 85), (9, 100), (10, 125)];

/// The filesystem paths of the selected fence items, in display order, and whether this is an items sheet whose
/// membership can be released. A folder mirror returns real files under that folder; a pane/namespace row returns none.
pub(crate) fn selected_item_paths(i: usize, selected: &[usize]) -> (Vec<PathBuf>, bool) {
    FENCES.lock().ok().and_then(|f| {
        let f = f.get(i)?;
        let s = f.sheets.get(f.active)?;
        let paths = selected.iter().filter_map(|&k| s.items.get(k).map(|name| item_path(s, name))).collect();
        Some((paths, s.dir().is_none()))
    }).unwrap_or((vec![], false))
}

/// Right-click on one or more fence items opens the real Shell context menu for those exact filesystem paths, so the
/// registered verbs of each file type (7-Zip, Office, Open with, Send to, Properties, …) are available. Multiple
/// selected items are passed together, as Explorer does. The owner desktop window hosts the menu and post-menu
/// work, exactly like the desktop's own item menu. Ordinary item sheets also get one WinRust entry on top to release
/// the selected icons back to the desktop; mirrored files stay in their folder and have no such entry.
pub(crate) unsafe fn item_menu(h: HWND, i: usize, k: usize, at: POINT) {
    unsafe {
    // Right-clicking a member of a multi-selection keeps it, so every command acts on the whole selection.
    let selected = {
        let chosen = selection_indices(i);
        if chosen.is_empty() { vec![k] } else { chosen }
    };
    let (paths, items_sheet) = selected_item_paths(i, &selected);
    if paths.is_empty() { return; }
    let owner = GetWindow(h, GW_OWNER);
    let shell_host = if owner.is_null() { h } else { owner };
    let mut extra: Vec<(u32, &str)> = vec![];
    if items_sheet {
        extra.push((SHELL_RELEASE_ID, t!("移出到桌面", "Move back to the desktop", ja: "デスクトップへ戻す", pt: "Devolver à área de trabalho", zh: "移出到桌面", es: "Devolver al escritorio", de: "Zurück auf den Desktop", fr: "Renvoyer au bureau", tr: "Masaüstüne geri koy", tw: "移出到桌面", ko: "바탕 화면으로 꺼내기", it: "Riporta sul desktop")));
    }
    // `undoable = false`: these are real desktop / mirrored-folder files, so the Shell invokes its own verbs directly.
    // A mirrored folder refreshes on the next tick; item-sheet membership is reconciled against the filesystem too.
    if let Ok(sh::MenuChoice::Custom(id)) = sh::show(shell_host, &paths, &extra, Some(at), false) {
        if id == SHELL_RELEASE_ID { release_items(h, i, &selected); }
    }
    }
}

pub(crate) unsafe fn bg_menu(h: HWND, i: usize, at: POINT) {
    unsafe {
    clear_selections(); // any click on the fence's chrome/background cancels item highlights
    let m = CreatePopupMenu();
    let (sheets, is_mirror) = FENCES.lock().map(|f| f.get(i).map(|f| (f.sheets.len(), f.sheets.get(f.active).is_some_and(|s| s.dir().is_some()))).unwrap_or((0, false))).unwrap_or((0, false));
    menu::item(m, M_SHEET, "\u{E710}", t!("新建 sheet", "New sheet", ja: "シートを新規作成", pt: "Nova folha", zh: "新建 sheet", es: "Nueva hoja", de: "Neues Blatt", fr: "Nouvelle feuille", tr: "Yeni sayfa", tw: "新增頁面", ko: "새 시트", it: "Nuovo foglio"), false);
    menu::item(m, M_RENAME, "\u{E8AC}", t!("重命名这个 sheet…", "Rename this sheet…", ja: "このシートの名前を変更…", pt: "Renomear esta folha…", zh: "重命名这个 sheet…", es: "Renombrar esta hoja…", de: "Dieses Blatt umbenennen …", fr: "Renommer cette feuille…", tr: "Bu sayfayı yeniden adlandır…", tw: "重新命名此頁面…", ko: "이 시트 이름 바꾸기…", it: "Rinomina questo foglio…"), false);
    // The last sheet cannot be deleted on its own: with one sheet the only way out is dissolving the whole fence.
    if sheets > 1 { menu::item(m, M_DELSHEET, "\u{E74D}", t!("删除这个 sheet", "Delete this sheet", ja: "このシートを削除", pt: "Excluir esta folha", zh: "删除这个 sheet", es: "Eliminar esta hoja", de: "Dieses Blatt löschen", fr: "Supprimer cette feuille", tr: "Bu sayfayı sil", tw: "刪除此頁面", ko: "이 시트 삭제", it: "Elimina questo foglio"), false); }
    menu::sep(m);
    menu::item(m, M_MAP, "\u{E8B7}", t!("映射文件夹…", "Mirror a folder…", ja: "フォルダーを割り当て…", pt: "Espelhar pasta…", zh: "映射文件夹…", es: "Reflejar carpeta…", de: "Ordner spiegeln …", fr: "Refléter un dossier…", tr: "Klasör eşle…", tw: "映射資料夾…", ko: "폴더 미러…", it: "Rispecchia una cartella…"), false);
    // Only a mapped folder can be restored. On an ordinary storage sheet this command would wipe its membership.
    if is_mirror { menu::item(m, M_UNMAP, "\u{E892}", t!("恢复为收纳格", "Back to an items sheet", ja: "収納に戻す", pt: "Voltar a cerca", zh: "恢复为收纳格", es: "Volver a cerca", de: "Zurück zum Fence", fr: "Revenir à la fence", tr: "Çite dön", tw: "恢復為收納格", ko: "펜스로 돌아가기", it: "Torna a un foglio di elementi"), false); }
    menu::sep(m);
    menu::item(m, M_ICONS, "\u{E8A9}", t!("图标视图", "Icons", ja: "アイコン", pt: "Ícones", zh: "图标视图", es: "Iconos", de: "Symbole", fr: "Icônes", tr: "Simgeler", tw: "圖示檢視", ko: "아이콘 보기", it: "Icone"), FENCES.lock().map(|f| f.get(i).is_some_and(|f| f.sheets.get(f.active).is_some_and(|s| s.view == View::Icons))).unwrap_or(false));
    menu::item(m, M_LIST, "\u{EA37}", t!("列表视图", "List", ja: "リスト", pt: "Lista", zh: "列表视图", es: "Lista", de: "Liste", fr: "Liste", tr: "Liste", tw: "清單檢視", ko: "목록 보기", it: "Elenco"), FENCES.lock().map(|f| f.get(i).is_some_and(|f| f.sheets.get(f.active).is_some_and(|s| s.view == View::List))).unwrap_or(false));
    // the icon size: the desktop's own presets, so a fence matches the desktop's icons step for step
    let sizes = CreatePopupMenu();
    let cur_scale = FENCES.lock().ok().and_then(|f| f.get(i).and_then(|f| f.sheets.get(f.active)).map(|s| s.scale)).unwrap_or(100);
    for (id, preset) in SIZES {
        let label = match preset {
            75 => t!("小图标", "Small icons", ja: "小アイコン", pt: "Ícones pequenos", zh: "小图标", es: "Iconos pequeños", de: "Kleine Symbole", fr: "Petites icônes", tr: "Küçük simgeler", tw: "小圖示", ko: "작은 아이콘", it: "Icone piccole"),
            85 => t!("紧凑", "Compact", ja: "コンパクト", pt: "Compacto", zh: "紧凑", es: "Compacto", de: "Kompakt", fr: "Compact", tr: "Kompakt", tw: "緊密", ko: "컴팩트", it: "Compatta"),
            125 => t!("大图标", "Large icons", ja: "大きいアイコン", pt: "Ícones grandes", zh: "大图标", es: "Iconos grandes", de: "Große Symbole", fr: "Grandes icônes", tr: "Büyük simgeler", tw: "大圖示", ko: "큰 아이콘", it: "Icone grandi"),
            _ => t!("中图标", "Medium icons", ja: "中アイコン", pt: "Ícones médios", zh: "中图标", es: "Iconos medianos", de: "Mittlere Symbole", fr: "Icônes moyennes", tr: "Orta simgeler", tw: "中圖示", ko: "중간 아이콘", it: "Icone medie"),
        };
        menu::item(sizes, id, "\u{E740}", label, preset == cur_scale);
    }
    menu::submenu(m, "\u{E740}", t!("图标大小", "Icon size", ja: "アイコンのサイズ", pt: "Tamanho dos ícones", zh: "图标大小", es: "Tamaño de los iconos", de: "Symbolgröße", fr: "Taille des icônes", tr: "Simge boyutu", tw: "圖示大小", ko: "아이콘 크기", it: "Dimensione delle icone"), sizes);
    // The desktop background menu's own three arrange commands, applied to this sheet's item order.
    let sort = CreatePopupMenu();
    menu::item(sort, M_SORT_NAME, "\u{E8D2}", t!("Упорядочить значки по имени", "Sort icons by name", ja: "名前順にアイコンを並べ替え", pt: "Classificar ícones por nome", zh: "按名称排列图标", es: "Ordenar íconos por nombre", de: "Symbole nach Name sortieren", fr: "Trier les icônes par nom", tr: "Simgeleri ada göre sırala", tw: "依名稱排列圖示", it: "Ordina le icone per nome"), false);
    menu::item(sort, M_SORT_DATE, "\u{E787}", t!("Упорядочить значки по дате", "Sort icons by date", ja: "日付順にアイコンを並べ替え", pt: "Classificar ícones por data", zh: "按日期排列图标", es: "Ordenar íconos por fecha", de: "Symbole nach Datum sortieren", fr: "Trier les icônes par date", tr: "Simgeleri tarihe göre sırala", tw: "依日期排列圖示", it: "Ordina le icone per data"), false);
    menu::item(sort, M_SORT_SIZE, "\u{E9D9}", t!("Упорядочить значки по размеру", "Sort icons by size", ja: "サイズ順にアイコンを並べ替え", pt: "Classificar ícones por tamanho", zh: "按大小排列图标", es: "Ordenar íconos por tamaño", de: "Symbole nach Größe sortieren", fr: "Trier les icônes par taille", tr: "Simgeleri boyuta göre sırala", tw: "依大小排列圖示", it: "Ordina le icone per dimensione"), false);
    menu::submenu(m, "\u{E8CB}", t!("Сортировка", "Sort by", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", it: "Ordina per"), sort);
    menu::sep(m);
    let dissolve = t!("Расформировать фенс", "Dissolve fence", ja: "フェンスを解散", pt: "Dissolver cerca", zh: "解散格子", es: "Disolver valla", de: "Fence auflösen", fr: "Dissoudre la fence", tr: "Çiti dağıt", tw: "解散收納格", ko: "펜스 해산", it: "Dissolvi la fence");
    menu::item(m, M_DELETE, "\u{E74D}", dissolve, false);
    let id = menu::track_at(h, m, Some(at)) as usize;
    let mut changed = false;
    let mut want_delete = false;
    let mut want_map = false;
    let mut want_rename = false;
    // the lock never spans a dialog: the modal folder box pumps messages, and paint would re-enter the lock
    if let Ok(mut f) = FENCES.lock() {
        if let Some(f) = f.get_mut(i) {
            match id {
                M_SHEET if f.sheets.len() < MAX_SHEETS => { let n = f.sheets.len() + 1; f.sheets.push(Sheet::new(&default_sheet_title(n))); f.active = f.sheets.len() - 1; f.sel.borrow_mut().clear(); changed = true; }
                M_DELSHEET if f.sheets.len() > 1 => { f.sheets.remove(f.active); f.active = f.active.saturating_sub(1); f.sel.borrow_mut().clear(); changed = true; }
                M_MAP => want_map = true,
                M_UNMAP => {
                    let position = f.active + 1;
                    if let Some(s) = f.sheets.get_mut(f.active) {
                        if s.folder.take().is_some() {
                            s.items.clear();
                            s.title = default_sheet_title(position); // freshly initialized blank storage sheet name
                            f.sel.borrow_mut().clear();
                            changed = true;
                        }
                    }
                }
                M_ICONS | M_LIST => { if let Some(s) = f.sheets.get_mut(f.active) { s.view = if id == M_ICONS { View::Icons } else { View::List }; changed = true; } }
                M_SORT_NAME | M_SORT_DATE | M_SORT_SIZE => {
                    if let Some(s) = f.sheets.get_mut(f.active) {
                        let col = match id { M_SORT_DATE => 1, M_SORT_SIZE => 3, _ => 0 };
                        if sort_sheet_items(s, col) { f.sel.borrow_mut().clear(); changed = true; }
                    }
                }
                id if SIZES.iter().any(|(sid, _)| *sid == id) => { if let Some((_, preset)) = SIZES.iter().find(|(sid, _)| *sid == id) { if let Some(s) = f.sheets.get_mut(f.active) { s.scale = *preset; changed = true; } } }
                M_DELETE => want_delete = true,
                M_RENAME => want_rename = true,
                _ => {}
            }
        }
    }
    if want_map {
        if let Some(dir) = pick_folder(GetParent(h)) {
            let folder = PathBuf::from(&dir);
            let names = folder_names(&folder).unwrap_or_default();
            let title = folder_sheet_title(&folder);
            trace(&format!("fence{i} map folder {dir:?}: {} entries, title={title:?}", names.len()));
            if let Ok(mut f) = FENCES.lock() {
                if let Some(f) = f.get_mut(i) {
                    if let Some(s) = f.sheets.get_mut(f.active) {
                        s.folder = Some(folder);
                        s.items = names;
                        if let Some(title) = title { s.title = title; }
                        f.sel.borrow_mut().clear();
                        changed = true;
                    }
                }
            }
        }
    }
    if want_rename {
        // the rename box opens after the menu is gone: the menu's own teardown must not race it
        let _ = PostMessageW(h, WM_RENAME_TAB, i, 0);
        return;
    }
    if want_delete { delete(h, i); save(); return; } // delete() re-indexes the rest and tells the desktop
    if changed { fit_min_width(h, i); save(); InvalidateRect(h, ptr::null(), 0); reload_desktop(h); }
    // track_at destroyed the menu already
    }
}