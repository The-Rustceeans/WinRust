use std::{ffi::c_void, path::{Path, PathBuf}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Ole::*, SystemServices::{MK_RBUTTON, MODIFIERKEYS_FLAGS}}, UI::{Shell::*, WindowsAndMessaging::*}}};
use super::{fileop::{has_virtual_files, paste_data_object}, drop_util::{DropAt, handle_right_drop, hdrop_paths, takes_files, open_with_files, create_shortcut}};

#[implement(IDropTarget)]
struct DropT { main: isize, own: isize, dragged: std::cell::RefCell<Vec<PathBuf>>, pin: std::cell::Cell<bool>, pin_ok: std::cell::Cell<bool>, lit: std::cell::Cell<isize>, right: std::cell::Cell<bool>, helper: Option<IDropTargetHelper>, virtual_files: std::cell::Cell<bool>, data: std::cell::RefCell<Option<IDataObject>>, orig_desc: std::cell::RefCell<Option<Vec<u8>>>, desc_set: std::cell::Cell<bool> }

pub(super) fn transfer(keys: MODIFIERKEYS_FLAGS, allowed: DROPEFFECT, paths: &[PathBuf], to: &std::path::Path) -> DROPEFFECT {
    DROPEFFECT(crate::drop_effect::choose(keys.0, allowed.0, paths, to))
}

/// What a drop onto `to` really has to do: nothing for a folder onto itself, or a move into the folder it is in.
pub(super) fn to_do(paths: Vec<PathBuf>, to: &std::path::Path, copy: bool) -> Vec<PathBuf> {
    paths.into_iter().filter(|p| !to.starts_with(p) && (copy || p.parent() != Some(to))).collect()
}

