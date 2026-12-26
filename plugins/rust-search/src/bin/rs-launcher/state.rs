use crate::*;

pub(crate) type Rgb = (u8, u8, u8);
// Colours of the WinRust style the topbar gear picks (normal, terminal, dock, tiling): the same palette as the bar.
pub(crate) fn cr(c: u32) -> Rgb {
    (c as u8, (c >> 8) as u8, (c >> 16) as u8)
}
pub(crate) fn mixc(a: u32, b: u32, t: f32) -> u32 {
    let ch = |sh: u32| (((a >> sh) & 255) as f32 + ((((b >> sh) & 255) as f32) - ((a >> sh) & 255) as f32) * t) as u32;
    ch(0) | ch(8) << 8 | ch(16) << 16
}
pub(crate) fn c_bg() -> Rgb {
    cr(pal().bg)
}
pub(crate) fn c_border() -> Rgb {
    cr(pal().line)
}
pub(crate) fn c_sel() -> Rgb {
    cr(pal().active)
}
pub(crate) fn c_accent() -> Rgb {
    cr(pal().accent)
}
pub(crate) fn c_text() -> Rgb {
    cr(pal().text)
}
pub(crate) fn c_dim() -> Rgb {
    cr(pal().dim)
}
pub(crate) fn c_faint() -> Rgb {
    cr(mixc(pal().dim, pal().bg, 0.4))
}
pub(crate) fn c_menu_bg() -> Rgb {
    cr(mixc(pal().bg, pal().line, 0.5))
}
pub(crate) fn c_menu_hot() -> Rgb {
    cr(pal().active)
}

// logical pixels; multiplied by the screen scale when used
pub(crate) const W: i32 = 680;
pub(crate) const INPUT_H: i32 = 64;
pub(crate) const ROW_H: i32 = 52;
pub(crate) const PAD: i32 = 8;
pub(crate) const FOOT_H: i32 = 34;
pub(crate) const MAX_ROWS: usize = 7;
pub(crate) const RADIUS: i32 = 14;

pub(crate) const T_DEBOUNCE: usize = 1;
pub(crate) const T_ANIM: usize = 2;
pub(crate) const T_CARET: usize = 3;
pub(crate) const T_SHORTCUTS: usize = 5;
pub(crate) const T_DEACTIVATE: usize = 6; // re-check after the card loses the activation: a transient loss must not close it (#1829)

pub(crate) const F_INPUT: usize = 0;
pub(crate) const F_NAME: usize = 1;
pub(crate) const F_PATH: usize = 2;
pub(crate) const F_ICON: usize = 3;
pub(crate) const F_HINT: usize = 4;

#[derive(Default)]
pub(crate) struct St {
    pub(crate) scale: f32,
    pub(crate) round_with_region: bool, // DWM could not round the corners (Windows 10): clip with a region instead
    pub(crate) fonts: [isize; 5],
    pub(crate) edit: editor::Edit,
    pub(crate) text: Vec<u16>,
    pub(crate) pending_input: Option<u16>,
    pub(crate) results: Vec<String>,
    pub(crate) recent: bool, // `results` is the search history (empty query), not an answer to a query
    pub(crate) top: usize, // first visible result
    pub(crate) sel: usize,
    pub(crate) stale: bool, // the text changed, `results` still belong to the old one
    pub(crate) enter: Option<(bool, Instant)>, // Enter (with Ctrl?) pressed while they were stale, waiting for the new ones
    pub(crate) sel_f: f32, // animated selection row, relative to `top`
    pub(crate) height: f32,
    pub(crate) th: f32, // target height
    pub(crate) alpha: f32,
    pub(crate) ta: f32, // target alpha
    pub(crate) slide: f32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) last: Option<Instant>,
    pub(crate) caret: bool,
    pub(crate) all: bool, // Ctrl+A: the whole field is selected
    pub(crate) mouse: (i32, i32),
    pub(crate) icons: HashMap<String, isize>,
    pub(crate) rename: Option<String>, // full path being renamed in the input box
    pub(crate) saved: Vec<u16>,        // the search text to restore when the rename ends
    pub(crate) busy: bool,             // a dialog is up: losing focus must not close the card
    pub(crate) menu: Option<MenuSt>,
    pub(crate) purge: Option<Purge>,
    pub(crate) run: bool,              // Run mode (Win+R through the topbar): rows are commands, Enter starts the selected one
    pub(crate) run_src: Vec<run::Src>, // where each row of `results` comes from, in Run mode
    pub(crate) programs: Vec<String>,  // what Run can start by name (PATH, App Paths): read when Run mode opens
    pub(crate) folder: run::Folder,    // the entries of the folder typed last into Run
    pub(crate) folder_asked: String,   // the folder being read, or read last
    pub(crate) mods: Vec<winrust_common::mods::Mod>, // the user's mods, re-read on every open
    pub(crate) pins: Vec<String>,      // results pinned to the top of search (right-click menu), re-read on every open
    pub(crate) mod_keys: Vec<String>,  // command of each registered mod hotkey (hotkey id = MOD_KEY0 + index)
    pub(crate) scripts: Vec<(std::path::PathBuf, std::time::SystemTime, Option<std::sync::Arc<script::Script>>)>, // loaded script mods (None: failed)
    pub(crate) ime: Option<(i32, i32, i32)>, // (caret x, composition y, candidate y) for the TSF fallback, see `place_ime`
}
/// A slower answer than this does not act on the Enter: the user may have given up on it.
const ENTER_WAIT: std::time::Duration = std::time::Duration::from_secs(3);
impl St {
    /// Enter on the selected row: Some = open it now, None = wait, the rows are not those of the typed text yet.
    pub(crate) fn press_enter(&mut self, ctrl: bool, now: Instant) -> Option<bool> {
        if self.ta == 0.0 {
            return None; // the card is fading out: a second or a held Enter must not open the row again
        }
        self.enter = self.stale.then_some((ctrl, now));
        (!self.stale).then_some(ctrl)
    }
    /// The Enter that waited for the rows which have just come.
    pub(crate) fn waiting_enter(&mut self, now: Instant) -> Option<bool> {
        self.enter.take().filter(|(_, at)| now.duration_since(*at) < ENTER_WAIT).map(|(ctrl, _)| ctrl)
    }
    pub(crate) fn set_stale(&mut self, stale: bool) {
        (self.stale, self.enter) = (stale, None);
    }
}
thread_local!(static ST: RefCell<St> = RefCell::new(St::default()));

