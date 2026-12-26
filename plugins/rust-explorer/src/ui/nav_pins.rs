#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::{Cell, RefCell};
use std::path::Path;

// ---------- navigation pane (left): quick access folders and the drives, like Explorer's ----------

pub const NAV_W: i32 = 232;
pub(crate) const NAV_MIN_W: i32 = 140;
pub(crate) const NAV_MAX_W: i32 = 480;
pub(crate) const NAV_GRIP: i32 = 6; // right-edge drag zone in DIP
pub(crate) const NAV_ROW: i32 = 34;
pub(crate) const NAV_HEAD: i32 = 32;

pub(crate) fn clamp_nav_w(dip: i32, cw: i32, scale: f32) -> i32 {
    let max_for_win = if scale > 0.0 { ((cw as f32 / scale).round() as i32 - 320).clamp(NAV_MIN_W, NAV_MAX_W) } else { NAV_MAX_W };
    dip.clamp(NAV_MIN_W, max_for_win)
}

#[derive(PartialEq)]
pub(crate) struct NavItem { pub(crate) title: String, pub(crate) path: PathBuf, pub(crate) glyph: &'static str, pub(crate) cap: Option<(u64, u64)>, pub(crate) sec: Option<Section> } // empty path = section heading (`sec` says which); cap = (free, total) bytes of a drive

pub(crate) const NAV_DRIVE: i32 = 52; // a drive row also shows how full it is

pub(crate) fn nav_h(it: &NavItem) -> i32 {
    let spacing = compact::cur();
    sc(if it.path.as_os_str().is_empty() { spacing.nav_head } else if it.cap.is_some() { spacing.nav_drive } else { spacing.nav_row })
}

thread_local! {
    pub(crate) static NAV: RefCell<Vec<NavItem>> = const { RefCell::new(Vec::new()) };
    pub(crate) static NAVWND: Cell<isize> = const { Cell::new(0) };
    pub(crate) static NAVHOT: Cell<i32> = const { Cell::new(-1) };
    pub(crate) static NAVPINHOT: Cell<bool> = const { Cell::new(false) }; // a folder is dragged over the pane: light "Quick access"
    pub(crate) static NAVSCROLL: Cell<i32> = const { Cell::new(0) }; // px the pane is scrolled down (many drives, #326)
    pub(crate) static KNOWN_FOLDERS: std::cell::OnceCell<Vec<pins::KnownFolder>> = const { std::cell::OnceCell::new() };
    pub(crate) static PIN_COUNT: Cell<usize> = const { Cell::new(0) };
    pub(crate) static NAVDRAG: Cell<Option<(usize, i32, bool)>> = const { Cell::new(None) }; // a pin pressed: (its row, y at the press, being dragged)
    pub(crate) static NAVGAP: Cell<Option<usize>> = const { Cell::new(None) }; // the gap between pins a dragged one would land in
    pub(crate) static NAV_W_CUR: Cell<i32> = const { Cell::new(-1) };
    pub(crate) static NAV_W_VIS: Cell<f32> = const { Cell::new(-1.0) };
    pub(crate) static NAV_ANIM_ON: Cell<bool> = const { Cell::new(false) };
    pub(crate) static NAV_ANIM_T: Cell<u64> = const { Cell::new(0) };
    pub(crate) static NAV_LAST_NW: Cell<i32> = const { Cell::new(-1) };
    pub(crate) static NAV_LAST_DW: Cell<i32> = const { Cell::new(-1) };
    pub(crate) static NAV_DRAG: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // (screen x at drag start, nav width px at drag start)
    pub(crate) static NAV_GRIP_HOT: Cell<bool> = const { Cell::new(false) };
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(uPeriod: u32) -> u32;
    fn timeEndPeriod(uPeriod: u32) -> u32;
}

/// Raises the timer resolution while a drag runs, so its 8 ms layout timer ticks smoothly; pair every call with `false`.
pub(crate) unsafe fn timer_precise(on: bool) {
    if on { timeBeginPeriod(1); } else { timeEndPeriod(1); }
}

pub(crate) fn nav_w_cur() -> i32 {
    let w = NAV_W_CUR.get();
    if w >= 0 { return w; }
    let loaded = places::load_nav_w().unwrap_or(NAV_W).clamp(NAV_MIN_W, NAV_MAX_W);
    NAV_W_CUR.set(loaded);
    loaded
}

pub(crate) fn nav_w_vis() -> f32 {
    let v = NAV_W_VIS.get();
    if v >= 0.0 { return v; }
    let init = nav_w_cur() as f32;
    NAV_W_VIS.set(init);
    init
}

pub(crate) unsafe fn nav_on_grip(h: HWND, x: i32) -> bool {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    cr.right > 0 && x >= cr.right - sc(NAV_GRIP)
}

/// The Home row: its menu offers "Show OneDrive in Quick access" while that row is hidden.
pub const HOME_ROW: usize = 1;
pub(crate) const FIRST_PIN: usize = HOME_ROW + 1; // after the Quick access heading and Home
/// The fixed OneDrive row's glyph; pinned rows never use it, so it tells that row apart from a pin of the same folder.
pub(crate) const ONEDRIVE_GLYPH: &str = "\u{E753}";

pub(crate) fn is_pin(i: usize) -> bool {
    (FIRST_PIN..FIRST_PIN + PIN_COUNT.get()).contains(&i)
}

/// The contiguous range of visible "Favorites" rows in `NAV`, if any.
pub(crate) fn fav_range() -> Option<std::ops::Range<usize>> {
    NAV.with_borrow(|n| {
        let start = n.iter().position(|it| it.glyph == FAVORITE_GLYPH)?;
        let count = n[start..].iter().take_while(|it| it.glyph == FAVORITE_GLYPH).count();
        Some(start..start + count)
    })
}

/// The reorderable section (Quick access pins or Favorites) that row `i` belongs to when it has at least two items.
pub(crate) fn drag_range(i: usize) -> Option<std::ops::Range<usize>> {
    if is_pin(i) && PIN_COUNT.get() > 1 { return Some(FIRST_PIN..FIRST_PIN + PIN_COUNT.get()); }
    fav_range().filter(|r| r.len() > 1 && r.contains(&i))
}

/// The rows were read again (another window changed the pins, a drive came or went): a drag's row index means nothing now.
pub(crate) fn cancel_nav_drag() {
    if NAVDRAG.take().is_some() {
        NAVGAP.set(None);
        unsafe { ReleaseCapture() };
    }
}

/// Finishes a press or drag of a pin or favorite in the left pane: opens it on click, or reorders it into the chosen gap.
pub(crate) unsafe fn finish_nav_drag(h: HWND, x: i32, y: i32, i: usize, moving: bool) {
    let gap = NAVGAP.take().filter(|_| in_pane(h, x));
    ReleaseCapture();
    InvalidateRect(h, ptr::null(), 0);
    if !moving {
        // a click: the pin or favorite opens, as other rows do on the press
        if nav_hit(y) == Some(i) { PostMessageW(GetParent(h), crate::wm::WM_UI, 20, i as isize); }
    } else if let (Some(gap), Some(sec), Some(path)) = (gap, drag_range(i), nav_path(i)) {
        let (from, to) = (i - sec.start, pins::drop_place(i - sec.start, gap));
        if to != from {
            if is_pin(i) { crate::move_pin(GetParent(h), &path, to); }
            else { labels::move_item(GetParent(h), &path, to); }
        }
    }
}

/// `x` (client) is over the pane: a pin let go elsewhere goes back where it was.
pub(crate) unsafe fn in_pane(h: HWND, x: i32) -> bool {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    x >= 0 && x < cr.right
}

/// The gap inside `range` nearest to height `y`: 0 above its first row, `range.len()` below its last.
pub(crate) fn drag_gap(y: i32, range: std::ops::Range<usize>) -> usize {
    let mut top = sc(8) - NAVSCROLL.get();
    NAV.with_borrow(|n| {
        let mut gap = 0;
        for (i, it) in n.iter().enumerate().take(range.end) {
            let hgt = nav_h(it);
            if range.contains(&i) && y >= top + hgt / 2 { gap += 1; }
            top += hgt;
        }
        gap
    })
}

pub(crate) fn pin_rows() -> Vec<NavItem> {
    KNOWN_FOLDERS.with(|cell| {
        let folders = cell.get_or_init(pins::known_folders);
        pins::load(folders).into_iter().map(|path| {
            let glyph = match folders.iter().find(|f| pins::same_path(&f.path, &path)) {
                Some(f) => f.glyph,
                None => if path.to_string_lossy().starts_with(r"\\") { "\u{E8CE}" } else { "\u{E718}" },
            };
            NavItem { title: pins::title(&path, folders), path, glyph, cap: None, sec: None }
        }).collect()
    })
}

pub fn pin_action(path: &Path) -> Option<pins::Action> {
    KNOWN_FOLDERS.with(|cell| {
        let folders = cell.get_or_init(pins::known_folders);
        pins::Action::for_path(path, &pins::load(folders))
    })
}

pub fn save_pin(path: &Path, action: pins::Action) -> std::io::Result<()> {
    KNOWN_FOLDERS.with(|cell| pins::edit(path, action, cell.get_or_init(pins::known_folders)))
}

pub fn save_pin_place(path: &Path, to: usize) -> std::io::Result<()> {
    KNOWN_FOLDERS.with(|cell| pins::move_to(path, to, cell.get_or_init(pins::known_folders)))
}

/// The OneDrive folder, when OneDrive is set up for this user.
pub fn onedrive() -> Option<PathBuf> { env::var_os("OneDrive").map(PathBuf::from).filter(|p| p.is_dir()) }

/// "Hide from Quick access" on the OneDrive row is a marker file, shared by every window and kept across restarts.
pub(crate) fn onedrive_marker() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"WinRust\quick-access-onedrive-hidden.txt")
}
pub fn onedrive_hidden() -> bool { onedrive_marker().exists() }

