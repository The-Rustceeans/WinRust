//! The desktop's own logic: icons stay where the user puts them (positions saved per name), dropping one onto a folder
//! icon moves it into the folder, and a host window for Wallpaper Engine (it draws behind the icons).
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet}};

pub const SPAWN_WORKERW: u32 = 0x052C; // what wallpaper apps send to "Progman" to get a window behind the icons

/// The view style of the desktop's icon list. It must not scroll: a list smaller than its icons (it is filled at 0x0, and a
/// monitor can be unplugged) would scroll to the first of them and stay there when it grows, so every icon would be drawn
/// that far up and left of its cell.
pub const LIST_VIEW: u32 = LVS_ICON | LVS_NOSCROLL | WS_CLIPCHILDREN;

struct DragItem {
    cell: (i32, i32),
    icon: (i32, i32),
    sys_idx: i32,
    link: bool,
}

struct DragPreview {
    grid: Grid,
    items: Vec<DragItem>,
    taken: HashSet<(i32, i32)>,
}

thread_local! {
    static DRAG_FROM: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // our own icon drag: where it started (list coords)
    static DROP_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // ...and where it was dropped (screen coords)
    static PREVIEW: RefCell<Option<DragPreview>> = const { RefCell::new(None) };
}

pub fn pos_file() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"rust-explorer\desktop-icons.txt")
}

/// Saved icon positions: name -> (x, y), from the top left of the primary monitor's icon area.
fn saved() -> HashMap<String, (i32, i32)> {
    fs::read_to_string(pos_file()).unwrap_or_default().lines().filter_map(|l| {
        let mut p = l.splitn(3, '\t');
        Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.to_string()))
    }).map(|(x, y, n): (i32, i32, String)| (n, (x, y))).collect()
}

fn names() -> Vec<String> { ST.with_borrow(|st| st.rows.iter().map(|r| r.name.clone()).collect()) }

// Directory entries give the actual spelling on Windows, including case-only renames.
fn rename_names(from: &Path, new: &str) -> Option<(bool, bool)> {
    let old = from.file_name()?;
    let mut found = (false, false);
    for entry in fs::read_dir(from.parent()?).ok()? {
        let name = entry.ok()?.file_name();
        found.0 |= name.as_os_str() == old;
        found.1 |= name.as_os_str() == std::ffi::OsStr::new(new);
    }
    Some(found)
}

// Keep the source handle open through the Shell rename, without blocking rename or following links.
pub(super) fn rename_entry(path: &Path) -> Option<(fs::File, (u64, [u8; 16]))> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;
    let file = fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(crate::exact::exact(path)).ok()?;
    let mut info = FILE_ID_INFO::default();
    if unsafe { GetFileInformationByHandleEx(file.as_raw_handle() as _, FileIdInfo, (&raw mut info).cast(), size_of::<FILE_ID_INFO>() as u32) } == 0
        || info.FileId.Identifier == [0; 16] { return None; }
    Some((file, (info.VolumeSerialNumber, info.FileId.Identifier)))
}

pub(super) fn rename_file(h: HWND, from: &PathBuf, new: &str) -> (sh::Outcome, Option<String>) {
    if !desk() { return sh::rename(h as _, from, new); }
    let was_renaming = RENAMING.swap(true, Relaxed);
    let old = ST.with_borrow(|st| st.rows.iter().find(|r| crate::exact::row_path(&st.dir, &r.name) == *from).map(|r| r.name.clone()))
        .filter(|_| rename_names(from, new) == Some((true, false)));
    let before = old.as_ref().and_then(|_| rename_entry(from));
    let (outcome, name) = sh::rename(h as _, from, new);
    if let Some((old, actual_name)) = old.zip(name.as_deref()).filter(|(_, n)| matches!(&outcome, sh::Outcome::Done)
        && rename_names(from, n) == Some((false, true))
        && before.as_ref().is_some_and(|(_, id)| rename_entry(&from.with_file_name(n)).is_some_and(|(_, actual)| actual == *id))) {
        let to = from.with_file_name(actual_name);
        let stored = if Path::new(&old).is_absolute() { to.to_string_lossy().into_owned() } else { actual_name.to_string() };
        layouts::rename_position(h, &old, &stored);
    }
    RENAMING.store(was_renaming, Relaxed);
    (outcome, name)
}

