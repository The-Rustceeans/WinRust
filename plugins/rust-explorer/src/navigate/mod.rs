//! rust-explorer: going to folders, the address bar, tabs and drive names.
//! (split out of main.rs; shares its items through `super::*`).
pub(super) use view::wheel_steps;

use super::*;
const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;

/// Back / forward along the visited-folder trail. Search results are not on it: from them Back leads to the folder they cover.
pub(super) fn nav(h: HWND, back: bool) {
    if back && ui::searching() { return go(h, cur_dir()); }
    let to = ST.with_borrow_mut(|st| if back { st.hist.back() } else { st.hist.forward() });
    if let Some(p) = to {
        NAV.store(true, Relaxed);
        go(h, p.clone());
        NAV.store(false, Relaxed);
        scrolls::restore(&p); // a folder still being read: `reader::opened` does it
    }
}

mod scrolls;
pub(super) use scrolls::{remember_scroll, restore as restore_scroll};

pub(super) fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// To Windows `D:` without a backslash is the current folder of this process on D:. Whoever types it means the drive.
fn drive_root(path: &str) -> Option<PathBuf> {
    matches!(path.as_bytes(), [d, b':'] if d.is_ascii_alphabetic()).then(|| format!(r"{path}\").into())
}

/// Expand a leading environment variable as a folder path, not as a command or its arguments.
pub(super) fn address_path(raw: &str) -> PathBuf {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
    if !raw.starts_with('%') { return drive_root(raw).unwrap_or_else(|| raw.into()); }
    let src: Vec<u16> = raw.encode_utf16().chain([0]).collect();
    let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), std::ptr::null_mut(), 0) };
    if n == 0 || n > 32_768 { return raw.into(); }
    let mut buf = vec![0u16; n as usize];
    let used = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), n) };
    if used == 0 || used > n { return raw.into(); }
    let path = PathBuf::from(OsString::from_wide(&buf[..used as usize - 1]));
    if let Some(root) = path.to_str().and_then(drive_root) { return root; } // %SystemDrive%
    if path.is_absolute() { path } else { raw.into() }
}

/// Splits a bare command from the address bar into `(program, args)`.
/// Rejects paths, URLs, URI schemes, and shell addresses so only command names hit `ShellExecuteExW`.
fn split_address_cmd(raw: &str) -> Option<(&str, &str)> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('%') { return None; }
    let (exe, args) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
    (!exe.is_empty() && !exe.contains(['\\', '/', ':'])).then_some((exe, args.trim()))
}

fn run_address_cmd(h: HWND, raw: &str, dir: &Path) -> bool {
    let Some((exe, args)) = split_address_cmd(raw) else { return false };
    let cwd = if console_dir(dir) {
        Some(dir.to_path_buf())
    } else {
        env::var_os("USERPROFILE").map(PathBuf::from).filter(|p| p.is_dir())
    };
    if exe.eq_ignore_ascii_case("cmd") && args.is_empty() {
        if let Some(d) = cwd.as_deref() {
            open_cmd(d);
            return true;
        }
    }
    let (verb, file, params) = (w("open"), w(exe), w(args));
    let cwd_w = cwd.as_deref().map(|d| w(&d.to_string_lossy()));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_FLAG_NO_UI;
    sei.hwnd = h;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = if args.is_empty() { ptr::null() } else { params.as_ptr() };
    sei.lpDirectory = cwd_w.as_ref().map_or(ptr::null(), |c| c.as_ptr());
    sei.nShow = SW_SHOWNORMAL;
    unsafe { ShellExecuteExW(&mut sei) != 0 }
}

