use std::{cell::RefCell, ffi::c_void, path::PathBuf};
use windows::{core::*, Win32::{Foundation::*, System::{Com::IDataObject, Ole::*, SystemServices::{MK_RBUTTON, MODIFIERKEYS_FLAGS}}, UI::WindowsAndMessaging::*}};
use super::{drop_util::{ask, hdrop_paths, create_shortcut}, drop::{from_bin, restore_dropped, to_do, transfer}};

/// Files dropped onto a tab go into that tab's folder; held over another tab for a moment, that tab opens, so they
/// can be dropped into its list (or a second window's) instead.
#[implement(IDropTarget)]
struct TabDrop { main: isize, chrome: isize, dragged: RefCell<Vec<PathBuf>>, right: std::cell::Cell<bool> }

thread_local! { static OVER: std::cell::Cell<Option<(usize, std::time::Instant)>> = const { std::cell::Cell::new(None) }; }

impl TabDrop {
    /// The tab under the drag and its folder, when something can be dropped there (not into an open archive).
    fn target(&self, pt: &POINTL) -> Option<(usize, PathBuf)> {
        let mut p = windows_sys::Win32::Foundation::POINT { x: pt.x, y: pt.y };
        let i = unsafe {
            windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.chrome as _, &mut p);
            crate::ui::tab_at(self.chrome as _, p.x, p.y)?
        };
        let dir = crate::ST.with(|c| c.try_borrow().ok().and_then(|s| s.tabs.get(i).map(|t| t.dir.clone())))?;
        dir.is_dir().then_some((i, dir))
    }

    fn over(&self, k: MODIFIERKEYS_FLAGS, pt: &POINTL, allowed: DROPEFFECT) -> DROPEFFECT {
        let Some((i, to)) = self.target(pt) else {
            OVER.set(None);
            return DROPEFFECT_NONE;
        };
        let active = crate::ST.with(|c| c.try_borrow().map_or(i, |s| s.active));
        match OVER.get() {
            Some((j, since)) if j == i => {
                if i != active && since.elapsed().as_millis() > 700 {
                    // the tab opens under the pointer, like a browser's
                    unsafe { let _ = PostMessageW(Some(HWND(self.main as *mut c_void)), crate::wm::WM_UI, WPARAM(1), LPARAM(i as isize)); }
                    OVER.set(None);
                }
            }
            _ => OVER.set(Some((i, std::time::Instant::now()))),
        }
        let link = DROPEFFECT(crate::drop_effect::shortcut(k.0, allowed.0));
        if link != DROPEFFECT_NONE { link } else { transfer(k, allowed, &self.dragged.borrow(), &to) }
    }
}

impl IDropTarget_Impl for TabDrop_Impl {
    fn DragEnter(&self, o: Ref<'_, IDataObject>, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        *self.dragged.borrow_mut() = o.ok().and_then(hdrop_paths).unwrap_or_default();
        self.right.set(k.contains(MK_RBUTTON));
        unsafe { *e = self.over(k, pt, *e) };
        Ok(())
    }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { *e = self.over(k, pt, *e) }; Ok(()) }
    fn DragLeave(&self) -> Result<()> { OVER.set(None); Ok(()) }
    fn Drop(&self, o: Ref<'_, IDataObject>, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        OVER.set(None);
        let allowed = unsafe { *e };
        unsafe { *e = DROPEFFECT_NONE };
        let Some((_, to)) = self.target(pt) else { return Ok(()) };
        let paths = hdrop_paths(o.ok()?)?;
        if from_bin(&paths) { return restore_dropped(self.main, &paths, &to); } // as in the list: `e` says none, the source deletes nothing
        if self.right.get() {
            unsafe { *e = ask(self.main, o.ok()?, &paths, pt, allowed, &to)? };
            return Ok(());
        }
        if crate::drop_effect::shortcut(k.0, allowed.0) == DROPEFFECT_LINK.0 {
            let mut made = false;
            for p in &paths {
                match create_shortcut(p, &to) {
                    Ok(_) => made = true,
                    Err(e) => crate::warn(self.main as *mut c_void, &e),
                }
            }
            if made {
                unsafe { *e = DROPEFFECT_LINK };
                unsafe { let _ = PostMessageW(Some(HWND(self.main as *mut c_void)), crate::WM_APP, WPARAM(0), LPARAM(0)); }
            }
            return Ok(());
        }
        // a folder never goes into itself
        let eff = transfer(k, allowed, &paths, &to);
        let copy = eff == DROPEFFECT_COPY;
        let paths: Vec<PathBuf> = to_do(paths, &to, copy).into_iter().filter(|p| !to.starts_with(p)).collect();
        if paths.is_empty() || eff == DROPEFFECT_NONE { return Ok(()); }
        unsafe { *e = super::drop_async::dispatch_drop(self.main, o.ok().ok(), paths, to, !copy, eff, crate::actions::AfterTransfer::Refresh) };
        Ok(())
    }
}

