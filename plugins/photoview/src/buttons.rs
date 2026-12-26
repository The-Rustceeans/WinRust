//! The on-screen buttons (#1743): previous, rotate, print, next. They come up over the bottom of the picture when the mouse
//! moves and go again once it rests elsewhere, in full screen with the pointer. Each does what its key does.
use crate::{APP, full, wide, wndproc::{KeyAction, run}};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{shortcuts::{self, Action}, style::{icon_face, mix, pal, style}, t};

const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_HIDE: usize = 2;
const HIDE_MS: u32 = 2000;
const OPACITY: u8 = 235;

/// From left to right. The glyphs are in Segoe Fluent Icons and Segoe MDL2 Assets.
const BUTTONS: [(KeyAction, Action, &str); 4] = [
    (KeyAction::Prev, Action::PhotoPrev, "\u{E76B}"),
    (KeyAction::Rotate(true), Action::PhotoRotateCw, "\u{E7AD}"),
    (KeyAction::Print, Action::PhotoPrint, "\u{E749}"),
    (KeyAction::Next, Action::PhotoNext, "\u{E76C}"),
];
const COUNT: usize = BUTTONS.len();

#[derive(Clone, Copy, Default)]
struct Bar {
    shown: bool,
    hot: Option<usize>,
    pressed: Option<usize>,
    at: (i32, i32), // where the mouse was last: Windows also sends WM_MOUSEMOVE for a mouse that did not move
}
thread_local! { static BAR: Cell<Bar> = const { Cell::new(Bar { shown: false, hot: None, pressed: None, at: (-1, -1) }) } }

/// The buttons side by side at the bottom centre; None when the window is too small for them.
fn layout(cw: i32, ch: i32, dpi: i32) -> Option<[RECT; COUNT]> {
    let (side, margin) = (44 * dpi / 96, 16 * dpi / 96);
    let (left, top) = ((cw - side * COUNT as i32) / 2, ch - margin - side);
    // the hint needs its room above them
    (left >= margin && top >= side + margin).then(|| std::array::from_fn(|i| RECT { left: left + side * i as i32, top, right: left + side * (i as i32 + 1), bottom: top + side }))
}

fn hit(rects: &[RECT; COUNT], (x, y): (i32, i32)) -> Option<usize> {
    rects.iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// Which buttons do something for picture `idx` of `count`; the others are greyed out.
fn enabled(idx: usize, count: usize, picture: bool) -> [bool; COUNT] {
    [idx > 0, picture, picture, idx + 1 < count]
}

/// The button at a client point; none in an empty window, which shows no buttons.
fn at(hwnd: HWND, p: (i32, i32)) -> Option<usize> {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut rc) };
    let dpi = APP.with_borrow(|a| (!a.files.is_empty()).then_some(a.dpi))?;
    hit(&layout(rc.right, rc.bottom, dpi)?, p)
}

fn set(hwnd: HWND, b: Bar) {
    let old = BAR.replace(b);
    if (old.shown, old.hot, old.pressed) != (b.shown, b.hot, b.pressed) {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

/// Sees every message before the viewer does; Some = it was for the buttons.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let p = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    let b = BAR.get();
    match msg {
        WM_MOUSEMOVE if p != b.at => {
            if APP.with_borrow(|a| a.drag.is_some()) {
                return None; // the picture is being moved
            }
            set(hwnd, Bar { shown: true, hot: at(hwnd, p), at: p, ..b });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            unsafe {
                TrackMouseEvent(&mut t);
                SetTimer(hwnd, TIMER_HIDE, HIDE_MS, None);
            }
            None
        }
        WM_MOUSELEAVE => {
            set(hwnd, Bar { hot: None, at: (-1, -1), ..b });
            Some(0)
        }
        WM_TIMER if wp == TIMER_HIDE => {
            // asked again, not taken from `hot`: a resized window has moved its buttons
            let hot = at(hwnd, b.at);
            let shown = hot.is_some() || b.pressed.is_some();
            set(hwnd, Bar { shown, hot, ..b });
            if !shown {
                unsafe { KillTimer(hwnd, TIMER_HIDE) };
                hide_pointer(hwnd);
            }
            Some(0)
        }
        WM_SIZE if full::on() => {
            unsafe { SetTimer(hwnd, TIMER_HIDE, HIDE_MS, None) }; // for a pointer that does not move after F11
            None
        }
        // the second of two quick clicks comes as a double click
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if b.shown => {
            let i = at(hwnd, p)?;
            unsafe { SetCapture(hwnd) };
            set(hwnd, Bar { hot: Some(i), pressed: Some(i), ..b });
            Some(0)
        }
        WM_LBUTTONUP => {
            let i = b.pressed?;
            set(hwnd, Bar { pressed: None, ..b });
            unsafe { ReleaseCapture() };
            if at(hwnd, p) == Some(i) {
                run(hwnd, BUTTONS[i].0);
            }
            Some(0)
        }
        WM_CAPTURECHANGED => {
            set(hwnd, Bar { pressed: None, ..b });
            None
        }
        _ => None,
    }
}

/// In full screen the pointer goes away with the buttons; its next move brings both back (`WM_SETCURSOR`).
fn hide_pointer(hwnd: HWND) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        if full::on() && WindowFromPoint(p) == hwnd {
            SetCursor(null_mut());
        }
    }
}