/// Opens `p` from the address bar or the left pane: network paths connect on a worker (the server and the login box
/// can wait), virtual/portable/archive folders load directly, bare commands like `cmd` or `code .` run in the current
/// folder, a file's path opens the file, and everything else opens right away (`go`).
pub(super) fn open_path(h: HWND, p: PathBuf) {
    let request = wm::NETWORK_NAV.bump();
    let (server, share) = (unc_server(&p), unc_share(&p));
    if server.is_some() || share.is_some() {
        let hw = h as usize; // HWND is not Send
        std::thread::spawn(move || {
            if !wm::NETWORK_NAV.is_live(request) { return; }
            let result = match (server, share) {
                (Some(server), _) => net_list_shares(hw as HWND, &server),
                (_, Some(share)) if !p.is_dir() => {
                    if !wm::NETWORK_NAV.is_live(request) { return; } // the share probe may have waited
                    net_connect(hw as HWND, &p, &share)
                }
                _ => Ok(()), // already accessible; no login needed
            };
            let _ = wm::NET.post(hw as isize, (request, p, result));
        });
    } else if p.is_absolute() && !remote(&p) && p.is_file() && zipx::split_zip(&p).is_none() {
        unsafe { activate(h, p, false) }; // a file's path opens the file, as in Explorer
    // a full path is no command: `go` reads it on a worker, asking here would freeze the window on a mapped drive that is offline
    } else if p.is_absolute() || this_pc(&p) || is_bin(&p) || sh::is_portable(&p) || zipx::split_zip(&p).is_some() {
        go(h, p);
    } else if !run_address_cmd(h, &p.to_string_lossy(), &cur_dir()) { go(h, typed::missing(p, &cur_dir())); }
}

pub(super) fn put(h: HWND, msg: u32, wp: usize, lp: isize) -> isize { unsafe { SendMessageW(h, msg, wp, lp) } }

pub(super) fn wstr(p: *const u16) -> String {
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 { n += 1; }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
}

pub fn cur_dir() -> PathBuf { ST.with_borrow(|st| st.dir.clone()) }

/// Files of these types carry their own icon.
pub(super) fn own_icon_type(ext: &str) -> bool { matches!(ext, "exe" | "lnk" | "ico" | "url" | "scr") }

/// The icon of a type of file, or of a plain folder: only the name is looked at.
pub(super) fn general_icon(name: &str, dir: bool) -> i32 {
    let mut fi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let attr = if dir { 0x10 } else { 0x80 }; // DIRECTORY / NORMAL
    unsafe { SHGetFileInfoW(w(name).as_ptr(), attr, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES) };
    fi.iIcon
}
/// System image-list index. Extension-based (no disk access) except for files that carry their own icon.
/// Can take long on a slow disk: the file list asks through rowicons.rs.
pub(super) fn icon_of(p: &PathBuf, dir: bool) -> i32 {
    if is_bin(p) {
        use windows_sys::Win32::UI::Shell::{SHGSI_SYSICONINDEX, SHSTOCKICONINFO, SIID_RECYCLER, SIID_RECYCLERFULL, SHGetStockIconInfo};
        let mut si: SHSTOCKICONINFO = unsafe { std::mem::zeroed() };
        si.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
        // the stock empty / full bin by what follow_bin last saw; not known yet: empty
        let id = if BIN_FULL.load(Relaxed) == 2 { SIID_RECYCLERFULL } else { SIID_RECYCLER };
        unsafe { SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut si) };
        return si.iSysImageIndex;
    }
    if let Some(i) = crate::namespace_icon(p) { return i; } // desktop namespace rows (desk_sys.rs)
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // a folder customized by desktop.ini is marked read-only or system: only those need the disk (#629)
    let custom = dir && {
        let a = unsafe { windows_sys::Win32::Storage::FileSystem::GetFileAttributesW(w(&p.to_string_lossy()).as_ptr()) };
        a != u32::MAX && a & 0x5 != 0 // READONLY | SYSTEM
    };
    let path = p.to_string_lossy();
    if custom || (!dir && own_icon_type(&ext)) {
        let mut fi: SHFILEINFOW = unsafe { std::mem::zeroed() };
        // it fails for what is not on the disk as a file (an entry of a ZIP): the general icon then
        if unsafe { SHGetFileInfoW(w(&path).as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON) } != 0 { return fi.iIcon; }
    }
    general_icon(&path, dir)
}

