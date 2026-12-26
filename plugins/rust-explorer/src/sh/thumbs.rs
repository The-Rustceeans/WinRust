use std::{ffi::c_void, path::PathBuf};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::SIZE,
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_INCACHEONLY, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY},
    },
};
use super::fileop::wide;

/// Background thumbnail loaders: GetImage for each (era, row, path) asked for, result posted to the main window.
/// Several threads: a folder seen for the first time has its pictures made one by one by their handlers (3D models,
/// videos, folders made of their contents), and with one thread the last one waited for all the others.
pub fn start_thumbs(main: isize) {
    use crate::thumbq::{Ask, THUMBS};
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().clamp(4, 8));
    for _ in 0..threads {
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            loop {
                let Ask { era, row, path, make } = THUMBS.next(|| crate::wm::LISTING.current());
                let t = crate::thumb();
                let Some(bmp) = picture(&path, t, make.then_some((main, era))) else {
                    // not in Windows' cache: its turn comes after those on screen that are
                    if !make { THUMBS.push(Ask { era, row, path, make: true }); }
                    continue;
                };
                let padded = pad(bmp.0, t, 0);
                windows_sys::Win32::Graphics::Gdi::DeleteObject(bmp.0 as _);
                if padded.is_null() { continue; }
                if let Err((_, _, bmp)) = crate::wm::THUMB.post(main, (era, row, padded as isize)) {
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(bmp as _);
                }
            }
        });
    }
}

/// The picture of `path`, at most `t` pixels on a side. `make`: None only looks into Windows' thumbnail cache, else the file is
/// read when it is not there, for this window and listing.
unsafe fn picture(path: &std::path::Path, t: i32, make: Option<(isize, u32)>) -> Option<windows::Win32::Graphics::Gdi::HBITMAP> {
    unsafe {
        let norm = PathBuf::from(path.to_string_lossy().replace('/', "\\"));
        let f = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(wide(&norm).as_ptr()), None).ok()?;
        // never bigger than the cell: a folder asked at 144 px came back 256 px and pad() cut it off (#988)
        if let Some((main, era)) = make { return super::later::make(&f, t, main, era, path); }
        let bmp = f.GetImage(SIZE { cx: t, cy: t }, SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY | SIIGBF_INCACHEONLY).ok()?;
        let mut bm: windows_sys::Win32::Graphics::Gdi::BITMAP = std::mem::zeroed();
        windows_sys::Win32::Graphics::Gdi::GetObjectW(bmp.0 as _, size_of_val(&bm) as i32, &mut bm as *mut _ as _);
        if bm.bmWidth >= t || bm.bmHeight >= t { return Some(bmp); }
        windows_sys::Win32::Graphics::Gdi::DeleteObject(bmp.0 as _); // smaller than asked: kept from a smaller view, or a small picture
        None
    }
}

/// The item's picture, at most `size` on a side, as an HBITMAP the caller deletes. Blocks: for worker threads.
pub fn image(path: &PathBuf, size: i32) -> Option<isize> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let bmp = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(wide(path).as_ptr()), None)
            .and_then(|f| f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT));
        CoUninitialize();
        bmp.ok().map(|b| b.0 as isize)
    }
}

/// Centers `src` (any size up to `t`, 32-bit with alpha) on a transparent t x (t + top) bitmap: ImageList_Add needs exact sizes.
unsafe fn pad(src: *mut c_void, t: i32, top: i32) -> *mut c_void {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let mut bm: BITMAP = std::mem::zeroed();
        GetObjectW(src as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: t, biHeight: -(t + top), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let dst = CreateDIBSection(std::ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if dst.is_null() { return std::ptr::null_mut(); }
        let (dc, sdc) = (CreateCompatibleDC(std::ptr::null_mut()), CreateCompatibleDC(std::ptr::null_mut()));
        let (o1, o2) = (SelectObject(dc, dst), SelectObject(sdc, src as _));
        BitBlt(dc, (t - bm.bmWidth) / 2, top + (t - bm.bmHeight) / 2, bm.bmWidth, bm.bmHeight, sdc, 0, 0, SRCCOPY);
        SelectObject(dc, o1); SelectObject(sdc, o2);
        DeleteDC(dc); DeleteDC(sdc);
        dst
    }
}

/// Like `pad`, but for the grouped icon view: leaves `top` transparent pixels above `src` for the date heading.
pub unsafe fn pad_group(src: *mut c_void) -> *mut c_void {
    unsafe { pad(src, crate::thumb(), crate::ui::sc(crate::GROUP_HEAD_PAD)) }
}
