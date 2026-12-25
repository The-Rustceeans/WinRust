//! rust-explorer: the main window's message handlers
//! (one function per arm of `proc`; shares the parent's items through `super::*`).
#![allow(unsafe_op_in_unsafe_fn)] // the arms sat inside an unsafe block

mod keys;
mod notify;

use super::*;
pub(super) use keys::{allow_close_tab_globally, allow_fullscreen_key, handle_list_key};
pub(super) use notify::{keyboard_menu, on_notify, under_selected};

thread_local! { static LOOKING: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; } // a WM_LOOK is on its way: the row drawn last

thread_local! { static TYPED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) }; } // the last letter of a name typed in the list

/// A row drawn without its picture: the rows on screen are looked up once this drawing is over.
fn look_soon(list: HWND, row: usize) {
    if LOOKING.replace(Some(row)).is_none() && unsafe { PostMessageW(GetParent(list), WM_LOOK, 0, 0) } == 0 { LOOKING.set(None); }
}

/// WM_LOOK: the pictures of the rows on screen (the one drawn last is among them) are made first; their neighbours' come after
/// them, so that they are there when the list is scrolled. Rows far from the screen wait (thumbq.rs), unless it is not certain
/// which rows are on it.
pub(super) unsafe fn look() {
    let Some(row) = LOOKING.take() else { return };
    if icons_only::on() { return; }
    let (list, n, grouped) = ST.with_borrow(|st| (st.list, st.rows.len(), st.grouped_icons));
    let on_screen = |i: usize| i < n && put(list, LVM_ISITEMVISIBLE, i, 0) != 0;
    if !on_screen(row) { return thumbq::THUMBS.look_anywhere(); }
    let first = (0..row).rev().take_while(|&i| on_screen(i)).last().unwrap_or(row);
    let last = (row + 1..n).take_while(|&i| on_screen(i)).last().unwrap_or(row);
    // a folded group between two open ones: the rows on screen are not in one piece
    let apart = grouped && (0..first).chain(last + 1..n).any(on_screen);
    thumbq::THUMBS.look_at(first, last, apart);
    ST.with_borrow_mut(|st| if st.thumbs && !viewmode::compact_icon() {
        let State { dir, rows, .. } = st;
        for i in thumbq::neighbours(first, last, n) { ask_picture(dir, &mut rows[i], i); }
    });
}

/// Has the picture of row `i` made, unless it was asked for already.
fn ask_picture(dir: &Path, r: &mut Row, i: usize) {
    if icons_only::on() || r.thumb != -2 || r.hdr { return; }
    r.thumb = -1;
    thumbq::THUMBS.push(thumbq::Ask { era: wm::LISTING.current(), row: i, path: crate::exact::row_path(dir, &r.name), make: false });
}

thread_local! { static RETRY: std::cell::RefCell<Option<(usize, String, String)>> = const { std::cell::RefCell::new(None) }; } // a rename refused for bad characters: (row, name it was for, typed text) to reopen the editor on (#683)

