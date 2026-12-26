use std::{ffi::c_void, path::PathBuf};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, DataExchange::{IsClipboardFormatAvailable, RegisterClipboardFormatW}, Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock}, Ole::*}, UI::Shell::{Common::ITEMIDLIST, *}}};
use super::{fileop::{wide, item}, drop_util::hdrop_paths};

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
                crate::listing::pictures::enqueue(main, era, row, padded as isize);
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

/// Puts `paths` on the system clipboard like Explorer: the shell's own data object plus the "Preferred DropEffect"
/// marker (copy or cut), so Ctrl+V works in a real Explorer window and in other file managers.
pub fn clip_set(h: *mut c_void, paths: &[PathBuf], cut: bool) -> Result<()> {
    unsafe {
        let data: IDataObject = ui(HWND(h), paths)?;
        set_preference(&data, if cut { DROPEFFECT_MOVE.0 } else { DROPEFFECT_COPY.0 })?;
        when_free(|| OleSetClipboard(&data))
    }
}

/// Runs `set` again for up to 0.2 s while another program has the clipboard open (a clipboard history reads every change):
/// without that a copy was lost (#2816).
pub fn when_free(mut set: impl FnMut() -> Result<()>) -> Result<()> {
    let mut tries = 0;
    loop {
        match set() {
            Err(e) if e.code() == CLIPBRD_E_CANT_OPEN && tries < 10 => tries += 1,
            r => return r,
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

pub(super) fn set_preference(data: &IDataObject, effect: u32) -> Result<()> {
    unsafe {
        let fmt = FORMATETC { cfFormat: RegisterClipboardFormatW(w!("Preferred DropEffect")) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let hg = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        let mut med = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: hg }, pUnkForRelease: std::mem::ManuallyDrop::new(None) };
        let ptr = GlobalLock(hg) as *mut u32;
        if ptr.is_null() {
            ReleaseStgMedium(&mut med);
            return Err(E_OUTOFMEMORY.into());
        }
        *ptr = effect;
        let _ = GlobalUnlock(hg);
        let result = data.SetData(&fmt, &med, true);
        if result.is_err() { ReleaseStgMedium(&mut med); }
        result
    }
}

fn has_clipboard_format(name: PCWSTR) -> bool {
    unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok() }
}

pub(super) fn preferred_drop_effect(o: &IDataObject) -> Option<u32> {
    unsafe {
        let fmt = FORMATETC { cfFormat: RegisterClipboardFormatW(w!("Preferred DropEffect")) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let mut m = o.GetData(&fmt).ok()?;
        let p = GlobalLock(m.u.hGlobal) as *const u32;
        let v = (!p.is_null()).then(|| *p);
        let _ = GlobalUnlock(m.u.hGlobal);
        ReleaseStgMedium(&mut m);
        v
    }
}

/// What is on the system clipboard as files: (paths, cut?). None = no files there.
/// Something Paste can take: files, shell items such as a phone's (#160), or virtual files such as RDP's (#617).
/// Without any of them it is greyed out (#438).
pub fn can_paste() -> bool { has_files() || crate::clipboard_file::available() }

pub fn has_files() -> bool {
    unsafe {
        IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok()
            || has_clipboard_format(w!("Shell IDList Array"))
            || has_clipboard_format(w!("FileGroupDescriptorW"))
            || has_clipboard_format(w!("FileGroupDescriptor"))
    }
}

/// Files or folders with paths on the clipboard: what "Paste shortcut" can point shortcuts at. Shell items and virtual
/// files (a phone's, RDP's) have no path for a `.lnk`, so they leave it greyed out.
pub fn can_paste_link() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() }
}

pub fn clip_get() -> Option<(Vec<PathBuf>, bool)> {
    unsafe {
        let o = OleGetClipboard().ok()?;
        let paths = hdrop_paths(&o).ok().filter(|p| !p.is_empty())?;
        let cut = preferred_drop_effect(&o).is_some_and(|v| v & DROPEFFECT_MOVE.0 != 0);
        Some((paths, cut))
    }
}

