//! rust-explorer: the icons of the file list. Both per-file disk icons (programs, shortcuts, customized folders)
//! and unseen file-extension type icons are read on background threads so painting never blocks the UI thread;
//! rows show the cached type icon (or generic folder/file icon until resolved) immediately.

use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, OnceLock};

pub(super) const WM_ICON: u32 = WM_APP + 15; // worker -> window: wp = Box<Found>
/// `Row.icon` of a row whose icon the worker is reading (-1 = nobody asked yet).
pub(super) const ICON_ASKED: i32 = -2;

/// Generation for `BY_TYPE`: bumped only on explicit refresh or shell setting change, not on every folder navigation.
static TYPE_GEN: AtomicU32 = AtomicU32::new(0);

/// One row's per-file icon resolved from disk.
pub(super) struct FoundRow { era: u32, dir: PathBuf, i: usize, name: String, is_dir: bool, icon: i32 }

/// Worker result posted via `WM_ICON`.
pub(super) enum Found {
    Row(FoundRow),
    Type { epoch: u32, key: String, icon: i32 },
}

enum Ask {
    Type { epoch: u32, hwnd: isize, key: String },
    Row { era: u32, hwnd: isize, dir: PathBuf, i: usize, name: String, is_dir: bool },
}

thread_local! {
    static BY_TYPE: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new()); // ".txt" -> icon, "\\" -> folder, "" -> plain file
    static TYPE_ASKED: RefCell<HashSet<String>> = RefCell::new(HashSet::new()); // extensions already queued on workers
    static BEFORE: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new()); // the folder's icons before a reload, by row name
}

/// The part of a file name its type icon depends on, as the shell sees it: ".gitignore" is all extension.
fn suffix(name: &str) -> String {
    let file = name.rsplit('\\').next().unwrap_or(name);
    file.rfind('.').map_or_else(String::new, |i| file[i..].to_lowercase())
}

/// True when `name`'s extension matches `key` (already lowercased with leading dot), without allocating for ASCII names.
fn has_suffix(name: &str, key: &str) -> bool {
    let file = name.rsplit('\\').next().unwrap_or(name);
    match file.rfind('.') {
        Some(i) => {
            let ext = &file[i..];
            if ext.is_ascii() && key.is_ascii() { ext.eq_ignore_ascii_case(key) } else { ext.to_lowercase() == key }
        }
        None => key.is_empty(),
    }
}

/// Whether the icon may differ from the general one of its type, so that the disk has to be asked.
fn needs_disk(name: &str, is_dir: bool) -> bool {
    is_dir || own_icon_type(suffix(name).trim_start_matches('.'))
}

/// The plain folder (`"\\"`) or generic file (`""`) system icon, cached once until `refresh_types()`.
fn base_icon(is_dir: bool) -> i32 {
    let key = if is_dir { "\\" } else { "" };
    if let Some(i) = BY_TYPE.with_borrow(|m| m.get(key).copied()) { return i; }
    let icon = general_icon("x", is_dir);
    BY_TYPE.with_borrow_mut(|m| m.insert(key.to_string(), icon));
    icon
}

/// Cache-only lookup of the plain folder or generic file system icon (never calls `SHGetFileInfoW`).
pub(crate) fn cached_base_icon(is_dir: bool) -> Option<i32> {
    let key = if is_dir { "\\" } else { "" };
    BY_TYPE.with_borrow(|m| m.get(key).copied())
}

/// Cache-only lookup of the icon currently standing in for `(name, is_dir)` (never calls `SHGetFileInfoW`).
pub(crate) fn cached_fallback(name: &str, is_dir: bool) -> Option<i32> {
    if let Some(i) = BEFORE.with_borrow(|m| m.get(name).copied()) { return Some(i); }
    let key = if is_dir { "\\".to_string() } else { suffix(name) };
    BY_TYPE.with_borrow(|m| m.get(&key).copied().or_else(|| m.get(if is_dir { "\\" } else { "" }).copied()))
}