pub(super) unsafe fn on_create(h: HWND) -> LRESULT {
        ui::set_dpi(GetDpiForWindow(h));
        let inst = GetModuleHandleW(ptr::null());
        labels::reload(); // before the pane and the tabs are painted
        // desktop mode has no tab bar / address bar: the null handles are harmless to every SendMessage below
        let (mut tab, mut edit) = (0 as HWND, 0 as HWND);
        if !desk() {
            ui::dark_title(h);
            // the chrome (tabs, toolbar, address pill) is one painted window; the address box is a real edit inside its pill
            tab = CreateWindowExW(0, w("RxChrome").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN, 0, 0, 0, 0, h, 0 as _, inst, ptr::null());
            ui::nav_init(CreateWindowExW(0, w("RxNav").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, h, 0 as _, inst, ptr::null()));
            edit = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, tab, 0 as _, inst, ptr::null());
            EDIT_OLD.store(SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        }
        let view = if desk() { desk::LIST_VIEW } else { LVS_REPORT };
        let mut glist: HWND = ptr::null_mut();
        let mut ghiml: isize = 0;
        let list_title = if desk() { Some(w("FolderView")) } else { None };
        let list = CreateWindowExW(0, w("SysListView32").as_ptr(), list_title.as_ref().map_or(ptr::null(), |s| s.as_ptr()), WS_CHILD | WS_VISIBLE | view | if desk() { 0 } else { LVS_OWNERDATA } | LVS_EDITLABELS | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS, 0, 0, 0, 0, h, 0 as _, inst, ptr::null());
        put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
        let mut fi: SHFILEINFOW = std::mem::zeroed();
        let il = SHGetFileInfoW(w("C:\\").as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON);
        put(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, il as isize);
        if desk() {
            SetWindowTheme(list, w("Explorer").as_ptr(), ptr::null()); // modern translucent selection instead of classic solid blue
            apply_icon_size(list);
            desktop::shadow::init();
            // transparent background (the desktop paints it) and optional shadowed labels (ListviewShadow)
            put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_TRANSPARENTBKGND as usize, LVS_EX_TRANSPARENTBKGND as isize);
            desktop::shadow::apply_desktop_shadow_style(list);
            for msg in [LVM_SETBKCOLOR, LVM_SETTEXTBKCOLOR] { put(list, msg, 0, CLR_NONE); }
            put(list, LVM_SETTEXTCOLOR, 0, 0x00FF_FFFF);
            desk_alpha::attach(list);
            reload_wall();
            if winrust_common::desktop::desktop_topology() == winrust_common::desktop::DesktopTopology::Raised {
                // Win11 24H2+: raised desktop keeps SHELLDLL_DefView under Progman, directly below the icon list.
                let dv = CreateWindowExW(WS_EX_LAYERED, w("SHELLDLL_DefView").as_ptr(), ptr::null(), WS_CHILD, 0, 0, 0, 0, h, 0 as _, inst, ptr::null());
                if !dv.is_null() { SetWindowPos(dv, list, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            }
            watch_desktop(h as isize);
            fences::start_hang_watchdog(h as isize); // dumps the process if the UI thread ever hangs
            fences::load_and_show(h); // the saved fences appear with the desktop
            slideshow::start();
            SetTimer(h, 7, 2000, None); // live wallpaper on / off (desk::check_live)
        } else {
            SetTimer(h, 11, 1500, None); // refresh_if_changed
            let (thumbs, size) = folders::default_view();
            VIEW_SIZE.store(size, Relaxed);
            THUMB_PX.store(ui::sc(size), Relaxed);
            viewmode::size_set(size);
            let himl = ImageList_Create(thumb(), thumb(), ILC_COLOR32, 64, 64);
            put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, himl as isize);
            sh::start_thumbs(h as isize);
            THUMBS.store(thumbs, Relaxed);
            compact::set(compact_marker().exists());
            ui::checks::load();
            load_show_hidden();
            ST.with_borrow_mut(|st| { st.himl = himl as isize; st.thumbs = thumbs; });
            // the same columns, in the same order, as Explorer's details view
            col(list, 0, t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім'я"), ui::sc(360));
            col(list, 1, t!("Дата изменения", "Date modified", ar: "تاريخ التعديل", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", uk: "Дата змінення"), ui::sc(160));
            col(list, 2, t!("Тип", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", ko: "유형", uk: "Тип"), ui::sc(140));
            col(list, 3, t!("Размер", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір"), ui::sc(96));
            ui::style_browser_list(list, edit);
            if single_click() { put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_ONECLICKACTIVATE as usize, LVS_EX_ONECLICKACTIVATE as isize); }
            preview::attach(list);
            // the grouped icon view: a real list view (not LVS_OWNERDATA) because only that draws, folds and unfolds the
            // system's own groups; it is shown instead of `list` while the folder is grouped by date in the icon view
            glist = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | LVS_ICON | LVS_EDITLABELS | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS, 0, 0, 0, 0, h, 0 as _, inst, ptr::null());
            put(glist, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
            // own image list with `GROUP_HEAD_PAD` blank pixels above each picture (see pad_group)
            let gl = ImageList_Create(thumb(), thumb() + ui::sc(GROUP_HEAD_PAD), ILC_COLOR32, 64, 64);
            ghiml = gl as isize;
            put(glist, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, gl as isize);
            put(glist, LVM_SETIMAGELIST, LVSIL_SMALL as usize, ui::small_icons()); // the system's own list, for "Small icons"
            ui::style_browser_list(glist, edit);
            if single_click() { put(glist, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_ONECLICKACTIVATE as usize, LVS_EX_ONECLICKACTIVATE as isize); }
            preview::attach(glist);
        }
        ST.with_borrow_mut(|st| { st.list = list; st.main_list = list; st.glist = glist; st.ghiml = ghiml; st.tab = tab; st.edit = edit; st.tabs = vec![Tab::new(PathBuf::new())]; });
        if !desk() { details::init(h); }
        if !desk() { ui::place_edit(tab); }
        clipcue::listen(h); // cut / copied files wait with a cue (#681)
        let _ = sh::register_drop(list as _, h as isize);
        if !glist.is_null() { let _ = sh::register_drop(glist as _, h as isize); }
        if !desk() { let _ = sh::register_drop(ui::nav_window() as _, h as isize); } // drops onto the left pane's folders
        if !desk() { let _ = sh::register_tab_drop(tab as _, h as isize); } // files dropped onto a tab go to its folder
        if desk() && icons_hidden() { ShowWindow(list, SW_HIDE); }
        // live wallpaper: the list is see-through (colour key), so over empty desktop OLE finds the wallpaper window under it,
        // and walks up from there to the desktop window: it must accept the drop too
        if desk() { let _ = sh::register_drop(h as _, h as isize); }
        if desk() {
            load(h, sh::desktop_dirs().into_iter().next().unwrap_or_default());
            use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};
            let mut dirs: Vec<PathBuf> = [&FOLDERID_Desktop, &FOLDERID_Downloads, &FOLDERID_Documents, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos].iter().filter_map(|id| sh::known_dir(id)).collect();
            dirs.extend(pins::load(&[]));
            shellwin::register_resident(&dirs);
            classic::start(h);
        } else {
            listing::start(h);
        }
        0
}

pub(super) unsafe fn on_ui(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match wp {
            1 => { let n = ST.with_borrow(|st| st.tabs.len()); if (lp as usize) < n { tab_select(h, lp as usize); } }
            2 => tab_close_at(h, lp as usize),
            3 => { tab_new(); reload(h); }
            4 => nav(h, true),
            5 => nav(h, false),
            6 => { if let Some(p) = up_target(&cur_dir()) { go(h, p) } }
            7 => { clear_shares(); forget_sizes(); ui::nav_refresh(); if ui::recent() { show_recent(h) } else { reload_kept(h) } }
            8 => viewmode::drop_down(h),
            9 => search_focus(),
            10..=14 => {
                let (_, dir, paths) = selected();
                match wp {
                    10 | 11 if !paths.is_empty() => copy_paths(h, &paths, wp == 10),
                    12 if !this_pc(&dir) => paste_here(h, &dir),
                    13 if !this_pc(&dir) && !in_zip() => batch_rename::start(h),
                    14 if !paths.is_empty() && !in_zip() => { delete_in_background(h, &paths); }
                    _ => {}
                }
            }
            15 | 16 => {
                let dir = cur_dir();
                if console_dir(&dir) { if wp == 15 { open_ps(h, &dir) } else { open_admin(h, &dir, true) } }
            }
            20 if ui::nav_path(lp as usize).is_some_and(|p| p.as_os_str() == ui::MAPDRIVE) => {
                // the dialog is the shell's wizard and stays open as long as the user likes: on a worker, then refresh the pane
                let hw = h as usize; // HWND is not Send
                std::thread::spawn(move || {
                    map_drive_dialog(hw as HWND);
                    unsafe { PostMessageW(hw as HWND, wm::WM_UI, 7, 0) };
                });
            }
            20 if ui::nav_path(lp as usize).is_some_and(|p| p.as_os_str() == ui::RECENT) => show_recent(h),
            20 if ui::nav_path(lp as usize).is_some_and(|p| p.as_os_str() == ui::FAVORITES) => labels::flip_folded(),
            20 => { if let Some(p) = ui::nav_path(lp as usize) { if is_bin(&p) { activate(h, p, true); } else { open_path(h, p); } } } // a folder in the left pane
            23 => bg_menu(h, None), // the folder menu: a long list leaves no empty spot to right-click (#320)
            24 => new_menu(h, ui::new_menu_anchor()), // the New button's drop-down
            25 => {
                let dir = cur_dir();
                let next = next_scope(effective_scope(ui::search_scope(), &dir), &dir);
                ui::set_search_scope(next);
                let tab = ST.with_borrow(|st| st.tab);
                if ui::asking() {
                    update_search_hint();
                    let edit = ST.with_borrow(|st| st.edit);
                    unsafe { SetFocus(edit); }
                } else if let Some(q) = ui::search_query() {
                    search(h, &q);
                    ui::place_edit(tab);
                }
                unsafe { InvalidateRect(tab, ptr::null(), 0); }
            }
            26 => details::toggle(h), // the toolbar's details pane button
            27 => tab_move((lp as usize) & 0xffff, ((lp as usize) >> 16) & 0xffff), // a tab was dragged to a new place on the bar
            28 => tab_detach(h, lp as usize), // a tab was dragged out of the bar: open it in a new window
            29 => tab_give(h, lp as usize), // a tab was dropped on another explorer window: remove it, or close this window if it was the last
            30 => { if let Some(p) = ui::nav_path(lp as usize).filter(|p| ui::can_open_nav_in_tab(p)) { tab_open(p); } } // middle click on a folder in the left pane: open it in a new tab
            21 => { if let Some(p) = ui::crumb_path(lp as usize) { go(h, p); } } // a part of the path in the address pill
            _ => {}
        }
        0
}

pub(super) fn bad_name_text() -> &'static str { t!("Имя файла не может содержать ни один из следующих символов:\n\\ / : * ? \" < > |", "A file name can't contain any of the following characters:\n\\ / : * ? \" < > |", ar: "لا يمكن أن يحتوي اسم ملف على أي من الأحرف التالية:\n\\ / : * ؟ \" < > |", ja: "ファイル名に次の文字を含めることはできません:\n\\ / : * ? \" < > |", pt: "Um nome de arquivo não pode conter nenhum dos seguintes caracteres:\n\\ / : * ? \" < > |", zh: "文件名不能包含以下任何字符:\n\\ / : * ? \" < > |", es: "Un nombre de archivo no puede contener ninguno de los siguientes caracteres:\n\\ / : * ? \" < > |", de: "Ein Dateiname darf keines der folgenden Zeichen enthalten:\n\\ / : * ? \" < > |", fr: "Un nom de fichier ne peut contenir aucun des caractères suivants :\n\\ / : * ? \" < > |", tr: "Dosya adı aşağıdaki karakterlerden hiçbirini içeremez:\n\\ / : * ? \" < > |", tw: "檔案名稱不能包含以下任何字元:\n\\ / : * ? \" < > |", uk: "Ім'я файлу не може містити жодного з таких символів:\n\\ / : * ? \" < > |") }

/// A rename typed with bad characters was refused: say why (as Explorer does), then reopen the editor on the same row;
/// LVN_BEGINLABELEDIT puts the typed text back and selects it (#683).
pub(super) unsafe fn retry_rename(h: HWND) {
    let Some((i, _, _)) = RETRY.with_borrow(|r| r.clone()) else { return };
    warn(h, bad_name_text());
    let list = ST.with_borrow(|st| st.list);
    SetFocus(list);
    put(list, LVM_EDITLABELW, i, 0); // LVN_BEGINLABELEDIT consumes RETRY and restores the text
    RETRY.with_borrow_mut(|r| *r = None); // still there: the editor never opened, do not restore it on a later rename
}

/// A rename finished in a folder window: change that row where it stands (name, label, icon), as Explorer does,
/// so the list keeps its order and the selection. Only the row is repainted once the label box is gone (`WM_RENAMED`).
unsafe fn renamed(h: HWND, old: &str, from: &Path, new: &str, dir: &Path, is_dir: bool) {
    // while the shell asks about a taken name, rows can move and another folder can open: go by folder and old name, never by the index
    let row = ST.with_borrow(|st| if st.dir == dir { st.rows.iter().position(|r| !r.hdr && r.name == old) } else { None });
    let Some(i) = row else { PostMessageW(h, WM_APP, 0, 0); return; };
    let stored = if Path::new(old).is_absolute() { from.with_file_name(new).to_string_lossy().into_owned() } else { new.to_string() };
    let ext = |n: &str| Path::new(n).extension().map(|e| e.to_string_lossy().to_lowercase());
    let retype = ext(old) != ext(new);
    let known_size = ST.with_borrow_mut(|st| {
        let r = st.rows.get_mut(i)?;
        r.name = stored.clone();
        r.icon = -1; // another extension is another file type: ask for its icon again
        if retype || r.thumb == -1 { r.thumb = -2; } // a picture asked for under the old path has to be asked for again
        if let Some(l) = st.labels.get_mut(i) { l.clear(); }
        Some((r.time, r.size))
    });
    let Some((time, size)) = known_size else { return };
    SEEN_CHANGE.set(changed_at(dir)); // the folder's own change is this rename: do not reload and re-sort for it
    ABSORB_POLLS.set(2); // the folder's write time can land after the rename returns: take it late without a reload
    if is_dir && size != SIZE_UNKNOWN { remember_size(&dir.join(&stored), time, size); }
    if let Err(payload) = wm::RENAMED.post(h as isize, (i, stored)) { show_renamed(payload); }
}

/// Shows the new name of row `i` after the rename box closed: the grouped icon list keeps its items' text outside
/// the callback, the rest ask for the text themselves on the repaint caused by `LVM_REDRAWITEMS`.
pub(super) unsafe fn show_renamed((i, name): (usize, String)) {
    let (list, grouped) = ST.with_borrow(|st| (st.list, st.grouped_icons));
    if !ST.with_borrow(|st| st.rows.get(i).is_some_and(|r| r.name == name)) { return; }
    if grouped {
        let name = shown_name(&name, false);
        let mut text = w(&name);
        icon_group_label(i, name);
        let mut it: LVITEMW = std::mem::zeroed();
        it.mask = LVIF_TEXT;
        it.iItem = i as i32;
        it.pszText = text.as_mut_ptr();
        put(list, LVM_SETITEMTEXTW, i, &it as *const _ as isize);
    }
    put(list, LVM_REDRAWITEMS, i, i as isize);
    details::refresh(); // the pane shows the name too
}

thread_local! {
    /// The folder and name the open name box belongs to.
    static EDITING: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}

/// Number of UTF-16 code units of `s` that fit in `limit` without splitting a surrogate pair.
fn utf16_prefix_len(s: &str, limit: usize) -> usize {
    let mut n = 0;
    for ch in s.chars() {
        let need = ch.len_utf16();
        if n + need > limit { break; }
        n += need;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_lands_on_its_own_row_when_the_rows_moved_meanwhile() {
        let dir = Path::new(r"C:\folder");
        let row = |name: &str| Row { display_date: None, name: name.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: 0 };
        ST.with_borrow_mut(|st| { st.dir = dir.into(); st.rows = ["b.txt", "c.txt"].map(row).into(); }); // a.txt above them was deleted while the question was open
        let names = || ST.with_borrow(|st| st.rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
        unsafe { renamed(ptr::null_mut(), "b.txt", &dir.join("b.txt"), "c (2).txt", dir, false) };
        assert_eq!(names(), ["c (2).txt", "c.txt"]);
        let left = Path::new(r"C:\left"); // the window went on to another folder that has a c.txt too
        unsafe { renamed(ptr::null_mut(), "c.txt", &left.join("c.txt"), "d.txt", left, false) };
        assert_eq!(names(), ["c (2).txt", "c.txt"]);
    }
}
