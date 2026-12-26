//! Replaces installed exes with a downloaded one, all targets or none. A running exe cannot be overwritten but can be
//! renamed: the old one becomes `<name>.old` (deleted by the next run). The new file is staged as `<name>.new` first and
//! moved in with one rename, so a power cut never leaves a half-written exe. Also a test target (std only).
use std::{fs, io::Read, path::{Path, PathBuf}};

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}.{ext}", p.display()))
}

/// A free name for the old file: a previous `.old` may still belong to a running program.
fn aside(dst: &Path) -> PathBuf {
    olds(dst).iter().for_each(|(_, p)| drop(fs::remove_file(p)));
    let Some((last, _)) = olds(dst).pop() else { return with_ext(dst, "old") };
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    with_ext(dst, &format!("old{}", t.max(last.saturating_add(1)))) // the newest also when the clock was set back
}

// Integer parsing alone also accepts a leading plus and padding, which the updater never writes.
fn positive_decimal(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn is_staging_dir(name: &str) -> bool {
    name.strip_prefix("update-").is_some_and(|pid| positive_decimal(pid) && pid.parse::<u32>().is_ok())
}

/// The files `aside` has made for `dst`, the newest last.
fn olds(dst: &Path) -> Vec<(u64, PathBuf)> {
    let (Some(dir), Some(name)) = (dst.parent(), dst.file_name()) else { return vec![] };
    let prefix = format!("{}.old", name.to_string_lossy()).to_lowercase();
    let mut v: Vec<(u64, PathBuf)> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        let t = n.strip_prefix(&prefix)?;
        // aside writes only a bare .old or a positive decimal number without padding.
        if (!t.is_empty() && !positive_decimal(t)) || !e.file_type().ok()?.is_file() { return None; }
        Some((if t.is_empty() { 0 } else { t.parse().ok()? }, e.path()))
    }).collect();
    v.sort();
    v
}

/// Uninstall must remove backups before the live exe, or the next sweep could bring it back.
pub(crate) fn target_files(t: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = olds(t).into_iter().map(|(_, p)| p).collect();
    files.extend([with_ext(t, "new"), t.to_owned()].into_iter().filter(|p| p.is_file()));
    files
}

/// A swap cut between its two renames leaves no exe, only `.old*` and `.new`: puts the version it had just moved aside back.
pub(crate) fn recover(t: &Path) {
    if t.try_exists().is_ok_and(|e| !e) && let Some((_, old)) = olds(t).pop() {
        let _ = fs::rename(old, t);
    }
}

/// Only remove leftovers belonging to this target. Keep the backups if recovery failed.
pub(crate) fn sweep_target(t: &Path, restore: bool) {
    if restore { recover(t); }
    let backups = olds(t);
    if restore && !backups.is_empty() && !t.is_file() { return; }
    for (_, old) in backups {
        let _ = fs::remove_file(old);
    }
    let _ = fs::remove_file(with_ext(t, "new"));
}

pub(crate) fn swap_all(new: &Path, targets: &[PathBuf]) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for t in targets {
        let stage = with_ext(t, "new");
        if let Err(e) = fs::copy(new, &stage) {
            targets.iter().for_each(|t| drop(fs::remove_file(with_ext(t, "new"))));
            return Err(err(t, e));
        }
    }
    let mut done: Vec<(&PathBuf, PathBuf)> = vec![];
    for t in targets {
        let old = aside(t);
        let moved = fs::rename(t, &old).map_err(|e| err(t, e)).and_then(|_| {
            fs::rename(with_ext(t, "new"), t).map_err(|e| {
                let _ = fs::rename(&old, t);
                err(t, e)
            })
        });
        match moved {
            Ok(()) => done.push((t, old)),
            Err(e) => {
                for (d, o) in done.iter().rev() {
                    let _ = fs::rename(o, d);
                }
                targets.iter().for_each(|t| drop(fs::remove_file(with_ext(t, "new"))));
                return Err(e);
            }
        }
    }
    Ok(())
}