// Keep borrows short: window messages re-enter the proc, so never call Win32 from inside `f`.
pub(crate) fn st<R>(f: impl FnOnce(&mut St) -> R) -> R {
    ST.with(|s| f(&mut s.borrow_mut()))
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(crate) fn rgb(c: Rgb) -> u32 {
    c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16
}
pub(crate) fn argb(c: Rgb) -> u32 {
    0xff00_0000 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

/// Asks every drive's service, in drive order; a drive whose service is down or busy is skipped.
pub(crate) fn ask(q: &str) -> Vec<String> {
    winrust_common::search::ask_all(q)
}

pub(crate) fn is_app(path: &str) -> bool {
    let l = path.to_lowercase();
    l.ends_with(".lnk") && l.contains("\\start menu\\programs\\")
}

/// (title, subtitle) for a result row.
pub(crate) fn labels(path: &str) -> (String, String) {
    use winrust_common::{apps, t};
    if let Some((a, b, ..)) = quick::split(path) {
        return (a.into(), b.into());
    }
    let application = || t!("Приложение", "Application", ar: "التطبيق", ja: "アプリケーション", pt: "Aplicativo", zh: "应用", es: "Aplicación", de: "Anwendung", tr: "Uygulama", tw: "應用程式", ko: "앱", uk: "Програма", it: "Applicazione").to_string();
    // an app found by its name in the Apps folder (a Store app has no file to show)
    if let Some(id) = apps::id_of(path) {
        return (apps::name_of(path).unwrap_or_else(|| id.to_string()), application());
    }
    let (dir, file) = path.rsplit_once('\\').unwrap_or(("", path));
    if is_app(path) {
        let stem = file.trim_end_matches(".lnk").trim_end_matches(".LNK");
        (winrust_common::tables::start_name(stem).to_owned(), application())
    } else {
        (file.to_string(), dir.to_string())
    }
}

/// (title, subtitle) for a Run mode row.
pub(crate) fn run_labels(line: &str, src: Option<run::Src>) -> (String, String) {
    use winrust_common::t;
    let desc = |i: usize| {
        winrust_common::tables::extra(run::KNOWN[i].2, t!(run::KNOWN[i].1, run::KNOWN[i].2, ja: run::KNOWN[i].3, pt: run::KNOWN[i].4, zh: run::KNOWN[i].5, es: run::KNOWN[i].6))
    };
    let known = run::describe(line).map(desc); // a typed or recent command we know gets its description too
    match src {
        Some(run::Src::Typed) => (line.to_string(), known.unwrap_or(t!("Выполнить", "Run", ar: "تشغيل", ja: "実行", pt: "Executar", zh: "运行", es: "Ejecutar", de: "Ausführen", fr: "Exécuter", tr: "Çalıştır", tw: "執行", ko: "실행", uk: "Виконати", it: "Esegui")).into()),
        Some(run::Src::Folder) => {
            let (dir, name) = line.trim_end_matches('\\').rsplit_once('\\').unwrap_or(("", line));
            (format!("{name}{}", if line.ends_with('\\') { "\\" } else { "" }), dir.to_string())
        }
        Some(run::Src::Known(i)) => (line.to_string(), desc(i).into()),
        Some(run::Src::Program) => (line.to_string(), t!("Программа", "Program", ar: "البرنامج", ja: "プログラム", pt: "Programa", zh: "程序", es: "Programa", de: "Programm", fr: "Programme", tw: "程式", ko: "프로그램", uk: "Програма", it: "Programma").into()),
        _ => (line.to_string(), known.map_or(t!("Недавнее", "Recent", ar: "الأخيرة", ja: "最近", pt: "Recentes", zh: "最近", es: "Recientes", de: "Zuletzt verwendet", fr: "Récents", tr: "Son kullanılanlar", tw: "最近", ko: "최근 항목", uk: "Нещодавнє", it: "Recenti").into(), |d| format!("{}  \u{00B7}  {d}", t!("Недавнее", "Recent", ar: "الأخيرة", ja: "最近", pt: "Recentes", zh: "最近", es: "Recientes", de: "Zuletzt verwendet", fr: "Récents", tr: "Son kullanılanlar", tw: "最近", ko: "최근 항목", uk: "Нещодавнє", it: "Recenti")))),
    }
}

pub(crate) fn target_height(s: &St) -> f32 {
    let p = |v: i32| v as f32 * s.scale;
    let rows = s.results.len().clamp(1, MAX_ROWS) as i32;
    let base = p(history_h(s)) + if s.text.is_empty() && s.results.is_empty() { p(INPUT_H) } else { p(INPUT_H + PAD + rows * ROW_H + if s.results.is_empty() { PAD } else { FOOT_H }) };
    if s.purge.is_some() {
        p(history_h(s)+INPUT_H + PAD + PANEL_H)
    } else if let Some(m) = &s.menu {
        base.max(p(history_h(s)+INPUT_H + PAD + MENU_PAD * 2 + m.len as i32 * MENU_ITEM_H + 6))
    } else {
        base
    }
}

pub(crate) unsafe fn start_anim(h: HWND) {
    if winrust_common::motion::enabled() {
        winrust_common::frames::next(h, T_ANIM);
    } else {
        step(h); // no easing: the new target applies right now, in this call
    }
}

/// Whether a card that lost the activation closes: it must still be open (a target alpha above zero) and the
/// foreground must still be somewhere else. The check runs after a short delay, because losing the activation is
/// often transient: the card's own `fg::force` dance and a window taking the foreground back right after the card
/// appeared both deactivate it for a few milliseconds, and the foreground returns on its own (#1829).
pub(crate) fn close_after_deactivate(visible: bool, target_alpha: f32, foreground_is_card: bool) -> bool {
    visible && target_alpha > 0.0 && !foreground_is_card
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn typed() -> St {
        let mut s = St { results: vec![r"C:\old.txt".into(), r"C:\old2.txt".into()], ta: 1.0, ..St::default() };
        s.set_stale(true);
        s
    }

    #[test]
    fn enter_waits_for_the_rows_of_the_typed_text() {
        let now = Instant::now();
        let after = |ms| now + Duration::from_millis(ms);
        for ctrl in [false, true] {
            let mut s = typed();
            assert_eq!(s.press_enter(ctrl, now), None, "the rows are of the old text");
            assert_eq!(s.waiting_enter(after(200)), Some(ctrl));
            s.set_stale(false);
            assert_eq!(s.waiting_enter(after(200)), None, "once");
            assert_eq!(s.press_enter(ctrl, after(300)), Some(ctrl), "the rows are there");
            s.ta = 0.0; // as `hide` leaves it
            assert_eq!(s.press_enter(ctrl, after(400)), None, "the card is closing");
        }
        let mut s = typed();
        s.press_enter(false, now);
        assert_eq!(s.waiting_enter(after(5000)), None, "a late answer only shows its rows");
        s.press_enter(false, now);
        s.set_stale(true);
        assert_eq!(s.waiting_enter(after(200)), None, "typed on after Enter");
    }

    #[test]
    fn enter_opens_a_row_picked_with_the_arrows() {
        let now = Instant::now();
        st(|s| *s = typed());
        move_sel(-1);
        assert_eq!(st(|s| s.press_enter(false, now)), None, "already on the first row: nothing picked");
        move_sel(1);
        assert_eq!(st(|s| s.waiting_enter(now)), None, "the arrow after Enter takes over");
        assert_eq!(st(|s| (s.sel, s.press_enter(false, now))), (1, Some(false)));
        st(|s| *s = St::default());
    }

    #[test]
    fn an_open_card_closes_when_the_foreground_went_elsewhere_for_good() {
        assert!(close_after_deactivate(true, 1.0, false));
    }

    #[test]
    fn a_card_that_regained_the_foreground_stays_open() {
        assert!(!close_after_deactivate(true, 1.0, true));
    }

    #[test]
    fn a_hidden_or_already_closing_card_is_left_alone() {
        assert!(!close_after_deactivate(false, 1.0, false));
        assert!(!close_after_deactivate(true, 0.0, false));
    }
}
