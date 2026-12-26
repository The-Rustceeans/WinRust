use super::*;
use super::local::{Listed, scan_dir, walkable, wide_path};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, OnceLock, atomic::{AtomicU32, AtomicU64, Ordering::{AcqRel, Acquire}}};

static DIRSIZE_GEN: AtomicU32 = AtomicU32::new(0);

pub(crate) fn dir_size_era() -> u32 { DIRSIZE_GEN.load(Relaxed) }

pub(crate) fn cancel_dir_sizes() { DIRSIZE_GEN.fetch_add(1, Relaxed); }

pub(crate) const AUTO_SIZE_MAX_DIRS: usize = 5_000;
pub(super) const MAX_QUEUED_CHUNKS: usize = 128;

pub(crate) fn should_auto_calc_folder_sizes(
    auto_on: bool,
    thumbs: bool,
    minimized: bool,
    searching: bool,
    can_calc: bool,
    drive_root: bool,
) -> bool {
    auto_on && !thumbs && !minimized && !searching && can_calc && !drive_root
}

pub(super) fn dir_count_within_limit(seen: &AtomicUsize, added: usize, max_dirs: Option<usize>) -> bool {
    let Some(max) = max_dirs else { return true };
    seen.fetch_add(added, Relaxed).saturating_add(added) <= max
}

pub(super) fn can_spill(pending_len: usize, idle: usize, queued_chunks: usize) -> bool {
    pending_len >= SPILL && idle > 0 && queued_chunks < MAX_QUEUED_CHUNKS
}

struct Work { time: u64, capped: bool, running: bool }
struct InFlight { era: u32, active: HashMap<String, Work> }

fn inflight() -> &'static Mutex<InFlight> {
    static ACTIVE: OnceLock<Mutex<InFlight>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(InFlight { era: 0, active: HashMap::new() }))
}

pub(super) fn claim_inflight(era: u32, name: &str, time: u64, capped: bool) -> bool {
    let Ok(mut st) = inflight().lock() else { return true };
    if st.era != era {
        st.era = era;
        st.active.clear();
    }
    match st.active.get(name) {
        Some(w) if w.time == time && (w.capped == capped || !w.capped) => return false,
        _ => {}
    }
    st.active.insert(name.to_owned(), Work { time, capped, running: true });
    true
}

pub(super) fn clear_inflight(era: u32, name: &str, time: u64, capped: bool) {
    let Ok(mut st) = inflight().lock() else { return };
    if st.era == era && st.active.get(name).is_some_and(|w| w.time == time && w.capped == capped) {
        st.active.remove(name);
    }
}

/// A capped scan that gave up remains blocked until F5. A live one gets
/// another pass if an edit arrived before it finished.
pub(crate) fn folder_size_running(era: u32, name: &str, time: u64) -> bool {
    inflight().try_lock().map_or(true, |s| s.era == era && s.active.get(name).is_some_and(|w| w.running && w.time == time))
}

pub(super) struct Flight { pub(super) era: u32, pub(super) name: String, pub(super) time: u64, pub(super) capped: bool }

impl Drop for Flight {
    fn drop(&mut self) {
        if !self.capped { clear_inflight(self.era, &self.name, self.time, false); }
        else if let Ok(mut s) = inflight().lock() && s.era == self.era
            && let Some(w) = s.active.get_mut(&self.name) && w.time == self.time && w.capped { w.running = false; }
    }
}

/// One folder row being counted: bytes found so far and how many walkers are still busy with a part of it.
struct Agg {
    flight: Flight,
    hw: usize,
    total: AtomicU64,
    remaining: AtomicUsize,
    dirs_seen: AtomicUsize,
    max_dirs: Option<usize>,
    aborted: AtomicBool,
}

/// The jobs of the folder-size walkers: one folder row to start, or a bundle of directories a busy walker handed over.
enum Job {
    Root { flight: Flight, hw: usize, dir: Arc<PathBuf>, max_dirs: Option<usize>, use_index: bool },
    Chunk { agg: Arc<Agg>, dirs: Vec<Vec<u16>> },
}

struct WorkQueue { roots: VecDeque<Job>, chunks: VecDeque<Job>, idle: usize }

struct Pool { q: Mutex<WorkQueue>, cv: Condvar }

/// A walker with this many directories in hand hands half of them to a free walker: one huge folder (Windows, WinSxS,
/// Program Files) is shared by all four, while a small folder finishes in one go.
pub(super) const SPILL: usize = 24;

/// Folder sizes found this session, by folder path: (the folder's write time ticks when it was walked, its bytes).
/// A tab or folder opened again shows the size at once; a folder whose write time moved is walked again.
static SIZES: OnceLock<Mutex<HashMap<PathBuf, (u64, u64)>>> = OnceLock::new();

fn sizes() -> &'static Mutex<HashMap<PathBuf, (u64, u64)>> {
    SIZES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Fills in the folder sizes found earlier this session for the folder rows of `dir` (before they are sorted).
