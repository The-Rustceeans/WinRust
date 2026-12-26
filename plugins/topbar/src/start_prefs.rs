//! topbar's live view of the shared Start menu preferences in `%APPDATA%\WinRust\start-menu.txt`.
//! The registered broadcast reloads at once; a modified-time/length check before each layout is the fallback for direct
//! file edits or a missed message.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use winrust_common::startmenu::{self, StartLayout, StartPrefs};

type Stamp = Option<(std::time::SystemTime, u64)>;
static STATE: Mutex<Option<(Stamp, StartPrefs)>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);

fn stamp() -> Stamp {
    let p = startmenu::path()?;
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Cached preferences, reread when the file changed on disk.
pub(crate) fn current() -> StartPrefs {
    let now = stamp();
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached, prefs)) = state.as_ref() {
        if *cached == now { return *prefs; }
    }
    let prefs = startmenu::load();
    *state = Some((now, prefs));
    GENERATION.fetch_add(1, Relaxed);
    prefs
}

/// Forces a fresh read after the private broadcast from rust-settings.
pub(crate) fn reload() -> StartPrefs {
    let prefs = startmenu::load();
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *state = Some((stamp(), prefs));
    GENERATION.fetch_add(1, Relaxed);
    prefs
}

pub(crate) fn generation() -> u64 { GENERATION.load(Relaxed) }

/// The old topbar-only grid toggle now writes the shared typed preference. Returns true when it was persisted.
pub(crate) fn set_grid(grid: bool) -> bool {
    let mut prefs = startmenu::load();
    prefs.layout = if grid { StartLayout::Grid } else { StartLayout::List };
    if !startmenu::save(prefs) { return false; }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *state = Some((stamp(), prefs));
    GENERATION.fetch_add(1, Relaxed);
    startmenu::broadcast();
    true
}

pub(crate) fn grid() -> bool { current().layout == StartLayout::Grid }
