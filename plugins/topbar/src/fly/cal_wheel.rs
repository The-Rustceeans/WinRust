//! The wheel over the month of the calendar.

use super::*;
use super::actions_panel::run_panel_act;

pub(super) mod glide;

/// The wheel over the month turns its pages: up is the month before, as in the calendar of Windows.
pub(super) unsafe fn month_wheel(hw: HWND, mut pt: POINT, wp: WPARAM) -> bool {
    if ScreenToClient(hw, &mut pt) == 0 || !(CAL_MINI.get() || (0..sc(CAL_H)).contains(&pt.y)) {
        return false;
    }
    // a touchpad sends many small parts of a notch
    let steps = crate::bar_input::wheel_notches(i32::MIN + 2, wp);
    if steps != 0 && !quick_time::open() {
        for _ in 0..steps.abs() {
            run_panel_act(if steps > 0 { Act::CalPrev } else { Act::CalNext }, RECT::default(), 0);
        }
        refresh_calendar();
        hover_calendar(hw);
        InvalidateRect(hw, null(), 0);
    }
    true
}

#[test]
fn the_wheel_over_the_month_turns_its_pages() {
    unsafe {
        let hw = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 2000, 2000, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        assert!(!hw.is_null());
        let wheel = |y: i32, delta: i16| month_wheel(hw, POINT { x: 5, y }, (delta as u16 as usize) << 16);
        CAL.set((2026, 1));
        assert!(wheel(5, 120)); // up
        assert_eq!(CAL.get(), (2025, 12));
        assert!(wheel(5, -240));
        assert_eq!(CAL.get(), (2026, 2));
        assert!(wheel(5, -40) && CAL.get() == (2026, 2)); // a third of a notch
        assert!(!wheel(sc(CAL_H) + 5, -120)); // the reminders and notifications have their own lists
        assert_eq!(CAL.get(), (2026, 2));
        DestroyWindow(hw);
    }
}