pub(crate) fn fill_known_sizes(dir: &Path, rows: &mut [Row]) {
    let Ok(sizes) = sizes().lock() else { return };
    if sizes.is_empty() { return; }
    for r in rows.iter_mut().filter(|r| r.dir && !r.hdr && r.size == SIZE_UNKNOWN) {
        if let Some(&(then, bytes)) = sizes.get(&crate::exact::row_path(dir, &r.name)) {
            if then == r.time { r.size = bytes; }
        }
    }
}

/// Refresh counts the folders again: a folder's time says nothing about what changed deeper in it. Without automatic
/// sizes the ones asked for by hand stay.
pub(crate) fn forget_sizes() {
    if !auto_sizes_marker().exists() { return; }
    if let Ok(mut sizes) = sizes().lock() { sizes.clear(); }
    cancel_dir_sizes(); // a walk that gave up at its limit counts as under way until then
}

const MAX_KNOWN_SIZES: usize = 10_000;

/// Remembers a folder size that arrived from a walker, with the write time ticks the row was read with.
pub(crate) fn remember_size(path: &Path, time: u64, bytes: u64) {
    if time == 0 { return; } // no time on the row: nothing to check a later listing against
    if let Ok(mut sizes) = sizes().lock() {
        if sizes.len() >= MAX_KNOWN_SIZES && !sizes.contains_key(path) { sizes.clear(); }
        sizes.insert(path.to_path_buf(), (time, bytes));
    }
}

/// True when `dir` is a local folder where folder size walks make sense.
pub(crate) fn can_calc_folder_sizes(dir: &Path) -> bool {
    !desk() && !this_pc(dir) && !sh::is_portable(&dir.to_path_buf())
        && !dir.to_string_lossy().starts_with(r"\\") && zipx::split_zip(dir).is_none()
}

/// Fills the Size column of `items` `(name, time)` in `dir` with four background walkers.
/// `max_dirs` caps auto-walks so huge trees bail out blank instead of saturating disk I/O.
/// Shortcut: walks with FindFirstFileEx (no MFT, no cache); a spinning HDD is skipped so walking folders does
/// not saturate mechanical disks with recursive seeks.
pub(crate) fn folder_sizes(h: HWND, dir: PathBuf, items: Vec<(String, u64)>, max_dirs: Option<usize>) {
    // a running copy or delete job is using the disks: do not add folder-size walks on top of it
    if items.is_empty() || !can_calc_folder_sizes(&dir) || jobs::busy() { return; }
    static DIRSIZE_POOL: OnceLock<Arc<Pool>> = OnceLock::new();
    let pool = DIRSIZE_POOL.get_or_init(|| {
        let pool = Arc::new(Pool { q: Mutex::new(WorkQueue { roots: VecDeque::new(), chunks: VecDeque::new(), idle: 0 }), cv: Condvar::new() });
        for _ in 0..4 {
            let pool = pool.clone();
            std::thread::spawn(move || {
                use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
                loop {
                    let job = {
                        let Ok(mut q) = pool.q.lock() else { break };
                        loop {
                            if let Some(job) = q.chunks.pop_front().or_else(|| q.roots.pop_front()) {
                                break job;
                            }
                            q.idle += 1;
                            q = match pool.cv.wait(q) { Ok(g) => g, Err(_) => return };
                            q.idle = q.idle.saturating_sub(1);
                        }
                    };
                    let mut budget = 32;
                    match job {
                        Job::Root { flight, hw, dir, max_dirs, use_index } => {
                            if dir_size_era() != flight.era { continue; }
                            let folder = dir.join(&flight.name);
                            if use_index {
                                if !walkable(&folder) { continue; }
                                if let Some(size) = lookup_size(&folder) {
                                    if dir_size_era() != flight.era { continue; }
                                    post_size(flight.era, hw, &flight.name, flight.time, size);
                                    continue;
                                }
                            }
                            // Probing the volume can block. Keep it off the UI thread and skip HDDs before stat-ing subfolders.
                            if jobs::seek_penalty(&dir) { continue; }
                            if !use_index && !walkable(&folder) { continue; }
                            let era = flight.era;
                            let (bytes, subs) = match scan_dir(&wide_path(&folder), &mut budget, &|| dir_size_era() != era) {
                                Listed::Ok(bytes, subs) => (bytes, subs),
                                _ => continue,
                            };
                            let dirs_seen = AtomicUsize::new(1);
                            if !dir_count_within_limit(&dirs_seen, subs.len(), max_dirs) { continue; }
                            let agg = Arc::new(Agg { flight, hw, total: AtomicU64::new(bytes), remaining: AtomicUsize::new(1), dirs_seen, max_dirs, aborted: AtomicBool::new(false) });
                            walk(&pool, &agg, subs, &mut budget);
                        }
                        Job::Chunk { agg, dirs } => {
                            if dir_size_era() != agg.flight.era || agg.aborted.load(Acquire) { continue; }
                            walk(&pool, &agg, dirs, &mut budget);
                        }
                    }
                }
            });
        }
        pool
    });
    let dir = Arc::new(dir);
    let era = dir_size_era();
    let capped = max_dirs.is_some();
    let use_index = winrust_common::reg::get_dword(r"HKCU\Software\WinRust\Enhancements", "IndexSizes") == Some(1);
    let mut queued = Vec::new();
    for (name, time) in items {
        if claim_inflight(era, &name, time, capped) {
            queued.push(Job::Root { flight: Flight { era, name, time, capped }, hw: h as usize, dir: dir.clone(), max_dirs, use_index });
        }
    }
    if queued.is_empty() { return; }
    if let Ok(mut q) = pool.q.lock() {
        q.roots.extend(queued);
    }
    pool.cv.notify_all();
}

