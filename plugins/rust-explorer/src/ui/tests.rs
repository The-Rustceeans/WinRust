#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

#[cfg(test)]
mod nav_tests {
    #[test]
    fn pane_scroll_stays_inside_the_list() {
        use super::nav_clamp;
        assert_eq!(nav_clamp(0, -50, 900, 400), 0);
        assert_eq!(nav_clamp(0, 50, 900, 400), 50);
        assert_eq!(nav_clamp(480, 50, 900, 400), 500);
        assert_eq!(nav_clamp(500, 0, 300, 400), 0); // everything fits
    }

    #[test]
    fn pane_width_clamps_to_min_max_and_window() {
        use super::{clamp_nav_w, NAV_MAX_W, NAV_MIN_W, NAV_W};
        assert_eq!(clamp_nav_w(NAV_W, 1200, 1.0), NAV_W);
        assert_eq!(clamp_nav_w(50, 1200, 1.0), NAV_MIN_W);
        assert_eq!(clamp_nav_w(900, 1200, 1.0), NAV_MAX_W);
        assert_eq!(clamp_nav_w(480, 761, 1.0), 441); // leaves 320 DIP for the file list
        assert_eq!(clamp_nav_w(400, 1522, 2.0), 400); // 1522px at 200% DPI = 761 DIP
    }

    #[test]
    fn pins_and_favorites_have_separate_drag_ranges_and_gaps() {
        use super::{FAVORITES, FAVORITE_GLYPH, NAVSCROLL, NavItem, PIN_COUNT, drag_gap, drag_range, set_dpi};
        use super::nav_pins::NAV;
        let _spacing = crate::compact::TESTING.lock().unwrap_or_else(|e| e.into_inner());
        set_dpi(96);
        NAVSCROLL.set(0);
        let item = |path: &str, glyph: &'static str| NavItem { title: path.into(), path: path.into(), glyph, cap: None, sec: None };
        NAV.with_borrow_mut(|n| *n = vec![
            item("", ""), // 0: Quick access heading
            item(r"C:\Users\me", "\u{E80F}"), // 1: Home
            item(r"C:\Desktop", "\u{E7F4}"), // 2: pin 0
            item(r"C:\Downloads", "\u{E896}"), // 3: pin 1
            item(FAVORITES, "\u{E70D}"), // 4: Favorites toggle
            item(r"C:\Work", FAVORITE_GLYPH), // 5: fav 0
            item(r"C:\Docs", FAVORITE_GLYPH), // 6: fav 1
            item(r"C:\Art", FAVORITE_GLYPH), // 7: fav 2
        ]);
        PIN_COUNT.set(2);
        assert_eq!(drag_range(0), None);
        assert_eq!(drag_range(1), None);
        assert_eq!(drag_range(2), Some(2..4));
        assert_eq!(drag_range(3), Some(2..4));
        assert_eq!(drag_range(4), None);
        assert_eq!(drag_range(5), Some(5..8));
        assert_eq!(drag_range(7), Some(5..8));
        // Gap 0 above first favorite, 1 between first and second, 3 below last
        let y_fav0 = 8 + 32 + 34 * 4; // top padding + heading + Home + 2 pins + Favorites row
        assert_eq!(drag_gap(y_fav0, 5..8), 0);
        assert_eq!(drag_gap(y_fav0 + 17, 5..8), 1);
        assert_eq!(drag_gap(y_fav0 + 34 * 3, 5..8), 3);
        // Single favorite is not draggable
        NAV.with_borrow_mut(|n| n.truncate(6));
        assert_eq!(drag_range(5), None);
        NAV.with_borrow_mut(|n| n.clear());
        PIN_COUNT.set(0);
    }
}

#[cfg(test)]
mod rename_tests {
    use super::{has_invalid_name_chars, stem_utf16_len};

    #[test]
    fn selects_stem_for_files_and_full_name_for_dirs_and_dotfiles() {
        assert_eq!(stem_utf16_len("WORD1.exe", false), 5);
        assert_eq!(stem_utf16_len("archive.tar.gz", false), 11);
        assert_eq!(stem_utf16_len(".gitignore", false), 10);
        assert_eq!(stem_utf16_len("README", false), 6);
        assert_eq!(stem_utf16_len("v0.8.3", true), 6);
        assert_eq!(stem_utf16_len("新建文档.txt", false), 4);
        assert_eq!(stem_utf16_len(r"C:\v1.0\report.pdf", false), 6); // a search hit
    }