pub fn clip_clear() { unsafe { let _ = OleSetClipboard(None); } }

/// Plain text on the clipboard ("Copy as path").
pub fn clip_text(h: *mut c_void, text: &str) -> Result<()> {
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        OpenClipboard(Some(HWND(h)))?;
        let put = (|| {
            EmptyClipboard()?;
            let hg = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            std::ptr::copy_nonoverlapping(wide.as_ptr(), GlobalLock(hg) as *mut u16, wide.len());
            let _ = GlobalUnlock(hg);
            SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hg.0)))?; // the clipboard owns the memory from here
            Ok(())
        })();
        let _ = CloseClipboard();
        put
    }
}

/// The text on the clipboard. Waits for a program that holds the clipboard or is slow to give the text: for worker threads.
pub fn clip_text_get() -> Option<String> {
    use windows::Win32::System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Memory::GlobalSize};
    unsafe {
        IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).ok()?;
        let mut tries = 0;
        while OpenClipboard(None).is_err() {
            tries += 1;
            if tries == 10 { return None; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let text = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|data| {
            let hg = HGLOBAL(data.0);
            let p = GlobalLock(hg) as *const u16;
            if p.is_null() { return None; }
            let units = std::slice::from_raw_parts(p, GlobalSize(hg) / 2);
            let text = units.split(|&c| c == 0).next().map(String::from_utf16_lossy);
            let _ = GlobalUnlock(hg);
            text
        });
        let _ = CloseClipboard();
        text
    }
}

pub(super) struct Pidls(pub(super) Vec<*mut ITEMIDLIST>);
impl Drop for Pidls { fn drop(&mut self) { for p in &self.0 { unsafe { CoTaskMemFree(Some(*p as *const c_void)) }; } } }

/// Shell menus, clipboard and drag data all use the same item binding.
pub(super) fn ui<T: Interface>(h: HWND, paths: &[PathBuf]) -> Result<T> {
    selection_ui(h, paths, crate::desk())
}

pub fn data_object_for(h: *mut c_void, paths: &[PathBuf]) -> Result<IDataObject> {
    ui(HWND(h), paths)
}

unsafe fn mixed_context_menu<T: Interface>(h: HWND, abs: &mut [*mut ITEMIDLIST], cb: Option<IContextMenuCB>) -> Result<T> {
    use std::mem::ManuallyDrop;
    unsafe {
        let mut root = ITEMIDLIST::default();
        let desktop_folder: IShellFolder = SHGetDesktopFolder()?;
        let ids: Vec<*const ITEMIDLIST> = abs.iter().map(|p| p.cast_const()).collect();
        // IShellItemArray::BindToHandler(BHID_SFUIObject) returns E_FAIL across different folders,
        // so pass the array's association info to SHCreateDefaultContextMenu with Desktop-relative full PIDLs.
        let assoc: Option<IUnknown> = SHCreateShellItemArrayFromIDLists(&ids)
            .and_then(|a| a.BindToHandler::<_, IQueryAssociations>(None, &BHID_AssociationArray)).ok().map(Into::into);
        let dcm = DEFCONTEXTMENU {
            hwnd: h, pcmcb: ManuallyDrop::new(cb), pidlFolder: &mut root, psf: ManuallyDrop::new(Some(desktop_folder)),
            cidl: abs.len() as u32, apidl: abs.as_mut_ptr(), punkAssociationInfo: ManuallyDrop::new(assoc), cKeys: 0, aKeys: std::ptr::null(),
        };
        let result = SHCreateDefaultContextMenu(&dcm);
        let _ = (ManuallyDrop::into_inner(dcm.pcmcb), ManuallyDrop::into_inner(dcm.psf), ManuallyDrop::into_inner(dcm.punkAssociationInfo));
        result
    }
}

