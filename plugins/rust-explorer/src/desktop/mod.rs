//! rust-explorer: the desktop: icon options and its background menu.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

mod background;
pub(super) use background::*;

mod app_menu;
mod menu;
pub(crate) mod shadow;
pub(super) use menu::bg_menu;

thread_local! {
    pub(super) static DESK_IL: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    pub(super) static DESK_FONT: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    pub(super) static DESK_ICON_MAP: std::cell::RefCell<std::collections::HashMap<i32, i32>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(super) type BinStamp = Vec<(String, Option<std::time::SystemTime>)>;

fn bin_query_needed(last: Option<&BinStamp>, now: &BinStamp, known: bool) -> bool {
    !known || last.map(Vec::as_slice) != Some(now.as_slice())
}

/// Write times of each local drive's user `$Recycle.Bin\<sid>` folder; no handle is kept open (safe for eject).
pub(super) fn bin_stamp(sid: &str) -> BinStamp {
    recycle::drives().into_iter().map(|root| {
        let mtime = fs::metadata(format!(r"{root}$Recycle.Bin\{sid}")).and_then(|m| m.modified()).ok();
        (root, mtime)
    }).collect()
}

fn wake_bin_worker() {
    use std::sync::{OnceLock, mpsc::{SyncSender, sync_channel}};
    static BIN_TX: OnceLock<SyncSender<()>> = OnceLock::new();
    let tx = BIN_TX.get_or_init(|| {
        let (tx, rx) = sync_channel::<()>(1);
        std::thread::spawn(move || {
            use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
            let sid = recycle::user_sid();
            let mut last: Option<BinStamp> = None;
            while rx.recv().is_ok() {
                let stamp = sid.as_deref().map(bin_stamp);
                let known = BIN_FULL.load(Relaxed) != 0;
                if stamp.as_ref().is_some_and(|now| !bin_query_needed(last.as_ref(), now, known)) { continue; }
                let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
                if unsafe { SHQueryRecycleBinW(ptr::null(), &mut q) } >= 0 {
                    BIN_FULL.store(if q.i64NumItems > 0 { 2 } else { 1 }, Relaxed);
                    last = stamp;
                }
            }
        });
        tx
    });
    let _ = tx.try_send(());
}

pub(super) fn is_bin(p: &std::path::Path) -> bool { p.file_name().is_some_and(|n| n == BIN) }

/// The desktop's 2 s timer: the bin icon turns empty / full when its contents change, whoever emptied or filled it.
pub(super) fn follow_bin(list: HWND) {
    if bin_hidden() { return; }
    wake_bin_worker();
    let now = BIN_FULL.load(Relaxed);
    if now == 0 || BIN_SHOWN.replace(now) == now { return; }
    let i = ST.with_borrow_mut(|st| st.rows.iter_mut().position(|r| r.name == BIN).inspect(|&i| st.rows[i].icon = -1));
    if let Some(i) = i {
        put(list, LVM_REDRAWITEMS, i, i as isize);
        unsafe { desk_alpha::request_render(list) };
    }
}

/// The desktop follows its folders without F5 (#286).
pub(super) fn watch_desktop(hw: isize) {
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    for dir in sh::desktop_dirs() {
        std::thread::spawn(move || unsafe {
            let c = FindFirstChangeNotificationW(w(&dir.to_string_lossy()).as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME);
            if c == INVALID_HANDLE_VALUE { return; }
            while WaitForSingleObject(c, INFINITE) == 0 {
                PostMessageW(hw as HWND, WM_DESKCHANGED, 0, 0);
                if FindNextChangeNotification(c) == 0 { break; }
            }
        });
    }
}

/// "Hide desktop icons" is a marker file, so it survives restarts.
pub(super) fn icons_marker() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"WinRust\desktop-icons-hidden.txt") }

pub(super) fn small_marker() -> PathBuf { icons_marker().with_file_name("small-icons") }

pub(super) fn desktop_menu_theme() -> PathBuf { icons_marker().with_file_name("desktop-menu-theme.txt") }