/// Where the primary monitor's icon area starts in list pixels. Positions are relative to it, so a monitor plugged in on
/// the left or a bar on top does not shift the saved icons.
fn origin() -> (i32, i32) {
    let (vx, vy, ..) = virt();
    (-vx + desk_sides().0 - list_offset().0, -vy + desk_top() - list_offset().1)
}

/// How far right of its cell an icon-view item's position lies: the list view puts the item's icon, not its cell, where
/// it is told, and centres the cell on the icon. Without this the cells of the primary's first column start left of
/// the monitor, and the tile and the label are drawn on the monitor next to it.
pub(super) fn cell_inset(cell_w: i32, icon_w: i32) -> i32 { ((cell_w - icon_w) / 2).max(0) }

fn inset(list: HWND) -> i32 {
    let cell_w = (put(list, LVM_GETITEMSPACING, 0, 0) as u32 & 0xFFFF) as i32;
    let il = put(list, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0);
    let (mut iw, mut ih) = (0, 0);
    // no image list yet: the list view sizes its icons like the system does
    if il == 0 || unsafe { ImageList_GetIconSize(il as _, &mut iw, &mut ih) } == 0 { iw = unsafe { GetSystemMetrics(SM_CXICON) }; }
    cell_inset(cell_w, iw)
}

/// The cell an item is on, relative to the primary monitor's icon area.
fn pos(list: HWND, i: usize) -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    put(list, LVM_GETITEMPOSITION, i, &mut p as *mut _ as isize);
    let o = origin();
    (p.x - o.0 - inset(list), p.y - o.1)
}

fn set_pos(list: HWND, i: usize, (x, y): (i32, i32)) {
    let o = origin();
    let p = POINT { x: x + o.0 + inset(list), y: y + o.1 };
    put(list, LVM_SETITEMPOSITION32, i, &p as *const _ as isize);
}

pub fn snapshot(list: HWND) -> (String, Vec<String>) {
    let names = names();
    if names.is_empty() || put(list, LVM_GETITEMCOUNT, 0, 0) as usize != names.len() { return (String::new(), Vec::new()); }
    let lines: String = names.iter().enumerate().map(|(i, n)| { let (x, y) = pos(list, i); format!("{x}\t{y}\t{n}\n") }).collect();
    (lines, names)
}

pub fn save(list: HWND) {
    if RENAMING.load(Relaxed) { return; }
    let (text, _) = snapshot(list);
    if !text.is_empty() { layouts::persist(list, &text); }
}

// Like relayout, do not pin a temporary fit while a monitor is unavailable.
pub fn temporary_fit(list: HWND, names: &[String]) -> bool {
    let (g, old) = (Grid::of(list), saved());
    let mut taken = HashSet::new();
    names.iter().filter_map(|n| old.get(n)).any(|&p| g.cell(p).is_none_or(|c| !taken.insert(c)))
}

/// The work area of the monitor at `m`; both in desktop window coordinates, (vx, vy) = the virtual screen's corner.
fn work_area(m: RECT, (vx, vy): (i32, i32)) -> RECT {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
    let screen = RECT { left: m.left + vx, top: m.top + vy, right: m.right + vx, bottom: m.bottom + vy };
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(MonitorFromRect(&screen, MONITOR_DEFAULTTONEAREST), &mut mi) } == 0 { return m; }
    let r = mi.rcWork;
    RECT { left: r.left - vx, top: r.top - vy, right: r.right - vx, bottom: r.bottom - vy }
}

