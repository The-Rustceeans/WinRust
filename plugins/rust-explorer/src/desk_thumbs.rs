//! Desktop thumbnails for files and folders (#1109). Loaded in the background through
//! IShellItemImageFactory (the Windows thumbnail cache), cached per path for the desktop icon size; until it arrives,
//! or when there is no thumbnail at all, the item keeps its system icon.
#![allow(unsafe_op_in_unsafe_fn)]

use std::{cell::RefCell, collections::HashMap, ffi::c_void, mem::size_of, path::{Path, PathBuf}, ptr, sync::{Arc, Mutex, OnceLock, mpsc::{Sender, channel}}};
use windows::{core::PCWSTR, Win32::{Foundation::SIZE, System::Com::{COINIT_MULTITHREADED, CoInitializeEx}, UI::{Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY}}}};
use windows_sys::Win32::{Graphics::{Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HGDIOBJ, GetObjectW, SRCCOPY, SelectObject}, GdiPlus::{GdipCreateBitmapFromScan0, GdipDisposeImage, GpBitmap, GpImage}}, UI::WindowsAndMessaging::{GA_ROOT, GetAncestor}};
use crate::{desk_alpha, desk_icons::PX_PARGB, w, wm};

const THREADS: usize = 2; // a desktop has a handful of files: two loaders finish them quickly without starving the UI

struct CachedThumb { px: i32, gp: *mut GpBitmap, _buf: Box<[u32]> }
impl Drop for CachedThumb {
    fn drop(&mut self) { if !self.gp.is_null() { unsafe { GdipDisposeImage(self.gp as *mut GpImage); } } }
}

enum Entry { Loading { px: i32 }, Ready(CachedThumb), Missing { px: i32 } }

thread_local! {
    static CACHE: RefCell<HashMap<PathBuf, Entry>> = RefCell::new(HashMap::new());
}

/// A loader result posted back to the desktop window.
pub(crate) struct ThumbResult { pub era: u32, pub px: i32, pub path: PathBuf, pub buf: Option<Box<[u32]>> }

struct Job { era: u32, px: i32, path: PathBuf, main: isize }

/// Files and folders share the background Shell cache. Keep shortcut overlays; the namespace rows and home folder
/// stay system icons rather than folder previews.
pub(crate) fn thumb_path(dir: &Path, raw_name: &str, is_dir: bool, hdr: bool) -> Option<PathBuf> {
    if crate::icons_only::on() || hdr || crate::is_special_row(raw_name) { return None; }
    let ext = Path::new(raw_name).extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if !is_dir && matches!(ext.as_str(), "lnk" | "url") { return None; }
    Some(dir.join(raw_name)) // a public-desktop row is already an absolute path: join replaces the desktop dir
}

/// The cached picture of `path` at `px`, or null while it loads or when there is none (draw the system icon).
pub(crate) fn get(path: &Path, px: i32) -> *mut GpBitmap {
    if crate::icons_only::on() { return ptr::null_mut(); }
    CACHE.with_borrow(|m| match m.get(path) {
        Some(Entry::Ready(t)) if t.px == px => t.gp,
        _ => ptr::null_mut(),
    })
}

/// Drops every picture (a new listing, a rename, or a desktop icon size change).
pub(crate) fn reset() { CACHE.with_borrow_mut(|m| m.clear()); }

/// Makes sure `path`'s picture at `px` has been asked for. A cache hit is cheap; Shell COM runs on the loader threads.
pub(crate) unsafe fn ensure(list: *mut c_void, path: &Path, px: i32) {
    if crate::icons_only::on() || px <= 0 { return; }
    let need = CACHE.with_borrow_mut(|m| {
        let known = match m.get(path) {
            Some(Entry::Loading { px: p }) | Some(Entry::Missing { px: p }) => *p == px,
            Some(Entry::Ready(t)) => t.px == px,
            None => false,
        };
        if !known { m.insert(path.to_path_buf(), Entry::Loading { px }); }
        !known
    });
    if !need { return; }
    let main = GetAncestor(list, GA_ROOT) as isize;
    let _ = loader().send(Job { era: wm::LISTING.current(), px, path: path.to_path_buf(), main });
}

/// Applies a worker result on the UI thread and repaints the desktop when a picture has arrived.
pub(crate) unsafe fn on_result(list: *mut c_void, res: ThumbResult) {
    if crate::icons_only::on() || !wm::LISTING.is_live(res.era) { return; }
    let ThumbResult { px, path, buf, .. } = res;
    let applied = CACHE.with_borrow_mut(|m| {
        if !matches!(m.get(&path), Some(Entry::Loading { px: p }) if *p == px) { return false; }
        let Some(mut buf) = buf else {
            m.insert(path, Entry::Missing { px });
            return false;
        };
        let mut gp: *mut GpBitmap = ptr::null_mut();
        if GdipCreateBitmapFromScan0(px, px, px * 4, PX_PARGB, buf.as_mut_ptr() as *mut u8, &mut gp) != 0 || gp.is_null() {
            m.insert(path, Entry::Missing { px });
            return false;
        }
        m.insert(path, Entry::Ready(CachedThumb { px, gp, _buf: buf }));
        true
    });
    if applied { desk_alpha::request_render(list); }
}

fn loader() -> &'static Sender<Job> {
    static TX: OnceLock<Sender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..THREADS {
            let rx = rx.clone();
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                loop {
                    let next = rx.lock().map(|r| r.recv());
                    let Ok(Ok(Job { era, px, path, main })) = next else { break };
                    if !wm::LISTING.is_live(era) { continue; }
                    let buf = thumbnail(&path, px);
                    let _ = wm::DESTHUMB.post(main, ThumbResult { era, px, path, buf });
                }
            });
        }
        tx
    })
}

