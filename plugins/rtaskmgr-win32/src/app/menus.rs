use crate::{startup, store, sys};
use std::{collections::HashSet, ptr::{null, null_mut}};
use winapi::shared::windef::{HMENU, HWND};
use super::*;

impl App {
    pub(super) fn selected_row(&self) -> Option<Row> {
        let ui = self.ui.borrow();
        ui.sel.as_ref().and_then(|k| ui.rows.iter().find(|r| &r.key == k).cloned())
    }

    pub(super) fn row_menu(&self) -> Vec<MI> {
        let page = self.ui.borrow().page;
        // grey where there is nothing to do, like the buttons above the list
        let act = |text, act, b| if self.btn_enabled(&self.ui.borrow(), &self.data.borrow(), b) { MI::Item(text, act) } else { MI::Dim(text) };
        match page {
            Page::Processes | Page::Users | Page::Details => {
                let mut v = vec![];
                let pids = self.selected_row().map(|r| r.pids).unwrap_or_default();
                let (prio, half) = (shared(&pids, sys::priority_class), shared(&pids, sys::half_the_cores));
                let eff = !pids.is_empty() && pids.iter().all(|p| self.data.borrow().efficiency.contains(p));
                if let Some(r) = self.selected_row() {
                    if r.expandable {
                        v.push(MI::Item(if r.expanded { t!("Свернуть", "Collapse", ar: "طيّ", ja: "折りたたむ", pt: "Recolher", zh: "折叠", es: "Contraer", de: "Zuklappen", fr: "Réduire", tr: "Daralt", tw: "摺疊", uk: "Згорнути") } else { t!("Развернуть", "Expand", ar: "توسيع", ja: "展開", pt: "Expandir", zh: "展开", es: "Expandir", de: "Aufklappen", fr: "Développer", tr: "Genişlet", tw: "展開", uk: "Розгорнути") }, Act::Toggle));
                        v.push(MI::Sep);
                    }
                    if crate::restart::offered(&r) {
                        v.push(MI::Item(crate::restart::label(), Act::Restart));
                    }
                }
                v.extend([
                    MI::Item(t!("Снять задачу", "End task", ar: "إنهاء المهمة", ja: "タスクの終了", pt: "Finalizar tarefa", zh: "结束任务", es: "Finalizar tarea", de: "Task beenden", fr: "Terminer la tâche", tr: "Görevi sonlandır", tw: "結束工作", uk: "Зняти завдання"), Act::EndTask),
                    MI::Item(t!("Завершить дерево процессов", "End process tree", ar: "إنهاء شجرة العمليات", ja: "プロセス ツリーの終了", pt: "Finalizar árvore de processos", zh: "结束进程树", es: "Finalizar árbol de procesos", de: "Prozessstruktur beenden", fr: "Terminer l’arborescence des processus", tr: "İşlem ağacını sonlandır", tw: "結束處理程序樹狀目錄", uk: "Завершити дерево процесів"), Act::EndTree),
                    MI::Check(t!("Режим эффективности", "Efficiency mode", ar: "وضع الكفاءة", ja: "効率モード", pt: "Modo de eficiência", zh: "能效模式", es: "Modo de eficiencia", de: "Effizienzmodus", fr: "Mode d’efficacité", tr: "Verimlilik modu", tw: "效率模式", uk: "Режим ефективності"), Act::Efficiency, eff),
                    MI::Item(t!("Приостановить", "Suspend", ar: "تعليق", ja: "中断", pt: "Suspender", zh: "挂起", es: "Suspender", de: "Anhalten", fr: "Suspendre", tr: "Askıya al", tw: "暫停", uk: "Призупинити"), Act::Suspend(true)),
                    MI::Item(t!("Возобновить", "Resume", ar: "استئناف", ja: "再開", pt: "Retomar", zh: "继续", es: "Reanudar", de: "Fortsetzen", fr: "Reprendre", tr: "Devam ettir", tw: "繼續", uk: "Продовжити"), Act::Suspend(false)),
                    MI::Sep,
                    MI::Sub(t!("Приоритет", "Priority", ar: "الأولوية", ja: "優先度", pt: "Prioridade", zh: "优先级", es: "Prioridad", de: "Priorität", fr: "Priorité", tr: "Öncelik", tw: "優先順序", uk: "Пріоритет"), sys::PRIORITIES.iter().map(|p| MI::Radio(p.0, Act::Prio(p.1), prio == Some(p.1))).collect()),
                    MI::Sub(t!("Ядра процессора", "CPU cores", ar: "أنوية CPU", ja: "CPU コア", pt: "Núcleos da CPU", zh: "CPU 核心", es: "Núcleos de CPU", de: "CPU-Kerne", fr: "Cœurs du processeur", tr: "CPU çekirdekleri", tw: "CPU 核心", uk: "Ядра процесора"), vec![MI::Radio(t!("Все ядра", "All cores", ar: "كل الأنوية", ja: "すべてのコア", pt: "Todos os núcleos", zh: "所有核心", es: "Todos los núcleos", de: "Alle Kerne", fr: "Tous les cœurs", tr: "Tüm çekirdekler", tw: "所有核心", uk: "Усі ядра"), Act::Affinity(false), half == Some(false)), MI::Radio(t!("Только половина ядер", "Half of the cores only", ar: "نصف الأنوية فقط", ja: "コアの半分のみ", pt: "Apenas metade dos núcleos", zh: "仅一半核心", es: "Solo la mitad de los núcleos", de: "Nur die Hälfte der Kerne", fr: "La moitié des cœurs uniquement", tr: "Çekirdeklerin yalnızca yarısı", tw: "僅使用一半核心", uk: "Лише половина ядер"), Act::Affinity(true), half == Some(true))]),
                    MI::Sep,
                    MI::Item(t!("Открыть расположение файла", "Open file location", ar: "فتح موقع الملف", ja: "ファイルの場所を開く", pt: "Abrir local do arquivo", zh: "打开文件所在位置", es: "Abrir ubicación del archivo", de: "Dateispeicherort öffnen", fr: "Ouvrir l’emplacement du fichier", tr: "Dosya konumunu aç", tw: "開啟檔案位置", uk: "Відкрити розташування файлу"), Act::OpenDir),
                    MI::Item(t!("Копировать командную строку", "Copy command line", ar: "نسخ سطر الأوامر", ja: "コマンド ラインをコピー", pt: "Copiar linha de comando", zh: "复制命令行", es: "Copiar línea de comandos", de: "Befehlszeile kopieren", fr: "Copier la ligne de commande", tr: "Komut satırını kopyala", tw: "複製命令列", uk: "Копіювати командний рядок"), Act::CopyCmd),
                    MI::Item(t!("Свойства", "Properties", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", ko: "속성", uk: "Властивості"), Act::Properties),
                    MI::Sep,
                    MI::Item(t!("Правило: понижать приоритет при ЦП > 25% дольше 60 с", "Rule: lower priority when CPU > 25% for over 60 s", ar: "قاعدة: خفض الأولوية عند CPU > 25% لأكثر من 60 s", ja: "ルール: CPU が 60 秒を超えて 25% を超えたら優先度を下げる", pt: "Regra: reduzir a prioridade quando a CPU > 25% por mais de 60 s", zh: "规则：CPU 超过 25% 持续 60 秒以上时降低优先级", es: "Regla: bajar la prioridad si la CPU supera el 25% durante más de 60 s", de: "Regel: Priorität senken, wenn CPU > 25 % länger als 60 s", fr: "Règle : réduire la priorité si le processeur dépasse 25 % pendant plus de 60 s", tr: "Kural: CPU 60 saniyeden uzun süre %25'i aşarsa önceliği düşür", tw: "規則：當 CPU > 25% 持續超過 60 秒時降低優先順序", uk: "Правило: знижувати пріоритет, якщо ЦП > 25% довше 60 с"), Act::RuleLower),
                    MI::Item(t!("Правило: уведомлять при ЦП > 25% дольше 60 с", "Rule: notify when CPU > 25% for over 60 s", ar: "قاعدة: الإشعار عند CPU > 25% لأكثر من 60 s", ja: "ルール: CPU が 60 秒を超えて 25% を超えたら通知する", pt: "Regra: avisar quando a CPU > 25% por mais de 60 s", zh: "规则：CPU 超过 25% 持续 60 秒以上时通知", es: "Regla: avisar si la CPU supera el 25% durante más de 60 s", de: "Regel: benachrichtigen, wenn CPU > 25 % länger als 60 s", fr: "Règle : avertir si le processeur dépasse 25 % pendant plus de 60 s", tr: "Kural: CPU 60 saniyeden uzun süre %25'i aşarsa bildir", tw: "規則：當 CPU > 25% 持續超過 60 秒時通知", uk: "Правило: сповіщати, якщо ЦП > 25% довше 60 с"), Act::RuleNotify),
                ]);
                let d = self.data.borrow();
                if page != Page::Details {
                    v.insert(v.iter().rposition(|m| matches!(m, MI::Item(_, Act::OpenDir))).unwrap_or(0), details(true));
                }
                if let Some(name) = priority_rule_name(&d.procs, &pids) {
                    v.push(priority_rule_menu(d.rules.iter().filter(|r| r.enabled && r.proc == name).find_map(rule_priority)));
                }
                v
            }
            Page::Services => vec![act(t!("Запустить службу", "Start service", ar: "بدء الخدمة", ja: "サービスを開始", pt: "Iniciar serviço", zh: "启动服务", es: "Iniciar servicio", de: "Dienst starten", fr: "Démarrer le service", tr: "Hizmeti başlat", tw: "啟動服務", uk: "Запустити службу"), Act::SvcStart, Btn::SvcStart), act(t!("Остановить службу", "Stop service", ar: "إيقاف الخدمة", ja: "サービスを停止", pt: "Parar serviço", zh: "停止服务", es: "Detener servicio", de: "Dienst beenden", fr: "Arrêter le service", tr: "Hizmeti durdur", tw: "停止服務", uk: "Зупинити службу"), Act::SvcStop, Btn::SvcStop), MI::Sep, details(self.selected_row().is_some_and(|r| r.pids != [0]))],
            Page::Startup => vec![act(t!("Включить", "Enable", ar: "تمكين", ja: "有効にする", pt: "Ativar", zh: "启用", es: "Habilitar", de: "Aktivieren", fr: "Activer", tr: "Etkinleştir", tw: "啟用", uk: "Увімкнути"), Act::StartEnable, Btn::StartEnable), act(t!("Отключить", "Disable", ar: "تعطيل", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Deshabilitar", de: "Deaktivieren", fr: "Désactiver", tr: "Devre dışı bırak", tw: "停用", uk: "Вимкнути"), Act::StartDisable, Btn::StartDisable), MI::Sep, MI::Item(t!("Открыть расположение файла", "Open file location", ar: "فتح موقع الملف", ja: "ファイルの場所を開く", pt: "Abrir local do arquivo", zh: "打开文件所在位置", es: "Abrir ubicación del archivo", de: "Dateispeicherort öffnen", fr: "Ouvrir l’emplacement du fichier", tr: "Dosya konumunu aç", tw: "開啟檔案位置", uk: "Відкрити розташування файлу"), Act::OpenDir), MI::Item(t!("Свойства", "Properties", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", ko: "속성", uk: "Властивості"), Act::Properties)],
            Page::Rules => {
                let rule = self.selected_row().and_then(|r| r.key.parse::<usize>().ok())
                    .and_then(|i| self.data.borrow().rules.get(i).cloned());
                let enabled = rule.as_ref().is_some_and(|r| r.enabled);
                let mut items = vec![
                    MI::Check(t!("Включено", "Enabled", ar: "مفعّل", ja: "有効", pt: "Ativada", zh: "已启用", es: "Activada", de: "Aktiviert", fr: "Activée", tr: "Etkin", tw: "已啟用", ko: "사용", uk: "Увімкнено"), Act::RuleToggle, enabled),
                    MI::Item(t!("Удалить правило", "Delete rule", ar: "حذف القاعدة", ja: "ルールを削除", pt: "Excluir regra", zh: "删除规则", es: "Eliminar regla", de: "Regel löschen", fr: "Supprimer la règle", tr: "Kuralı sil", tw: "刪除規則", uk: "Видалити правило"), Act::RuleDelete),
                ];
                if let Some(class) = rule.as_ref().and_then(rule_priority) {
                    items.insert(0, priority_rule_menu(Some(class)));
                }
                items
            }
            Page::Boost => vec![MI::Item(t!("Включить", "Enable", ar: "تمكين", ja: "有効にする", pt: "Ativar", zh: "启用", es: "Habilitar", de: "Aktivieren", fr: "Activer", tr: "Etkinleştir", tw: "啟用", uk: "Увімкнути"), Act::BoostOn), MI::Item(t!("Выключить", "Disable", ar: "تعطيل", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Deshabilitar", de: "Deaktivieren", fr: "Désactiver", tr: "Devre dışı bırak", tw: "停用", uk: "Вимкнути"), Act::BoostOff)],
            _ => vec![],
        }
    }

    pub(super) fn more_menu(&self) -> Vec<MI> {
        let d = self.data.borrow();
        vec![
            MI::Item(t!("Запустить новую задачу", "Run new task", ar: "تشغيل مهمة جديدة", ja: "新しいタスクの実行", pt: "Executar nova tarefa", zh: "运行新任务", es: "Ejecutar nueva tarea", de: "Neuen Task ausführen", fr: "Exécuter une nouvelle tâche", tr: "Yeni görev çalıştır", tw: "執行新工作", uk: "Запустити нове завдання"), Act::RunTask),
            MI::Item(t!("Экспорт в CSV", "Export to CSV", ar: "تصدير إلى CSV", ja: "CSV にエクスポート", pt: "Exportar para CSV", zh: "导出为 CSV", es: "Exportar a CSV", de: "Als CSV exportieren", fr: "Exporter au format CSV", tr: "CSV'ye aktar", tw: "匯出為 CSV", uk: "Експорт у CSV"), Act::Export),
            MI::Sep,
            MI::Sub(t!("Тема", "Theme", ar: "السمة", ja: "テーマ", pt: "Tema", zh: "主题", es: "Tema", de: "Design", fr: "Thème", tr: "Tema", tw: "佈景主題", ko: "테마", uk: "Тема"), if crate::ui::theme_fixed() { vec![MI::Dim(crate::ui::theme_fixed_note())] } else { vec![MI::Check(t!("Светлая", "Light", ar: "فاتح", ja: "ライト", pt: "Claro", zh: "浅色", es: "Claro", de: "Hell", fr: "Clair", tr: "Açık", tw: "淺色", uk: "Світла"), Act::SetTheme(0), d.cfg.theme == 0), MI::Check(t!("Тёмная", "Dark", ar: "داكن", ja: "ダーク", pt: "Escuro", zh: "深色", es: "Oscuro", de: "Dunkel", fr: "Sombre", tr: "Koyu", tw: "深色", uk: "Темна"), Act::SetTheme(1), d.cfg.theme == 1), MI::Check(t!("Системная", "System", ar: "النظام", ja: "システム", pt: "Sistema", zh: "系统", es: "Sistema", fr: "Système", tr: "Sistem", tw: "系統", uk: "Системна"), Act::SetTheme(2), d.cfg.theme == 2)] }),
            MI::Item(t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", uk: "Параметри"), Act::Go(Page::Settings)),
        ]
        .into_iter()
        .chain((!d.is_admin).then_some([MI::Sep, MI::Item(t!("Перезапустить от имени администратора", "Restart as administrator", ar: "إعادة التشغيل كمسؤول", ja: "管理者として再起動", pt: "Reiniciar como administrador", zh: "以管理员身份重启", es: "Reiniciar como administrador", de: "Als Administrator neu starten", fr: "Redémarrer en tant qu’administrateur", tr: "Yönetici olarak yeniden başlat", tw: "以系統管理員身分重新啟動", uk: "Перезапустити від імені адміністратора"), Act::RelaunchAdmin)]).into_iter().flatten())
        .collect()
    }

    /// Меню по правой кнопке на странице «Производительность», как в диспетчере задач Windows.
    /// «Изменить график на» и «Показать время ядра» относятся только к ЦП.
    pub(super) fn perf_menu(&self, include_selected_gpu: bool) -> Vec<MI> {
        let d = self.data.borrow();
        let sel = self.ui.borrow().perf_sel;
        perf_menu_items(sel, &d.gpus, &d.cfg, include_selected_gpu)
    }

    /// Текст выбранного ресурса для буфера обмена: заголовок, устройство, показатели и сведения.
    pub(super) fn perf_text(&self) -> String {
        let d = self.data.borrow();
        let sel = self.ui.borrow().perf_sel;
        let items = perf_items(&d);
        let Some(it) = items.iter().find(|i| i.kind == sel).or_else(|| items.first()) else { return String::new() };
        let mut out = it.big_title.clone();
        if !it.device.is_empty() {
            out += &format!("\t{}", it.device);
        }
        out.push('\n');
        for (k, v) in it.stats.iter().chain(it.facts.iter()) {
            // подписи кончаются на «:», «：» (китайский, японский) или « :» (французский)
            out += &format!("{}\t{}\n", k.trim_end_matches([':', '：']).trim_end(), v);
        }
        out
    }

    pub fn tray_menu(&self) -> Vec<MI> {
        let d = self.data.borrow();
        vec![
            MI::Item(t!("Показать окно", "Show window", ar: "إظهار النافذة", ja: "ウィンドウを表示", pt: "Mostrar janela", zh: "显示窗口", es: "Mostrar ventana", de: "Fenster anzeigen", fr: "Afficher la fenêtre", tr: "Pencereyi göster", tw: "顯示視窗", uk: "Показати вікно"), Act::ShowWindow),
            MI::Sep,
            MI::Check(t!("Закрытие окна сворачивает в трей", "Closing the window minimizes to tray", ar: "إغلاق النافذة يصغّرها إلى علبة النظام", ja: "ウィンドウを閉じるとトレイに最小化", pt: "Fechar a janela minimiza para a bandeja", zh: "关闭窗口时最小化到托盘", es: "Cerrar la ventana la minimiza a la bandeja", de: "Beim Schließen des Fensters in den Infobereich minimieren", fr: "La fermeture de la fenêtre réduit l’application dans la zone de notification", tr: "Pencereyi kapatınca tepsiye küçült", tw: "關閉視窗時最小化至系統匣", uk: "Закриття вікна згортає його в трей"), Act::ToggleTray, d.cfg.to_tray),
            MI::Check(t!("Запускать при входе в Windows", "Start with Windows", ar: "البدء مع Windows", ja: "Windows と同時に起動", pt: "Iniciar com o Windows", zh: "随 Windows 启动", es: "Iniciar con Windows", de: "Mit Windows starten", fr: "Démarrer avec Windows", tr: "Windows ile başlat", tw: "隨 Windows 啟動", uk: "Запускати під час входу в Windows"), Act::ToggleAutostart, startup::self_autostart()),
            MI::Check(t!("Сеть по процессам (ETW, администратор)", "Per-process network (ETW, administrator)", ar: "شبكة كل عملية (ETW، المسؤول)", ja: "プロセスごとのネットワーク (ETW、管理者)", pt: "Rede por processo (ETW, administrador)", zh: "按进程统计网络（ETW，管理员）", es: "Red por proceso (ETW, administrador)", de: "Netzwerk pro Prozess (ETW, Administrator)", fr: "Réseau par processus (ETW, administrateur)", tr: "İşlem başına ağ (ETW, yönetici)", tw: "個別處理程序網路流量（ETW，系統管理員）", uk: "Мережа за процесами (ETW, адміністратор)"), Act::ToggleEtw, d.etw.is_some()),
            MI::Sep,
        ]
        .into_iter()
        .chain((!d.is_admin).then_some(MI::Item(t!("Перезапустить от имени администратора", "Restart as administrator", ar: "إعادة التشغيل كمسؤول", ja: "管理者として再起動", pt: "Reiniciar como administrador", zh: "以管理员身份重启", es: "Reiniciar como administrador", de: "Als Administrator neu starten", fr: "Redémarrer en tant qu’administrateur", tr: "Yönetici olarak yeniden başlat", tw: "以系統管理員身分重新啟動", uk: "Перезапустити від імені адміністратора"), Act::RelaunchAdmin)))
        .chain([MI::Item(t!("Выход", "Exit", ar: "خروج", ja: "終了", pt: "Sair", zh: "退出", es: "Salir", de: "Beenden", fr: "Quitter", tr: "Çıkış", tw: "結束", uk: "Вихід"), Act::Exit)])
        .collect()
    }

    pub fn show_menu(&self, hwnd: HWND, items: &[MI], x: i32, y: i32) -> Option<Act> {
        if items.is_empty() {
            return None;
        }
        set_menu_theme(self.ui.borrow().th.dark);
        let mut acts: Vec<Act> = vec![];
        let menu = build_menu(items, &mut acts);
        let id = unsafe {
            SetForegroundWindow(hwnd);
            TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, x, y, hwnd, null_mut())
        };
        unsafe { DestroyMenu(menu) };
        (id > 0).then(|| acts[id as usize - 1])
    }

    // ================= действия =================
}

/// Grey for a service that is not running.
fn details(running: bool) -> MI {
    let text = t!("Перейти к подробностям", "Go to details", ja: "詳細の表示", pt: "Ir para detalhes", zh: "转到详细信息", es: "Ir a detalles", de: "Zu Details wechseln", fr: "Accéder aux détails", tr: "Ayrıntılara git", tw: "移至詳細資料", ko: "세부 정보로 이동", uk: "Перейти до подробиць");
    if running { MI::Item(text, Act::Details) } else { MI::Dim(text) }
}

fn build_menu(items: &[MI], acts: &mut Vec<Act>) -> HMENU {
    unsafe {
        let m = CreatePopupMenu();
        for it in items {
            match it {
                MI::Item(t, a) => {
                    acts.push(*a);
                    AppendMenuW(m, MF_STRING, acts.len(), wide(t).as_ptr());
                }
                MI::Check(t, a, on) => {
                    acts.push(*a);
                    AppendMenuW(m, MF_STRING | if *on { MF_CHECKED } else { 0 }, acts.len(), wide(t).as_ptr());
                }
                MI::Radio(t, a, on) => {
                    acts.push(*a);
                    let mut text = wide(t);
                    let mut mii: MENUITEMINFOW = std::mem::zeroed();
                    mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
                    mii.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING;
                    mii.fType = MFT_STRING | MFT_RADIOCHECK;
                    mii.fState = if *on { MFS_CHECKED } else { 0 };
                    mii.wID = acts.len() as u32;
                    mii.dwTypeData = text.as_mut_ptr();
                    InsertMenuItemW(m, GetMenuItemCount(m) as u32, 1, &mii);
                }
                MI::Dim(t) => {
                    AppendMenuW(m, MF_STRING | MF_GRAYED, 0, wide(t).as_ptr());
                }
                MI::Sep => {
                    AppendMenuW(m, MF_SEPARATOR, 0, null());
                }
                MI::Sub(t, sub) => {
                    let h = build_menu(sub, acts);
                    AppendMenuW(m, MF_POPUP, h as usize, wide(t).as_ptr());
                }
            }
        }
        m
    }
}

/// Тёмные/светлые системные меню (недокументированные функции uxtheme: 135 — AllowDarkModeForApp / SetPreferredAppMode, 136 — FlushMenuThemes).
pub fn set_menu_theme(dark: bool) {
    winrust_common::style::set_menu_theme(!dark);
}


pub(super) fn priority_rule_name(procs: &[Proc], pids: &[u32]) -> Option<String> {
    let names: HashSet<String> = pids.iter().map(|pid|
        procs.iter().find(|p| p.pid == *pid).map(|p| p.name.to_lowercase())
    ).collect::<Option<_>>()?;
    if names.len() != 1 { return None; }
    let name = names.into_iter().next()?;
    (!CRITICAL.contains(&name.as_str())).then_some(name)
}

fn rule_priority(r: &store::Rule) -> Option<u32> {
    if let store::RuleAct::Priority(class) = r.act { Some(class) } else { None }
}

/// What all of these processes have in common, None when they differ.
pub(super) fn shared<T: PartialEq>(pids: &[u32], of: impl Fn(u32) -> Option<T>) -> Option<T> {
    let first = of(*pids.first()?)?;
    pids[1..].iter().all(|&p| of(p).as_ref() == Some(&first)).then_some(first)
}

pub(super) fn priority_rule_menu(current: Option<u32>) -> MI {
    MI::Sub(t!("Всегда использовать приоритет", "Always use priority", ar: "استخدام الأولوية دائمًا", ja: "常に使用する優先度", pt: "Sempre usar prioridade", zh: "始终使用优先级", es: "Usar siempre la prioridad", de: "Priorität immer verwenden", fr: "Toujours utiliser la priorité", tr: "Her zaman bu önceliği kullan", tw: "一律使用優先順序", ko: "항상 우선순위 사용", uk: "Завжди використовувати пріоритет"), sys::PRIORITIES.iter().map(|p| MI::Radio(p.0, Act::RulePriority(p.1), current == Some(p.1))).collect())
}

fn push_gpu_visibility_items(v: &mut Vec<MI>, cfg: &store::Settings) {
    v.push(MI::Check(
        t!("Скрывать виртуальные GPU", "Hide virtual GPUs", ar: "إخفاء وحدات GPU الافتراضية", ja: "仮想 GPU を非表示にする", pt: "Ocultar GPUs virtuais", zh: "隐藏虚拟 GPU", cs: "Skrýt virtuální GPU", es: "Ocultar GPUs virtuales", de: "Virtuelle GPUs ausblenden", fr: "Masquer les GPU virtuels", tr: "Sanal GPU'ları gizle", tw: "隱藏虛擬 GPU", ko: "가상 GPU 숨기기", uk: "Приховувати віртуальні GPU"),
        Act::ToggleHideVirtualGpus,
        cfg.hide_virtual_gpu,
    ));
    if !cfg.hide_gpu.is_empty() {
        v.push(MI::Item(
            t!("Показать скрытые GPU", "Show hidden GPUs", ar: "إظهار وحدات GPU المخفية", ja: "非表示の GPU を表示する", pt: "Mostrar GPUs ocultas", zh: "显示已隐藏的 GPU", cs: "Zobrazit skrytá GPU", es: "Mostrar GPUs ocultas", de: "Ausgeblendete GPUs anzeigen", fr: "Afficher les GPU masqués", tr: "Gizli GPU'ları göster", tw: "顯示已隱藏的 GPU", ko: "숨겨진 GPU 표시", uk: "Показати приховані GPU"),
            Act::ShowHiddenGpus,
        ));
    }
}

pub(super) fn perf_menu_items(sel: PerfKind, gpus: &[GpuState], cfg: &store::Settings, include_selected_gpu: bool) -> Vec<MI> {
    let cpu = sel == PerfKind::Cpu;
    let gpu_sel = include_selected_gpu
        .then(|| match sel {
            PerfKind::Gpu(i) if gpus.get(i).is_some_and(|g| !g.adapter.npu && !crate::gpu::filter::is_hidden(g, cfg)) => Some(i),
            _ => None,
        })
        .flatten();
    let g = cfg.cpu_graph;
    let mut v: Vec<MI> = vec![];
    if cpu {
        v.push(MI::Sub(t!("Изменить график на", "Change graph to", ar: "تغيير الرسم البياني إلى", ja: "グラフの変更", pt: "Alterar gráfico para", zh: "将图形更改为", es: "Cambiar gráfico a", de: "Diagramm ändern in", fr: "Modifier le graphique en", tr: "Grafiği şuna değiştir", tw: "變更圖表為", uk: "Змінити графік на"), vec![
            MI::Radio(t!("Общая загрузка", "Overall utilization", ar: "الاستخدام الإجمالي", ja: "全体の使用率", pt: "Utilização geral", zh: "总体利用率", es: "Uso general", de: "Gesamtauslastung", fr: "Utilisation globale", tr: "Genel kullanım", tw: "整體使用率", uk: "Загальне завантаження"), Act::CpuGraph(0), g == 0),
            MI::Radio(t!("Логические процессоры", "Logical processors", ar: "المعالجات المنطقية", ja: "論理プロセッサ", pt: "Processadores lógicos", zh: "逻辑处理器", es: "Procesadores lógicos", de: "Logische Prozessoren", fr: "Processeurs logiques", tr: "Mantıksal işlemciler", tw: "邏輯處理器", uk: "Логічні процесори"), Act::CpuGraph(1), g == 1),
            // вида по узлам NUMA пока нет: пункт серый на любой машине, а не включённый, но рисующий общую загрузку
            MI::Dim(t!("Узлы NUMA", "NUMA nodes", ar: "عقد NUMA", ja: "NUMA ノード", pt: "Nós NUMA", zh: "NUMA 节点", es: "Nodos NUMA", de: "NUMA-Knoten", fr: "Nœuds NUMA", tr: "NUMA düğümleri", tw: "NUMA 節點", uk: "Вузли NUMA")),
        ]));
        v.push(MI::Check(t!("Показать время ядра", "Show kernel times", ar: "إظهار أوقات النواة", ja: "カーネル時間を表示", pt: "Mostrar tempos de kernel", zh: "显示内核时间", es: "Mostrar tiempos de kernel", de: "Kernelzeiten anzeigen", fr: "Afficher les temps du noyau", tr: "Çekirdek sürelerini göster", tw: "顯示核心時間", uk: "Показувати час ядра"), Act::ToggleKernelTimes, cfg.kernel_times));
        v.push(MI::Sep);
    }
    if let Some(i) = gpu_sel {
        v.push(MI::Item(
            t!("Скрыть этот GPU", "Hide this GPU", ar: "إخفاء هذا GPU", ja: "この GPU を非表示にする", pt: "Ocultar esta GPU", zh: "隐藏此 GPU", cs: "Skrýt toto GPU", es: "Ocultar esta GPU", de: "Diese GPU ausblenden", fr: "Masquer ce GPU", tr: "Bu GPU'yu gizle", tw: "隱藏此 GPU", ko: "이 GPU 숨기기", uk: "Приховати цей GPU"),
            Act::HideGpu(i),
        ));
        push_gpu_visibility_items(&mut v, cfg);
        v.push(MI::Sep);
    }
    v.push(MI::Check(t!("Сводка графиков", "Graph summary view", ar: "عرض ملخص الرسم البياني", ja: "グラフ概要ビュー", pt: "Exibição de resumo do gráfico", zh: "图表摘要视图", es: "Vista de resumen de gráficos", de: "Diagrammzusammenfassung", fr: "Vue résumée du graphique", tr: "Grafik özeti görünümü", tw: "圖表摘要檢視", uk: "Зведений перегляд графіків"), Act::ToggleSummary, cfg.summary));
    v.push(MI::Sub(t!("Вид", "View", ar: "عرض", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Вигляд"), vec![
        MI::Item(t!("Обновить сейчас", "Refresh now", ar: "التحديث الآن", ja: "今すぐ更新", pt: "Atualizar agora", zh: "立即刷新", es: "Actualizar ahora", de: "Jetzt aktualisieren", fr: "Actualiser maintenant", tr: "Şimdi yenile", tw: "立即重新整理", uk: "Оновити зараз"), Act::RefreshNow),
        MI::Sub(t!("Частота обновления", "Update speed", ar: "سرعة التحديث", ja: "更新頻度", pt: "Velocidade de atualização", zh: "更新速度", es: "Velocidad de actualización", de: "Aktualisierungsgeschwindigkeit", fr: "Vitesse de mise à jour", tr: "Güncelleme hızı", tw: "更新速度", uk: "Частота оновлення"), vec![
            MI::Radio(t!("Высокая", "High", ar: "عالية", ja: "高", pt: "Alta", zh: "高", es: "Alta", de: "Hoch", fr: "Élevée", tr: "Yüksek", tw: "高", uk: "Висока"), Act::SetSpeed(0), cfg.speed == 0),
            MI::Radio(t!("Обычная", "Normal", ar: "عادي", ja: "標準", pt: "Normal", zh: "正常", es: "Normal", de: "Normal", fr: "Normale", tr: "Normal", tw: "一般", uk: "Звичайна"), Act::SetSpeed(1), cfg.speed == 1),
            MI::Radio(t!("Низкая", "Low", ar: "منخفضة", ja: "低", pt: "Baixa", zh: "低", es: "Baja", de: "Niedrig", fr: "Faible", tr: "Düşük", tw: "低", uk: "Низька"), Act::SetSpeed(2), cfg.speed == 2),
            MI::Radio(t!("Приостановлено", "Paused", ar: "متوقف مؤقتًا", ja: "一時停止", pt: "Pausado", zh: "已暂停", es: "En pausa", de: "Angehalten", fr: "Suspendu", tr: "Duraklatıldı", tw: "已暫停", uk: "Призупинено"), Act::SetSpeed(3), cfg.speed == 3),
        ]),
    ]));
    if gpu_sel.is_none() {
        v.push(MI::Sep);
        push_gpu_visibility_items(&mut v, cfg);
    }
    v.push(MI::Sep);
    v.push(MI::Item(t!("Копировать\tCtrl+C", "Copy\tCtrl+C", ar: "نسخ\tCtrl+C", ja: "コピー\tCtrl+C", pt: "Copiar\tCtrl+C", zh: "复制\tCtrl+C", es: "Copiar\tCtrl+C", de: "Kopieren\tStrg+C", fr: "Copier\tCtrl+C", tr: "Kopyala\tCtrl+C", tw: "複製\tCtrl+C", uk: "Копіювати\tCtrl+C"), Act::CopyPerf));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(items: &[MI]) -> Vec<Act> {
        let mut out = vec![];
        for it in items {
            match it {
                MI::Item(_, a) | MI::Check(_, a, _) | MI::Radio(_, a, _) => out.push(*a),
                MI::Sub(_, sub) => out.extend(acts(sub)),
                MI::Dim(_) | MI::Sep => {}
            }
        }
        out
    }

    fn mk_gpu(name: &str, npu: bool) -> GpuState {
        GpuState {
            adapter: crate::gpu::Adapter { name: name.into(), npu, ..Default::default() },
            reg: Default::default(),
            util: 0.0,
            ded_used: 0,
            shr_used: 0,
            temp: None,
            series: Default::default(),
        }
    }

    #[test]
    fn perf_menu_offers_gpu_hide_on_gpu_tile_and_restore_everywhere() {
        let gpus = vec![mk_gpu("AMD Radeon(TM) 610M", false), mk_gpu("NPU Compute Accelerator Device", true)];
        let mut cfg = store::Settings::default();

        // GPU tile with nothing hidden yet: Hide this GPU + Hide virtual GPUs, no Show hidden GPUs.
        let gpu_acts = acts(&perf_menu_items(PerfKind::Gpu(0), &gpus, &cfg, true));
        assert!(gpu_acts.contains(&Act::HideGpu(0)));
        assert!(gpu_acts.contains(&Act::ToggleHideVirtualGpus));
        assert!(!gpu_acts.contains(&Act::ShowHiddenGpus));

        // Empty sidebar area while GPU is selected: no Hide this GPU, still offers Hide virtual GPUs.
        let empty_acts = acts(&perf_menu_items(PerfKind::Gpu(0), &gpus, &cfg, false));
        assert!(!empty_acts.contains(&Act::HideGpu(0)));
        assert!(empty_acts.contains(&Act::ToggleHideVirtualGpus));

        // NPU tile: no Hide this GPU.
        let npu_acts = acts(&perf_menu_items(PerfKind::Gpu(1), &gpus, &cfg, true));
        assert!(!npu_acts.contains(&Act::HideGpu(1)));
        assert!(npu_acts.contains(&Act::ToggleHideVirtualGpus));

        // Once a GPU is hidden by name, CPU/Memory/empty sidebar menu exposes Show hidden GPUs.
        cfg.hide_gpu.push("AMD Radeon(TM) 610M".into());
        let cpu_acts = acts(&perf_menu_items(PerfKind::Cpu, &gpus, &cfg, true));
        assert!(!cpu_acts.contains(&Act::HideGpu(0)));
        assert!(cpu_acts.contains(&Act::ToggleHideVirtualGpus));
        assert!(cpu_acts.contains(&Act::ShowHiddenGpus));
    }
}

