//! What the plugins leave in the folders of the user after the last of them is gone. A test target, `std` only.
use std::{fs, io, path::{Path, PathBuf}};

/// `AppData\Roaming`, `AppData\Local` and the temp folder of the signed-in user.
pub(crate) struct Folders {
    pub roaming: PathBuf,
    pub local: PathBuf,
    pub temp: PathBuf,
}

/// In `WinRust` and `rs-search`: made by the user, or the only way back from something. Never deleted:
/// text not saved in Notepad, copies of registry keys, mods, programs from the store.
const KEEP: [&str; 5] = ["notepad-session", "regedit-backups", "registry-backups", "mods", "store"];

/// Caches and logs: every program makes them again, nobody has set anything in them.
pub(crate) fn traces(d: &Folders) -> Vec<PathBuf> {
    let mut v = children(&d.local.join("WinRust"), |n| n.ends_with(".log"));
    v.extend(children(&d.local.join("rs-search"), |n| n.ends_with(".bin")));
    v.extend([d.local.join(r"rs-shell\wallpaper.bmp"), d.local.join(r"rs-shell\log.txt"), d.local.join(r"reshell\log.txt"), d.temp.join("WinRust-zip")]);
    v
}

/// Settings, reminders and histories: only when the user says so.
pub(crate) fn settings(d: &Folders) -> Vec<PathBuf> {
    let mine = |n: &str| n.starts_with("topbar-") && n.ends_with(".txt") || ["bar-clock.txt", "launcher-hotkey.txt", "winrust-desktop-primary.txt", "winrust-settings-native.txt"].contains(&n);
    let mut v = children(&d.roaming, mine);
    for dir in [d.roaming.join("WinRust"), d.local.join("WinRust")] {
        v.extend(children(&dir, |n| !KEEP.contains(&n)));
    }
    v.extend([d.roaming.join("rust-explorer"), d.local.join("rs-shell"), d.local.join("reshell")]);
    v
}

/// Deletes them, then our own folders if nothing is left in them. Returns what could not be deleted.
pub(crate) fn delete(d: &Folders, paths: &[PathBuf]) -> Vec<String> {
    let failed = paths.iter().filter_map(|p| remove(p).err().map(|e| format!("{}: {e}", p.display()))).collect();
    for dir in [d.roaming.join("WinRust"), d.local.join("WinRust"), d.local.join("rs-search"), d.local.join("rs-shell"), d.local.join("reshell")] {
        let _ = fs::remove_dir(dir); // fails when something is in it
    }
    failed
}

fn children(dir: &Path, want: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_str().is_some_and(|n| want(&n.to_lowercase()))).map(|e| e.path()).collect()
}

/// A link goes itself, not what it leads to.
pub(crate) fn remove(p: &Path) -> io::Result<()> {
    let r = match fs::symlink_metadata(p) {
        Ok(m) if m.file_type().is_symlink() => fs::remove_dir(p).or_else(|_| fs::remove_file(p)),
        Ok(m) if m.is_dir() => fs::remove_dir_all(p),
        Ok(_) => fs::remove_file(p),
        Err(e) => Err(e),
    };
    r.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACES: [&str; 7] = [
        r"local\WinRust\topbar-crash.log", r"local\rs-search\content.bin", r"local\rs-search\index-C.bin", r"local\rs-shell\wallpaper.bmp", r"local\rs-shell\log.txt",
        r"local\reshell\log.txt", r"temp\WinRust-zip\1-0.done",
    ];
    const SET: [&str; 7] = [
        r"roaming\topbar-island.txt", r"roaming\launcher-hotkey.txt", r"roaming\WinRust\shortcuts.txt", r"roaming\rust-explorer\window.txt", r"local\WinRust\search-history.tsv",
        r"local\WinRust\widgets.txt", r"local\reshell\saver_hz.txt",
    ];
    const OTHERS: [&str; 9] = [
        r"local\Other\x.log", r"local\WinRust\notepad-session\1.txt", r"local\WinRust\regedit-backups\a.reg", r"local\WinRust\store\app\a.exe", r"local\rs-search\registry-backups\a.reg",
        r"roaming\Other\topbar-island.txt", r"roaming\WinRust\mods\own.rhai", r"roaming\notes.txt", r"temp\x.log",
    ];

    /// What is left of all of these after `act`.
    fn after(name: &str, act: impl Fn(&Folders) -> Vec<String>) -> (Vec<String>, Vec<&'static str>, Vec<bool>) {
        let root = std::env::temp_dir().join(format!("winrust-sweep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let d = Folders { roaming: root.join("roaming"), local: root.join("local"), temp: root.join("temp") };
        let all: Vec<&str> = TRACES.into_iter().chain(SET).chain(OTHERS).collect();
        for f in &all {
            fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            fs::write(root.join(f), "x").unwrap();
        }
        let failed = act(&d);
        let left = all.into_iter().filter(|f| root.join(f).exists()).collect();
        let dirs = [r"temp\WinRust-zip", r"local\rs-shell", r"local\reshell", r"roaming\rust-explorer"].map(|p| root.join(p).exists()).to_vec();
        let _ = fs::remove_dir_all(&root);
        (failed, left, dirs)
    }

    #[test]
    fn traces_go_and_settings_stay() {
        let (failed, left, dirs) = after("traces", |d| delete(d, &traces(d)));
        assert_eq!((failed, left), (vec![], SET.into_iter().chain(OTHERS).collect()));
        assert_eq!(dirs, [false, false, true, true]);
    }

    #[test]
    fn what_the_user_made_and_what_others_made_stays() {
        let (failed, left, dirs) = after("settings", |d| [delete(d, &traces(d)), delete(d, &settings(d))].concat());
        assert_eq!((failed, left), (vec![], OTHERS.to_vec()));
        assert_eq!(dirs, [false; 4]);
    }

    #[test]
    fn nothing_there_is_no_failure() {
        let d = Folders { roaming: r"C:\no\such\a".into(), local: r"C:\no\such\b".into(), temp: r"C:\no\such\c".into() };
        assert_eq!((delete(&d, &traces(&d)), delete(&d, &settings(&d))), (vec![], vec![]));
    }
}
