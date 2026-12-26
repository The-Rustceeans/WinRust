//! The three-finger touchpad swipes the bar takes over from Explorer while it replaces its taskbar.
//!
//! Explorer is not raced for them: while the bar runs, Windows' own swipe setting hands those directions to nobody (swipes.rs
//! has the plan, setting.rs writes it and tells Explorer, the way Settings does), and the user's values come back when the bar
//! stops, also after a crash (`--restore`, or the next start). The pad's contacts come through Raw Input (input.rs; the bar only
//! listens: every report still reaches Windows), ptp.rs puts them together into frames and gesture.rs recognizes the swipe.

use super::*;
use swipes::Take;

mod input;
mod setting;

pub(crate) use input::{device_change, input};
pub(crate) use setting::{give_back, setting_changed, start, sync_explorer};

const DIGITIZER: u16 = 0x0D; // HID usage page: digitizers
const TOUCH_PAD: u16 = 0x05;

thread_local! {
    /// What the bar does per swipe direction, from the user's setting (swipes::plan).
    static TAKE: Cell<[Take; 4]> = const { Cell::new([Take::None; 4]) };
}
