use super::*;
use windows::core::implement;

// ---------- drops: desktop icons land in the active sheet; folder drops offer copy / move ----------

use windows::Win32::Foundation::POINTL;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

#[implement(IDropTarget)]
pub(crate) struct FenceDrop { fence: usize, sheet_items: std::cell::RefCell<Vec<String>> }

/// The paths of an HDROP data object, exactly like sh.rs's own extractor.
pub(crate) fn dropped_paths(o: &IDataObject) -> windows::core::Result<Vec<PathBuf>> {
    unsafe {
        let fmt = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let mut med = o.GetData(&fmt)?;
        let hd = HDROP(med.u.hGlobal.0);
        let mut out = vec![];
        for i in 0..DragQueryFileW(hd, u32::MAX, None) {
            let mut buf = vec![0u16; DragQueryFileW(hd, i, None) as usize + 1];
            let n = DragQueryFileW(hd, i, Some(&mut buf)) as usize;
            out.push(PathBuf::from(String::from_utf16_lossy(&buf[..n])));
        }
        ReleaseStgMedium(&mut med);
        Ok(out)
    }
}

/// Names a drop would actually add to a sheet, preserving order and dropping duplicates against the sheet and within
/// the incoming batch.
pub(crate) fn new_names(existing: &[String], incoming: &[String]) -> Vec<String> {
    let mut fresh: Vec<String> = vec![];
    for name in incoming {
        if !existing.contains(name) && !fresh.contains(name) { fresh.push(name.clone()); }
    }
    fresh
}

/// The effect a fence reports for a desktop-item drag. Putting an icon in a fence only records its name in the sheet;
/// the file stays where it is. Report COPY (only if the drag source permits it) so the OLE source never believes its
/// files were moved and never removes them. Anything the fence will not accept is NONE; MOVE is never advertised.
pub(crate) fn fence_drop_effect(allowed: u32, accepted: bool) -> DROPEFFECT {
    if accepted { DROPEFFECT(allowed & DROPEFFECT_COPY.0) } else { DROPEFFECT_NONE }
}

impl FenceDrop {
    /// The names of the dropped paths that live on the desktop: the user's own desktop folder and the public
    /// desktop (the listing merges both), so a public icon like Steam's drops in as well as a private one.
    fn desktop_names(&self, o: &IDataObject) -> Vec<String> {
        let dirs: Vec<PathBuf> = sh::desktop_dirs();
        dropped_paths(o).unwrap_or_default().into_iter()
            .filter(|p| p.parent().is_some_and(|d| dirs.iter().any(|o| o == d)))
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect()
    }

    fn hwnd(&self) -> Option<HWND> {
        let h = FENCES.lock().ok()?.get(self.fence)?.hwnd.get();
        (h != 0).then_some(h as HWND)
    }

    /// The pointer in this fence's client space, plus its client size.
    fn client_spot(&self, pt: &POINTL) -> Option<(POINT, RECT)> {
        let hwnd = self.hwnd()?;
        let mut p = POINT { x: pt.x, y: pt.y };
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { ScreenToClient(hwnd, &mut p); GetClientRect(hwnd, &mut rc); }
        Some((p, rc))
    }

    /// A folder item under the pointer (with its cell rectangle), or a mirror sheet's mapped folder (anchored at
    /// the pointer). This wins over adding desktop names to the sheet.
    fn target_at(&self, pt: &POINTL) -> Option<(PathBuf, RECT, POINT)> {
        let (p, rc) = self.client_spot(pt)?;
        let fences = FENCES.lock().ok()?;
        let f = fences.get(self.fence)?;
        let sh = f.sheets.get(f.active)?;
        let (folder, anchor) = folder_for_drop(sh, rc.right - rc.left, rc.bottom - rc.top, p, |p| p.is_dir())?;
        Some((folder, anchor, p))
    }

    /// Names cached by DragEnter/DragOver that the active sheet of this fence would newly accept. A folder-mirror
    /// sheet, a missing fence or duplicates return an empty list.
    fn pending_names(&self) -> Vec<String> {
        let incoming = self.sheet_items.borrow();
        let existing = FENCES.lock().ok().and_then(|f| {
            let s = f.get(self.fence)?.sheets.get(f.get(self.fence)?.active)?;
            s.dir().is_none().then(|| s.items.clone())
        });
        existing.map_or_else(Vec::new, |items| new_names(&items, &incoming))
    }
}