impl DropT {
    /// The folder a drop at screen point `pt` goes into, lighting what the pointer is over (#187): a folder of the
    /// left pane, a folder row (or desktop icon), else the folder shown.
    fn target(&self, pt: &POINTL) -> Option<DropAt> {
        use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::ScreenToClient};
        let mut p = POINT { x: pt.x, y: pt.y };
        let nav = crate::ui::nav_window();
        if self.own == nav {
            unsafe { ScreenToClient(nav as _, &mut p) };
            // a folder dropped on an empty part of the pane is pinned to Quick access, like Explorer
            if let Some(h) = crate::ui::nav_at(p.y).filter(|(_, path)| !crate::ui::command_row(path)) {
                self.pin.set(false);
                crate::ui::nav_pin_hot(false);
                crate::ui::nav_hot(h.0 as i32);
                return (!crate::this_pc(&h.1)).then_some(DropAt::Folder(h.1));
            }
            let pin = self.pin_ok.get() && crate::ui::nav_pin_zone(p.y);
            self.pin.set(pin);
            crate::ui::nav_hot(-1);
            crate::ui::nav_pin_hot(pin);
            return None;
        }
        self.pin.set(false);
        let list = crate::ST.with_borrow(|st| st.list);
        unsafe { ScreenToClient(list, &mut p) };
        let mut ht: crate::LVHITTESTINFO = unsafe { std::mem::zeroed() };
        ht.pt = p;
        let i = crate::put(list, crate::LVM_HITTEST, 0, &mut ht as *mut _ as isize);
        let row = crate::ST.with_borrow(|st| {
            let r = usize::try_from(i).ok().and_then(|i| st.rows.get(i)).filter(|r| !r.hdr && (r.dir || r.name == crate::BIN || takes_files(Path::new(&r.name))))?;
            let p = crate::exact::row_path(&st.dir, &r.name);
            Some(if r.name == crate::BIN { DropAt::Bin(p) } else if r.dir { DropAt::Folder(p) } else { DropAt::File(p) })
        });
        // an item that is being dragged is no target for itself
        let row = row.filter(|d| !self.dragged.borrow().iter().any(|p| p == d.path()));
        self.light(if row.is_some() { i } else { -1 });
        // nothing can be dropped into an archive, nor beside search hits: they are in many folders
        if crate::in_zip() || (row.is_none() && crate::ui::searching()) { return None; }
        row.or_else(|| {
            let dir = crate::cur_dir();
            (!crate::this_pc(&dir)).then_some(DropAt::Folder(dir))
        })
    }

    fn light(&self, i: isize) {
        let old = self.lit.replace(i);
        if old == i { return; }
        let list = crate::ST.with_borrow(|st| st.list);
        for (row, state) in [(old, 0), (i, crate::LVIS_DROPHILITED)] {
            if row < 0 { continue; }
            let mut it: crate::LVITEMW = unsafe { std::mem::zeroed() };
            it.stateMask = crate::LVIS_DROPHILITED;
            it.state = state;
            crate::put(list, crate::LVM_SETITEMSTATE, row as usize, &it as *const _ as isize);
            crate::put(list, crate::LVM_REDRAWITEMS, row as usize, row);
        }
        if crate::desk() { unsafe { crate::desk_alpha::request_render(list) }; }
    }

    fn unlight(&self) {
        if self.own == crate::ui::nav_window() { crate::ui::nav_hot(-1); crate::ui::nav_pin_hot(false); } else { self.light(-1); }
    }

    fn sync_drop_hint(&self) {
        let ins = crate::desk::inserting();
        if ins == self.desc_set.get() { return; }
        if let Some(o) = self.data.borrow().as_ref() {
            super::drop_util::set_drop_description(o, ins, self.orig_desc.borrow().as_deref());
            self.desc_set.set(ins);
        }
    }

    unsafe fn offer(&self, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) {
        let to = self.target(pt);
        unsafe {
            *e = if self.pin.get() {
                DROPEFFECT_LINK
            } else {
            match to {
                None => DROPEFFECT_NONE,
                Some(DropAt::Bin(_)) => {
                    if self.dragged.borrow().is_empty() { DROPEFFECT_NONE } else { DROPEFFECT(DROPEFFECT_MOVE.0 & (*e).0) }
                }
                Some(DropAt::File(_)) => {
                    if self.dragged.borrow().is_empty() { DROPEFFECT_NONE }
                    else if (*e).0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK }
                    else { DROPEFFECT(DROPEFFECT_COPY.0 & (*e).0) }
                }
                Some(DropAt::Folder(to)) => {
                    let link = DROPEFFECT(crate::drop_effect::shortcut(k.0, (*e).0));
                    if self.virtual_files.get() { DROPEFFECT(DROPEFFECT_COPY.0 & (*e).0) }
                    else if link != DROPEFFECT_NONE { link } else { transfer(k, *e, &self.dragged.borrow(), &to) }
                }
                }
            }
        };
    }
    fn notify_drop(&self, o: &Ref<'_, IDataObject>, pt: &POINTL, eff: DROPEFFECT) {
        if let (Some(h), Ok(obj)) = (&self.helper, o.ok()) {
            let p = POINT { x: pt.x, y: pt.y };
            unsafe { let _ = h.Drop(obj, &p, eff); }
        }
    }
}

