//! One place for every configurable keyboard shortcut of the WinRust programs.
//!
//! The choices live in %APPDATA%\WinRust\shortcuts.txt (`id = Ctrl+Alt+T`, only the lines that differ from the defaults;
//! `none` disables a shortcut). Programs read them through `get` (re-reads the file at most once a second) or, inside a
//! low-level keyboard hook where no file access is allowed, through `cached`. A change broadcasts `msg()`: every program
//! calls `reload()` and re-registers what it registered.
//!
//! Intentionally outside `shortcuts.txt`:
//! - Standard Windows clipboard, selection, and dialog keys (`Ctrl+C`/`X`/`V`/`A`, `Ctrl+Insert`/`Shift+Insert`, `Esc`,
//!   `Enter`, `Tab`, arrows, `PgUp`/`PgDn`, `Home`/`End`, `Apps`, `Shift+F10`, `Shift+Delete`, `Ctrl+Enter`/`Ctrl+Shift+Enter`,
//!   date-group folding).
//! - OS shell and multi-key preset families (lone `Win` Start, `Alt+Tab` switcher, `Win+Space`/`Win+Shift+Space` layout,
//!   `Win+1..9` bar apps, `CapsLock`/volume OSD, `Alt+PrtSc`/`Win+PrtSc` companions when `BarScreenshot` is default `PrtSc`,
//!   Explorer `Ctrl+Shift+1..4`/`6` view-size and desktop-scale presets).
//! - Guarded secondary fallbacks (`Win+Q` for `SearchWinS`, `Win+;` for `BarEmoji`, Explorer `Ctrl+N`/`Ctrl+D`/`F3`/`F4`/`Alt+D`/
//!   `Alt+Up`, PhotoView `Space`/`PgDn`/`Backspace`/`PgUp`/`0`) that yield when overridden or disabled.
//! - Excluded tools: `wintools`, `rust-settings`, `rust-shortcuts`, `rust-search` user mod hotkeys/hotstrings,
//!   and non-interactive utilities (`ReShell`, `debloat`, `purge`, `rs-du`, `rs-wallpaper`, `oxid-settings`).
use crate::t;

mod catalog;
mod store;

#[cfg(test)]
pub(crate) use catalog::{pf, program_file};
pub use catalog::{
    ALL, Action, TOOLS, Table, Tool, conflict_for, defaults, format_table, parse_table,
    template_text,
};
pub use store::{
    allow_broadcast, cached, cached_table, current_mods, file, get, msg, open_file_in_notepad,
    open_tool, reload, reset_all, reset_tool, set, snapshot, tool_exe,
};

/// RegisterHotKey modifier bits.
pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;
pub const MOD_WIN: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shortcut {
    pub mods: u32,
    pub vk: u32,
}

/// A disabled shortcut.
pub const NONE: Shortcut = Shortcut { mods: 0, vk: 0 };

const fn sc(mods: u32, vk: u32) -> Shortcut {
    Shortcut { mods, vk }
}

/// (name, virtual key) of the keys that are not a letter, a digit or F1..F24.
const KEYS: [(&str, u32); 36] = [
    ("Space", 0x20), ("Enter", 0x0D), ("Tab", 0x09), ("Esc", 0x1B), ("Backspace", 0x08), ("Delete", 0x2E), ("Insert", 0x2D),
    ("Home", 0x24), ("End", 0x23), ("PgUp", 0x21), ("PgDn", 0x22), ("Up", 0x26), ("Down", 0x28), ("Left", 0x25), ("Right", 0x27),
    ("Apps", 0x5D), ("PrtSc", 0x2C), ("Num*", 0x6A), ("Num+", 0x6B), ("Num-", 0x6D), ("Num.", 0x6E), ("Num/", 0x6F),
    ("`", 0xC0), ("-", 0xBD), ("=", 0xBB), ("[", 0xDB), ("]", 0xDD), ("\\", 0xDC), (";", 0xBA), ("'", 0xDE), (",", 0xBC), (".", 0xBE),
    ("/", 0xBF), ("Menu", 0x5D), ("Escape", 0x1B), ("Del", 0x2E),
];

