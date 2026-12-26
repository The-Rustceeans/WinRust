//! rust-explorer: the left pane's rows with Explorer's coloured icons instead of the one-colour glyphs (View menu, off by default).
//! The shell reads them on a thread of their own, a row shows its glyph until then.
use super::*;
use std::sync::{Mutex, OnceLock, mpsc};
use windows_sys::Win32::UI::Shell::{SHGFI_PIDL, SIID_FOLDER, SIID_SERVERSHARE};

const FILE: &str = "nav-icons";
const HOME: &str = "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}";
const ONEDRIVE: &str = "::{018D5C66-4533-4307-9B53-224DE2ED1FE6}";
const PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
const NETWORK: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
const LINUX: &str = "::{B2B4A4D1-2754-4140-A2EB-9A76D9D7CDC6}";

static ON: AtomicBool = AtomicBool::new(false);
static INIT: OnceLock<()> = OnceLock::new();
static FOUND: Mutex<Option<HashMap<PathBuf, Found>>> = Mutex::new(None);

/// A row's icon (-1: not read yet, or the shell has none) and whether it was asked for since the rows were read.
struct Found { icon: i32, asked: bool }

fn dir() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("rust-explorer") }

fn load_in(dir: &Path) -> bool { dir.join(FILE).exists() }

fn set_in(dir: &Path, on: bool) {
    let p = dir.join(FILE);
    if on {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(p, "1");
    } else {
        let _ = fs::remove_file(p);
    }
}

/// Coloured icons in the left pane are switched on.
pub(crate) fn on() -> bool {
    INIT.get_or_init(|| ON.store(load_in(&dir()), Relaxed));
    ON.load(Relaxed)
}

pub(crate) fn toggle() {
    let next = !on();
    ON.store(next, Relaxed);
    set_in(&dir(), next);
    nav_dirty();
}

pub(crate) fn label() -> &'static str {
    t!("Цветные значки в левой панели", "Colored icons in the left pane", ja: "左ペインに色付きアイコンを表示", pt: "Ícones coloridos no painel esquerdo", zh: "左侧窗格使用彩色图标", cs: "Barevné ikony v levém panelu", es: "Íconos de colores en el panel izquierdo", de: "Farbige Symbole im linken Bereich", fr: "Icônes en couleur dans le volet gauche", tr: "Sol bölmede renkli simgeler", tw: "左側窗格使用彩色圖示", ko: "왼쪽 창에 컬러 아이콘 표시", uk: "Кольорові значки на лівій панелі", it: "Icone colorate nel riquadro sinistro")
}

/// Where a row's icon comes from.
#[derive(Debug, PartialEq)]
enum Source { Glyph, Shell(PathBuf), Stock(SHSTOCKICONID), Bin }

/// A path on another computer or in a Linux system is never opened for its icon: that could wait for the network or start the system.
fn source(path: &Path, home: &Path, onedrive: Option<&Path>) -> Source {
    let text = path.to_string_lossy();
    match &*text {
        RECENT | FAVORITES => Source::Glyph,
        MAPDRIVE => Source::Shell(NETWORK.into()),
        THIS_PC => Source::Shell(PC.into()),
        t if t == crate::sh::PORTABLE => Source::Glyph,
        t if t.starts_with(r"\\wsl.localhost\") || t.starts_with(r"\\wsl$\") => Source::Shell(LINUX.into()),
        t if t.starts_with(r"\\") => Source::Stock(SIID_SERVERSHARE),
        _ if crate::is_bin(path) => Source::Bin,
        _ if path == home => Source::Shell(HOME.into()),
        _ if Some(path) == onedrive => Source::Shell(ONEDRIVE.into()),
        _ => Source::Shell(path.into()),
    }
}

fn read(path: &Path) -> i32 {
    let home = PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default());
    let on_disk = || Some(own_icon(&w(&path.to_string_lossy()))).filter(|&i| i >= 0).unwrap_or_else(|| stock_icon(SIID_FOLDER)); // a pinned folder that is gone still shows a folder
    match source(path, &home, onedrive().as_deref()) {
        Source::Glyph => -1,
        Source::Bin => icon_of(&path.to_path_buf(), true),
        Source::Stock(id) => stock_icon(id),
        Source::Shell(p) if p == path => on_disk(),
        Source::Shell(p) => match place_icon(&p.to_string_lossy()) {
            -1 if path.is_absolute() && !path.starts_with(r"\\") => on_disk(), // OneDrive's place is there only while it is signed in
            i => i,
        },
    }
}

