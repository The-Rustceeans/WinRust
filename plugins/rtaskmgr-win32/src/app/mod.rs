//! Окно приложения: состояние интерфейса, раскладка, события, меню и действия.
use crate::{data::*, draw::*, model::*, store, sys, ui::*};
use native_windows_gui as nwg;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    time::Instant,
};
use winapi::um::winuser::*;

mod actions;
mod clicks;
mod columns;
mod keyboard;
mod layout;
pub mod looks;
mod lifecycle;
mod menus;
mod mouse;
mod navigate;
mod row_actions;
mod search_edit;

pub use columns::HeadDrag;
pub use layout::{ICON_BTN_W, REPAINT_TIMER, TOAST_TIMER};
pub use menus::set_menu_theme;
pub use navigate::{EDIT_KEYS, LIST_KEYS};
pub(crate) use search_edit::{
    SEARCH_MAX_LOGICAL, SEARCH_MIN_LOGICAL, new_search_edit, search_cue_for_width, search_min_w, search_placeholder,
};
#[cfg(test)]
pub use row_actions::descendants;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    RunTask,
    EndTask,
    Restart,
    Efficiency,
    More,
    SvcStart,
    SvcStop,
    StartEnable,
    StartDisable,
    RuleDelete,
    BoostOn,
    BoostOff,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    None,
    NavToggle,
    Nav(usize),
    Button(Btn),
    /// The number of the header among the shown ones (`Lay::cols`).
    Header(usize),
    /// Граница колонки i (между i-1 и i) — тянется мышью.
    ColResize(usize),
    /// Кнопки окна «Запустить новую задачу».
    RunOk,
    RunCancel,
    RunBrowse,
    RunPanel,
    Row(usize),
    Chevron(usize),
    VBar,
    PerfItem(usize),
    Setting(usize),
}

