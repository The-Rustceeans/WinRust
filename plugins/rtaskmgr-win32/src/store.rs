//! Настройки, правила и история в %APPDATA%\rtaskmgr (обычные текстовые файлы).
use crate::model::order::{self, Order};
use std::{collections::HashMap, fs, io::{self, Write}, path::{Path, PathBuf}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RuleAct {
    Lower,  // понизить приоритет
    Notify, // только уведомить
    Priority(u32), // keep this CPU priority whenever the process is running
}

#[derive(Clone, PartialEq, Debug)]
pub struct Rule {
    pub proc: String, // имя процесса в нижнем регистре
    pub cpu: f32,     // порог, % от всех ядер
    pub secs: u32,    // сколько секунд подряд выше порога
    pub act: RuleAct,
    pub hits: u32,
    pub enabled: bool,
}

impl Rule {
    pub fn matches(&self, name: &str) -> bool {
        self.enabled && (self.proc == "*" || self.proc.to_lowercase() == name.to_lowercase())
    }
}

fn priority_action(text: &str) -> Option<RuleAct> {
    use winapi::um::winbase::{IDLE_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS};
    let class = text.strip_prefix("priority:")?.parse().ok()?;
    [IDLE_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS]
        .contains(&class).then_some(RuleAct::Priority(class))
}

/// One persistent priority per executable name; selecting another priority edits it.
pub fn set_priority_rule(rules: &mut Vec<Rule>, name: &str, class: u32) {
    let name = name.trim().to_lowercase();
    let Some(act) = priority_action(&format!("priority:{class}")) else { return };
    if name.is_empty() || name.contains(['|', '\n', '\r', '*']) {
        return;
    }
    if let Some(rule) = rules.iter_mut().find(|r| r.proc.to_lowercase() == name && matches!(r.act, RuleAct::Priority(_))) {
        rule.act = act;
        rule.enabled = true;
        rule.hits = 0;
    } else {
        rules.push(Rule { proc: name, cpu: 0.0, secs: 0, act, hits: 0, enabled: true });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub view: usize,
    pub sort: usize,
    pub desc: bool,
    pub pos: (i32, i32),
    pub size: (u32, u32),
    pub to_tray: bool,
    pub tray_asked: bool, // the first close asked "tray or quit?"; until then closing quits, like the stock one
    pub theme: u8, // 0 светлая, 1 тёмная, 2 как в системе
    pub etw: bool, // сеть по процессам (нужен администратор), по умолчанию включено
    pub gpu_temp_always: bool, // читать температуру GPU и вне страницы GPU (может будить видеокарту ноутбука)
    pub ask_end: bool, // ask before ending several processes at once
    /// Страница «Производительность», ЦП: 0 — общая загрузка, 1 — логические процессоры, 2 — узлы NUMA.
    pub cpu_graph: u8,
    pub kernel_times: bool, // показывать время ядра тёмным слоем под графиком
    pub summary: bool,      // сводка графиков: только графики, без списка слева и чисел
    /// Частота обновления: 0 — высокая (0,5 с), 1 — обычная (1 с), 2 — низкая (4 с), 3 — приостановлено.
    pub speed: u8,
    /// Ширины колонок, заданные перетаскиванием: номер страницы → ширины по колонкам (логические px).
    /// Нет записи или 0 — ширина по умолчанию из `columns()`.
    pub colw: HashMap<usize, Vec<f64>>,
    /// Columns moved or hidden by the user: page number → its columns in order (`model::order`).
    pub cols: HashMap<usize, Order>,
    /// GPU adapter names hidden from the Performance page (exact case-insensitive match).
    pub hide_gpu: Vec<String>,
    /// Hide known virtual/indirect display adapters automatically from the Performance page.
    pub hide_virtual_gpu: bool,
    pub rules: Vec<Rule>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { view: 0, sort: 2, desc: true, pos: (150, 60), size: (1000, 740), to_tray: false, tray_asked: false, theme: 2, etw: true, gpu_temp_always: false, ask_end: true, cpu_graph: 0, kernel_times: false, summary: false, speed: 1, colw: HashMap::new(), cols: HashMap::new(), hide_gpu: vec![], hide_virtual_gpu: false, rules: vec![] }
    }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("rtaskmgr")
}

pub fn render(s: &Settings) -> String {
    let mut t = format!(
        "view={}\npsort={}\ndesc={}\nx={}\ny={}\nw={}\nh={}\nto_tray={}\ntray_asked={}\ntheme={}\nnetproc={}\ngputemp={}\naskend={}\ncpugraph={}\nkerneltimes={}\nsummary={}\nspeed={}\nhide_virtual_gpu={}\n",
        s.view, s.sort, s.desc as u8, s.pos.0, s.pos.1, s.size.0, s.size.1, s.to_tray as u8, s.tray_asked as u8, s.theme, s.etw as u8, s.gpu_temp_always as u8, s.ask_end as u8, s.cpu_graph, s.kernel_times as u8, s.summary as u8, s.speed, s.hide_virtual_gpu as u8
    );
    for name in &s.hide_gpu {
        let clean = name.trim().replace(['\r', '\n'], "");
        if !clean.is_empty() {
            t += &format!("hide_gpu={clean}\n");
        }
    }
    for r in &s.rules {
        let act = match r.act {
            RuleAct::Lower => "lower".to_string(),
            RuleAct::Notify => "notify".to_string(),
            RuleAct::Priority(class) => format!("priority:{class}"),
        };
        // Preserve the old record for enabled legacy rules, so downgrading does
        // not discard them. Old versions ignore the extended records entirely.
        let state = if r.enabled && !matches!(r.act, RuleAct::Priority(_)) { String::new() } else { format!("|{}", r.enabled as u8) };
        t += &format!("rule={}|{}|{}|{}|{}{state}\n", r.proc, r.cpu, r.secs, act, r.hits);
    }
    let mut pages: Vec<usize> = s.colw.keys().copied().collect();
    pages.sort_unstable();
    for p in pages {
        let ws: Vec<String> = s.colw[&p].iter().map(|w| format!("{w:.0}")).collect();
        t += &format!("colw={p}:{}\n", ws.join(","));
    }
    let mut pages: Vec<_> = s.cols.iter().collect();
    pages.sort_unstable();
    for (p, o) in pages {
        t += &format!("cols={p}:{}\n", order::render(o));
    }
    t
}

pub fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "view" => s.view = v.parse().unwrap_or(s.view),
            "psort" => s.sort = v.parse().unwrap_or(s.sort), // «sort» из версии v1 имел другой смысл — не читаем
            "desc" => s.desc = v == "1",
            "x" => s.pos.0 = v.parse().unwrap_or(s.pos.0),
            "y" => s.pos.1 = v.parse().unwrap_or(s.pos.1),
            "w" => s.size.0 = v.parse().unwrap_or(s.size.0),
            "h" => s.size.1 = v.parse().unwrap_or(s.size.1),
            "to_tray" => s.to_tray = v == "1",
            "tray_asked" => s.tray_asked = v == "1",
            "theme" => s.theme = v.parse().unwrap_or(2).min(2),
            "netproc" => s.etw = v == "1",
            "gputemp" => s.gpu_temp_always = v == "1",
            "askend" => s.ask_end = v == "1",
            "cpugraph" => s.cpu_graph = v.parse().unwrap_or(0).min(2),
            "kerneltimes" => s.kernel_times = v == "1",
            "summary" => s.summary = v == "1",
            "speed" => s.speed = v.parse().unwrap_or(1).min(3),
            "hide_virtual_gpu" => s.hide_virtual_gpu = v == "1",
            "hide_gpu" => {
                for name in crate::gpu::filter::parse_hide_gpu_value(v) {
                    crate::gpu::filter::add_hidden_name(&mut s.hide_gpu, &name);
                }
            }
            "colw" => {
                // «страница:ширина,ширина,...»
                if let Some((p, ws)) = v.split_once(':') {
                    if let Ok(p) = p.parse::<usize>() {
                        let w: Vec<f64> = ws.split(',').map(|x| x.parse().ok().filter(|w| (0.0..=10_000.0).contains(w)).unwrap_or(0.0)).collect();
                        if w.iter().any(|w| *w > 0.0) {
                            s.colw.insert(p, w);
                        }
                    }
                }
            }
            "cols" => {
                if let Some((Ok(p), o)) = v.split_once(':').map(|(p, o)| (p.parse(), order::parse(o))) {
                    s.cols.insert(p, o);
                }
            }
            "rule" => {
                let p: Vec<&str> = v.split('|').collect();
                if let [name, cpu, secs, act, hits, ref rest @ ..] = p[..] {
                    if rest.len() <= 1 {
                        if let (Ok(cpu), Ok(secs)) = (cpu.parse::<f32>(), secs.parse()) {
                            if !cpu.is_finite() || cpu < 0.0 {
                                continue; // a rule that never holds, or always
                            }
                            let act = match act {
                                "lower" => RuleAct::Lower,
                                "notify" => RuleAct::Notify,
                                other => match priority_action(other) {
                                    Some(act) => act,
                                    None => continue,
                                },
                            };
                            if name.trim().is_empty() || rest.first().is_some_and(|v| !["0", "1"].contains(v)) {
                                continue;
                            }
                            s.rules.push(Rule {
                                proc: name.to_lowercase(),
                                cpu,
                                secs,
                                act,
                                hits: hits.parse().unwrap_or(0),
                                enabled: rest.first().is_none_or(|v| *v == "1"),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // защита от мусора в файле: окно не должно быть крошечным или улетать за экран. Монитор слева или сверху от
    // главного — это отрицательные координаты; есть ли он сейчас, проверяет single::usable_position
    s.size = (s.size.0.clamp(640, 4000), s.size.1.clamp(480, 3000));
    s.pos = (s.pos.0.clamp(-16000, 16000), s.pos.1.clamp(-16000, 16000));
    s
}

pub fn load() -> Settings {
    read_text(&dir().join("settings.ini")).map(|t| parse(&t)).unwrap_or_default()
}

pub fn save(s: &Settings) {
    let _ = replace(&dir().join("settings.ini"), &render(s));
}

/// The whole file or the old one: `fs::write` empties the file first, so a crash or a full disk in the middle of it would
/// lose every setting and rule. The new text goes to a file of its own, which then takes the place of the old one.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    winrust_common::style::write_atomic_bytes(path, text.as_bytes())
}

/// One damaged byte (a line cut in the middle of a letter) must cost that line, not the whole file.
fn read_text(path: &Path) -> io::Result<String> {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned())
}

// ---------- история: одна строка в минуту, поля через ';' ----------
fn hist_path() -> PathBuf {
    dir().join("history.csv")
}

pub fn append_history(line: &str) {
    let _ = fs::create_dir_all(dir());
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(hist_path()) {
        let _ = writeln!(f, "{line}");
    }
}

/// Оставляет в файле последние `max` строк (≈ 7 суток при max = 10080).
pub fn trim_history(max: usize) {
    trim(&hist_path(), max);
}

fn trim(path: &Path, max: usize) {
    let Ok(t) = read_text(path) else { return };
    let lines: Vec<&str> = t.lines().collect();
    if lines.len() > max {
        let _ = replace(path, &(lines[lines.len() - max..].join("\n") + "\n"));
    }
}

/// Последние `limit` записей, новые сверху.
pub fn read_history(limit: usize) -> Vec<Vec<String>> {
    let t = read_text(&hist_path()).unwrap_or_default();
    t.lines().rev().take(limit).map(|l| l.split(';').map(str::to_string).collect()).filter(|r: &Vec<String>| r.len() >= 6).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_replaces_the_file_and_never_empties_it() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("rtaskmgr-store-{}", std::process::id()));
        let f = dir.join("settings.ini");
        replace(&f, "view=1\n").unwrap(); // makes the folder too
        let mut before = fs::File::open(&f).unwrap();
        replace(&f, "view=2\n").unwrap();
        // whoever has the old file still sees all of it: it was never cut to zero bytes on the way
        let mut old = String::new();
        before.read_to_string(&mut old).unwrap();
        assert_eq!(old, "view=1\n");
        assert_eq!(parse(&read_text(&f).unwrap()).view, 2);
        drop(before);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "no temporary file stays");

        // a line cut inside a letter: the others are still read and still trimmed
        let h = dir.join("history.csv");
        fs::write(&h, b"a;1\nb;\xD0\nc;3\nd;4\n").unwrap();
        trim(&h, 2);
        assert_eq!(read_text(&h).unwrap(), "c;3\nd;4\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn legacy_rules_load_enabled_and_match_names_case_insensitively() {
        let s = parse("rule=Chrome.EXE|25|60|lower|3\nrule=*|50|10|notify|1");
        assert_eq!(s.rules.len(), 2);
        assert!(s.rules[0].enabled && s.rules[0].matches("CHROME.exe"));
        assert_eq!(s.rules[0].act, RuleAct::Lower);
        assert_eq!(s.rules[0].hits, 3);
        assert!(s.rules[1].matches("any.exe"));
        assert!(render(&s).contains("rule=chrome.exe|25|60|lower|3\n"));
    }

    #[test]
    fn every_supported_priority_survives_persistence() {
        let mut s = Settings::default();
        for (name, class) in crate::sys::PRIORITIES.iter() {
            set_priority_rule(&mut s.rules, &format!("{name}.exe"), *class);
        }
        assert_eq!(s.rules.len(), 5);
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn priority_rule_edits_roundtrip_without_changing_legacy_rules() {
        use winapi::um::winbase::{BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS};
        let mut s = parse("rule=chrome.exe|25|60|lower|3");
        let original = s.rules[0].clone();
        set_priority_rule(&mut s.rules, "Chrome.EXE", HIGH_PRIORITY_CLASS);
        set_priority_rule(&mut s.rules, "chrome.exe", BELOW_NORMAL_PRIORITY_CLASS);
        assert_eq!(s.rules.len(), 2);
        assert_eq!(s.rules[0], original);
        assert_eq!(s.rules[1].act, RuleAct::Priority(BELOW_NORMAL_PRIORITY_CLASS));
        s.rules[1].enabled = false;
        assert!(!s.rules[1].matches("chrome.exe"));
        assert_eq!(parse(&render(&s)), s);
        set_priority_rule(&mut s.rules, "CHROME.EXE", HIGH_PRIORITY_CLASS);
        assert!(s.rules[1].enabled);
    }

    #[test]
    fn invalid_priority_rules_are_ignored_instead_of_becoming_notifications() {
        let s = parse("rule=app.exe|0|0|priority:256|0|1\nrule=app.exe|0|0|priority:garbage|0\nrule=app.exe|0|0|unknown|0\nrule=app.exe|0|0|priority:32|0|invalid");
        assert!(s.rules.is_empty());
        let mut rules = vec![];
        set_priority_rule(&mut rules, "app.exe", 256); // realtime is deliberately unsupported
        set_priority_rule(&mut rules, "*", 32);
        set_priority_rule(&mut rules, "bad|name.exe", 32);
        assert!(rules.is_empty());
    }

    #[test]
    fn settings_roundtrip() {
        let mut s = Settings::default();
        s.view = 3;
        s.sort = 5;
        s.theme = 1;
        s.etw = false;
        s.gpu_temp_always = true;
        s.ask_end = false;
        s.desc = false;
        s.to_tray = true;
        s.tray_asked = true;
        s.rules.push(Rule { proc: "chrome.exe".into(), cpu: 50.0, secs: 60, act: RuleAct::Lower, hits: 2, enabled: true });
        s.colw.insert(0, vec![300.0, 120.0, 0.0]);
        s.colw.insert(3, vec![90.0]);
        s.cols.insert(0, vec![(0, true), (4, true), (2, false)]);
        s.hide_virtual_gpu = true;
        s.hide_gpu = vec!["GameViewer Virtual Display Adapter".into(), "Microsoft Remote Display Adapter".into()];
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn hide_gpu_parses_repeated_and_delimited_entries_and_preserves_other_settings() {
        let ini = "view=2\ntheme=1\nhide_virtual_gpu=1\nhide_gpu=GameViewer Virtual Display Adapter\nhide_gpu=gameviewer virtual display adapter|Microsoft Remote Display Adapter; Parsec Virtual Display Adapter\n";
        let s = parse(ini);
        assert_eq!(s.view, 2);
        assert_eq!(s.theme, 1);
        assert!(s.hide_virtual_gpu);
        assert_eq!(
            s.hide_gpu,
            [
                "GameViewer Virtual Display Adapter",
                "Microsoft Remote Display Adapter",
                "Parsec Virtual Display Adapter",
            ]
        );
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn a_position_left_of_and_above_the_main_monitor_survives() {
        let s = Settings { pos: (-1700, -900), ..Default::default() };
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn garbage_is_clamped_and_ignored() {
        let s = parse("w=1\nh=99999\nx=-99999\nrule=bad\nnonsense\nview=abc");
        assert!(s.ask_end, "a settings file from before this option");
        assert_eq!(s.size, (640, 3000));
        assert_eq!(s.pos.0, -16000);
        assert!(s.rules.is_empty());
        assert_eq!(s.view, 0);
        let s = parse("rule=a|NaN|5|lower|0\nrule=b|-1|5|lower|0\nrule=c|inf|5|lower|0\nrule=d|0|5|lower|0\ncolw=1:80,NaN,inf,-5,90");
        assert_eq!(s.rules.iter().map(|r| r.proc.as_str()).collect::<Vec<_>>(), ["d"]);
        assert_eq!(s.colw[&1], [80.0, 0.0, 0.0, 0.0, 90.0]);
    }
}