impl IDropTarget_Impl for DropT_Impl {
    fn DragEnter(&self, o: Ref<'_, IDataObject>, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let paths = o.ok().and_then(hdrop_paths).unwrap_or_default();
        let obj = o.ok().ok();
        *self.data.borrow_mut() = obj.cloned();
        *self.orig_desc.borrow_mut() = obj.and_then(super::drop_util::take_drop_description);
        self.desc_set.set(false);
        self.pin_ok.set(!paths.is_empty() && paths.iter().all(|p| p.is_dir()));
        self.virtual_files.set(paths.is_empty() && o.ok().is_ok_and(has_virtual_files));
        *self.dragged.borrow_mut() = paths;
        self.right.set(k.contains(MK_RBUTTON));
        unsafe {
            self.offer(k, pt, e);
            if let (Some(h), Ok(obj)) = (&self.helper, o.ok()) {
                let p = POINT { x: pt.x, y: pt.y };
                let _ = h.DragEnter(HWND(self.own as *mut c_void), obj, &p, *e);
            }
        }
        Ok(())
    }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        if crate::desk::dragging() && self.own == crate::ST.with_borrow(|st| st.list as isize) {
            crate::desk::drag_update_preview_at((pt.x, pt.y));
        }
        unsafe {
            self.offer(k, pt, e);
            self.sync_drop_hint();
            if let Some(h) = &self.helper { let p = POINT { x: pt.x, y: pt.y }; let _ = h.DragOver(&p, *e); }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.unlight();
        if crate::desk::dragging() {
            let list = crate::ST.with_borrow(|st| st.list);
            if self.own == list as isize { crate::desk::hide_preview_ghost(list); }
        }
        self.sync_drop_hint();
        if let Some(h) = &self.helper { unsafe { let _ = h.DragLeave(); } }
        Ok(())
    }
    fn Drop(&self, o: Ref<'_, IDataObject>, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let allowed = unsafe { *e };
        unsafe { *e = DROPEFFECT_NONE };
        let to = self.target(pt);
        let pin = self.pin.get();
        self.unlight();
        if pin {
            // dropped on the pane's empty part: pin the folders to Quick access, nothing is moved or copied
            let paths = hdrop_paths(o.ok()?)?;
            let hwnd = self.main as *mut c_void;
            for p in paths.iter().filter(|p| p.is_dir()) {
                crate::menus::edit_pin(hwnd, p, crate::pins::Action::Pin);
            }
            unsafe { *e = DROPEFFECT_LINK };
            self.notify_drop(&o, pt, DROPEFFECT_LINK);
            return Ok(());
        }
        if crate::desk::dragging() {
            // desktop icons dropped back on the desktop: a move of the icons, not of the files (the dragger finishes it)
            crate::desk::dropped_here((pt.x, pt.y));
            unsafe { *e = DROPEFFECT_NONE };
            self.notify_drop(&o, pt, DROPEFFECT_NONE);
            return Ok(());
        }
        let Some(to) = to else {
            unsafe { *e = DROPEFFECT_NONE };
            self.notify_drop(&o, pt, DROPEFFECT_NONE);
            return Ok(());
        };
        if self.right.get() {
            if let Some(res) = handle_right_drop(self.main, o.ok()?, &self.dragged.borrow(), pt, allowed, &to, |eff| self.notify_drop(&o, pt, eff)) {
                unsafe { *e = res? };
                return Ok(());
            }
        }
        if self.virtual_files.get() {
            // no files on disk (a mail attachment): the folder's own drop target writes them
            if let DropAt::Folder(dir) = &to {
                let done = paste_data_object(HWND(self.main as *mut c_void), o.ok()?, dir)?;
                let eff = if done { DROPEFFECT(DROPEFFECT_COPY.0 & allowed.0) } else { DROPEFFECT_NONE };
                unsafe { *e = eff };
                self.notify_drop(&o, pt, eff);
                if done { crate::undo::record_unsupported(); }
                unsafe { let _ = PostMessageW(Some(HWND(self.main as *mut c_void)), crate::WM_APP, WPARAM(0), LPARAM(0)); }
                return Ok(());
            }
        }
        let paths = hdrop_paths(o.ok()?)?;
        let (to, bin) = match to {
            DropAt::File(target) => {
                if paths.is_empty() {
                    self.notify_drop(&o, pt, DROPEFFECT_NONE);
                } else {
                    open_with_files(HWND(self.main as *mut c_void), &target, &paths);
                    let eff = DROPEFFECT(DROPEFFECT_LINK.0 & allowed.0);
                    unsafe { *e = eff };
                    self.notify_drop(&o, pt, eff);
                }
                return Ok(());
            }
            DropAt::Bin(p) => (p, true),
            DropAt::Folder(p) => (p, false),
        };
        if bin {
            // onto the Recycle Bin icon: into the bin, undoable, like Explorer
            if paths.is_empty() || allowed.0 & DROPEFFECT_MOVE.0 == 0 {
                self.notify_drop(&o, pt, DROPEFFECT_NONE);
                return Ok(());
            }
            self.notify_drop(&o, pt, DROPEFFECT_MOVE);
            if crate::undo::delete_to_bin(self.main as *mut c_void, &paths, &to) {
                unsafe { *e = DROPEFFECT_MOVE }; // the source hears "moved" only when it was
            }
            unsafe { let _ = PostMessageW(Some(HWND(self.main as *mut c_void)), crate::WM_APP, WPARAM(0), LPARAM(0)); }
            return Ok(());
        }
        if from_bin(&paths) {
            unsafe { *e = DROPEFFECT_NONE }; // done here: the source must not delete anything
            self.notify_drop(&o, pt, DROPEFFECT_NONE);
            return restore_dropped(self.main, &paths, &to);
        }
        if crate::drop_effect::shortcut(k.0, allowed.0) == DROPEFFECT_LINK.0 {
            if paths.is_empty() {
                self.notify_drop(&o, pt, DROPEFFECT_NONE);
                return Ok(());
            }
            let mut made = false;
            for p in &paths {
                match create_shortcut(p, &to) {
                    Ok(_) => made = true,
                    Err(e) => crate::warn(self.main as *mut c_void, &e),
                }
            }
            if made {
                unsafe { *e = DROPEFFECT_LINK };
                self.notify_drop(&o, pt, DROPEFFECT_LINK);
                unsafe { let _ = PostMessageW(Some(HWND(self.main as *mut c_void)), crate::WM_APP, WPARAM(0), LPARAM(0)); }
            } else {
                self.notify_drop(&o, pt, DROPEFFECT_NONE);
            }
            return Ok(());
        }
        let eff = transfer(k, allowed, &paths, &to);
        let copy = eff == DROPEFFECT_COPY;
        let paths = to_do(paths, &to, copy);
        if paths.is_empty() || eff == DROPEFFECT_NONE {
            unsafe { *e = DROPEFFECT_NONE };
            self.notify_drop(&o, pt, DROPEFFECT_NONE);
            return Ok(());
        }
        self.notify_drop(&o, pt, eff);
        unsafe { *e = super::drop_async::dispatch_drop(self.main, o.ok().ok(), paths, to, !copy, eff, crate::actions::AfterTransfer::Refresh) };
        Ok(())
    }
}


