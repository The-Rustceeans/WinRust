//! The slide show (F5): the folder's pictures in full screen, one after another and from the last to the first.
use crate::{APP, full, go, wndproc::{KeyAction, photo_key_action, run}};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::*,
    System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::shortcuts::{current_mods, snapshot};

const TIMER_SLIDE: usize = 4;
const SLIDE_MS: u32 = 5000;

thread_local! { static ON: Cell<bool> = const { Cell::new(false) } }

/// Two pictures are needed.
pub(crate) fn possible() -> bool {
    APP.with_borrow(|a| a.files.len() > 1)
}

pub(crate) fn toggle(hwnd: HWND) {
    if ON.get() {
        run(hwnd, KeyAction::FullScreen); // leaving it ends the show
    } else if possible() {
        ON.set(true);
        if !full::on() {
            run(hwnd, KeyAction::FullScreen);
        }
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED) }; // the screen stays on
        wait(hwnd);
    }
}

fn stop(hwnd: HWND) {
    ON.set(false);
    unsafe {
        KillTimer(hwnd, TIMER_SLIDE);
        SetThreadExecutionState(ES_CONTINUOUS);
    }
}

/// The picture on screen gets its whole time from now on.
fn wait(hwnd: HWND) {
    unsafe { SetTimer(hwnd, TIMER_SLIDE, SLIDE_MS, None) };
}

const fn after(idx: usize, count: usize) -> usize {
    if idx + 1 < count { idx + 1 } else { 0 }
}

/// Sees every message before the viewer does; Some = it was for the slide show.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM) -> Option<LRESULT> {
    match msg {
        WM_KEYDOWN if wp == VK_F5 as usize && current_mods() == 0 && photo_key_action(&snapshot(), VK_F5 as u32, 0).is_none() => {
            toggle(hwnd);
            return Some(0);
        }
        _ if !ON.get() => {}
        WM_TIMER if wp == TIMER_SLIDE => {
            // not while the picture is still being decoded or moved, nor under a question about it
            if unsafe { IsWindowEnabled(hwnd) } != 0 && APP.with_borrow(|a| a.note != "..." && a.drag.is_none()) {
                go(hwnd, after);
            }
            return Some(0);
        }
        // Esc, F5 or F11
        WM_SIZE if !full::on() => stop(hwnd),
        // the menu is about the picture it was opened on
        WM_ENTERMENULOOP => unsafe { KillTimer(hwnd, TIMER_SLIDE); },
        // another picture was chosen, or this one is looked at closely
        WM_EXITMENULOOP | WM_KEYDOWN | WM_MOUSEWHEEL | WM_LBUTTONDOWN => wait(hwnd),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_picture_follows_the_last() {
        assert_eq!([0, 1, 2].map(|i| super::after(i, 3)), [1, 2, 0]);
        assert_eq!(super::after(0, 0), 0, "the last picture was deleted");
    }
}
