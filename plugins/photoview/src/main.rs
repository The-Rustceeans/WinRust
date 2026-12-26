#![windows_subsystem = "windows"]
// photoview [picture]   Fast picture viewer (WIC decoder, GDI window). The other pictures of the folder are one key away.
// Left/Right, Space, Backspace, PgUp/PgDn: previous / next    Home/End: first / last    wheel: zoom    pub(crate) drag: pan
// + / -: zoom    F11: full screen, Esc leaves it
// double click, F: fit <-> 100%    1: 100%    R / Shift+R: turn right / left    Ctrl+P: print    Del: to the Recycle Bin    Esc: close
// Moving the mouse shows buttons for previous, rotate, print and next. A right click opens a menu; Ctrl+C copies the picture.
// Files use Rust Explorer's natural filename key. Only the shown picture is decoded (no neighbour preloading).
// Shown smaller than it is, the picture is scaled by WIC's high-quality filter, once per picture and size.
// An animated GIF plays, over and over.
mod album;
mod anim;
mod buttons;
mod cache;
mod decode;
mod frame;
mod full;
mod menu;
mod print;
mod render;
mod wndproc;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::InvalidateRect,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub const EXTS: [&str; 11] = winrust_common::assoc::PV_EXTS;
pub(crate) const WM_IMG: u32 = WM_APP + 1; // lparam = Box<(u32, Result<(Img, bool), String>)>
pub(crate) const WM_SCALED: u32 = WM_APP + 2; // lparam = Box<(u32, cache::ScaleKey, Vec<u8>)>
pub(crate) const TIMER_HQ: usize = 1;
pub(crate) const HQ_DELAY_MS: u32 = 80;
pub(crate) const FULL_SCALE_MAX_PIXELS: i64 = 4_000_000; // <= 16 MB caches full downscaled copy for instant panning
pub(crate) const BG: [u8; 3] = [24, 22, 22]; // BGR of rgb(22, 22, 24), the shared graphite

pub(crate) static GEN: AtomicU32 = AtomicU32::new(0); // newest load; older decodes that finish late are dropped
pub(crate) static DECODING: AtomicU32 = AtomicU32::new(0);
static STARTED: AtomicU32 = AtomicU32::new(0); // the load whose decode was started last
pub(crate) static SCALE_GEN: AtomicU32 = AtomicU32::new(0); // newest HQ scale; older results are dropped

