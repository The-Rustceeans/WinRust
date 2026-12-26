//! The wallpaper as the BMP the rust-explorer desktop paints (%LOCALAPPDATA%\rs-shell\wallpaper.bmp). rs-shell makes it at
//! sign-in; the desktop makes it again when the wallpaper changes while it runs (#188).
use std::{path::{Path, PathBuf}, ptr, time::SystemTime};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// GDI+ decodes any format it knows and saves a BMP (what the desktop paints without explorer's transcoder).
fn to_bmp(src: &str, dst: &Path) {
    use windows_sys::{core::GUID, Win32::Graphics::GdiPlus::*};
    const BMP: GUID = GUID { data1: 0x557C_F400, data2: 0x1A04, data3: 0x11D3, data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E] }; // image/bmp encoder
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &input, ptr::null_mut()) != 0 {
            return;
        }
        let mut img = ptr::null_mut();
        if GdipLoadImageFromFile(wide(src).as_ptr(), &mut img) == 0 {
            GdipSaveImageToFile(img, wide(&dst.to_string_lossy()).as_ptr(), &BMP, ptr::null());
            GdipDisposeImage(img);
        }
        GdiplusShutdown(token);
    }
}

fn value() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW};
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(r"Control Panel\Desktop").as_ptr(), wide("WallPaper").as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    if r != 0 { return None; }
    buf.truncate((len as usize / 2).saturating_sub(1));
    Some(String::from_utf16_lossy(&buf)).filter(|s| !s.trim().is_empty())
}

/// The picture to show: the WallPaper value, else Explorer's own decoded copy (Spotlight, slideshow and a moved or deleted
/// source still leave it). None = a solid colour.
fn source() -> Option<PathBuf> {
    let transcoded = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"));
    value().map(PathBuf::from).into_iter().chain(transcoded).find(|p| p.is_file())
}

fn copy_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("rs-shell").join("wallpaper.bmp"))
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// How a static desktop wallpaper is laid over the screens, matching Windows' `HKCU\Control Panel\Desktop`
/// (`WallpaperStyle` and `TileWallpaper`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Fill, Fit, Stretch, Tile, Center, Span }

impl Fit {
    /// All six Windows wallpaper fit modes, in the order Settings offers them.
    pub const ALL: [Fit; 6] = [Fit::Fill, Fit::Fit, Fit::Stretch, Fit::Tile, Fit::Center, Fit::Span];

    /// `(WallpaperStyle, TileWallpaper)` registry values for this fit mode.
    pub const fn reg_values(self) -> (&'static str, &'static str) {
        match self {
            Fit::Fill => ("10", "0"),
            Fit::Fit => ("6", "0"),
            Fit::Stretch => ("2", "0"),
            Fit::Tile => ("0", "1"),
            Fit::Center => ("0", "0"),
            Fit::Span => ("22", "0"),
        }
    }
}

/// Decodes `WallpaperStyle` and `TileWallpaper` from `Control Panel\Desktop` into a `Fit`.
pub fn fit_of(style: Option<&str>, tile: Option<&str>) -> Fit {
    let style = style.map(str::trim);
    let tile = tile.map_or("0", str::trim);
    match (style, tile) {
        (Some("22"), _) => Fit::Span,
        (Some("10"), _) => Fit::Fill,
        (Some("6"), _) => Fit::Fit,
        (Some("2"), _) => Fit::Stretch,
        (None | Some("0" | ""), "1") => Fit::Tile,
        (Some("0"), _) => Fit::Center,
        _ => Fit::Fill,
    }
}

const DESKTOP_KEY: &str = r"HKCU\Control Panel\Desktop";

/// Reads the wallpaper fit mode from a registry key (`HKCU\Control Panel\Desktop` in production).
pub fn read_fit_from(key: &str) -> Fit {
    fit_of(crate::reg::get_text(key, "WallpaperStyle").as_deref(), crate::reg::get_text(key, "TileWallpaper").as_deref())
}

/// Writes `fit`'s `WallpaperStyle` and `TileWallpaper` pair to a registry key, rolling back on partial failure.
pub fn write_fit_to(key: &str, fit: Fit) -> bool {
    let (style, tile) = fit.reg_values();
    let old_style = crate::reg::get_text(key, "WallpaperStyle");
    if !crate::reg::set_text(key, "WallpaperStyle", style) {
        return false;
    }
    if !crate::reg::set_text(key, "TileWallpaper", tile) {
        match old_style {
            Some(old) => { let _ = crate::reg::set_text(key, "WallpaperStyle", &old); }
            None => { let _ = crate::reg::delete_value(key, "WallpaperStyle"); }
        }
        return false;
    }
    true
}

/// Reads the user's current wallpaper fit mode from `HKCU\Control Panel\Desktop`.
pub fn fit() -> Fit {
    read_fit_from(DESKTOP_KEY)
}