/// Removes a folder, trying again for up to `tries` x 100 ms: a program that was just ended holds its exe a little longer.
pub(crate) fn remove_dir(dir: &Path, tries: u32) -> Result<(), String> {
    for left in (0..tries).rev() {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                if left == 0 {
                    return Err(format!("{}: {e}", dir.display()));
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            _ => break,
        }
    }
    Ok(())
}

fn read_chunk(f: &mut fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        match f.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(got)
}

/// True when both paths are readable regular files with identical byte contents.
pub(crate) fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (fs::File::open(a), fs::File::open(b)) else {
        return false;
    };
    let (Ok(ma), Ok(mb)) = (fa.metadata(), fb.metadata()) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    let (mut ba, mut bb) = (vec![0u8; 65_536], vec![0u8; 65_536]);
    loop {
        let (Ok(na), Ok(nb)) = (read_chunk(&mut fa, &mut ba), read_chunk(&mut fb, &mut bb)) else {
            return false;
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

/// Picks which installer exe should feed `WinRust Updater.exe`: when a newer installed `WinRust.exe`
/// is kept on disk, keep using it so an older running installer never downgrades `WinRust Updater.exe`.
pub(crate) fn updater_source<'a>(newer_installed: bool, installed_self: &'a Path, running: &'a Path) -> &'a Path {
    if newer_installed && installed_self.is_file() { installed_self } else { running }
}

/// Whether `WinRust Updater.exe` needs to be copied or swapped from `source_exe`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BinarySync {
    Keep,
    Copy,
    Swap,
}

/// Work `sync_updater_presence` needs to perform for `WinRust Updater.exe` and its Start Menu shortcut.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UpdaterSyncPlan {
    pub(crate) binary: BinarySync,
    pub(crate) write_shortcut: bool,
}