fn apply_row_icon(st: &mut State, dir: &std::path::Path, i: usize, name: &str, is_dir: bool, icon: i32) {
    if st.dir != dir { return; }
    if let Some(r) = st.rows.get_mut(i).filter(|r| r.name == name && r.dir == is_dir && r.icon < 0) {
        r.icon = icon;
    }
}

/// Writes a resolved icon index back to row `i` only if the folder and row identity still match (#722).
pub(super) fn store_row_icon(dir: &std::path::Path, i: usize, name: &str, is_dir: bool, icon: i32) {
    ST.with(|c| if let Ok(mut st) = c.try_borrow_mut() {
        apply_row_icon(&mut st, dir, i, name, is_dir, icon);
    });
}

fn row_icon_with(cell: &RefCell<State>, i: usize, resolve: impl FnOnce(&PathBuf, bool) -> i32) -> i32 {
    let snap = cell.try_borrow().ok().and_then(|st| {
        let r = st.rows.get(i)?;
        if r.hdr { return Some(Err(I_IMAGENONE)); }
        if r.icon >= 0 { return Some(Err(r.icon)); }
        Some(Ok((st.dir.clone(), r.name.clone(), r.dir)))
    });
    let (dir, name, is_dir) = match snap {
        Some(Ok(v)) => v,
        Some(Err(idx)) => return idx,
        None => return -1,
    };
    let idx = resolve(&dir.join(&name), is_dir);
    if let Ok(mut st) = cell.try_borrow_mut() {
        apply_row_icon(&mut st, &dir, i, &name, is_dir, idx);
    }
    idx
}

/// Returns the cached system icon index for row `i`, resolving it outside `ST`'s borrow so Shell COM re-entrancy cannot panic (#722).
pub(super) fn row_icon(i: usize) -> i32 {
    ST.with(|c| row_icon_with(c, i, icon_of))
}

/// The tabs are painted by the chrome window from State.tabs: "setting a tab's text" is just a repaint.
pub(super) fn tab_text(tab: HWND, _i: usize, _text: &str, _insert: bool) {
    if !tab.is_null() { unsafe { InvalidateRect(tab, ptr::null(), 0) }; }
}

/// Strips a Windows shortcut extension (`.lnk` / `.url` / `.pif`) when a non-empty stem precedes it.
fn strip_link_ext(name: &str) -> &str {
    let Some(i) = name.len().checked_sub(4).filter(|&i| i > 0 && name.is_char_boundary(i)) else { return name };
    let (stem, ext) = name.split_at(i);
    if !stem.ends_with(['\\', '/']) && [".lnk", ".url", ".pif"].iter().any(|x| ext.eq_ignore_ascii_case(x)) { stem } else { name }
}

/// Display text of a row: shortcuts always hide their `.lnk` / `.url` / `.pif` extension (matching Explorer),
/// and desktop rows also reduce public-desktop paths to the file name and localize the Recycle Bin.
pub(super) fn shown_name(name: &str, desktop: bool) -> String {
    display_label(name, desktop, ui::searching())
}