/// What the button does and its key.
fn hint(i: usize) -> String {
    let (does, action, _) = BUTTONS[i];
    let text = match does {
        KeyAction::Prev => t!("Предыдущее фото", "Previous picture", ar: "الصورة السابقة", ja: "前の画像", pt: "Foto anterior", zh: "上一张", cs: "Předchozí obrázek", es: "Imagen anterior", de: "Vorheriges Bild", fr: "Image précédente", tr: "Önceki resim", tw: "上一張相片", ko: "이전 사진", uk: "Попереднє фото"),
        KeyAction::Next => t!("Следующее фото", "Next picture", ar: "الصورة التالية", ja: "次の画像", pt: "Próxima foto", zh: "下一张", cs: "Další obrázek", es: "Imagen siguiente", de: "Nächstes Bild", fr: "Image suivante", tr: "Sonraki resim", tw: "下一張相片", ko: "다음 사진", uk: "Наступне фото"),
        KeyAction::Print => t!("Печать", "Print", ar: "طباعة", ja: "印刷", pt: "Imprimir", zh: "打印", cs: "Tisk", es: "Imprimir", de: "Drucken", fr: "Imprimer", tr: "Yazdır", tw: "列印", ko: "인쇄", uk: "Друк"),
        _ => t!("Повернуть по часовой", "Rotate clockwise", ar: "التدوير باتجاه عقارب الساعة", ja: "右に回転", pt: "Girar no sentido horário", zh: "顺时针旋转", cs: "Otočit po směru hodinových ručiček", es: "Girar a la derecha", de: "Im Uhrzeigersinn drehen", fr: "Faire pivoter à droite", tr: "Sağa döndür", tw: "順時針旋轉", ko: "시계 방향으로 회전", uk: "Повернути за годинниковою"),
    };
    let key = shortcuts::get(action);
    if key.is_none() { text.into() } else { format!("{text}  ({})", key.format()) }
}

fn round(dc: HDC, r: RECT, radius: i32, back: u32, border: u32) {
    let radius = if style().square() { 0 } else { radius };
    unsafe {
        let (pen, brush) = (CreatePen(PS_SOLID, 1, border), CreateSolidBrush(back));
        let (op, ob) = (SelectObject(dc, pen as _), SelectObject(dc, brush as _));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, op);
        SelectObject(dc, ob);
        DeleteObject(pen as _);
        DeleteObject(brush as _);
    }
}

fn text(dc: HDC, s: &str, mut r: RECT, colour: u32, font: HFONT) {
    unsafe {
        let old = SelectObject(dc, font as _);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, colour);
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// A surface in the style's colours that lets the picture through a little; `f` draws on it in client coordinates.
fn panel(dc: HDC, r: RECT, radius: i32, f: impl FnOnce(HDC)) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp as _);
        BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY); // stays in the round corners
        SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
        round(mem, r, radius, pal().bg, pal().line);
        f(mem);
        SetViewportOrgEx(mem, 0, 0, null_mut());
        AlphaBlend(dc, r.left, r.top, w, h, mem, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: OPACITY, AlphaFormat: 0 });
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }
}

