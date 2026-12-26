//! ReFS volume indexing, live directory watching, and snapshot persistence.
use crate::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use windows_sys::Win32::System::Threading::INFINITE;

mod tracker;
mod walk;
mod watch;

pub(crate) use walk::scan_drive;
use tracker::RefsTracker;
use watch::{DirWatch, WatchEvent};

/// Distinct snapshot `jid` marker for ReFS walk indexes so NTFS and ReFS snapshots never cross-load.
pub(crate) const REFS_JID: u64 = u64::from_le_bytes(*b"REFSWALK");
pub(crate) const REFS_SAVE_STEP: i64 = 256;
const REFS_GATHER: Duration = Duration::from_millis(200);
const OVERFLOW_SETTLE: Duration = Duration::from_secs(2);

pub(crate) fn unsupported_fs_error(drive: char) -> String {
    winrust_common::tf!(
        "том {drive}: не поддерживается (требуется NTFS или ReFS)",
        "volume {drive}: is not supported (requires NTFS or ReFS)",
        zh: "不支持卷 {drive}:（需要 NTFS 或 ReFS）",
        ja: "ボリューム {drive}: はサポートされていません（NTFS または ReFS が必要です）",
        pt: "Volume {drive}: não suportado (requer NTFS ou ReFS)",
        cs: "Svazek {drive}: není podporován (vyžaduje NTFS nebo ReFS)",
        de: "Volume {drive}: wird nicht unterstützt (NTFS oder ReFS erforderlich)",
        fr: "Le volume {drive}: n’est pas pris en charge (NTFS ou ReFS requis)",
        tr: "{drive}: birimi desteklenmiyor (NTFS veya ReFS gerekli)",
        ko: "{drive}: 볼륨은 지원되지 않습니다(NTFS 또는 ReFS 필요)",
        tw: "不支援磁碟區 {drive}:（需要 NTFS 或 ReFS）",
        uk: "том {drive}: не підтримується (потрібен NTFS або ReFS)",
        es: "el volumen {drive}: no es compatible (se requiere NTFS o ReFS)",
        it: "volume {drive}: non è supportato (richiede NTFS o ReFS)"
    )
}

/// Loads a saved ReFS index snapshot if present and tagged with `REFS_JID`.
pub(crate) fn load_saved_from_bytes(bytes: &[u8]) -> Option<(Index, i64)> {
    let (idx, jid, usn) = Index::read_from(bytes)?;
    (jid == REFS_JID && usn >= 0).then_some((idx, usn))
}

pub(crate) fn load_saved(drive: char) -> Option<(Index, i64)> {
    load_saved_from_bytes(&fs::read(index_path(drive)?).ok()?)
}

pub(crate) fn save(drive: char, sh: &Mutex<Shared>) {
    save_drive(drive, sh, REFS_SAVE_STEP);
}

/// Initializes a ReFS drive for `--serve`: loads a saved snapshot immediately (and schedules an
/// immediate background sync), or walks the drive right away with `DirWatch` armed first.
pub(crate) fn start_service(drive: char) -> Result<(Arc<Mutex<Shared>>, bool, usize), String> {
    let (idx, usn, loaded, watch) = match load_saved(drive) {
        Some((idx, usn)) => (idx, usn, true, None),
        None => {
            // Arm the directory watcher BEFORE scanning so changes during the walk are buffered.
            let watch = DirWatch::open_drive(drive).map_err(|e| format!("cannot watch {drive}:\\ (error {e})"))?;
            let mut idx = scan_drive(drive)?;
            idx.current = true;
            (idx, 0, false, Some(watch))
        }
    };
    let count = idx.len();
    let sh = Arc::new(Mutex::new(Shared { idx, jid: REFS_JID, usn, saved: loaded.then_some(usn) }));
    let bg = sh.clone();
    thread::spawn(move || maintain(drive, bg, watch, loaded));
    let saver = sh.clone();
    thread::spawn(move || loop {
        save(drive, &saver);
        thread::sleep(SAVE_EVERY);
    });
    Ok((sh, loaded, count))
}

fn rescan_drive(drive: char, sh: &Mutex<Shared>) -> Result<(DirWatch, RefsTracker), String> {
    let watch = DirWatch::open_drive(drive).map_err(|e| format!("cannot watch {drive}:\\ (error {e})"))?;
    let mut idx = scan_drive(drive)?;
    idx.current = true;
    let tracker = RefsTracker::from_index(&idx);
    {
        let mut g = lock(sh);
        let usn = g.usn.saturating_add(REFS_SAVE_STEP);
        *g = Shared { idx, jid: REFS_JID, usn, saved: None };
    }
    save(drive, sh);
    Ok((watch, tracker))
}