impl IDropTarget_Impl for FenceDrop_Impl {
    fn DragEnter(&self, o: windows::core::Ref<'_, IDataObject>, _k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let allowed = unsafe { (*e).0 };
        unsafe { *e = DROPEFFECT_NONE };
        if let Some(old) = drop_choice::close_all() { invalidate_fence(old); }
        let names = self.desktop_names(o.ok()?);
        *self.sheet_items.borrow_mut() = names;
        if let Some((folder, anchor, p)) = self.target_at(pt) {
            if drop_choice::begin(self.fence, folder, anchor, p, allowed) { drop_choice::show_window(self.fence); return Ok(()); }
        }
        let accepted = !self.pending_names().is_empty();
        unsafe { *e = fence_drop_effect(allowed, accepted) };
        Ok(())
    }
    fn DragOver(&self, _k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        if let Some(menu) = drop_choice::state(self.fence) {
            // Still over the fence (a menu row would be its own drop target): a sweep onto another folder
            // re-targets the floating menu at once. No effect until the pointer is on a menu row.
            if let Some((folder, anchor, p)) = self.target_at(pt) {
                if folder != menu.folder && drop_choice::begin(self.fence, folder, anchor, p, menu.allowed) { drop_choice::show_window(self.fence); }
            }
            if let Some(menu) = drop_choice::state(self.fence) {
                if menu.hot.is_some() && drop_choice::set_hot(self.fence, None) { drop_choice::invalidate_window(); }
            }
            unsafe { *e = DROPEFFECT_NONE };
            return Ok(());
        }
        let allowed = unsafe { (*e).0 };
        if let Some((folder, anchor, p)) = self.target_at(pt) {
            if drop_choice::begin(self.fence, folder, anchor, p, allowed) { drop_choice::show_window(self.fence); unsafe { *e = DROPEFFECT_NONE }; return Ok(()); }
        }
        let accepted = !self.pending_names().is_empty();
        unsafe { *e = fence_drop_effect(allowed, accepted) };
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        // Moving from the fence to the floating menu is still the same drag: the menu's own drop target
        // takes over while the pointer stays inside it.
        if drop_choice::cursor_over_window() { return Ok(()); }
        // OLE can deliver the fence's DragLeave just before the floating window's DragEnter. Defer the real
        // close by one message-loop turn so a moving pointer does not hide the menu halfway across the boundary.
        if !drop_choice::defer_after_leave() { drop_choice::close(self.fence); }
        *self.sheet_items.borrow_mut() = vec![];
        Ok(())
    }
    fn Drop(&self, o: windows::core::Ref<'_, IDataObject>, _k: MODIFIERKEYS_FLAGS, _pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        if drop_choice::state(self.fence).is_some() {
            // Releasing on the fence itself (not on a menu row) is a no-op.
            drop_choice::close(self.fence);
            self.sheet_items.borrow_mut().clear();
            return Ok(());
        }
        let allowed = unsafe { (*e).0 };
        unsafe { *e = DROPEFFECT_NONE };
        let names = self.desktop_names(o.ok()?);
        // Only accept a drop the source offered as COPY. The sheet is an organizational reference: no file is moved,
        // copied or deleted, and an allowed MOVE-only drag is refused rather than accepted under a false effect.
        if names.is_empty() || allowed & DROPEFFECT_COPY.0 == 0 { self.sheet_items.borrow_mut().clear(); return Ok(()); }
        let mut took = false;
        let hwnd = FENCES.lock().ok().and_then(|f| f.get(self.fence).map(|f| f.hwnd.get()));
        if let Ok(mut f) = FENCES.lock() {
            if let Some(s) = f.get_mut(self.fence).and_then(|f| f.sheets.get_mut(f.active)).filter(|s| s.dir().is_none()) {
                for n in names { if !s.items.contains(&n) { s.items.push(n); took = true; } }
                if took { unsafe { *e = fence_drop_effect(allowed, true) }; }
            }
        }
        self.sheet_items.borrow_mut().clear();
        if took {
            save();
            // the fence shows the new items at once and the desktop hides them (the drop itself repaints nothing)
            if let Some(hwnd) = hwnd.filter(|h| *h != 0) {
                unsafe { InvalidateRect(hwnd as *mut _, ptr::null(), 0); reload_desktop(hwnd as *mut _); }
            }
        }
        Ok(())
    }
}