#[derive(Default)]
pub(crate) struct App {
    pub(crate) files: Vec<PathBuf>,
    pub(crate) idx: usize,
    pub(crate) img: Option<Arc<decode::Img>>,
    pub(crate) anim_pbgra: Option<Arc<decode::Img>>, // unrotated premultiplied frame of a translucent animation, for printing
    pub(crate) has_alpha: bool, // current picture had translucent pixels composited over BG
    pub(crate) note: String,
    pub(crate) turns: u8, // quarter turns to the right since it was opened, for the next frames of an animation
    pub(crate) zoom: Option<f64>, // None = fit
    pub(crate) off: (f64, f64),
    pub(crate) drag: Option<(i32, i32)>,
    pub(crate) font: isize,
    pub(crate) dpi: i32,
    pub(crate) small: cache::Scaled, // the picture (or visible slice) scaled by WIC, kept while it matches
    pub(crate) img_gen: u32, // bumped whenever `img` is replaced: the scaled copy is of the old pixels even at the same size (#510)
    pub(crate) pending_scale: Option<cache::ScaleKey>,
    pub(crate) immediate_hq: bool, // refine right away on open/fit/rotate instead of waiting for zoom/pan settle
    pub(crate) scratch: Vec<u8>,   // reused buffer for cropped DIB blits and fast downsampled previews
    pub(crate) last_title: String,
}
thread_local! { pub(crate) static APP: RefCell<App> = RefCell::new(App::default()) }

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(crate) fn is_pic(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

pub(crate) fn open(hwnd: HWND, path: &Path) {
    // a bare name from a command line: it has no folder to list, and the Recycle Bin takes full paths only
    let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = path.is_dir(); // dropped, or given on the command line: its first picture is shown
    let Some(dir) = (if folder { Some(path.as_path()) } else { path.parent() }) else { return };
    let mut files = album::pictures(dir);
    let idx = album::index_of(&files, path.as_os_str()).unwrap_or_else(|| {
        if !folder {
            files.insert(0, path.to_path_buf());
        }
        0
    });
    APP.with_borrow_mut(|a| {
        (a.files, a.idx) = (files, idx);
        if a.files.is_empty() {
            (a.img, a.anim_pbgra, a.has_alpha) = (None, None, false); // a folder without pictures: not the one shown before
        }
    });
    load(hwnd);
}

pub(crate) fn load(hwnd: HWND) {
    render::cancel_hq(hwnd);
    let found = APP.with_borrow_mut(|a| {
        (a.zoom, a.off) = (None, (0.0, 0.0));
        a.small.clear();
        a.immediate_hq = true;
        a.note = "...".into();
        a.files.get(a.idx).is_some()
    });
    GEN.fetch_add(1, Relaxed); // also drops a decode still running for a picture that is gone
    if found {
        start_decode(hwnd);
    }
    // also with no picture left (the last one was deleted): the window and its title must not keep showing it
    unsafe { InvalidateRect(hwnd, null(), 0) };
    title(hwnd);
}

/// Decodes the current picture. At most two at once, so holding an arrow key cannot pile up gigabytes.
pub(crate) fn start_decode(hwnd: HWND) {
    if DECODING.load(Relaxed) >= 2 {
        return; // the one that finishes next starts the newest
    }
    let Some(path) = APP.with_borrow(|a| a.files.get(a.idx).cloned()) else { return };
    let g = GEN.load(Relaxed);
    if STARTED.swap(g, Relaxed) == g {
        return; // already on its way: a second copy would arrive later and undo a turn made meanwhile
    }
    DECODING.fetch_add(1, Relaxed);
    let h = hwnd as isize;
    std::thread::spawn(move || {
        decode::com_init();
        let r = decode::decode_with_alpha(&path.to_string_lossy(), BG).map_err(|e| e.message());
        unsafe { PostMessageW(h as HWND, WM_IMG, 0, Box::into_raw(Box::new((g, r))) as isize) };
        anim::play(h, g, &path, BG);
    });
}

/// Shows the picture at `z2`, with what is under `p` staying there.
pub(crate) fn zoom_at(a: &mut App, p: (f64, f64), z2: f64, cw: f64, ch: f64) {
    let (Some(i), Some((z, x, y))) = (&a.img, view(a, cw, ch)) else { return };
    let (w, h) = (i.w as f64, i.h as f64);
    // beside the picture its nearest edge counts
    let (u, v) = (((p.0 - x) / z).clamp(0.0, w), ((p.1 - y) / z).clamp(0.0, h));
    a.off = (p.0 - u * z2 - (cw - w * z2) / 2.0, p.1 - v * z2 - (ch - h * z2) / 2.0);
    a.zoom = Some(z2);
}

/// One step of the wheel or of a key: `k` times closer, with what is under `p` staying there.
pub(crate) fn zoom_by(hwnd: HWND, p: (f64, f64), k: f64) {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (cw, ch) = (rc.right as f64, rc.bottom as f64);
    render::cancel_hq(hwnd);
    APP.with_borrow_mut(|a| {
        a.immediate_hq = false;
        if let (Some(i), Some((z, x, y))) = (&a.img, view(a, cw, ch)) {
            let fit = (cw / i.w as f64).min(ch / i.h as f64);
            let z2 = render::zoomed(z, k, fit);
            // keep the image point under the cursor where it is
            let (u, v) = ((p.0 - x) / z, (p.1 - y) / z);
            a.off = (p.0 - u * z2 - (cw - i.w as f64 * z2) / 2.0, p.1 - v * z2 - (ch - i.h as f64 * z2) / 2.0);
            a.zoom = Some(z2);
            if k < 1.0 && z2 <= fit.min(1.0) {
                (a.zoom, a.off) = (None, (0.0, 0.0)); // back at the fitted size: centred again, and it follows the window
            }
        }
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    title(hwnd);
}

pub(crate) fn go(hwnd: HWND, to: impl FnOnce(usize, usize) -> usize) {
    let moved = APP.with_borrow_mut(|a| {
        let n = to(a.idx, a.files.len());
        (!a.files.is_empty() && n != a.idx).then(|| a.idx = n).is_some()
    });
    if moved {
        load(hwnd);
    }
}

/// (scale, x, y) of the picture inside a client area of cw x ch.
pub(crate) fn view(a: &App, cw: f64, ch: f64) -> Option<(f64, f64, f64)> {
    let i = a.img.as_ref()?;
    let z = a.zoom.unwrap_or_else(|| (cw / i.w as f64).min(ch / i.h as f64).min(1.0));
    let (w, h) = (i.w as f64 * z, i.h as f64 * z);
    Some((z, (cw - w) / 2.0 + kept(a.off.0, w, cw), (ch - h) / 2.0 + kept(a.off.1, h, ch)))
}

/// How far from the centre the picture may be on one axis: up to its own edge, and not at all where it fits.
pub(crate) fn kept(off: f64, size: f64, area: f64) -> f64 {
    let most = ((size - area) / 2.0).max(0.0);
    off.clamp(-most, most)
}

/// File, place in the folder, size and the zoom it is shown at.
pub(crate) fn title(hwnd: HWND) {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut rc) };
    let update = APP.with_borrow_mut(|a| {
        let t = match (a.files.get(a.idx), &a.img) {
            (Some(p), img) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let size = img.as_ref().map_or(String::new(), |i| format!("  {}x{}", i.w, i.h));
                let zoom = view(a, rc.right as f64, rc.bottom as f64).map_or(String::new(), |(z, _, _)| format!("  {} %", (z * 100.0).round()));
                format!("{name}  ({}/{}){size}{zoom}  - {}", a.idx + 1, a.files.len(), winrust_common::t!("Просмотр фото", "Photo viewer", ar: "عارض الصور", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", uk: "Перегляд фото"))
            }
            _ => winrust_common::t!("Просмотр фото", "Photo viewer", ar: "عارض الصور", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", uk: "Перегляд фото").into(),
        };
        if t == a.last_title {
            None
        } else {
            a.last_title = t.clone();
            Some(t)
        }
    });
    if let Some(t) = update {
        unsafe { SetWindowTextW(hwnd, wide(&t).as_ptr()) };
    }
}


fn main() {
    unsafe {
        decode::com_init_sta();
        SetProcessDPIAware();
        let (inst, class) = (GetModuleHandleW(null()), wide("WinRustPhoto"));
        let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc::proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: null_mut(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: class.as_ptr() };
        RegisterClassW(&wc);
        let p = winrust_common::place::centered(1280, 800);
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide(winrust_common::t!("Просмотр фото", "Photo viewer", ar: "عارض الصور", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", uk: "Перегляд фото")).as_ptr(), WS_OVERLAPPEDWINDOW, p.x, p.y, p.w, p.h, null_mut(), null_mut(), inst, null());
        if hwnd.is_null() { return; }
        winrust_common::icons::apply(hwnd, 1);
        frame::apply(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        if let Some(p) = std::env::args_os().nth(1) {
            open(hwnd, Path::new(&p));
        }
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}


#[cfg(test)]
mod tests {
    use crate::{render::*, wndproc::*};
    use std::ptr::null_mut;
    use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::*};
    use winrust_common::shortcuts::{defaults, Action, Shortcut};

    #[test]
    fn a_folder_without_pictures_gets_the_plain_title() {
        use std::sync::atomic::Ordering::Relaxed;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let (class, old) = (crate::wide("STATIC"), "old.jpg  (1/1)");
        // never shown; a window is needed because load() writes its title
        let hwnd = unsafe { CreateWindowExW(0, class.as_ptr(), crate::wide(old).as_ptr(), WS_OVERLAPPED, 0, 0, 100, 100, null_mut(), null_mut(), null_mut(), std::ptr::null()) };
        assert!(!hwnd.is_null());
        // as delete_current leaves it after the last file has gone
        crate::APP.with_borrow_mut(|a| a.last_title = old.into());
        let running = crate::GEN.load(Relaxed);
        crate::load(hwnd);
        let mut text = [0u16; 128];
        let n = unsafe { GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32) } as usize;
        unsafe { DestroyWindow(hwnd) };
        assert_eq!(String::from_utf16_lossy(&text[..n]), "Просмотр фото");
        assert_ne!(crate::GEN.load(Relaxed), running, "a decode still running would bring the deleted picture back");
    }

    #[test]
    fn navigation_alternatives_ignore_other_tools_shortcuts() {
        let t = defaults();
        // Explorer uses Space and Backspace, WizTree uses Backspace — PhotoView alternatives still work
        assert_eq!(photo_key_action(&t, VK_SPACE as u32, 0), Some(KeyAction::Next));
        assert_eq!(photo_key_action(&t, VK_NEXT as u32, 0), Some(KeyAction::Next));
        assert_eq!(photo_key_action(&t, VK_BACK as u32, 0), Some(KeyAction::Prev));
        assert_eq!(photo_key_action(&t, VK_PRIOR as u32, 0), Some(KeyAction::Prev));
        assert_eq!(photo_key_action(&t, b'0' as u32, 0), Some(KeyAction::Fit));

        for mods in [0, winrust_common::shortcuts::MOD_SHIFT, winrust_common::shortcuts::MOD_CONTROL] {
            assert_eq!(photo_key_action(&t, VK_OEM_PLUS as u32, mods), Some(KeyAction::Zoom(true)));
            assert_eq!(photo_key_action(&t, VK_SUBTRACT as u32, mods), Some(KeyAction::Zoom(false)));
        }
        assert_eq!(photo_key_action(&t, VK_F11 as u32, 0), Some(KeyAction::FullScreen));
        assert_eq!(photo_key_action(&t, b'C' as u32, winrust_common::shortcuts::MOD_CONTROL), Some(KeyAction::Copy));
        assert_eq!(photo_key_action(&t, b'C' as u32, 0), None);

        // Rebinding another tool to PgDn / PgUp / 0 does not disable PhotoView's keys
        let mut other = t;
        other[Action::ExplorerRefresh as usize] = Shortcut::new(0, VK_NEXT as u32);
        other[Action::DiskRefresh as usize] = Shortcut::new(0, VK_PRIOR as u32);
        other[Action::TaskmgrRefresh as usize] = Shortcut::new(0, b'0' as u32);
        assert_eq!(photo_key_action(&other, VK_NEXT as u32, 0), Some(KeyAction::Next));
        assert_eq!(photo_key_action(&other, VK_PRIOR as u32, 0), Some(KeyAction::Prev));
        assert_eq!(photo_key_action(&other, b'0' as u32, 0), Some(KeyAction::Fit));
    }

    #[test]
    fn photo_view_shortcuts_override_navigation_alternatives() {
        let mut t = defaults();
        t[Action::PhotoFit as usize] = Shortcut::new(0, VK_SPACE as u32);
        t[Action::PhotoDelete as usize] = Shortcut::new(0, VK_BACK as u32);
        assert_eq!(photo_key_action(&t, VK_SPACE as u32, 0), Some(KeyAction::Fit));
        assert_eq!(photo_key_action(&t, VK_BACK as u32, 0), Some(KeyAction::Delete));
    }

    #[test]
    fn r_and_shift_r_rotate_and_first_last_are_configurable() {
        let mut t = defaults();
        assert_eq!(photo_key_action(&t, 0x52, 0), Some(KeyAction::Rotate(true)));
        assert_eq!(photo_key_action(&t, 0x52, winrust_common::shortcuts::MOD_SHIFT), Some(KeyAction::Rotate(false)));
        assert_eq!(photo_key_action(&t, VK_HOME as u32, 0), Some(KeyAction::First));
        assert_eq!(photo_key_action(&t, VK_END as u32, 0), Some(KeyAction::Last));

        t[Action::PhotoRotateCw as usize] = Shortcut::new(0, b'E' as u32);
        t[Action::PhotoRotateCcw as usize] = Shortcut::new(0, b'Q' as u32);
        t[Action::PhotoFirst as usize] = Shortcut::new(winrust_common::shortcuts::MOD_CONTROL, VK_HOME as u32);
        t[Action::PhotoLast as usize] = Shortcut::new(winrust_common::shortcuts::MOD_CONTROL, VK_END as u32);
        assert_eq!(photo_key_action(&t, b'E' as u32, 0), Some(KeyAction::Rotate(true)));
        assert_eq!(photo_key_action(&t, b'Q' as u32, 0), Some(KeyAction::Rotate(false)));
        assert_eq!(photo_key_action(&t, 0x52, 0), None);
        assert_eq!(photo_key_action(&t, VK_HOME as u32, winrust_common::shortcuts::MOD_CONTROL), Some(KeyAction::First));
        assert_eq!(photo_key_action(&t, VK_END as u32, winrust_common::shortcuts::MOD_CONTROL), Some(KeyAction::Last));
    }

    #[test]
    fn print_shortcut_defaults_to_ctrl_p_and_is_configurable() {
        let mut t = defaults();
        assert_eq!(photo_key_action(&t, b'P' as u32, winrust_common::shortcuts::MOD_CONTROL), Some(KeyAction::Print));
        assert_eq!(photo_key_action(&t, b'P' as u32, 0), None);

        t[Action::PhotoPrint as usize] = Shortcut::new(winrust_common::shortcuts::MOD_ALT, b'P' as u32);
        assert_eq!(photo_key_action(&t, b'P' as u32, winrust_common::shortcuts::MOD_CONTROL), None);
        assert_eq!(photo_key_action(&t, b'P' as u32, winrust_common::shortcuts::MOD_ALT), Some(KeyAction::Print));

        t[Action::PhotoPrint as usize] = winrust_common::shortcuts::NONE;
        assert_eq!(photo_key_action(&t, b'P' as u32, winrust_common::shortcuts::MOD_ALT), None);
    }

    #[test]
    fn clip_blit_keeps_wide_image_and_high_zoom_within_gdi_stretch_limit() {
        let r = clip_blit(948, 572, 37535, 797, -20000.0, -150.0, 1.0925, 1.0925).expect("visible slice");
        assert!(r.dst_w < 32768 && r.dst_h < 32768 && r.src_w < 32768 && r.src_h < 32768);
        assert!(r.dst_x <= 0 && r.dst_x + r.dst_w >= 948);
        assert!(r.dst_y <= 0 && r.dst_y + r.dst_h >= 572);
        assert_eq!((r.src_x, r.src_w), (18306, 869));
        assert_eq!((r.src_y, r.src_h), (137, 524));
        assert_eq!(r.gdi_src_y(797), 797 - (137 + 524));

        // 4000x3000 at max zoom (32x) would be 128000x96000 unclipped
        let hi = clip_blit(1920, 1080, 4000, 3000, -60000.0, -40000.0, 32.0, 32.0).expect("visible slice");
        assert!(hi.dst_w < 32768 && hi.dst_h < 32768);
        assert!(hi.src_w <= 62 && hi.src_h <= 36);

        // panned completely outside the viewport
        assert_eq!(clip_blit(948, 572, 100, 100, -100.0, 0.0, 1.0, 1.0), None);
        assert_eq!(clip_blit(948, 572, 100, 100, 948.0, 0.0, 1.0, 1.0), None);
        assert_eq!(clip_blit(948, 572, 100, 100, 0.0, -100.0, 1.0, 1.0), None);
        assert_eq!(clip_blit(948, 572, 100, 100, 0.0, 572.0, 1.0, 1.0), None);
    }

    #[test]
    fn clip_blit_keeps_exact_one_to_one_size_across_zero() {
        let r = clip_blit(200, 200, 100, 100, -0.5, -0.5, 1.0, 1.0).expect("visible slice");
        assert_eq!(r.dst_w, r.src_w);
        assert_eq!(r.dst_h, r.src_h);
    }

    #[test]
    fn stretch_dibits_draws_clipped_wide_image_above_100_percent_and_keeps_top_down_order() {
        let make_target = |w: i32, h: i32| unsafe {
            let mem = CreateCompatibleDC(null_mut());
            assert!(!mem.is_null());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null() && !bits.is_null());
            let old = SelectObject(mem, bmp);
            let buf = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            (mem, bmp, old, buf)
        };
        let fill = |buf: &mut [u8], px: [u8; 4]| {
            for p in buf.chunks_exact_mut(4) {
                p.copy_from_slice(&px);
            }
        };
        let pixel = |buf: &[u8], w: i32, x: i32, y: i32| -> [u8; 3] {
            let o = ((y * w + x) * 4) as usize;
            [buf[o], buf[o + 1], buf[o + 2]]
        };
        let blit = |mem: HDC, cw: i32, ch: i32, sw: i32, sh: i32, px: &[u8], x: f64, y: f64, z: f64| unsafe {
            let r = clip_blit(cw, ch, sw, sh, x, y, z, z).expect("visible slice");
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: sw,
                biHeight: -sh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            SetStretchBltMode(mem, COLORONCOLOR as _);
            SetBrushOrgEx(mem, 0, 0, null_mut());
            StretchDIBits(mem, r.dst_x, r.dst_y, r.dst_w, r.dst_h, r.src_x, r.gdi_src_y(sh), r.src_w, r.src_h, px.as_ptr() as _, &bi, DIB_RGB_COLORS, SRCCOPY);
        };

        // 37535x16 solid green at 109.25% (COLORONCOLOR blanks this unclipped)
        let (cw, ch) = (948, 572);
        let (mem, bmp, old, buf) = make_target(cw, ch);
        let wide_green = [0u8, 200, 0, 255].repeat(37535 * 16);
        for x in [-20000.0, -40000.0] {
            fill(buf, [0x33, 0x22, 0x11, 0xFF]);
            blit(mem, cw, ch, 37535, 16, &wide_green, x, 0.0, 1.0925);
            assert_eq!(pixel(buf, cw, 100, 8), [0, 200, 0], "green must draw at x={x}");
        }
        unsafe {
            SelectObject(mem, old);
            DeleteObject(bmp as _);
            DeleteDC(mem);
        }

        // 4-band top-down image (Red, Green, Blue, White) panned to y=-50 at 2x
        let (tw, th) = (200, 200);
        let (mem, bmp, old, buf) = make_target(tw, th);
        let mut bands = vec![0u8; 100 * 200 * 4];
        for yy in 0..200 {
            let color = match yy / 50 {
                0 => [0, 0, 255, 255],       // red
                1 => [0, 255, 0, 255],       // green
                2 => [255, 0, 0, 255],       // blue
                _ => [255, 255, 255, 255],   // white
            };
            for xx in 0..100 {
                let o = (yy * 100 + xx) * 4;
                bands[o..o + 4].copy_from_slice(&color);
            }
        }
        fill(buf, [0x33, 0x22, 0x11, 0xFF]);
        blit(mem, tw, th, 100, 200, &bands, 0.0, -50.0, 2.0);
        assert_eq!(pixel(buf, tw, 50, 25), [0, 0, 255], "top band should be red");
        assert_eq!(pixel(buf, tw, 50, 100), [0, 255, 0], "middle band should be green");
        assert_eq!(pixel(buf, tw, 50, 175), [255, 0, 0], "lower band should be blue");
        unsafe {
            SelectObject(mem, old);
            DeleteObject(bmp as _);
            DeleteDC(mem);
        }
    }

    #[test]
    fn a_picture_is_moved_up_to_its_edges_only() {
        use crate::kept;
        assert_eq!(kept(50.0, 1000.0, 800.0), 50.0);
        assert_eq!(kept(5000.0, 1000.0, 800.0), 100.0);
        assert_eq!(kept(-5000.0, 1000.0, 800.0), -100.0);
        assert_eq!(kept(50.0, 600.0, 800.0), 0.0, "it fits: it stays in the middle");
    }

    #[test]
    fn wheel_zoom_stops_at_the_fitted_size() {
        assert_eq!(zoomed(0.5, 0.5, 0.4), 0.4);
        assert_eq!(zoomed(1.0, 0.5, 3.0), 1.0);
        assert_eq!(zoomed(8.0, 10.0, 0.4), 32.0);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let img = crate::decode::Img { w: 4000, h: 2000, bgra: vec![] };
        let mut a = crate::App { img: Some(std::sync::Arc::new(img)), ..Default::default() };
        // fitted in 1000 x 800 the picture is 1000 x 500 from y = 150: (750, 400) shows its point (3000, 1000)
        crate::zoom_at(&mut a, (750.0, 400.0), 1.0, 1000.0, 800.0);
        assert_eq!(crate::view(&a, 1000.0, 800.0), Some((1.0, 750.0 - 3000.0, 400.0 - 1000.0)));
    }

    #[test]
    fn wheel_zoom_factor_scales_with_delta() {
        assert!((wheel_zoom_factor(120) - 1.15).abs() < 1e-12);
        assert!((wheel_zoom_factor(-120) - 1.0 / 1.15).abs() < 1e-12);
        assert!((wheel_zoom_factor(0) - 1.0).abs() < 1e-12);
        // 4 fine scroll events of +30 equal one +120 notch
        assert!((wheel_zoom_factor(30).powi(4) - 1.15).abs() < 1e-12);
        assert!((wheel_zoom_factor(-30).powi(4) - 1.0 / 1.15).abs() < 1e-12);
    }

    #[test]
    fn nearest_sample_downsamples_wide_source_without_overflow() {
        let sw = 37535;
        let sh = 4;
        let mut src = vec![0u8; sw as usize * sh as usize * 4];
        for y in 0..sh as usize {
            for x in 0..sw as usize {
                let c = if x < sw as usize / 2 { [0u8, 200, 0, 255] } else { [200u8, 0, 0, 255] };
                let o = (y * sw as usize + x) * 4;
                src[o..o + 4].copy_from_slice(&c);
            }
        }
        let mut out = Vec::new();
        nearest_sample(&src, sw, 0, 0, sw, sh, 1280, 27, &mut out);
        assert_eq!(out.len(), 1280 * 27 * 4);
        assert_eq!(&out[..4], &[0, 200, 0, 255]);
        assert_eq!(&out[(1279 * 4)..(1280 * 4)], &[200, 0, 0, 255]);
    }
}