fn follow_watch(sh: &Mutex<Shared>, watch: &mut DirWatch, tracker: &mut RefsTracker) -> bool {
    loop {
        match watch.recv(INFINITE) {
            WatchEvent::Changes(mut batch) => {
                // Drain any already-queued batches before acquiring the index lock without dropping overflow/error.
                let mut post = None;
                while batch.len() < 16_384 {
                    match watch.recv(0) {
                        WatchEvent::Changes(more) => batch.extend(more),
                        WatchEvent::Timeout => break,
                        other => {
                            post = Some(other);
                            break;
                        }
                    }
                }
                if !batch.is_empty() {
                    let mut g = lock(sh);
                    let applied = tracker.apply(&mut g.idx, &batch);
                    g.usn = g.usn.saturating_add(applied as i64);
                    g.idx.current = true;
                }
                match post {
                    Some(WatchEvent::Overflow) => return true,
                    Some(WatchEvent::Error(err)) => {
                        eprintln!("watch error on ReFS volume (error {err}); rebuilding the index");
                        return false;
                    }
                    _ => thread::sleep(REFS_GATHER),
                }
            }
            WatchEvent::Timeout => {}
            WatchEvent::Overflow => return true, // settle briefly, then rescan
            WatchEvent::Error(err) => {
                eprintln!("watch error on ReFS volume (error {err}); rebuilding the index");
                return false;
            }
        }
    }
}

fn maintain(drive: char, sh: Arc<Mutex<Shared>>, mut watch: Option<DirWatch>, mut rescan_now: bool) {
    let mut backoff = 15u64;
    let mut tracker = if !rescan_now { Some(RefsTracker::from_index(&lock(&sh).idx)) } else { None };
    loop {
        if rescan_now {
            loop {
                match rescan_drive(drive, &sh) {
                    Ok((w, tr)) => {
                        watch = Some(w);
                        tracker = Some(tr);
                        backoff = 15;
                        break;
                    }
                    Err(e) => {
                        eprintln!("ReFS scan failed on {drive}: {e}; retrying in {backoff}s");
                        thread::sleep(Duration::from_secs(backoff));
                        backoff = (backoff * 2).min(120);
                    }
                }
            }
        }
        let t0 = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let (Some(w), Some(tr)) = (watch.as_mut(), tracker.as_mut()) else { return false };
            follow_watch(&sh, w, tr)
        }));
        watch = None;
        tracker = None;
        lock(&sh).idx.current = false;
        match outcome {
            Ok(true) => {
                eprintln!("watch overflow on {drive}:; rescanning index");
                thread::sleep(OVERFLOW_SETTLE);
            }
            Ok(false) => {
                backoff = next_backoff(backoff, t0.elapsed());
                thread::sleep(Duration::from_secs(backoff));
            }
            Err(_) => {
                lock(&sh).saved = Some(i64::MAX);
                backoff = next_backoff(backoff, t0.elapsed());
                thread::sleep(Duration::from_secs(backoff));
            }
        }
        rescan_now = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[test]
    fn refs_snapshot_roundtrips_and_never_cross_loads_with_ntfs() {
        let dir = env::temp_dir().join(format!("rs-refs-snap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("repo/src")).unwrap();
        fs::write(dir.join("repo/src/lib.rs"), "pub fn hi() {}").unwrap();
        fs::write(dir.join("repo/Cargo.toml"), "[package]").unwrap();

        let mut root: Vec<u16> = "\\\\?\\".encode_utf16().collect();
        root.extend(dir.as_os_str().encode_wide());
        root.extend([b'\\' as u16, 0]);
        let idx = walk::walk_root(root, "test", 2).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let sh = Mutex::new(Shared { idx, jid: REFS_JID, usn: 10, saved: None });
        let mut saved_bytes = Vec::new();
        save_with_step(&sh, REFS_SAVE_STEP, |b| {
            saved_bytes = b.to_vec();
            Ok(())
        }).unwrap();
        assert!(!saved_bytes.is_empty());

        // Reloads cleanly as a ReFS snapshot without touching any NTFS USN journal.
        let (reloaded, usn) = load_saved_from_bytes(&saved_bytes).expect("valid ReFS snapshot");
        assert_eq!(usn, 10);
        let (hits, total) = query(&reloaded, 'E', &["lib.rs".into()], &[]);
        assert_eq!(total, 1);
        assert_eq!(hits, vec![r"E:\repo\src\lib.rs"]);

        // ReFS snapshots are rejected by NTFS journal matching even if the journal ID somehow matched.
        let (ntfs_idx, jid, _) = Index::read_from(&saved_bytes).unwrap();
        assert_eq!(jid, REFS_JID);
        assert_eq!(ntfs_idx.len(), reloaded.len());

        // An NTFS snapshot (different jid) is rejected by ReFS loader.
        let mut ntfs_bytes = Vec::new();
        reloaded.write_to(&mut ntfs_bytes, 0x01DB_1234_5678_9ABC, 500).unwrap();
        assert!(load_saved_from_bytes(&ntfs_bytes).is_none());

        // Step threshold avoids rewriting until REFS_SAVE_STEP changes accumulate.
        sh.lock().unwrap().usn += REFS_SAVE_STEP - 1;
        save_with_step(&sh, REFS_SAVE_STEP, |_| panic!("saved before REFS_SAVE_STEP")).unwrap();
        sh.lock().unwrap().usn += 1;
        let mut wrote = false;
        save_with_step(&sh, REFS_SAVE_STEP, |_| {
            wrote = true;
            Ok(())
        }).unwrap();
        assert!(wrote);
    }
}
