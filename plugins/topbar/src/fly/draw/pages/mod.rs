//! topbar flyouts: what each kind of flyout draws
//! (one submodule per flyout page; shares the parent's items through `super::*`).

use super::*;

mod bt;
mod cal;
mod menu;
mod quick;
mod start;
mod start_gpu;
mod start_group;
mod start_rail;
mod start_tiles;
mod volume;
mod wifi;

pub(in crate::fly::draw) use bt::paint_bt;
pub(in crate::fly::draw) use cal::paint_cal;
pub(in crate::fly::draw) use menu::{menu_two_lines, paint_menu};
pub(in crate::fly::draw) use quick::paint_quick;
pub(in crate::fly::draw) use start::paint_start;
pub(in crate::fly::draw) use start_group::paint_open_group;
pub(in crate::fly::draw) use start_tiles::cached_icon;
pub(in crate::fly::draw) use volume::paint_volume;
pub(in crate::fly) use volume::{volume_key_delta, volume_rects, volume_size};
pub(in crate::fly::draw) use wifi::paint_wifi;
