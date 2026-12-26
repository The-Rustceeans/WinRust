//! topbar flyouts: panel geometry and hit-test rectangle layout.

use super::*;

pub(super) fn rects(k: Kind) -> Vec<(RECT, Act)> {
    let (w, h) = size(k);
    match k {
        Kind::Quick => {
            // 3-column grid of supported tiles; Wi-Fi, Bluetooth and the hotspot have a round "more" button in the corner (found first: act_at searches backwards)
            let mut v = vec![];
            for i in visible_tiles() {
                if let Some(rc) = tile_rect(i) {
                    v.push((rc, Act::Tile(i)));
                }
                v.extend(more_rect(i));
                v.extend(vpn_quit_rect(i));
            }
            let mc = media_card(w);
            let glass = crate::mac();
            for j in 0..3u8 {
                let x = mc.right - sc(if glass { 12 } else { 16 } + 40 * (3 - j as i32));
                let inset = sc(if glass { 12 } else { 10 }); // round buttons on the glass
                v.push((RECT { left: x, top: mc.top + inset, right: x + sc(36), bottom: mc.bottom - inset }, Act::Media(j)));
            }
            let mut y = sl_top();
            if glass {
                // a slider is a capsule 30 high from QM + 38 to the right margin; its knob's centre runs from 15 inside
                // one end to 15 inside the other, and slide() reads a row 8 inside its rectangle: so 7 in at each end
                let row = |y: i32| r(QM + 38 + 7, y, w - QM - 7, y + 40);
                if BRIGHT.get() >= 0 {
                    v.push((row(y), Act::BrightSlide));
                    y += 44;
                }
                v.push((r(QM, y + 4, QM + 32, y + 36), Act::Mute));
                v.push((row(y), Act::VolSlide));
                v.push((out_row(w, y + 44), Act::Outputs));
                v.push((r(w - QM - 36, h - QM - 36, w - QM, h - QM), Act::Settings("ms-settings:")));
                return v;
            }
            let mut y = sl_top();
            if BRIGHT.get() >= 0 {
                v.push((r(64, y, w - 24, y + 40), Act::BrightSlide));
                y += 44;
            }
            v.push((r(24, y, 60, y + 40), Act::Mute));
            v.push((r(64, y, w - 64, y + 40), Act::VolSlide));
            v.push((r(w - 60, y, w - 24, y + 40), Act::Mixer));
            v.push((r(24, y + 44, w - 24, y + 44 + OUTPUT_H), Act::Outputs));
            v.push((r(w - 54, h - 50, w - 14, h - 10), Act::Settings("ms-settings:")));
            v
        }
        Kind::Volume => draw::volume_rects(w, h),
        Kind::Cal => {
            let cm = cal_metrics();
            let cy = cm.clock_h;
            let mut v = vec![
                (rm(CAL_W - 84, cy + 10, CAL_W - 52, cy + 42), Act::CalPrev),
                (rm(CAL_W - 48, cy + 10, CAL_W - 16, cy + 42), Act::CalNext),
                (rm(16, cy + 10, CAL_W - 100, cy + 42), Act::CalToday),
            ];
            let (y, m) = CAL.get();
            let (first, dim) = cal_grid(y, m);
            v.extend((1..=dim).map(|d| {
                let (col, row) = ((first + d - 1) % 7, (first + d - 1) / 7);
                (rm(18 + 42 * col, cy + 84 + 40 * row, 60 + 42 * col, cy + 120 + 40 * row), Act::CalDay(d))
            }));
            if !cm.show_rem && !cm.show_notifs { return v; }
            let page = calendar_page();
            if cm.show_rem {
                if !REM_PAST.get() { v.push((rem_every(w), Act::RemEvery)); }
                v.push((rem_add(w), Act::RemAdd));
                v.extend((0..page.reminders.0.len()).map(|i| (rem_del(w, i as i32), Act::RemDel(i))));
            }
            if cm.show_notifs {
                if let Some(list) = page.notes.as_ref().filter(|l| !l.is_empty()) {
                    v.push((r(w - 110, cm.note_y + 6, w - 16, cm.note_y + 34), Act::NoteClear));
                    v.extend(note_cards(list, w).flat_map(|(n, rect, x)| [(rect, Act::NoteOpen(n.id)), (x, Act::Note(n.id))]));
                }
            }
            v
        }
        Kind::Wifi => {
            // the password box covers the list: no row under it takes a click
            let portal = wifi_portal_shown();
            let rows = if PASS.with_borrow(|p| p.is_some()) { Vec::new() } else { wifi_rows().0 };
            let mut v: Vec<_> = rows.iter().enumerate().map(|(i, &(t, b))| (r(12, t, w - 12, b), Act::Net(i))).collect();
            NETS.with_borrow(|n| {
                for (i, &(t, b)) in rows.iter().enumerate().filter(|(i, _)| n[*i].connected) {
                    v.push((r(w - 12 - 108, t + 14, w - 24, t + 46), Act::NetOff(i)));
                    if portal {
                        v.push((r(12 + 44, b - 28, w - 24, b - 4), Act::Portal));
                    }
                }
            });
            v.push((r(w - 58, 18, w - 16, 42), Act::WifiSwitch));
            if wifi_on() {
                v.push((r(w - 96, 14, w - 64, 46), Act::WifiScan));
            }
            v.push((r(12, h - 44, w - 84, h - 8), Act::Settings("ms-settings:network-wifi")));
            v.push((r(w - 80, h - 44, w - 12, h - 8), Act::Settings("ms-settings:network-vpn"))); // #340
            v.extend(ctx_rects()); // last: on top of the rows
            v
        }
        Kind::Bt => {
            let rows = bt_rows().0;
            let mut v = Vec::with_capacity(rows.len() + 4);
            BT_DEVS.with_borrow(|devs| {
                for (i, &(t, b)) in rows.iter().enumerate() {
                    v.push((r(12, t, w - 12, b), Act::BtDev(i)));
                    if devs.get(i).is_some_and(|d| d.connected) {
                        v.push((r(w - 12 - 108, t + 14, w - 24, b - 14), Act::BtOff(i)));
                    }
                }
            });
            v.push((r(w - 58, 18, w - 16, 42), Act::BtSwitch));
            if BT_ON.get() == Some(true) {
                v.push((r(w - 96, 14, w - 64, 46), Act::BtScan));
            }
            v.push((r(12, h - 44, w - 12, h - 8), Act::Settings("ms-settings:bluetooth")));
            v
        }
        Kind::Menu => {
            let rows = menu_rows().0;
            let mut v = Vec::with_capacity(rows.len() + 1);
            if MHEAD.with_borrow(|h| h.is_some()) && MHEAD_ACT.with_borrow(|a| a.is_some()) {
                v.push((menu_head_rect(w), Act::MenuHead));
            }
            // a section caption has no rect: it cannot be clicked or lit
            MITEMS.with_borrow(|m| v.extend(rows.iter().enumerate().filter(|(i, _)| !m.get(*i).is_some_and(|it| it.head)).map(|(i, &(t, b))| (r(6, t, w - 6, b), Act::Menu(i as u8)))));
            // after the rows: the × wins over the row it sits on
            MITEMS.with_borrow(|m| {
                let closable = rows.iter().enumerate().filter(|(i, _)| m.get(*i).is_some_and(|it| it.close));
                v.extend(closable.map(|(i, &(t, b))| (close_box(w, t, b), Act::MenuClose(i as u8))));
            });
            v
        }
        Kind::Tools => crate::tools_keys().iter().enumerate().map(|(i, &key)| (win7::tool_rect(i), Act::Tool(key))).collect(),
        Kind::Start => {
            let mut v = if crate::start_win7() {
                // Win7 two-column Start: left column rows, search box, right column links, shut-down split button.
                let sy = SCROLL_Y.get();
                let mut nodes_v = Vec::new();
                let (pin_n, total_rows) = win7_rows();
                for i in 0..total_rows {
                    let Some(rc) = win7::row_clip(win7::left_row(i, sy), h) else { continue };
                    if i < pin_n {
                        nodes_v.push((rc, Act::PinItem(i)));
                    } else {
                        nodes_v.push((rc, Act::App(i - pin_n)));
                    }
                }
                // Search box at the bottom of the left column — only the glyph button opens OSK.
                if show_start_search() { nodes_v.push((win7::keyboard_rect(h), Act::Keyboard)); }
                // Right column links, as many as clear the shut-down button.
                for (j, &li) in win7_links(h).iter().enumerate() {
                    nodes_v.push((win7::link_rect(j, w), Act::Link(li as u8)));
                }
                // Shut-down split button at bottom right; while Start asks "really?" its two buttons take its place.
                if asks_power() {
                    let (cancel, go) = win7::confirm_rects(w, h);
                    nodes_v.push((cancel, Act::PowerNo));
                    nodes_v.push((go, Act::PowerGo(CONFIRM.get() as u8)));
                } else {
                    nodes_v.push((win7::shutdown_main_rect(w, h), Act::Power(3)));
                    nodes_v.push((win7::shutdown_arrow_rect(w, h), Act::PowerMenu));
                }
                // The power menu, while open, lies over the panel; a click anywhere else closes it.
                if POWER_MENU.get() && !asks_power() {
                    let pw = power_order();
                    let n = win7::power_menu_rows(w, h, pw.len());
                    if n > 0 {
                        nodes_v.push((r(0, 0, w, h), Act::PowerMenuClose));
                        let menu = win7::power_menu_rect(w, h, n);
                        for (i, &p) in pw.iter().take(n).enumerate() {
                            nodes_v.push((win7::power_menu_row(menu, i), Act::Power(p)));
                        }
                        nodes_v.push((win7::shutdown_arrow_rect(w, h), Act::PowerMenu)); // the arrow toggles the menu shut
                    }
                }
                nodes_v
            } else if crate::mac() {
                let f = filtered();
                let s = SCROLL.get();
                let indent = if grid() { 0 } else { sc(FOLDER_HALF_ICON) };
                let rows_n = (s + start_rows()).min(f.len()).saturating_sub(s);
                // worked out before app_rect(): it reaches favourites(), which takes APPS again (a second lock would deadlock)
                let mut indented = vec![false; rows_n];
                if indent > 0 {
                    let open = lock_open_group().clone();
                    if !open.is_empty() {
                        let apps = lock_apps();
                        for (row, flag) in indented.iter_mut().enumerate() {
                            *flag = f.get(s + row).and_then(|&ai| apps.get(ai)).is_some_and(|a| is_open_folder_child(a, &open));
                        }
                    }
                }
                (0..rows_n)
                    .map(|i| {
                        let mut rc = app_rect(w, i);
                        // a row under an expanded folder sits half an icon to the right of the folder row
                        if indented[i] {
                            rc.left += indent;
                        }
                        (rc, Act::App(s + i))
                    })
                    .collect()
            } else {
                let mut nodes_v = start_content_rects(w);
                if !start_letters_active() {
                    let layout = start_layout(w);
                    for (i, item) in layout.rail.iter().enumerate() {
                        let rc = r(item.left, item.top, item.right, item.bottom);
                        if let Some(rc) = clip_to_vp(rc) { nodes_v.push((rc, Act::StartLetter(i))); }
                    }
                }
                nodes_v
            };
            v.extend(start_bar::strip().map(|rc| (rc, Act::StartScroll))); // over the rows, under an open card or menu
            if !crate::start_win7() {
                if store_on() {
                    v.push((r(20, start_top(), w - 20, start_top() + 52), Act::Store));
                }
                if crate::mac() {
                    v.push((r(12, h - 54, (w - 16 - power_order().len() as i32 * 44 - 12).min(12 + 220), h - 10), Act::Settings("ms-settings:yourinfo"))); // who is signed in
                }
                if links_on() {
                    let top = fav_y() + fav_h() + LINK_PAD;
                    v.extend(links().into_iter().enumerate().map(|(j, i)| (r(w - SIDE_W, top + LINK_H * j as i32, w - 12, top + LINK_H * (j as i32 + 1)), Act::Link(i as u8))));
                }
                v.extend(power_rects(w, h));
                if show_start_search() { v.push((r(w - 58, 24, w - 26, 52), Act::Keyboard)); } // inside the search field, at its right end
                if fav_on() {
                    let tw = (w - 32) / FAV_N as i32;
                    v.extend(favorites().into_iter().enumerate().map(|(j, ai)| {
                        let (c, top) = ((j % FAV_N) as i32, fav_y() + FAV_ROW * (j / FAV_N) as i32);
                        (r(16 + tw * c, top + 2, 16 + tw * (c + 1), top + FAV_H - 8), Act::Fav(ai))
                    }));
                }
                if !crate::mac() && QUERY.with_borrow(|q| q.is_empty()) {
                    if let Some((og, _, members)) = open_group_snapshot() {
                        let vis_rows = group_visible_rows(h, members.len());
                        let card = group_card_rect(w, h, members.len());
                        v.push((r(0, 0, w, h), Act::PinGroupBackdrop));
                        v.push((card, Act::PinGroupCard));
                        v.push((group_title_rect(card), Act::PinGroupTitle));
                        for j in 0..members.len() {
                            if let Some(mrc) = group_member_rect(card, j, og.scroll_row, vis_rows) {
                                v.push((mrc, Act::PinGroupMember(j)));
                            }
                        }
                    }
                }
            }
            // Win7: the open group card lies over the two columns, so its hit rects come last (act_at searches backwards).
            if crate::start_win7() && QUERY.with_borrow(|q| q.is_empty()) {
                if let Some((og, _, members)) = open_group_snapshot() {
                    let vis_rows = group_visible_rows(h, members.len());
                    let card = group_card_rect(w, h, members.len());
                    v.push((r(0, 0, w, h), Act::PinGroupBackdrop));
                    v.push((card, Act::PinGroupCard));
                    v.push((group_title_rect(card), Act::PinGroupTitle));
                    for j in 0..members.len() {
                        if let Some(mrc) = group_member_rect(card, j, og.scroll_row, vis_rows) {
                            v.push((mrc, Act::PinGroupMember(j)));
                        }
                    }
                }
            }
            v
        }
    }
}

pub(super) fn act_at(k: Kind, x: i32, y: i32) -> Option<(RECT, Act)> {
    if k == Kind::Cal { return calendar_hit(x, y); }
    rects(k).into_iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

// ---------- open / close ----------
