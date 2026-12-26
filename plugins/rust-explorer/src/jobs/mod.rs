//! Background file jobs, faster than the shell's: copying (several files at once on SSDs, unbuffered I/O for big files),
//! ZIP packing (files compressed on all cores, by our own deflate) and unpacking ZIP / 7z / TAR / RAR. Progress shows in the status line (`status_text`),
//! the end comes to the window as WM_JOB.
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};
use winrust_common::{t, tf};
use super::in_use::{self, Choice, Conflicts};
#[cfg(test)]
use std::{fs, path::PathBuf};
#[cfg(test)]
mod exact_tests;

pub struct Progress {
    pub what: String, // "Copying", "Packing x.zip"...
    pub current: Mutex<String>, // the file being worked on now
    pub files: AtomicU64,
    pub total_files: AtomicU64,
    pub bytes: AtomicU64,
    pub total_bytes: AtomicU64,
    cancel: AtomicBool, // the dialog's Cancel button / Esc: every job stops at its next step
    pause: AtomicBool, // the dialog's Pause button: workers wait at the next step
    conflicts: Conflicts,
    started: Instant,
    paused_at_ms: AtomicU64, // when the pause began (milliseconds since `started`; 0 = running)
    paused_total_ms: AtomicU64, // all completed pauses, so speed and ETA ignore paused time
}

impl Progress {
    fn new(what: String) -> Arc<Progress> {
        Arc::new(Progress {
            what, current: Mutex::new(String::new()),
            files: 0.into(), total_files: 0.into(),
            bytes: 0.into(), total_bytes: 0.into(),
            cancel: false.into(), pause: false.into(), conflicts: Conflicts::default(),
            started: Instant::now(), paused_at_ms: 0.into(), paused_total_ms: 0.into(),
        })
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }

    fn is_paused(&self) -> bool {
        self.pause.load(Relaxed)
    }

    /// Blocks while the job is paused; false when it was cancelled. Workers call this at every step, and file
    /// callbacks call it to hold a copy in place.
    pub(super) fn wait(&self) -> bool {
        loop {
            if self.cancelled() { return false; }
            if !self.pause.load(Relaxed) && !self.conflicts.waiting.load(Relaxed) { return true; }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }

    fn set_current(&self, p: &Path) {
        if let Ok(mut s) = self.current.lock() {
            *s = p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
        }
    }

    // false means the item was skipped or the job was cancelled. Other I/O errors
    // (especially access denied) stay on their original error path.
    fn run_item(&self, path: &Path, mut run: impl FnMut() -> std::io::Result<()>) -> std::io::Result<bool> {
        loop {
            match run() {
                Ok(()) => return Ok(true),
                Err(e) if e.raw_os_error().is_some_and(in_use::locked) => {
                    if !self.conflicts.retry(path, &self.cancel) || !self.wait() { return Ok(false); }
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Time the job was actually running (pauses excluded), in seconds.
    fn active_secs(&self) -> f64 {
        let elapsed = self.started.elapsed().as_millis() as u64;
        let running_pause = if self.pause.load(Relaxed) { elapsed.saturating_sub(self.paused_at_ms.load(Relaxed)) } else { 0 };
        let active = elapsed.saturating_sub(self.paused_total_ms.load(Relaxed)).saturating_sub(running_pause);
        active as f64 / 1000.0
    }
}

static JOB: Mutex<Option<Arc<Progress>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static LAST_CANCELLED: AtomicBool = AtomicBool::new(false); // the last finished job was cancelled: the dialog says so
static LAST_FAILED: AtomicBool = AtomicBool::new(false); // the last finished job failed: the dialog says so
static FINISHED: Mutex<Option<Snapshot>> = Mutex::new(None); // the last job's final counts, kept after JOB is cleared

/// The file number shown while a job runs: the file being worked on is the next one after those already finished, so
/// a single file being copied reads "1 of 1" rather than "0 of 1". Never above the total.
fn shown_files(done: u64, total: u64) -> u64 {
    if total == 0 { done } else { (done + 1).min(total) }
}

/// The status line text while a job runs.
pub fn status_text() -> Option<String> {
    let p = JOB.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let (b, tb, f, tf) = (p.bytes.load(Relaxed), p.total_bytes.load(Relaxed), p.files.load(Relaxed), p.total_files.load(Relaxed));
    let secs = p.active_secs().max(0.1);
    let mut s = p.what.clone();
    if tf > 0 {
        let count = tf!("файлов: {} из {}", "{} of {} files", ar: "{} من {} من الملفات", ja: "{1} 個中 {0}", pt: "{} de {} arquivos", zh: "第 {} 个文件，共 {} 个", es: "{} de {} archivos", de: "{} von {} Dateien", fr: "{} sur {} fichiers", tr: "{} / {} dosya", tw: "第 {} 個檔案，共 {} 個", uk: "{} з {} файлів", pl: "Pliki: {} z {}", shown_files(f, tf), tf);
        s += &format!("  \u{00B7}  {count}");
    }
    if tb > 0 {
        s += &format!("  \u{00B7}  {}", tf!("{} из {} ({}%)  \u{00B7}  {}/с", "{} of {} ({}%)  \u{00B7}  {}/s", ar: "{} من {} ({}%)  ·  {}/s", ja: "{}/{} ({}%)  \u{00B7}  {}/秒", pt: "{} de {} ({}%)  \u{00B7}  {}/s", zh: "{} / {}（{}%）  \u{00B7}  {}/秒", es: "{} de {} ({}%)  \u{00B7}  {}/s", de: "{} von {} ({}%)  ·  {}/s", fr: "{} sur {} ({} %)  ·  {}/s", tr: "{} / {} (%{})  ·  {}/sn", tw: "{} / {}（{}%）  \u{00B7}  {}/秒", uk: "{} із {} ({}%)  \u{00B7}  {}/с", pl: "{} z {} ({}%)  \u{00B7}  {}/s", super::size_text(b), super::size_text(tb), b * 100 / tb.max(1), super::size_text((b as f64 / secs) as u64)));
    }
    if p.is_paused() {
        s += &format!("  \u{00B7}  {}", t!("пауза", "Paused", ar: "متوقف مؤقتًا", ja: "一時停止中", pt: "Pausado", zh: "已暂停", es: "En pausa", de: "Angehalten", fr: "En pause", tr: "Duraklatıldı", tw: "已暫停", uk: "пауза", pl: "Wstrzymane"));
    }
    Some(s + "\u{2026}")
}

pub fn busy() -> bool {
    RUNNING.load(Relaxed)
}

/// Puts a job thread into background mode: its disk I/O gets the lowest priority and its CPU priority is lowered, so a
/// long copy or delete yields to the window, the taskbar and other programs instead of starving them.
fn background_io() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

/// Takes a job thread out of background mode again. For a job that is one call into the shell: on a busy PC a background
/// thread gets next to no CPU, and the dialog of a one-file delete stayed open long after the file was gone.
fn foreground_io() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END};
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
}

/// What the progress dialog shows: operation, current file, counts, speed and remaining time.
#[derive(Clone)]
pub struct Snapshot {
    pub notice: Option<in_use::Notice>,
    pub what: String,
    pub current: String,
    pub files: u64,
    pub total_files: u64,
    pub bytes: u64,
    pub total_bytes: u64,
    pub pct: u32,
    pub paused: bool,
    pub speed: u64, // bytes per second
    pub eta: Option<u64>, // seconds
}

/// `live`: while the job runs the file being worked on is shown as the next number (`shown_files`); a final
/// snapshot uses the raw count of finished items, so a cancelled job reports what it really removed.
fn snapshot_of(p: &Progress, live: bool) -> Snapshot {
    let (b, tb) = (p.bytes.load(Relaxed), p.total_bytes.load(Relaxed));
    let (f, tf) = (p.files.load(Relaxed), p.total_files.load(Relaxed));
    let pct = if tb > 0 { (b * 100 / tb) as u32 } else if tf > 0 { (f * 100 / tf) as u32 } else { 0 };
    let active = p.active_secs();
    let (mut speed, mut eta) = (0u64, None);
    if active >= 0.15 {
        if tb > 0 {
            speed = (b as f64 / active) as u64;
            if speed > 0 { eta = Some(((tb.saturating_sub(b) as f64 / speed as f64).ceil() as u64).min(359_999)); }
        } else if tf > 0 && f > 0 {
            let rate = f as f64 / active;
            if rate > 0.0 { eta = Some(((tf.saturating_sub(f) as f64 / rate).ceil() as u64).min(359_999)); }
        }
    }
    Snapshot {
        notice: if p.cancelled() { None } else { p.conflicts.notice() },
        what: p.what.clone(),
        current: p.current.lock().ok().map(|s| s.clone()).unwrap_or_default(),
        files: if live { shown_files(f, tf) } else { f }, total_files: tf, bytes: b, total_bytes: tb,
        pct: pct.min(100), paused: p.is_paused(), speed, eta,
    }
}

/// A snapshot of the running job for the progress dialog; None while nothing runs.
pub fn progress() -> Option<Snapshot> {
    let j = JOB.lock().unwrap_or_else(|e| e.into_inner());
    j.as_ref().map(|p| snapshot_of(p, true))
}

/// The final snapshot of the job that just ended (taken before JOB was cleared), so a very short job still shows
/// its real counts and completion instead of the last polled state.
pub fn finished() -> Option<Snapshot> {
    FINISHED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Asks the running job to stop (copy/move, delete, pack, unpack). Half-made files or archives are cleaned up.
pub fn cancel() {
    if let Some(p) = JOB.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        p.cancel.store(true, Relaxed);
    }
}

pub(super) fn answer(id: u64, choice: Choice) {
    if let Some(p) = JOB.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        p.conflicts.answer(id, choice);
    }
}

/// Whether the last finished job stopped because it was cancelled.
pub fn last_cancelled() -> bool {
    LAST_CANCELLED.load(Relaxed)
}

pub fn last_failed() -> bool {
    LAST_FAILED.load(Relaxed)
}

/// Whether the running job is paused.
pub fn paused() -> bool {
    JOB.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| p.is_paused())
}

/// Pauses or resumes the running job.
pub fn set_paused(on: bool) {
    let j = JOB.lock().unwrap_or_else(|e| e.into_inner());
    let Some(p) = j.as_ref() else { return };
    let was = p.pause.swap(on, Relaxed);
    let elapsed = p.started.elapsed().as_millis() as u64;
    if on && !was {
        p.paused_at_ms.store(elapsed, Relaxed);
    } else if !on && was {
        let at = p.paused_at_ms.load(Relaxed);
        p.paused_total_ms.fetch_add(elapsed.saturating_sub(at), Relaxed);
        p.paused_at_ms.store(0, Relaxed);
    }
}

/// Flips pause on the running job and returns the new state.
pub fn toggle_pause() -> bool {
    let on = !paused();
    set_paused(on);
    on
}


mod archive;
mod copy;
mod delete;
mod tar_rar;
mod under;
mod volume;
mod walk;
pub use archive::{zip, is_archive, extract, extract_names, take_out};
#[cfg(test)]
use archive::{extract_one, zip_name, zip_now};
#[cfg(test)]
use copy::{Copied, changed_since_copy, copy_now, finish_move_with};
pub use delete::{delete, recycle_delete};
pub(crate) use delete::{recycle_modal};
#[cfg(test)]
use delete::{recycle_with};
#[cfg(test)]
use under::Under;
pub use volume::{copy};
pub(crate) use volume::{clear_seek_cache, seek_penalty, long_path};
#[cfg(test)]
use volume::{BIG, SEEK_CACHE, copy_file, copy_product, drive_slot};
pub use walk::{free_name, can_fast_copy, clashes, is_folder_link, writable, same_volume};
pub(crate) use walk::{JobDone, is_itself};
#[cfg(test)]
use walk::{JobProduct, job_done, outermost, path_inside, walk, walk_in};

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt; // creation_flags: the test exe has no console, so a console child would open a window

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rx-jobs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn tree(root: &Path) {
        fs::create_dir_all(root.join("src/a/b")).unwrap();
        fs::write(root.join("src/one.txt"), "hello").unwrap();
        fs::write(root.join("src/a/two.bin"), vec![7u8; 300_000]).unwrap();
        fs::write(root.join("src/a/b/empty"), "").unwrap();
    }