pub(super) fn desktop_scale_file() -> PathBuf { icons_marker().with_file_name("desktop-scale.txt") }

/// "Hide Recycle Bin on the desktop" marker file (#1073); absent by default, so the bin shows.
pub(super) fn bin_hidden_marker() -> PathBuf { icons_marker().with_file_name("desktop-bin-hidden.txt") }

static BIN_HIDDEN_CACHE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static DESKTOP_SCALE_CACHE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DESKTOP_LABEL_CACHE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(super) fn bin_hidden() -> bool {
    match BIN_HIDDEN_CACHE.load(Relaxed) {
        1 => false,
        2 => true,
        _ => { let v = bin_hidden_marker().exists(); BIN_HIDDEN_CACHE.store(if v { 2 } else { 1 }, Relaxed); v }
    }
}
pub(super) fn toggle_bin_hidden() {
    crate::desk_sys::flip_bin(); // also follows Windows' desktop icon dialog (#1073)
    BIN_HIDDEN_CACHE.store(if bin_hidden_marker().exists() { 2 } else { 1 }, Relaxed);
}

/// The desktop sizes, smallest first: the "Desktop size" menu and Ctrl+wheel step through them.
pub(super) const DESKTOP_SIZES: [u32; 4] = [75, 85, 100, 125];

pub(super) fn desktop_scale() -> u32 {
    let c = DESKTOP_SCALE_CACHE.load(Relaxed);
    if c != 0 { return c; }
    let v = fs::read_to_string(desktop_scale_file()).ok().and_then(|s| s.trim().parse::<u32>().ok()).filter(|v| DESKTOP_SIZES.contains(v)).unwrap_or(if small_marker().exists() { 75 } else { 100 });
    DESKTOP_SCALE_CACHE.store(v, Relaxed); v
}

/// The label sizes in percent of the system's icon font, smallest first: the "Icon label size" menu (#1112).
pub(super) const LABEL_SIZES: [u32; 3] = [85, 100, 125];

fn desktop_label_file() -> PathBuf { icons_marker().with_file_name("desktop-label-size.txt") }

pub(super) fn desktop_label_size() -> u32 {
    let c = DESKTOP_LABEL_CACHE.load(Relaxed);
    if c != 0 { return c; }
    let v = fs::read_to_string(desktop_label_file()).ok().and_then(|s| s.trim().parse::<u32>().ok()).filter(|v| LABEL_SIZES.contains(v)).unwrap_or(100);
    DESKTOP_LABEL_CACHE.store(v, Relaxed); v
}

fn save_cached_size(k: PathBuf, cache: &std::sync::atomic::AtomicU32, size: u32) {
    if let Some(p) = k.parent() { let _ = fs::create_dir_all(p); }
    let _ = fs::write(k, size.to_string()).map(|()| cache.store(size, Relaxed)).map_err(|_| cache.store(0, Relaxed));
    unsafe { apply_icon_size(ST.with_borrow(|st| st.list)) };
}

/// Saves the label size and draws the desktop with it; a reload after it, as for `set_desktop_scale`.
pub(super) fn set_desktop_label_size(size: u32) { save_cached_size(desktop_label_file(), &DESKTOP_LABEL_CACHE, size); }

/// The next desktop size up or down from `size`, staying at the ends.
pub(super) fn desktop_size_step(size: u32, bigger: bool) -> u32 {
    let i = DESKTOP_SIZES.iter().position(|&s| s == size).unwrap_or(2);
    DESKTOP_SIZES[if bigger { (i + 1).min(DESKTOP_SIZES.len() - 1) } else { i.saturating_sub(1) }]
}

/// Saves the desktop size and resizes icons, labels and grid; a reload after it maps the saved positions to the new grid.
pub(super) fn set_desktop_scale(size: u32) { save_cached_size(desktop_scale_file(), &DESKTOP_SCALE_CACHE, size); }

/// Distribute available horizontal work-area width evenly across the columns that fit so the right margin
/// matches the left without shrinking cells or changing icon size (#2634).
pub(super) fn desktop_col_spacing(width: i32, desired: i32) -> i32 {
    if width <= 0 || desired <= 0 { return desired; }
    let cols = width / desired;
    if cols <= 1 { return desired; }
    (width / cols).min(desired * 5 / 4)
}