/// The dragged files are items of the Recycle Bin.
pub(super) fn from_bin(paths: &[PathBuf]) -> bool { paths.iter().all(|p| crate::recycle::bin_item(p).is_some()) }

/// Puts the bin's items `paths` into `to` under their own names: a plain move would bring the raw "$R..." files.
pub(super) fn restore_dropped(main: isize, paths: &[PathBuf], to: &Path) -> Result<()> {
    let failed = paths.iter().filter(|p| crate::recycle::restore_into(p, to).is_err()).count();
    unsafe { let _ = PostMessageW(Some(HWND(main as *mut c_void)), crate::WM_APP, WPARAM(0), LPARAM(0)); }
    if failed == 0 { Ok(()) } else { Err(E_FAIL.into()) }
}

pub fn register_drop(list: *mut c_void, main: isize) -> Result<()> {
    let helper = unsafe { CoCreateInstance::<_, IDropTargetHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() };
    let t: IDropTarget = DropT { main, own: list as isize, dragged: Default::default(), pin: Default::default(), pin_ok: Default::default(), lit: std::cell::Cell::new(-1), right: Default::default(), helper, virtual_files: Default::default(), data: Default::default(), orig_desc: Default::default(), desc_set: Default::default() }.into();
    unsafe { RegisterDragDrop(HWND(list), &t) }
}

