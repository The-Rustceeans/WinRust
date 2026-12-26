//! The line between the keys and the values: it is dragged with the mouse. A wider window keeps the shares of both.
use crate::gui::*;
use std::{cell::Cell, ptr::null_mut};

thread_local! {
    static SHARE: Cell<f32> = const { Cell::new(1.0 / 3.0) }; // of the window's width, for the keys
    static DRAG: Cell<Option<i32>> = const { Cell::new(None) }; // where the line was taken, from its left side
}

pub(super) fn gap() -> i32 {
    px(5)
}

/// Neither side goes away: a window too narrow for both keeps the keys.
fn fit(share: f32, cx: i32, least: i32) -> i32 {
    ((cx as f32 * share) as i32).min(cx - least).max(least)
}

/// Where the line is in a window of `cx`.
pub(super) fn left(cx: i32) -> i32 {
    fit(SHARE.get(), cx, px(120))
}

/// The mouse on the window itself: between the two controls that is the line. false: not ours.
pub(super) fn mouse(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    let (x, cx) = (crate::draw::point(lp).0, client(h).0);
    unsafe {
        match msg {
            WM_SETCURSOR if wp as HWND == h && (lp & 0xffff) as u32 == HTCLIENT => _ = SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE)),
            WM_LBUTTONDOWN => {
                DRAG.set(Some(x - left(cx)));
                SetCapture(h);
            }
            WM_MOUSEMOVE => {
                let Some(from) = DRAG.get().filter(|_| cx > 0) else { return false };
                SHARE.set(fit((x - from) as f32 / cx as f32, cx, px(120)) as f32 / cx as f32);
                send(h, WM_SIZE, 0, 0);
            }
            WM_LBUTTONUP if DRAG.get().is_some() => _ = ReleaseCapture(),
            WM_CAPTURECHANGED => DRAG.set(None), // also Alt+Tab in the middle of it
            _ => return false,
        }
    }
    true
}

#[test]
fn both_sides_stay_in_the_window() {
    assert_eq!([0.5, 0.0, -1.0, 1.0, 2.0].map(|s| fit(s, 1000, 120)), [500, 120, 120, 880, 880]);
    assert_eq!(fit(0.5, 150, 120), 120);
}