/// Decides whether `WinRust Updater.exe` and its Start Menu shortcut need updating.
/// Skips both the full-binary copy/swap and the PowerShell shortcut write when already in sync.
pub(crate) fn plan_updater_sync(source_exe: &Path, upd_exe: &Path, lnk: &Path) -> UpdaterSyncPlan {
    let same_path = source_exe.canonicalize().ok().zip(upd_exe.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    let binary = if same_path || !source_exe.is_file() {
        BinarySync::Keep
    } else if !upd_exe.is_file() {
        BinarySync::Copy
    } else if same_bytes(source_exe, upd_exe) {
        BinarySync::Keep
    } else {
        BinarySync::Swap
    };
    let write_shortcut = binary != BinarySync::Keep || !lnk.is_file();
    UpdaterSyncPlan { binary, write_shortcut }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_removed_once_its_program_has_ended() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("busy");
        let hold = |p: &Path| fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(p).unwrap();
        let busy = hold(&d.join("a.exe"));
        assert!(remove_dir(&d, 2).is_err() && d.join("a.exe").exists());
        let ends = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(busy);
        });
        remove_dir(&d, 50).unwrap();
        ends.join().unwrap();
        assert!(!d.exists());
        remove_dir(&d, 1).unwrap(); // nothing there: nothing to do
    }

    struct Dir(PathBuf);
    impl std::ops::Deref for Dir {
        type Target = Path;
        fn deref(&self) -> &Path { &self.0 }
    }
    impl Drop for Dir {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }
    fn dir(n: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("winrust-swap-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    #[test]
    fn only_plain_process_ids_name_staging_directories() {
        assert!(is_staging_dir("update-123"));
        for name in ["update-", "update-0", "update-+123", "update-00123", "update-4294967296", "update-self-123"] {
            assert!(!is_staging_dir(name), "{name}");
        }
    }

    #[test]
    fn uninstall_includes_only_our_swap_files_before_the_live_exe() {
        let d = dir("uninstall");
        let t = d.join("app.exe");
        for n in ["app.exe.old01", "app.exe.old.notes", "other.exe.new"] { fs::write(d.join(n), n).unwrap(); }
        assert!(target_files(&t).is_empty());
        let files = ["app.exe.old", "app.exe.old123", "app.exe.new", "app.exe"].map(|n| d.join(n));
        for p in &files[..3] { fs::write(p, b"backup").unwrap(); }
        assert_eq!(target_files(&t), files[..3]);
        fs::write(&t, b"installed").unwrap();
        assert_eq!(target_files(&t), files);
    }

    #[test]
    fn sweep_only_removes_the_targets_own_swap_files() {
        let d = dir("sweep");
        let t = d.join("app.exe");
        let keep = ["app.exe", "app.exe.older", "app.exe.old.notes", "other.exe.old", "other.exe.new",
                    "my.exe.old.zip", "app.exe.old+1", "app.exe.old01"];
        let remove = ["app.exe.old", "APP.EXE.OLD123", "app.exe.new"];
        for name in keep.into_iter().chain(remove) { fs::write(d.join(name), name).unwrap(); }
        sweep_target(&t, true);
        for name in keep { assert_eq!(fs::read_to_string(d.join(name)).unwrap(), name); }
        for name in remove { assert!(!d.join(name).exists(), "{name}"); }
    }

    #[test]
    fn sweep_keeps_backups_until_recovery_succeeds_and_respects_retired_updaters() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("sweep-recover");
        let t = d.join("app.exe");
        let old = with_ext(&t, "old");
        let newest = with_ext(&t, "old42");
        fs::write(&old, "v1").unwrap();
        fs::write(&newest, "v2").unwrap();
        let busy = fs::OpenOptions::new().read(true).share_mode(1).open(&newest).unwrap();
        sweep_target(&t, true);
        assert!(!t.exists() && old.exists() && newest.exists());
        drop(busy);
        sweep_target(&t, true);
        assert_eq!(fs::read_to_string(&t).unwrap(), "v2");
        assert!(!old.exists() && !newest.exists());
        fs::rename(&t, &old).unwrap();
        sweep_target(&t, false);
        assert!(!t.exists() && !old.exists());
    }

    #[test]
    fn the_newest_version_comes_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("newest");
        let (t, n) = (d.join("a.exe"), d.join("n"));
        fs::write(&n, "v3").unwrap();
        fs::write(&t, "v2").unwrap();
        fs::write(d.join("a.exe.old"), "v1").unwrap();
        fs::write(d.join("a.exe.older"), "not ours").unwrap();
        let runs = fs::OpenOptions::new().read(true).share_mode(1).open(d.join("a.exe.old")).unwrap(); // v1 cannot be deleted
        swap_all(&n, std::slice::from_ref(&t)).unwrap();
        fs::remove_file(&t).unwrap();
        recover(&t);
        assert_eq!(fs::read_to_string(&t).unwrap(), "v2");
        drop(runs);
        swap_all(&n, std::slice::from_ref(&t)).unwrap();
        assert_eq!(olds(&t).len(), 1, "old ones are cleaned up");
        assert!(d.join("a.exe.older").exists());
    }

    #[test]
    fn all_targets_get_the_new_file_and_keep_the_old_one_aside() {
        let d = dir("ok");
        let (a, b, n) = (d.join("a.exe"), d.join("b.exe"), d.join("n"));
        fs::write(&a, "old").unwrap();
        fs::write(&b, "old").unwrap();
        fs::write(&n, "new").unwrap();
        swap_all(&n, &[a.clone(), b.clone()]).unwrap();
        assert_eq!((fs::read_to_string(&a).unwrap(), fs::read_to_string(&b).unwrap()), ("new".into(), "new".into()));
        assert_eq!(fs::read_to_string(d.join("a.exe.old")).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists());
    }

    #[test]
    fn a_failure_on_the_second_target_restores_the_first() {
        let d = dir("fail");
        let (a, b, n) = (d.join("a.exe"), d.join("b.exe"), d.join("n")); // b.exe does not exist: its rename fails
        fs::write(&a, "old").unwrap();
        fs::write(&n, "new").unwrap();
        assert!(swap_all(&n, &[a.clone(), b]).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists() && !d.join("b.exe.new").exists());
    }

    #[test]
    fn an_interrupted_swap_gets_its_exe_back() {
        let d = dir("cut");
        let t = d.join("a.exe");
        fs::write(with_ext(&t, "old"), "old").unwrap();
        recover(&t);
        assert_eq!(fs::read_to_string(&t).unwrap(), "old");
        fs::write(with_ext(&t, "old"), "stale").unwrap();
        recover(&t);
        assert_eq!(fs::read_to_string(&t).unwrap(), "old");
    }

    #[test]
    fn a_failed_copy_touches_nothing() {
        let d = dir("copy");
        let (a, n) = (d.join("a.exe"), d.join("n"));
        fs::write(&a, "old").unwrap();
        fs::write(&n, "new").unwrap();
        assert!(swap_all(&n, &[a.clone(), d.join("no-such-dir").join("b.exe")]).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists());
    }

    #[test]
    fn updater_source_keeps_newer_installed_copy_instead_of_downgrading() {
        let d = dir("source");
        let (installed, running) = (d.join("WinRust.exe"), d.join("old-installer.exe"));
        fs::write(&running, b"v0.8.7").unwrap();
        // Without an installed copy on disk, fall back to the running installer even if newer_installed is true.
        assert_eq!(updater_source(true, &installed, &running), running.as_path());
        fs::write(&installed, b"v0.8.9").unwrap();
        assert_eq!(updater_source(true, &installed, &running), installed.as_path());
        assert_eq!(updater_source(false, &installed, &running), running.as_path());
    }

    #[test]
    fn same_bytes_checks_equal_different_missing_and_multichunk_files() {
        let d = dir("same-bytes");
        let (a, b) = (d.join("a.exe"), d.join("b.exe"));
        assert!(!same_bytes(&a, &b));
        fs::write(&a, b"").unwrap();
        fs::write(&b, b"").unwrap();
        assert!(same_bytes(&a, &b));
        let mut big = vec![0x5Au8; 70_000];
        fs::write(&a, &big).unwrap();
        fs::write(&b, &big).unwrap();
        assert!(same_bytes(&a, &b));
        *big.last_mut().unwrap() = 0xA5;
        fs::write(&b, &big).unwrap();
        assert!(!same_bytes(&a, &b));
        fs::write(&b, b"short").unwrap();
        assert!(!same_bytes(&a, &b));
        let sub = d.join("dir");
        fs::create_dir(&sub).unwrap();
        assert!(!same_bytes(&a, &sub));
    }

    #[test]
    fn plan_updater_sync_skips_when_binary_and_shortcut_are_already_in_sync() {
        let d = dir("sync-noop");
        let (src, upd, lnk) = (d.join("WinRust.exe"), d.join("WinRust Updater.exe"), d.join("WinRust Updater.lnk"));
        let payload = vec![0x33u8; 70_000];
        fs::write(&src, &payload).unwrap();
        fs::write(&upd, &payload).unwrap();
        fs::write(&lnk, b"lnk").unwrap();
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Keep, write_shortcut: false });
        assert_eq!(plan_updater_sync(&upd, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Keep, write_shortcut: false });
    }

    #[test]
    fn plan_updater_sync_detects_missing_or_changed_binary_and_missing_shortcut() {
        let d = dir("sync-work");
        let (src, upd, lnk) = (d.join("WinRust.exe"), d.join("WinRust Updater.exe"), d.join("WinRust Updater.lnk"));
        // Missing source: nothing to copy, only create shortcut if missing.
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Keep, write_shortcut: true });
        fs::write(&src, b"v2").unwrap();
        // Missing updater exe -> Copy + write shortcut (whether .lnk exists or not).
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Copy, write_shortcut: true });
        fs::write(&lnk, b"lnk").unwrap();
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Copy, write_shortcut: true });
        // Outdated updater exe -> Swap + rewrite shortcut.
        fs::write(&upd, b"v1").unwrap();
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Swap, write_shortcut: true });
        // Identical updater exe, missing shortcut -> Keep binary, recreate shortcut only.
        fs::write(&upd, b"v2").unwrap();
        fs::remove_file(&lnk).unwrap();
        assert_eq!(plan_updater_sync(&src, &upd, &lnk), UpdaterSyncPlan { binary: BinarySync::Keep, write_shortcut: true });
    }
}