/// The text of a row: the file name alone on the desktop and for search results (their rows carry whole paths), the
/// row's own name otherwise.
fn display_label(name: &str, desktop: bool, search: bool) -> String {
    if desktop && name == BIN { return t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик").to_string(); }
    if desktop { if let Some(n) = crate::display_name(name) { return n; } } // the other namespace rows (desk_sys.rs)
    // the file name of a `&str` path is a part of it, so `to_str` cannot fail: one copy, made after the extension is cut
    let shown = if desktop || search { std::path::Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or(name) } else { name };
    if desktop { strip_link_ext(shown) } else { shown }.to_string()
}

/// Whether `name`, lowercased, begins with `lower` (already lowercase). Only as much of `name` is lowercased as `lower`
/// is long, and nothing is copied. 'Σ' lowercases by what follows it (a final 'ς'), so a name with one is converted whole.
fn starts_with_lower(name: &str, lower: &str) -> bool {
    if name.contains('Σ') { return name.to_lowercase().starts_with(lower); }
    let mut have = name.chars().flat_map(char::to_lowercase);
    lower.chars().all(|c| have.next() == Some(c))
}

/// Type-ahead of the virtual list (LVN_ODFINDITEM): the first row at or after `start` whose name begins with `typed`, wrapping
/// round to the top. Case is ignored; `names_at(i)` is empty for the date-group heading rows, which are never a match. A list
/// with LVS_OWNERDATA asks us because it has no items of its own to search: unanswered, it always lands on the first row.
pub(super) fn find_row<N: IntoIterator<Item = String>>(len: usize, start: usize, typed: &str, names_at: impl Fn(usize) -> N) -> Option<usize> {
    let typed = typed.to_lowercase();
    if typed.is_empty() || len == 0 { return None; }
    (0..len).map(|k| (start.min(len) + k) % len).find(|&i| names_at(i).into_iter().any(|n| starts_with_lower(&n, &typed)))
}

pub(super) fn this_pc(path: &Path) -> bool { path.as_os_str() == THIS_PC }

pub(super) fn pc_label() -> &'static str { t!("Этот компьютер", "This PC", ar: "هذا الكمبيوتر", ja: "PC", pt: "Este Computador", zh: "此电脑", es: "Este equipo", de: "Dieser PC", fr: "Ce PC", tr: "Bu Bilgisayar", tw: "本機", ko: "내 PC", uk: "Цей ПК") }

pub(super) fn address_text(path: &Path) -> String {
    if this_pc(path) { pc_label().into() } else { path.to_string_lossy().into_owned() }
}

pub(super) fn window_target() -> (PathBuf, Option<String>) {
    if namespace_target().as_deref().is_some_and(is_this_pc_address) { (THIS_PC.into(), None) } else { start_target() }
}

pub(super) fn up_target(path: &Path) -> Option<PathBuf> {
    if unc_server(path).is_some() { return Some(THIS_PC.into()); } // \\server: up to This PC
    if let Some(server) = unc_root_server(path) { return Some(PathBuf::from(format!(r"\\{server}"))); } // \\server\share: up to the server's shares
    path.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
        .or_else(|| path.has_root().then(|| THIS_PC.into()))
}

pub(super) fn showing_drives() -> bool { !ui::searching() && this_pc(&cur_dir()) }

pub(super) fn drive_at(i: isize) -> Option<PathBuf> {
    ST.with_borrow(|st| usize::try_from(i).ok().and_then(|i| st.rows.get(i)).map(|r| PathBuf::from(&r.name)))
}

pub(super) fn label(dir: &PathBuf) -> String {
    if this_pc(dir) { return pc_label().into(); }
    dir.file_name().map_or_else(|| dir.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

pub(super) fn col(list: HWND, i: i32, text: &str, width: i32) {
    let mut t = w(text);
    let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
    c.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT; c.pszText = t.as_mut_ptr(); c.cx = width;
    c.fmt = LVCFMT_LEFT; // every column, Size included, is drawn left-aligned by `list_draw`
    put(list, LVM_INSERTCOLUMNW, i as usize, &c as *const _ as isize);
}


mod closed;
mod tabs;
mod typed; pub(super) use typed::typed_path;
mod view;
pub(super) use closed::{Closed, tab_open_front, tab_put_back, tab_reopen};
pub(super) use tabs::{parse_tab_move, tab_close, tab_close_at, tab_detach, tab_drop_index, tab_give, tab_insert, tab_move, tab_new, tab_open, tab_select, tab_show};
pub(super) use view::{apply_folder_view, replace_normal_imagelist, rescale_thumbs, set_thumb_size, set_thumbs, toggle_compact, toggle_view, zoom};

#[cfg(test)]
pub(super) fn sample_state(dir: &str, names: &[&str]) -> RefCell<State> {
    RefCell::new(State {
        list: ptr::null_mut(), main_list: ptr::null_mut(), glist: ptr::null_mut(), grouped_icons: false, groups: vec![], collapsed: Default::default(), hidden: vec![], ghiml: 0, tab: ptr::null_mut(), edit: ptr::null_mut(),
        dir: PathBuf::from(dir), labels: vec![],
        rows: names.iter().map(|&n| Row { display_date: None, name: n.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect(),
        thumbs: false, himl: 0, tabs: vec![], active: 0, hist: Hist::default(),
    })
}

#[cfg(test)]
mod address_cmd_tests {
    use super::*;

    #[test]
    fn splits_bare_commands_and_rejects_paths_and_urls() {
        assert_eq!(split_address_cmd("cmd"), Some(("cmd", "")));
        assert_eq!(split_address_cmd("  code .  "), Some(("code", ".")));
        assert_eq!(split_address_cmd("wt -d ."), Some(("wt", "-d .")));
        assert_eq!(split_address_cmd(""), None);
        assert_eq!(split_address_cmd("https://example.com"), None);
        assert_eq!(split_address_cmd("ms-settings:display"), None);
        assert_eq!(split_address_cmd("shell:ControlPanelFolder"), None);
        assert_eq!(split_address_cmd(r"C:\missing\folder"), None);
        assert_eq!(split_address_cmd(r"\\server\share"), None);
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn expands_folder_variables_not_commands_or_literal_paths() {
        let variable = "WINRUST_TEST_ADDRESS_1932";
        let folder = r"C:\WinRust QA\Données";
        // This changes only the unique environment variable of this Windows test process.
        unsafe { std::env::set_var(variable, folder); std::env::set_var("WINRUST TEST ADDRESS 1932", folder); }
        let with_tail = address_path(r"%winrust_test_address_1932%\Sub folder");
        let bare = address_path("%WINRUST_TEST_ADDRESS_1932%");
        let custom_name = address_path("%WINRUST TEST ADDRESS 1932%");
        let literal = address_path(r"C:\%WINRUST_TEST_ADDRESS_1932%");
        let command = address_path("cmd /k echo %WINRUST_TEST_ADDRESS_1932%");
        unsafe { std::env::set_var(variable, "cmd"); }
        let nonabsolute = address_path("%WINRUST_TEST_ADDRESS_1932%");
        unsafe { std::env::remove_var(variable); std::env::remove_var("WINRUST TEST ADDRESS 1932"); }
        assert_eq!(with_tail, PathBuf::from(folder).join("Sub folder"));
        assert_eq!(bare, PathBuf::from(folder));
        assert_eq!(custom_name, PathBuf::from(folder));
        assert_eq!(literal, PathBuf::from(r"C:\%WINRUST_TEST_ADDRESS_1932%"));
        assert_eq!(command, PathBuf::from("cmd /k echo %WINRUST_TEST_ADDRESS_1932%"));
        assert_eq!(nonabsolute, PathBuf::from("%WINRUST_TEST_ADDRESS_1932%"));
        assert_eq!(address_path("%WINRUST_TEST_ADDRESS_1932%"), PathBuf::from("%WINRUST_TEST_ADDRESS_1932%"));
        assert_eq!(split_address_cmd("%WINRUST_TEST_ADDRESS_1932%"), None);
    }

    #[test]
    fn a_drive_without_a_backslash_is_its_root() {
        // PathBuf equality looks at components: check the spelling that file names are joined to
        assert_eq!(address_path("d:").as_os_str(), r"d:\");
        let variable = "WINRUST_TEST_DRIVE";
        unsafe { std::env::set_var(variable, "D:"); } // as %SystemDrive% and %HOMEDRIVE% are
        let (expanded, inside) = (address_path("%WINRUST_TEST_DRIVE%"), address_path(r"%WINRUST_TEST_DRIVE%\Games"));
        unsafe { std::env::remove_var(variable); }
        assert_eq!(expanded.as_os_str(), r"D:\");
        assert_eq!(inside.as_os_str(), r"D:\Games");
        assert_eq!(up_target(&address_path("d:")), Some(PathBuf::from(THIS_PC)));
        for other in [":", "dd:", "é:", "cmd", r"D:\Games"] { assert_eq!(address_path(other).as_os_str(), other); }
    }
}

#[cfg(test)]
mod icon_reentrancy_tests {
    use super::*;

    #[test]
    fn row_icon_drops_borrow_before_resolving() {
        let cell = sample_state(r"C:\Desktop", &["app.lnk"]);
        let idx = row_icon_with(&cell, 0, |_, _| {
            // Simulates a Shell COM message pump re-entering the window proc and borrowing ST mutably.
            assert_eq!(cell.borrow_mut().rows.len(), 1);
            42
        });
        assert_eq!(idx, 42);
        assert_eq!(cell.borrow().rows[0].icon, 42);
        // Subsequent lookup hits cache without invoking resolve again.
        assert_eq!(row_icon_with(&cell, 0, |_, _| panic!("must use cached icon")), 42);
    }

    #[test]
    fn row_icon_ignores_stale_write_after_reentrant_reload() {
        let cell = sample_state(r"C:\Desktop", &["old.lnk"]);
        let idx = row_icon_with(&cell, 0, |_, _| {
            cell.borrow_mut().rows[0].name = "new.lnk".into();
            7
        });
        assert_eq!(idx, 7);
        assert_eq!(cell.borrow().rows[0].icon, -1, "renamed/replaced row must not get stale icon");

        let moved = sample_state(r"C:\Desktop", &["app.lnk"]);
        row_icon_with(&moved, 0, |_, _| {
            moved.borrow_mut().dir = PathBuf::from(r"C:\Other");
            9
        });
        assert_eq!(moved.borrow().rows[0].icon, -1, "different folder must not get stale icon");
    }
}

#[cfg(test)]
mod name_tests {
    use super::{display_label, starts_with_lower};

    #[test]
    fn prefix_match_agrees_with_lowercasing_the_whole_name() {
        let names = ["Documentos", "DOCS.txt", "Música", "ΟΔΟΣ", "ΟΔΟΣΑ", "Σ", "İstanbul", "STRASSE", "Straße", "ǅemal", "", "a"];
        let typed = ["", "d", "doc", "docs.txt!", "mú", "οδος", "οδοσ", "οδοσα", "σ", "ς", "i", "i\u{307}s", "str", "straß", "ǆe", "a"];
        for name in names {
            for t in typed {
                let t = t.to_lowercase();
                assert_eq!(starts_with_lower(name, &t), name.to_lowercase().starts_with(&t), "{name:?} / {t:?}");
            }
        }
    }

    #[test]
    fn only_desktop_labels_hide_the_shortcut_extension() {
        assert_eq!(display_label(r"C:\Users\Public\Desktop\Steam.lnk", true, false), "Steam");
        assert_eq!(display_label(r"C:\x\Steam.lnk", false, false), r"C:\x\Steam.lnk");
        assert_eq!(display_label(r"C:\", true, false), r"C:\"); // no file name: the whole text
        assert_eq!(display_label(r"C:\x\.lnk", true, false), ".lnk");
    }

    #[test]
    fn search_results_show_the_file_name_not_the_whole_path() {
        // search rows carry absolute paths (finding.rs): the column shows the last part
        assert_eq!(display_label(r"C:\Users\me\Documents\report.txt", false, true), "report.txt");
        assert_eq!(display_label(r"C:\Users\me\Downloads\tool.lnk", false, true), "tool.lnk");
        // a folder listing keeps its own row names
        assert_eq!(display_label("report.txt", false, false), "report.txt");
        // the desktop shortens too
        assert_eq!(display_label("report.txt", true, false), "report.txt");
    }
}