/// Fit one more usable row when the remaining desktop height is nearly a full icon cell;
/// otherwise distribute the slack evenly across the rows that fit so the bottom margin stays balanced.
pub(super) fn desktop_row_spacing(height: i32, desired: i32) -> i32 {
    if height <= 0 || desired <= 0 { return desired; }
    let rows = (height + desired - 1) / desired;
    let fitted = height / rows;
    if fitted * 5 >= desired * 4 {
        return fitted;
    }
    desktop_col_spacing(height, desired)
}

pub(super) fn set_desktop_spacing(list: HWND) -> bool {
    if list.is_null() { return false; }
    let (_, desired_cx, desired_cy) = desk_metrics::desktop_metrics(desktop_scale());
    // the list spans every monitor (#125): cells are fitted to the primary monitor's free area, where desk::Grid starts
    let (left, right) = desk_sides();
    let width = (unsafe { GetSystemMetrics(SM_CXSCREEN) }) - left - right;
    let height = (unsafe { GetSystemMetrics(SM_CYSCREEN) }) - desk_top() - desk_bottom();
    let cx = desktop_col_spacing(width, ui::sc(desired_cx));
    let cy = desktop_row_spacing(height, ui::sc(desired_cy + desk_metrics::label_cell_extra(desktop_label_size())));
    let want = ((cy as isize & 0xFFFF) << 16) | (cx as isize & 0xFFFF);
    if put(list, LVM_GETITEMSPACING, 0, 0) == want { return false; }
    put(list, LVM_SETICONSPACING, 0, want);
    true
}

/// Resize an icon from the high-DPI shell list (SHIL_EXTRALARGE / SHIL_JUMBO) into the desktop's image list.
#[allow(unsafe_op_in_unsafe_fn)]
pub(super) unsafe fn desktop_icon(system_index: i32) -> i32 {
    if system_index < 0 { return I_IMAGENONE; }
    if let Some(index) = DESK_ICON_MAP.with_borrow(|map| map.get(&system_index).copied()) { return index; }
    let px = ui::sc(desk_metrics::desktop_metrics(desktop_scale()).0).max(1);
    let mut icon = desk_icons::build_hd_hicon(system_index, px);
    if icon.is_null() {
        let mut fi: SHFILEINFOW = std::mem::zeroed();
        let source = SHGetFileInfoW(w("C:\\").as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_LARGEICON);
        let raw = ImageList_GetIcon(source as _, system_index, ILD_NORMAL);
        if raw.is_null() { return I_IMAGENONE; }
        let resized = CopyImage(raw as _, IMAGE_ICON, px, px, 0) as HICON;
        if !resized.is_null() { DestroyIcon(raw); icon = resized; } else { icon = raw; }
    }
    let index = ImageList_ReplaceIcon(DESK_IL.get() as _, -1, icon);
    DestroyIcon(icon);
    if index >= 0 { DESK_ICON_MAP.with_borrow_mut(|map| { map.insert(system_index, index); }); }
    index
}

/// Change desktop icons, labels, and grid spacing together. The regular file manager keeps its own scale.
#[allow(unsafe_op_in_unsafe_fn)]
pub(super) unsafe fn apply_icon_size(list: HWND) {
    let px = ui::sc(desk_metrics::desktop_metrics(desktop_scale()).0).max(1);
    desk_icons::clear_cache(px);
    crate::desk_thumbs::reset(); // pictures were made for the old icon size
    desk_alpha::clear_label_cache();
    let il = ImageList_Create(px, px, ILC_COLOR32 | ILC_MASK, 64, 64);
    if il == 0 { return; }
    let old = DESK_IL.replace(il as isize);
    DESK_ICON_MAP.with_borrow_mut(|map| map.clear());
    put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, il as isize);
    if old != 0 { ImageList_Destroy(old as _); }
    set_desktop_spacing(list);
    let font = windows_sys::Win32::Graphics::Gdi::CreateFontW(-desk_metrics::scaled_label_px(ui::sc(12), desktop_label_size()), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, w(ui::ui_face()).as_ptr());
    put(list, WM_SETFONT, font as usize, 1);
    let old_font = DESK_FONT.replace(font as isize);
    if old_font != 0 { windows_sys::Win32::Graphics::Gdi::DeleteObject(old_font as _); }
    desk_alpha::request_render(list);
}