/// Draws the buttons over the painted picture, and the hint of the one under the mouse.
pub(crate) fn draw(dc: HDC, cw: i32, ch: i32) {
    let b = BAR.get();
    let Some((on, dpi, font)) = APP.with_borrow(|a| (b.shown && !a.files.is_empty()).then(|| (enabled(a.idx, a.files.len(), a.img.is_some()), a.dpi, a.font as HFONT))) else { return };
    let Some(rects) = layout(cw, ch, dpi) else { return };
    let (p, px) = (pal(), |v: i32| v * dpi / 96);
    let bar = RECT { right: rects[COUNT - 1].right, ..rects[0] };
    let icons = unsafe { CreateFontW(-px(18), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(icon_face()).as_ptr()) };
    panel(dc, bar, px(16), |dc| {
        for (i, r) in rects.into_iter().enumerate() {
            if on[i] && b.hot == Some(i) {
                let back = if b.pressed == Some(i) { p.active } else { p.hover };
                round(dc, RECT { left: r.left + px(4), top: r.top + px(4), right: r.right - px(4), bottom: r.bottom - px(4) }, px(10), back, back);
            }
            text(dc, BUTTONS[i].2, r, if on[i] { p.text } else { mix(p.bg, p.text, 0.3) }, icons);
        }
    });
    unsafe { DeleteObject(icons as _) };
    if let Some(i) = b.hot.filter(|&i| on[i]) {
        let s = hint(i);
        let mut m = RECT::default();
        unsafe {
            let old = SelectObject(dc, font as _);
            DrawTextW(dc, wide(&s).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        }
        let (w, bottom) = (m.right + px(20), bar.top - px(8));
        let left = ((rects[i].left + rects[i].right - w) / 2).min(cw - w).max(0);
        let r = RECT { left, top: bottom - m.bottom - px(8), right: left + w, bottom };
        panel(dc, r, px(10), |dc| text(dc, &s, r, p.text, font));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_sit_centred_at_the_bottom_and_grow_with_the_dpi() {
        for (dpi, side, margin) in [(96, 44, 16), (144, 66, 24), (192, 88, 32)] {
            let r = layout(1280, 800, dpi).expect("room for the buttons");
            assert_eq!((r[0].left, r[COUNT - 1].right), ((1280 - side * COUNT as i32) / 2, (1280 + side * COUNT as i32) / 2));
            assert!(r.iter().all(|r| (r.right - r.left, r.bottom - r.top, r.bottom) == (side, side, 800 - margin)));
        }
    }

    #[test]
    fn a_window_too_small_for_them_has_no_buttons() {
        assert!(layout(180, 800, 96).is_none());
        assert!(layout(1280, 80, 96).is_none());
        assert!(layout(0, 0, 96).is_none()); // minimised
    }

    #[test]
    fn a_click_finds_its_button_and_nothing_beside_them() {
        let r = layout(1280, 800, 96).unwrap();
        for (i, b) in r.iter().enumerate() {
            assert_eq!(hit(&r, (b.left, b.top)), Some(i));
            assert_eq!(hit(&r, (b.right - 1, b.bottom - 1)), Some(i));
        }
        assert_eq!(hit(&r, (r[0].left - 1, r[0].top)), None);
        assert_eq!(hit(&r, (r[COUNT - 1].right, r[COUNT - 1].top)), None);
        assert_eq!(hit(&r, (r[1].left, r[1].top - 1)), None);
        assert_eq!(hit(&r, (r[1].left, r[1].bottom)), None);
    }

    #[test]
    fn a_button_with_nothing_to_do_is_greyed_out() {
        assert_eq!(enabled(0, 1, true), [false, true, true, false]); // the only picture of its folder
        assert_eq!(enabled(0, 3, true), [false, true, true, true]);
        assert_eq!(enabled(1, 3, true), [true, true, true, true]);
        assert_eq!(enabled(2, 3, true), [true, true, true, false]);
        assert_eq!(enabled(1, 3, false), [true, false, false, true]); // a file that cannot be shown
    }
}
