#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::nav_pins::NAV;
use std::cell::{Cell, RefCell};

/// The installed Linux distributions, from the registry: asking the \\wsl.localhost share would start them.
pub(crate) fn wsl_distros() -> Vec<String> {
    use windows_sys::Win32::System::Registry::*;
    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let (mut out, mut k) = (vec![], ptr::null_mut());
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, w(LXSS).as_ptr(), 0, KEY_READ, &mut k) != 0 { return out; }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 64], 64u32);
            if RegEnumKeyExW(k, i, name.as_mut_ptr(), &mut n, ptr::null(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) != 0 { break; }
            let key = format!(r"HKCU\{LXSS}\{}", String::from_utf16_lossy(&name[..n as usize]));
            out.extend(winrust_common::reg::get_text(&key, "DistributionName").filter(|d| !d.starts_with("docker-desktop")));
        }
        RegCloseKey(k);
    }
    out
}

pub(crate) struct Drive { pub(crate) root: String, pub(crate) title: String, pub(crate) kind: &'static str, pub(crate) cap: Option<(u64, u64)>, pub(crate) icon: SHSTOCKICONID, pub(crate) sys: i32 } // sys: the row's icon in the system image list (the drive's own, else the stock one), -1 = none

thread_local! { pub(crate) static DRIVES: RefCell<Vec<Drive>> = const { RefCell::new(Vec::new()) }; }

pub(crate) fn drive_inventory() -> Vec<Drive> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    let mut drives = Vec::new();
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 { continue; }
            let letter = (b'A' + i as u8) as char;
            let root = format!("{letter}:\\");
            let path = w(&root);
            let (kind, icon) = match GetDriveTypeW(path.as_ptr()) {
                2 => (t!("Съёмный диск", "Removable drive", ar: "محرك أقراص قابل للإزالة", ja: "リムーバブル ドライブ", pt: "Unidade removível", zh: "可移动驱动器", es: "Unidad extraíble", tw: "卸除式磁碟機", uk: "Знімний диск", fr: "Lecteur amovible", de: "Wechseldatenträger", tr: "Çıkarılabilir sürücü", it: "Unità rimovibile"), SIID_DRIVEREMOVE),
                3 => (t!("Локальный диск", "Local disk", ar: "قرص محلي", ja: "ローカル ディスク", pt: "Disco local", zh: "本地磁盘", es: "Disco local", de: "Lokaler Datenträger", fr: "Disque local", tr: "Yerel disk", tw: "本機磁碟", uk: "Локальний диск", it: "Disco locale"), SIID_DRIVEFIXED),
                4 => (t!("Сетевой диск", "Network drive", ar: "محرك أقراص الشبكة", ja: "ネットワーク ドライブ", pt: "Unidade de rede", zh: "网络驱动器", es: "Unidad de red", tw: "網路磁碟機", uk: "Мережевий диск", fr: "Lecteur réseau", de: "Netzlaufwerk", tr: "Ağ sürücüsü", it: "Unità di rete"), SIID_DRIVENET),
                5 => (t!("Оптический диск", "Optical drive", ar: "محرك الأقراص الضوئية", ja: "光学ドライブ", pt: "Unidade ótica", zh: "光驱", es: "Unidad óptica", tw: "光碟機", uk: "Оптичний дисковод", fr: "Lecteur optique", de: "Optisches Laufwerk", tr: "Optik sürücü", it: "Unità ottica"), SIID_DRIVECD),
                6 => (t!("RAM-диск", "RAM disk", ar: "قرص RAM", ja: "RAM ディスク", pt: "Disco RAM", zh: "内存盘", es: "Disco RAM", tw: "RAM 磁碟", uk: "RAM-диск", fr: "Disque RAM", de: "RAM-Datenträger", tr: "RAM diski", it: "Disco RAM"), SIID_DRIVEFIXED),
                _ => continue,
            };
            // Do not query a network share's metadata: an unavailable share can stall the UI.
            let mut label = [0u16; 64];
            let mut cap = None;
            if icon != SIID_DRIVENET && GetVolumeInformationW(path.as_ptr(), label.as_mut_ptr(), label.len() as u32,
                ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), 0) != 0
            {
                cap = capacity(&root);
            }
            let mut label = wstr(label.as_ptr());
            if icon == SIID_DRIVENET {
                // the local redirector's table, not the server: a dead share answers at once (#1109)
                let (local, mut remote) = (w(&format!("{letter}:")), [0u16; 300]);
                let mut len = remote.len() as u32;
                if windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW(local.as_ptr(), remote.as_mut_ptr(), &mut len) == 0 {
                    let remote = wstr(remote.as_ptr());
                    label = share_label(&remote).or_else(|| share_title(&remote)).unwrap_or_default();
                }
            }
            let name = if label.is_empty() { kind } else { &label };
            // The drive's own icon, as Explorer shows it (Windows logo on the system drive, Google Drive, a stick's autorun icon).
            // A network drive keeps the stock icon: asking the shell about a dead share can stall the UI.
            let sys = if icon == SIID_DRIVENET { -1 } else { own_icon(&path) };
            let sys = if sys >= 0 { sys } else { stock_icon(icon) };
            drives.push(Drive { root, title: format!("{name} ({letter}:)"), kind, cap, icon, sys });
        }
    }
    drives
}