pub(super) fn icons_hidden() -> bool { icons_marker().exists() }

pub(super) fn set_icons_hidden(hide: bool) {
    let m = icons_marker();
    if hide { if let Some(d) = m.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(&m, "1"); } else { let _ = fs::remove_file(&m); }
    let list = ST.with_borrow(|st| st.list);
    unsafe {
        if !hide { place_desk_list(list); }
        ShowWindow(list, if hide { SW_HIDE } else { SW_SHOW });
        desk::check_live(GetParent(list), list);
        if !hide { desk_alpha::request_render(list); }
    }
}

pub(super) struct DesktopGuard(HANDLE);

impl Drop for DesktopGuard {
    fn drop(&mut self) { if !self.0.is_null() { unsafe { CloseHandle(self.0) }; } }
}

/// Argument of the session-user relaunch of `--desktop`: a copy started with it never hands over again.
pub(super) const SESSION_USER_ARG: &str = "--desktop-session-user";

/// An elevated desktop hands over to a non-elevated one, once, and only when the session really has a non-elevated
/// token to borrow: with UAC turned off every token is elevated, so a relaunch would loop for ever.
fn hand_over_to_session_user(elevated: bool, marked: bool, session_token: impl FnOnce() -> bool) -> bool {
    elevated && !marked && session_token()
}

/// Atomic single-instance guard for `rust-explorer --desktop`: `FindWindowW` alone races while
/// an earlier instance is still initializing or waiting in `wait_for_explorer`, leaving two
/// `rs-desktop` windows fighting over `HWND_BOTTOM` on every click and drag.
pub(super) fn claim_desktop_instance() -> Option<DesktopGuard> {
    // A desktop started from an elevated parent (topbar or a task) refuses Wallpaper Engine's 0x052C request and
    // SetParent (UIPI, #840): start a session-user `--desktop` instead, and let this elevated one exit. When there
    // is no non-elevated token or the relaunch does not start, this process carries on as the desktop.
    let marked = winrust_common::launch::args().skip(1).any(|a| a == SESSION_USER_ARG);
    if hand_over_to_session_user(winrust_common::proc::elevated(), marked, winrust_common::launch::has_session_user_token)
        && let Ok(exe) = std::env::current_exe()
        && winrust_common::launch::executable_args(&exe, &["--desktop", SESSION_USER_ARG])
    {
        return None;
    }
    claim_named_desktop_mutex(r"Local\WinRust-RustExplorer-Desktop").filter(|_| unsafe {
        FindWindowW(w("Progman").as_ptr(), w("rs-desktop").as_ptr()).is_null()
    })
}

fn claim_named_desktop_mutex(name: &str) -> Option<DesktopGuard> {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    unsafe {
        let h = CreateMutexW(ptr::null(), 0, w(name).as_ptr());
        if h.is_null() { return None; } // ERROR_ACCESS_DENIED: elevated desktop owns the mutex
        if GetLastError() == ERROR_ALREADY_EXISTS { CloseHandle(h); return None; }
        Some(DesktopGuard(h))
    }
}

#[cfg(test)]
mod tests {
    use super::{DESKTOP_SIZES, bin_query_needed, claim_named_desktop_mutex, desktop_col_spacing, desktop_row_spacing, hand_over_to_session_user};
    use crate::{desk, desk_alpha, desk_metrics};
    use std::time::{Duration, UNIX_EPOCH};

    fn sc_dpi(dip: i32, dpi: i32) -> i32 { (dip * dpi + 48) / 96 }

