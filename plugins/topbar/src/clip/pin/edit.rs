//! A focused pin keeps its original image untouched until Apply. The only
//! scaled operation is the existing final StretchBlt into the pin's client.
use super::*;
use super::window::PinState;
use crate::clip::draw::draw_stroke;
use windows_sys::Win32::System::SystemServices::MK_SHIFT;

const TOOLS: [Tool; 4] = [Tool::Pen, Tool::Rect, Tool::Arrow, Tool::Blur];

pub(super) struct Edit {
    preview: HBITMAP,
    tool: Tool,
    marks: Vec<Stroke>,
    pending: Option<Stroke>,
}

impl Drop for Edit {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.preview); }
    }
}

fn source_point(p: (i32, i32), view: (i32, i32), src: (i32, i32)) -> (i32, i32) {
    // The frame is outside the client. Scale the full client area, clamping
    // signed drag positions before mapping them to the original bitmap.
    let axis = |n: i32, len: i32, pixels: i32| {
        let width = len.max(1);
        ((n.clamp(0, width) as i64 * pixels as i64 / width as i64) as i32).min(pixels - 1)
    };
    (axis(p.0, view.0, src.0), axis(p.1, view.1, src.1))
}

impl PinState {
    pub(super) fn image(&self) -> HBITMAP {
        self.edit.as_ref().map_or(self.bmp, |e| e.preview)
    }

    fn finish(&mut self, apply: bool) {
        let Some(mut edit) = self.edit.take() else { return };
        if apply && !edit.marks.is_empty() {
            std::mem::swap(&mut self.bmp, &mut edit.preview);
        }
    }

    unsafe fn redraw(&self) {
        let Some(edit) = &self.edit else { return };
        let src = CreateCompatibleDC(null_mut());
        let dst = CreateCompatibleDC(null_mut());
        let orig = SelectObject(src, self.bmp);
        let prev = SelectObject(dst, edit.preview);
        BitBlt(dst, 0, 0, self.src_w, self.src_h, src, 0, 0, SRCCOPY);
        for mark in edit.marks.iter().chain(&edit.pending) {
            draw_stroke(dst, src, mark, 0, 0, 1.0, Default::default());
        }
        SelectObject(dst, prev);
        SelectObject(src, orig);
        DeleteDC(dst);
        DeleteDC(src);
    }
}

pub(super) unsafe fn begin(h: HWND) {
    let s = &mut *(GetWindowLongPtrW(h, GWLP_USERDATA) as *mut PinState);
    let preview = CopyImage(s.bmp, IMAGE_BITMAP, 0, 0, LR_CREATEDIBSECTION);
    if preview.is_null() { return; }
    s.edit = Some(Edit { preview, tool: Tool::Pen, marks: Vec::new(), pending: None });
    SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
    InvalidateRect(h, null(), 0);
}

unsafe fn menu(h: HWND, tool: Tool, undo: bool) -> usize {
    let m = CreatePopupMenu();
    for (i, t) in TOOLS.iter().enumerate() {
        let name = sel_item_meta(SelAction::Tool(*t)).1;
        let label = wide(&format!("{name}\t{}", i + 1));
        AppendMenuW(m, if *t == tool { MF_CHECKED } else { MF_STRING }, i + 1, label.as_ptr());
    }
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, if undo { MF_STRING } else { MF_GRAYED }, 5, wide(t!("Отменить\tCtrl+Z", "Undo\tCtrl+Z", zh: "撤销\tCtrl+Z", tw: "復原\tCtrl+Z", ja: "元に戻す\tCtrl+Z", pt: "Desfazer\tCtrl+Z", cs: "Zpět\tCtrl+Z", es: "Deshacer\tCtrl+Z", de: "Rückgängig\tStrg+Z", fr: "Annuler\tCtrl+Z", tr: "Geri al\tCtrl+Z", ko: "실행 취소\tCtrl+Z", uk: "Скасувати\tCtrl+Z", ar: "تراجع\tCtrl+Z", it: "Annulla\tCtrl+Z")).as_ptr());
    AppendMenuW(m, MF_STRING, 6, wide(t!("Применить пометки\tEnter", "Apply annotations\tEnter", zh: "应用标注\tEnter", tw: "套用標註\tEnter", ja: "注釈を適用\tEnter", pt: "Aplicar anotações\tEnter", cs: "Použít poznámky\tEnter", es: "Aplicar anotaciones\tEnter", de: "Markierungen übernehmen\tEnter", fr: "Appliquer les annotations\tEnter", tr: "Açıklamaları uygula\tEnter", ko: "주석 적용\tEnter", uk: "Застосувати позначки\tEnter", ar: "تطبيق التعليقات التوضيحية\tEnter", it: "Applica annotazioni\tEnter")).as_ptr());
    AppendMenuW(m, MF_STRING, 7, wide(t!("Отменить правки\tEsc", "Discard edits\tEsc", zh: "放弃标注\tEsc", tw: "捨棄標註\tEsc", ja: "変更を破棄\tEsc", pt: "Descartar alterações\tEsc", cs: "Zahodit změny\tEsc", es: "Descartar cambios\tEsc", de: "Änderungen verwerfen\tEsc", fr: "Ignorer les modifications\tEsc", tr: "Değişiklikleri at\tEsc", ko: "편집 취소\tEsc", uk: "Відкинути зміни\tEsc", ar: "تجاهل التعديلات\tEsc", it: "Scarta le modifiche\tEsc")).as_ptr());
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    crate::i18n::style::menus();
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
    DestroyMenu(m);
    id as usize
}