/// The icon grid: cell size, and the cells that lie wholly on a monitor, in the order new icons take them.
/// `edge`: the x of the cells in a monitor's last column that is a little too narrow and is moved left to fit (#1459).
struct Grid { cx: i32, cy: i32, cells: Vec<(i32, i32)>, edge: HashMap<(i32, i32), i32>, areas: Vec<(i32, i32, i32, i32)> }

impl Grid {
    fn of(list: HWND) -> Grid {
        let s = put(list, LVM_GETITEMSPACING, 0, 0) as u32;
        let (cx, cy) = (((s & 0xFFFF) as i32).max(1), ((s >> 16) as i32).max(1));
        let (vx, vy, ..) = virt();
        let o = origin();
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        // the primary monitor first, without the bar's strips; of the others their work area (topbar has a bar there too)
        let (l, r) = desk_sides();
        let mut areas = vec![(0, 0, sw - l - r, sh - desk_top() - desk_bottom())];
        areas.extend(super::wall::monitors(vx, vy).iter().filter(|m| (m.left, m.top) != (-vx, -vy)).map(|m| {
            let w = work_area(*m, (vx, vy));
            (w.left - o.0 - list_offset().0, w.top - o.1 - list_offset().1, w.right - o.0 - list_offset().0, w.bottom - o.1 - list_offset().1)
        }));
        Grid::new(cx, cy, &areas)
    }
    /// `areas`: (left, top, right, bottom), the primary one first.
    fn new(cx: i32, cy: i32, areas: &[(i32, i32, i32, i32)]) -> Grid {
        let (mut cells, mut edge) = (vec![], HashMap::new());
        for &(l, t, r, b) in areas {
            let (first, end) = ((l + cx - 1).div_euclid(cx), r.div_euclid(cx));
            let rows = (t + cy - 1).div_euclid(cy)..b.div_euclid(cy);
            for c in first..end {
                cells.extend(rows.clone().map(|row| (c, row)));
            }
            // 5/6 of a cell left at the right edge: one more column, flush with it. A full label is about that wide, so what
            // overlaps is the empty rims of the last two columns
            if first < end && (r - end * cx) * 6 >= cx * 5 {
                cells.extend(rows.clone().map(|row| (end, row)));
                edge.extend(rows.map(|row| ((end, row), r - cx)));
            }
        }
        Grid { cx, cy, cells, edge, areas: areas.to_vec() }
    }
    fn nearest(&self, (x, y): (i32, i32)) -> (i32, i32) { ((x + self.cx / 2).div_euclid(self.cx), (y + self.cy / 2).div_euclid(self.cy)) }
    /// Nearest cell to a position; None if it is on no monitor (one was unplugged or got smaller).
    fn cell(&self, p: (i32, i32)) -> Option<(i32, i32)> {
        Some(self.nearest(p)).filter(|c| self.cells.contains(c))
    }
    fn at(&self, (c, r): (i32, i32)) -> (i32, i32) { (self.edge.get(&(c, r)).copied().unwrap_or(c * self.cx), r * self.cy) }
    /// Free cell nearest to `want`; with no wish the first free one going down the columns, like Windows.
    fn free(&self, taken: &HashSet<(i32, i32)>, want: Option<(i32, i32)>) -> (i32, i32) {
        let mut all = self.cells.iter().copied().filter(|c| !taken.contains(c));
        match want {
            Some((wc, wr)) => all.min_by_key(|&(c, r)| (c - wc).pow(2) + (r - wr).pow(2)),
            None => all.next(),
        }
        .unwrap_or((0, 0))
    }
}

/// Assign target cells in selection order. This one function drives both the live drag preview and the final drop,
/// so the painted positions and the committed positions cannot diverge.
fn placed_targets(grid: &Grid, cells: &[(i32, i32)], dx: i32, dy: i32, taken: &mut HashSet<(i32, i32)>) -> Vec<(i32, i32)> {
    cells.iter().map(|&(x, y)| {
        let c = grid.cell((x + dx, y + dy)).filter(|c| !taken.contains(c))
            .unwrap_or_else(|| grid.free(taken, Some(grid.nearest((x + dx, y + dy)))));
        taken.insert(c);
        c
    }).collect()
}