#[derive(Clone)]
pub struct Lay {
    pub client: R,
    pub nav: R,
    pub nav_toggle: R,
    pub nav_items: Vec<R>,
    pub band: R,
    pub title: R,
    pub search: R,
    pub search_cue: &'static str,
    pub buttons: Vec<(R, Btn, &'static str, char)>,
    pub body: R,
    pub header: R,
    pub rows_area: R,
    /// The shown columns, left to right, as indices in `columns()`; `col_x` has their borders, one more than columns.
    pub cols: Vec<usize>,
    pub col_x: Vec<i32>,
    pub vbar: R,
    pub perf_list: R,
    pub perf_items: Vec<R>,
    pub perf_main: R,
    pub perf_content_h: f64,
    pub perf_last_bottom: i32,
    pub setting_cards: Vec<(R, SettingId)>,
    /// Окно «Запустить новую задачу»: панель, поле ввода (настоящий контрол поверх), кнопки.
    pub run_panel: R,
    pub run_label: R,
    pub run_input: R,
    pub run_ok: R,
    pub run_cancel: R,
    pub run_browse: R,
}

pub struct Ui {
    pub page: Page,
    pub nav_open: bool,
    pub th: Theme,
    pub last_style: winrust_common::style::Style,
    pub rows: Vec<Row>,
    pub sel: Option<String>,
    /// Row order held while the pointer is over the list (see `keep_order`).
    pub hold: Option<Vec<String>>,
    pub hover_list: bool,
    pub expanded: HashSet<String>,
    pub sorts: HashMap<Page, (usize, bool)>,
    pub search: String,
    pub hit: Hit,
    pub mouse: (i32, i32),
    pub scroll: f64,
    pub drag: Option<(i32, f64)>,
    pub perf_sel: PerfKind,
    pub toast: Option<(String, Instant)>,
    pub tip: Option<(String, (i32, i32))>,
    pub lay: Option<Lay>,
    pub last_click: Option<(Instant, String)>,
    /// Перетаскивание границы колонки: (граница i, x нажатия, ширина колонки i-1 в начале).
    pub col_drag: Option<(usize, i32, f64)>,
    pub head_drag: Option<HeadDrag>,
    /// Открыто ли окно «Запустить новую задачу» (текст живёт в настоящем поле ввода).
    pub run: bool,
}

impl Ui {
    pub fn sort_of(&self, p: Page) -> (usize, bool) {
        self.sorts.get(&p).copied().unwrap_or_else(|| default_sort(p))
    }
    pub fn page_has_search(&self) -> bool {
        matches!(self.page, Page::Processes | Page::Users | Page::Details | Page::Services | Page::Startup | Page::History | Page::Rules)
    }
    pub fn has_table(&self) -> bool {
        self.page_has_search() || self.page == Page::Boost
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    RunTask,
    EndTask,
    Restart,
    EndTree,
    Efficiency,
    Suspend(bool),
    Prio(u32),
    Affinity(bool),
    OpenDir,
    CopyCmd,
    Properties,
    Details,
    RuleLower,
    RuleNotify,
    RulePriority(u32),
    RuleToggle,
    RuleDelete,
    SvcStart,
    SvcStop,
    StartEnable,
    StartDisable,
    BoostOn,
    BoostOff,
    Export,
    SetTheme(u8),
    ToggleTray,
    ToggleAutostart,
    ToggleEtw,
    ToggleGpuTemp,
    ToggleAskEnd,
    ShowWindow,
    RelaunchAdmin,
    Exit,
    Toggle,
    Go(Page),
    /// Страница «Производительность», ЦП: вид графика (0 общий, 1 логические процессоры, 2 узлы NUMA).
    CpuGraph(u8),
    ToggleKernelTimes,
    ToggleSummary,
    RefreshNow,
    SetSpeed(u8),
    CopyPerf,
    CopyRow,
    ToggleCol(usize),
    ResetCols,
}

/// `Ui::last_click` key of a click on the Performance graph (double-click there toggles the graph summary view).
pub(super) const PERF_GRAPH: &str = "\0perf-graph";

pub enum MI {
    Item(&'static str, Act),
    Check(&'static str, Act, bool),
    /// Переключатель из набора: помечается точкой, а не галочкой («Изменить график на»).
    Radio(&'static str, Act, bool),
    /// Недоступный (серый) пункт, как «Узлы NUMA».
    Dim(&'static str),
    Sep,
    Sub(&'static str, Vec<MI>),
}

pub struct App {
    pub win: nwg::Window,
    pub search: nwg::TextInput,
    /// Поле ввода окна «Запустить новую задачу»: настоящий контрол, виден только пока окно открыто.
    pub run_input: nwg::TextInput,
    #[allow(dead_code, deprecated)] // owned only to stay alive: dropping it stops the 1 s refresh
    pub timer: nwg::Timer,
    pub tray: nwg::TrayNotification,
    #[allow(dead_code)] // the tray and the window keep using these handles: they must outlive them
    pub tray_icon: nwg::Icon,
    pub tray_meter: RefCell<crate::tray_icon::TrayCpuMeter>,
    #[allow(dead_code)]
    pub icon_big: nwg::Icon,
    pub data: RefCell<Data>,
    pub ui: RefCell<Ui>,
    pub fonts: Fonts,
    pub scale: f64,
    pub edit_brush: Cell<isize>,
    pub search_rect: Cell<R>,
    pub search_cue: Cell<&'static str>,
    pub run_rect: Cell<R>,
    pub last_tick: Cell<Instant>,
    /// What the table on screen shows, part by part.
    pub painted: RefCell<Vec<looks::Look>>,
    pub dress: Cell<Option<looks::Dress>>,
    /// A reading of the system runs in the background; its result comes through `gathered` with a `GATHERED` message.
    pub gathering: Cell<bool>,
    pub gathered: (std::sync::mpsc::Sender<Gathered>, std::sync::mpsc::Receiver<Gathered>),
    /// Background readings of the startup list: the number of the last one asked for, and of the last one that arrived.
    pub startup_asked: Cell<u32>,
    pub startup_got: Cell<u32>,
    pub startup_read: (std::sync::mpsc::Sender<StartupRead>, std::sync::mpsc::Receiver<StartupRead>),
}

pub type StartupRead = (u32, Vec<crate::startup::Item>);

pub const GATHERED: u32 = WM_APP + 0x51;
pub const STARTUP_READ: u32 = WM_APP + 0x52;

pub(super) fn layout_log_path() -> Option<&'static std::ffi::OsString> {
    static P: std::sync::OnceLock<Option<std::ffi::OsString>> = std::sync::OnceLock::new();
    // only for autotests, and never elevated: the variable names a file to overwrite
    P.get_or_init(|| std::env::var_os("RTASKMGR_LAYOUT_LOG").filter(|_| !sys::is_admin())).as_ref()
}

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Ширина колонки: заданная перетаскиванием границы или по умолчанию (0 — «всё оставшееся место»).
pub fn col_width(cfg: &store::Settings, page: Page, i: usize, default: f64) -> f64 {
    if default == 0.0 {
        return 0.0; // гибкая колонка всегда занимает остаток — её ширину не запоминаем
    }
    cfg.colw.get(&(page as usize)).and_then(|v| v.get(i)).copied().filter(|w| *w > 0.0).map_or(default, |w| w.clamp(COL_MIN, COL_MAX))
}

pub(super) fn page_buttons(p: Page) -> Vec<(Btn, &'static str, char)> {
    match p {
        Page::Processes => vec![(Btn::RunTask, t!("Запустить новую задачу", "Run new task", ar: "تشغيل مهمة جديدة", ja: "新しいタスクの実行", pt: "Executar nova tarefa", zh: "运行新任务", es: "Ejecutar nueva tarea", de: "Neuen Task ausführen", fr: "Exécuter une nouvelle tâche", tr: "Yeni görev çalıştır", tw: "執行新工作", uk: "Запустити нове завдання", it: "Esegui nuova attività"), '\u{E710}'), (Btn::EndTask, t!("Снять задачу", "End task", ar: "إنهاء المهمة", ja: "タスクの終了", pt: "Finalizar tarefa", zh: "结束任务", es: "Finalizar tarea", de: "Task beenden", fr: "Terminer la tâche", tr: "Görevi sonlandır", tw: "結束工作", uk: "Зняти завдання", it: "Termina attività"), '\u{E711}'), (Btn::Efficiency, t!("Режим эффективности", "Efficiency mode", ar: "وضع الكفاءة", ja: "効率モード", pt: "Modo de eficiência", zh: "能效模式", es: "Modo de eficiencia", de: "Effizienzmodus", fr: "Mode d’efficacité", tr: "Verimlilik modu", tw: "效率模式", uk: "Режим ефективності", it: "Modalità efficienza"), '\u{E945}'), (Btn::More, "", '\u{E712}')],
        Page::Users => vec![(Btn::EndTask, t!("Снять задачу", "End task", ar: "إنهاء المهمة", ja: "タスクの終了", pt: "Finalizar tarefa", zh: "结束任务", es: "Finalizar tarea", de: "Task beenden", fr: "Terminer la tâche", tr: "Görevi sonlandır", tw: "結束工作", uk: "Зняти завдання", it: "Termina attività"), '\u{E711}'), (Btn::More, "", '\u{E712}')],
        Page::Details => vec![(Btn::RunTask, t!("Запустить новую задачу", "Run new task", ar: "تشغيل مهمة جديدة", ja: "新しいタスクの実行", pt: "Executar nova tarefa", zh: "运行新任务", es: "Ejecutar nueva tarea", de: "Neuen Task ausführen", fr: "Exécuter une nouvelle tâche", tr: "Yeni görev çalıştır", tw: "執行新工作", uk: "Запустити нове завдання", it: "Esegui nuova attività"), '\u{E710}'), (Btn::EndTask, t!("Снять задачу", "End task", ar: "إنهاء المهمة", ja: "タスクの終了", pt: "Finalizar tarefa", zh: "结束任务", es: "Finalizar tarea", de: "Task beenden", fr: "Terminer la tâche", tr: "Görevi sonlandır", tw: "結束工作", uk: "Зняти завдання", it: "Termina attività"), '\u{E711}'), (Btn::More, "", '\u{E712}')],
        Page::Services => vec![(Btn::SvcStart, t!("Запустить", "Start", ar: "ابدأ", ja: "開始", pt: "Iniciar", zh: "启动", es: "Iniciar", de: "Starten", fr: "Démarrer", tr: "Başlat", tw: "啟動", uk: "Запустити", it: "Start"), '\u{E768}'), (Btn::SvcStop, t!("Остановить", "Stop", ar: "إيقاف", ja: "停止", pt: "Parar", zh: "停止", es: "Detener", de: "Beenden", fr: "Arrêter", tr: "Durdur", tw: "停止", uk: "Зупинити", it: "Arresta"), '\u{E71A}'), (Btn::More, "", '\u{E712}')],
        Page::Startup => vec![(Btn::StartEnable, t!("Включить", "Enable", ar: "تمكين", ja: "有効にする", pt: "Ativar", zh: "启用", es: "Habilitar", de: "Aktivieren", fr: "Activer", tr: "Etkinleştir", tw: "啟用", uk: "Увімкнути", it: "Abilita"), '\u{E73E}'), (Btn::StartDisable, t!("Отключить", "Disable", ar: "تعطيل", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Deshabilitar", de: "Deaktivieren", fr: "Désactiver", tr: "Devre dışı bırak", tw: "停用", uk: "Вимкнути", it: "Disabilita"), '\u{E711}'), (Btn::More, "", '\u{E712}')],
        Page::Rules => vec![(Btn::RuleDelete, t!("Удалить правило", "Delete rule", ar: "حذف القاعدة", ja: "ルールを削除", pt: "Excluir regra", zh: "删除规则", es: "Eliminar regla", de: "Regel löschen", fr: "Supprimer la règle", tr: "Kuralı sil", tw: "刪除規則", uk: "Видалити правило", it: "Elimina regola"), '\u{E74D}'), (Btn::More, "", '\u{E712}')],
        Page::History => vec![(Btn::More, "", '\u{E712}')],
        Page::Boost => vec![(Btn::BoostOn, t!("Включить", "Enable", ar: "تمكين", ja: "有効にする", pt: "Ativar", zh: "启用", es: "Habilitar", de: "Aktivieren", fr: "Activer", tr: "Etkinleştir", tw: "啟用", uk: "Увімкнути", it: "Abilita"), '\u{E73E}'), (Btn::BoostOff, t!("Выключить", "Disable", ar: "تعطيل", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Deshabilitar", de: "Deaktivieren", fr: "Désactiver", tr: "Devre dışı bırak", tw: "停用", uk: "Вимкнути", it: "Disabilita"), '\u{E711}')],
        _ => vec![],
    }
}


#[cfg(test)]
mod tests {
    #[test]
    fn a_copied_row_has_the_shown_columns_in_their_order() {
        let cells = ["notepad.exe", "4242", "", "0%"].map(String::from);
        assert_eq!(super::actions::joined(&cells, &[0, 3, 1]), "notepad.exe\t0%\t4242");
        assert_eq!(super::actions::joined(&cells, &[0, 2, 9, 1]), "notepad.exe\t\t\t4242");
    }

    #[test]
    fn a_menu_marks_only_what_all_processes_share() {
        let class = |p: u32| (p < 10).then_some(p / 5);
        assert_eq!(super::menus::shared(&[1, 2, 3], class), Some(0));
        assert_eq!(super::menus::shared(&[1, 7], class), None);
        assert_eq!(super::menus::shared(&[1, 12], class), None, "one that cannot be read");
        assert_eq!(super::menus::shared(&[], class), None);
    }

    #[test]
    fn the_tip_of_a_cut_cell_has_an_end() {
        assert_eq!(super::mouse::tip_text("conhost.exe --headless"), "conhost.exe --headless");
        assert_eq!(super::mouse::tip_text(&"é".repeat(600)), "é".repeat(600));
        assert_eq!(super::mouse::tip_text(&"é".repeat(601)), "é".repeat(600) + "…");
    }

    #[test]
    fn buttons_are_grey_where_there_is_nothing_to_do() {
        use super::{mouse::applies, *};
        let mut d = Data::new(store::Settings::default());
        let entry = |name: &str, enabled| crate::startup::Item { name: name.into(), command: String::new(), source: 0, enabled };
        let startup = vec![entry("on", true), entry("off", false)];
        d.startup = Some(startup.clone());
        let row = |key: String, pid| Row { key, pids: vec![pid], ..Default::default() };
        for (key, enabled) in [(startup[0].key(), true), (startup[1].key(), false)] {
            assert_eq!(applies(&d, &row(key.clone(), 0), Btn::StartEnable), !enabled);
            assert_eq!(applies(&d, &row(key, 0), Btn::StartDisable), enabled);
        }
        for (pid, running) in [(0, false), (1620, true)] {
            assert_eq!(applies(&d, &row("AppIDSvc".into(), pid), Btn::SvcStart), !running);
            assert_eq!(applies(&d, &row("AppIDSvc".into(), pid), Btn::SvcStop), running);
        }
    }

    #[test]
    fn update_speed_matches_the_windows_choices() {
        use super::App;
        for (speed, interval, floor) in [(0, 500, 400), (1, 1000, 900), (2, 4000, 3900)] {
            assert_eq!(App::speed_ms(speed), Some(interval));
            assert_eq!(App::refresh_floor_ms(speed, false), Some(floor)); // allow timer jitter
            assert_eq!(App::refresh_floor_ms(speed, true), Some(4900)); // tray unchanged
        }
        assert_eq!(App::speed_ms(3), None); // приостановлено: такта нет вовсе
        for hidden in [false, true] {
            assert_eq!(App::refresh_floor_ms(3, hidden), None);
        }
    }

    #[test]
    fn theme_changes_only_in_system_mode() {
        for dark in [true, false] {
            assert!(follows_changed_theme(2, dark, || !dark));
            assert!(!follows_changed_theme(2, dark, || dark));
            for manual in [0, 1] {
                assert!(!follows_changed_theme(manual, dark, || unreachable!()));
            }
        }
    }

    #[test]
    fn theme_refresh_detects_style_and_system_theme_changes() {
        use winrust_common::style::Style;
        // Style changes trigger refresh even in manual Light (0) / Dark (1) modes when `dark` did not change.
        for (from, to) in [(Style::Normal, Style::Win98), (Style::Win98, Style::Normal), (Style::Normal, Style::Terminal)] {
            for mode in [0, 1, 2] {
                for dark in [false, true] {
                    assert!(needs_theme_refresh(mode, dark, from, to, || unreachable!()));
                }
            }
        }
        // System theme mode (2) triggers refresh when system_dark flips and style is unchanged.
        for dark in [false, true] {
            assert!(needs_theme_refresh(2, dark, Style::Normal, Style::Normal, || !dark));
            assert!(!needs_theme_refresh(2, dark, Style::Normal, Style::Normal, || dark));
            for manual in [0, 1] {
                assert!(!needs_theme_refresh(manual, dark, Style::Normal, Style::Normal, || unreachable!()));
            }
        }
        // Win98 overrides light/dark (always dark = false), so unchanged Win98 must not spuriously refresh.
        for mode in [0, 1, 2] {
            assert!(!needs_theme_refresh(mode, false, Style::Win98, Style::Win98, || unreachable!()));
        }
    }

    use super::*;
    use super::lifecycle::{follows_changed_theme, needs_theme_refresh};
    use super::menus::priority_rule_name;
    use super::row_actions::tree_parents;

    #[test]
    fn priority_rule_selection_requires_one_noncritical_executable() {
        let proc = |pid, name: &str| Proc {
            pid, ppid: 0, name: name.into(), exe: None, cmd: String::new(), start_time: 0, cpu: 0.0, avg: 0.0,
            mem: 0, commit: 0, disk: 0.0, net: 0.0, gpu: 0.0,
            reasons: vec![], title: None, user: String::new(),
        };
        let procs = vec![proc(1, "App.EXE"), proc(2, "app.exe"), proc(3, "other.exe"), proc(4, "LSASS.EXE")];
        assert_eq!(priority_rule_name(&procs, &[1, 2]).as_deref(), Some("app.exe"));
        assert_eq!(priority_rule_name(&procs, &[1, 3]), None);
        assert_eq!(priority_rule_name(&procs, &[1, 99]), None);
        assert_eq!(priority_rule_name(&procs, &[4]), None);
        assert_eq!(priority_rule_name(&procs, &[]), None);
    }

    #[test]
    fn end_tree_skips_critical_and_reused_parent_pids() {
        // 2 настоящий ребёнок 1; 3 старше «родителя» (PID переиспользован); 4 критичный, 5 под ним
        let procs = [(2, 1, "a.exe"), (3, 1, "old.exe"), (4, 1, "CSRSS.EXE"), (5, 4, "b.exe")];
        let start = |p: u32| match p { 1 => 100, 3 => 50, _ => 200 + p as u64 };
        let mut got = descendants(&tree_parents(procs.into_iter(), start), &[1]);
        got.sort();
        assert_eq!(got, vec![1, 2]);
    }

    #[test]
    fn descendants_collects_all_once() {
        let parents = HashMap::from([(2, 1), (3, 2), (4, 1), (9, 8)]);
        let mut got = descendants(&parents, &[1]);
        got.sort();
        assert_eq!(got, vec![1, 2, 3, 4]);
        assert_eq!(descendants(&parents, &[9]), vec![9]);
    }

    #[test]
    fn filter_non_critical_drops_protected_names_case_insensitively() {
        let proc = |pid, name: &str| Proc {
            pid, ppid: 0, name: name.into(), exe: None, cmd: String::new(), start_time: 0, cpu: 0.0, avg: 0.0,
            mem: 0, commit: 0, disk: 0.0, net: 0.0, gpu: 0.0,
            reasons: vec![], title: None, user: String::new(),
        };
        let procs = vec![proc(1, "CSRSS.EXE"), proc(2, "lsass.exe"), proc(3, "notepad.exe")];
        let mut pids = vec![1, 2, 3, 99];
        row_actions::filter_non_critical(&procs, &mut pids);
        assert_eq!(pids, vec![3, 99]);
    }

    #[test]
    fn tree_pids_uses_proc_start_times_without_locking_sources() {
        let proc = |pid, ppid, name: &str, start_time| Proc {
            pid, ppid, name: name.into(), exe: None, cmd: String::new(), start_time, cpu: 0.0, avg: 0.0,
            mem: 0, commit: 0, disk: 0.0, net: 0.0, gpu: 0.0,
            reasons: vec![], title: None, user: String::new(),
        };
        let procs = vec![
            proc(1, 0, "root.exe", 100),
            proc(2, 1, "child.exe", 150),
            proc(3, 2, "grandchild.exe", 150),
            proc(4, 1, "reused.exe", 50),
            proc(5, 1, "LSASS.EXE", 200),
            proc(6, 5, "under_crit.exe", 250),
            proc(7, 99, "orphan.exe", 300),
        ];
        let mut got = row_actions::tree_pids(&procs, &[1]);
        got.sort();
        assert_eq!(got, vec![1, 2, 3]);
        assert_eq!(row_actions::tree_pids(&procs, &[99]), vec![99]);
    }
}