// Keep all normal hit testing, movement, zoom and close bindings outside
// edit mode. Neither a popup nor SetCapture may hold a borrow of the pin.
pub(super) unsafe fn input(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut PinState;
    if ptr.is_null() { return None; }
    let first_space = msg == WM_KEYDOWN && wp == VK_SPACE as usize && lp & (1 << 30) == 0;
    let Some(edit) = (*ptr).edit.as_mut() else {
        if first_space {
            begin(h);
            return Some(0);
        }
        return None;
    };
    match msg {
        WM_NCHITTEST => return Some(HTCLIENT as LRESULT),
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
            return Some(1);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MOUSEMOVE | WM_LBUTTONUP => {
            let down = msg == WM_LBUTTONDOWN || msg == WM_LBUTTONDBLCLK;
            if !down && edit.pending.is_none() { return Some(0); }
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let p = source_point((lp as i16 as i32, (lp >> 16) as i16 as i32),
                (r.right, r.bottom), ((*ptr).src_w, (*ptr).src_h));
            if down {
                edit.pending = Some(Stroke::begin(edit.tool, p));
            } else if let Some(stroke) = &mut edit.pending {
                if wp as u32 & MK_SHIFT != 0 { stroke.extend_even(p) } else { stroke.extend(p) }
            }
            if msg == WM_LBUTTONUP {
                if let Some(mark) = edit.pending.take() { edit.marks.push(mark); }
            }
            (*ptr).redraw();
            if down { SetCapture(h); }
            if msg == WM_LBUTTONUP { ReleaseCapture(); }
        }
        WM_CAPTURECHANGED if edit.pending.take().is_some() => (*ptr).redraw(),
        WM_RBUTTONUP | WM_KEYDOWN => {
            let id = if msg == WM_RBUTTONUP {
                menu(h, edit.tool, !edit.marks.is_empty())
            } else {
                match wp as u16 {
                    VK_ESCAPE => 7,
                    VK_RETURN => 6,
                    VK_Z if GetKeyState(VK_CONTROL as i32) < 0 => 5,
                    VK_1..=VK_4 => wp - VK_1 as usize + 1,
                    _ if first_space => 6,
                    _ => return Some(0),
                }
            };
            let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut PinState;
            if ptr.is_null() { return Some(0); }
            let Some(edit) = (*ptr).edit.as_mut() else { return Some(0) };
            if edit.pending.is_some() && id != 7 { return Some(0); }
            match id {
                1..=4 => edit.tool = TOOLS[id - 1],
                5 => { edit.marks.pop(); (*ptr).redraw(); }
                6 | 7 => {
                    (*ptr).finish(id == 6);
                    if GetCapture() == h { ReleaseCapture(); }
                    SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                }
                _ => {}
            }
        }
        WM_MOUSEWHEEL => return Some(0),
        PASS | SHOW if (msg == PASS && wp != 0) || (msg == SHOW && wp == 0) => {
            (*ptr).finish(false);
            if GetCapture() == h { ReleaseCapture(); }
            return None;
        }
        _ => return None,
    }
    InvalidateRect(h, null(), 0);
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoomed_and_scrolling_pins_map_the_whole_client_to_the_source() {
        let src = (800, 600);
        assert_eq!(source_point((100, 75), (400, 300), src), (200, 150));
        assert_eq!(source_point((800, 600), (1600, 1200), src), (400, 300));
        assert_eq!(source_point((-8, 700), (800, 600), src), (0, 599));
        assert_eq!(source_point((2, 1), (160, 600), (800, 3000)), (10, 5));
    }

    #[test]
    fn discard_keeps_the_original_and_apply_commits_the_preview() {
        unsafe {
            let mut pin = PinState { bmp: CreateBitmap(8, 6, 1, 1, null()), src_w: 8, src_h: 6, full: None, edit: None };
            for apply in [false, true] {
                let original = pin.bmp;
                let preview = CreateBitmap(8, 6, 1, 1, null());
                assert!(!original.is_null() && !preview.is_null());
                pin.edit = Some(Edit { preview, tool: Tool::Pen, pending: None,
                    marks: vec![Stroke::Pen(vec![(1, 2), (4, 4)])] });
                assert_eq!(pin.image(), preview);
                pin.finish(apply);
                assert_eq!(pin.image(), if apply { preview } else { original });
                assert!(pin.edit.is_none());
            }
            DeleteObject(pin.bmp);
        }
    }
}
