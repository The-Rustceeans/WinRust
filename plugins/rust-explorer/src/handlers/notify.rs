//! rust-explorer: WM_NOTIFY dispatch and list context menus.

use super::{EDITING, RETRY, TYPED, ask_picture, look_soon, renamed, utf16_prefix_len};
use crate::*;

pub(crate) unsafe fn on_notify(h: HWND, lp: LPARAM) -> LRESULT {
        let nm = &*(lp as *const NMHDR);
        let list = ST.with_borrow(|st| st.list);
        match nm.code {
            NM_CUSTOMDRAW if nm.hwndFrom == list && !desk() => return ui::list_draw(lp), // the rows are painted by hand
            LVN_ITEMCHANGING => {
                // a date heading is a handle, not a file: clicking it must not select or focus it
                let lv = &*(lp as *const NMLISTVIEW);
                if lv.uChanged & LVIF_STATE != 0 && lv.uNewState & LVIS_SELECTED != 0 && lv.uOldState & LVIS_SELECTED == 0 {
                    let hdr = ST.with_borrow(|st| usize::try_from(lv.iItem).ok().and_then(|i| st.rows.get(i)).is_some_and(|r| r.hdr));
                    if hdr { return 1; }
                }
            }
            LVN_ITEMCHANGED | LVN_ODSTATECHANGED => { ui::trim_pending_shift(nm.hwndFrom); ui::status_dirty(h); details::refresh(); if desk() { desk_alpha::request_render(list); } }
            LVN_GETDISPINFOW => {
                let it = &mut (*(lp as *mut NMLVDISPINFOW)).item;
                // a request that arrives while ST is borrowed is skipped; icon extraction runs outside the borrow (#722)
                let need_icon = ST.with(|c| {
                    let Ok(mut st) = c.try_borrow_mut() else { return None };
                    let State { dir, rows, labels, thumbs, himl, ghiml, grouped_icons, .. } = &mut *st;
                    let drives = this_pc(dir) && !ui::searching();
                    let i = usize::try_from(it.iItem).ok()?;
                    let n = rows.len();
                    let r = rows.get_mut(i)?;
                    if it.mask & LVIF_TEXT != 0 && it.cchTextMax > 0 {
                        let s = if drives { ui::drive_text(&r.name, it.iSubItem) }
                            else if r.hdr { if it.iSubItem == 0 { r.name[1..].to_string() } else { String::new() } }
                            else { match it.iSubItem { 0 if *thumbs && !viewmode::compact_icon() => {
                                // thumbnail labels are built only for the items the list asks for (visible ones)
                                if labels.len() != n { labels.resize(n, String::new()); }
                                if labels[i].is_empty() { labels[i] = ui::thumb_label(list, &shown_name(&r.name, false)); }
                                labels[i].clone()
                            }, 0 => shown_name(&r.name, desk()), 1 => date_text(r.shown_time()), 2 => type_text(&r.name, r.dir), _ if r.size == SIZE_UNKNOWN => String::new(), _ => size_text(r.size) } };
                        let u: Vec<u16> = s.encode_utf16().take(utf16_prefix_len(&s, it.cchTextMax as usize - 1)).collect();
                        ptr::copy_nonoverlapping(u.as_ptr(), it.pszText, u.len());
                        *it.pszText.add(u.len()) = 0;
                    }
                    if r.hdr { if it.mask & LVIF_IMAGE != 0 { it.iImage = I_IMAGENONE; } return None; }
                    // the thumbnail view's own drawing dims a cut file's picture (LVIS_CUT); the details rows are painted by hand (ui.rs)
                    if it.mask & LVIF_STATE != 0 && it.stateMask & LVIS_CUT != 0 && !drives && clipcue::state(&crate::exact::row_path(dir, &r.name)) == clipcue::CUT { it.state |= LVIS_CUT; }
                    if it.mask & LVIF_IMAGE != 0 && *thumbs && !drives && !viewmode::compact_icon() {
                        let no_thumbs = icons_only::on();
                        if !no_thumbs {
                            if r.thumb < 0 { look_soon(list, i); }
                            ask_picture(dir, r, i);
                        }
                        it.iImage = if !no_thumbs && r.thumb >= 0 { r.thumb } else { I_IMAGENONE };
                        // until the picture comes (or when thumbnails are off): the file type's HD icon,
                        // made below outside the borrow (#722), padded for ghiml in the grouped icon view.
                        if no_thumbs || r.thumb < 0 {
                            let target = if *grouped_icons { Some((*ghiml, true)) } else { Some((*himl, false)) };
                            return Some((r.icon, (r.icon < 0).then(|| (dir.clone(), r.name.clone(), r.dir)), i, target));
                        }
                    } else if it.mask & LVIF_IMAGE != 0 {
                        return Some((r.icon, (r.icon < 0).then(|| (dir.clone(), r.name.clone(), r.dir)), i, None));
                    }
                    None
                });
                if let Some((cached, fetch, i, thumb_list)) = need_icon {
                    let sys = match fetch {
                        Some((dir, name, is_dir)) if !desk() => icon_soon(h, &dir, i, &name, is_dir),
                        Some((dir, name, is_dir)) => {
                            let idx = icon_of(&dir.join(&name), is_dir);
                            store_row_icon(&dir, i, &name, is_dir, idx);
                            idx
                        }
                        None => cached,
                    };
                    it.iImage = match thumb_list {
                        Some((himl, false)) => thumb_icon(himl, sys).unwrap_or(I_IMAGENONE),
                        Some((ghiml, true)) => thumb_icon_grouped(ghiml, sys).unwrap_or(I_IMAGENONE),
                        None if desk() => desktop_icon(sys),
                        None => sys,
                    };
                }
            }
            LVN_ODFINDITEMW if nm.hwndFrom == list => {
                // typing a name in the list selects the matching row (#81, #130); -1 = no match, the selection stays
                let f = &*(lp as *const NMLVFINDITEMW);
                if f.lvfi.flags & (LVFI_STRING | LVFI_PARTIAL) == 0 || f.lvfi.psz.is_null() { return -1; }
                let mut n = 0;
                while *f.lvfi.psz.add(n) != 0 { n += 1; }
                let typed = String::from_utf16_lossy(std::slice::from_raw_parts(f.lvfi.psz, n));
                TYPED.set(Some(std::time::Instant::now()));
                let start = usize::try_from(f.iStart).unwrap_or(0);
                let hit = ST.with(|c| c.try_borrow().ok().and_then(|st| {
                    let drives = this_pc(&st.dir) && !ui::searching(); // a drive is found by its label and by its letter
                    find_row(st.rows.len(), start, &typed, |i| st.rows.get(i).filter(|r| !r.hdr).into_iter()
                        .flat_map(move |r| [Some(shown_name(&r.name, desk())), drives.then(|| ui::drive_text(&r.name, 0))]).flatten())
                }));
                return hit.map_or(-1, |i| i as LRESULT);
            }
            LVN_ITEMACTIVATE => {
                let a = &*(lp as *const NMITEMACTIVATE);
                open_row(h, a.iItem, a.uKeyFlags);
            }
            NM_CLICK | NM_DBLCLK if nm.hwndFrom == list && !desk() => {
                let a = &*(lp as *const NMITEMACTIVATE);
                if a.iItem >= 0 {
                    // a click on a date heading folds or unfolds its group (details view; the icon view's groups do this themselves)
                    if nm.code == NM_CLICK {
                        let b = ST.with_borrow(|st| usize::try_from(a.iItem).ok().and_then(|i| st.rows.get(i)).filter(|r| r.hdr).map(|r| r.grp as usize));
                        if let Some(b) = b { toggle_collapse(h, b); return 1; }
                    }
                } else if (nm.code == NM_CLICK) == single_click() && !(nm.code == NM_CLICK && ui::in_grouped_margin_press()) {
                    // a double click on empty space (a single one in single-click mode) goes up one folder, like QTTabBar (#139)
                    PostMessageW(h, WM_NAV, 4, 0);
                }
            }
            NM_RCLICK if nm.hwndFrom == list && !desk() => {
                let a = &*(lp as *const NMITEMACTIVATE);
                let mut at = a.ptAction;
                windows_sys::Win32::Graphics::Gdi::ClientToScreen(list, &mut at);
                list_menu(h, a.iItem as isize, at);
                return 1; // else WM_CONTEXTMENU opens a second menu (#262)
            }
            LVN_COLUMNCLICK => {
                if showing_drives() { return 0; } // volumes stay in drive-letter order
                let c = (*(lp as *const NMLISTVIEW)).iSubItem as usize;
                let asc = if SORT_COL.load(Relaxed) == c { !SORT_ASC.load(Relaxed) } else { true };
                sort_column(h, list, c, asc);
            }
            code if code == LVN_BEGINDRAG || (code == LVN_BEGINRDRAG && !desk()) => {
                ui::finish_pending_shift(list);
                let (_, _, paths) = selected();
                let paths = match real_paths(&paths) { Ok(p) => p, Err(e) => { warn(h, &e); return 0; } }; // out of a zip: real files first
                drag_log(&format!("BEGINDRAG desk={} selected={}", desk(), paths.len()));
                if desk() && paths.is_empty() { // only the Recycle Bin: no file for OLE (#261)
                    let p = (*(lp as *const NMLISTVIEW)).ptAction;
                    desk::drag_start((p.x, p.y));
                    desk::drag_icon(h, list);
                }
                if !paths.is_empty() {
                    let is_desk = desk();
                    if is_desk {
                        let p = (*(lp as *const NMLISTVIEW)).ptAction;
                        desk::drag_start((p.x, p.y));
                        desk::drag_preview_begin(list);
                    }
                    // Desktop drags draw their own snapped target preview; the OLE drag gets no separate floating image.
                    let r = if is_desk { sh::drag(h, std::ptr::null_mut(), &paths) } else { sh::drag(h, list as _, &paths) };
                    drag_log(&format!("drag finished: {r:?}"));
                    if desk() { desk::forget_if_cancelled(); }
                    // dropped on the desktop itself: the icons were moved (or went into a folder icon), no reload needed
                    let handled = is_desk && desk::drag_end(h, list);
                    drag_log(&format!("moved on the desktop: {handled}"));
                    if !handled { after_job(h); }
                }
            }
            LVN_KEYDOWN => {
                return 0; // handled in the message loop via handle_list_key

            }
            LVN_BEGINLABELEDITW => {
                EDITING.take();
                if showing_drives() { return 1; }
                let idx = usize::try_from((*(lp as *const NMLVDISPINFOW)).item.iItem).ok();
                let row = idx.and_then(|i| ST.with_borrow(|st| st.rows.get(i).map(|r| (r.hdr, r.dir, r.name.clone()))));
                if row.as_ref().is_some_and(|(hdr, _, name)| *hdr || name == BIN) { return 1; } // a heading or the Recycle Bin cannot be renamed
                let orig = row.as_ref().map(|r| r.2.clone());
                EDITING.set(orig.clone().map(|name| (cur_dir(), name)));
                let e = SendMessageW(list, LVM_GETEDITCONTROL, 0, 0) as HWND;
                if e != 0 as HWND {
                    LABEL_OLD.store(SetWindowLongPtrW(e, GWLP_WNDPROC, label_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
                    if let (Some(i), Some((_, is_dir, name))) = (idx, row) {
                        if desk() { desk_alpha::begin_rename(list, e, i, is_dir, &name); } // widen the box for the full name (#682)
                        else { ui::begin_rename(list, e, i, is_dir, &name); }
                    }
                    if let Some((at, for_name, typed)) = RETRY.with_borrow_mut(|r| r.take()) {
                        if idx == Some(at) && orig.as_deref() == Some(for_name.as_str()) {
                            // a refused rename reopening (#683): the typed text back in, selected to fix; posted so it lands after begin_rename's own label and selection
                            let _ = wm::LABEL_FULL.post(e as isize, (w(&typed), usize::MAX)); // usize::MAX: select it all
                        }
                    }
                }
                if desk() { desk_alpha::request_render(list); }
            }
            LVN_ENDLABELEDITW => {
                ui::end_rename(list);
                let it = &(*(lp as *const NMLVDISPINFOW)).item;
                // the rows may have shifted under the name box (a reload): go by the name it opened on, never by the index
                let row = EDITING.take().and_then(|(dir, old)| ST.with_borrow(|st| {
                    if st.dir != dir { return None; }
                    let i = st.rows.iter().position(|r| !r.hdr && r.name == old)?;
                    Some((i, dir, old, st.rows[i].dir))
                }));
                if !it.pszText.is_null() {
                    let new = wstr(it.pszText);
                    if !new.is_empty() && ui::has_invalid_name_chars(&new) {
                        // refused (#683): returning FALSE ends this editor, so retry_rename reopens it on the typed text with an explanation; separators alone would also move the item
                        if let Some((i, _, orig, _)) = row {
                            RETRY.with_borrow_mut(|r| *r = Some((i, orig, new)));
                            PostMessageW(h, WM_RETRY, 0, 0);
                        }
                    } else if !new.is_empty() {
                        if let Some((_, dir, old, is_dir)) = row {
                            let from = exact::row_path(&dir, &old);
                            let new = ui::keep_link_ext(&from, new);
                            let old_file = from.file_name().map(exact::show_name).unwrap_or_default();
                            if new != old_file {
                                RENAMING.store(true, Relaxed);
                                let (outcome, name) = desk::rename_file(h, &from, &new);
                                RENAMING.store(false, Relaxed);
                                match outcome {
                                    sh::Outcome::Done => {
                                        record_rename(&from, name.as_deref());
                                        match name {
                                            Some(name) if !desk() => renamed(h, &old, &from, &name, &dir, is_dir),
                                            // the desktop maps its saved cells by name: reload there; a folder window keeps the row in place, unless its folder was merged into another
                                            _ => _ = PostMessageW(h, WM_APP, 0, 0),
                                        }
                                    }
                                    sh::Outcome::Failed(e) if exact::beyond_shell(&from) => warn(h, &e),
                                    _ => {} // shell reports failures itself; cancelled does nothing
                                }
                            }
                        }
                    }
                }
                if desk() { desk_alpha::request_render(list); }
            }
            _ => {}
        }
        0
}

/// The menu for row `i` (-1: none) of a folder window, opened at `at` (screen): a drive's own menu, the item menu of the
/// selection, or the background menu. A right click and the keyboard (#670) both open it.
unsafe fn list_menu(h: HWND, i: isize, at: POINT) {
    if showing_drives() {
        if let Some(drive) = drive_at(i) {
            let menu = CreatePopupMenu();
            menu::item(menu, 1, "\u{E838}", t!("Открыть", "Open", ar: "فتح", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити"), false);
            menu::item(menu, 3, "\u{E8A7}", open_tab_label(), false);
            menu::item(menu, 2, "\u{E946}", t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості"), false);
            match menu::track(h, menu) { 1 => go(h, drive), 3 => tab_open(drive), 2 => properties(&drive), _ => {} }
        } else { bg_menu(h, Some(at)); }
        return;
    }
    let (_, dir, paths) = selected();
    if !paths.is_empty() { item_menu(h, &dir, &paths, Some(at)); }
    else { bg_menu(h, Some(at)); }
}

/// The context-menu key and Shift+F10 in a folder window: the menu under the focused selected row, or the background menu
/// at the list's corner when nothing is selected. The desktop has its own desk::context_menu (#670).
pub(crate) unsafe fn keyboard_menu(h: HWND, list: HWND) {
    let (i, at) = under_selected(list);
    list_menu(h, i, at);
}

/// The focused selected row and the screen point under its name; -1 and the list's corner when nothing is selected.
pub(crate) unsafe fn under_selected(list: HWND) -> (isize, POINT) {
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let i = put(list, LVM_GETNEXTITEM, usize::MAX, (LVNI_FOCUSED | LVNI_SELECTED) as isize);
    let mut r = RECT { left: LVIR_LABEL as i32, ..std::mem::zeroed() };
    let mut at = if i >= 0 && put(list, LVM_GETITEMRECT, i as usize, &mut r as *mut _ as isize) != 0 { POINT { x: r.left, y: r.bottom } } else { POINT { x: ui::sc(8), y: ui::sc(8) } };
    ClientToScreen(list, &mut at);
    (i, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The row the list is told when `typed` is typed with the search starting at row `start`.
    fn typed_row(start: i32, typed: &str) -> isize {
        let text = w(typed);
        let mut f: NMLVFINDITEMW = unsafe { std::mem::zeroed() }; // no window: `hwndFrom` is null, like `ST.list` in a test
        f.hdr.code = LVN_ODFINDITEMW;
        f.iStart = start;
        f.lvfi.flags = LVFI_STRING | LVFI_PARTIAL;
        f.lvfi.psz = text.as_ptr();
        unsafe { on_notify(ptr::null_mut(), &f as *const _ as LPARAM) }
    }

    fn show(dir: &str, names: &[&str]) {
        ST.with_borrow_mut(|st| {
            st.dir = PathBuf::from(dir);
            st.rows = names.iter().map(|n| Row { display_date: None, name: n.to_string(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        });
    }

    #[test]
    fn typing_selects_by_the_name_the_list_shows() {
        // search results carry whole paths, the list shows the file names
        show(r"C:\", &[r"C:\a\report.txt", r"C:\b\tool.lnk"]);
        ui::set_search(Some("o".into()));
        assert_eq!(typed_row(0, "rep"), 0);
        assert_eq!(typed_row(0, "Tool"), 1);
        assert_eq!(typed_row(0, "c"), -1, "no shown name starts with the drive letter");
        ui::set_search(None);
        // a folder
        show(r"C:\a", &["notes.txt", "report.txt", "Reports"]);
        assert_eq!(typed_row(0, "rep"), 1);
        assert_eq!(typed_row(2, "rep"), 2);
        assert_eq!(typed_row(0, "x"), -1);
        // This PC: by the volume label and by the letter
        show(THIS_PC, &[r"C:\", r"D:\"]);
        ui::DRIVES.set([(r"C:\", "System (C:)"), (r"D:\", "Games (D:)")].map(|(root, title)| ui::Drive { root: root.into(), title: title.into(), kind: "", cap: None, icon: 0, sys: -1 }).into());
        assert_eq!(typed_row(0, "games"), 1);
        assert_eq!(typed_row(0, "d"), 1);
        assert_eq!(typed_row(0, "c"), 0);
        ui::DRIVES.take();
        show("", &[]);
    }
}
