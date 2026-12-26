#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

pub(crate) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if !desk() && m != WM_NULL && m == pins::changed_msg() { if wp != h as usize { ui::nav_refresh_pins(); } return 0; }
        if !desk() && m != WM_NULL && m == folders::changed_msg() { if wp != h as usize && !ui::searching() && folders::changed_is(lp, &cur_dir()) { reload_kept(h); } return 0; }
        if !desk() && m == WM_ACTIVATE {
            if (wp & 0xffff) != WA_INACTIVE as usize { ui::nav_refresh_pins(); } else { ui::dismiss_tip(); }
        }
        if desk() && m != WM_NULL && m == desktop::shadow::changed_msg() {
            if wp != h as usize { desktop::shadow::sync_desktop(h, ST.with_borrow(|st| st.list), true); }
            return 0;
        }
        if desk() && m == WM_SETTINGCHANGE {
            desktop::shadow::sync_desktop(h, ST.with_borrow(|st| st.list), false);
        }
        if m != WM_NULL && m == icons_only::msg() {
            if icons_only::reload() { icons_only::apply(h); }
            return 0;
        }
        if m == WM_SETTINGCHANGE && icons_only::reload() { icons_only::apply(h); }
        // Explorer can run without topbar. Desktop labels have a separate Windows font.
        let style_changed = m == winrust_common::style::msg()
            || (m == WM_SETTINGCHANGE && (wp == SPI_SETNONCLIENTMETRICS as usize || (desk() && wp == SPI_SETICONTITLELOGFONT as usize)));
        let windows_changed = (m == WM_THEMECHANGED || (m == WM_SETTINGCHANGE && wp == 0))
            && winrust_common::style::refresh_windows_look();
        if style_changed || windows_changed {
            // the topbar switched the WinRust style or UI font: take it now (the desktop's list keeps its see-through colours)
            if style_changed { ownstyle::load(); winrust_common::style::reload(); }
            if desk() {
                ui::dark_mode();
                desk_alpha::clear_label_cache(); fences::refresh_look();
                let list = ST.with_borrow(|st| st.list);
                if !list.is_null() {
                    if style_changed {
                        set_desktop_spacing(list);
                        place_desk_list(list);
                    }
                    InvalidateRect(list, ptr::null(), 1);
                }
                InvalidateRect(h, ptr::null(), 1);
            } else {
                ui::restyle(h);
                winrust_common::icons::apply(h, 1);
            }
            return 0;
        }
        if m == winrust_common::shortcuts::msg() {
            winrust_common::shortcuts::reload();
            return 0;
        }
        match m {
            WM_CREATE => on_create(h),
            WM_DPICHANGED => {
                let old = ui::sc(96) as isize;
                let dpi = (wp & 0xFFFF) as isize;
                if dpi == 0 || dpi == old { return 0; }
                let list = ST.with_borrow(|st| st.list);
                ui::set_dpi(dpi as u32);
                if desk() {
                    // The desktop spans the virtual screen, independently of the suggested window rectangle.
                    apply_icon_size(list);
                    place_desk_list(list);
                    InvalidateRect(list, ptr::null(), 1);
                } else {
                    rescale_thumbs();
                    ui::restyle(h); // re-measures the columns at the new DPI
                    let r = &*(lp as *const RECT);
                    SetWindowPos(h, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    let mut client = RECT::default();
                    GetClientRect(h, &mut client);
                    ui::layout_children(client.right, client.bottom);
                }
                0
            }
            // the bar came, went or changed size (it sets the work area), or the screen changed: the icon list follows
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE if desk() => {
                desk::work_area_changed();
                if m == WM_DISPLAYCHANGE {
                    reload_wall(); // monitors came, went or changed resolution: each one gets its picture again
                    let (vx, vy, vw, vh) = virt();
                    SetWindowPos(h, HWND_BOTTOM, vx, vy, vw, vh, SWP_NOACTIVATE); // WM_SIZE lays out
                    desk_alpha::invalidate_wallpaper(ST.with_borrow(|st| st.list));
                    InvalidateRect(h, ptr::null(), 1);
                } else if wp == SPI_SETDESKWALLPAPER as usize {
                    follow_wallpaper(h);
                } else if wp == SPI_SETWORKAREA as usize {
                    winrust_common::style::reload();
                    let list = ST.with_borrow(|st| st.list);
                    if !list.is_null() {
                        set_desktop_spacing(list);
                        place_desk_list(list);
                    }
                }
                0
            }
            // mouse buttons 4 / 5 (and keyboard media keys) arrive as APPCOMMAND_BROWSER_BACKWARD / _FORWARD
            0x0319 if !desk() && matches!((lp >> 16) & 0x7FF, 1 | 2) => { nav(h, (lp >> 16) & 0x7FF == 1); 1 }
            // the list reports its button downs here: middle click on a folder row opens it in a new tab
            WM_PARENTNOTIFY if !desk() && (wp & 0xFFFF) as u32 == WM_MBUTTONDOWN => {
                let list = ST.with_borrow(|st| st.list);
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                if WindowFromPoint(pt) == list {
                    ScreenToClient(list, &mut pt);
                    let mut ht: LVHITTESTINFO = std::mem::zeroed();
                    ht.pt = pt;
                    let i = put(list, LVM_SUBITEMHITTEST, 0, &mut ht as *mut _ as isize);
                    let dir = ST.with_borrow(|st| usize::try_from(i).ok().and_then(|i| st.rows.get(i)).filter(|r| r.dir && !r.hdr).map(|r| crate::exact::row_path(&st.dir, &r.name)));
                    if let Some(d) = dir { tab_open(d); }
                }
                0
            }
            WM_SIZE => {
                let list = ST.with_borrow(|st| st.list);
                let (cw, ch) = ((lp & 0xFFFF) as i32, ((lp >> 16) & 0xFFFF) as i32);
                if desk() {
                    place_desk_list(list);
                    desk::size_workerw(cw, ch);
                    desk::check_live(h, list);
                } else {
                    static WAS_MINIMIZED: AtomicBool = AtomicBool::new(false);
                    ui::layout_children(cw, ch);
                    InvalidateRect(h, ptr::null(), 0);
                    if wp == SIZE_MINIMIZED as usize {
                        WAS_MINIMIZED.store(true, Relaxed);
                    } else if WAS_MINIMIZED.swap(false, Relaxed) && ST.with_borrow(|st| !st.dir.as_os_str().is_empty()) {
                        let dir = cur_dir();
                        maybe_auto_calc_folder_sizes(h, &dir);
                    }
                }
                0
            }
            WM_PAINT if !desk() => { ui::paint_status(h); 0 }
            WM_COPYDATA if !desk() => {
                let c = &*(lp as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT);
                if (c.dwData != TAB_MAGIC && c.dwData != TAB_MOVE_MAGIC) || c.lpData.is_null() { return 0; }
                keep_open(h);
                let s: Vec<u16> = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize).as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
                let s = String::from_utf16_lossy(&s);
                if c.dwData == TAB_MOVE_MAGIC {
                    let Some((slot, dir)) = parse_tab_move(&s) else { return 0 };
                    // later: a slow folder must not hold up the sender
                    PostMessageW(h, WM_TAB_MOVE, Box::into_raw(Box::new((slot, dir))) as usize, 0);
                    return 1;
                }
                // later: a slow folder must not hold up the sender
                let _ = wm::TAB.post(h as isize, s);
                1
            }
            WM_TAB_DRAG if !desk() => {
                let (sx, sy) = (wp as isize as i32, lp as i32);
                ui::remote_tab_drag(h, sx, sy).map_or(0, |slot| slot as isize + 1)
            }
            WM_TAB_DRAG_LEAVE if !desk() => { ui::clear_remote_tab_drag(h); 0 }
            WM_TAB_MOVE => {
                let (slot, dir) = *Box::from_raw(wp as *mut (usize, PathBuf));
                ui::clear_remote_tab_drag(h);
                tab_insert(h, slot, dir, true);
                if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
                winrust_common::fg::force(h);
                0
            }
            WM_TAB => {
                let s = wm::TAB.take(wp);
                if let Some((dir, name)) = parse_tab(s.strip_suffix('\0').unwrap_or(&s)) {
                    tab_open_front(h, dir, move || if let Some(n) = name { select_row(&n) });
                    if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
                    winrust_common::fg::force(h); // a plain SetForegroundWindow is refused when the asking app is not in front (#272)
                }
                0
            }
            wm::WM_UI => on_ui(h, wp, lp),
            // WM_DEVICECHANGE: a drive came or went (device tree changed, arrival, removal): debounce so bus resets don't stall (#186)
            0x0219 if !desk() && matches!(wp, 0x0007 | 0x8000 | 0x8004) => { SetTimer(h, 9, 400, None); 1 }
            WM_ERASEBKGND if desk() && desk::erase(wp as _, h) => 1,
            WM_WINDOWPOSCHANGING if desk() => { // the desktop never rises above other windows
                let wp = &mut *(lp as *mut WINDOWPOS);
                wp.hwndInsertAfter = HWND_BOTTOM;
                wp.flags |= SWP_NOACTIVATE;
                0
            }
            WM_DRAWITEM | WM_MEASUREITEM if menu::message(h, m, lp) => 1,
            WM_INITMENUPOPUP => {
                let result = sh::menu_msg(m, wp, lp);
                sh::strip_system_zip(windows::Win32::UI::WindowsAndMessaging::HMENU(wp as _));
                if menu::themed_shell_active() { menu::init_shell_popup(wp as HMENU); }
                result.unwrap_or_else(|| DefWindowProcW(h, m, wp, lp))
            }
            WM_MENUCHAR if menu::themed_shell_active() => sh::menu_msg(m, wp, lp).filter(|&r| r != 0)
                .or_else(|| menu::menu_char(lp as HMENU, wp as u16))
                .unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
            WM_DRAWITEM | WM_MEASUREITEM => sh::menu_msg(m, wp, lp)
                .unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
            WM_NOTIFY => on_notify(h, lp),
            WM_SETFOCUS => { SetFocus(ST.with_borrow(|st| st.list)); 0 }
            WM_APP => { reload(h); 0 }
            WM_RETRY => { retry_rename(h); 0 }
            WM_RENAMED => { show_renamed(wm::RENAMED.take(wp)); 0 }
            wm::WM_ROWS => { listing::answered(h, wm::ROWS.take(wp)); 0 }
            WM_SELECT => { select_row(&wm::SELECT.take(wp)); 0 }
            WM_NET => {
                let (request, p, result) = wm::NET.take(wp);
                if !wm::NETWORK_NAV.is_live(request) { return 0; }
                match result {
                    Ok(()) => go(h, p),
                    Err(e) if e.raw_os_error() == Some(ERROR_CANCELLED as i32) => (),
                    Err(e) => {
                        if MessageBoxW(h, w(&not_opened_text(&p, &e.to_string())).as_ptr(), w("WinRust Explorer").as_ptr(), MB_RETRYCANCEL | MB_ICONWARNING | MB_DEFBUTTON2) == IDRETRY && wm::NETWORK_NAV.is_live(request) {
                            open_path(h, p);
                        }
                    }
                }
                0
            }
            wm::WM_SHELL_SELECT => { keep_open(h); shell_select(h as isize, wm::SHELL_SELECT.take(wp)); 0 }
            wm::WM_DROP_TRANSFER => { actions::run_drop(h, wm::DROP_TRANSFER.take(wp)); 0 }
            wm::WM_SHELL_TRANSFER => { actions::finish_shell_transfer(h, wm::SHELL_TRANSFER.take(wp)); 0 }
            WM_JOB => {
                let done = wm::JOB.take(wp);
                if done.invalidate_undo { record_unsupported(); }
                if let Some(undo) = done.undo { arrived(&undo); record(undo); }
                actions::finish_job_transfer(h, done.err.is_none() && !jobs::last_cancelled());
                show_pasted(h);
                ui::status_dirty(h);
                if let Some(e) = done.err { MessageBoxW(h, w(&e).as_ptr(), w("WinRust Explorer").as_ptr(), MB_ICONWARNING); }
                if let Some(seq) = done.cut { actions::cut_arrived(seq); }
                if let Some((files, open)) = done.taken { actions::taken(h, files, open); }
                actions::drain_queued(h); // a paste that waited for this job
                0
            }
            WM_NAV => {
                match wp {
                    1 | 2 => nav(h, wp == 1),
                    3 if showing_drives() => {
                        let list = ST.with_borrow(|s| s.list);
                        if let Some(drive) = drive_at(put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize)) { properties(&drive); }
                    }
                    3 => { let (_, dir, sel) = selected(); if sel.is_empty() { properties(&dir) } else { properties_many(h, &sel) } }
                    5 => address_focus(),
                    _ => if let Some(p) = up_target(&cur_dir()) { go(h, p) },
                }
                0
            }
            WM_DIRSIZE => {
                let (era, name, walked_time, n) = wm::DIRSIZE.take(wp);
                if !ui::searching() && era == dir_size_era() {
                    let (list, main, row, known) = ST.with_borrow_mut(|st| {
                        let dir = st.dir.clone();
                        let mut row = None;
                        let mut time = None;
                        for (i, r) in st.rows.iter_mut().enumerate() {
                            if r.dir && r.name == name {
                                if r.time == walked_time {
                                    r.size = n;
                                    row = Some(i);
                                    time = Some(r.time);
                                }
                                break;
                            }
                        }
                        if row.is_none() && time.is_none() { // a folder of a collapsed date group is not in the list right now
                            for r in st.hidden.iter_mut().flatten() {
                                if r.dir && r.name == name {
                                    if r.time == walked_time {
                                        r.size = n;
                                        time = Some(r.time);
                                    }
                                    break;
                                }
                            }
                        }
                        (st.list, st.main_list, row, time.map(|t| (dir.join(&name), t)))
                    });
                    if let Some((path, time)) = known {
                        remember_size(&path, time, n); // the next listing shows it at once
                        if let Some(i) = row { put(list, LVM_REDRAWITEMS, i, i as isize); }
                        if !desk() && !ui::searching() {
                            ui::folder_size_fits(main, n);
                            // sorted by Size: sort again once the burst of sizes settles, with the same items selected
                            if SORT_COL.load(Relaxed) == 3 { SetTimer(h, RESORT_TIMER, 120, None); }
                        }
                        details::refresh();
                    }
                }
                0
            }
            WM_ICON => { on_found(wp); 0 }
            WM_SEARCH => { on_search_step(h, wm::SEARCH.take(wp)); 0 }
            wm::WM_GONE => { drop_hits(h, wm::GONE.take(wp)); 0 }
            WM_LOOK => { look(); 0 }
            WM_PICTURE => { listing::pictures::made_later(wp, lp); 0 }
            WM_THUMB => {
                let (era, row, bmp) = wm::THUMB.take(wp);
                if !icons_only::on() { listing::pictures::arrived(era, row, bmp); }
                windows_sys::Win32::Graphics::Gdi::DeleteObject(bmp as _);
                0
            }
            WM_DESTHUMB => {
                let res = wm::DESTHUMB.take(wp);
                if !icons_only::on() {
                    let list = ST.with_borrow(|st| st.list);
                    desk_thumbs::on_result(list, res);
                }
                0
            }
            WM_GO => {
                let (edit, list) = ST.with_borrow(|st| (st.edit, st.list));
                if wp == 13 {
                    let mut buf = vec![0u16; GetWindowTextLengthW(edit) as usize + 1];
                    let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32) as usize;
                    let text = String::from_utf16_lossy(&buf[..n]);
                    let text = text.trim().trim_matches('"');
                    let query = if ui::asking() { Some(text.trim_start_matches('?')) } else { text.strip_prefix('?') };
                    if let Some(q) = query {
                        if !q.trim().is_empty() { search(h, q.trim()); SetFocus(list); return 0; } // keep the query in the bar
                    } else if is_this_pc_address(text) || text.eq_ignore_ascii_case(pc_label()) {
                        load(h, THIS_PC.into());
                    } else {
                        open_path(h, typed_path(text, &cur_dir()));
                    }
                }
                SetWindowTextW(edit, w(&address_text(&cur_dir())).as_ptr()); // also undoes a bad path / Esc
                SetFocus(list);
                0
            }
            WM_CONTEXTMENU if desk() => {
                desk::context_menu(h, ST.with_borrow(|st| st.list), lp);
                0
            }
            winrust_common::touch::WM_GESTURENOTIFY if !desk() => {
                winrust_common::touch::allow_vertical_pan(h);
                DefWindowProcW(h, m, wp, lp)
            }
            winrust_common::touch::WM_GESTURE if !desk() => {
                if let Some(steps) = winrust_common::touch::vertical_pan_steps(h, lp, 24) {
                    if steps != 0 {
                        let list = ST.with_borrow(|st| st.list);
                        if !list.is_null() {
                            let delta = (-steps).saturating_mul(40).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                            SendMessageW(list, WM_MOUSEWHEEL, (delta as u16 as usize) << 16, 0);
                        }
                    }
                    0
                } else {
                    DefWindowProcW(h, m, wp, lp)
                }
            }
            // a left press in the list margins starts the drag in the list, like a drag inside the list
            WM_LBUTTONDOWN if !desk() => {
                if ui::forward_margin_press(h, wp, lp) { 0 } else { DefWindowProcW(h, m, wp, lp) }
            }
            // the list margins belong to the window, not the list: right-clicking them opens the folder's own menu
            WM_RBUTTONUP if !desk() => {
                let mut at = POINT { x: lp as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
                ClientToScreen(h, &mut at);
                bg_menu(h, Some(at));
                0
            }
            WM_TIMER if !desk() && wp == 9 => {
                KillTimer(h, 9);
                jobs::clear_seek_cache();
                ui::nav_refresh();
                if showing_drives() { reload_kept(h); }
                0
            }
            WM_DESKCHANGED => { SetTimer(h, 8, 300, None); 0 } wm::WM_FENCE_PROBE => { fences::PROBE_DONE.store(true, Relaxed); 0 } // debounce; fence hang probe
            WM_CLIPBOARDUPDATE => { PostMessageW(h, wm::WM_CLIPCUE, 0, 0); 0 }
            wm::WM_CLIPCUE => { clipcue::refresh(); 0 }
            WM_TIMER if wp == CLOSE_TIMER => { finish_close(h); 0 }
            WM_TIMER if !desk() && wp == 11 => { refresh_if_changed(h); 0 }
            WM_TIMER if !desk() && wp == RESORT_TIMER => {
                KillTimer(h, RESORT_TIMER);
                // a name box was open: try again shortly
                if SORT_COL.load(Relaxed) == 3 && !resort_by_size(ST.with_borrow(|st| st.list)) { SetTimer(h, RESORT_TIMER, 300, None); }
                0
            }
            // waits out a drag or an open name box
            WM_TIMER if desk() && wp == 8 => {
                if !RENAMING.load(Relaxed) && !desk::dragging() && put(ST.with_borrow(|st| st.list), LVM_GETEDITCONTROL, 0, 0) == 0 {
                    KillTimer(h, 8);
                    if listing::desk_rows_changed() { reload(h); }
                }
                0
            }
            desk::SPAWN_WORKERW if desk() => { desk::spawn_workerw(h); 0 }
            WM_TIMER if desk() && wp == 9 => { KillTimer(h, 9); desk::check_live(h, ST.with_borrow(|st| st.list)); 0 }
            WM_TIMER if desk() && wp == classic::TIMER => {
                if !classic::tick() {
                    KillTimer(h, classic::TIMER);
                }
                0
            }
            WM_TIMER if desk() && wp == 7 => {
                follow_wallpaper(h);
                let list = ST.with_borrow(|st| st.list);
                if set_desktop_spacing(list) { reload(h); }
                desk::check_work_area(list);
                desk::check_live(h, list);
                follow_bin(list); fences::refresh_look();
                0
            }
            // Alt+F4 on the desktop or its icon list (Windows passes it up to us) ends up here. Like Explorer's desktop it
            // offers to shut down; DefWindowProcW would destroy the desktop, wallpaper and icons included (#189)
            WM_CLOSE if desk() => { power::ask(); 0 }
            WM_CLOSE if defer_job_close(h) => 0,
            WM_DESTROY => { fences::trace("chrome WM_DESTROY (main window destroyed -> quit)"); wm::NETWORK_NAV.bump(); wm::LISTING.bump(); cancel_dir_sizes(); if !desk() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_OVERLAPPEDWINDOW != 0 { save_place(h); } clipcue::leave(h); shellwin::revoke(); PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