/// Writes `fit` to `HKCU\Control Panel\Desktop` and notifies Windows and `rust-explorer` to redraw the wallpaper.
pub fn set_fit(fit: Fit) -> bool {
    if !write_fit_to(DESKTOP_KEY, fit) {
        return false;
    }
    notify_fit_change();
    true
}

/// Tells Windows (when Explorer is the shell) and `rust-explorer` (when it is the desktop) to re-apply the wallpaper fit.
fn notify_fit_change() {
    if let Some(p) = value().filter(|p| Path::new(p).is_file()) {
        if set(&p) {
            return;
        }
    }
    // No regular WallPaper file (e.g. per-monitor overrides or transcoded fallback) or SPI failed:
    // broadcast WM_SETTINGCHANGE(SPI_SETDESKWALLPAPER) on a worker thread so rust-explorer reloads immediately.
    std::thread::spawn(|| {
        use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SPI_SETDESKWALLPAPER, SendMessageTimeoutW, WM_SETTINGCHANGE};
        let what = wide(r"Control Panel\Desktop");
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, SPI_SETDESKWALLPAPER as usize, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, ptr::null_mut()) };
    });
}

/// Sets the Windows desktop wallpaper to the given image file (any format GDI+ decodes).
pub fn set(path: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
    let w = wide(path);
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_ptr() as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) != 0 }
}

/// Changes when another picture is chosen or the current one is rewritten.
pub fn stamp() -> (Option<PathBuf>, Option<SystemTime>) {
    let src = source();
    let time = src.as_deref().and_then(modified);
    (src, time)
}

/// Whether GDI+ can open the picture. One it cannot read would leave the desktop black.
pub fn readable(p: &Path) -> bool {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &input, ptr::null_mut()) != 0 {
            return false;
        }
        let mut img = ptr::null_mut();
        let ok = GdipLoadImageFromFile(wide(&p.to_string_lossy()).as_ptr(), &mut img) == 0;
        if ok { GdipDisposeImage(img); }
        GdiplusShutdown(token);
        ok
    }
}

const BACKGROUND: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers";

/// Windows is set to a desktop slideshow (0 = picture, 1 = solid colour, 2 = slideshow, 3 = Spotlight).
pub fn slideshow() -> bool {
    crate::reg::get_dword(BACKGROUND, "BackgroundType") == Some(2)
}

/// The user chose one picture: the slideshow must not replace it at its next turn (#1934).
pub fn end_slideshow() {
    if slideshow() { crate::reg::set_dword(BACKGROUND, "BackgroundType", 0); }
}

/// What the desktop shows: the common picture, then each screen's own, with the time each file was written.
pub type Stamps = Vec<(String, Option<PathBuf>, Option<SystemTime>)>;

/// Changes when `stamp` does, for the common picture or for a screen's own.
pub fn stamps() -> Stamps {
    let (src, time) = stamp();
    let own = screens().into_iter().map(|(key, p)| { let time = modified(&p); (key, Some(p), time) });
    [(String::new(), src, time)].into_iter().chain(own).collect()
}

/// `stamp` for the screen `key`: its own picture, else the common one (also when its own file is gone).
pub fn screen_stamp(key: &str) -> (Option<PathBuf>, Option<SystemTime>) {
    let own = screens().into_iter().find(|(k, p)| k.eq_ignore_ascii_case(key) && p.is_file());
    own.map_or_else(stamp, |(_, p)| { let time = modified(&p); (Some(p), time) })
}

/// The screens with a picture of their own: `monitor key<TAB>file`, one per line.
fn screens_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\wallpaper-screens.txt"))
}

fn parse_screens(s: &str) -> Vec<(String, PathBuf)> {
    s.lines().filter_map(|l| l.split_once('\t')).filter(|(k, p)| !k.is_empty() && !p.is_empty()).map(|(k, p)| (k.to_owned(), PathBuf::from(p))).collect()
}

/// `list` with the picture `p` for the screen `key` (device paths do not keep their case the same everywhere).
fn with_screen(mut list: Vec<(String, PathBuf)>, key: &str, p: &Path) -> Vec<(String, PathBuf)> {
    list.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
    list.push((key.to_owned(), p.to_owned()));
    list
}

pub fn screens() -> Vec<(String, PathBuf)> {
    screens_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| parse_screens(&s)).unwrap_or_default()
}

/// Gives the screen `key` a picture of its own; the other screens keep theirs.
pub fn set_screen(key: &str, p: &Path) -> std::io::Result<()> {
    let f = screens_file().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(f.parent().unwrap_or(&f))?;
    let list = with_screen(screens(), key, p);
    std::fs::write(f, list.iter().map(|(k, p)| format!("{k}\t{}\n", p.display())).collect::<String>())
}

