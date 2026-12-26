//! Master volume access on the UI thread plus push-based updates from Core Audio callbacks.

use super::*;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering::{Acquire, Relaxed, Release}},
    mpsc::SyncSender,
};
use windows::core::GUID;

mod state;
mod watch;

use state::VolumeSync;
use watch::{AudioCmd, spawn_watcher};

/// Unique Core Audio event context GUID for volume/mute writes made by topbar itself so `OnNotify` does not echo
/// our own UI actions back as external changes while dragging the slider or scrolling the bar.
const TOPBAR_EVENT_CTX: GUID = GUID::from_u128(0x6b94_d5f2_4e1a_4c8b_9a31_7d0e_3f8c_2837);

/// Moves on with every volume this thread read or set itself: an answer asked for before that is out of date.
static TURN: AtomicU32 = AtomicU32::new(0);
static HUB: Mutex<VolumeSync> = Mutex::new(VolumeSync::new());
static CALLBACK_ACTIVE: AtomicBool = AtomicBool::new(false);

pub(super) fn post_volume_read() {
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        unsafe { PostMessageW(bar, VOLUME_READ, 0, 0) };
    }
}

/// Whether `IAudioEndpointVolumeCallback` is currently registered on the default render endpoint.
pub(crate) fn volume_callback_active() -> bool {
    CALLBACK_ACTIVE.load(Relaxed)
}

pub(crate) unsafe fn endpoint() -> Option<IAudioEndpointVolume> {
    let en = AUDIO_EN.with_borrow_mut(|en| {
        if en.is_none() {
            *en = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
        }
        en.clone()
    })?;
    let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) else {
        AUDIO_EN.set(None); // audio service restarted: a new enumerator next time
        EP.set(None);
        OUTPUT_NAME.set(String::new());
        return None;
    };
    let id = winrust_common::audio::dev_id(&dev)?;
    if EP_ID.with_borrow(|cur| *cur != id) || EP.with_borrow(Option::is_none) {
        EP.set(dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok());
        OUTPUT_NAME.set(winrust_common::audio::dev_name(&dev));
        EP_ID.set(id);
    }
    EP.with_borrow(Clone::clone)
}

pub(crate) unsafe fn read_volume() {
    read_volume_here();
    TURN.fetch_add(1, Release);
    let name = OUTPUT_NAME.with_borrow(Clone::clone);
    HUB.lock().unwrap_or_else(|e| e.into_inner()).note_local(VOL.get(), Some(name));
}

/// The volume into this thread's own `VOL` and `OUTPUT_NAME`.
unsafe fn read_volume_here() {
    let v = endpoint().and_then(|e| Some(((e.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as i32, e.GetMute().ok()?.as_bool())));
    if v.is_none() {
        EP.set(None); // device gone: look the endpoint up again next time
    }
    VOL.set(v.unwrap_or((-1, false)));
}

/// Starts the background Core Audio watcher (`IAudioEndpointVolumeCallback` + `IMMNotificationClient`) on first call
/// and triggers a low-cost fallback poll on subsequent 1-second ticks (recovers automatically if `audiosrv` restarts).
/// The first reading is waited for synchronously so the bar never starts with a crossed-out speaker icon.
pub(crate) unsafe fn poll_volume() {
    thread_local!(static ASK: RefCell<Option<SyncSender<AudioCmd>>> = const { RefCell::new(None) });
    if ASK.with_borrow(Option::is_none) {
        read_volume();
        let name = OUTPUT_NAME.with_borrow(Clone::clone);
        if let Some(tx) = spawn_watcher(VOL.get(), name) {
            ASK.set(Some(tx));
        }
        return;
    }
    let turn = TURN.load(Acquire);
    ASK.with_borrow(|a| a.as_ref().map(|tx| tx.try_send(AudioCmd::Poll(turn)))); // full: worker still busy
}

/// Applies a pending volume/output-device update from the Core Audio watcher.
/// Returns `true` if `VOL` or `OUTPUT_NAME` actually changed.
fn take_volume() -> bool {
    let current_turn = TURN.load(Acquire);
    let current_vol = VOL.get();
    let snap = OUTPUT_NAME.with_borrow(|name| {
        HUB.lock().unwrap_or_else(|e| e.into_inner()).take(current_turn, current_vol, name)
    });
    let Some(snap) = snap else {
        return false;
    };
    VOL.set(snap.vol);
    OUTPUT_NAME.set(snap.name);
    true
}

/// Handles `VOLUME_READ` on the bar's UI thread: updates bar icon, open Volume/Quick Settings slider, visible OSD,
/// and Dynamic Island immediately.
pub(crate) unsafe fn handle_volume_read(hwnd: HWND) {
    if !take_volume() {
        return;
    }
    repaint_if_changed(hwnd, false);
    if matches!(fly::open_kind(), Some(fly::Kind::Volume | fly::Kind::Quick)) {
        fly::invalidate();
    }
    if popups::tip_is_osd() {
        popups::repaint_tip();
    }
    island::volume_changed();
}

pub(crate) unsafe fn set_volume(v: i32) {
    let v = v.clamp(0, 100);
    if let Some(e) = endpoint() {
        let (prev_v, prev_muted) = VOL.get();
        let want_mute = v <= 0;
        let vol_ok = e.SetMasterVolumeLevelScalar(v as f32 / 100.0, &TOPBAR_EVENT_CTX).is_ok();
        let mute_ok = if prev_v < 0 || want_mute != prev_muted {
            e.SetMute(want_mute, &TOPBAR_EVENT_CTX).is_ok() // some drivers still play at 0 (#340)
        } else {
            true
        };
        if vol_ok && mute_ok {
            VOL.set((v, want_mute));
            TURN.fetch_add(1, Release);
            HUB.lock().unwrap_or_else(|e| e.into_inner()).note_local((v, want_mute), None);
        } else {
            read_volume();
        }
    }
}

pub(crate) unsafe fn add_volume(delta: i32) {
    if let Some(e) = endpoint() {
        // from the device itself, not the last poll: it may be up to a second old or from the previous device
        let now = e.GetMasterVolumeLevelScalar().map(|f| (f * 100.0).round() as i32).unwrap_or(VOL.get().0);
        let v = (now.max(0) + delta).clamp(0, 100);
        let _ = e.SetMasterVolumeLevelScalar(v as f32 / 100.0, &TOPBAR_EVENT_CTX);
        let _ = e.SetMute(v == 0, &TOPBAR_EVENT_CTX);
        read_volume();
    }
}

pub(crate) unsafe fn toggle_mute() {
    if let Some(e) = endpoint() {
        let muted = e.GetMute().map(|m| m.as_bool()).unwrap_or(VOL.get().1);
        let _ = e.SetMute(!muted, &TOPBAR_EVENT_CTX);
        read_volume();
    }
}