pub(crate) fn register_drop(hwnd: isize, i: usize) {
    let t: IDropTarget = FenceDrop { fence: i, sheet_items: Default::default() }.into();
    unsafe { let _ = RegisterDragDrop(windows::Win32::Foundation::HWND(hwnd as *mut _), &t); }
}

// ---------- the floating menu is a drop target too ----------

#[implement(IDropTarget)]
pub(crate) struct ChoiceDrop;

/// What a drag over the floating menu row says: the row under the pointer, if its effect is still allowed.
fn choice_over(pt: &POINTL, e: *mut DROPEFFECT) {
    let screen = POINT { x: pt.x, y: pt.y };
    let Some(menu) = drop_choice::current() else { unsafe { *e = DROPEFFECT_NONE }; return; };
    let hot = drop_choice::choice_at_screen(screen).filter(|a| a.allowed(menu.allowed));
    if drop_choice::set_hot(menu.fence, hot) { drop_choice::invalidate_window(); }
    unsafe { *e = hot.map_or(DROPEFFECT_NONE, |a| a.effect()) };
}

/// Refreshes fence folder sheets and the desktop once an asynchronous drop transfer finishes.
pub(crate) fn after_transfer(hwnd: HWND) {
    refresh_folder_sheets();
    prune_missing_item_members();
    save();
    reload_desktop(hwnd);
}

/// Dispatches the chosen folder copy/move asynchronously via the desktop window's message loop so
/// neither the drag source (`SHDoDragDrop`) nor the desktop UI blocks on file I/O.
fn run_choice(o: &IDataObject, menu: &DropChoiceState, action: DropAction) -> DROPEFFECT {
    let Ok(paths) = dropped_paths(o) else { return DROPEFFECT_NONE };
    let copy = action == DropAction::Copy;
    let paths = operable_paths(&paths, &menu.folder, copy);
    if paths.is_empty() { return DROPEFFECT_NONE; }
    let hwnd = FENCES.lock().ok().and_then(|f| f.get(menu.fence).map(|f| f.hwnd.get())).unwrap_or(0);
    if hwnd == 0 { return DROPEFFECT_NONE; }
    let owner = unsafe { GetWindow(hwnd as HWND, GW_OWNER) };
    if owner.is_null() { return DROPEFFECT_NONE; }
    crate::sh::dispatch_drop(owner as isize, Some(o), paths, menu.folder.clone(), !copy, action.effect(), crate::actions::AfterTransfer::Fence(hwnd))
}

impl IDropTarget_Impl for ChoiceDrop_Impl {
    fn DragEnter(&self, _o: windows::core::Ref<'_, IDataObject>, _k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        choice_over(pt, e); Ok(())
    }
    fn DragOver(&self, _k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        choice_over(pt, e); Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        // A layered-window edge or a rapid re-entry can report leave while the pointer is still inside the
        // menu's rectangle; keep the session for the next DragEnter/DragOver. Only a real exit closes it.
        if drop_choice::cursor_over_window() { return Ok(()); }
        drop_choice::close_all(); Ok(())
    }
    fn Drop(&self, o: windows::core::Ref<'_, IDataObject>, _k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { *e = DROPEFFECT_NONE };
        let Some(menu) = drop_choice::current() else { return Ok(()) };
        let screen = POINT { x: pt.x, y: pt.y };
        let chosen = drop_choice::choice_at_screen(screen).filter(|a| a.allowed(menu.allowed));
        drop_choice::close_all();
        if let Some(action) = chosen {
            unsafe { *e = run_choice(o.ok()?, &menu, action); }
        }
        Ok(())
    }
}

pub(super) fn register_choice_drop(hwnd: HWND) {
    let t: IDropTarget = ChoiceDrop.into();
    unsafe { let _ = RegisterDragDrop(windows::Win32::Foundation::HWND(hwnd as *mut _), &t); }
}

/// Modern Windows folder picker (IFileOpenDialog with FOS_PICKFOLDERS). Unlike SHBrowseForFolder it supports the
/// OneDrive / cloud sync-root namespace and returns the real filesystem path via SIGDN_FILESYSPATH. None = cancelled.
pub(crate) fn pick_folder(owner: HWND) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        dialog.Show(Some(windows::Win32::Foundation::HWND(owner as *mut _))).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        Some(crate::openwith::take(raw))
    }
}