/// Every screen shows the common picture again.
pub fn clear_screens() -> std::io::Result<()> {
    match screens_file().map(std::fs::remove_file) {
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The picture file as an HBITMAP the caller deletes. 0 = missing, or not a picture GDI+ reads.
pub fn bitmap(p: &Path) -> isize {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &input, ptr::null_mut()) != 0 {
            return 0;
        }
        let (mut img, mut bmp) = (ptr::null_mut(), ptr::null_mut());
        if GdipCreateBitmapFromFile(wide(&p.to_string_lossy()).as_ptr(), &mut img) == 0 {
            GdipCreateHBITMAPFromBitmap(img, &mut bmp, 0xFF00_0000);
            GdipDisposeImage(img.cast());
        }
        GdiplusShutdown(token);
        bmp as isize
    }
}

/// Makes the BMP and returns the file to show. A failed conversion leaves no stale or missing path behind: the old code
/// then pointed Windows at a file that did not exist, and the desktop went black until the next reboot (#108, #111).
/// `changed`: the wallpaper was just switched, so the copy is stale even if the new picture is an older file.
pub fn bmp(changed: bool) -> Option<PathBuf> {
    let src = source()?;
    let dst = copy_path()?;
    // the system wallpaper may be our own copy (rs-shell sets it): removing it here would delete the source
    if src.to_string_lossy().eq_ignore_ascii_case(&dst.to_string_lossy()) {
        return Some(src);
    }
    std::fs::create_dir_all(dst.parent()?).ok()?;
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("bmp")) {
        let _ = std::fs::remove_file(&dst); // the desktop must not keep painting an old conversion
        let _ = std::fs::copy(&src, &dst);
        return Some(src);
    }
    if changed || !dst.is_file() || modified(&dst) < modified(&src) {
        let _ = std::fs::remove_file(&dst);
        to_bmp(&src.to_string_lossy(), &dst);
    }
    dst.is_file().then_some(dst)
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_six_fit_modes_round_trip_through_registry_values() {
        use super::{Fit, fit_of, read_fit_from, wide, write_fit_to};
        let expected = [
            (Fit::Fill, "10", "0"),
            (Fit::Fit, "6", "0"),
            (Fit::Stretch, "2", "0"),
            (Fit::Tile, "0", "1"),
            (Fit::Center, "0", "0"),
            (Fit::Span, "22", "0"),
        ];
        assert_eq!(Fit::ALL.len(), expected.len());
        for (mode, style, tile) in expected {
            assert_eq!(mode.reg_values(), (style, tile));
            assert_eq!(fit_of(Some(style), Some(tile)), mode);
        }

        let sub = format!(r"Software\winrust-wall-fit-test-{}", std::process::id());
        let key = format!(r"HKCU\{sub}");
        for (mode, style, tile) in expected {
            assert!(write_fit_to(&key, mode));
            assert_eq!(crate::reg::get_text(&key, "WallpaperStyle").as_deref(), Some(style));
            assert_eq!(crate::reg::get_text(&key, "TileWallpaper").as_deref(), Some(tile));
            assert_eq!(read_fit_from(&key), mode);
        }
        unsafe { windows_sys::Win32::System::Registry::RegDeleteTreeW(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, wide(&sub).as_ptr()) };
        assert_eq!(read_fit_from(&key), Fit::Fill); // missing key defaults to Fill
    }

    #[test]
    fn a_screen_keeps_one_picture_of_its_own() {
        use std::path::{Path, PathBuf};
        let list = super::parse_screens("A\tC:\\a b.png\r\nbroken line\n\tC:\\x.png\nB\tC:\\b.jpg\n");
        assert_eq!(list, [("A".to_owned(), PathBuf::from(r"C:\a b.png")), ("B".to_owned(), PathBuf::from(r"C:\b.jpg"))]);
        let list = super::with_screen(list, "a", Path::new(r"C:\new.png"));
        assert_eq!(list, [("B".to_owned(), PathBuf::from(r"C:\b.jpg")), ("a".to_owned(), PathBuf::from(r"C:\new.png"))]);
    }

    #[test]
    fn a_missing_picture_gives_no_bitmap() {
        assert_eq!(super::bitmap(std::path::Path::new(r"C:\no such picture.png")), 0);
    }

    #[test]
    fn a_missing_picture_is_not_readable() {
        assert!(!super::readable(std::path::Path::new(r"C:\no such picture.png")));
    }

    #[test]
    fn converts_a_jpeg_to_bmp() {
        let src = r"C:\Windows\Web\Wallpaper\Windows\img0.jpg";
        if !std::path::Path::new(src).is_file() {
            return;
        }
        let dst = std::env::temp_dir().join("winrust-wallpaper-test.bmp");
        let _ = std::fs::remove_file(&dst);
        super::to_bmp(src, &dst);
        assert_eq!(&std::fs::read(&dst).unwrap()[..2], b"BM");
        let _ = std::fs::remove_file(dst);
    }
}