/// (free, total) bytes of the drive with root `root`; None when Windows cannot tell.
fn capacity(root: &str) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let (mut free, mut total) = (0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(w(root).as_ptr(), &mut free, &mut total, ptr::null_mut()) };
    (ok != 0 && total > 0).then_some((free, total))
}

/// What a drive's capacity looks like: the sizes in words, and the bar. Every program that writes anything moves the free
/// space, and most of the time none of this changes.
fn shown(cap: (u64, u64)) -> (String, String, String, u128) {
    (size_text(cap.0), size_text(cap.1), free_text(cap), cap.0 as u128 * 1000 / cap.1.max(1) as u128)
}

/// Takes the new capacity of each drive that had one, if it looks different; true if any does. A drive without one is not
/// asked: a network share can stall the UI, and an empty reader gets its own refresh when a card goes in. A failed read keeps
/// the old value.
fn update_capacity(drives: &mut [Drive], read: impl Fn(&str) -> Option<(u64, u64)>) -> bool {
    let mut changed = false;
    for d in drives.iter_mut().filter(|d| d.cap.is_some()) {
        if let Some(cap) = read(&d.root).filter(|&c| d.cap != Some(c) && d.cap.map(shown) != Some(shown(c))) {
            d.cap = Some(cap);
            changed = true;
        }
    }
    changed
}

/// Free space moves while the window is open (#1746): reads it again for the drive rows and the left pane.
/// True if something changed, so that the caller repaints the list.
pub(crate) fn refresh_capacity() -> bool {
    if !DRIVES.with_borrow_mut(|drives| update_capacity(drives, capacity)) { return false; }
    NAV.with_borrow_mut(|nav| {
        for it in nav.iter_mut().filter(|it| it.cap.is_some()) {
            if let Some((_, _, cap)) = it.path.to_str().and_then(drive_info) { it.cap = cap; }
        }
    });
    nav_dirty();
    true
}

/// `\\server\share` as Explorer names a mapped drive: `share (\\server)`.
pub(crate) fn share_title(remote: &str) -> Option<String> {
    let (server, share) = remote.strip_prefix(r"\\")?.trim_end_matches('\\').split_once('\\')?;
    (!server.is_empty() && !share.is_empty()).then(|| format!(r"{share} (\\{server})"))
}

/// The name the user gave a mapped drive in Explorer (#1932). It is kept per share, not per letter.
fn share_label(remote: &str) -> Option<String> {
    winrust_common::reg::get_text(&share_label_key(remote), "_LabelFromReg").filter(|l| !l.trim().is_empty())
}

/// Explorer names the share's key after its path, with `#` for each `\`: `\\nas\leo` -> `##nas#leo`.
fn share_label_key(remote: &str) -> String {
    format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\MountPoints2\{}", remote.trim_end_matches('\\').replace('\\', "#"))
}

/// System image-list index of a drive root's own icon (`root` is a NUL-terminated wide string); -1 = the shell has none.
pub(crate) fn own_icon(root: &[u16]) -> i32 {
    let mut fi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe { SHGetFileInfoW(root.as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON) };
    if ok != 0 { fi.iIcon } else { -1 }
}

/// System image-list index of a stock icon; -1 = none.
pub(crate) fn stock_icon(id: SHSTOCKICONID) -> i32 {
    let mut info = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
    if unsafe { SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut info) } >= 0 { info.iSysImageIndex } else { -1 }
}

/// The icon a drive row shows: its own, else the stock icon of its kind (both looked up once, in drive_inventory).
pub(crate) fn drive_icon(d: &Drive) -> i32 { d.sys }

/// The system image list's small icons (the same list the file list draws from).
pub(crate) fn small_icons() -> isize {
    thread_local! { static IL: Cell<isize> = const { Cell::new(0) }; }
    if IL.get() == 0 {
        let mut fi: SHFILEINFOW = unsafe { std::mem::zeroed() };
        IL.set(unsafe { SHGetFileInfoW(w("C:\\").as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON) } as isize);
    }
    IL.get()
}

pub fn drive_rows() -> Vec<Row> {
    DRIVES.with_borrow(|drives| drives.iter().map(|d| {
        Row { display_date: None, name: d.root.clone(), dir: true, size: 0, time: 0, icon: drive_icon(d), thumb: -1, hdr: false, grp: -1 }
    }).collect())
}

/// Title, kind and (free, total) bytes of the drive with root `root`, from the last drive_inventory.
pub(crate) fn drive_info(root: &str) -> Option<(String, &'static str, Option<(u64, u64)>)> {
    DRIVES.with_borrow(|drives| drives.iter().find(|d| d.root == root).map(|d| (d.title.clone(), d.kind, d.cap)))
}

/// Classify from the sidebar's inventory without asking the filesystem again.
pub(crate) fn known_local_drive(letter: u8) -> bool {
    DRIVES.with_borrow(|drives| drives.iter().any(|d| d.root.as_bytes()[0].eq_ignore_ascii_case(&letter) && d.icon != SIID_DRIVENET))
}

