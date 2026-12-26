//! Pure volume synchronization, callback filtering, and stale-turn deduplication.
//! Kept free of Win32/COM calls so every transition can be unit-tested on any host.

/// HRESULT for `ERROR_NOT_FOUND` (`0x80070490`), returned by `GetDefaultAudioEndpoint` when no audio device exists.
pub(super) const HRESULT_NOT_FOUND: i32 = 0x8007_0490u32 as i32;

/// Master volume percentage (0..=100, or -1 when unknown/unavailable), mute state, and output device name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VolumeSnapshot {
    pub(super) vol: (i32, bool),
    pub(super) name: String,
}

impl VolumeSnapshot {
    pub(super) fn unavailable() -> Self {
        Self { vol: (-1, false), name: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingVolume {
    turn: u32,
    snap: VolumeSnapshot,
}

/// Converts a Core Audio scalar volume (`0.0..=1.0`) to a rounded percentage (`0..=100`).
/// Rejects non-finite values so a malformed driver callback cannot corrupt state.
pub(super) fn scalar_to_percent(scalar: f32) -> Option<i32> {
    if !scalar.is_finite() {
        return None;
    }
    Some((scalar.clamp(0.0, 1.0) * 100.0).round() as i32)
}

/// Whether `IMMNotificationClient::OnDefaultDeviceChanged` affects our tracked endpoint (`eRender` = 0, `eConsole` = 0).
pub(super) fn should_rebind_on_default(flow: i32, role: i32) -> bool {
    flow == 0 && role == 0
}

/// Whether a `GetDefaultAudioEndpoint` failure should drop and recreate `IMMDeviceEnumerator`.
/// `ERROR_NOT_FOUND` only means no render device is currently active (keep the enumerator and its notification client
/// alive so plugging headphones back in triggers `OnDefaultDeviceChanged`); other errors may mean `audiosrv` restarted.
pub(super) fn should_drop_enumerator_hresult(hr: i32) -> bool {
    hr != HRESULT_NOT_FOUND
}

/// Shared state between the UI thread, the background audio worker, and Core Audio's callback threads.
pub(super) struct VolumeSync {
    active_gen: u64,
    device_name: String,
    last_published: Option<VolumeSnapshot>,
    pending: Option<PendingVolume>,
}

impl VolumeSync {
    pub(super) const fn new() -> Self {
        Self { active_gen: 0, device_name: String::new(), last_published: None, pending: None }
    }

    /// Seeds the deduplication baseline from the UI thread's initial synchronous read so startup never emits a
    /// redundant `VOLUME_READ` or spurious OSD.
    pub(super) fn seed(&mut self, vol: (i32, bool), name: String) {
        self.device_name = name.clone();
        self.last_published = Some(VolumeSnapshot { vol, name });
        self.pending = None;
    }

    /// Starts a new callback generation for a freshly bound endpoint.
    pub(super) fn begin_generation(&mut self, name: String) -> u64 {
        self.active_gen = self.active_gen.wrapping_add(1).max(1);
        self.device_name = name;
        self.active_gen
    }

    /// Invalidates the current callback generation when unbinding an endpoint.
    pub(super) fn clear_generation(&mut self) {
        self.active_gen = self.active_gen.wrapping_add(1).max(1);
        self.device_name.clear();
    }

    /// Updates the friendly name of the currently bound device without changing callback generation.
    pub(super) fn set_device_name(&mut self, name: String) {
        self.device_name = name;
    }

    /// Records a volume/name written or read directly on the UI thread so subsequent external callbacks that return
    /// to a previous value are still detected, and drops any older pending worker update.
    pub(super) fn note_local(&mut self, vol: (i32, bool), name: Option<String>) {
        let name = name.unwrap_or_else(|| {
            self.last_published.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| self.device_name.clone())
        });
        self.last_published = Some(VolumeSnapshot { vol, name });
        self.pending = None;
    }

    /// Handles an `IAudioEndpointVolumeCallback::OnNotify` event.
    /// Returns `true` when the caller should post `VOLUME_READ` to the bar window.
    pub(super) fn on_notify(&mut self, generation: u64, scalar: f32, muted: bool, is_self: bool, current_turn: u32) -> bool {
        if generation == 0 || generation != self.active_gen || is_self {
            return false;
        }
        let Some(vol) = scalar_to_percent(scalar) else {
            return false;
        };
        let snap = VolumeSnapshot { vol: (vol, muted), name: self.device_name.clone() };
        self.publish(current_turn, current_turn, snap)
    }

    /// Handles a reading taken on the audio worker thread (either a periodic `Poll(req_turn)` or a `Rebind`).
    /// Returns `true` when the caller should post `VOLUME_READ` to the bar window.
    pub(super) fn on_worker_read(&mut self, req_turn: u32, current_turn: u32, snap: VolumeSnapshot) -> bool {
        self.publish(req_turn, current_turn, snap)
    }

    fn publish(&mut self, req_turn: u32, current_turn: u32, snap: VolumeSnapshot) -> bool {
        if req_turn != current_turn {
            return false; // UI thread changed volume after this read was asked for
        }
        if self.last_published.as_ref() == Some(&snap) {
            return self.pending.is_some(); // re-post only if an earlier update has not yet been delivered
        }
        self.last_published = Some(snap.clone());
        self.pending = Some(PendingVolume { turn: req_turn, snap });
        true
    }

    /// Consumes a pending update on the UI thread, returning `Some(snap)` only if its turn is still current and it
    /// differs from the UI thread's current `(vol, name)`.
    pub(super) fn take(&mut self, current_turn: u32, current_vol: (i32, bool), current_name: &str) -> Option<VolumeSnapshot> {
        let p = self.pending.take()?;
        if p.turn != current_turn {
            return None;
        }
        if p.snap.vol == current_vol && p.snap.name == current_name {
            return None;
        }
        Some(p.snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_to_percent_rounds_clamps_and_rejects_non_finite() {
        assert_eq!(scalar_to_percent(0.0), Some(0));
        assert_eq!(scalar_to_percent(0.504), Some(50));
        assert_eq!(scalar_to_percent(0.505), Some(51));
        assert_eq!(scalar_to_percent(1.0), Some(100));
        assert_eq!(scalar_to_percent(-0.2), Some(0));
        assert_eq!(scalar_to_percent(1.5), Some(100));
        assert_eq!(scalar_to_percent(f32::NAN), None);
        assert_eq!(scalar_to_percent(f32::INFINITY), None);
        assert_eq!(scalar_to_percent(f32::NEG_INFINITY), None);
    }

    #[test]
    fn default_device_and_hresult_filters() {
        assert!(should_rebind_on_default(0, 0)); // eRender, eConsole
        assert!(!should_rebind_on_default(1, 0)); // eCapture
        assert!(!should_rebind_on_default(0, 1)); // eMultimedia
        assert!(!should_rebind_on_default(0, 2)); // eCommunications
        assert!(!should_drop_enumerator_hresult(HRESULT_NOT_FOUND));
        assert!(should_drop_enumerator_hresult(0x8889_0010u32 as i32)); // AUDCLNT_E_SERVICE_NOT_RUNNING
        assert!(should_drop_enumerator_hresult(0x8007_06BAu32 as i32)); // RPC_S_SERVER_UNAVAILABLE
    }

    #[test]
    fn startup_seed_suppresses_identical_callback_and_poll() {
        let mut s = VolumeSync::new();
        s.seed((42, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());
        assert!(!s.on_notify(g, 0.42, false, false, 1));
        assert!(!s.on_worker_read(1, 1, VolumeSnapshot { vol: (42, false), name: "Speakers".into() }));
        assert_eq!(s.take(1, (42, false), "Speakers"), None);
    }

    #[test]
    fn external_notify_delivers_changes_and_deduplicates_identical_values() {
        let mut s = VolumeSync::new();
        s.seed((40, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        // External swipe to 44%
        assert!(s.on_notify(g, 0.44, false, false, 1));
        assert_eq!(
            s.take(1, (40, false), "Speakers"),
            Some(VolumeSnapshot { vol: (44, false), name: "Speakers".into() }),
        );

        // Identical repeat notification does nothing
        assert!(!s.on_notify(g, 0.44, false, false, 1));
        assert_eq!(s.take(1, (44, false), "Speakers"), None);

        // Mute toggle at same level delivers
        assert!(s.on_notify(g, 0.44, true, false, 1));
        assert_eq!(
            s.take(1, (44, false), "Speakers"),
            Some(VolumeSnapshot { vol: (44, true), name: "Speakers".into() }),
        );
    }

    #[test]
    fn rapid_notifications_coalesce_to_latest_value() {
        let mut s = VolumeSync::new();
        s.seed((20, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        assert!(s.on_notify(g, 0.22, false, false, 1));
        assert!(s.on_notify(g, 0.24, false, false, 1));
        assert!(s.on_notify(g, 0.26, false, false, 1));
        assert_eq!(
            s.take(1, (20, false), "Speakers"),
            Some(VolumeSnapshot { vol: (26, false), name: "Speakers".into() }),
        );
        assert_eq!(s.take(1, (26, false), "Speakers"), None);
    }

    #[test]
    fn self_echo_is_ignored_and_local_writes_keep_external_revert_visible() {
        let mut s = VolumeSync::new();
        s.seed((50, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        // UI drags slider 50 -> 70 (turn advances 1 -> 2)
        s.note_local((70, false), None);

        // Delayed self-echo from 60% and 70% must be ignored
        assert!(!s.on_notify(g, 0.60, false, true, 2));
        assert!(!s.on_notify(g, 0.70, false, true, 2));
        assert_eq!(s.take(2, (70, false), "Speakers"), None);

        // External app/touchpad moves volume back to 50%: MUST NOT be deduplicated away!
        assert!(s.on_notify(g, 0.50, false, false, 2));
        assert_eq!(
            s.take(2, (70, false), "Speakers"),
            Some(VolumeSnapshot { vol: (50, false), name: "Speakers".into() }),
        );
    }

    #[test]
    fn stale_turn_poll_is_rejected_without_poisoning_baseline() {
        let mut s = VolumeSync::new();
        s.seed((50, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        // UI updates locally to 70% (turn 1 -> 2)
        s.note_local((70, false), None);

        // Slow poll from turn 1 finishes with old 50%: rejected and does not overwrite last_published=70
        assert!(!s.on_worker_read(1, 2, VolumeSnapshot { vol: (50, false), name: "Speakers".into() }));
        assert_eq!(s.take(2, (70, false), "Speakers"), None);

        // Subsequent external notification back to 50% at turn 2 still triggers
        assert!(s.on_notify(g, 0.50, false, false, 2));
        assert_eq!(
            s.take(2, (70, false), "Speakers"),
            Some(VolumeSnapshot { vol: (50, false), name: "Speakers".into() }),
        );
    }

    #[test]
    fn pending_from_old_turn_is_dropped_by_take() {
        let mut s = VolumeSync::new();
        s.seed((30, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        // External notify arrives at turn 1
        assert!(s.on_notify(g, 0.35, false, false, 1));
        // Before UI processes VOLUME_READ, UI advances turn to 2 (e.g. direct read/set)
        assert_eq!(s.take(2, (30, false), "Speakers"), None);
    }

    #[test]
    fn stale_generation_callbacks_are_ignored_after_device_switch_or_unbind() {
        let mut s = VolumeSync::new();
        s.seed((50, false), "Speakers".into());
        let g1 = s.begin_generation("Speakers".into());

        // Device switches to Headphones
        let g2 = s.begin_generation("Headphones".into());
        assert_ne!(g1, g2);
        // Late callback from old endpoint is ignored
        assert!(!s.on_notify(g1, 0.10, true, false, 1));
        assert_eq!(s.take(1, (50, false), "Speakers"), None);

        // Rebind publishes the new device name even if volume matches
        assert!(s.on_worker_read(1, 1, VolumeSnapshot { vol: (50, false), name: "Headphones".into() }));
        assert_eq!(
            s.take(1, (50, false), "Speakers"),
            Some(VolumeSnapshot { vol: (50, false), name: "Headphones".into() }),
        );

        // New endpoint notifications carry the new device name
        assert!(s.on_notify(g2, 0.62, false, false, 1));
        assert_eq!(
            s.take(1, (50, false), "Headphones"),
            Some(VolumeSnapshot { vol: (62, false), name: "Headphones".into() }),
        );

        // All devices removed
        s.clear_generation();
        assert!(!s.on_notify(g2, 0.80, false, false, 1));
        assert!(s.on_worker_read(1, 1, VolumeSnapshot::unavailable()));
        assert_eq!(
            s.take(1, (62, false), "Headphones"),
            Some(VolumeSnapshot::unavailable()),
        );
    }

    #[test]
    fn undelivered_pending_update_is_retried_on_next_poll() {
        let mut s = VolumeSync::new();
        s.seed((50, false), "Speakers".into());
        let g = s.begin_generation("Speakers".into());

        // Suppose BAR was null during startup so VOLUME_READ could not be posted
        assert!(s.on_notify(g, 0.55, false, false, 1));
        // Next poll reads the same 55% while pending is still untaken -> returns true to re-post VOLUME_READ
        assert!(s.on_worker_read(1, 1, VolumeSnapshot { vol: (55, false), name: "Speakers".into() }));
        assert_eq!(
            s.take(1, (50, false), "Speakers"),
            Some(VolumeSnapshot { vol: (55, false), name: "Speakers".into() }),
        );
        // Once taken, another identical poll does not re-post
        assert!(!s.on_worker_read(1, 1, VolumeSnapshot { vol: (55, false), name: "Speakers".into() }));
    }
}