/// Hides or shows the OneDrive row in this window. The caller broadcasts pins::changed_msg so that other windows follow
/// (they also check when activated).
pub fn set_onedrive_hidden(hide: bool) -> std::io::Result<()> {
    let m = onedrive_marker();
    if hide {
        if let Some(d) = m.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(&m, "hidden\r\n")?;
    } else if m.exists() {
        std::fs::remove_file(&m)?;
    }
    nav_refresh();
    Ok(())
}

/// Update pins without rescanning the drives and portable devices.
pub fn nav_refresh_pins() {
    if NAVWND.get() == 0 { return; }
    if labels::reload() {
        nav_refresh();
        let tabs = ST.with_borrow(|st| st.tab);
        if !tabs.is_null() { unsafe { InvalidateRect(tabs, ptr::null(), 0); } }
        return;
    }
    if section_folded(Section::Quick) { return; } // the Quick access rows are hidden: nothing in them shows, hides or moves
    // another window hid or showed the OneDrive row: rebuild the pane (only the fixed row counts, not a pin of that folder);
    // so does Windows' switch for recent items
    let (shown, files) = NAV.with_borrow(|nav| (nav.iter().any(|x| x.glyph == ONEDRIVE_GLYPH), nav.iter().any(|x| x.path.as_os_str() == RECENT)));
    if shown != (onedrive().is_some() && !onedrive_hidden()) || files != recent_allowed() { nav_refresh(); return; }
    let rows = pin_rows();
    let changed = NAV.with_borrow_mut(|nav| {
        let range = FIRST_PIN..FIRST_PIN + PIN_COUNT.get();
        let Some(old) = nav.get(range.clone()) else { return false; };
        if old == rows { return false; }
        PIN_COUNT.set(rows.len());
        nav.splice(range, rows);
        true
    });
    if changed {
        cancel_nav_drag();
        NAVHOT.set(-1);
        unsafe { nav_scroll(NAVWND.get() as HWND, 0); }
        nav_dirty();
    }
}

/// Reads the drives again: one was plugged in or removed (#186).
pub fn nav_refresh() {
    let h = NAVWND.get() as HWND;
    if !h.is_null() { cancel_nav_drag(); nav_init(h); nav_dirty(); }
}

pub fn nav_window() -> isize { NAVWND.get() }

/// The pane's item at height `y` and the folder it opens (for a drop onto it).
pub fn nav_at(y: i32) -> Option<(usize, PathBuf)> { nav_hit(y).and_then(|i| nav_path(i).map(|p| (i, p))) }

/// A folder dropped on an empty part of the pane (the Quick access heading, the space around the items) is pinned there.
pub fn nav_pin_zone(y: i32) -> bool {
    y >= 0 && match nav_row_at(y) {
        None => true,
        Some(i) => NAV.with_borrow(|n| n.get(i).is_some_and(|it| it.sec == Some(Section::Quick))),
    }
}

/// Lights the Quick access heading while a folder is dragged over the pane.
pub fn nav_pin_hot(on: bool) {
    if NAVPINHOT.replace(on) != on { nav_dirty(); }
}

/// Lights the item a drag is over (-1: none).
pub fn nav_hot(i: i32) {
    if NAVHOT.replace(i) != i { nav_dirty(); }
}