/// The picture of `path`, at most `px` on a side, centered on a transparent `px` x `px` canvas; on a loader thread.
unsafe fn thumbnail(path: &Path, px: i32) -> Option<Box<[u32]>> {
    let norm = PathBuf::from(path.to_string_lossy().replace('/', "\\"));
    let item = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(w(&norm.to_string_lossy()).as_ptr()), None).ok()?;
    // A folder preview may be classified as a composite icon by the shell.
    let flags = if path.is_dir() { SIIGBF_RESIZETOFIT } else { SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY };
    let bmp = item.GetImage(SIZE { cx: px, cy: px }, flags).ok()?;
    let out = pad_pixels(bmp.0, px);
    DeleteObject(bmp.0 as HGDIOBJ);
    out
}

/// Centers `src` on a transparent `px` x `px` top-down 32-bit canvas and returns its premultiplied ARGB pixels.
unsafe fn pad_pixels(src: *mut c_void, px: i32) -> Option<Box<[u32]>> {
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(src as HGDIOBJ, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _) == 0 { return None; }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 8192 || h > 8192 { return None; }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: px, biHeight: -px, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    let mut bits: *mut c_void = ptr::null_mut();
    let dst = CreateDIBSection(ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if dst.is_null() || bits.is_null() { return None; }
    let (dc, sdc) = (CreateCompatibleDC(ptr::null_mut()), CreateCompatibleDC(ptr::null_mut()));
    if dc.is_null() || sdc.is_null() {
        if !dc.is_null() { DeleteDC(dc); }
        if !sdc.is_null() { DeleteDC(sdc); }
        DeleteObject(dst);
        return None;
    }
    let (ox, oy) = ((px - w) / 2, (px - h) / 2);
    let (o1, o2) = (SelectObject(dc, dst), SelectObject(sdc, src as HGDIOBJ));
    let ok = BitBlt(dc, ox, oy, w, h, sdc, 0, 0, SRCCOPY) != 0;
    SelectObject(dc, o1); SelectObject(sdc, o2);
    DeleteDC(dc); DeleteDC(sdc);
    let buf = if ok { Some(std::slice::from_raw_parts(bits as *const u32, (px * px) as usize).to_vec().into_boxed_slice()) } else { None };
    DeleteObject(dst);
    let mut buf = buf?;
    if !buf.iter().any(|p| p >> 24 != 0) {
        // a handler that hands back no alpha: make the picture area opaque instead of drawing an invisible thumbnail
        for y in oy.max(0)..(oy + h).min(px) {
            for x in ox.max(0)..(ox + w).min(px) { buf[(y * px + x) as usize] |= 0xFF00_0000; }
        }
    } else {
        for pixel in &mut buf { *pixel = pargb(*pixel); }
    }
    Some(buf)
}

// A Shell composite can mix straight-alpha edges with already premultiplied pixels.
fn pargb(pixel: u32) -> u32 {
    let [a, r, g, b] = pixel.to_be_bytes();
    if a == 0 { return 0; }
    if r <= a && g <= a && b <= a { return pixel; }
    let scale = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
    u32::from_be_bytes([a, scale(r), scale(g), scale(b)])
}

#[cfg(test)]
mod tests {
    use super::{pargb, thumb_path};
    use std::path::{Path, PathBuf};

    #[test]
    fn shell_edges_are_premultiplied_only_once() {
        assert_eq!(pargb(0x00ff_00ff), 0);
        assert_eq!(pargb(0x80ff_8040), 0x8080_4020);
        assert_eq!(pargb(0x8080_4020), 0x8080_4020);
        assert_eq!(pargb(0xfffe_aa11), 0xfffe_aa11);
    }

    #[test]
    fn desktop_thumbnails_include_folders_but_skip_headings_bin_and_shortcuts() {
        let _off = crate::icons_only::force_for_test(false);
        let dir = Path::new(r"C:\Users\A\Desktop");
        assert_eq!(thumb_path(dir, "photo.JPG", false, false), Some(dir.join("photo.JPG")));
        let public = r"C:\Users\Public\Desktop\pic.png";
        assert_eq!(thumb_path(dir, public, false, false), Some(PathBuf::from(public)));
        assert_eq!(thumb_path(dir, "folder", true, false), Some(dir.join("folder")));
        assert_eq!(thumb_path(dir, "notes.url", true, false), Some(dir.join("notes.url")));
        assert_eq!(thumb_path(dir, "heading", false, true), None);
        assert_eq!(thumb_path(dir, crate::BIN, false, false), None);
        assert_eq!(thumb_path(dir, "shortcut.lnk", false, false), None);
        assert_eq!(thumb_path(dir, "site.URL", false, false), None);
    }

    #[test]
    fn desktop_thumbnails_are_suppressed_when_icons_only_is_on() {
        let dir = Path::new(r"C:\Users\A\Desktop");
        {
            let _on = crate::icons_only::force_for_test(true);
            assert_eq!(thumb_path(dir, "photo.JPG", false, false), None);
            assert_eq!(thumb_path(dir, "folder", true, false), None);
        }
        let _off = crate::icons_only::force_for_test(false);
        assert_eq!(thumb_path(dir, "photo.JPG", false, false), Some(dir.join("photo.JPG")));
    }
}