    #[test]
    fn desktop_col_spacing_1080p_medium_fills_width_symmetrically() {
        let (icon_w, desired_cx, desired_cy) = desk_metrics::desktop_metrics(100);
        assert_eq!((icon_w, desired_cx, desired_cy), (48, 78, 98));

        let cx = desktop_col_spacing(1920, desired_cx);
        assert_eq!(cx, 80);
        let cols = 1920 / cx;
        assert_eq!(cols, 24);
        assert_eq!(cols * cx, 1920, "zero dead right-edge margin on 1920px");

        // Symmetrical outer margins for icon and tile on first and last columns.
        let left_margin = desk::cell_inset(cx, icon_w);
        let last_icon_right = (cols - 1) * cx + left_margin + icon_w;
        let right_margin = 1920 - last_icon_right;
        assert_eq!(left_margin, 16);
        assert_eq!(left_margin, right_margin);

        let (first_tile, ..) = desk_alpha::compute_tile_rect(left_margin + icon_w / 2, 10, icon_w, cx, 32, 6, 5, 6, 1920, 1080);
        let (last_tile, ..) = desk_alpha::compute_tile_rect((cols - 1) * cx + left_margin + icon_w / 2, 10, icon_w, cx, 32, 6, 5, 6, 1920, 1080);
        assert_eq!(first_tile.left, 1920 - last_tile.right);

        // Even bottom margins for typical 40px and 48px taskbars.
        for height in [1080 - 40, 1080 - 48, 1080 - 8 - 44, 1080 - 8 - 52] {
            let cy = desktop_row_spacing(height, desired_cy);
            let rows = height / cy;
            assert!(rows >= 10);
            assert!(height - rows * cy < rows, "height={height} cy={cy} rows={rows}");
        }
    }

    #[test]
    fn desktop_spacing_handles_side_and_vertical_taskbars() {
        let (_, desired_cx, desired_cy) = desk_metrics::desktop_metrics(100);
        // 60px side taskbar (raw and with desk_sides 4px breathing gap).
        for width in [1920 - 60, 1920 - 64] {
            let cx = desktop_col_spacing(width, desired_cx);
            let cols = width / cx;
            assert_eq!(cols, 23);
            assert_eq!(cx, 80);
            assert!(width - cols * cx < cols, "width={width} cx={cx}");
        }
        // Top/bottom taskbars and short fallback where an extra row cannot squeeze.
        for height in [1080 - 40, 1080 - 48] {
            let cy = desktop_row_spacing(height, desired_cy);
            let rows = height / cy;
            assert!(rows * cy <= height && height - rows * cy < rows, "height={height} cy={cy}");
        }
        assert_eq!(desktop_row_spacing(1038, 82), 79);
        assert_eq!(desktop_row_spacing(120, 96), 96);
        assert_eq!(desktop_row_spacing(230, 100), 115); // 3 rows at 76px fails 4/5; 2 rows share slack evenly
        assert_eq!(desktop_row_spacing(310, 100), 103); // 4 rows at 77px fails 4/5; 3 rows leave 1px
    }

    #[test]
    fn desktop_spacing_invariants_across_sizes_resolutions_and_dpis() {
        let cases = [
            (1366, 768, 96, 0, 8, 44),
            (1920, 1080, 96, 0, 8, 52),
            (1920, 1080, 96, 64, 8, 8),
            (1920, 1080, 120, 0, 10, 65),
            (1920, 1080, 144, 0, 12, 78),
            (2560, 1440, 96, 0, 8, 52),
            (2560, 1440, 120, 0, 10, 65),
            (3440, 1440, 96, 0, 8, 52),
            (3840, 2160, 144, 0, 12, 78),
            (3840, 2160, 192, 0, 16, 104),
        ];
        for (sw, sh, dpi, side, top, bot) in cases {
            let (width, height) = (sw - side, sh - top - bot);
            for scale in DESKTOP_SIZES {
                let (icon_dip, cx_dip, cy_dip) = desk_metrics::desktop_metrics(scale);
                let (icon_px, desired_cx, desired_cy) = (sc_dpi(icon_dip, dpi), sc_dpi(cx_dip, dpi), sc_dpi(cy_dip, dpi));
                let cx = desktop_col_spacing(width, desired_cx);
                let cy = desktop_row_spacing(height, desired_cy);
                let (cols, rows) = (width / cx, height / cy);
                assert!(cx >= desired_cx && cx <= desired_cx * 5 / 4, "{sw}x{sh}@{dpi} scale={scale}: cx={cx} desired={desired_cx}");
                assert!(cx > icon_px && cy > icon_px, "{sw}x{sh}@{dpi} scale={scale}: cell must fit icon");
                assert!(cols * cx <= width && width - cols * cx < cols, "{sw}x{sh}@{dpi} scale={scale}: cx={cx} cols={cols}");
                assert!(rows * cy <= height && height - rows * cy < rows, "{sw}x{sh}@{dpi} scale={scale}: cy={cy} rows={rows}");
            }
        }
    }