    #[test]
    fn refuses_windows_reserved_name_characters() {
        for bad in ["a\\b", "a/b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\tb", "a\u{1f}b"] {
            assert!(has_invalid_name_chars(bad), "{bad:?}");
        }
        assert!(!has_invalid_name_chars("a file (copy) [1].txt"));
        assert!(!has_invalid_name_chars("新建文档.txt"));
        assert!(!has_invalid_name_chars(""));
    }
}

#[cfg(test)]
mod column_tests {
    use super::*;

    #[test]
    fn a_folder_is_not_inside_one_whose_name_it_starts_with() {
        for (dir, root) in [(r"c:\work", r"c:\work"), (r"c:\work\a", r"c:\work"), (r"c:\work", r"c:\"), (RECENT, RECENT)] {
            assert!(is_inside(dir, root), "{dir} / {root}");
        }
        assert!(!is_inside(r"c:\work2", r"c:\work"));
        assert!(!is_inside(r"c:\", r"c:\work"));
    }

    #[test]
    fn detail_columns_fit_their_content_and_name_takes_the_rest() {
        // a wide list: the detail columns keep their wanted widths, Name gets the rest
        assert_eq!(column_widths(900, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]), [640, 120, 80, 60]);
        // a narrow list: the detail columns shrink toward their header widths, Name stays usable
        let w = column_widths(420, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]);
        assert_eq!(w[0], 200);
        assert!(w[1] >= 100 && w[1] <= 120);
        assert!(w[2] >= 60 && w[2] <= 80);
        assert!(w[3] >= 50 && w[3] <= 60);
        assert_eq!(w.iter().sum::<i32>(), 420, "the columns fit the list exactly");
        // rounding up: both detail columns round up and would be one pixel too wide without settling
        let w = column_widths(411, [101, 61, 50], [100, 60, 50], 200, [2, 0, 1]);
        assert_eq!(w, [200, 100, 61, 50]);
        assert_eq!(w.iter().sum::<i32>(), 411, "rounding never makes the columns wider than the list");
        // narrower than Name plus the headers: no column is cut, the type goes first, then the date, then the size
        assert_eq!(column_widths(409, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]), [259, 100, 0, 50]);
        assert_eq!(column_widths(349, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]), [239, 0, 60, 50], "the type fits where the date does not");
        assert_eq!(column_widths(300, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]), [250, 0, 0, 50]);
        assert_eq!(column_widths(349, [120, 80, 60], [100, 60, 50], 200, [0, 2, 1]), [249, 100, 0, 0], "drives: the free space stays longest");
        assert_eq!(column_widths(249, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]), [249, 0, 0, 0]);
        // narrower than Name itself: Name takes the whole list
        let w = column_widths(150, [120, 80, 60], [100, 60, 50], 200, [2, 0, 1]);
        assert_eq!(w, [150, 0, 0, 0]);
        assert_eq!(column_widths(150, [120, 80, 60], [100, 60, 50], 100, [2, 0, 1]), [100, 0, 0, 50]);
    }

    #[test]
    fn a_drag_stops_at_the_column_minimums_and_the_neighbours_follow() {
        let mins = [200, 130, 90, 70];
        // all detail columns are at their minimums: Name cannot grow
        assert_eq!(resized([500, 130, 90, 70], mins, 0, 520), None);
        // Name shrinks toward its minimum and Date modified takes the room
        assert_eq!(resized([500, 130, 90, 70], mins, 0, 450), Some([450, 180, 90, 70]));
        assert_eq!(resized([500, 130, 90, 70], mins, 0, 100), Some([200, 430, 90, 70]));
        // Date modified is at its minimum already: a drag left changes nothing
        assert_eq!(resized([500, 130, 90, 70], mins, 1, 100), None);
        // Name grows: Date modified shrinks first, then Type, then Size, and the drag stops
        assert_eq!(resized([500, 200, 150, 100], mins, 0, 600), Some([600, 130, 120, 100]));
        assert_eq!(resized([500, 200, 150, 100], mins, 0, 700), Some([660, 130, 90, 70]));
        // Date modified grows: Type gives the room; Type grows: Size gives it; Size is the last column
        assert_eq!(resized([500, 200, 150, 100], mins, 1, 250), Some([500, 250, 100, 100]));
        assert_eq!(resized([500, 200, 150, 100], mins, 2, 300), Some([500, 200, 180, 70]));
        assert_eq!(resized([500, 200, 150, 100], mins, 2, 400), Some([500, 200, 180, 70]));
        assert_eq!(resized([500, 200, 150, 100], mins, 3, 300), None);
        // a shrink below the minimum stops at the minimum and gives the rest to the next column
        assert_eq!(resized([500, 200, 150, 100], mins, 1, 50), Some([500, 130, 220, 100]));
        // whatever the drag, the four widths still sum to the list width
        for k in 0..3 {
            for target in [0, 50, 100, 150, 200, 300, 500, 900] {
                if let Some(w) = resized([500, 200, 150, 100], mins, k, target) {
                    assert_eq!(w.iter().sum::<i32>(), 950, "drag {k} to {target}");
                    assert!(w.iter().zip(mins).all(|(a, b)| *a >= b), "drag {k} to {target}: {w:?}");
                }
            }
        }
    }
}