/// Non-blocking type icon lookup: returns `(sys_icon, exact)`. Unseen extensions return the generic file icon
/// immediately and resolve asynchronously on `rowicons` workers (deduplicated per extension).
fn type_icon_async(h: HWND, name: &str, is_dir: bool) -> (i32, bool) {
    if is_dir { return (base_icon(true), true); }
    let key = suffix(name);
    if key.is_empty() { return (base_icon(false), true); }
    if let Some(i) = BY_TYPE.with_borrow(|m| m.get(&key).copied()) { return (i, true); }
    if !h.is_null() {
        let newly_asked = TYPE_ASKED.with_borrow_mut(|s| s.insert(key.clone()));
        if newly_asked && !ask(Ask::Type { epoch: TYPE_GEN.load(Relaxed), hwnd: h as isize, key: key.clone() }) {
            TYPE_ASKED.with_borrow_mut(|s| { s.remove(&key); });
            let icon = general_icon(&format!("x{key}"), false);
            BY_TYPE.with_borrow_mut(|m| m.insert(key, icon));
            return (icon, true);
        }
        return (base_icon(false), false);
    }
    let icon = general_icon(&format!("x{key}"), false);
    BY_TYPE.with_borrow_mut(|m| m.insert(key, icon));
    (icon, true)
}

/// What to draw for row `i` (its icon is not known yet) right now. Call without ST borrowed (#722).
pub(super) fn icon_soon(h: HWND, dir: &Path, i: usize, name: &str, is_dir: bool) -> i32 {
    let (general, exact) = type_icon_async(h, name, is_dir);
    if !needs_disk(name, is_dir) {
        if exact { store_row_icon(dir, i, name, is_dir, general); }
        return general;
    }
    // asked once: the row is marked, and unmarked by forget_asked when the rows are replaced
    if mark_asked(dir, i, name) && !ask(Ask::Row { era: wm::LISTING.current(), hwnd: h as isize, dir: dir.to_path_buf(), i, name: name.to_string(), is_dir }) {
        let icon = icon_of(&dir.join(name), is_dir); // no worker or null hwnd
        store_row_icon(dir, i, name, is_dir, icon);
        return icon;
    }
    BEFORE.with_borrow(|m| m.get(name).copied()).unwrap_or(general)
}

fn mark_asked(dir: &Path, i: usize, name: &str) -> bool {
    ST.with(|c| c.try_borrow_mut().is_ok_and(|mut st| {
        if st.dir != dir { return false; }
        st.rows.get_mut(i).filter(|r| r.name == name && r.icon == -1).map(|r| r.icon = ICON_ASKED).is_some()
    }))
}

/// How many icons are read at once: a program on a slow or sleeping disk must not hold up the others.
const READERS: usize = 3;

/// The icons to read. Unseen type lookups come first (one lookup serves every file of that extension),
/// then per-file disk icons LIFO (the rows drawn last — currently in view — go first).
struct Stack {
    types: Vec<Ask>,
    rows: Vec<Ask>,
}

struct WorkQueue {
    inner: Mutex<Stack>,
    more: Condvar,
}

impl WorkQueue {
    const fn new() -> Self {
        Self { inner: Mutex::new(Stack { types: Vec::new(), rows: Vec::new() }), more: Condvar::new() }
    }

    fn push(&self, a: Ask) {
        let mut s = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match a {
            Ask::Type { .. } => s.types.push(a),
            Ask::Row { .. } => s.rows.push(a),
        }
        self.more.notify_one();
    }