    #[test]
    fn desktop_spacing_handles_degenerate_and_narrow_spans() {
        for bad in [-100, 0] {
            assert_eq!(desktop_col_spacing(bad, 78), 78);
            assert_eq!(desktop_row_spacing(bad, 98), 98);
        }
        assert_eq!(desktop_col_spacing(1920, 0), 0);
        assert_eq!(desktop_row_spacing(1080, 0), 0);
        assert_eq!(desktop_col_spacing(1920, -10), -10);
        assert_eq!(desktop_row_spacing(1080, -10), -10);
        // Narrow widths (< 2 columns) keep desired spacing; 2-3 column spans cap growth at 5/4.
        assert_eq!(desktop_col_spacing(50, 78), 78);
        assert_eq!(desktop_col_spacing(120, 78), 78);
        assert_eq!(desktop_col_spacing(233, 78), 78 * 5 / 4);
    }

    #[test]
    fn elevated_desktop_hands_over_only_once_and_only_with_a_session_user_token() {
        let yes = || true;
        let no = || false;
        assert!(hand_over_to_session_user(true, false, yes), "elevated desktop with an unelevated token hands over");
        assert!(!hand_over_to_session_user(false, false, yes), "a normal desktop never hands over");
        assert!(!hand_over_to_session_user(true, true, yes), "the relaunched copy must stay and run the desktop");
        assert!(!hand_over_to_session_user(true, false, no), "no unelevated token (UAC off): carry on here");
        // the token lookup is not even asked when the desktop would not hand over
        let never = || -> bool { panic!("token lookup must not run") };
        assert!(!hand_over_to_session_user(false, false, never));
        assert!(!hand_over_to_session_user(true, true, never));
    }

    #[test]
    fn bin_query_needed_only_when_unknown_or_stamp_changes() {
        let t1 = UNIX_EPOCH + Duration::from_secs(10);
        let t2 = UNIX_EPOCH + Duration::from_secs(20);
        let s1 = vec![("C:\\".to_string(), Some(t1))];
        let s2 = vec![("C:\\".to_string(), Some(t2))];
        let s_drive = vec![("C:\\".to_string(), Some(t1)), ("D:\\".to_string(), None)];
        let s_none = vec![("C:\\".to_string(), None)];
        assert!(bin_query_needed(None, &s1, false));
        assert!(bin_query_needed(Some(&s1), &s1, false));
        assert!(!bin_query_needed(Some(&s1), &s1, true));
        assert!(bin_query_needed(Some(&s1), &s2, true));
        assert!(bin_query_needed(Some(&s1), &s_drive, true));
        assert!(bin_query_needed(Some(&s_none), &s1, true));
    }

    #[test]
    fn desktop_mutex_allows_only_one_owner_until_dropped() {
        let name = format!(r"Local\WinRust-RustExplorer-Desktop-Test-{}", std::process::id());
        let first = claim_named_desktop_mutex(&name);
        assert!(first.is_some(), "first desktop claim should succeed");
        assert!(claim_named_desktop_mutex(&name).is_none(), "second desktop claim must be rejected while first lives");
        drop(first);
        assert!(claim_named_desktop_mutex(&name).is_some(), "desktop claim should succeed again after release");
    }
}
