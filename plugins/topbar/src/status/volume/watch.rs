//! Background Core Audio watcher: registers `IAudioEndpointVolumeCallback` on the default render endpoint and
//! `IMMNotificationClient` on `MMDeviceEnumerator` so volume, mute, and default-device changes push immediately.

use super::*;
use super::state::{VolumeSnapshot, scalar_to_percent, should_drop_enumerator_hresult, should_rebind_on_default};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::{AcqRel, Acquire, Relaxed, Release}},
    mpsc::{Receiver, SyncSender, sync_channel},
};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::PROPERTYKEY,
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole,
            Endpoints::{IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl},
            IMMNotificationClient, IMMNotificationClient_Impl,
        },
        System::Com::{COINIT_MULTITHREADED, CoUninitialize},
    },
    core::{PCWSTR, implement},
};

pub(super) enum AudioCmd {
    Poll(u32),
    Rebind,
}

#[implement(IAudioEndpointVolumeCallback)]
struct EndpointCallback {
    generation: u64,
}

impl IAudioEndpointVolumeCallback_Impl for EndpointCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if pnotify.is_null() {
            return Ok(());
        }
        let data = unsafe { &*pnotify };
        let is_self = data.guidEventContext == TOPBAR_EVENT_CTX;
        let turn = TURN.load(Acquire);
        let should_post = HUB.lock().unwrap_or_else(|e| e.into_inner()).on_notify(
            self.generation,
            data.fMasterVolume,
            data.bMuted.as_bool(),
            is_self,
            turn,
        );
        if should_post {
            post_volume_read();
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceClient {
    tx: SyncSender<AudioCmd>,
    rebind_needed: Arc<AtomicBool>,
}

impl DeviceClient {
    fn signal_rebind(&self) {
        self.rebind_needed.store(true, Release);
        let _ = self.tx.try_send(AudioCmd::Rebind);
    }
}

impl IMMNotificationClient_Impl for DeviceClient_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.signal_rebind();
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.signal_rebind();
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.signal_rebind();
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        if should_rebind_on_default(flow.0, role.0) {
            self.signal_rebind();
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, key: &PROPERTYKEY) -> windows::core::Result<()> {
        if *key == PKEY_Device_FriendlyName {
            self.signal_rebind();
        }
        Ok(())
    }
}

/// Active `IAudioEndpointVolume` binding with RAII callback unregistration so switching devices or exiting never leaks.
struct BoundEndpoint {
    ep: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
    id: String,
    name: String,
}

impl Drop for BoundEndpoint {
    fn drop(&mut self) {
        CALLBACK_ACTIVE.store(false, Relaxed);
        HUB.lock().unwrap_or_else(|e| e.into_inner()).clear_generation();
        unsafe {
            let _ = self.ep.UnregisterControlChangeNotify(&self.cb);
        }
    }
}

/// Owns the worker thread's `IMMDeviceEnumerator`, `IMMNotificationClient`, and bound default endpoint.
struct AudioWatcher {
    en: Option<(IMMDeviceEnumerator, IMMNotificationClient)>,
    bound: Option<BoundEndpoint>,
    tx: SyncSender<AudioCmd>,
    rebind_needed: Arc<AtomicBool>,
}

impl Drop for AudioWatcher {
    fn drop(&mut self) {
        self.bound = None;
        self.drop_enumerator();
    }
}

impl AudioWatcher {
    fn new(tx: SyncSender<AudioCmd>, rebind_needed: Arc<AtomicBool>) -> Self {
        Self { en: None, bound: None, tx, rebind_needed }
    }

    fn drop_enumerator(&mut self) {
        if let Some((en, client)) = self.en.take() {
            unsafe {
                let _ = en.UnregisterEndpointNotificationCallback(&client);
            }
        }
    }

    unsafe fn ensure_enumerator(&mut self) -> Option<IMMDeviceEnumerator> {
        if let Some((en, _)) = &self.en {
            return Some(en.clone());
        }
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let client: IMMNotificationClient = DeviceClient {
            tx: self.tx.clone(),
            rebind_needed: self.rebind_needed.clone(),
        }.into();
        if en.RegisterEndpointNotificationCallback(&client).is_ok() {
            self.en = Some((en.clone(), client));
            Some(en)
        } else {
            None
        }
    }