#[cfg(test)]
mod heading_tests {
    use super::*;

    #[test]
    fn heading_rows_are_one_height_folded_or_not() {
        // after fit_group_metrics a folded group's box (native band + bottom border) is already one row tall
        let rows = heading_rows(vec![(1, 0, true, 26), (0, 45, false, 71)], 800, 600, 45);
        assert_eq!(rows.len(), 2);
        assert!((rows[0].1.top, rows[0].1.bottom, rows[0].1.left, rows[0].1.right, rows[0].2) == (0, 45, 0, 800, true));
        assert!((rows[1].1.top, rows[1].1.bottom, rows[1].2) == (45, 90, false));
    }

    #[test]
    fn heading_rows_never_overlap_a_shorter_next_group() {
        // a group sits closer than one row (e.g. a folded band without the bottom border): the row stops there
        let rows = heading_rows(vec![(0, 0, false, 26), (2, 126, false, 152), (1, 100, true, 126)], 800, 600, 45);
        assert_eq!((rows[0].1.top, rows[0].1.bottom), (0, 45));
        assert_eq!((rows[1].1.top, rows[1].1.bottom), (100, 126));
        assert_eq!((rows[2].1.top, rows[2].1.bottom), (126, 171));
    }

    #[test]
    fn heading_rows_stay_inside_the_view() {
        let rows = heading_rows(vec![(0, 0, true, 26)], 800, 30, 45);
        assert_eq!((rows[0].1.top, rows[0].1.bottom), (0, 30));
        assert!(heading_rows(vec![], 800, 600, 45).is_empty());
    }