    #[test]
    fn a_job_thread_can_leave_background_mode() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        // Windows refuses to enter background mode twice, so that call tells which mode the thread is in
        let enters = || unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) } != 0;
        std::thread::spawn(move || {
            background_io();
            assert!(!enters(), "the thread is in background mode");
            foreground_io();
            assert!(enters(), "the thread has left background mode");
        }).join().unwrap();
    }

    #[test]
    fn the_shown_file_number_is_the_one_in_progress() {
        assert_eq!(shown_files(0, 1), 1, "a single file being copied is the first one");
        assert_eq!(shown_files(0, 5), 1);
        assert_eq!(shown_files(3, 5), 4);
        assert_eq!(shown_files(5, 5), 5, "never past the total");
        assert_eq!(shown_files(0, 0), 0, "no count while the tree is still being walked");
    }

    #[test]
    fn free_names() {
        let d = tmp("names");
        fs::write(d.join("x.txt"), "").unwrap();
        fs::create_dir(d.join("dir.v2")).unwrap();
        assert_eq!(free_name(&d, "x.txt", false), d.join("x (2).txt"));
        assert_eq!(free_name(&d, "y.txt", false), d.join("y.txt"));
        assert_eq!(free_name(&d, "dir.v2", true), d.join("dir.v2 (2)"));
        assert_eq!(free_name(&d, ".gitignore", false), d.join(".gitignore"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn writable_leaves_existing_files_alone() {
        let dir = std::env::temp_dir().join(format!("rx-jobs-writable-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join(format!(".winrust-{}.tmp", std::process::id()));
        assert!(writable(&dir));
        assert!(!file.exists());
        fs::write(&file, b"keep").unwrap();
        assert!(!writable(&dir));
        assert_eq!(fs::read(&file).unwrap(), b"keep");
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_taken_name_is_a_clash() {
        let (src, dst) = (tmp("clash-src"), tmp("clash-dst"));
        fs::write(src.join("a.txt"), "src").unwrap();
        fs::write(src.join("b.txt"), "b").unwrap();
        fs::create_dir(src.join("sub")).unwrap();
        assert!(!clashes(&[src.join("a.txt"), src.join("b.txt"), src.join("sub")], &dst), "an empty destination");
        fs::write(dst.join("A.TXT"), "dst").unwrap(); // names are compared the way NTFS does: case aside
        assert!(clashes(&[src.join("b.txt"), src.join("a.txt")], &dst));
        assert!(!clashes(&[src.join("b.txt")], &dst));
        fs::create_dir(dst.join("sub")).unwrap();
        assert!(clashes(&[src.join("sub")], &dst), "a folder of the same name");
        assert!(!clashes(&[src.join("b.txt"), src.join("sub")], &src), "a paste into the folder it came from is not a clash");
        assert!(clashes(&[dst.join("A.TXT")], &src), "another folder's file of the same name is");
        let _ = (fs::remove_dir_all(&src), fs::remove_dir_all(&dst));
    }

    #[test]
    fn a_copy_in_its_own_folder_gets_a_free_name() {
        let d = tmp("in-place");
        fs::write(d.join("a.txt"), "x").unwrap();
        fs::write(d.join("b.txt"), "y").unwrap();
        let from = vec![d.join("a.txt"), d.join("b.txt")];
        assert!(!clashes(&from, &d));
        copy_now(&from, &d, false, &Progress::new(String::new())).unwrap();
        assert_eq!((fs::read_to_string(d.join("a.txt")).unwrap(), fs::read_to_string(d.join("b.txt")).unwrap()), ("x".into(), "y".into()));
        assert_eq!((fs::read_to_string(d.join("a (2).txt")).unwrap(), fs::read_to_string(d.join("b (2).txt")).unwrap()), ("x".into(), "y".into()));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn same_named_sources_get_separate_destinations() {
        let (a, b, dst) = (tmp("samename-a"), tmp("samename-b"), tmp("samename-dst"));
        fs::write(a.join("a.txt"), "first").unwrap();
        fs::write(b.join("a.txt"), "second").unwrap();
        fs::write(a.join("Photo.jpg"), "big").unwrap();
        fs::write(b.join("photo.jpg"), "small").unwrap();
        fs::create_dir_all(a.join("sub")).unwrap();
        fs::write(a.join("sub/one.txt"), "one").unwrap();
        fs::create_dir_all(b.join("sub")).unwrap();
        fs::write(b.join("sub/two.txt"), "two").unwrap();
        let from = vec![a.join("a.txt"), b.join("a.txt"), a.join("Photo.jpg"), b.join("photo.jpg"), a.join("sub"), b.join("sub")];
        copy_now(&from, &dst, false, &Progress::new(String::new())).unwrap();
        assert_eq!((fs::read_to_string(dst.join("a.txt")).unwrap(), fs::read_to_string(dst.join("a (2).txt")).unwrap()), ("first".into(), "second".into()));
        // Windows names compare case aside: Photo.jpg and photo.jpg collide too
        assert_eq!((fs::read_to_string(dst.join("Photo.jpg")).unwrap(), fs::read_to_string(dst.join("photo (2).jpg")).unwrap()), ("big".into(), "small".into()));
        assert!(dst.join("sub/one.txt").is_file() && dst.join("sub (2)/two.txt").is_file());
        let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b), fs::remove_dir_all(&dst));
    }

    #[test]
    fn a_folder_cannot_be_pasted_into_itself_through_another_case() {
        let d = tmp("inside");
        fs::create_dir_all(d.join("src/sub")).unwrap();
        fs::create_dir_all(d.join("other")).unwrap();
        assert!(!can_fast_copy(&[d.join("src")], &d.join("SRC").join("sub")), "another spelling of the source path is still inside it");
        assert!(!can_fast_copy(&[d.join("src")], &d.join("SRC")), "the same folder under another case");
        assert!(can_fast_copy(&[d.join("src")], &d.join("other")), "a real destination");
        assert!(path_inside(Path::new(r"c:\Data\Sub"), Path::new(r"C:\data")));
        assert!(!path_inside(Path::new(r"C:\database"), Path::new(r"C:\data")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_cannot_be_moved_into_itself_through_a_junction_or_verbatim_prefix() {
        let d = tmp("inside-alias");
        let src = d.join("src");
        let sub = src.join("sub");
        let other = d.join("other");
        let alias = d.join("alias");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(&other).unwrap();
        fs::write(src.join("keep.txt"), "safe").unwrap();
        let ok = std::process::Command::new("cmd")
            .creation_flags(0x0800_0000)
            .args(["/c", "mklink", "/J"])
            .arg(&alias)
            .arg(&src)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "mklink /J");

        assert!(!can_fast_copy(std::slice::from_ref(&src), &alias.join("sub")), "junction alias to subfolder");
        assert!(!can_fast_copy(std::slice::from_ref(&alias), &sub), "source is junction alias of destination parent");
        let verbatim_sub = fs::canonicalize(&sub).unwrap();
        assert!(!can_fast_copy(std::slice::from_ref(&src), &verbatim_sub), "verbatim prefix spelling");
        assert!(can_fast_copy(std::slice::from_ref(&src), &other), "sibling folder remains allowed");

        let err = copy_now(std::slice::from_ref(&src), &alias.join("sub"), true, &Progress::new(String::new())).unwrap_err();
        assert!(!err.invalidate_undo, "move refused before modifying anything");
        assert_eq!(fs::read_to_string(src.join("keep.txt")).unwrap(), "safe");

        let _ = fs::remove_dir(&alias);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_rewritten_at_the_same_size_counts_as_changed() {
        let d = tmp("changed");
        let (a, b) = (d.join("a"), d.join("b"));
        fs::write(&a, "old").unwrap();
        fs::copy(&a, &b).unwrap();
        assert!(!changed_since_copy(&a, &b));
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
        fs::File::options().write(true).open(&a).unwrap().set_modified(later).unwrap();
        assert!(changed_since_copy(&a, &b));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_cleanup_keeps_same_size_edits_with_preserved_timestamps() {
        use std::time::{Duration, UNIX_EPOCH};
        for cancel in [true, false] {
            let d = tmp(if cancel { "edited-copy" } else { "edited-source" });
            let (src, dst) = (d.join("src"), d.join("dst"));
            fs::write(&src, "old").unwrap();
            let stamp = UNIX_EPOCH + Duration::from_millis(1_700_000_000_500);
            let touch = |path: &std::path::Path| fs::File::options().write(true).open(path).unwrap().set_modified(stamp).unwrap();
            touch(&src);
            let mut entries = vec![];
            walk(&src, "src".into(), &mut entries).unwrap();
            fs::copy(&src, &dst).unwrap();
            let edited = if cancel { &dst } else { &src };
            fs::write(edited, "NEW").unwrap();
            touch(edited);
            assert_eq!(fs::metadata(&src).unwrap().modified().unwrap(), fs::metadata(&dst).unwrap().modified().unwrap());
            let tops = [(src.clone(), dst.clone())];
            let result = finish_move_with(&tops, &entries, &Progress::new(String::new()), || !cancel);
            assert_eq!(fs::read_to_string(edited).unwrap(), "NEW");
            assert_eq!(fs::read_to_string(if cancel { &src } else { &dst }).unwrap(), "old");
            if cancel {
                assert!(matches!(result, Ok(Copied::Cancelled)));
            } else {
                assert!(result.unwrap_err().moved.is_empty());
            }
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn an_edit_within_two_seconds_counts_as_changed() {
        use std::time::{Duration, UNIX_EPOCH};
        let d = tmp("near");
        let (a, b) = (d.join("a"), d.join("b"));
        let set = |p: &std::path::Path, t| fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
        let t = UNIX_EPOCH + Duration::from_secs(1_700_000_000); // an even second: FAT's rounding
        for (text, off, changed) in [("old", 0, false), ("old", 2, false), ("NEW", 0, true), ("NEW", 1, true), ("NEW", 2, true)] {
            fs::write(&a, text).unwrap();
            fs::write(&b, "old").unwrap();
            set(&a, t + Duration::from_secs(off));
            set(&b, t);
            assert_eq!(changed_since_copy(&a, &b), changed, "{text} {off}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_keeps_an_archive_it_did_not_make() {
        let d = tmp("zipown");
        let (src, z) = (d.join("n.txt"), d.join("n.zip"));
        fs::write(&src, "text").unwrap();
        fs::write(&z, "other").unwrap();
        assert!(zip_now(std::slice::from_ref(&src), &z, &Progress::new(String::new())).is_err());
        assert!(zip_now(&[d.join("gone")], &z, &Progress::new(String::new())).is_err());
        assert_eq!(fs::read_to_string(&z).unwrap(), "other");
        fs::remove_file(&z).unwrap();
        let p = Progress::new(String::new());
        p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(zip_now(std::slice::from_ref(&src), &z, &p).is_err());
        assert!(!z.exists(), "a cancelled job leaves no empty archive");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copies_a_tree_and_moves_it() {
        let d = tmp("copy");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let p = Progress::new(String::new());
        copy_now(&[d.join("src")], &d.join("dst"), false, &p).unwrap();
        assert_eq!(fs::read_to_string(d.join("dst/src/one.txt")).unwrap(), "hello");
        assert_eq!(fs::read(d.join("dst/src/a/two.bin")).unwrap().len(), 300_000);
        assert!(d.join("dst/src/a/b/empty").is_file());
        assert_eq!((p.files.load(Relaxed), p.total_files.load(Relaxed)), (3, 3));
        assert_eq!(p.bytes.load(Relaxed), p.total_bytes.load(Relaxed));
        // again: the existing name gets " (2)", and as a move the source goes away
        copy_now(&[d.join("src")], &d.join("dst"), true, &Progress::new(String::new())).unwrap();
        assert!(d.join("dst/src (2)/a/two.bin").is_file() && !d.join("src").exists());
        assert!(!can_fast_copy(&[d.join("dst")], &d.join("dst/src")), "into itself");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn in_use_recycle_skip_all_keeps_the_queue_and_rejects_a_full_drop_acknowledgement() {
        use crate::sh::{DeleteResult, Outcome};
        let paths = [PathBuf::from("a"), PathBuf::from("busy"), PathBuf::from("b")];
        let p = Progress::new(String::new());
        p.conflicts.skip_all_for_test();
        let mut seen = Vec::new();
        let result = recycle_with(&paths, &p, |path| {
            seen.push(path.clone());
            let locked = (path == &paths[1]).then(|| path.clone());
            let outcome = if locked.is_some() { Outcome::Failed("busy".into()) } else { Outcome::Done };
            DeleteResult { outcome, locked, deleted: Vec::new(), new_paths: Vec::new() }
        });
        assert_eq!(seen, paths);
        assert_eq!(result.outcome, Outcome::Cancelled);
        assert!(!p.cancelled());
    }

    #[test]
    fn recycling_a_folder_and_a_file_inside_it_goes_on_with_the_rest() {
        use crate::sh::{DeleteResult, Outcome};
        let [folder, inside, other] = [r"C:\work\proj", r"C:\work\proj\proj.txt", r"D:\old\proj.zip"].map(PathBuf::from);
        let p = Progress::new(String::new());
        let mut seen: Vec<PathBuf> = Vec::new();
        let result = recycle_with(&[folder.clone(), inside.clone(), other.clone()], &p, |path| {
            // the file went to the bin with its folder: the shell no longer finds it
            let gone = path == &inside && seen.contains(&folder);
            seen.push(path.clone());
            let outcome = if gone { Outcome::Failed("not found".into()) } else { Outcome::Done };
            DeleteResult { outcome, locked: None, deleted: Vec::new(), new_paths: Vec::new() }
        });
        assert_eq!(seen, [folder, other]);
        assert_eq!(result.outcome, Outcome::Done);
        assert_eq!((p.files.load(Relaxed), p.total_files.load(Relaxed)), (2, 2));
    }

    #[test]
    fn outermost_drops_only_what_another_path_contains() {
        let of = |paths: &[&str]| outermost(&paths.iter().map(PathBuf::from).collect::<Vec<_>>());
        let want = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(of(&[r"C:\a\x\y.txt", r"C:\A", r"C:\a\z"]), want(&[r"C:\A"]), "case is ignored, in any order and at any depth");
        let apart = [r"C:\a", r"C:\a b", r"C:\a.txt", r"C:\ab\c", r"D:\a\x"];
        assert_eq!(of(&apart), want(&apart), "a name that only begins the same is another item");
    }

    #[test]
    fn in_use_move_keeps_the_skipped_file_and_moves_its_sibling() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tmp("in-use");
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(src.join("nested")).unwrap();
        fs::create_dir(&dst).unwrap();
        let busy = src.join("nested/busy");
        let free = src.join("nested/free");
        fs::write(&busy, b"kept").unwrap();
        fs::write(&free, b"moved").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&busy).unwrap();
        let p = Progress::new(String::new());
        p.conflicts.skip_all_for_test();
        let result = copy_now(&[src], &dst, true, &p).unwrap();
        drop(lock);
        assert_eq!(fs::read(&busy).unwrap(), b"kept");
        assert!(!dst.join("src/nested/busy").exists());
        assert!(!free.exists());
        let moved = dst.join("src/nested/free");
        assert_eq!(fs::read(&moved).unwrap(), b"moved");
        assert!(matches!(result, Copied::Done(paths) if paths == vec![(free, moved)]));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_long_paths_get_the_verbatim_prefix() {
        let s = |p: &str| String::from_utf16(long_path(Path::new(p)).strip_suffix(&[0]).unwrap()).unwrap();
        let long = "x".repeat(250);
        assert_eq!(s(r"C:\a\b.txt"), r"C:\a\b.txt");
        assert_eq!(s(r"\\srv\share\b.txt"), r"\\srv\share\b.txt");
        assert_eq!(s(&format!(r"C:\{long}")), format!(r"\\?\C:\{long}"));
        assert_eq!(s(&format!(r"C:/a/../{long}")), format!(r"\\?\C:\{long}"), "normalized before the prefix");
        assert_eq!(s(&format!(r"\\srv\share\{long}")), format!(r"\\?\UNC\srv\share\{long}"));
        assert_eq!(s(&format!(r"\\?\C:\{long}")), format!(r"\\?\C:\{long}"), "never twice");
    }

    #[test]
    fn files_deeper_than_max_path_are_copied() {
        let d = tmp("longpath");
        // the folder names alone are 200 characters, so both sides pass MAX_PATH (260) wherever the temp folder is
        let deep: PathBuf = ["n".repeat(100), "m".repeat(100)].iter().collect();
        let name = format!("{}.txt", "f".repeat(60));
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(src.join(&deep)).unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::write(src.join(&deep).join(&name), b"deep").unwrap();
        let p = Progress::new(String::new());
        let result = copy_now(std::slice::from_ref(&src), &dst, false, &p);
        assert!(matches!(result, Ok(Copied::Done(_))), "{result:?}");
        let copied = dst.join("src").join(&deep).join(&name);
        assert!(copied.as_os_str().len() > 260);
        assert_eq!(fs::read(&copied).unwrap(), b"deep");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_large_copy_does_not_delete_a_destination_that_appeared() {
        let d = tmp("exists");
        let (src, dst) = (d.join("src.bin"), d.join("dst.bin"));
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        let p = Progress::new(String::new());
        assert!(copy_file(&src, &dst, BIG, true, &p).is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"old", "the existing destination must stay untouched");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_move_cancelled_during_source_cleanup_stops_at_the_item_boundary() {
        let d = tmp("movecancel");
        let (src1, src2, dst) = (d.join("src1"), d.join("src2"), d.join("dst"));
        fs::create_dir_all(&src1).unwrap();
        fs::create_dir_all(&src2).unwrap();
        fs::write(src1.join("a.txt"), "a").unwrap();
        fs::write(src2.join("b.txt"), "b").unwrap();
        // the copy phase is over: both items are at the destination and both sources still exist
        fs::create_dir_all(dst.join("src1")).unwrap();
        fs::create_dir_all(dst.join("src2")).unwrap();
        fs::write(dst.join("src1/a.txt"), "a").unwrap();
        fs::write(dst.join("src2/b.txt"), "b").unwrap();
        let tops = vec![(src1.clone(), dst.join("src1")), (src2.clone(), dst.join("src2"))];
        let p = Progress::new(String::new());
        // let the first item finish, then cancel before the second
        let mut calls = 0;
        let mut entries = vec![];
        walk(&src1, "src1".into(), &mut entries).unwrap();
        walk(&src2, "src2".into(), &mut entries).unwrap();
        let outcome = finish_move_with(&tops, &entries, &p, || { calls += 1; calls == 1 }).unwrap();
        match outcome {
            Copied::PartiallyMoved(moved) => assert_eq!(moved, vec![(src1.clone(), dst.join("src1"))]),
            _ => panic!("expected a partial move"),
        }
        assert!(!src1.exists() && dst.join("src1/a.txt").is_file(), "the first item was moved");
        assert!(src2.join("b.txt").is_file() && !dst.join("src2").exists(), "the second item stayed at its source, its copy was removed");

        // cancelling before the first item rolls the whole destination back
        fs::create_dir_all(&src1).unwrap();
        fs::write(src1.join("a.txt"), "a").unwrap();
        fs::remove_dir_all(&dst).unwrap();
        fs::create_dir_all(dst.join("src1")).unwrap();
        fs::write(dst.join("src1/a.txt"), "a").unwrap();
        let tops = vec![(src1.clone(), dst.join("src1"))];
        match finish_move_with(&tops, &entries, &Progress::new(String::new()), || false).unwrap() {
            Copied::Cancelled => {}
            _ => panic!("expected a cancelled move"),
        }
        assert!(src1.join("a.txt").is_file() && !dst.join("src1").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_a_move_keeps_files_it_did_not_copy() {
        let d = tmp("cancelforeign");
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(src.join("sub")).unwrap();
        for f in ["a.txt", "sub/b.txt", "edited.txt", "gone.txt"] { fs::write(src.join(f), f).unwrap(); }
        fs::create_dir(&dst).unwrap();
        copy_now(std::slice::from_ref(&src), &dst, false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        walk(&src, "src".into(), &mut entries).unwrap();
        // while the job runs: a new file and an edited copy at the destination, and a source that disappears
        fs::write(dst.join("src/other.txt"), "mine").unwrap();
        fs::write(dst.join("src/edited.txt"), "edited since").unwrap();
        fs::remove_file(src.join("gone.txt")).unwrap();
        let tops = [(src.clone(), dst.join("src"))];
        let outcome = finish_move_with(&tops, &entries, &Progress::new(String::new()), || false).unwrap();
        assert!(matches!(outcome, Copied::Cancelled));
        assert_eq!(fs::read_to_string(dst.join("src/other.txt")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(dst.join("src/edited.txt")).unwrap(), "edited since");
        assert_eq!(fs::read_to_string(dst.join("src/gone.txt")).unwrap(), "gone.txt", "the only copy left");
        assert!(!dst.join("src/a.txt").exists() && !dst.join("src/sub").exists(), "what the job copied is removed");
        assert!(src.join("a.txt").is_file() && src.join("sub/b.txt").is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_a_copy_keeps_a_file_that_took_the_name() {
        let d = tmp("cancelcopy");
        let src = d.join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a.txt"), "source").unwrap();
        for foreign in [false, true] {
            let dst = d.join(format!("dst-{foreign}"));
            fs::create_dir(&dst).unwrap();
            let p = Progress::new(String::new());
            std::thread::scope(|s| {
                let hold = p.current.lock().unwrap(); // the copy thread stops here, just before its first file
                let job = s.spawn(|| copy_now(std::slice::from_ref(&src), &dst, false, &p));
                while !dst.join("src").is_dir() && !job.is_finished() { std::thread::sleep(std::time::Duration::from_millis(5)); }
                std::thread::sleep(std::time::Duration::from_millis(200));
                if foreign { fs::write(dst.join("src/a.txt"), "someone else's").unwrap(); }
                p.cancel.store(true, Relaxed);
                drop(hold);
                assert!(matches!(job.join().unwrap(), Ok(Copied::Cancelled)));
            });
            assert_eq!(dst.join("src").exists(), foreign, "nothing of the job itself is left");
            if foreign { assert_eq!(fs::read_to_string(dst.join("src/a.txt")).unwrap(), "someone else's"); }
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_move_keeps_what_arrived_after_the_copy() {
        let d = tmp("movelate");
        tree(&d);
        fs::create_dir_all(d.join("dst")).unwrap();
        copy_now(&[d.join("src")], &d.join("dst"), false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        walk(&d.join("src"), "src".into(), &mut entries).unwrap();
        fs::write(d.join("src/a/late.txt"), "late").unwrap();
        fs::write(d.join("src/one.txt"), "grown since").unwrap();
        let tops = [(d.join("src"), d.join("dst/src"))];
        assert!(finish_move_with(&tops, &entries, &Progress::new(String::new()), || true).is_err());
        assert!(d.join("src/a/late.txt").is_file() && d.join("src/one.txt").is_file());
        assert!(!d.join("src/a/two.bin").exists() && !d.join("src/a/b").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn same_named_sources_get_their_own_targets() {
        let d = tmp("samename");
        for s in ["x", "y", "dst"] { fs::create_dir(d.join(s)).unwrap(); }
        fs::write(d.join("x/a.txt"), "x").unwrap();
        fs::write(d.join("y/a.txt"), "y").unwrap();
        copy_now(&[d.join("x/a.txt"), d.join("y/a.txt")], &d.join("dst"), false, &Progress::new(String::new())).unwrap();
        assert_eq!(fs::read_to_string(d.join("dst/a.txt")).unwrap(), "x");
        assert_eq!(fs::read_to_string(d.join("dst/a (2).txt")).unwrap(), "y");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_move_with_a_folder_link_keeps_the_source() {
        let d = tmp("movelink");
        tree(&d);
        fs::create_dir_all(d.join("dst")).unwrap();
        fs::create_dir_all(d.join("elsewhere")).unwrap();
        let ok = std::process::Command::new("cmd").creation_flags(0x0800_0000).args(["/c", "mklink", "/J"]).arg(d.join("src").join("a").join("link")).arg(d.join("elsewhere")).output().unwrap().status.success();
        assert!(ok, "mklink /J");
        let failed = copy_now(&[d.join("src")], &d.join("dst"), true, &Progress::new(String::new())).unwrap_err();
        assert!(failed.invalidate_undo, "a partial copy must invalidate older undo entries");
        assert!(d.join("src/one.txt").is_file() && d.join("dst/src/one.txt").is_file());
        let _ = fs::remove_dir(d.join("src/a/link"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_round_trip() {
        let d = tmp("zip");
        tree(&d);
        let z = d.join("out.zip");
        zip_now(&[d.join("src")], &z, &Progress::new(String::new())).unwrap();
        extract_one(&z, &d.join("back")).unwrap();
        assert_eq!(fs::read_to_string(d.join("back/src/one.txt")).unwrap(), "hello");
        assert_eq!(fs::read(d.join("back/src/a/two.bin")).unwrap(), vec![7u8; 300_000]);
        assert!(d.join("back/src/a/b/empty").is_file());
        assert!(extract_one(&d.join("src/one.txt"), &d.join("bad")).is_err(), "not an archive");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_keeps_same_named_sources_apart() {
        let d = tmp("zipsame");
        for (dir, file, text) in [("a", "x.txt", "one"), ("b", "X.TXT", "two"), ("a/sub.d", "1.txt", "in a"), ("b/sub.d", "2.txt", "in b")] {
            fs::create_dir_all(d.join(dir)).unwrap();
            fs::write(d.join(dir).join(file), text).unwrap();
        }
        let z = d.join("out.zip");
        let from = ["a/x.txt", "b/X.TXT", "a/sub.d", "b/sub.d"].map(|p| d.join(p));
        zip_now(&from, &z, &Progress::new(String::new())).unwrap();
        let names: Vec<String> = crate::zipx::list_dir(&z, "").unwrap().into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["X (2).TXT", "sub.d", "sub.d (2)", "x.txt"], "every source has its own name in the archive");
        extract_one(&z, &d.join("back")).unwrap();
        for (path, text) in [("x.txt", "one"), ("X (2).TXT", "two"), ("sub.d/1.txt", "in a"), ("sub.d (2)/2.txt", "in b")] {
            assert_eq!(fs::read_to_string(d.join("back").join(path)).unwrap(), text, "{path}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    /// Our ZIP against an independent implementation, both ways, and against Windows' own tar.
    #[test]
    fn zip_agrees_with_other_implementations() {
        use std::io::{Read, Write};
        let d = tmp("xzip");
        tree(&d);
        let z = d.join("ours.zip");
        zip_now(&[d.join("src")], &z, &Progress::new(String::new())).unwrap();
        let mut a = zip::ZipArchive::new(fs::File::open(&z).unwrap()).unwrap();
        let mut two = vec![];
        a.by_name("src/a/two.bin").unwrap().read_to_end(&mut two).unwrap(); // the crate checks the CRC itself
        assert_eq!(two, vec![7u8; 300_000]);
        assert!(a.by_name("src/a/b/").is_ok() && a.by_name("src/one.txt").is_ok());
        let t = std::process::Command::new("tar").creation_flags(0x0800_0000).arg("-xf").arg(&z).arg("-C").arg(&d).current_dir(&d).status();
        if let Ok(t) = t {
            assert!(t.success(), "tar could not read our zip");
            assert_eq!(fs::read(d.join("src/a/two.bin")).unwrap().len(), 300_000);
        }
        // theirs, with deflate and with stored entries
        let theirs = d.join("theirs.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&theirs).unwrap());
        let (def, sto) = (zip::write::SimpleFileOptions::default(), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored));
        w.start_file("a/x.txt", def).unwrap();
        w.write_all(&b"hello hello hello ".repeat(5000)).unwrap();
        w.start_file("raw.bin", sto).unwrap();
        w.write_all(&[1, 2, 3]).unwrap();
        w.add_directory("empty/", def).unwrap();
        w.finish().unwrap();
        extract_one(&theirs, &d.join("theirs")).unwrap();
        assert_eq!(fs::read(d.join("theirs/a/x.txt")).unwrap().len(), 90_000);
        assert_eq!(fs::read(d.join("theirs/raw.bin")).unwrap(), [1, 2, 3]);
        assert!(d.join("theirs/empty").is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_7z_name_with_a_drive_letter_is_refused() {
        let d = tmp("7z-slip");
        let a = d.join("t.7z");
        let mut w = sevenz_rust2::ArchiveWriter::create(&a).unwrap();
        let name = format!("a/C:winrust-7z-slip-{}.txt", std::process::id());
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(&name), Some(&b"x"[..])).unwrap();
        w.finish().unwrap();
        let e = extract_one(&a, &d.join("back")).unwrap_err();
        assert!(e.contains("Неверное имя"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unpacks_7z() {
        let d = tmp("7z");
        tree(&d);
        let a = d.join("t.7z");
        sevenz_rust2::compress_to_path(d.join("src"), &a).unwrap();
        extract_one(&a, &d.join("back")).unwrap();
        let found: Vec<PathBuf> = {
            let mut v = vec![];
            walk(&d.join("back"), PathBuf::new(), &mut v).unwrap();
            v.into_iter().filter(|e| e.2.is_some()).map(|e| e.1).collect()
        };
        assert_eq!(found.len(), 3, "{found:?}");
        let two = found.iter().find(|p| p.ends_with("two.bin")).unwrap();
        assert_eq!(fs::read(d.join("back").join(two)).unwrap(), vec![7u8; 300_000]);
        let _ = fs::remove_dir_all(&d);
    }

    /// By hand, on real data: `set RX_LIVE=<folder>` then `cargo test -p rust-explorer --release live_zip -- --ignored --nocapture`.
    /// Packs the folder with our engine, unpacks it with Windows' tar, PowerShell's Expand-Archive and our own, and compares every file.
    #[test]
    #[ignore]
    fn live_zip() {
        let Some(src) = std::env::var_os("RX_LIVE").map(PathBuf::from) else { return };
        let d = tmp("live");
        let z = d.join("live.zip");
        let t = Instant::now();
        zip_now(std::slice::from_ref(&src), &z, &Progress::new(String::new())).unwrap();
        let mut files = vec![];
        walk(&src, PathBuf::new(), &mut files).unwrap();
        let raw: u64 = files.iter().filter_map(|e| e.2).sum();
        println!("LIVE packed {} files, {} -> {} bytes in {:?}", files.iter().filter(|e| e.2.is_some()).count(), raw, fs::metadata(&z).unwrap().len(), t.elapsed());
        let name = src.file_name().unwrap();
        let (a, b, c) = (d.join("tar"), d.join("ps"), d.join("ours"));
        for o in [&a, &b] {
            fs::create_dir_all(o).unwrap();
        }
        let t = Instant::now();
        assert!(std::process::Command::new("tar").creation_flags(0x0800_0000).arg("-xf").arg(&z).arg("-C").arg(&a).status().unwrap().success());
        println!("LIVE tar unpacked in {:?}", t.elapsed());
        let t = Instant::now();
        let ps = std::process::Command::new("powershell").creation_flags(0x0800_0000).args(["-NoProfile", "-Command", &format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", z.display(), b.display())]).status().unwrap();
        println!("LIVE Expand-Archive {} in {:?}", ps.success(), t.elapsed());
        assert!(ps.success());
        let t = Instant::now();
        extract_one(&z, &c).unwrap();
        println!("LIVE ours unpacked in {:?}", t.elapsed());
        let mut bad = 0;
        for (path, rel, size) in &files {
            if size.is_none() {
                continue;
            }
            let want = fs::read(path).unwrap();
            for root in [&a, &b, &c] {
                let got = fs::read(root.join(name).join(rel.strip_prefix(name).unwrap_or(rel)));
                let got = got.or_else(|_| fs::read(root.join(rel)));
                if got.as_deref().ok() != Some(&want[..]) {
                    bad += 1;
                    println!("LIVE MISMATCH {} in {}", rel.display(), root.display());
                }
            }
        }
        println!("LIVE compared {} files x 3 unpackers, {bad} mismatches", files.iter().filter(|e| e.2.is_some()).count());
        let _ = fs::remove_dir_all(&d);
        assert_eq!(bad, 0);
    }

    /// Old path (IFileOperation, Explorer's engine) against ours on the same data. By hand:
    /// `set RX_BENCH=<empty dir on the disk to test>` and `cargo test -p rust-explorer --release bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench() {
        let Some(root) = std::env::var_os("RX_BENCH").map(PathBuf::from) else { return };
        let small = root.join("small");
        fs::create_dir_all(&small).unwrap();
        for i in 0..5000 {
            fs::write(small.join(format!("f{i}.bin")), vec![(i % 251) as u8; 4096 + (i * 37) % 60_000]).unwrap();
        }
        let big = root.join("big");
        fs::create_dir_all(&big).unwrap();
        let chunk: Vec<u8> = (0..1u32 << 20).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
        let mut f = fs::File::create(big.join("1gb.bin")).unwrap();
        for _ in 0..1024 {
            std::io::Write::write_all(&mut f, &chunk).unwrap();
        }
        drop(f);
        super::super::sh::init();
        for src in [&small, &big] {
            let dst_old = root.join("out-old");
            let dst_new = root.join("out-new");
            let _ = fs::remove_dir_all(&dst_old);
            let _ = fs::remove_dir_all(&dst_new);
            fs::create_dir_all(&dst_old).unwrap();
            fs::create_dir_all(&dst_new).unwrap();
            let t = Instant::now();
            assert!(matches!(super::super::sh::fileop(std::ptr::null_mut(), super::super::sh::Op::Copy, std::slice::from_ref(src), &dst_old), super::super::sh::Outcome::Done));
            let old = t.elapsed();
            let t = Instant::now();
            copy_now(std::slice::from_ref(src), &dst_new, false, &Progress::new(String::new())).unwrap();
            let new = t.elapsed();
            println!("BENCH copy {}: IFileOperation {:.2} s, ours {:.2} s", src.file_name().unwrap().to_string_lossy(), old.as_secs_f64(), new.as_secs_f64());
        }
        let t = Instant::now();
        zip_now(std::slice::from_ref(&small), &root.join("ours.zip"), &Progress::new(String::new())).unwrap();
        println!("BENCH zip small: ours {:.2} s", t.elapsed().as_secs_f64());
    }

    #[test]
    fn volumes_and_names() {
        assert!(same_volume(Path::new(r"C:\a"), Path::new(r"c:\b\c")));
        assert!(!same_volume(Path::new(r"C:\a"), Path::new(r"D:\a")));
        assert_eq!(zip_name(Path::new(r"a\b\c.txt")), "a/b/c.txt");
        assert!(is_archive(Path::new("x.ZIP")) && is_archive(Path::new("y.7z")) && !is_archive(Path::new("z.txt")));
    }

    #[test]
    fn drive_slot_and_seek_cache() {
        assert_eq!(drive_slot(Path::new(r"C:\Windows")), Some(2));
        assert_eq!(drive_slot(Path::new(r"d:\Games")), Some(3));
        assert_eq!(drive_slot(Path::new(r"\\?\E:\data")), Some(4));
        assert_eq!(drive_slot(Path::new(r"\\server\share\file")), None);
        assert_eq!(drive_slot(Path::new(r"relative\path")), None);
        SEEK_CACHE[3].store(2, Relaxed);
        assert!(seek_penalty(Path::new(r"D:\Games")));
        clear_seek_cache();
        assert_eq!(SEEK_CACHE[3].load(Relaxed), 0);
    }

    #[test]
    fn the_sorted_index_finds_what_the_scan_finds() {
        // `a b`, `a.txt` and `ab` sort between `a` and `a\x` as text, but not by components
        let raw = [r"C:\m\a", r"C:\m\a\x", r"C:\m\a b", r"C:\m\a b\y", r"C:\m\a.txt", r"C:\m\ab", r"C:\m\a\x\z.bin",
            r"C:\m\A\x", r"C:\m", r"C:\m\a\x", r"D:\m\a", r"C:\n\a", r"C:\m\a\x\deep\er"];
        let entries: Vec<(PathBuf, PathBuf, Option<u64>)> = raw.iter().map(|s| (PathBuf::from(s), PathBuf::new(), None)).collect();
        let (scan, index) = (Under::with_index(&entries, false), Under::with_index(&entries, true));
        for root in raw.iter().copied().chain([r"C:\m\a\x\z", r"C:\", r"E:\m"]) {
            let root = Path::new(root);
            let naive: Vec<usize> = (0..entries.len()).rev().filter(|&i| entries[i].0.strip_prefix(root).is_ok()).collect();
            assert_eq!(scan.of(root), naive, "{}", root.display());
            assert_eq!(index.of(root), naive, "{}", root.display());
        }
        assert!(Under::new(&entries, 50).sorted.is_some() && Under::new(&entries, 1).sorted.is_none());
    }

    #[test]
    fn a_move_of_many_tops_removes_each_source() {
        let d = tmp("manytops");
        let (src, dst) = (d.join("src"), d.join("dst"));
        let mut tops = vec![];
        for n in 0..40 {
            let name = if n % 2 == 0 { format!("f{n}.txt") } else { format!("f{n}") };
            if n % 2 == 0 {
                fs::create_dir_all(&src).unwrap();
                fs::write(src.join(&name), "x").unwrap();
            } else {
                fs::create_dir_all(src.join(&name).join("in")).unwrap();
                fs::write(src.join(&name).join("in/a.txt"), "x").unwrap();
            }
            tops.push((src.join(&name), dst.join(&name)));
        }
        let from: Vec<PathBuf> = tops.iter().map(|t| t.0.clone()).collect();
        fs::create_dir_all(&dst).unwrap();
        copy_now(&from, &dst, false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        for (s, _) in &tops {
            walk(s, s.file_name().unwrap().into(), &mut entries).unwrap();
        }
        fs::write(src.join("f1/in/late.txt"), "late").unwrap();
        assert!(finish_move_with(&tops, &entries, &Progress::new(String::new()), || true).is_err(), "f1 keeps a late file");
        assert!(src.join("f1/in/late.txt").is_file() && !src.join("f1/in/a.txt").exists());
        assert_eq!(fs::read_dir(&src).unwrap().count(), 1, "every other source was removed");
        assert!(dst.join("f0.txt").is_file() && dst.join("f39/in/a.txt").is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_a_move_after_a_locked_source_reports_the_error_and_records_no_undo() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tmp("movecancel-locked-a");
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        let (a, b) = (src.join("a.txt"), src.join("b.txt"));
        fs::write(&a, "alpha").unwrap();
        fs::write(&b, "beta").unwrap();
        copy_now(&[a.clone(), b.clone()], &dst, false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        walk(&a, "a.txt".into(), &mut entries).unwrap();
        walk(&b, "b.txt".into(), &mut entries).unwrap();
        let tops = vec![(a.clone(), dst.join("a.txt")), (b.clone(), dst.join("b.txt"))];
        // Read + write sharing without FILE_SHARE_DELETE: copied fine, cannot be removed.
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&a).unwrap();
        let mut calls = 0;
        let err = finish_move_with(&tops, &entries, &Progress::new(String::new()), || { calls += 1; calls == 1 }).unwrap_err();
        drop(lock);
        assert!(err.moved.is_empty(), "a locked source that was not removed must not be recorded in Undo");
        assert!(err.message.contains("a.txt"), "{}", err.message);
        assert_eq!(fs::read_to_string(&a).unwrap(), "alpha");
        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "alpha");
        assert_eq!(fs::read_to_string(&b).unwrap(), "beta");
        assert!(!dst.join("b.txt").exists(), "cancelled item B must be rolled back at the destination");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_a_move_after_clean_and_locked_items_keeps_only_the_clean_item_in_undo() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tmp("movecancel-mixed");
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        let (one, two, three) = (src.join("one.txt"), src.join("two.txt"), src.join("three.txt"));
        fs::write(&one, "1").unwrap();
        fs::write(&two, "2").unwrap();
        fs::write(&three, "3").unwrap();
        copy_now(&[one.clone(), two.clone(), three.clone()], &dst, false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        for (p, name) in [(&one, "one.txt"), (&two, "two.txt"), (&three, "three.txt")] {
            walk(p, name.into(), &mut entries).unwrap();
        }
        let tops = vec![
            (one.clone(), dst.join("one.txt")),
            (two.clone(), dst.join("two.txt")),
            (three.clone(), dst.join("three.txt")),
        ];
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&two).unwrap();
        let mut calls = 0;
        let err = finish_move_with(&tops, &entries, &Progress::new(String::new()), || { calls += 1; calls <= 2 }).unwrap_err();
        drop(lock);
        assert!(err.message.contains("two.txt"), "{}", err.message);
        assert_eq!(err.moved, vec![(one.clone(), dst.join("one.txt"))]);
        assert!(!one.exists() && fs::read_to_string(dst.join("one.txt")).unwrap() == "1");
        assert_eq!(fs::read_to_string(&two).unwrap(), "2");
        assert_eq!(fs::read_to_string(dst.join("two.txt")).unwrap(), "2");
        assert_eq!(fs::read_to_string(&three).unwrap(), "3");
        assert!(!dst.join("three.txt").exists(), "cancelled item 3 must be rolled back");
        crate::undo::move_back_for_test(&err.moved).unwrap();
        assert_eq!(fs::read_to_string(&one).unwrap(), "1");
        assert!(!dst.join("one.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_a_move_after_a_late_file_in_a_directory_keeps_only_moved_items() {
        let d = tmp("movecancel-dirlate");
        let (src, dst) = (d.join("src"), d.join("dst"));
        let (dir1, dir2, dir3) = (src.join("dir1"), src.join("dir2"), src.join("dir3"));
        for (dir, file, text) in [(&dir1, "a.txt", "a"), (&dir2, "b.txt", "b"), (&dir3, "c.txt", "c")] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(file), text).unwrap();
        }
        fs::create_dir_all(&dst).unwrap();
        copy_now(&[dir1.clone(), dir2.clone(), dir3.clone()], &dst, false, &Progress::new(String::new())).unwrap();
        let mut entries = vec![];
        for (dir, name) in [(&dir1, "dir1"), (&dir2, "dir2"), (&dir3, "dir3")] {
            walk(dir, name.into(), &mut entries).unwrap();
        }
        fs::write(dir2.join("late.txt"), "late").unwrap();
        let tops = vec![
            (dir1.clone(), dst.join("dir1")),
            (dir2.clone(), dst.join("dir2")),
            (dir3.clone(), dst.join("dir3")),
        ];
        let mut calls = 0;
        let err = finish_move_with(&tops, &entries, &Progress::new(String::new()), || { calls += 1; calls <= 2 }).unwrap_err();
        assert!(err.message.contains("dir2"), "{}", err.message);
        assert_eq!(err.moved, vec![(dir1.clone(), dst.join("dir1"))]);
        assert!(!dir1.exists() && fs::read_to_string(dst.join("dir1/a.txt")).unwrap() == "a");
        assert_eq!(fs::read_to_string(dir2.join("late.txt")).unwrap(), "late");
        assert_eq!(fs::read_to_string(dst.join("dir2/b.txt")).unwrap(), "b");
        assert_eq!(fs::read_to_string(dir3.join("c.txt")).unwrap(), "c");
        assert!(!dst.join("dir3").exists(), "cancelled dir3 must be rolled back");
        crate::undo::move_back_for_test(&err.moved).unwrap();
        assert_eq!(fs::read_to_string(dir1.join("a.txt")).unwrap(), "a");
        assert!(!dst.join("dir1").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn partial_move_error_sets_undo_barrier_keeps_moved_items_and_preserves_cut_clipboard() {
        use std::os::windows::fs::OpenOptionsExt;
        use crate::undo::UndoAction;
        let d = tmp("movepartial-job");
        let (src, dst) = (d.join("src"), d.join("dst"));
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        let (one, two) = (src.join("one.txt"), src.join("two.txt"));
        fs::write(&one, "1").unwrap();
        fs::write(&two, "2").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&two).unwrap();
        let res = copy_now(&[one.clone(), two.clone()], &dst, true, &Progress::new(String::new()));
        let product = copy_product(res, Some(42));
        assert!(matches!(&product, Ok(JobProduct::Partial(UndoAction::Move(pairs), msg, true)) if *pairs == vec![(one.clone(), dst.join("one.txt"))] && msg.contains("two.txt")));
        let done = job_done(product);
        assert!(done.invalidate_undo, "failed cleanup must place an undo barrier before the partial move");
        assert!(done.cut.is_none(), "cut clipboard must not be cleared on partial move failure");
        assert!(done.err.as_deref().is_some_and(|m| m.contains("two.txt")));
        let Some(UndoAction::Move(pairs)) = done.undo else { panic!("expected partial move undo") };
        assert_eq!(pairs, vec![(one.clone(), dst.join("one.txt"))]);
        // Only the locked file fails: no UndoAction is recorded, barrier is set, error is reported.
        let dst2 = d.join("dst2");
        fs::create_dir_all(&dst2).unwrap();
        let done_none = job_done(copy_product(copy_now(std::slice::from_ref(&two), &dst2, true, &Progress::new(String::new())), Some(42)));
        drop(lock);
        assert!(done_none.invalidate_undo && done_none.undo.is_none() && done_none.cut.is_none());
        assert!(done_none.err.as_deref().is_some_and(|m| m.contains("two.txt")));
        crate::undo::move_back_for_test(&pairs).unwrap();
        assert_eq!(fs::read_to_string(&one).unwrap(), "1");
        assert!(!dst.join("one.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn walk_copy_and_zip_skip_broken_directory_junctions() {
        struct Guard(PathBuf, PathBuf);
        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = fs::remove_dir(&self.0);
                let _ = fs::remove_dir_all(&self.1);
            }
        }
        let d = tmp("broken-junction");
        let (src, dst, missing) = (d.join("src"), d.join("dst"), d.join("gone-target"));
        let link = src.join("broken-link");
        let _guard = Guard(link.clone(), d.clone());
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::create_dir_all(&missing).unwrap();
        fs::write(src.join("keep.txt"), "ok").unwrap();
        let ok = std::process::Command::new("cmd")
            .creation_flags(0x0800_0000)
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&missing)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "mklink /J");
        fs::remove_dir(&missing).unwrap();
        assert!(fs::metadata(&link).is_err(), "junction target must be missing");
        assert!(is_folder_link(&link), "broken junction is still a directory reparse point");

        let mut entries = vec![];
        walk(&src, PathBuf::from("src"), &mut entries).unwrap();
        assert!(entries.iter().all(|(p, _, _)| p != &link), "walk must skip broken junction: {entries:?}");
        assert_eq!(entries.iter().filter(|e| e.2.is_some()).count(), 1);

        let mut direct = vec![];
        walk_in(&link, PathBuf::from("broken-link"), &mut direct, None, false).unwrap();
        assert!(direct.is_empty(), "direct walk(links=false) must skip broken junction: {direct:?}");

        let mut for_delete = vec![];
        walk_in(&link, PathBuf::from("broken-link"), &mut for_delete, None, true).unwrap();
        assert_eq!(for_delete, vec![(link.clone(), PathBuf::from("broken-link"), None)]);

        copy_now(std::slice::from_ref(&src), &dst, false, &Progress::new(String::new())).unwrap();
        assert_eq!(fs::read_to_string(dst.join("src/keep.txt")).unwrap(), "ok");
        assert!(fs::symlink_metadata(dst.join("src/broken-link")).is_err());

        let z = d.join("out.zip");
        zip_now(std::slice::from_ref(&src), &z, &Progress::new(String::new())).unwrap();
        extract_one(&z, &d.join("unpacked")).unwrap();
        assert_eq!(fs::read_to_string(d.join("unpacked/src/keep.txt")).unwrap(), "ok");
        assert!(fs::symlink_metadata(d.join("unpacked/src/broken-link")).is_err());
    }

    #[test]
    fn duplicate_filenames_in_the_same_batch_are_a_clash() {
        let (a, b, c, dst) = (tmp("dupclash-a"), tmp("dupclash-b"), tmp("dupclash-c"), tmp("dupclash-dst"));
        fs::write(a.join("notes.txt"), "a").unwrap();
        fs::write(b.join("notes.txt"), "b").unwrap();
        fs::write(c.join("NOTES.TXT"), "c").unwrap();
        fs::write(a.join("ä.txt"), "a").unwrap();
        fs::write(b.join("Ä.txt"), "b").unwrap();
        fs::write(b.join("other.txt"), "b").unwrap();
        assert!(clashes(&[a.join("notes.txt"), b.join("notes.txt")], &dst), "same case duplicate");
        assert!(clashes(&[a.join("notes.txt"), c.join("NOTES.TXT")], &dst), "different case duplicate");
        assert!(clashes(&[a.join("ä.txt"), b.join("Ä.txt")], &dst), "Unicode case duplicate");
        assert!(!clashes(&[a.join("notes.txt"), b.join("other.txt")], &dst), "distinct names into empty folder");
        let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b), fs::remove_dir_all(&c), fs::remove_dir_all(&dst));
    }
}
