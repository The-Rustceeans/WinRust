use std::time::{Duration, Instant};
use winapi::shared::windef::HWND;
use super::*;

impl App {
    pub fn on_lbutton_down(&self, hwnd: HWND, x: i32, y: i32) {
        unsafe { SetFocus(hwnd) };
        let hit = {
            let mut ui = self.ui.borrow_mut();
            ui.tip = None;
            self.hit_test(&ui, x, y)
        };
        match hit {
            Hit::RunOk => self.run_command(),
            Hit::RunCancel => self.close_run_dialog(),
            Hit::RunBrowse => self.browse_file(),
            Hit::RunPanel => self.run_input.set_focus(), // клик по панели не должен отбирать ввод у поля
            Hit::NavToggle => {
                let mut ui = self.ui.borrow_mut();
                ui.nav_open = !ui.nav_open;
            }
            Hit::Nav(i) => self.go_page(NAV[i].0),
            Hit::Button(b) => self.on_button(hwnd, b),
            Hit::ColResize(i) => {
                {
                    let mut ui = self.ui.borrow_mut();
                    if let Some(lay) = &ui.lay {
                        let w0 = (lay.col_x[i] - lay.col_x[i - 1]) as f64 / self.scale;
                        ui.col_drag = Some((i, x, w0));
                    }
                }
                unsafe { SetCapture(hwnd) };
            }
            Hit::Header(i) => {
                self.head_down(i, x); // sorts when the button goes up, unless the header was dragged
                unsafe { SetCapture(hwnd) };
            }
            Hit::Chevron(i) => {
                let key = self.ui.borrow().rows.get(i).map(|r| r.key.clone());
                if let Some(k) = key {
                    self.toggle_expand(&k);
                }
            }
            Hit::Row(i) => {
                let mut dbl: Option<String> = None;
                {
                    let mut ui = self.ui.borrow_mut();
                    if let Some(r) = ui.rows.get(i) {
                        let key = r.key.clone();
                        let now = Instant::now();
                        if let Some((t, k)) = &ui.last_click {
                            if r.expandable && *k == key && now.duration_since(*t) < Duration::from_millis(450) {
                                dbl = Some(key.clone());
                            }
                        }
                        ui.last_click = Some((now, key.clone()));
                        ui.sel = Some(key);
                    }
                }
                if let Some(k) = dbl {
                    self.toggle_expand(&k);
                }
            }
            Hit::VBar => {
                let mut ui = self.ui.borrow_mut();
                ui.drag = Some((y, ui.scroll));
                unsafe { SetCapture(hwnd) };
            }
            Hit::PerfItem(i) => {
                let kind = perf_kinds(&self.data.borrow()).get(i).copied();
                if let Some(k) = kind {
                    let mut ui = self.ui.borrow_mut();
                    if ui.perf_sel != k {
                        ui.perf_sel = k;
                        ui.scroll = 0.0;
                        ui.drag = None;
                    }
                    drop(ui);
                    self.data.borrow_mut().want_gpu_temp = matches!(k, PerfKind::Gpu(_)); // температура сразу, не ждать следующего такта
                }
            }
            Hit::Setting(i) => self.on_setting(i, x),
            Hit::None => {
                // double-click on the Performance graph switches the graph summary view, as in Windows' Task Manager
                let toggle = {
                    let mut ui = self.ui.borrow_mut();
                    let on_graph = ui.page == Page::Performance && ui.lay.as_ref().is_some_and(|l| l.perf_main.contains(x, y));
                    let now = Instant::now();
                    let dbl = on_graph && ui.last_click.as_ref().is_some_and(|(t, k)| k == PERF_GRAPH && now.duration_since(*t) < Duration::from_millis(450));
                    ui.last_click = on_graph.then(|| (now, PERF_GRAPH.to_string())).filter(|_| !dbl);
                    dbl
                };
                if toggle {
                    return self.do_act(Act::ToggleSummary);
                }
                // clicking an empty spot in the list drops the selection
                let mut ui = self.ui.borrow_mut();
                let in_rows = ui.lay.as_ref().is_some_and(|l| l.rows_area.contains(x, y));
                if in_rows {
                    ui.sel = None;
                    ui.hold = None;
                }
            }
        }
        self.invalidate();
    }

    pub fn on_lbutton_up(&self) {
        let mut ui = self.ui.borrow_mut();
        let resized = ui.col_drag.take().is_some();
        let head = ui.head_drag.take();
        let captured = ui.drag.take().is_some() || resized || head.is_some();
        drop(ui); // letting go of the mouse sends WM_CAPTURECHANGED at once
        if captured {
            unsafe { ReleaseCapture() };
            self.invalidate(); // the scroll bar is thin again
        }
        if let Some(h) = head {
            self.head_up(h);
        }
        if resized {
            self.save_settings(); // ширины колонок переживают перезапуск
        }
    }