pub fn drive_text(root: &str, column: i32) -> String {
    DRIVES.with_borrow(|drives| drives.iter().find(|d| d.root == root).map_or_else(String::new, |d| match column {
        0 => d.title.clone(),
        1 => d.cap.map_or_else(String::new, |(free, _)| size_text(free)),
        2 => d.kind.into(),
        _ => d.cap.map_or_else(String::new, |(_, total)| size_text(total)),
    }))
}

/// Not a folder: the left-pane row that opens the "Map network drive" dialog.
pub const MAPDRIVE: &str = "::mapdrive";
/// Not a folder either: the row that folds and unfolds the labelled folders below it.
pub const FAVORITES: &str = "::favorites";
/// Rows below "Favorites"; no other row has this glyph.
pub(crate) const FAVORITE_GLYPH: &str = "\u{E735}";
/// A row of the pane that is no folder: nothing can be dropped on it and it has no menu.
pub fn command_row(p: &Path) -> bool { p.as_os_str() == MAPDRIVE || p.as_os_str() == RECENT || p.as_os_str() == FAVORITES }

/// Whether a left-pane row can be opened in a new tab (middle click): section headings, command rows and Recycle Bin cannot.
pub(crate) fn can_open_nav_in_tab(p: &Path) -> bool {
    !p.as_os_str().is_empty() && !command_row(p) && !crate::is_bin(p)
}

pub fn nav_path(i: usize) -> Option<PathBuf> {
    NAV.with_borrow(|n| n.get(i).map(|x| x.path.clone()).filter(|p| !p.as_os_str().is_empty()))
}

pub fn nav_dirty() {
    let h = NAVWND.get() as HWND;
    if !h.is_null() { unsafe { InvalidateRect(h, ptr::null(), 0) }; }
}

#[cfg(test)]
mod share_title_tests {
    #[test]
    fn a_mapped_drive_is_named_like_in_explorer() {
        assert_eq!(super::share_title(r"\\nas\leo").as_deref(), Some(r"leo (\\nas)"));
        assert_eq!(super::share_title(r"\\nas"), None);
    }

    #[test]
    fn a_share_s_own_name_is_read_from_its_key() {
        for remote in [r"\\nas\leo", r"\\nas\leo\"] {
            assert!(super::share_label_key(remote).ends_with(r"\Explorer\MountPoints2\##nas#leo"));
        }
        assert!(super::share_label_key(r"\\nas\leo\photos").ends_with(r"\##nas#leo#photos"));
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::{Drive, update_capacity};

    fn drive(root: &str, cap: Option<(u64, u64)>) -> Drive {
        Drive { root: root.into(), title: String::new(), kind: "", cap, icon: 0, sys: -1 }
    }

    #[test]
    fn only_drives_with_a_capacity_are_read_again() {
        let mut drives = vec![drive("C:\\", Some((50, 100))), drive("N:\\", None)];
        assert!(update_capacity(&mut drives, |root| { assert_eq!(root, "C:\\"); Some((40, 100)) }));
        assert_eq!((drives[0].cap, drives[1].cap), (Some((40, 100)), None));
        assert!(!update_capacity(&mut drives, |_| Some((40, 100)))); // the same: nothing to repaint
        assert!(!update_capacity(&mut drives, |_| None)); // a failed read keeps what is shown
        assert_eq!(drives[0].cap, Some((40, 100)));
    }

    #[test]
    fn a_few_bytes_that_no_text_shows_are_no_change() {
        const GB: u64 = 1 << 30;
        let mut drives = vec![drive("C:\\", Some((50 * GB, 100 * GB)))];
        assert!(!update_capacity(&mut drives, |_| Some((50 * GB + 4096, 100 * GB))));
        assert!(update_capacity(&mut drives, |_| Some((49 * GB, 100 * GB))));
    }
}

#[cfg(test)]
mod nav_tab_tests {
    use super::{FAVORITES, MAPDRIVE, can_open_nav_in_tab};
    use std::path::Path;

    #[test]
    fn navigable_sidebar_rows_can_open_in_a_new_tab() {
        for p in [
            r"C:\Users\me",
            r"C:\Users\me\Desktop",
            r"C:\Users\me\OneDrive",
            r"C:\",
            r"Z:\",
            r"\\wsl.localhost\Ubuntu\",
            r"\\server\share",
            crate::THIS_PC,
            crate::sh::PORTABLE,
        ] {
            assert!(can_open_nav_in_tab(Path::new(p)), "expected tab-openable: {p}");
        }
    }

    #[test]
    fn non_tab_sidebar_rows_are_rejected() {
        for p in ["", MAPDRIVE, FAVORITES, crate::ui::RECENT, crate::BIN] {
            assert!(!can_open_nav_in_tab(Path::new(p)), "expected non-tab row: {p}");
        }
        assert!(!can_open_nav_in_tab(&Path::new(r"C:\Users\me\Desktop").join(crate::BIN)));
    }
}