/// Fills the (non-virtual) desktop list with `n` rows and puts every icon on its saved cell, new ones on free cells.
pub fn fill(list: HWND, n: usize) {
    layouts::on_first_fill(list);
    for i in 0..n {
        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = LVIF_TEXT | LVIF_IMAGE;
        it.iItem = i as i32;
        it.pszText = usize::MAX as *mut u16; // LPSTR_TEXTCALLBACKW: text and icon come from LVN_GETDISPINFO
        it.iImage = -1; // I_IMAGECALLBACK
        put(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
    }
    layout_grid(list, true);
    unsafe { desk_alpha::request_render(list) };
}

pub fn relayout(list: HWND) { layout_grid(list, false); }

fn layout_grid(list: HWND, persist_new: bool) {
    let names = names();
    // not filled yet: saving now would wipe the saved positions
    if names.is_empty() || put(list, LVM_GETITEMCOUNT, 0, 0) as usize != names.len() { return; }
    let (g, mut old) = (Grid::of(list), saved());
    // just created here: a saved cell under its name is a deleted file's
    let pending = place::take_pending_area_pt(list, &names);
    let stale = pending.as_ref().and_then(|(n, _)| names.iter().find(|name| name.eq_ignore_ascii_case(n))).filter(|n| old.remove(*n).is_some());
    let mut taken = HashSet::new();
    let mut later = vec![];
    for (i, name) in names.iter().enumerate() {
        match old.get(name).and_then(|&p| place::loose_cell(&g, p)).filter(|c| !taken.contains(c)) {
            Some(c) => { taken.insert(c); set_pos(list, i, g.at(c)); }
            None => later.push(i),
        }
    }
    let plan = place::plan_later(&g, &names, &old, &later, &mut taken, pending.as_ref().map(|(n, p)| (n.as_str(), *p)));
    for (i, c) in plan.placements {
        set_pos(list, i, g.at(c));
    }
    // a screen not settled yet (boot) must not overwrite existing saved positions (#288): keep the file untouched;
    // for partial `later`, append only the newly created entries so renames keep their cell (#1763)
    if persist_new && !RENAMING.load(Relaxed) {
        if plan.only_new { save(list); }
        else if !plan.new_entries.is_empty() { layouts::add_positions(list, &plan.new_entries, stale.map(String::as_str)); }
    }
    unsafe { desk_alpha::request_render(list) };
}

// ---------- moving icons ----------

mod drag;
mod place;
mod wallpaper;
mod wallpaper_we;
pub use drag::{drag_end, drag_icon, drag_preview_begin, drag_start, dragging, dropped_here, forget_if_cancelled};
pub(super) use drag::{drag_update_preview_at, hide_preview_ghost};
pub(crate) use place::expect_new_at;
pub use wallpaper::{
    check_live, check_work_area, context_key, context_menu, defview_proc, desktop_ex_style, destroy_hosts, erase,
    init_hosts, invalidate_wallpaper_host, is_desktop_hwnd, list_offset, on_windowposchanged, on_windowposchanging,
    place_list, size_workerw, spawn_workerw, work_area_changed, workerw_proc,
};
#[cfg(test)]
use wallpaper::wallpaper_region;

#[cfg(test)]
mod tests {
    use super::Grid;
    use std::collections::HashSet;

    #[test]
    fn wallpaper_input_leaves_widgets_and_other_displays_alone() {
        use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::{DeleteObject, PtInRegion}};
        let screens = [RECT { left: 0, top: 0, right: 2560, bottom: 1440 }, RECT { left: 4480, top: 0, right: 6400, bottom: 1080 }];
        let widget = RECT { left: 50, top: 40, right: 400, bottom: 300 };
        unsafe {
            let r = super::wallpaper_region(&screens, &[widget]);
            assert!(!r.is_null());
            assert_ne!(PtInRegion(r, 2000, 800), 0);
            assert_ne!(PtInRegion(r, 5000, 800), 0);
            assert_eq!(PtInRegion(r, 3000, 800), 0);
            assert_eq!(PtInRegion(r, 100, 100), 0);
            assert_eq!(PtInRegion(r, 5000, 1200), 0);
            DeleteObject(r);
        }
    }

    #[test]
    fn grid_cells() {
        let g = Grid::new(100, 90, &[(0, 0, 500, 360)]);
        assert_eq!(g.cell((0, 0)), Some((0, 0)));
        assert_eq!(g.cell((149, 44)), Some((1, 0))); // rounds to the nearest cell
        assert_eq!(g.cell((900, 0)), None); // off the grid
        let mut taken: HashSet<_> = [(0, 0), (0, 1)].into();
        assert_eq!(g.free(&taken, None), (0, 2)); // down the first column first
        taken.insert((2, 2));
        assert_eq!(g.free(&taken, Some((2, 2))), (1, 2)); // nearest free to the wish (ties: lowest)
    }

    #[test]
    fn last_column_reaches_the_right_edge() {
        // #1459: 2560x1600 at 150 %, Medium: 21 cells of 117 px leave 103 px free, and no icon could be put there
        let g = Grid::new(117, 144, &[(0, 0, 2560, 1500)]);
        assert_eq!(g.at((20, 0)), (2340, 0));
        assert_eq!(g.at((21, 3)), (2560 - 117, 432)); // flush with the edge, wholly on the screen
        assert_eq!(g.cell((2500, 0)), Some((21, 0)));
        assert_eq!(g.cell((2560 - 117, 0)), Some((21, 0))); // a saved icon comes back to it
        assert_eq!(g.cell((2340, 0)), Some((20, 0)));
        // too little left (1920 px at 100 %: 48 of 78 px): the icons would overlap
        assert_eq!(Grid::new(78, 98, &[(0, 0, 1920, 1000)]).cell((1872, 0)), None);
        // a second monitor to the right keeps its own first column
        let g = Grid::new(117, 144, &[(0, 0, 2560, 1500), (2560, 0, 4480, 1000)]);
        assert_eq!(g.at((22, 0)), (22 * 117, 0));
        // whatever the width: the cells are on the screen and map back to themselves
        for (width, cell) in (300..4000).step_by(7).flat_map(|w| [76, 78, 92, 117, 138].map(|c| (w, c))) {
            let g = Grid::new(cell, 90, &[(0, 0, width, 90)]);
            for &c in &g.cells {
                assert_eq!(g.cell(g.at(c)), Some(c), "{cell} px cells on {width} px");
                assert!(g.at(c).0 + cell <= width, "{cell} px cells on {width} px");
            }
        }
    }

    #[test]
    fn adaptive_grid_preserves_edge_icon_positions_across_refresh() {
        // #2634: 1920x1080 @ 100% Medium with 48px taskbar (work area 1920x1020) uses 80x92 cells (24x11).
        let cx = super::super::desktop_col_spacing(1920, 78);
        let cy = super::super::desktop_row_spacing(1020, 98);
        assert_eq!((cx, cy), (80, 92));
        let g = Grid::new(cx, cy, &[(0, 0, 1920, 1020)]);
        assert!(g.edge.is_empty(), "adaptive 80px columns fill 1920px cleanly without an overlapping edge column");
        for c in [(0, 0), (0, 10), (23, 0), (23, 10)] {
            let saved = g.at(c);
            assert_eq!(g.cell(saved), Some(c));
            assert_eq!(super::place::loose_cell(&g, saved), Some(c));
        }
        assert_eq!(g.at((23, 10)), (23 * 80, 10 * 92));
        assert_eq!(g.cell((1920, 0)), None);
        assert_eq!(g.cell((0, 1020)), None);
    }

    #[test]
    fn grid_spans_monitors() {
        // primary 200x180, one monitor left of it that does not start on a cell edge
        let g = Grid::new(100, 90, &[(0, 0, 200, 180), (-250, 0, -10, 90)]);
        assert_eq!(g.cell((-200, 0)), Some((-2, 0)));
        assert_eq!(g.cell((-300, 0)), None); // that cell would stick out of the left monitor
        assert_eq!(g.cell((200, 0)), None); // right of the primary there is nothing
        let mut taken = HashSet::new();
        for want in [(0, 0), (0, 1), (1, 0), (1, 1), (-2, 0)] {
            assert_eq!(g.free(&taken, None), want); // the primary fills first
            taken.insert(want);
        }
    }

    #[test]
    fn first_column_tiles_stay_on_the_primary() {
        // a monitor left of the primary: the primary's icon area starts at list x 1920, and nothing clips at that edge
        let left = 1920;
        for (icon, cell) in [(32, 76), (40, 76), (48, 78), (64, 92), (72, 117), (96, 156)] {
            // the list view puts the icon where it is told and centres the tile on it
            let cx = left + super::cell_inset(cell, icon) + icon / 2;
            let (tile, ..) = crate::desk_alpha::compute_tile_rect(cx, 100, icon, cell, 20, 6, 5, 6, 10_000, 10_000);
            assert!(tile.left >= left, "{icon}px icon in a {cell}px cell: tile starts at {}, left of {left}", tile.left);
            assert!(tile.right <= left + cell, "{icon}px icon in a {cell}px cell: tile ends past its cell");
        }
    }

    /// A real list with the desktop's style, never shown: filled before it has a size, then sized, made smaller than its
    /// icons and sized again. Every icon must stay in the middle of its cell.
    #[test]
    fn icons_stay_on_their_cells_when_the_list_is_resized() {
        use super::super::*;
        struct Handles { host: HWND, il: HIMAGELIST }
        impl Drop for Handles {
            fn drop(&mut self) {
                unsafe {
                    if !self.host.is_null() { DestroyWindow(self.host); } // and the list in it
                    if self.il != 0 { ImageList_Destroy(self.il); }
                }
            }
        }
        const ICON: i32 = 48;
        const CELL: (i32, i32) = (78, 98);
        // the primary has a monitor on its left and starts lower than it, so the first icon is far from the list's corner
        let cells = [(1920, 208), (1920, 208 + CELL.1), (1920 + CELL.0, 208)];
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
            let inst = GetModuleHandleW(ptr::null());
            let mut own = Handles { host: ptr::null_mut(), il: 0 };
            own.host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 3840, 1288, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!own.host.is_null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | super::LIST_VIEW | LVS_SHAREIMAGELISTS, 0, 0, 0, 0, own.host, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            own.il = ImageList_Create(ICON, ICON, ILC_COLOR32 | ILC_MASK, 1, 1);
            assert_ne!(own.il, 0);
            put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, own.il as isize);
            put(list, LVM_SETICONSPACING, 0, ((CELL.1 as isize) << 16) | CELL.0 as isize);
            for i in 0..cells.len() {
                let text = w("App");
                let it = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, pszText: text.as_ptr() as *mut u16, ..std::mem::zeroed() };
                assert_eq!(put(list, LVM_INSERTITEMW, 0, &it as *const _ as isize), i as isize);
            }
            for (cw, ch) in [(0, 0), (3840, 1288), (800, 600), (3840, 1288)] {
                MoveWindow(list, 0, 0, cw, ch, 0);
                for (i, &(x, y)) in cells.iter().enumerate() {
                    let p = POINT { x: x + super::cell_inset(CELL.0, ICON), y };
                    put(list, LVM_SETITEMPOSITION32, i, &p as *const _ as isize);
                }
                for (i, &(x, y)) in cells.iter().enumerate() {
                    let mut r = RECT { left: LVIR_ICON as i32, ..Default::default() };
                    assert_ne!(put(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize), 0);
                    let centre = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                    assert_eq!(centre, (x + CELL.0 / 2, y + ICON / 2), "icon {i} in a {cw}x{ch} list");
                }
            }
        }
    }
}