/// The icon of a place of the shell that is no folder on the disk (`::{...}`); -1 = this Windows has no such place.
fn place_icon(name: &str) -> i32 {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::{Common::ITEMIDLIST, SHParseDisplayName}};
    let (name, mut id) = (w(name), ptr::null_mut::<ITEMIDLIST>());
    if unsafe { SHParseDisplayName(windows::core::PCWSTR(name.as_ptr()), None, &mut id, 0, None) }.is_err() { return -1; }
    let mut fi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe { SHGetFileInfoW(id as *const u16, 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_PIDL | SHGFI_SYSICONINDEX | SHGFI_SMALLICON) };
    unsafe { CoTaskMemFree(Some(id as *const _)) };
    if ok != 0 { fi.iIcon } else { -1 }
}

/// The rows were read again: so are their icons, the old ones stay until then.
pub(crate) fn ask_again() {
    if let Some(found) = FOUND.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { found.values_mut().for_each(|f| f.asked = false); }
}

/// System image-list index of the icon of the row for `path`; -1 = its glyph (switched off, not read yet, or it has none).
pub(crate) fn icon(path: &Path) -> i32 {
    if !on() { return -1; }
    let (icon, asked) = {
        let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
        let found = found.get_or_insert_default();
        match found.get_mut(path) {
            Some(f) => (f.icon, std::mem::replace(&mut f.asked, true)),
            None => { found.insert(path.into(), Found { icon: -1, asked: true }); (-1, false) }
        }
    };
    if !asked { ask(path); }
    icon
}

fn ask(path: &Path) {
    static WORK: OnceLock<mpsc::Sender<(isize, PathBuf)>> = OnceLock::new();
    let work = WORK.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(isize, PathBuf)>();
        let _ = std::thread::Builder::new().spawn(move || unsafe {
            use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            for (nav, path) in rx {
                let icon = read(&path);
                let old = FOUND.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|f| f.get_mut(&path)).map(|f| std::mem::replace(&mut f.icon, icon));
                if old != Some(icon) { InvalidateRect(nav as HWND, ptr::null(), 0); }
            }
        });
        tx
    });
    let _ = work.send((NAVWND.get(), path.into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_s_icon_never_opens_another_computer() {
        let home = Path::new(r"C:\Users\me");
        let of = |p: &str| source(Path::new(p), home, Some(Path::new(r"D:\OneDrive")));
        assert_eq!(of(r"\\nas\media"), Source::Stock(SIID_SERVERSHARE));
        assert_eq!(of(r"\\wsl.localhost\Ubuntu\"), Source::Shell(LINUX.into()));
        assert_eq!(of(MAPDRIVE), Source::Shell(NETWORK.into()));
        assert_eq!(of(r"C:\Users\me"), Source::Shell(HOME.into()));
        assert_eq!(of(r"D:\OneDrive"), Source::Shell(ONEDRIVE.into()));
        assert_eq!(of(r"C:\Users\me\Pictures"), Source::Shell(r"C:\Users\me\Pictures".into()));
        assert_eq!((of(RECENT), of(FAVORITES)), (Source::Glyph, Source::Glyph));
        assert_eq!(of(crate::BIN), Source::Bin);
    }

    #[test]
    fn the_shell_knows_the_icons_of_the_fixed_rows() {
        for p in [PC, NETWORK] { assert!(place_icon(p) >= 0, "{p}"); } // Home is new in Windows 11
        assert!(stock_icon(SIID_SERVERSHARE) >= 0);
    }

    #[test]
    fn the_choice_is_kept() {
        let tmp = std::env::temp_dir().join(format!("winrust-nav-icons-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(!load_in(&tmp), "off when missing");
        set_in(&tmp, true);
        assert!(load_in(&tmp));
        set_in(&tmp, false);
        assert!(!load_in(&tmp));
        let _ = fs::remove_dir_all(&tmp);
    }
}
