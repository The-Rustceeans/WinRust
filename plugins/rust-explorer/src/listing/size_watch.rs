//! Deep writes normally leave the top-level folder's timestamp unchanged.
//! Watch the visible tree only while automatic sizes are enabled. Reuse the
//! existing capped walkers and the ordinary refresh tick to coalesce bursts.
mod changes;
use crate::*;
use std::{
    collections::HashSet, ffi::OsString, os::windows::ffi::OsStringExt,
    sync::{Arc, Mutex},
};

thread_local! {
    static WATCH: RefCell<Option<Arc<Watch>>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Dirty {
    names: HashSet<String>,
    all: bool,
}

impl Dirty {
    fn mark(&mut self, relative: &[u16]) {
        if self.all { return; }
        let Some(sep) = relative.iter().position(|&c| c == b'\\' as u16) else { return };
        // Creation, deletion or renaming of a direct child belongs to the
        // regular directory poll. Only changes inside a child affect its sum.
        if sep == 0 { return; }
        self.names.insert(exact::show_name(&OsString::from_wide(&relative[..sep])).to_lowercase());
        if self.names.len() > 4096 { self.overflow(); }
    }

    fn overflow(&mut self) { self.all = true; self.names.clear(); }
    fn matches(&self, name: &str) -> bool { self.all || self.names.contains(&name.to_lowercase()) }
}

struct Watch {
    era: u32,
    dir: PathBuf,
    dirty: Mutex<Dirty>,
}

impl Watch {
    fn changed(&self, path: &[u16]) {
        if let Ok(mut dirty) = self.dirty.lock() { dirty.mark(path); }
    }

    fn overflow(&self) {
        if let Ok(mut dirty) = self.dirty.lock() { dirty.overflow(); }
    }
}

fn current() -> Option<Arc<Watch>> {
    WATCH.with_borrow(|slot| slot.as_ref().filter(|w| w.era == dir_size_era()).cloned())
}

pub(super) fn start(h: HWND, dir: &Path) {
    if !dir.is_absolute() || super::poll::network_path(dir, ui::known_local_drive) != Some(false) { return; }
    if current().is_some() {
        calc_dir_folder_sizes(h, true, Some(AUTO_SIZE_MAX_DIRS));
        return;
    }
    if !ST.with_borrow(|st| st.rows.iter().chain(st.hidden.iter().flatten()).any(|row| row.dir && !row.hdr)) { return; }
    let era = dir_size_era();
    let watch = Arc::new(Watch { era, dir: dir.into(), dirty: Mutex::default() });
    WATCH.set(Some(watch.clone()));
    let hwnd = h as isize;
    if std::thread::Builder::new().name("folder size changes".into()).spawn(move || {
        // Arm before the initial walk so a write during that walk is seen.
        let ready = || {
            if dir_size_era() == era { unsafe { PostMessageW(hwnd as HWND, wm::WM_SIZE_WATCH, era as usize, 0); } }
        };
        if jobs::seek_penalty(&watch.dir) { return ready(); }
        changes::observe(&watch, ready, || dir_size_era() == era);
    }).is_err() { ready(h, era); }
}

pub(crate) fn ready(h: HWND, era: u32) {
    if era == dir_size_era() && !ui::searching() && !ST.with_borrow(|s| s.thumbs)
        && auto_sizes_marker().exists() {
        calc_dir_folder_sizes(h, true, Some(AUTO_SIZE_MAX_DIRS));
    }
}

pub(super) fn refresh(h: HWND, dir: &Path) {
    let Some(watch) = current() else { return };
    if watch.dir != dir || ST.with_borrow(|s| s.thumbs) { return; }
    let Ok(mut lock) = watch.dirty.try_lock() else { return };
    if !lock.all && lock.names.is_empty() { return; }
    let changed = std::mem::take(&mut *lock);
    drop(lock);
    if !auto_sizes_marker().exists() { cancel_dir_sizes(); return; }
    let mut later = Vec::new();
    let mut items = Vec::new();
    ST.with_borrow(|st| {
        for row in st.rows.iter().chain(st.hidden.iter().flatten()) {
            if !row.dir || row.hdr || !changed.matches(&row.name) { continue; }
            if folder_size_running(watch.era, &row.name, row.time) {
                later.push(row.name.to_lowercase());
            } else {
                items.push((row.name.clone(), row.time));
            }
        }
    });
    if !later.is_empty() && let Ok(mut lock) = watch.dirty.lock() { lock.names.extend(later); }
    if !items.is_empty() { folder_sizes(h, dir.into(), items, Some(AUTO_SIZE_MAX_DIRS)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_descendant_changes_invalidate_known_totals_and_bursts_coalesce() {
        let mut dirty = Dirty::default();
        for path in [r"résumé 音楽\file", r"Résumé 音楽\sub\other", "direct.txt", r"code\one"] {
            dirty.mark(&path.encode_utf16().collect::<Vec<_>>());
        }
        assert_eq!(dirty.names.len(), 2);
        assert!(dirty.matches("Résumé 音楽"));
        assert!(dirty.matches("Code"));
        assert!(!dirty.matches("code-old"));
        assert!(!dirty.matches("direct.txt"));
        dirty.overflow();
        assert!(dirty.matches("code-old"));
    }
}