/// Walks the directories in `dirs` depth-first, spilling half only when another worker is idle and the chunk queue has room.
fn walk(pool: &Arc<Pool>, agg: &Arc<Agg>, mut dirs: Vec<Vec<u16>>, budget: &mut usize) {
    let stale = || dir_size_era() != agg.flight.era || agg.aborted.load(Acquire);
    let mut bytes = 0u64;
    while let Some(dir) = dirs.pop() {
        match scan_dir(&dir, budget, &stale) {
            Listed::Cancelled => return,
            Listed::Unreadable => {}
            Listed::Ok(n, subs) => {
                if !dir_count_within_limit(&agg.dirs_seen, subs.len(), agg.max_dirs) {
                    agg.aborted.store(true, std::sync::atomic::Ordering::Release);
                    return;
                }
                bytes = bytes.saturating_add(n);
                dirs.extend(subs);
                if dirs.len() >= SPILL {
                    let mut pushed = false;
                    if let Ok(mut q) = pool.q.lock() {
                        if can_spill(dirs.len(), q.idle, q.chunks.len()) {
                            let chunk: Vec<Vec<u16>> = dirs.drain(dirs.len() / 2..).collect();
                            agg.remaining.fetch_add(1, Relaxed);
                            q.chunks.push_back(Job::Chunk { agg: agg.clone(), dirs: chunk });
                            pushed = true;
                        }
                    }
                    if pushed { pool.cv.notify_one(); }
                }
            }
        }
    }
    if stale() { return; }
    agg.total.fetch_add(bytes, Relaxed);
    finish(agg);
}

fn finish(agg: &Agg) {
    if agg.remaining.fetch_sub(1, AcqRel) == 1 && !agg.aborted.load(Acquire) && dir_size_era() == agg.flight.era {
        post_size(agg.flight.era, agg.hw, &agg.flight.name, agg.flight.time, agg.total.load(Acquire));
    }
}

/// Hands a folder size to the UI thread (`WM_DIRSIZE`); the window frees the box. If the window is gone, free it here.
fn post_size(era: u32, hw: usize, name: &str, time: u64, bytes: u64) {
    // Completed automatic walks can be queued again for a descendant edit.
    clear_inflight(era, name, time, true);
    let _ = wm::DIRSIZE.post(hw as isize, (era, name.to_string(), time, bytes));
}

fn lookup_size(path: &std::path::Path) -> Option<u64> {
    let results = crate::everything::query(&format!("folder:wfn:\"{}\"", path.to_str()?), 1, true, 1)?;
    matching_size(path, results)
}

fn matching_size(path: &std::path::Path, results: crate::everything::Results) -> Option<u64> {
    if results.total != 1 || results.items.len() != 1 { return None; }
    let (found, size) = results.items.into_iter().next()?;
    if found != path { return None; }
    size
}

#[cfg(test)]
mod index_tests {
    use super::*;
    use std::{env, fs, time::Duration};
    #[test]
    fn port_index_rejects_missing_ambiguous_and_unrelated_results() {
        let path = std::path::Path::new(r"C:\target");
        let check = |total, found: &str, size| matching_size(path, crate::everything::Results {
            total, items: vec![(found.into(), size)],
        });
        assert_eq!(check(1, r"C:\target", Some(0)), Some(0));
        assert_eq!(check(1, r"C:\target", None), None);
        assert_eq!(check(2, r"C:\target", Some(11)), None);
        assert_eq!(check(1, r"C:\other", Some(11)), None);
    }
    #[test]
    #[ignore = "requires live Everything index"]
    fn port_live_index() {
        let root = env::temp_dir().join(format!("wr-index-тест {}", std::process::id()));
        let folder = root.join("child");
        let nested = folder.join("nested");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(&nested).unwrap();
        let file = nested.join("new.txt");
        fs::write(&file, b"newest").unwrap();
        let old = folder.join("old.txt");
        fs::write(&old, b"old").unwrap();
        let time = std::time::SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(&old).unwrap().set_modified(time - Duration::from_secs(100)).unwrap();
        fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
        let mut size = None;
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(300));
            size = lookup_size(&folder);
            if size == Some(9) { break; }
        }
        fs::remove_dir_all(root).unwrap();
        assert_eq!(size, Some(9));
    }
}
