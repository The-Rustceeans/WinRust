//! topbar flyouts: background read wakeups and snapshot delivery.

use super::*;

pub(super) fn wake_reads(msg: u32) {
    let hw = READ_TARGET.load(Relaxed) as HWND;
    if !hw.is_null() {
        unsafe { PostMessageW(hw, msg, 0, 0); }
    }
}

pub(super) fn quick_changed() {
    QUICK_READ.with_borrow_mut(ReadSlot::refresh);
    wake_reads(READS_READY);
}

pub(super) fn networks_changed() {
    NET_READ.with_borrow_mut(ReadSlot::refresh);
    wake_reads(READS_READY);
}

pub(super) fn bt_devices_changed() {
    BT_READ.with_borrow_mut(ReadSlot::refresh);
    wake_reads(READS_READY);
}

/// A radio operation has finished. Ask the current panel for a fresh list, never publish old data.
pub(crate) fn wifi_changed() { wake_reads(WIFI_CHANGED); }

/// A Bluetooth connect/disconnect finished. Ask the current panel for a fresh list.
pub(crate) fn bt_changed() { wake_reads(BT_CHANGED); }

/// Brightness changed outside Quick Settings: refresh its slider if open.
pub(crate) fn brightness_changed() { wake_reads(BRIGHTNESS_CHANGED); }

/// Radio presence or state finished refreshing in `quick`: resize and repaint Quick Settings if open.
pub(crate) fn radios_changed() { wake_reads(RADIOS_CHANGED); }

pub(super) unsafe fn deliver_reads(hw: HWND, k: Kind) {
    let generation = READ_GENERATION.get();
    let quick = QUICK_READ.with_borrow_mut(|slot| slot.take(generation));
    let network = NET_READ.with_borrow_mut(|slot| slot.take(generation));
    let bright = BRIGHT_READ.with_borrow_mut(|slot| slot.take(generation));
    let bt_snap = BT_READ.with_borrow_mut(|slot| slot.take(generation));
    let mut redraw = false;
    if k == Kind::Quick {
        if let Some(s) = quick {
            QUICK_CACHE.set(s);
            redraw = true;
        }
        if let Some(v) = bright.filter(|_| DRAG.get() != 2) {
            BRIGHT.set(v);
            redraw = true;
        }
    }
    if matches!(k, Kind::Quick | Kind::Wifi) {
        crate::show_wifi();
    }
    if matches!(k, Kind::Quick | Kind::Wifi) && PASS.with_borrow(|p| p.is_none()) {
        if let Some(n) = network {
            apply_networks(n);
            redraw = true;
        }
    }
    if k == Kind::Wifi && winrust_common::portal::update(matches!(net(), Link::NoInternet(_))) {
        redraw = true;
    }
    if k == Kind::Bt {
        if let Ok(mut n) = BT_NOTE.lock() && let Some(msg) = n.take() {
            NOTE.set(msg);
            BT_BUSY.set(None);
            redraw = true;
        }
        if let Some(snap) = bt_snap {
            let now = unsafe { now_ms() };
            if snap.on != Some(true) {
                BT_BUSY.set(None);
            } else {
                BT_BUSY.with_borrow_mut(|busy| {
                    if let Some((id, want, started)) = busy.as_ref() {
                        let settled = snap.devs.iter().find(|d| d.id == *id).is_some_and(|d| d.connected == *want);
                        if settled || now.saturating_sub(*started) > 15_000 {
                            *busy = None;
                        }
                    }
                });
            }
            BT_ON.set(snap.on);
            BT_DEVS.set(snap.devs);
            BT_READY.set(true);
            redraw = true;
        }
    } else if k == Kind::Quick && let Some(snap) = bt_snap {
        // The Quick Settings Bluetooth tile shows the connected device name(s) without opening the Bluetooth panel.
        BT_ON.set(snap.on);
        BT_DEVS.set(snap.devs);
        redraw = true;
    }
    if redraw {
        resize_state_panel(hw, k);
        InvalidateRect(hw, null(), 0);
    }

    let wake = || wake_reads(READS_READY);
    if k == Kind::Quick {
        QUICK_READ.with_borrow_mut(|slot| slot.start(generation, QuickState::read, wake));
        if DRAG.get() != 2 {
            BRIGHT_READ.with_borrow_mut(|slot| slot.start(generation, read_brightness, wake));
        }
    }
    if matches!(k, Kind::Quick | Kind::Wifi) && PASS.with_borrow(|p| p.is_none()) {
        let scan = SCAN_NETWORKS.get();
        if NET_READ.with_borrow_mut(|slot| slot.start(generation, move || unsafe { read_nets(scan) }, wake)) {
            SCAN_NETWORKS.set(false);
        }
    }
    if matches!(k, Kind::Bt | Kind::Quick) {
        BT_READ.with_borrow_mut(|slot| slot.start(generation, read_bt, wake));
    }
}

// ---------- data ----------