    unsafe fn read_endpoint(ep: &IAudioEndpointVolume) -> Option<(i32, bool)> {
        let vol = scalar_to_percent(ep.GetMasterVolumeLevelScalar().ok()?)?;
        let muted = ep.GetMute().ok()?.as_bool();
        Some((vol, muted))
    }

    /// Ensures we are bound to the current default render/console endpoint and returns its latest snapshot.
    unsafe fn sync_binding(&mut self) -> VolumeSnapshot {
        let Some(en) = self.ensure_enumerator() else {
            self.bound = None;
            return VolumeSnapshot::unavailable();
        };
        let dev = match en.GetDefaultAudioEndpoint(eRender, eConsole) {
            Ok(dev) => dev,
            Err(err) => {
                self.bound = None;
                if should_drop_enumerator_hresult(err.code().0) {
                    self.drop_enumerator(); // audio service may have restarted: recreate enumerator on next poll
                }
                return VolumeSnapshot::unavailable();
            }
        };
        let Some(id) = winrust_common::audio::dev_id(&dev) else {
            self.bound = None;
            return VolumeSnapshot::unavailable();
        };
        let name = winrust_common::audio::dev_name(&dev);

        if let Some(bound) = &mut self.bound {
            if bound.id == id {
                if bound.name != name {
                    bound.name = name.clone();
                    HUB.lock().unwrap_or_else(|e| e.into_inner()).set_device_name(name.clone());
                }
                if let Some(vol) = Self::read_endpoint(&bound.ep) {
                    return VolumeSnapshot { vol, name };
                }
                // Existing proxy failed (e.g. endpoint invalidated): drop and re-activate below.
            }
        }

        // Unregister old callback before binding the new endpoint.
        self.bound = None;
        let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
            return VolumeSnapshot::unavailable();
        };
        let generation = HUB.lock().unwrap_or_else(|e| e.into_inner()).begin_generation(name.clone());
        let cb: IAudioEndpointVolumeCallback = EndpointCallback { generation }.into();
        if ep.RegisterControlChangeNotify(&cb).is_ok() {
            CALLBACK_ACTIVE.store(true, Relaxed);
            let vol = Self::read_endpoint(&ep).unwrap_or((-1, false));
            self.bound = Some(BoundEndpoint { ep, cb, id, name: name.clone() });
            VolumeSnapshot { vol, name }
        } else {
            HUB.lock().unwrap_or_else(|e| e.into_inner()).clear_generation();
            let vol = Self::read_endpoint(&ep).unwrap_or((-1, false));
            VolumeSnapshot { vol, name }
        }
    }

    unsafe fn refresh(&mut self, req_turn: u32) {
        let snap = self.sync_binding();
        let current_turn = TURN.load(Acquire);
        let should_post = HUB.lock().unwrap_or_else(|e| e.into_inner()).on_worker_read(req_turn, current_turn, snap);
        if should_post {
            post_volume_read();
        }
    }
}

pub(super) fn spawn_watcher(initial_vol: (i32, bool), initial_name: String) -> Option<SyncSender<AudioCmd>> {
    HUB.lock().unwrap_or_else(|e| e.into_inner()).seed(initial_vol, initial_name);
    let (tx, rx): (SyncSender<AudioCmd>, Receiver<AudioCmd>) = sync_channel(8);
    let tx_worker = tx.clone();
    let rebind_needed = Arc::new(AtomicBool::new(false));
    let started = crate::shared::spawn(move || unsafe {
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        {
            let mut watcher = AudioWatcher::new(tx_worker, rebind_needed.clone());
            watcher.refresh(TURN.load(Acquire));
            while let Ok(cmd) = rx.recv() {
                let rebind = rebind_needed.swap(false, AcqRel);
                match cmd {
                    AudioCmd::Poll(turn) => watcher.refresh(if rebind { TURN.load(Acquire) } else { turn }),
                    AudioCmd::Rebind => {
                        if rebind || watcher.bound.is_none() {
                            watcher.refresh(TURN.load(Acquire));
                        }
                    }
                }
            }
        }
        if com_ok {
            CoUninitialize();
        }
    });
    started.then_some(tx)
}