pub(super) fn selection_ui<T: Interface>(h: HWND, paths: &[PathBuf], desktop: bool) -> Result<T> {
    unsafe {
        if paths.is_empty() {
            if !desktop { return Err(E_INVALIDARG.into()); }
            // Right-click on empty desktop: the desktop folder's own background menu, with DesktopBackground\Shell extensions (#2584)
            let folder: IShellFolder = SHGetDesktopFolder()?;
            return folder.CreateViewObject(h);
        }
        let mut abs = Pidls(vec![]);
        for p in paths {
            abs.0.push(SHGetIDListFromObject(&item(p)?)?);
        }
        let mixed = paths.windows(2).any(|p| p[0].parent() != p[1].parent());
        if !desktop && mixed {
            if T::IID == IDataObject::IID && paths.iter().all(|p| p.is_absolute()) {
                // An empty desktop PIDL lets CIDLData take absolute IDs from different search-result folders.
                let ids: Vec<_> = abs.0.iter().map(|p| p.cast_const()).collect();
                return CIDLData_CreateFromIDArray(&ITEMIDLIST::default(), Some(&ids))?.cast();
            }
            if matches!(T::IID, IContextMenu::IID | IContextMenu2::IID | IContextMenu3::IID) {
                return mixed_context_menu(h, &mut abs.0, None);
            }
        }
        if desktop && mixed {
            // User and Public Desktop files have different filesystem parents. Binding a Public Desktop
            // child ID to the first item's folder can target another file with the same name.
            // Parse each path through the Desktop folder so its PIDL is a real Desktop child on every Windows
            // build; full file-system PIDLs from another parent crashed the shell menu on Windows 11 26200 (#1042).
            let desktop_folder: IShellFolder = SHGetDesktopFolder()?;
            let mut ids: Vec<*const ITEMIDLIST> = Vec::with_capacity(paths.len());
            for p in paths {
                let mut name = wide(p);
                let mut pidl = std::ptr::null_mut();
                desktop_folder.ParseDisplayName(h, None::<&IBindCtx>, PWSTR(name.as_mut_ptr()), None, &mut pidl, std::ptr::null_mut())?;
                abs.0.push(pidl);
                ids.push(pidl.cast_const());
            }
            return desktop_folder.GetUIObjectOf(h, &ids, None);
        }
        let parent: IShellFolder = SHBindToParent(abs.0[0], None)?;
        let kids: Vec<*const ITEMIDLIST> = abs.0.iter().map(|&p| ILFindLastID(p) as *const _).collect();
        parent.GetUIObjectOf(h, &kids, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemID};

    #[implement(IContextMenuCB)]
    struct CaptureDataPaths(std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>);
    impl IContextMenuCB_Impl for CaptureDataPaths_Impl {
        fn CallBack(&self, _psf: Ref<IShellFolder>, _hwndowner: HWND, pdtobj: Ref<IDataObject>, umsg: u32, _wparam: WPARAM, _lparam: LPARAM) -> Result<()> {
            if let Ok(d) = pdtobj.ok() {
                if let Ok(paths) = hdrop_paths(d) {
                    *self.0.lock().unwrap() = paths;
                }
            }
            if umsg == DFM_MERGECONTEXTMENU.0 as u32 { return Ok(()); }
            Err(E_NOTIMPL.into())
        }
    }

    fn canonical_sorted(paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = paths.iter().map(|p| fs::canonicalize(p).unwrap()).collect();
        out.sort();
        out
    }

    unsafe fn menu_verbs(cm: &IContextMenu) -> (i32, Vec<String>) {
        unsafe {
            let menu = CreatePopupMenu().unwrap();
            let loaded = cm.QueryContextMenu(menu, 0, 1, 0x7FFF, CMF_NORMAL);
            let count = GetMenuItemCount(Some(menu));
            let mut verbs = vec![];
            for i in 0..count.max(0) {
                let id = GetMenuItemID(menu, i);
                if (1..=0x7FFF).contains(&id) {
                    if let Some(v) = super::super::menu_util::command_verb(cm, id as i32) {
                        verbs.push(v);
                    }
                }
            }
            DestroyMenu(menu).unwrap();
            loaded.ok().unwrap();
            (count, verbs)
        }
    }

    #[test]
    fn a_busy_clipboard_is_tried_again_and_other_errors_are_not() {
        let run = |busy: u32, last: Result<()>| {
            let mut calls = 0;
            let r = when_free(|| { calls += 1; if calls <= busy { Err(CLIPBRD_E_CANT_OPEN.into()) } else { last.clone() } });
            (calls, r.map_err(|e| e.code()))
        };
        assert_eq!(run(2, Ok(())), (3, Ok(())));
        assert_eq!(run(0, Err(E_FAIL.into())), (1, Err(E_FAIL)));
        assert_eq!(run(u32::MAX, Ok(())), (11, Err(CLIPBRD_E_CANT_OPEN)));
    }

    #[test]
    fn empty_desktop_selection_is_the_desktop_background_menu() {
        super::super::init();
        unsafe {
            let cm: IContextMenu = selection_ui(HWND::default(), &[], true).unwrap();
            let (items, _) = menu_verbs(&cm);
            assert!(items > 0);
        }
    }

    #[test]
    fn empty_non_desktop_selection_returns_invalid_arg() {
        super::super::init();
        let cm_err = selection_ui::<IContextMenu>(HWND::default(), &[], false).unwrap_err();
        assert_eq!(cm_err.code(), E_INVALIDARG);
        let do_err = selection_ui::<IDataObject>(HWND::default(), &[], false).unwrap_err();
        assert_eq!(do_err.code(), E_INVALIDARG);
    }

    #[test]
    fn mixed_selection_context_menu_targets_actual_folders() {
        super::super::init();
        let root = std::env::temp_dir().join(format!("rx-mixed-cm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let a = root.join("DirA").join("a.txt");
        let b = root.join("DirB").join("notes.txt");
        let decoy = root.join("DirA").join("notes.txt");
        let sub = root.join("DirB").join("Sub");
        fs::create_dir_all(a.parent().unwrap()).unwrap();
        fs::create_dir_all(&sub).unwrap();
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();

        let check_mixed = |paths: &[PathBuf]| unsafe {
            let cm: IContextMenu = selection_ui(HWND::default(), paths, false).unwrap();
            assert!(cm.cast::<IContextMenu2>().is_ok());
            assert!(cm.cast::<IContextMenu3>().is_ok());
            let (count, verbs) = menu_verbs(&cm);
            assert!(count > 0);
            assert!(verbs.iter().any(|v| v == "copy"));
            assert!(verbs.iter().any(|v| v == "delete"));
            assert!(verbs.iter().any(|v| v == "properties"));
            assert!(!verbs.iter().any(|v| v == "manage"), "must not bind as This PC: {verbs:?}");

            // Verify the IDataObject constructed inside SHCreateDefaultContextMenu holds the exact paths.
            let mut abs = Pidls(vec![]);
            for p in paths { abs.0.push(SHGetIDListFromObject(&item(p).unwrap()).unwrap()); }
            let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
            let cb: IContextMenuCB = CaptureDataPaths(seen.clone()).into();
            let cm_cb: IContextMenu = mixed_context_menu(HWND::default(), &mut abs.0, Some(cb)).unwrap();
            drop(abs);
            let (cb_count, _) = menu_verbs(&cm_cb);
            assert!(cb_count > 0);
            let got = canonical_sorted(&seen.lock().unwrap());
            assert_eq!(got, canonical_sorted(paths));
        };

        // 1. DirA\notes.txt does not exist yet
        check_mixed(&[a.clone(), b.clone()]);
        // 2. DirA\notes.txt exists as an unselected decoy in paths[0]'s folder
        fs::write(&decoy, b"decoy").unwrap();
        check_mixed(&[a.clone(), b.clone()]);
        // 3. Same-named files across different folders remain distinct
        check_mixed(&[decoy.clone(), b.clone()]);
        // 4. Mixed file + folder across different directories
        check_mixed(&[a.clone(), sub.clone()]);

        let _ = fs::remove_dir_all(&root);
    }
}