pub fn register_tab_drop(chrome: *mut c_void, main: isize) -> Result<()> {
    let t: IDropTarget = TabDrop { main, chrome: chrome as isize, dragged: Default::default(), right: Default::default() }.into();
    unsafe { RegisterDragDrop(HWND(chrome), &t) }
}

#[cfg(test)]
mod drop_tests {
    use std::path::PathBuf;

    #[test]
    fn only_programs_take_dropped_files() {
        assert!(super::super::drop_util::takes_files(&PathBuf::from(r"C:\a\tool.EXE")));
        for name in ["notes.txt", "page.hta", "run.vbs", "setup.msi", "noext"] {
            assert!(!super::super::drop_util::takes_files(&PathBuf::from(name)), "{name}");
        }
    }

    #[test]
    fn dropped_files_become_quoted_arguments() {
        let paths = [PathBuf::from(r"C:\a b\one.txt"), PathBuf::from(r"D:\two.txt")];
        assert_eq!(super::super::drop_util::drop_args(&paths), r#""C:\a b\one.txt" "D:\two.txt""#);
    }

    #[test]
    fn alt_drop_creates_a_shortcut_with_a_free_name() {
        use windows::{core::{PCWSTR, Interface}, Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoInitializeEx, IPersistFile, COINIT_APARTMENTTHREADED, STGM_READ}, UI::Shell::{IShellLinkW, ShellLink}}};
        use std::ptr;
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let base = std::env::temp_dir().join(format!("rx-shortcut-{}", std::process::id()));
        let (dest, src) = (base.join("dest"), base.join("src dir"));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        let file = src.join("a file.txt");
        std::fs::write(&file, "x").unwrap();
        let a = super::super::drop_util::create_shortcut(&file, &dest).unwrap();
        assert_eq!(a.file_name().unwrap(), "a file.txt - Shortcut.lnk");
        let b = super::super::drop_util::create_shortcut(&file, &dest).unwrap();
        assert_eq!(b.file_name().unwrap(), "a file.txt - Shortcut (2).lnk");
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.cast::<IPersistFile>().unwrap().Load(PCWSTR(super::super::fileop::wide(&a).as_ptr()), STGM_READ).unwrap();
            let mut buf = [0u16; 1024];
            l.GetPath(&mut buf, ptr::null_mut(), 0).unwrap();
            let n = buf.iter().position(|&c| c == 0).unwrap();
            // GetPath can return the 8.3 short form (RUNNER~1), so compare resolved paths.
            let got = std::fs::canonicalize(String::from_utf16_lossy(&buf[..n])).unwrap();
            let want = std::fs::canonicalize(&file).unwrap();
            assert_eq!(got, want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_drop_that_changes_nothing_is_skipped() {
        let p = |s: &str| PathBuf::from(s);
        let to = p(r"C:\a");
        assert!(super::super::drop::to_do(vec![p(r"C:\a")], &p(r"C:\a\child"), true).is_empty());
        let list = || vec![p(r"C:\a"), p(r"C:\a\x.txt"), p(r"C:\b\y.txt")];
        assert_eq!(super::super::drop::to_do(list(), &to, false), [p(r"C:\b\y.txt")]);
        assert_eq!(super::super::drop::to_do(list(), &to, true), [p(r"C:\a\x.txt"), p(r"C:\b\y.txt")]); // Ctrl: a copy next to it
    }

    #[test]
    fn ctrl_copies_and_shift_moves_like_explorer() {
        let (c, d) = (PathBuf::from(r"C:\a\x.txt"), PathBuf::from(r"D:\b"));
        let any = windows::Win32::System::Ole::DROPEFFECT(windows::Win32::System::Ole::DROPEFFECT_COPY.0 | windows::Win32::System::Ole::DROPEFFECT_MOVE.0);
        let effect = |keys, to: &PathBuf| super::super::drop::transfer(windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS(keys), any, std::slice::from_ref(&c), to);
        let copies = |keys, to: &PathBuf| effect(keys, to) == windows::Win32::System::Ole::DROPEFFECT_COPY;
        assert!(copies(0, &d)); // another drive copies
        assert!(!copies(0, &PathBuf::from(r"C:\b"))); // the same drive moves
        assert!(copies(8, &PathBuf::from(r"C:\b"))); // Ctrl
        assert!(!copies(4, &d)); // Shift
        assert!(effect(12, &d) == windows::Win32::System::Ole::DROPEFFECT_NONE); // both ask for a shortcut: never a transfer
    }

    #[test]
    fn paste_data_object_transfers_virtual_rdp_files() {
        use windows::{core::*, Win32::{Foundation::*, System::{Com::*, DataExchange::RegisterClipboardFormatW, Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock}, Ole::*}, UI::Shell::*}};

        #[implement(IDataObject)]
        struct VirtualFiles {
            cf_desc: u16,
            cf_contents: u16,
            cf_effect: u16,
            items: Vec<(String, bool, Vec<u8>)>,
        }

        impl IDataObject_Impl for VirtualFiles_Impl {
            fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
                unsafe {
                    let f = &*f;
                    if f.cfFormat == self.cf_desc && (f.tymed & TYMED_HGLOBAL.0 as u32) != 0 {
                        let header = size_of::<u32>();
                        let elem = size_of::<FILEDESCRIPTORW>();
                        let hg = GlobalAlloc(GMEM_MOVEABLE, header + elem * self.items.len())?;
                        let base = GlobalLock(hg) as *mut u8;
                        std::ptr::write_unaligned(base as *mut u32, self.items.len() as u32);
                        for (i, (name, is_dir, data)) in self.items.iter().enumerate() {
                            let mut fd: FILEDESCRIPTORW = std::mem::zeroed();
                            fd.dwFlags = (FD_ATTRIBUTES.0 | FD_FILESIZE.0) as u32;
                            fd.dwFileAttributes = if *is_dir { 0x10 } else { 0x80 };
                            fd.nFileSizeLow = data.len() as u32;
                            let mut buf = [0u16; 260];
                            for (dst, src) in buf.iter_mut().zip(name.encode_utf16()) {
                                *dst = src;
                            }
                            fd.cFileName = buf;
                            std::ptr::write_unaligned(base.add(header + i * elem) as *mut FILEDESCRIPTORW, fd);
                        }
                        let _ = GlobalUnlock(hg);
                        return Ok(STGMEDIUM {
                            tymed: TYMED_HGLOBAL.0 as u32,
                            u: STGMEDIUM_0 { hGlobal: hg },
                            pUnkForRelease: std::mem::ManuallyDrop::new(None),
                        });
                    }
                    if f.cfFormat == self.cf_contents && (f.tymed & TYMED_ISTREAM.0 as u32) != 0 {
                        let idx = usize::try_from(f.lindex).map_err(|_| Error::from(DV_E_LINDEX))?;
                        let (_, _, data) = self.items.get(idx).ok_or_else(|| Error::from(DV_E_LINDEX))?;
                        let stm = SHCreateMemStream(Some(data)).ok_or_else(|| Error::from(E_OUTOFMEMORY))?;
                        return Ok(STGMEDIUM {
                            tymed: TYMED_ISTREAM.0 as u32,
                            u: STGMEDIUM_0 { pstm: std::mem::ManuallyDrop::new(Some(stm)) },
                            pUnkForRelease: std::mem::ManuallyDrop::new(None),
                        });
                    }
                    if f.cfFormat == self.cf_effect && (f.tymed & TYMED_HGLOBAL.0 as u32) != 0 {
                        let hg = GlobalAlloc(GMEM_MOVEABLE, 4)?;
                        *(GlobalLock(hg) as *mut u32) = DROPEFFECT_COPY.0;
                        let _ = GlobalUnlock(hg);
                        return Ok(STGMEDIUM {
                            tymed: TYMED_HGLOBAL.0 as u32,
                            u: STGMEDIUM_0 { hGlobal: hg },
                            pUnkForRelease: std::mem::ManuallyDrop::new(None),
                        });
                    }
                    Err(DV_E_FORMATETC.into())
                }
            }
            fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> { Err(E_NOTIMPL.into()) }
            fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
                unsafe {
                    let f = &*f;
                    let ok = (f.cfFormat == self.cf_desc && (f.tymed & TYMED_HGLOBAL.0 as u32) != 0)
                        || (f.cfFormat == self.cf_contents && (f.tymed & TYMED_ISTREAM.0 as u32) != 0 && (f.lindex == -1 || (f.lindex >= 0 && (f.lindex as usize) < self.items.len())))
                        || (f.cfFormat == self.cf_effect && (f.tymed & TYMED_HGLOBAL.0 as u32) != 0);
                    if ok { S_OK } else { DV_E_FORMATETC }
                }
            }
            fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
                unsafe { if !out.is_null() { (*out).ptd = std::ptr::null_mut(); } }
                DATA_S_SAMEFORMATETC
            }
            fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> { Ok(()) }
            fn EnumFormatEtc(&self, dir: u32) -> Result<IEnumFORMATETC> {
                if dir != DATADIR_GET.0 as u32 {
                    return Err(E_NOTIMPL.into());
                }
                let fmts = [
                    FORMATETC { cfFormat: self.cf_desc, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 },
                    FORMATETC { cfFormat: self.cf_contents, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_ISTREAM.0 as u32 },
                    FORMATETC { cfFormat: self.cf_effect, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 },
                ];
                unsafe { SHCreateStdEnumFmtEtc(&fmts) }
            }
            fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> Result<u32> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
            fn DUnadvise(&self, _: u32) -> Result<()> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
            fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
        }

        unsafe { let _ = OleInitialize(None); }
        let dir = std::env::temp_dir().join(format!("rust-explorer-rdp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let data: IDataObject = unsafe {
            VirtualFiles {
                cf_desc: RegisterClipboardFormatW(w!("FileGroupDescriptorW")) as u16,
                cf_contents: RegisterClipboardFormatW(w!("FileContents")) as u16,
                cf_effect: RegisterClipboardFormatW(w!("Preferred DropEffect")) as u16,
                items: vec![
                    ("hello.txt".into(), false, b"from rdp".to_vec()),
                    ("sub".into(), true, vec![]),
                    (r"sub\nested.txt".into(), false, b"nested payload".to_vec()),
                ],
            }.into()
        };

        // Verify IFileOperation::CopyItems alone rejects virtual FileGroupDescriptorW data (reproduces #617)
        let copy_items_hr = unsafe {
            let fo: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).unwrap();
            let dest = super::super::fileop::item(&dir).unwrap();
            fo.CopyItems(&data, &dest)
        };
        assert!(copy_items_hr.is_err(), "expected IFileOperation::CopyItems to reject virtual FileGroupDescriptorW data");

        // Verify paste_data_object succeeds and materializes both files and subdirectories
        super::super::fileop::paste_data_object(HWND::default(), &data, &dir).expect("paste_data_object should transfer virtual files");
        assert_eq!(std::fs::read(dir.join("hello.txt")).unwrap(), b"from rdp");
        assert_eq!(std::fs::read(dir.join("sub").join("nested.txt")).unwrap(), b"nested payload");

        // Verify non-file virtual data objects (e.g. plain text / URLs) are not pasted as files
        let empty_data: IDataObject = VirtualFiles {
            cf_desc: 0,
            cf_contents: 0,
            cf_effect: 0,
            items: vec![],
        }.into();
        assert!(!super::super::fileop::has_virtual_files(&empty_data));
        assert!(super::super::fileop::paste_data_object(HWND::default(), &empty_data, &dir).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