    /// The next live work item; drops stale type generations and older listing eras.
    fn next(&self, now: impl Fn() -> u32, type_gen: impl Fn() -> u32) -> Ask {
        let mut s = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            while let Some(a) = s.types.pop() {
                if matches!(a, Ask::Type { epoch, .. } if epoch == type_gen()) { return a; }
            }
            while let Some(a) = s.rows.pop() {
                if matches!(a, Ask::Row { era, .. } if era == now()) { return a; }
            }
            s = self.more.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// False: null window or no worker thread could be started.
fn ask(a: Ask) -> bool {
    let hwnd = match &a { Ask::Type { hwnd, .. } | Ask::Row { hwnd, .. } => *hwnd };
    if hwnd == 0 { return false; }
    static WORK: WorkQueue = WorkQueue::new();
    static READING: OnceLock<bool> = OnceLock::new();
    let reading = *READING.get_or_init(|| (0..READERS).filter(|_| std::thread::Builder::new().spawn(|| unsafe {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        loop {
            match WORK.next(|| wm::LISTING.current(), || TYPE_GEN.load(Relaxed)) {
                Ask::Type { epoch, hwnd, key } => {
                    let icon = general_icon(&format!("x{key}"), false);
                    if epoch == TYPE_GEN.load(Relaxed) {
                        let found = Box::into_raw(Box::new(Found::Type { epoch, key, icon }));
                        if PostMessageW(hwnd as HWND, WM_ICON, found as usize, 0) == 0 { drop(Box::from_raw(found)); }
                    }
                }
                Ask::Row { era, hwnd, dir, i, name, is_dir } => {
                    let icon = icon_of(&dir.join(&name), is_dir);
                    if wm::LISTING.is_live(era) {
                        let found = Box::into_raw(Box::new(Found::Row(FoundRow { era, dir, i, name, is_dir, icon })));
                        if PostMessageW(hwnd as HWND, WM_ICON, found as usize, 0) == 0 { drop(Box::from_raw(found)); }
                    }
                }
            }
        }
    }).is_ok()).count() > 0);
    if reading { WORK.push(a); }
    reading
}

/// Puts an icon the worker read on its row; returns the row to repaint. Folding a date group moves rows without a new
/// listing, so a row that is not where it was is looked up by name, also among the folded ones.
fn place(st: &mut State, f: &FoundRow) -> Option<usize> {
    if st.dir != f.dir { return None; }
    let is = |r: &Row| !r.hdr && r.dir == f.is_dir && r.name == f.name;
    let at = if st.rows.get(f.i).is_some_and(is) { Some(f.i) } else { st.rows.iter().position(is) };
    let row = match at { Some(i) => &mut st.rows[i], None => st.hidden.iter_mut().flatten().find(|r| is(r))? };
    if row.icon < 0 { row.icon = f.icon; }
    at
}

/// Applies a resolved file-extension type icon to matching rows and returns row indices that need repainting.
fn apply_type_icon(st: &mut State, key: &str, icon: i32, base: i32, before: &HashMap<String, i32>) -> Vec<usize> {
    let thumbs_active = st.thumbs && !viewmode::compact_icon() && !icons_only::on();
    let mut dirty = Vec::new();
    for (i, r) in st.rows.iter_mut().enumerate() {
        if r.hdr || r.dir || !has_suffix(&r.name, key) { continue; }
        let disk = needs_disk(&r.name, false);
        if !disk && r.icon < 0 {
            r.icon = icon;
        }
        if icon == base || (thumbs_active && r.thumb >= 0) { continue; }
        let uses_type = (!disk && r.icon == icon) || (disk && r.icon < 0 && !before.contains_key(&r.name));
        if uses_type { dirty.push(i); }
    }
    for r in st.hidden.iter_mut().flatten() {
        if !r.hdr && !r.dir && !needs_disk(&r.name, false) && r.icon < 0 && has_suffix(&r.name, key) {
            r.icon = icon;
        }
    }
    dirty
}

/// WM_ICON.
pub(super) unsafe fn on_found(wp: WPARAM) {
    match *unsafe { Box::from_raw(wp as *mut Found) } {
        Found::Type { epoch, key, icon } => {
            if epoch != TYPE_GEN.load(Relaxed) { return; }
            TYPE_ASKED.with_borrow_mut(|s| { s.remove(&key); });
            BY_TYPE.with_borrow_mut(|m| { m.insert(key.clone(), icon); });
            let base = cached_base_icon(false).unwrap_or(-1);
            let (list, dirty) = ST.with_borrow_mut(|st| {
                let dirty = BEFORE.with_borrow(|before| apply_type_icon(st, &key, icon, base, before));
                (st.list, dirty)
            });
            unsafe { listing::pictures::redraw_rows(list, &dirty); }
        }
        Found::Row(f) => {
            if !wm::LISTING.is_live(f.era) { return; }
            let (list, at, thumb_shown) = ST.with_borrow_mut(|st| {
                let at = place(st, &f);
                let thumb_shown = st.thumbs && !viewmode::compact_icon() && !icons_only::on() && at.is_some_and(|i| st.rows[i].thumb >= 0);
                (st.list, at, thumb_shown)
            });
            if thumb_shown { return; }
            let shown = cached_fallback(&f.name, f.is_dir).unwrap_or(-1);
            if let Some(i) = at.filter(|_| shown != f.icon) { put(list, LVM_REDRAWITEMS, i, i as isize); }
        }
    }
}

/// Drops cached extension icons so newly changed file associations are picked up (F5 refresh / setting change).
pub(super) fn refresh_types() {
    TYPE_GEN.fetch_add(1, Relaxed);
    BY_TYPE.with_borrow_mut(HashMap::clear);
    TYPE_ASKED.with_borrow_mut(HashSet::clear);
}

/// The rows are about to be replaced: a reload of the same folder shows the icons it had until they are read again.
/// `BY_TYPE` stays cached across folder navigations (refreshed on F5 or shell setting changes).
pub(super) fn before_load(same: bool) {
    let old = BEFORE.take();
    if same { BEFORE.set(ST.with_borrow(|st| icons_by_name(st, &old))); }
}

fn icons_by_name(st: &State, old: &HashMap<String, i32>) -> HashMap<String, i32> {
    st.rows.iter().chain(st.hidden.iter().flatten()).filter(|r| !r.hdr && needs_disk(&r.name, r.dir))
        .filter_map(|r| Some((r.name.clone(), if r.icon >= 0 { r.icon } else { *old.get(&r.name)? }))).collect()
}

/// GEN moved on, so the worker drops what it was asked: rows still waiting are asked for again when they are drawn.
pub(super) fn forget_asked() {
    ST.with_borrow_mut(|st| {
        let State { rows, hidden, .. } = st;
        rows.iter_mut().chain(hidden.iter_mut().flatten()).filter(|r| r.icon == ICON_ASKED).for_each(|r| r.icon = -1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_named(name: &str, icon: i32) -> Row { Row { display_date: None, name: name.into(), dir: false, size: 0, time: 0, icon, thumb: -2, hdr: false, grp: -1 } }
    fn found(dir: &str, i: usize, name: &str) -> FoundRow { FoundRow { era: 0, dir: dir.into(), i, name: name.into(), is_dir: false, icon: 7 } }

    #[test]
    fn only_types_with_their_own_icon_need_the_disk() {
        assert!(needs_disk("setup.EXE", false) && needs_disk("a.lnk", false) && needs_disk("folder", true));
        assert!(!needs_disk("a.txt", false) && !needs_disk("exe", false) && !needs_disk("a.exe.txt", false));
        assert_eq!(suffix(r"C:\a.b\README"), "");
        assert_eq!(suffix(".gitignore"), ".gitignore");
        assert!(has_suffix("Report.PDF", ".pdf") && has_suffix(r"C:\dir\.gitignore", ".gitignore"));
        assert!(has_suffix(r"C:\a.b\README", "") && !has_suffix("report.txt", ".pdf"));
    }

    #[test]
    fn before_load_keeps_type_cache_until_explicit_refresh() {
        refresh_types();
        BY_TYPE.with_borrow_mut(|m| { m.insert(".custom".into(), 99); });
        before_load(false);
        assert_eq!(BY_TYPE.with_borrow(|m| m.get(".custom").copied()), Some(99));
        refresh_types();
        assert_eq!(BY_TYPE.with_borrow(|m| m.get(".custom").copied()), None);
    }

    #[test]
    fn type_lookups_run_before_rows_and_stale_items_are_dropped() {
        let q = WorkQueue::new();
        for (era, i) in [(2, 0), (2, 1), (1, 2), (2, 3), (1, 4)] {
            q.push(Ask::Row { era, hwnd: 1, dir: PathBuf::new(), i, name: String::new(), is_dir: false });
        }
        q.push(Ask::Type { epoch: 4, hwnd: 1, key: ".old".into() });
        q.push(Ask::Type { epoch: 5, hwnd: 1, key: ".pdf".into() });
        match q.next(|| 2, || 5) {
            Ask::Type { key, .. } => assert_eq!(key, ".pdf"),
            _ => panic!("expected live type lookup first"),
        }
        let rows: Vec<usize> = (0..3).map(|_| match q.next(|| 2, || 5) {
            Ask::Row { i, .. } => i,
            _ => panic!("expected row lookup"),
        }).collect();
        assert_eq!(rows, [3, 1, 0]);
    }

    #[test]
    fn a_found_icon_follows_its_row() {
        let cell = sample_state(r"C:\D", &["a.exe", "b.exe"]);
        let st = &mut *cell.borrow_mut();
        st.rows.iter_mut().for_each(|r| r.icon = ICON_ASKED);
        assert_eq!(place(st, &found(r"C:\Other", 0, "a.exe")), None, "another folder");
        assert_eq!(place(st, &found(r"C:\D", 0, "gone.exe")), None);
        assert_eq!(st.rows[0].icon, ICON_ASKED);
        assert_eq!(place(st, &found(r"C:\D", 0, "b.exe")), Some(1), "rows moved");
        assert_eq!(st.rows[1].icon, 7);
        st.hidden = vec![vec![], vec![row_named("c.exe", ICON_ASKED)]];
        assert_eq!(place(st, &found(r"C:\D", 0, "c.exe")), None, "folded: nothing to repaint");
        assert_eq!(st.hidden[1][0].icon, 7);
    }

    #[test]
    fn a_type_icon_updates_matching_rows_and_skips_rows_with_ready_thumbnails() {
        let _off = icons_only::force_for_test(false);
        let cell = sample_state(r"C:\D", &["a.pdf", "b.PDF", "c.txt", "d.pdf"]);
        let st = &mut *cell.borrow_mut();
        st.thumbs = true;
        st.rows[3].thumb = 5; // real thumbnail already shown
        st.hidden = vec![vec![row_named("folded.pdf", -1)]];
        let dirty = apply_type_icon(st, ".pdf", 42, 1, &HashMap::new());
        assert_eq!(dirty, [0, 1]);
        assert_eq!(st.rows[0].icon, 42);
        assert_eq!(st.rows[1].icon, 42);
        assert_eq!(st.rows[2].icon, -1);
        assert_eq!(st.rows[3].icon, 42);
        assert_eq!(st.hidden[0][0].icon, 42);
    }

    #[test]
    fn a_reload_remembers_the_icons_it_had() {
        let cell = sample_state(r"C:\D", &[]);
        let st = &mut *cell.borrow_mut();
        st.rows = vec![row_named("a.exe", 5), row_named("b.exe", ICON_ASKED), row_named("new.exe", -1), row_named("c.txt", 9)];
        let old = HashMap::from([("b.exe".to_string(), 6), ("deleted.exe".to_string(), 8)]);
        assert_eq!(icons_by_name(st, &old), HashMap::from([("a.exe".to_string(), 5), ("b.exe".to_string(), 6)]));
    }
}
