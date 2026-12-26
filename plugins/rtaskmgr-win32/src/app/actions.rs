use crate::{startup, store, sys};
use native_windows_gui as nwg;
use super::*;

impl App {
    pub fn do_act(&self, act: Act) {
        match act {
            Act::ShowWindow => return self.show_window(),
            Act::Exit => return self.quit(),
            Act::RelaunchAdmin => {
                self.save_settings(); // the new instance reads them at start: same page, same columns
                if sys::relaunch_as_admin("") {
                    return self.quit();
                }
                return self.toast(t!("Запуск от имени администратора отменён", "Running as administrator was cancelled", ar: "أُلغي التشغيل كمسؤول", ja: "管理者としての実行がキャンセルされました", pt: "A execução como administrador foi cancelada", zh: "已取消以管理员身份运行", es: "Se canceló la ejecución como administrador", de: "Das Ausführen als Administrator wurde abgebrochen", fr: "Le lancement en tant qu’administrateur a été annulé", tr: "Yönetici olarak çalıştırma iptal edildi", tw: "已取消以系統管理員身分執行", uk: "Запуск від імені адміністратора скасовано"));
            }
            Act::Go(p) => return self.go_page(p),
            Act::RunTask => {
                // своё окно ввода: «Выполнить» проводника тянет за собой процесс explorer.exe,
                // который после закрытия диалога живёт ещё десятки секунд (время жизни COM-сервера)
                self.open_run_dialog();
                return;
            }
            Act::SetTheme(t) => {
                self.data.borrow_mut().cfg.theme = t;
                self.apply_theme();
                self.save_settings();
                return;
            }
            Act::ToggleTray => {
                let on = {
                    let mut d = self.data.borrow_mut();
                    d.cfg.to_tray = !d.cfg.to_tray;
                    d.cfg.tray_asked = true;
                    d.cfg.to_tray
                };
                self.toast(if on { t!("Закрытие окна будет сворачивать в трей", "Closing the window will minimize to tray", ar: "إغلاق النافذة سيصغّرها إلى علبة النظام", ja: "ウィンドウを閉じるとトレイに最小化されます", pt: "Fechar a janela vai minimizar para a bandeja", zh: "关闭窗口将最小化到托盘", es: "Cerrar la ventana la minimizará a la bandeja", de: "Beim Schließen wird das Fenster in den Infobereich minimiert", fr: "La fermeture de la fenêtre réduira l’application dans la zone de notification", tr: "Pencereyi kapatınca tepsiye küçülecek", tw: "關閉視窗時將最小化至系統匣", uk: "Закриття вікна згортатиме його в трей") } else { t!("Закрытие окна завершит программу", "Closing the window will quit the program", ar: "إغلاق النافذة سيُنهي البرنامج", ja: "ウィンドウを閉じるとプログラムが終了します", pt: "Fechar a janela vai encerrar o programa", zh: "关闭窗口将退出程序", es: "Cerrar la ventana cerrará el programa", de: "Beim Schließen des Fensters wird das Programm beendet", fr: "La fermeture de la fenêtre quittera le programme", tr: "Pencereyi kapatınca programdan çıkılacak", tw: "關閉視窗時將結束程式", uk: "Закриття вікна завершить роботу програми") });
                self.save_settings();
                return;
            }
            Act::ToggleAutostart => {
                let want = !startup::self_autostart();
                let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
                let ok = startup::set_self_autostart(want, &exe);
                self.toast(match (ok, startup::self_autostart()) {
                    (true, true) => t!("Программа будет запускаться при входе в Windows (сразу в трей)", "The program will start with Windows (straight to the tray)", ar: "سيبدأ البرنامج مع Windows (مباشرة إلى علبة النظام)", ja: "プログラムは Windows と同時に起動します (トレイに直接)", pt: "O programa vai iniciar com o Windows (direto na bandeja)", zh: "程序将随 Windows 启动（直接进托盘）", es: "El programa se iniciará con Windows (directo a la bandeja)", de: "Das Programm startet mit Windows (direkt im Infobereich)", fr: "Le programme démarrera avec Windows (directement dans la zone de notification)", tr: "Program Windows ile başlayacak (doğrudan tepsiye)", tw: "程式將隨 Windows 啟動（直接進入系統匣）", uk: "Програма запускатиметься під час входу у Windows (одразу в трей)"),
                    (true, false) => t!("Автозапуск программы отключён", "Autostart is disabled", ar: "بدء التشغيل التلقائي معطّل", ja: "自動起動は無効です", pt: "A inicialização automática está desativada", zh: "已禁用自动启动", es: "El inicio automático está desactivado", de: "Autostart ist deaktiviert", fr: "Le démarrage automatique est désactivé", tr: "Otomatik başlatma kapalı", tw: "已停用自動啟動", uk: "Автозапуск програми вимкнено"),
                    _ => t!("Не удалось изменить автозапуск", "Could not change autostart", ar: "تعذّر تغيير بدء التشغيل التلقائي", ja: "自動起動を変更できませんでした", pt: "Não foi possível alterar a inicialização automática", zh: "无法更改自动启动", es: "No se pudo cambiar el inicio automático", de: "Autostart konnte nicht geändert werden", fr: "Impossible de modifier le démarrage automatique", tr: "Otomatik başlatma değiştirilemedi", tw: "無法變更自動啟動設定", uk: "Не вдалося змінити автозапуск"),
                });
                return;
            }
            Act::ToggleEtw => {
                let msg = {
                    let mut d = self.data.borrow_mut();
                    if !d.is_admin {
                        t!("Сеть по процессам требует прав администратора — запустите программу от имени администратора", "Per-process network needs administrator rights - run the program as administrator", ar: "شبكة كل عملية تحتاج صلاحيات المسؤول - شغّل البرنامج كمسؤول", ja: "プロセスごとのネットワークには管理者権限が必要です。管理者として実行してください", pt: "A rede por processo exige direitos de administrador - execute o programa como administrador", zh: "按进程统计网络需要管理员权限——请以管理员身份运行程序", es: "La red por proceso necesita permisos de administrador: ejecuta el programa como administrador", de: "Netzwerk pro Prozess erfordert Administratorrechte - Programm als Administrator ausführen", fr: "Le réseau par processus nécessite les droits d’administrateur : exécutez le programme en tant qu’administrateur", tr: "İşlem başına ağ için yönetici izni gerekiyor; programı yönetici olarak aç", tw: "個別處理程序網路流量需要系統管理員權限——請以系統管理員身分執行程式", uk: "Мережа за процесами потребує прав адміністратора — запустіть програму від імені адміністратора").to_string()
                    } else if let Some(s) = d.etw.take() {
                        crate::net::stop(s);
                        d.net.clear();
                        d.cfg.etw = false;
                        t!("Сеть по процессам выключена", "Per-process network is off", ar: "شبكة كل عملية متوقفة", ja: "プロセスごとのネットワークはオフです", pt: "A rede por processo está desligada", zh: "按进程统计网络已关闭", es: "La red por proceso está desactivada", de: "Netzwerk pro Prozess ist aus", fr: "Le réseau par processus est désactivé", tr: "İşlem başına ağ kapalı", tw: "已關閉個別處理程序網路流量", uk: "Мережа за процесами вимкнена").into()
                    } else {
                        d.etw = crate::net::start();
                        d.cfg.etw = d.etw.is_some();
                        if d.etw.is_some() { t!("Сеть по процессам включена (колонка «Сеть»)", "Per-process network is on ('Network' column)", ar: "شبكة كل عملية تعمل (عمود 'الشبكة')", ja: "プロセスごとのネットワークはオンです (「ネットワーク」列)", pt: "A rede por processo está ligada (coluna 'Rede')", zh: "按进程统计网络已开启（「网络」列）", es: "La red por proceso está activada (columna «Red»)", de: "Netzwerk pro Prozess ist an (Spalte „Netzwerk“)", fr: "Le réseau par processus est activé (colonne « Réseau »)", tr: "İşlem başına ağ açık ('Ağ' sütunu)", tw: "已開啟個別處理程序網路流量（「網路」欄）", uk: "Мережа за процесами увімкнена (колонка «Мережа»)").into() } else { t!("Не удалось запустить ETW", "Could not start ETW", ar: "تعذّر بدء ETW", ja: "ETW を開始できませんでした", pt: "Não foi possível iniciar o ETW", zh: "无法启动 ETW", es: "No se pudo iniciar ETW", de: "ETW konnte nicht gestartet werden", fr: "Impossible de démarrer ETW", tr: "ETW başlatılamadı", tw: "無法啟動 ETW", uk: "Не вдалося запустити ETW").into() }
                    }
                };
                self.toast(&msg);
                self.save_settings();
                return;
            }
            Act::ToggleGpuTemp => {
                let on = {
                    let mut d = self.data.borrow_mut();
                    d.cfg.gpu_temp_always = !d.cfg.gpu_temp_always;
                    d.cfg.gpu_temp_always
                };
                self.toast(if on { t!("Температура GPU читается постоянно", "GPU temperature is read continuously", ar: "تُقرأ حرارة GPU باستمرار", ja: "GPU 温度を常時読み取ります", pt: "A temperatura da GPU é lida continuamente", zh: "正在持续读取 GPU 温度", es: "La temperatura de la GPU se lee todo el tiempo", de: "Die GPU-Temperatur wird fortlaufend gelesen", fr: "La température du GPU est lue en continu", tr: "GPU sıcaklığı sürekli okunuyor", tw: "正在持續讀取 GPU 溫度", uk: "Температура GPU зчитується постійно") } else { t!("Температура GPU читается только на странице GPU", "GPU temperature is read only on the GPU page", ar: "تُقرأ حرارة GPU في صفحة GPU فقط", ja: "GPU 温度は GPU ページでのみ読み取ります", pt: "A temperatura da GPU é lida só na página da GPU", zh: "仅在 GPU 页面读取 GPU 温度", es: "La temperatura de la GPU solo se lee en la página de la GPU", de: "Die GPU-Temperatur wird nur auf der GPU-Seite gelesen", fr: "La température du GPU est lue uniquement dans la page GPU", tr: "GPU sıcaklığı yalnızca GPU sayfasında okunuyor", tw: "僅在 GPU 頁面讀取 GPU 溫度", uk: "Температура GPU зчитується лише на сторінці GPU") });
                self.save_settings();
                return;
            }
            Act::ToggleAskEnd => {
                {
                    let mut d = self.data.borrow_mut();
                    d.cfg.ask_end = !d.cfg.ask_end;
                }
                self.save_settings();
                return;
            }
            Act::Export => return self.export(),
            Act::CpuGraph(v) => {
                self.data.borrow_mut().cfg.cpu_graph = v;
                let mut ui = self.ui.borrow_mut();
                ui.scroll = 0.0;
                ui.drag = None;
                drop(ui);
                self.save_settings();
                return self.invalidate();
            }
            Act::ToggleKernelTimes => {
                let mut d = self.data.borrow_mut();
                d.cfg.kernel_times = !d.cfg.kernel_times;
                drop(d);
                self.save_settings();
                return self.invalidate();
            }
            Act::ToggleSummary => {
                let mut d = self.data.borrow_mut();
                d.cfg.summary = !d.cfg.summary;
                drop(d);
                let mut ui = self.ui.borrow_mut();
                ui.lay = None; // раскладка другая: список ресурсов появляется или исчезает
                ui.scroll = 0.0;
                ui.drag = None;
                drop(ui);
                self.save_settings();
                return self.invalidate();
            }
            Act::HideGpu(i) => {
                {
                    let mut d = self.data.borrow_mut();
                    if let Some(name) = d.gpus.get(i).map(|g| g.adapter.name.clone()) {
                        crate::gpu::filter::add_hidden_name(&mut d.cfg.hide_gpu, &name);
                    }
                }
                return self.refresh_perf_gpu_visibility();
            }
            Act::ToggleHideVirtualGpus => {
                {
                    let mut d = self.data.borrow_mut();
                    d.cfg.hide_virtual_gpu = !d.cfg.hide_virtual_gpu;
                }
                return self.refresh_perf_gpu_visibility();
            }
            Act::ShowHiddenGpus => {
                self.data.borrow_mut().cfg.hide_gpu.clear();
                return self.refresh_perf_gpu_visibility();
            }
            // целый такт, а не только сбор данных: и сообщения правил, и таблицы, и перерисовка (в том числе на паузе)
            Act::RefreshNow => return self.tick(),
            Act::SetSpeed(v) => {
                self.data.borrow_mut().cfg.speed = v;
                self.apply_speed();
                self.save_settings();
                return;
            }
            Act::ToggleCol(i) => return self.toggle_col(i),
            Act::ResetCols => return self.reset_cols(),
            Act::CopyPerf | Act::CopyRow => {
                let text = if act == Act::CopyRow { self.row_text() } else { self.perf_text() };
                if text.is_empty() { return; }
                nwg::Clipboard::set_data_text(&self.win, &text);
                return self.toast(t!("Скопировано", "Copied", ar: "نُسخ", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", uk: "Скопійовано"));
            }
            _ => {}
        }
        let page = self.ui.borrow().page;
        let Some(row) = self.selected_row() else {
            self.toast(t!("Сначала выберите строку в списке", "Select a row in the list first", ja: "先にリストで行を選択してください", pt: "Selecione primeiro uma linha na lista", zh: "请先在列表中选择一行", es: "Primero selecciona una fila de la lista", de: "Wählen Sie zuerst eine Zeile in der Liste aus", fr: "Sélectionnez d’abord une ligne dans la liste", tr: "Önce listeden bir satır seçin", tw: "請先在清單中選取一列", uk: "Спочатку виберіть рядок у списку", ar: "حدّد صفًا في القائمة أولًا"));
            return;
        };
        if act == Act::Toggle {
            return self.toggle_expand(&row.key);
        }
        if act == Act::Details {
            return self.go_details(&row.pids);
        }
        match page {
            Page::Services => return self.act_service(&row, act),
            Page::Startup => return self.act_startup(&row, act),
            Page::Boost => return self.act_boost(&row, act),
            Page::Rules => {
                if let Ok(i) = row.key.parse::<usize>() {
                    let mut d = self.data.borrow_mut();
                    if i < d.rules.len() {
                        match act {
                            Act::RuleDelete => { d.rules.remove(i); }
                            Act::RuleToggle => { d.rules[i].enabled = !d.rules[i].enabled; }
                            Act::RulePriority(class) => {
                                let name = d.rules[i].proc.clone();
                                if !matches!(d.rules[i].act, store::RuleAct::Priority(_)) { return; }
                                let enabled = d.rules[i].enabled;
                                store::set_priority_rule(&mut d.rules, &name, class);
                                d.rules[i].enabled = enabled;
                            }
                            _ => return,
                        }
                        d.reset_rule_timers();
                    }
                }
                self.save_settings();
                self.rebuild();
                return;
            }
            _ => {}
        }
        self.act_process(&row, act);
    }


    fn refresh_perf_gpu_visibility(&self) {
        let new_sel = {
            let d = self.data.borrow();
            let kinds = perf_kinds(&d);
            crate::gpu::filter::fallback_perf_sel(self.ui.borrow().perf_sel, &kinds)
        };
        {
            let mut ui = self.ui.borrow_mut();
            if ui.perf_sel != new_sel {
                ui.perf_sel = new_sel;
                ui.scroll = 0.0;
                ui.drag = None;
            }
            ui.lay = None;
        }
        self.data.borrow_mut().want_gpu_temp = matches!(new_sel, PerfKind::Gpu(_));
        self.save_settings();
        self.invalidate();
    }

    pub(super) fn confirm(&self, text: &str) -> bool {
        let p = nwg::MessageParams { title: t!("Подтверждение", "Confirmation", ar: "التأكيد", ja: "確認", pt: "Confirmação", zh: "确认", es: "Confirmación", de: "Bestätigung", tr: "Onay", tw: "確認", uk: "Підтвердження"), content: text, buttons: nwg::MessageButtons::YesNo, icons: nwg::MessageIcons::Warning };
        nwg::modal_message(&self.win, &p) == nwg::MessageChoice::Yes
    }

    /// The columns of a page as they are on the screen.
    fn shown_cols(&self, page: Page) -> Vec<usize> {
        order::shown(&order::whole(self.data.borrow().cfg.cols.get(&(page as usize)), columns(page).len()))
    }

    /// The selected row as it is on the screen, one tab between two columns.
    fn row_text(&self) -> String {
        let page = self.ui.borrow().page;
        self.selected_row().map(|r| joined(&r.cells, &self.shown_cols(page))).unwrap_or_default()
    }

    pub(super) fn export(&self) {
        let ui = self.ui.borrow();
        if !ui.has_table() {
            drop(ui);
            return self.toast(t!("На этой странице нечего экспортировать", "Nothing to export on this page", ar: "لا شيء لتصديره في هذه الصفحة", ja: "このページにはエクスポートするものがありません", pt: "Nada para exportar nesta página", zh: "此页面没有可导出的内容", es: "No hay nada que exportar en esta página", de: "Auf dieser Seite gibt es nichts zu exportieren", fr: "Rien à exporter sur cette page", tr: "Bu sayfada dışa aktarılacak bir şey yok", tw: "此頁面沒有可匯出的內容", uk: "На цій сторінці нічого експортувати"));
        }
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}");
        let titles = columns(ui.page);
        let cols = self.shown_cols(ui.page);
        out += &cols.iter().map(|&i| esc(titles[i].title)).collect::<Vec<_>>().join(";");
        for r in ui.rows.iter().filter(|r| !r.header) {
            out += "\r\n";
            out += &cols.iter().map(|&i| esc(r.cells.get(i).map_or("", String::as_str))).collect::<Vec<_>>().join(";");
        }
        let (y, mo, d, h, mi, s) = sys::local_time();
        let dir = winrust_common::launch::desktop_dir();
        let name = format!("rtaskmgr-{}-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}.csv", page_title(ui.page));
        drop(ui); // the dialog pumps messages: nothing may stay borrowed
        let Some(path) = save_csv_as(self.win.handle.hwnd().unwrap_or(std::ptr::null_mut()) as _, &dir, &name) else { return };
        match std::fs::write(&path, out) {
            Ok(()) => self.toast(&tf!("Сохранено: {}", "Saved: {}", ar: "حُفظ: {}", ja: "保存しました: {}", pt: "Salvo: {}", zh: "已保存：{}", es: "Guardado: {}", de: "Gespeichert: {}", fr: "Enregistré : {}", tr: "Kaydedildi: {}", tw: "已儲存：{}", uk: "Збережено: {}", path.display())),
            Err(e) => self.toast(&tf!("Не удалось сохранить CSV: {e}", "Could not save CSV: {e}", ar: "تعذّر حفظ CSV: {e}", ja: "CSV を保存できませんでした: {e}", pt: "Não foi possível salvar o CSV: {e}", zh: "无法保存 CSV：{e}", es: "No se pudo guardar el CSV: {e}", de: "CSV konnte nicht gespeichert werden: {e}", fr: "Impossible d’enregistrer le CSV : {e}", tr: "CSV kaydedilemedi: {e}", tw: "無法儲存 CSV：{e}", uk: "Не вдалося зберегти CSV: {e}")),
        }
    }

    // ================= окно, тема, настройки =================
}

/// "Save as" for a CSV export, starting on the Desktop; None when cancelled.
fn save_csv_as(owner: windows_sys::Win32::Foundation::HWND, dir: &str, name: &str) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let mut file = [0u16; 1024];
    for (to, c) in file.iter_mut().zip(name.encode_utf16().take(1023)) {
        *to = c;
    }
    let (dir, filter, ext) = (wide(dir.as_ref()), wide("CSV\0*.csv\0".as_ref()), wide("csv".as_ref()));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    (o.hwndOwner, o.lpstrFile, o.nMaxFile) = (owner, file.as_mut_ptr(), file.len() as u32);
    (o.lpstrInitialDir, o.lpstrFilter, o.lpstrDefExt) = (dir.as_ptr(), filter.as_ptr(), ext.as_ptr());
    o.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetSaveFileNameW(&mut o) } == 0 {
        return None;
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(0);
    Some(std::ffi::OsString::from_wide(&file[..n]).into())
}

pub(super) fn joined(cells: &[String], cols: &[usize]) -> String {
    cols.iter().map(|&i| cells.get(i).map_or("", String::as_str)).collect::<Vec<_>>().join("\t")
}
