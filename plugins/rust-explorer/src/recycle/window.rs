//! rust-explorer --bin: window procedure and Recycle Bin unit tests.

use super::follow;
use super::paint::{draw, enabled, label, paint, sort};
use super::ui::{apply, command, create, drop_big_icon, hit, invalidate_header, layout, reload, selected, style_edit};
use super::*;
#[cfg(test)]
use super::paint::matches;
use crate::{menu, put, SORT_ASC, SORT_COL};
use windows_sys::Win32::{Graphics::Gdi::*, UI::{Controls::*, Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT}, WindowsAndMessaging::*}};

pub(super) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let style_changed = m == winrust_common::style::msg() || (m == WM_SETTINGCHANGE && wp == SPI_SETNONCLIENTMETRICS as usize);
    let windows_changed = (m == WM_THEMECHANGED || (m == WM_SETTINGCHANGE && wp == 0))
        && winrust_common::style::refresh_windows_look();
    if style_changed || windows_changed {
        // the topbar switched the WinRust style: new colours and fonts now, like the file manager
        if style_changed { crate::ownstyle::load(); winrust_common::style::reload(); }
        let old = FONTS.replace([0; 4]);
        for f in old.into_iter().filter(|&f| f != 0) { DeleteObject(f as _); }
        style_edit(EDIT.get());
        crate::ui::restyle(h);
        winrust_common::icons::apply(h, 1);
        layout(h);
        return 0;
    }
    match m {
        WM_CREATE => { create(h); follow::watch(h); 0 }
        follow::WM_BIN_CHANGED => { follow::refresh(h); 0 }
        follow::WM_BIN_NEWS => {
            let news = *Box::from_raw(lp as *mut follow::News);
            if wp as u64 == GEN.get() { follow::show(h, news); }
            0
        }
        WM_BIN_LOADED => {
            let mut all = *Box::from_raw(lp as *mut Vec<Item>);
            if wp as u64 == GEN.get() {
                sort(&mut all, SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed));
                ALL.set(all);
                LOADING.set(false);
                KillTimer(h, TIMER_LOAD);
                drop_big_icon(); // full / empty may have changed
                apply(h);
                if MISSED.replace(false) { follow::refresh(h); }
            }
            0
        }
        WM_TIMER if wp == TIMER_LOAD => {
            if LOADING.get() { invalidate_header(h); } else { KillTimer(h, TIMER_LOAD); }
            0
        }
        WM_COMMAND if wp & 0xFFFF == EDIT_ID => {
            match (wp >> 16) as u32 {
                EN_CHANGE => {
                    let mut buf = [0u16; 512];
                    let n = GetWindowTextW(EDIT.get(), buf.as_mut_ptr(), 512).max(0) as usize;
                    QUERY.set(String::from_utf16_lossy(&buf[..n]));
                    apply(h);
                }
                EN_SETFOCUS | EN_KILLFOCUS => { InvalidateRect(h, ptr::null(), 0); } // the accent ring
                _ => {}
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            SetTextColor(dc, crate::ui::pal().text);
            SetBkColor(dc, crate::ui::pill());
            if EDIT_BRUSH.get() == 0 { EDIT_BRUSH.set(CreateSolidBrush(crate::ui::pill()) as isize); }
            EDIT_BRUSH.get()
        }
        WM_SIZE => { layout(h); 0 }
        WM_ERASEBKGND => 1, // WM_PAINT covers it all, double buffered
        WM_PAINT => { paint(h); 0 }
        WM_GETMINMAXINFO => {
            let mm = &mut *(lp as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT { x: crate::ui::sc(820), y: crate::ui::sc(420) };
            0
        }
        WM_MOUSEMOVE => {
            let id = hit(h, lp);
            if HOT.replace(id) != id {
                let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut tme);
                InvalidateRect(h, ptr::null(), 0);
            }
            0
        }
        super::WM_MOUSELEAVE => { if HOT.replace(0) != 0 { InvalidateRect(h, ptr::null(), 0); } 0 }
        WM_SETCURSOR if HOT.get() != 0 && enabled(HOT.get()) => { SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND)); 1 }
        WM_LBUTTONUP => {
            let id = hit(h, lp);
            if id != 0 && enabled(id) { command(h, id); }
            0
        }
        WM_DRAWITEM | WM_MEASUREITEM if menu::message(h, m, lp) => 1,
        WM_NOTIFY => {
            let nm = &*(lp as *const NMHDR);
            let list = LIST.get();
            if nm.hwndFrom != list { return DefWindowProcW(h, m, wp, lp); }
            match nm.code {
                NM_CUSTOMDRAW => return draw(lp),
                LVN_BEGINDRAG => {
                    let sel = selected();
                    let mut paths: Vec<PathBuf> = ITEMS.with_borrow(|v| sel.iter().filter_map(|&i| v.get(i).map(|it| it.data.clone())).collect());
                    // shortcut: one drag takes one drive's bin (the shell needs one parent folder)
                    if let Some(first) = paths.first().and_then(|p| p.parent()).map(Path::to_path_buf) { paths.retain(|p| p.parent() == Some(first.as_path())); }
                    if !paths.is_empty() { let _ = crate::sh::drag(h as _, list as _, &paths); reload(h); }
                }
                LVN_ITEMCHANGED => { InvalidateRect(h, ptr::null(), 0); } // the buttons follow the selection
                LVN_COLUMNCLICK => {
                    let c = (*(lp as *const NMLISTVIEW)).iSubItem as usize;
                    let asc = if SORT_COL.load(Relaxed) == c { !SORT_ASC.load(Relaxed) } else { c != 2 && c != 3 }; // dates and sizes start big
                    SORT_COL.store(c, Relaxed);
                    SORT_ASC.store(asc, Relaxed);
                    ALL.with_borrow_mut(|v| sort(v, c, asc));
                    apply(h);
                    InvalidateRect(put(list, LVM_GETHEADER, 0, 0) as HWND, ptr::null(), 0);
                }
                LVN_KEYDOWN => {
                    use winrust_common::shortcuts::{current_mods, get, Action};
                    let vk = (*(lp as *const NMLVKEYDOWN)).wVKey as u32;
                    let mods = current_mods();
                    if get(Action::ExplorerRefresh).matches(mods, vk) {
                        reload(h);
                    } else if get(Action::ExplorerSearch).matches(mods, vk) {
                        SetFocus(EDIT.get());
                    } else {
                        match vk {
                            0x2E => command(h, DELETE),
                            0x0D => command(h, RESTORE),
                            0x41 if mods == winrust_common::shortcuts::MOD_CONTROL => {
                                let mut all: LVITEMW = std::mem::zeroed();
                                (all.stateMask, all.state) = (LVIS_SELECTED, LVIS_SELECTED);
                                put(list, LVM_SETITEMSTATE, usize::MAX, &all as *const _ as isize);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            0
        }
        // a right click, the menu key or Shift+F10 (lp -1: under the selected row)
        WM_CONTEXTMENU if wp as HWND == LIST.get() => {
            if !selected().is_empty() {
                let pm = CreatePopupMenu();
                menu::item(pm, RESTORE, "\u{E7A7}", label(RESTORE), false);
                menu::item(pm, DELETE, "\u{E74D}", t!("Удалить навсегда", "Delete permanently", ja: "完全に削除", pt: "Excluir permanentemente", zh: "永久删除", es: "Eliminar permanentemente", de: "Endgültig löschen", fr: "Supprimer définitivement", tr: "Kalıcı olarak sil", tw: "永久刪除", uk: "Видалити остаточно", ar: "حذف نهائي", it: "Elimina definitivamente"), false);
                let id = menu::track_at(h, pm, (lp as i32 == -1).then(|| crate::handlers::under_selected(LIST.get()).1));
                if id > 0 { command(h, id as usize); }
            }
            0
        }
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt; // creation_flags: the test exe has no console, so a console child would open a window

    fn v2(path: &str) -> Vec<u8> {
        let p: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut b = [2u64, 1234, 99].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        b.extend((p.len() as u32).to_le_bytes());
        b.extend(p.iter().flat_map(|c| c.to_le_bytes()));
        b
    }

    #[test]
    fn a_folder_with_a_junction_is_deleted_and_the_target_stays() {
        let d = std::env::temp_dir().join(format!("rx-bin-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("item")).unwrap();
        std::fs::create_dir_all(d.join("target")).unwrap();
        std::fs::write(d.join("target/keep.txt"), "x").unwrap();
        let ok = std::process::Command::new("cmd").creation_flags(0x0800_0000).args(["/c", "mklink", "/J"]).arg(d.join("item").join("link")).arg(d.join("target")).output().unwrap().status.success();
        assert!(ok, "mklink /J");
        super::remove_all(&d.join("item")).unwrap();
        assert!(!d.join("item").exists());
        assert!(d.join("target/keep.txt").is_file(), "the junction's target is not the bin's to delete");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_bin_can_be_emptied_while_a_search_finds_nothing() {
        use super::{enabled, ALL, EMPTY, ITEMS, RESTORE_ALL};
        assert!(!enabled(EMPTY), "an empty bin");
        ALL.with_borrow_mut(|v| v.push(super::Item { info: "i".into(), data: "d".into(), orig: "o".into(), size: 1, deleted: 1, dir: false, icon: -1 }));
        assert!(ITEMS.with_borrow(|v| v.is_empty()) && enabled(EMPTY) && !enabled(RESTORE_ALL)); // no row shown, one item in the bin
    }

    #[test]
    fn reads_info_files() {
        assert_eq!(super::parse_info(&v2(r"C:\Users\a\Отчёт.txt")), Some((1234, 99, r"C:\Users\a\Отчёт.txt".into())));
        let mut v1 = [1u64, 5, 7].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        v1.extend(r"D:\x".encode_utf16().chain(std::iter::repeat(0)).take(260).flat_map(|c| c.to_le_bytes()));
        assert_eq!(super::parse_info(&v1), Some((5, 7, r"D:\x".into())));
        assert!(super::parse_info(&v2("")).is_none()); // no path
        assert!(super::parse_info(&v2(r"C:\a")[..30]).is_none()); // cut short
        assert!(super::parse_info(&[3u8; 40]).is_none()); // unknown version
    }

    #[test]
    fn drop_from_bin_gets_the_old_name_back() {
        use std::fs;
        let d = std::env::temp_dir().join(format!("rx-bin-drop-{}", std::process::id()));
        fs::create_dir_all(d.join("to")).unwrap();
        fs::write(d.join("$RAB.txt"), "x").unwrap();
        fs::write(d.join("$IAB.txt"), v2("C:/old/note.txt")).unwrap();
        super::restore_into(&d.join("$RAB.txt"), &d.join("to")).unwrap();
        assert!(d.join("to").join("note.txt").is_file() && !d.join("$IAB.txt").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_move_past_max_path_works_and_never_overwrites() {
        let d = std::env::temp_dir().join(format!("rx-long-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let deep = d.join("n".repeat(100)).join("m".repeat(100));
        std::fs::create_dir_all(&deep).unwrap();
        let (from, to) = (d.join("a.txt"), deep.join(format!("{}.txt", "f".repeat(60))));
        std::fs::write(&from, "a").unwrap();
        super::move_no_replace(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "a");
        std::fs::write(&from, "b").unwrap();
        let e = super::move_no_replace(&from, &to).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "a");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn restore_picks_a_free_name() {
        use std::path::Path;
        let taken = |p: &Path| [r"C:\a\b.txt", r"C:\a\b (2).txt"].contains(&p.to_str().unwrap());
        assert_eq!(super::free_name(Path::new(r"C:\a\c.txt"), taken), Path::new(r"C:\a\c.txt"));
        assert_eq!(super::free_name(Path::new(r"C:\a\b.txt"), taken), Path::new(r"C:\a\b (3).txt"));
    }

    #[test]
    fn search_matches_every_word_of_the_path() {
        let it = super::Item { info: Default::default(), data: Default::default(), orig: r"C:\Users\a\Desktop\YoloTask\frame_0057.jpg".into(), size: 0, deleted: 0, dir: false, icon: -1 };
        assert!(super::matches(&it, ""));
        assert!(super::matches(&it, "FRAME yolo"));
        assert!(super::matches(&it, "  desktop  "));
        assert!(!super::matches(&it, "frame png"));
    }

    #[test]
    fn sorts_by_column() {
        use std::path::PathBuf;
        let it = |p: &str, t: u64, s: u64| super::Item { info: PathBuf::new(), data: PathBuf::new(), orig: p.into(), size: s, deleted: t, dir: false, icon: -1 };
        let mut v = vec![it(r"C:\b\x.txt", 1, 30), it(r"C:\a\Y.txt", 3, 10), it(r"D:\c\a.txt", 2, 20)];
        let names = |v: &[super::Item]| v.iter().map(|i| i.orig.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        super::sort(&mut v, 2, false);
        assert_eq!(names(&v), ["Y.txt", "a.txt", "x.txt"]); // newest deletion first
        super::sort(&mut v, 0, true);
        assert_eq!(names(&v), ["a.txt", "x.txt", "Y.txt"]); // names ignore case
        super::sort(&mut v, 3, false);
        assert_eq!(names(&v), ["x.txt", "a.txt", "Y.txt"]);
    }
}