    /// A reload of the grouped icon view keeps the scroll, and only the painted items ask for their pictures.
    #[test]
    fn grouped_icons_reload_in_place_and_load_pictures_lazily() {
        thread_local!(static ASKED: Cell<usize> = const { Cell::new(0) });
        unsafe extern "system" fn count(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if m == WM_NOTIFY && (*(lp as *const NMHDR)).code == LVN_GETDISPINFOW && (*(lp as *const NMLVDISPINFOW)).item.mask & LVIF_IMAGE != 0 {
                ASKED.set(ASKED.get() + 1);
            }
            DefWindowProcW(h, m, wp, lp)
        }
        unsafe {
            init_scale();
            let inst = GetModuleHandleW(ptr::null());
            let cls = w("RustExplorerReloadTest");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(count);
            wc.hInstance = inst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(0, cls.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 900, 600, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON, 0, 0, 800, 500, h, ptr::null_mut(), inst, ptr::null());
            let gl = ImageList_Create(thumb(), thumb(), ILC_COLOR32, 4, 4);
            SendMessageW(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, gl as isize);
            ST.with_borrow_mut(|st| st.groups = vec!["Today".into(), "Yesterday".into()]);
            ST.with_borrow_mut(|st| st.rows = (0..400).map(|i| crate::Row { display_date: None, name: format!("f{i}"), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: i / 200 }).collect());
            let paint = || {
                let screen = GetDC(ptr::null_mut());
                let dc = CreateCompatibleDC(screen);
                let bmp = CreateCompatibleBitmap(screen, 800, 500);
                let old = SelectObject(dc, bmp as _);
                SendMessageW(list, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
                SelectObject(dc, old);
                DeleteObject(bmp as _);
                DeleteDC(dc);
                ReleaseDC(ptr::null_mut(), screen);
            };
            let origin = || { let mut p = POINT { x: 0, y: 0 }; SendMessageW(list, LVM_GETORIGIN, 0, &mut p as *mut _ as isize); p.y };
            fill_icon_groups(list, false);
            paint();
            let asked = ASKED.get();
            assert!(asked > 0 && asked < 200, "{asked} pictures asked for, of 400");
            SendMessageW(list, LVM_SCROLL, 0, 900);
            let was = origin();
            assert!(was > 0);
            let mark = |set: Option<isize>| {
                let mut it: LVITEMW = std::mem::zeroed();
                (it.mask, it.iItem) = (LVIF_PARAM, 5);
                if let Some(v) = set { it.lParam = v; SendMessageW(list, LVM_SETITEMW, 0, &it as *const _ as isize); }
                SendMessageW(list, LVM_GETITEMW, 0, &mut it as *mut _ as isize);
                it.lParam
            };
            mark(Some(7));
            fill_icon_groups(list, true);
            assert_eq!((origin(), mark(None)), (was, 7), "the same items stay");
            ST.with_borrow_mut(|st| st.rows[399].name = "new".into());
            fill_icon_groups(list, true);
            assert_eq!((origin(), mark(None)), (was, 7), "the other items stay when one changed");
            let text = |i: usize| {
                let mut b = [0u16; 32];
                let mut it: LVITEMW = std::mem::zeroed();
                (it.pszText, it.cchTextMax) = (b.as_mut_ptr(), 32);
                SendMessageW(list, LVM_GETITEMTEXTW, i, &mut it as *mut _ as isize);
                crate::wstr(b.as_ptr())
            };
            let top = |i: usize| { let mut p = POINT { x: 0, y: 0 }; SendMessageW(list, LVM_GETITEMPOSITION, i, &mut p as *mut _ as isize); (p.y, p.x) };
            assert_eq!(text(399), "new");
            // the first file of Yesterday was changed today: it leads Today, and an older group appears
            ST.with_borrow_mut(|st| { let mut r = st.rows.remove(200); r.grp = 0; st.rows.insert(0, r); });
            fill_icon_groups(list, true);
            assert_eq!(([0, 1, 200, 201].map(text), SendMessageW(list, LVM_GETITEMCOUNT, 0, 0)), (["f200", "f0", "f199", "f201"].map(String::from), 400));
            assert!((1..400).all(|i| top(i - 1) < top(i)), "every item stands after the one before it");
            // a group empties and goes, and comes back
            let old = ST.with_borrow_mut(|st| st.rows.split_off(201));
            fill_icon_groups(list, true);
            assert_eq!((SendMessageW(list, LVM_GETITEMCOUNT, 0, 0), SendMessageW(list, LVM_HASGROUP, 2, 0)), (201, 0));
            ST.with_borrow_mut(|st| st.rows.extend(old));
            fill_icon_groups(list, true);
            assert_eq!(text(399), "new");
            assert!((1..400).all(|i| top(i - 1) < top(i)));
            fill_icon_groups(list, false);
            assert_eq!(origin(), 0);
            DestroyWindow(h);
            ImageList_Destroy(gl);
            ST.with_borrow_mut(|st| { st.rows.clear(); st.groups.clear(); });
        }
    }

    /// A click on a check box adds an item to the selection or takes it out; one beside the box is left to the list (#2759).
    #[test]
    fn a_check_box_changes_only_its_item() {
        unsafe {
            init_scale();
            let inst = GetModuleHandleW(ptr::null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_POPUP | LVS_REPORT | LVS_OWNERDATA, 0, 0, 800, 500, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            let mut col: LVCOLUMNW = std::mem::zeroed();
            (col.mask, col.cx) = (LVCF_WIDTH, 700);
            SendMessageW(list, LVM_INSERTCOLUMNW, 0, &col as *const _ as isize);
            ST.with_borrow_mut(|st| {
                (st.main_list, st.thumbs, st.dir) = (list, false, "C:\\x".into());
                st.rows = (0..3).map(|i| crate::Row { display_date: None, name: format!("f{i}"), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: i == 2, grp: -1 }).collect();
            });
            SendMessageW(list, LVM_SETITEMCOUNT, 3, 0);
            let selected = || [0, 1, 2].map(|i| SendMessageW(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0);
            let at = |i: usize, dx: i32| {
                let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
                SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize);
                POINT { x: r.left + sc(22) + dx, y: (r.top + r.bottom) / 2 }
            };
            assert!(!checks::press(list, at(0, 0)), "switched off");
            checks::set(true);
            assert!(checks::press(list, at(0, 0)) && checks::press(list, at(1, 0)));
            assert_eq!(selected(), [true, true, false]);
            assert!(!checks::press(list, at(0, sc(60))) && !checks::press(list, at(2, 0)), "beside a box, and a group heading");
            assert!(checks::press(list, at(0, 0)));
            assert_eq!(selected(), [false, true, false]);
            // the box in the header takes all, then none; the heading does not count
            let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
            let mut r: RECT = std::mem::zeroed();
            SendMessageW(hdr, HDM_GETITEMRECT, 0, &mut r as *mut _ as isize);
            let over = |dx: i32| POINT { x: r.left + sc(22) + dx, y: (r.top + r.bottom) / 2 };
            assert!(!checks::press_all(list, hdr, over(sc(60))) && !checks::all_marked(list), "beside the box");
            assert!(checks::press_all(list, hdr, over(0)) && checks::all_marked(list));
            assert_eq!(selected()[..2], [true, true]);
            assert!(checks::press(list, at(1, 0)) && !checks::all_marked(list), "one is missing");
            assert!(checks::press_all(list, hdr, over(0)) && checks::press_all(list, hdr, over(0)));
            assert_eq!(selected(), [false; 3]);
            checks::set(false);
            DestroyWindow(list);
            ST.with_borrow_mut(|st| { st.rows.clear(); st.main_list = ptr::null_mut(); });
        }
    }

    /// A real grouped SysListView32 laid out like the grouped icon view: LVM_SETGROUPMETRICS must give a folded
    /// group the same heading row height as an unfolded one. Needs the common controls v6 manifest of the binary.
    #[test]
    fn group_metrics_make_folded_headings_as_tall_as_unfolded_ones() {
        unsafe fn group(list: HWND, id: usize, state: u32, state_mask: u32) {
            let mut g: LVGROUP = std::mem::zeroed();
            g.cbSize = size_of::<LVGROUP>() as u32;
            g.mask = LVGF_STATE;
            g.iGroupId = id as i32;
            g.stateMask = state_mask;
            g.state = state;
            SendMessageW(list, LVM_SETGROUPINFO, id, &g as *const _ as isize);
        }
        unsafe {
            init_scale();
            let inst = GetModuleHandleW(ptr::null());
            let cls = w("RustExplorerHeadingTest");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = inst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(0, cls.as_ptr(), ptr::null(), WS_OVERLAPPEDWINDOW, 0, 0, 900, 600, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!h.is_null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_ICON | LVS_SHAREIMAGELISTS, 0, 0, 860, 560, h, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            let f = font(14, 400, ui_face());
            SendMessageW(list, WM_SETFONT, f as usize, 1);
            for (i, title) in ["Today", "Yesterday", "Last week"].iter().enumerate() {
                let mut text = w(title);
                let mut g: LVGROUP = std::mem::zeroed();
                g.cbSize = size_of::<LVGROUP>() as u32;
                g.mask = LVGF_HEADER | LVGF_GROUPID | LVGF_STATE;
                g.pszHeader = text.as_mut_ptr();
                g.cchHeader = title.encode_utf16().count() as i32;
                g.iGroupId = i as i32 + 1;
                g.stateMask = LVGS_COLLAPSIBLE;
                g.state = LVGS_COLLAPSIBLE;
                SendMessageW(list, LVM_INSERTGROUP, usize::MAX, &g as *const _ as isize);
            }
            for i in 0..6usize {
                let mut text = w(&format!("item {i}"));
                let mut it: LVITEMW = std::mem::zeroed();
                it.mask = LVIF_TEXT | LVIF_GROUPID | LVIF_IMAGE;
                it.iItem = i as i32;
                it.pszText = text.as_mut_ptr();
                it.iGroupId = (i / 2) as i32 + 1;
                it.iImage = I_IMAGENONE;
                SendMessageW(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
            }
            SendMessageW(list, LVM_ENABLEGROUPVIEW, 1, 0);
            fit_group_metrics(list);
            let row = sc(ROW_H);
            let open = icon_heading_bands(list);
            assert_eq!(open.len(), 3);
            for &(_, r, folded) in &open {
                assert_eq!(r.bottom - r.top, row, "unfolded heading");
                assert!(!folded);
            }
            group(list, 2, LVGS_COLLAPSIBLE | LVGS_COLLAPSED, LVGS_COLLAPSED);
            let folded = icon_heading_bands(list);
            assert_eq!(folded.len(), 3);
            for &(_, r, _) in &folded {
                assert_eq!(r.bottom - r.top, row, "folded heading");
            }
            assert!(folded[1].2, "second heading is the folded one");
            assert_eq!((folded[1].1.top, folded[1].1.bottom), (open[1].1.top, open[1].1.bottom), "folded heading keeps its place and height");
            // a click anywhere in the folded row folds/unfolds that group, not its neighbour
            assert_eq!(heading_at(list, 10, folded[1].1.top + row / 2), Some(1));
            DestroyWindow(h);
        }
    }
}

#[cfg(test)]
mod tip_tests {
    use super::*;

    #[test]
    fn every_toolbar_button_has_a_tooltip() {
        // unit tests read Russian (lang!() in t!)
        assert_eq!(tip_text(BACK), "Назад");
        assert_eq!(tip_text(FWD), "Вперёд");
        assert_eq!(tip_text(UP), "Вверх");
        assert_eq!(tip_text(RELOAD), "Обновить");
        assert_eq!(tip_text(NEW), "Создать");
        assert_eq!(tip_text(SEARCH), "Поиск");
        assert_eq!(tip_text(VIEW), "Просмотр");
        assert_eq!(tip_text(SIDE), "Панель сведений");
        assert_eq!(tip_text(MORE), "Меню папки");
        assert_eq!(tip_text(PLUS), "Новая вкладка");
        assert_eq!(tip_text(CMD), "Вырезать");
        assert_eq!(tip_text(CMD + 1), "Копировать");
        assert_eq!(tip_text(CMD + 2), "Вставить");
        assert_eq!(tip_text(CMD + 3), "Переименовать");
        assert_eq!(tip_text(CMD + 4), "Удалить");
        assert_eq!(tip_text(CMD + 5), "Открыть PowerShell здесь");
        assert_eq!(tip_text(CMD + 6), "Открыть PowerShell от имени администратора");
        assert_eq!(tip_text(TAB), "");
        assert_eq!(tip_text(CRUMB), "");
        assert_eq!(tip_text(CLOSE), "");
    }

    #[test]
    fn a_tab_says_which_folder_it_is() {
        ST.with_borrow_mut(|st| st.tabs = [r"C:\work\src", crate::THIS_PC, r"D:\old\src"].map(|d| crate::Tab::new(d.into())).into());
        assert_eq!([0, 1, 2, 3].map(|i| tip_of(TAB + i)), [r"C:\work\src", "", r"D:\old\src", ""]);
        assert_eq!((tip_of(CLOSE), tip_of(NONE)), (String::new(), String::new()));
        ST.with_borrow_mut(|st| st.tabs.clear());
    }

    #[test]
    fn tooltip_sits_under_the_button_and_stays_on_screen() {
        let area = RECT { left: 0, top: 0, right: 1000, bottom: 800 };
        let btn = RECT { left: 100, top: 40, right: 136, bottom: 76 };
        // centered under the button
        assert_eq!(tip_pos(btn, (80, 30), area, 6), (78, 82));
        // near the right edge it shifts left, and near the bottom it flips above the button
        let edge = RECT { left: 960, top: 780, right: 996, bottom: 790 };
        assert_eq!(tip_pos(edge, (80, 30), area, 6), (920, 744));
        // never left of the work area
        assert_eq!(tip_pos(RECT { left: 0, top: 40, right: 20, bottom: 76 }, (120, 30), area, 6), (0, 82));
    }

    #[test]
    fn toolbar_keys_map_to_their_boxes() {
        let l = layout(1200, 1);
        let box_of = |r: Option<RECT>| r.map(|r| (r.left, r.top, r.right, r.bottom));
        assert_eq!(box_of(key_rect(&l, BACK)), box_of(Some(l.back)));
        assert_eq!(box_of(key_rect(&l, NEW)), box_of(Some(l.new)));
        assert_eq!(box_of(key_rect(&l, MORE)), box_of(Some(l.more)));
        assert_eq!(box_of(key_rect(&l, CMD + 2)), box_of(l.cmds.get(2).copied()));
        assert_eq!(box_of(key_rect(&l, TAB)), box_of(Some(l.tabs[0])));
        assert_eq!(box_of(key_rect(&l, TAB + 1)), None);
        assert_eq!(box_of(key_rect(&l, CMD_END)), None);
    }

    /// WCAG 2.x relative luminance of a COLORREF (0x00BBGGRR).
    fn luminance(c: u32) -> f64 {
        let lin = |v: u32| {
            let s = v as f64 / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c & 0xFF) + 0.7152 * lin((c >> 8) & 0xFF) + 0.0722 * lin((c >> 16) & 0xFF)
    }

    /// The tooltip paints its label with `pal().text` on `pal().bg`. That pair must stay legible in every style,
    /// otherwise a fix for one theme (e.g. forcing white for dark mode) would break the light ones.
    #[test]
    fn tooltip_label_contrasts_with_its_background_in_every_theme() {
        use winrust_common::style::{PALS, MAC_LIGHT};
        let mut palettes: Vec<(String, u32, u32)> = PALS.iter().enumerate()
            .map(|(i, p)| (format!("PALS[{i}]"), p.bg, p.text)).collect();
        palettes.push(("MAC_LIGHT".into(), MAC_LIGHT.bg, MAC_LIGHT.text));
        for (name, bg, text) in palettes {
            let (a, b) = (luminance(bg), luminance(text));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{name}: tooltip text {text:#08X} on {bg:#08X} has only {ratio:.2}:1 contrast");
        }
    }
}

#[cfg(test)]
mod new_button_tests {
    use super::*;

    #[test]
    fn address_row_tracks_width_and_dpi() {
        for dpi in [96, 120, 144, 192] {
            set_dpi(dpi);
            for dir in [r"C:\Users", THIS_PC] {
                ST.with_borrow_mut(|st| st.dir = PathBuf::from(dir));
                let boundary = sc(1100);
                for cw in [sc(520), sc(760), boundary - 1] {
                    let l = layout(cw, 3);
                    assert_eq!((l.pill.left, l.pill.right), (sc(12), cw - sc(12)));
                    assert!(l.pill.top > l.search.bottom);
                    assert_eq!(l.pill.bottom - l.pill.top, sc(36));
                    assert_eq!(l.pill.bottom + sc(8), chrome_height(cw));
                }
                let wide = layout(boundary, 3);
                assert_eq!(wide.pill.top, wide.search.top);
                assert!(wide.pill.right < wide.search.left);
                assert_eq!(chrome_height(boundary), sc(CHROME_H));
            }
        }
        set_dpi(96);
    }

    #[test]
    fn compact_toolbar_keeps_buttons_separate_and_clickable() {
        ST.with_borrow_mut(|st| st.dir = PathBuf::from(r"C:\Users"));
        for dpi in [96, 120, 144, 192] {
            set_dpi(dpi);
            for width in [150, 220, 260, 300, 340, 420, 449, 450, 760, 900, 980, 1099, 1100] {
                let cw = sc(width);
                let l = layout(cw, 1);
                assert!(l.more.right > l.more.left && l.back.right > l.back.left);
                if width < 340 { assert_eq!(l.new.right, 0); }
                for (i, r) in l.cmds.iter().enumerate() {
                    assert!(r.left >= l.new.right.max(l.reload.right) && r.right < l.search.left);
                    assert_eq!(hit(&l, (r.left + r.right) / 2, (r.top + r.bottom) / 2), CMD + i as i32);
                }
                let mut end = 0;
                for (key, r) in [(BACK, l.back), (FWD, l.fwd), (UP, l.up), (RELOAD, l.reload),
                    (NEW, l.new), (SEARCH, l.search), (VIEW, l.view), (SIDE, l.side), (MORE, l.more)] {
                    if r.right == r.left { continue; }
                    assert!(r.left >= end && r.right <= cw);
                    assert_eq!(hit(&l, (r.left + r.right) / 2, (r.top + r.bottom) / 2), key);
                    end = r.right;
                }
            }
        }
        set_dpi(96);
    }

    #[test]
    fn new_button_sits_between_reload_and_the_command_buttons() {
        set_dpi(96);
        ST.with_borrow_mut(|st| st.dir = PathBuf::from(r"C:\Users"));
        let l = layout(sc(900), 1);
        assert!(l.new.right > l.new.left, "the New button is shown in a folder");
        assert!(l.new.left >= l.reload.right);
        assert_eq!(l.cmds.len(), CMD_GLYPHS.len());
        assert!(l.new.right <= l.cmds[0].left);
        assert!(l.cmds.windows(2).all(|p| p[0].right <= p[1].left));
        assert!(l.cmds[6].right < l.search.left && l.pill.top > l.search.bottom);
        assert!(l.pill.right - l.pill.left >= sc(120), "the address pill keeps a usable width");
        let wide = layout(sc(770), 1);
        assert_eq!(wide.cmds.len(), 7, "all commands fit above the address row");
        assert!(wide.cmds[6].right < wide.search.left && wide.pill.top > wide.search.bottom);
        let narrow = layout(sc(700), 1);
        assert!(narrow.cmds.len() >= 5 && narrow.new.right > narrow.new.left);
        assert!(narrow.pill.top > narrow.new.bottom);
        ST.with_borrow_mut(|st| st.dir = PathBuf::from(THIS_PC));
        let pc = layout(sc(1000), 1);
        assert!(pc.cmds.is_empty());
        assert_eq!((pc.new.left, pc.new.right), (0, 0), "no New button in This PC");
    }
}

#[cfg(test)]
mod wheel_area_tests {
    use super::{in_list_area, RECT};
    #[test]
    fn ctrl_wheel_area_includes_the_list_and_its_left_margin() {
        let r = RECT { left: 100, top: 50, right: 500, bottom: 400 };
        assert!(in_list_area(r, 100, 50, 14));
        assert!(in_list_area(r, 499, 399, 14));
        assert!(in_list_area(r, 90, 200, 14), "the left margin strip belongs to the folder area");
        assert!(in_list_area(r, 86, 200, 14));
        assert!(!in_list_area(r, 85, 200, 14));
        assert!(!in_list_area(r, 500, 200, 14));
        assert!(!in_list_area(r, 200, 400, 14));
        assert!(!in_list_area(r, 200, 49, 14));
    }
}

#[cfg(test)]
mod link_ext_tests {
    use super::{empty_below_top, keep_link_ext};
    #[test]
    fn a_renamed_shortcut_stays_a_shortcut() {
        let f = |from: &str, new: &str| keep_link_ext(std::path::Path::new(from), new.into());
        assert_eq!(f(r"C:\d\a.lnk", "new"), "new.lnk");
        assert_eq!(f(r"C:\d\a.LNK", "new.lnk"), "new.lnk");
        assert_eq!(f(r"C:\d\a.url", "v1.2"), "v1.2.url");
        assert_eq!(f(r"C:\d\a.txt", "b"), "b");
    }
    #[test]
    fn empty_below_top_covers_only_the_gap_below_the_last_row() {
        assert_eq!(empty_below_top(28, None, 400), Some(28));
        assert_eq!(empty_below_top(28, Some(180), 400), Some(180));
        assert_eq!(empty_below_top(28, Some(10), 400), Some(28));
        assert_eq!(empty_below_top(28, Some(400), 400), None);
        assert_eq!(empty_below_top(28, Some(460), 400), None);
    }
}

#[cfg(test)]
mod friendly_date_tests {
    use super::{Days, date_text, friendly_date, friendly_date_in};
    #[test]
    fn a_batch_names_today_and_yesterday_like_one_row_does() {
        let days = Days { today: "2026-12-24 10:15".into(), yest: "2026-12-23 10:15".into() };
        assert_eq!(friendly_date_in("2026-12-24 09:48".into(), &days), "Сегодня, 09:48");
        assert_eq!(friendly_date_in("2026-12-23 21:50".into(), &days), "Вчера, 21:50");
        assert_eq!(friendly_date_in("2026-12-22 21:50".into(), &days), "2026-12-22 21:50");
        assert_eq!(friendly_date_in("2026-12-24".into(), &days), "2026-12-24"); // too short for a time: left as is
        assert_eq!(friendly_date_in(String::new(), &days), "");
        // no reference days (their conversion failed): every date stays plain
        let none = Days { today: String::new(), yest: String::new() };
        assert_eq!(friendly_date_in("2026-12-24 09:48".into(), &none), "2026-12-24 09:48");
        // an old time reads the same through the single-row path
        let old = 126_000_000_000_000_000; // a 2000s FILETIME
        assert_eq!(friendly_date(old), date_text(old));
        assert_eq!(friendly_date(0), "");
    }
}