    pub fn on_wheel(&self, delta: i16) {
        let mut ui = self.ui.borrow_mut();
        ui.scroll -= delta as f64 / 120.0 * 3.0 * (ROW_H * self.scale).round();
        ui.tip = None;
        drop(ui);
        self.invalidate();
    }

    pub fn on_rbutton_up(&self, hwnd: HWND, x: i32, y: i32) {
        let hit = {
            let ui = self.ui.borrow();
            self.hit_test(&ui, x, y)
        };
        if self.ui.borrow().page == Page::Performance {
            let (inside, on_sidebar_empty) = self.ui.borrow().lay.as_ref().map_or((false, false), |l| {
                (l.body.contains(x, y), l.perf_list.contains(x, y) && !matches!(hit, Hit::PerfItem(_)))
            });
            if inside {
                if let Hit::PerfItem(i) = hit {
                    let kinds = perf_kinds(&self.data.borrow());
                    if let Some(&k) = kinds.get(i) {
                        let mut ui = self.ui.borrow_mut();
                        if ui.perf_sel != k {
                            ui.perf_sel = k;
                            ui.scroll = 0.0;
                            ui.drag = None;
                        }
                        drop(ui);
                        self.data.borrow_mut().want_gpu_temp = matches!(k, PerfKind::Gpu(_));
                    }
                    self.invalidate();
                }
                let items = self.perf_menu(!on_sidebar_empty);
                self.popup(hwnd, &items, x, y);
            }
            return;
        }
        let in_header = {
            let ui = self.ui.borrow();
            !ui.run && ui.has_table() && ui.lay.as_ref().is_some_and(|l| l.header.contains(x, y))
        };
        if in_header {
            let (px, py) = self.to_screen(hwnd, x, y);
            if let Some(a) = self.show_menu(hwnd, &self.header_menu(), px, py) {
                self.do_act(a);
            }
            return;
        }
        if let Hit::Row(i) | Hit::Chevron(i) = hit {
            {
                let mut ui = self.ui.borrow_mut();
                if let Some(r) = ui.rows.get(i) {
                    ui.sel = Some(r.key.clone());
                }
            }
            self.invalidate();
            let items = self.row_menu();
            self.popup(hwnd, &items, x, y);
        }
    }

    pub(super) fn to_screen(&self, hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
        let mut p = winapi::shared::windef::POINT { x, y };
        unsafe { ClientToScreen(hwnd, &mut p) };
        (p.x, p.y)
    }


    pub(super) fn on_button(&self, hwnd: HWND, b: Btn) {
        if self.ui.borrow().sel.is_some() && !self.btn_enabled(&self.ui.borrow(), &self.data.borrow(), b) {
            return; // grey; with nothing selected the click says to select a row
        }
        match b {
            Btn::RunTask => self.do_act(Act::RunTask),
            Btn::EndTask => self.do_act(Act::EndTask),
            Btn::Restart => self.do_act(Act::Restart),
            Btn::Efficiency => self.do_act(Act::Efficiency),
            Btn::SvcStart => self.do_act(Act::SvcStart),
            Btn::SvcStop => self.do_act(Act::SvcStop),
            Btn::StartEnable => self.do_act(Act::StartEnable),
            Btn::StartDisable => self.do_act(Act::StartDisable),
            Btn::RuleDelete => self.do_act(Act::RuleDelete),
            Btn::BoostOn => self.do_act(Act::BoostOn),
            Btn::BoostOff => self.do_act(Act::BoostOff),
            Btn::More => {
                let items = self.more_menu();
                let r = self.ui.borrow().lay.as_ref().and_then(|l| l.buttons.iter().find(|x| x.1 == Btn::More).map(|x| x.0));
                if let Some(r) = r {
                    self.popup(hwnd, &items, r.r - 220, r.b + 2);
                }
            }
        }
    }

    pub(super) fn on_setting(&self, i: usize, x: i32) {
        let id = self.ui.borrow().lay.as_ref().and_then(|l| l.setting_cards.get(i).map(|c| (c.1, c.0)));
        let Some((id, r)) = id else { return };
        match id {
            SettingId::Theme => {
                let ctl_l = r.r - (200.0 * self.scale) as i32;
                if x < ctl_l || crate::ui::theme_fixed() { return; } // the name of the setting, not one of its buttons
                let seg = ((x - ctl_l) / (((200.0 * self.scale) as i32 - (16.0 * self.scale) as i32) / 3).max(1)).clamp(0, 2);
                self.do_act(Act::SetTheme(seg as u8));
            }
            SettingId::Tray => self.do_act(Act::ToggleTray),
            SettingId::Autostart => self.do_act(Act::ToggleAutostart),
            SettingId::Etw => self.do_act(Act::ToggleEtw),
            SettingId::GpuTemp => self.do_act(Act::ToggleGpuTemp),
            SettingId::AskEnd => self.do_act(Act::ToggleAskEnd),
        }
    }

    // ================= меню =================
}
