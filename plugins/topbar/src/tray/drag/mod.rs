//! Pure tray icon drag-and-drop state machine and submodule wiring.

mod draw;
mod geo;
mod ui;

pub(crate) use draw::{paint_bar_overlay, paint_overflow_overlay};
pub(crate) use geo::insert_in_order;
pub(crate) use ui::{
    drag_begin_bar, drag_begin_overflow, drag_cancel, drag_cancel_from_capture, drag_esc_hook,
    drag_is_active, drag_is_dragging, drag_is_dragging_bar_slot, drag_is_dragging_overflow_slot,
    drag_move, drag_release, drag_shutdown,
};

use geo::{BarDropGeo, OverflowDropGeo, resolve_drop_target};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DragSource {
    Bar { slot: usize },
    Overflow { slot: usize },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DragItem {
    pub(crate) source: DragSource,
    pub(crate) key: String,
    pub(crate) overflow_key: String,
    pub(crate) owner: (isize, u32, [u8; 16]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DropTarget {
    None,
    /// Insertion gap `0..=bar_count` among visible bar tray icons.
    BarSlot { index: usize },
    /// Chevron (`^`) drop zone to move a visible bar icon into overflow.
    Chevron,
    /// Target cell in the hidden overflow popup (`edge_after` chooses right vs left insertion edge).
    OverflowSlot { index: usize, edge_after: bool },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum DragPhase {
    Idle,
    Pressed { item: DragItem, origin: (i32, i32) },
    Dragging {
        item: DragItem,
        origin: (i32, i32),
        cursor: (i32, i32),
        target: DropTarget,
        auto_opened_flyout: bool,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct MoveEffect {
    pub(crate) changed: bool,
    pub(crate) entered_dragging: bool,
    pub(crate) open_flyout: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum DragOutcome {
    None,
    Click { item: DragItem },
    ReorderBar { key: String, insert_index: usize, close_auto_flyout: bool },
    PromoteToBar { key: String, insert_index: usize },
    DemoteToOverflow { key: String, overflow_key: String, insert_index: Option<usize> },
    ReorderOverflow { overflow_key: String, target_slot: usize },
    Cancel { close_auto_flyout: bool },
}

pub(crate) struct DragMachine {
    pub(crate) phase: DragPhase,
}

impl DragMachine {
    pub(crate) const fn new() -> Self {
        Self { phase: DragPhase::Idle }
    }

    pub(crate) fn begin(&mut self, item: DragItem, origin: (i32, i32)) {
        self.phase = DragPhase::Pressed { item, origin };
    }

    #[cfg(test)]
    pub(crate) fn is_active(&self) -> bool {
        !matches!(self.phase, DragPhase::Idle)
    }

    pub(crate) fn is_dragging(&self) -> bool {
        matches!(self.phase, DragPhase::Dragging { .. })
    }

    pub(crate) fn dragging_item(&self) -> Option<&DragItem> {
        match &self.phase {
            DragPhase::Dragging { item, .. } => Some(item),
            _ => None,
        }
    }

    pub(crate) fn target(&self) -> DropTarget {
        match self.phase {
            DragPhase::Dragging { target, .. } => target,
            _ => DropTarget::None,
        }
    }

    #[cfg(test)]
    pub(crate) fn cursor(&self) -> Option<(i32, i32)> {
        match self.phase {
            DragPhase::Dragging { cursor, .. } => Some(cursor),
            _ => None,
        }
    }

    pub(crate) fn mark_flyout_auto_opened(&mut self) {
        if let DragPhase::Dragging { auto_opened_flyout, .. } = &mut self.phase {
            *auto_opened_flyout = true;
        }
    }

    pub(crate) fn move_to(
        &mut self,
        cursor: (i32, i32),
        thresh: (i32, i32),
        resolve: impl FnOnce(DragSource, (i32, i32)) -> DropTarget,
    ) -> MoveEffect {
        match std::mem::replace(&mut self.phase, DragPhase::Idle) {
            DragPhase::Idle => MoveEffect::default(),
            DragPhase::Pressed { item, origin } => {
                if !past_threshold(origin, cursor, thresh.0, thresh.1) {
                    self.phase = DragPhase::Pressed { item, origin };
                    return MoveEffect::default();
                }
                let target = resolve(item.source, cursor);
                let open_flyout = matches!(item.source, DragSource::Bar { .. }) && target == DropTarget::Chevron;
                self.phase = DragPhase::Dragging { item, origin, cursor, target, auto_opened_flyout: false };
                MoveEffect { changed: true, entered_dragging: true, open_flyout }
            }
            DragPhase::Dragging { item, origin, cursor: old_c, target: old_t, auto_opened_flyout } => {
                let target = resolve(item.source, cursor);
                let open_flyout = matches!(item.source, DragSource::Bar { .. })
                    && target == DropTarget::Chevron
                    && !auto_opened_flyout;
                self.phase = DragPhase::Dragging { item, origin, cursor, target, auto_opened_flyout };
                MoveEffect { changed: old_c != cursor || old_t != target, entered_dragging: false, open_flyout }
            }
        }
    }

    pub(crate) fn release(
        &mut self,
        cursor: (i32, i32),
        thresh: (i32, i32),
        resolve: impl FnOnce(DragSource, (i32, i32)) -> DropTarget,
    ) -> DragOutcome {
        let phase = std::mem::replace(&mut self.phase, DragPhase::Idle);
        match phase {
            DragPhase::Idle => DragOutcome::None,
            DragPhase::Pressed { item, origin } => {
                if !past_threshold(origin, cursor, thresh.0, thresh.1) {
                    return DragOutcome::Click { item };
                }
                let target = resolve(item.source, cursor);
                finish_drop(item, target, false)
            }
            DragPhase::Dragging { item, auto_opened_flyout, .. } => {
                let target = resolve(item.source, cursor);
                finish_drop(item, target, auto_opened_flyout)
            }
        }
    }

    pub(crate) fn cancel(&mut self) -> bool {
        match std::mem::replace(&mut self.phase, DragPhase::Idle) {
            DragPhase::Dragging { auto_opened_flyout, .. } => auto_opened_flyout,
            _ => false,
        }
    }
}

fn finish_drop(item: DragItem, target: DropTarget, auto_opened_flyout: bool) -> DragOutcome {
    match (item.source, target) {
        (DragSource::Bar { slot }, DropTarget::BarSlot { index }) => {
            if index == slot || index == slot + 1 {
                DragOutcome::Cancel { close_auto_flyout: auto_opened_flyout }
            } else {
                DragOutcome::ReorderBar { key: item.key, insert_index: index, close_auto_flyout: auto_opened_flyout }
            }
        }
        (DragSource::Bar { .. }, DropTarget::Chevron) => {
            DragOutcome::DemoteToOverflow { key: item.key, overflow_key: item.overflow_key, insert_index: None }
        }
        (DragSource::Bar { .. }, DropTarget::OverflowSlot { index, edge_after }) => {
            let insert = if edge_after { index + 1 } else { index };
            DragOutcome::DemoteToOverflow { key: item.key, overflow_key: item.overflow_key, insert_index: Some(insert) }
        }
        (DragSource::Overflow { .. }, DropTarget::BarSlot { index }) => {
            DragOutcome::PromoteToBar { key: item.key, insert_index: index }
        }
        (DragSource::Overflow { slot }, DropTarget::OverflowSlot { index, .. }) => {
            if index == slot {
                DragOutcome::Cancel { close_auto_flyout: false }
            } else {
                DragOutcome::ReorderOverflow { overflow_key: item.overflow_key, target_slot: index }
            }
        }
        _ => DragOutcome::Cancel { close_auto_flyout: auto_opened_flyout },
    }
}

pub(crate) fn past_threshold(origin: (i32, i32), cur: (i32, i32), thresh_x: i32, thresh_y: i32) -> bool {
    (cur.0 - origin.0).abs() >= thresh_x.max(1) || (cur.1 - origin.1).abs() >= thresh_y.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar_item(slot: usize, key: &str, ov: &str) -> DragItem {
        DragItem { source: DragSource::Bar { slot }, key: key.into(), overflow_key: ov.into(), owner: (1, slot as u32, [0; 16]) }
    }

    fn ov_item(slot: usize, key: &str, ov: &str) -> DragItem {
        DragItem { source: DragSource::Overflow { slot }, key: key.into(), overflow_key: ov.into(), owner: (2, slot as u32, [0; 16]) }
    }

    fn horiz_bar(has_chevron: bool, bar_count: usize, tray_all: bool) -> BarDropGeo {
        BarDropGeo {
            bar_rect: [0, 1032, 1920, 1080],
            vertical: false,
            tray_start: 1600,
            zone_end: 1900,
            slot_size: 24,
            has_chevron,
            tray_all,
            bar_count,
            margin: 8,
        }
    }

    fn overflow_box(count: usize) -> OverflowDropGeo {
        OverflowDropGeo { fly_rect: [1540, 930, 1670, 1020], pad: 8, cell: 38, cols: count.clamp(1, 6), count }
    }

    #[test]
    fn threshold_preserves_normal_clicks_and_activates_drag_past_distance() {
        assert!(!past_threshold((100, 100), (100, 100), 5, 5));
        assert!(!past_threshold((100, 100), (104, 104), 5, 5));
        assert!(past_threshold((100, 100), (105, 100), 5, 5));
        assert!(past_threshold((100, 100), (100, 95), 5, 5));
        assert!(!past_threshold((100, 100), (109, 109), 10, 10));
        assert!(past_threshold((100, 100), (110, 100), 10, 10));

        let mut m = DragMachine::new();
        let item = bar_item(0, "a.exe", "1:a.exe");
        m.begin(item.clone(), (1636, 1056));
        assert!(m.is_active() && !m.is_dragging());
        let eff = m.move_to((1639, 1058), (5, 5), |_, _| DropTarget::Chevron);
        assert_eq!(eff, MoveEffect::default());
        assert!(!m.is_dragging());
        assert_eq!(m.release((1639, 1058), (5, 5), |_, _| DropTarget::Chevron), DragOutcome::Click { item });
        assert!(!m.is_active());
    }

    #[test]
    fn overflow_to_bar_promotes_at_dropped_slot_or_end() {
        let bar = horiz_bar(true, 2, false);
        let ov = overflow_box(2);
        assert_eq!(resolve_drop_target(DragSource::Overflow { slot: 0 }, (1628, 1056), Some(bar), Some(ov)), DropTarget::BarSlot { index: 0 });
        assert_eq!(resolve_drop_target(DragSource::Overflow { slot: 0 }, (1642, 1056), Some(bar), Some(ov)), DropTarget::BarSlot { index: 1 });
        assert_eq!(resolve_drop_target(DragSource::Overflow { slot: 0 }, (1750, 1056), Some(bar), Some(ov)), DropTarget::BarSlot { index: 2 });
        let empty_bar = horiz_bar(true, 0, false);
        assert_eq!(resolve_drop_target(DragSource::Overflow { slot: 0 }, (1612, 1056), Some(empty_bar), Some(ov)), DropTarget::BarSlot { index: 0 });

        let mut m = DragMachine::new();
        m.begin(ov_item(1, "x.exe", "1:x.exe"), (1590, 960));
        let eff = m.move_to((1642, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov)));
        assert!(eff.entered_dragging && !eff.open_flyout);
        assert_eq!(m.cursor(), Some((1642, 1056)));
        assert_eq!(m.target(), DropTarget::BarSlot { index: 1 });
        assert_eq!(
            m.release((1642, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov))),
            DragOutcome::PromoteToBar { key: "x.exe".into(), insert_index: 1 }
        );
    }

    #[test]
    fn bar_to_chevron_opens_flyout_and_drops_into_chevron_or_specific_overflow_slot() {
        let bar = horiz_bar(true, 3, false);
        let ov = overflow_box(2);

        let mut m = DragMachine::new();
        m.begin(bar_item(1, "b.exe", "2:b.exe"), (1660, 1056));
        let eff = m.move_to((1610, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), None));
        assert!(eff.entered_dragging && eff.open_flyout);
        m.mark_flyout_auto_opened();
        let eff2 = m.move_to((1612, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov)));
        assert!(!eff2.open_flyout);
        assert_eq!(
            m.release((1612, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov))),
            DragOutcome::DemoteToOverflow { key: "b.exe".into(), overflow_key: "2:b.exe".into(), insert_index: None }
        );

        m.begin(bar_item(1, "b.exe", "2:b.exe"), (1660, 1056));
        m.move_to((1610, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), None));
        m.mark_flyout_auto_opened();
        let eff = m.move_to((1592, 955), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov)));
        assert!(eff.changed);
        assert_eq!(m.target(), DropTarget::OverflowSlot { index: 1, edge_after: false });
        assert_eq!(
            m.release((1592, 955), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov))),
            DragOutcome::DemoteToOverflow { key: "b.exe".into(), overflow_key: "2:b.exe".into(), insert_index: Some(1) }
        );

        m.begin(bar_item(0, "a.exe", "1:a.exe"), (1636, 1056));
        m.move_to((1610, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), None));
        m.mark_flyout_auto_opened();
        assert_eq!(
            m.release((1680, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov))),
            DragOutcome::ReorderBar { key: "a.exe".into(), insert_index: 3, close_auto_flyout: true }
        );
    }

    #[test]
    fn tray_all_disables_chevron_drop_and_vertical_bar_resolves_slots_along_y() {
        let all_bar = horiz_bar(false, 2, true);
        assert_eq!(resolve_drop_target(DragSource::Bar { slot: 0 }, (1585, 1056), Some(all_bar), None), DropTarget::None);
        assert_eq!(resolve_drop_target(DragSource::Bar { slot: 0 }, (1635, 1056), Some(all_bar), None), DropTarget::BarSlot { index: 2 });

        let vbar = BarDropGeo {
            bar_rect: [0, 0, 56, 1080],
            vertical: true,
            tray_start: 700,
            zone_end: 1000,
            slot_size: 24,
            has_chevron: true,
            tray_all: false,
            bar_count: 2,
            margin: 8,
        };
        assert_eq!(resolve_drop_target(DragSource::Bar { slot: 0 }, (28, 710), Some(vbar), None), DropTarget::Chevron);
        assert_eq!(resolve_drop_target(DragSource::Overflow { slot: 0 }, (28, 760), Some(vbar), None), DropTarget::BarSlot { index: 2 });
    }

    #[test]
    fn cancel_and_outside_drop_abort_cleanly() {
        let bar = horiz_bar(true, 2, false);
        let ov = overflow_box(2);
        let mut m = DragMachine::new();
        m.begin(bar_item(0, "a.exe", "1:a.exe"), (1636, 1056));
        m.move_to((1610, 1056), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), None));
        m.mark_flyout_auto_opened();
        assert!(m.cancel());
        assert!(!m.is_active());
        assert!(!m.cancel());

        m.begin(ov_item(0, "x.exe", "1:x.exe"), (1560, 950));
        m.move_to((500, 500), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov)));
        assert_eq!(m.target(), DropTarget::None);
        assert_eq!(
            m.release((500, 500), (5, 5), |s, c| resolve_drop_target(s, c, Some(bar), Some(ov))),
            DragOutcome::Cancel { close_auto_flyout: false }
        );
    }

    #[test]
    fn insert_in_order_handles_promote_demote_reorder_and_preserves_offline_entries() {
        let mut list: Vec<String> = ["off1", "a", "off2", "b", "c"].map(String::from).to_vec();
        let live: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert!(insert_in_order(&mut list, &live, "x", 1));
        assert_eq!(list, ["off1", "a", "off2", "x", "b", "c"]);

        let live2: Vec<String> = ["a", "x", "b", "c"].map(String::from).to_vec();
        assert!(insert_in_order(&mut list, &live2, "a", 3));
        assert_eq!(list, ["off1", "off2", "x", "b", "a", "c"]);

        let live3: Vec<String> = ["x", "b", "a", "c"].map(String::from).to_vec();
        assert!(insert_in_order(&mut list, &live3, "x", 4));
        assert_eq!(list, ["off1", "off2", "b", "a", "c", "x"]);

        let live4: Vec<String> = ["b", "a", "c", "x"].map(String::from).to_vec();
        assert!(!insert_in_order(&mut list, &live4, "b", 0));
        assert!(!insert_in_order(&mut list, &live4, "b", 1));

        let mut empty_live_list: Vec<String> = ["off1"].map(String::from).to_vec();
        assert!(insert_in_order(&mut empty_live_list, &[], "first", 0));
        assert_eq!(empty_live_list, ["off1", "first"]);
    }
}