fn key_vk(k: &str) -> Option<u32> {
    let l = k.to_ascii_lowercase();
    let b = l.as_bytes();
    if b.len() == 1 && b[0].is_ascii_alphanumeric() {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = l.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    if let Some(n) = l.strip_prefix("num").and_then(|n| n.parse::<u32>().ok()).filter(|n| *n <= 9) {
        return Some(0x60 + n);
    }
    if let Some(hex) = l.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16).ok().filter(|&v| (1..=0xFE).contains(&v) && !is_modifier_vk(v));
    }
    match l.as_str() {
        "bksp" => return Some(0x08),
        "ins" => return Some(0x2D),
        "pageup" => return Some(0x21),
        "pagedown" => return Some(0x22),
        "printscreen" => return Some(0x2C),
        _ => {}
    }
    KEYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|&(_, v)| v)
}

fn vk_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        _ => KEYS.iter().find(|&&(_, v)| v == vk).map_or_else(|| format!("0x{vk:X}"), |&(n, _)| n.to_string()),
    }
}

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

impl Shortcut {
    pub const fn new(mods: u32, vk: u32) -> Self {
        Shortcut { mods: mods & 0xF, vk }
    }
    pub const fn is_none(self) -> bool {
        self.vk == 0
    }
    pub const fn pack(self) -> u32 {
        ((self.mods & 0xF) << 16) | (self.vk & 0xFFFF)
    }
    pub const fn unpack(v: u32) -> Self {
        Shortcut { mods: (v >> 16) & 0xF, vk: v & 0xFFFF }
    }
    pub fn matches(self, mods: u32, vk: u32) -> bool {
        !self.is_none() && self.mods == (mods & 0xF) && self.vk == vk
    }
    /// Whether a global hotkey may be this: a bare letter would be taken from every program.
    pub fn valid_global(self) -> bool {
        self.is_none() || self.mods != 0 || matches!(self.vk, 0x2C | 0x70..=0x87)
    }
    /// "Win+Shift+S" -> Some; "none" -> Some(NONE). A bare key is refused when `global`.
    pub fn parse(s: &str, global: bool) -> Option<Shortcut> {
        let s = s.trim();
        // "-" is off for a global action (the old launcher file); elsewhere it is the key itself, as `format` writes it
        if matches!(s.to_ascii_lowercase().as_str(), "none" | "off") || (global && s == "-") {
            return Some(NONE);
        }
        let (mut mods, mut vk) = (0, None);
        let mut rest = s;
        loop {
            // split at the next '+' that is not the key itself ("Num+", "Ctrl++")
            let cut = rest.char_indices().find(|&(i, c)| c == '+' && i > 0 && !rest[..i].eq_ignore_ascii_case("num"));
            let (part, tail) = match cut {
                Some((i, _)) if i + 1 < rest.len() => (rest[..i].trim(), Some(&rest[i + 1..])),
                _ => (rest.trim(), None),
            };
            match part.to_ascii_lowercase().as_str() {
                "win" => mods |= MOD_WIN,
                "ctrl" | "control" => mods |= MOD_CONTROL,
                "alt" => mods |= MOD_ALT,
                "shift" => mods |= MOD_SHIFT,
                _ if vk.is_none() => vk = Some(key_vk(part)?),
                _ => return None,
            }
            match tail {
                Some(t) => rest = t,
                None => break,
            }
        }
        let r = Shortcut::new(mods, vk?);
        (!global || r.valid_global()).then_some(r)
    }
    /// Key names in order: `["Win", "Shift", "S"]`.
    pub fn parts(self) -> Vec<String> {
        if self.is_none() {
            return vec![];
        }
        let mut v = vec![];
        for (m, n) in [(MOD_WIN, "Win"), (MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift")] {
            if self.mods & m != 0 {
                v.push(n.to_string());
            }
        }
        v.push(vk_name(self.vk));
        v
    }
    /// The file form: "Win+Shift+S", or "none".
    pub fn format(self) -> String {
        if self.is_none() { "none".into() } else { self.parts().join("+") }
    }
    pub fn display(self) -> String {
        if self.is_none() { t!("Отключено", "Disabled", ar: "معطّل", ja: "無効", pt: "Desativado", zh: "已禁用", es: "Desactivado", tw: "已停用", uk: "Вимкнено", fr: "Désactivé", de: "Deaktiviert", tr: "Devre dışı", it: "Disattivato").to_string() } else { self.format() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::store::{migrate_legacy_launcher_hotkey, needs_seed, write_atomic};
    const A: u32 = MOD_ALT;
    const C: u32 = MOD_CONTROL;
    const S: u32 = MOD_SHIFT;
    const W: u32 = MOD_WIN;

    #[test]
    fn parses_and_formats() {
        assert_eq!(Shortcut::parse("Win+Shift+S", true), Some(sc(W | S, 0x53)));
        assert_eq!(Shortcut::parse("ctrl+alt+t", true), Some(sc(C | A, 0x54)));
        assert_eq!(Shortcut::parse("Win+`", true), Some(sc(W, 0xC0)));
        assert_eq!(Shortcut::parse("Ctrl+Num+", false), Some(sc(C, 0x6B)));
        assert_eq!(Shortcut::parse("F5", false), Some(sc(0, 0x74)));
        assert_eq!(Shortcut::parse("PrtSc", true), Some(sc(0, 0x2C)));
        assert_eq!(Shortcut::parse("PrintScreen", true), Some(sc(0, 0x2C)));
        assert_eq!(sc(0, 0x2C).format(), "PrtSc");
        assert_eq!(Shortcut::parse("none", true), Some(NONE));
        assert_eq!(Shortcut::parse("Q", true), None, "a bare letter cannot be global");
        assert_eq!(Shortcut::parse("Q", false), Some(sc(0, 0x51)));
        assert_eq!(Shortcut::parse("-", true), Some(NONE));
        assert_eq!(Shortcut::parse(&sc(0, 0xBD).format(), false), Some(sc(0, 0xBD)), "a bare minus is a key");
        assert_eq!(Shortcut::parse("Ctrl+Shift", false), None);
        assert_eq!(Shortcut::parse("A+B", false), None);
        assert_eq!(sc(C, 0xE2).format(), "Ctrl+0xE2");
        assert_eq!(Shortcut::parse("Ctrl+0xE2", false), Some(sc(C, 0xE2)));
        assert_eq!(Shortcut::parse("0x10", false), None);
        for a in ALL {
            let d = a.default();
            assert_eq!(Shortcut::parse(&d.format(), a.global()), Some(d), "{}", a.id());
            assert_eq!(Shortcut::unpack(d.pack()), d);
        }
        assert_eq!(sc(W | S, 0x53).format(), "Win+Shift+S");
    }

    #[test]
    fn table_keeps_only_changes() {
        assert_eq!(format_table(&defaults()), "");
        let mut t = defaults();
        t[Action::BarTile as usize] = sc(C | S, 0x54);
        t[Action::DiskUp as usize] = NONE;
        let text = format_table(&t);
        assert_eq!(text, "topbar.tile = Ctrl+Shift+T\nwiztree.up = none\n");
        assert_eq!(parse_table(&text), t);
        assert_eq!(parse_table("# c\nbogus = x\ntopbar.tile = Q\nwiztree.up = F9\n")[Action::DiskUp as usize], sc(0, 0x78));
        assert_eq!(parse_table("topbar.tile = Q")[Action::BarTile as usize], Action::BarTile.default(), "bare letter refused for a global one");
    }

    #[test]
    fn ids_are_unique_and_conflicts_are_scoped() {
        let mut ids: Vec<_> = ALL.iter().map(|a| a.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        let t = defaults();
        // No two actions conflict by default
        for a in ALL {
            assert_eq!(conflict_for(a, a.default(), &t, false), None, "{}", a.id());
        }
        // F5 is refresh in three programs, which never run in one window
        assert_eq!(conflict_for(Action::DiskRefresh, sc(0, 0x74), &t, false), None);
        // Assigning BarTile's global Win+Alt+T to TaskmgrToggle is detected as a conflict
        assert_eq!(conflict_for(Action::TaskmgrToggle, sc(W | A, 0x54), &t, false), Some(Action::BarTile));
        assert_eq!(conflict_for(Action::ExplorerRename, sc(0, 0x74), &t, false), Some(Action::ExplorerRefresh));
    }

    #[test]
    fn write_atomic_handles_bare_and_nested_paths() {
        let base = std::env::temp_dir().join(format!("winrust-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let nested = base.join("sub").join("shortcuts.txt");
        write_atomic(&nested, "search.open = Ctrl+Space\n").unwrap();
        assert_eq!(std::fs::read_to_string(&nested).unwrap(), "search.open = Ctrl+Space\n");
        // Overwrite atomically
        write_atomic(&nested, "search.open = Alt+Space\n").unwrap();
        assert_eq!(std::fs::read_to_string(&nested).unwrap(), "search.open = Alt+Space\n");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn migrates_legacy_launcher_hotkey_once() {
        let base = std::env::temp_dir().join(format!("winrust-hotkey-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let shortcuts = base.join("WinRust").join("shortcuts.txt");
        let legacy = base.join("launcher-hotkey.txt");

        // 1. "off" (with BOM/whitespace/case) migrates to "none" and deletes the legacy file
        std::fs::write(&legacy, "\u{FEFF} OFF \r\n").unwrap();
        migrate_legacy_launcher_hotkey(&shortcuts, &legacy);
        assert!(!legacy.exists());
        let text = std::fs::read_to_string(&shortcuts).unwrap();
        assert_eq!(parse_table(&text)[Action::SearchOpen as usize], NONE);

        // 2. Resetting to defaults removes shortcuts.txt; a second reload keeps the default
        std::fs::remove_file(&shortcuts).unwrap();
        migrate_legacy_launcher_hotkey(&shortcuts, &legacy);
        assert!(!shortcuts.exists());
        assert_eq!(parse_table("")[Action::SearchOpen as usize], Action::SearchOpen.default());

        // 3. Custom combo migrates and preserves other existing shortcuts in shortcuts.txt
        std::fs::create_dir_all(shortcuts.parent().unwrap()).unwrap();
        std::fs::write(&shortcuts, "topbar.tile = Ctrl+Shift+T\n").unwrap();
        std::fs::write(&legacy, "Ctrl+Alt+Space\n").unwrap();
        migrate_legacy_launcher_hotkey(&shortcuts, &legacy);
        assert!(!legacy.exists());
        let t = parse_table(&std::fs::read_to_string(&shortcuts).unwrap());
        assert_eq!(t[Action::SearchOpen as usize], sc(C | A, 0x20));
        assert_eq!(t[Action::BarTile as usize], sc(C | S, 0x54));

        // 4. An explicit search.open in shortcuts.txt is not overwritten by launcher-hotkey.txt
        std::fs::write(&shortcuts, "search.open = Win+Q\n").unwrap();
        std::fs::write(&legacy, "off\n").unwrap();
        migrate_legacy_launcher_hotkey(&shortcuts, &legacy);
        assert!(!legacy.exists());
        let t = parse_table(&std::fs::read_to_string(&shortcuts).unwrap());
        assert_eq!(t[Action::SearchOpen as usize], sc(W, 0x51));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn migration_leaves_an_unreadable_shortcuts_file_alone() {
        let base = std::env::temp_dir().join(format!("winrust-hotkey-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let (shortcuts, legacy) = (base.join("shortcuts.txt"), base.join("launcher-hotkey.txt"));
        let other = b"\xff\xfe#\0"; // UTF-16, as Notepad can save it
        std::fs::write(&shortcuts, other).unwrap();
        std::fs::write(&legacy, "Ctrl+Alt+Space\n").unwrap();
        migrate_legacy_launcher_hotkey(&shortcuts, &legacy);
        let (left, legacy_left) = (std::fs::read(&shortcuts).unwrap(), legacy.exists());
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(left, other);
        assert!(legacy_left, "tried again later");
    }

    #[test]
    fn only_a_missing_or_blank_file_gets_the_template_not_an_unreadable_one() {
        let f = std::env::temp_dir().join(format!("winrust-shortcuts-seed-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&f);
        let missing = needs_seed(&f);
        std::fs::write(&f, " \r\n").unwrap();
        let blank = needs_seed(&f);
        std::fs::write(&f, b"\xff\xfe#\0").unwrap(); // UTF-16
        let unreadable = needs_seed(&f);
        let _ = std::fs::remove_file(&f);
        assert_eq!((missing, blank, unreadable), (true, true, false));
    }

    #[test]
    fn template_lists_all_actions_and_parses_to_defaults() {
        let txt = template_text(&defaults());
        for a in ALL {
            assert!(txt.contains(a.id()), "missing {}", a.id());
        }
        assert_eq!(parse_table(&txt), defaults());
        let edited = format!("{txt}\nsearch.open = Ctrl+Space\n");
        assert_eq!(parse_table(&edited)[Action::SearchOpen as usize], sc(C, 0x20));
    }

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn set_keeps_a_binding_written_since_the_cache() {
        // #2612: `set` used to build from the up-to-a-second-old cache, so a binding written to the file
        // by another editor in between was silently reverted by the next save.
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let f = std::env::temp_dir().join(format!("winrust-shortcuts-set-{}-{}.txt", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _ = std::fs::remove_file(&f);
        unsafe { std::env::set_var("WINRUST_SHORTCUTS", &f) };
        super::store::reload(); // cache the (empty) file
        std::fs::write(&f, "topbar.emoji = none\n").unwrap(); // another editor, no reload in between
        super::store::set(Action::SearchOpen, NONE).unwrap();
        let t = parse_table(&std::fs::read_to_string(&f).unwrap());
        assert_eq!(t[Action::BarEmoji as usize], NONE, "the other editor's change must survive");
        assert_eq!(t[Action::SearchOpen as usize], NONE);
        unsafe { std::env::remove_var("WINRUST_SHORTCUTS") };
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn concurrent_sets_from_two_threads_keep_both_bindings() {
        // #2612: two writers reading the same file and replacing it in turn used to lose the first one's
        // binding; the cross-process lock in `save` must keep both.
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let f = std::env::temp_dir().join(format!("winrust-shortcuts-concurrent-{}-{}.txt", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _ = std::fs::remove_file(&f);
        unsafe { std::env::set_var("WINRUST_SHORTCUTS", &f) };
        super::store::reload();
        let (a, b) = (Action::SearchOpen, Action::BarEmoji);
        let mut handles = Vec::new();
        for action in [a, b] {
            handles.push(std::thread::spawn(move || super::store::set(action, NONE)));
        }
        for h in handles {
            h.join().unwrap().unwrap();
        }
        let t = parse_table(&std::fs::read_to_string(&f).unwrap());
        assert_eq!(t[a as usize], NONE, "first writer's binding must survive");
        assert_eq!(t[b as usize], NONE, "second writer's binding must survive");
        unsafe { std::env::remove_var("WINRUST_SHORTCUTS") };
        let _ = std::fs::remove_file(&f);
    }
}
