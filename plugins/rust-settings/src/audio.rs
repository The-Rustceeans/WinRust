//! Sound (Core Audio): volume and mute of the default playback device or microphone, the list of devices with choosing the
//! default one, and the volume of every app that plays sound. Every call asks for the default device again, so a device change
//! in Windows is followed. All calls come from the UI thread, which initializes COM in `init`.
use std::{cell::RefCell, ptr::null, rc::Rc};

pub mod app_out;
pub use winrust_common::audio::{Dev, default_name, devices, set_default};
use winrust_common::audio::{default_device, dev_id};
use windows::{
    Win32::{
        Media::Audio::{DEVICE_STATE_ACTIVE, Endpoints::IAudioEndpointVolume, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender},
        System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::Interface,
};

pub fn init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// What a volume slider controls.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Src {
    Out,
    Mic,
    /// One app's sessions (pid 0: system sounds, on the default playback device).
    App(u32),
}

fn endpoint(mic: bool) -> Option<IAudioEndpointVolume> {
    unsafe { default_device(mic)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok() }
}

// ---- apps ----

fn sessions(d: Option<IMMDevice>) -> Vec<IAudioSessionControl2> {
    unsafe {
        let Some(m) = d.and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()) else { return vec![] };
        let Ok(list) = m.GetSessionEnumerator() else { return vec![] };
        (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.GetSession(i).ok()).filter_map(|s| s.cast::<IAudioSessionControl2>().ok()).collect()
    }
}

thread_local! {
    static SESSIONS: RefCell<Option<Rc<Vec<IAudioSessionControl2>>>> = const { RefCell::new(None) };
    static OUTPUTS: RefCell<Option<Rc<Vec<Dev>>>> = const { RefCell::new(None) };
}

/// Sessions and devices are read once and shared by all the rows of a pass; this drops them, as something may have changed.
pub fn forget() {
    drop((SESSIONS.take(), OUTPUTS.take()));
}

/// The playback devices, see `forget`.
pub fn outputs() -> Rc<Vec<Dev>> {
    if let Some(v) = OUTPUTS.with_borrow(Clone::clone) {
        return v;
    }
    let v = Rc::new(devices(false)); // outside the borrow: COM can run the window procedure
    OUTPUTS.set(Some(v.clone()));
    v
}

fn all_sessions() -> Rc<Vec<IAudioSessionControl2>> {
    if let Some(v) = SESSIONS.with_borrow(Clone::clone) {
        return v;
    }
    let v = Rc::new(read_sessions());
    SESSIONS.set(Some(v.clone()));
    v
}

/// The sessions of the default playback device, then those of the others: an app can have a device of its own.
fn read_sessions() -> Vec<IAudioSessionControl2> {
    let default = default_device(false);
    let used = default.as_ref().and_then(dev_id);
    let mut v = sessions(default);
    unsafe {
        let Ok(all) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(|e| e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)) else { return v };
        for d in (0..all.GetCount().unwrap_or(0)).filter_map(|i| all.Item(i).ok()).filter(|d| dev_id(d) != used) {
            v.extend(sessions(Some(d)));
        }
    }
    v
}

/// (name, image path) of a process: ("chrome", "C:\\…\\chrome.exe").
fn proc_info(pid: u32) -> Option<(String, String)> {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        let name = path.rsplit('\\').next().unwrap_or(&path).trim_end_matches(".exe").to_string();
        Some((name, path))
    }
}

/// The apps with an audio session: (pid, name, image path), one entry per process, by name.
/// The path is None for system sounds (pid 0) and when the process cannot be opened.
pub fn apps() -> Vec<(u32, String, Option<String>)> {
    let mut out: Vec<(u32, String, Option<String>)> = vec![];
    for s in all_sessions().iter() {
        let pid = unsafe { s.GetProcessId() }.unwrap_or(0);
        let system = unsafe { s.IsSystemSoundsSession() }.0 == 0; // S_OK: it is the system sounds session
        let pid = if system { 0 } else { pid };
        if out.iter().any(|o| o.0 == pid) {
            continue;
        }
        let (name, path) = if pid == 0 {
            (t!("Системные звуки", "System sounds", ar: "أصوات النظام", ja: "システム サウンド", pt: "Sons do sistema", zh: "系统声音", es: "Sonidos del sistema", de: "Systemklänge", fr: "Sons système", tr: "Sistem sesleri", tw: "系統音效", uk: "Системні звуки", pl: "Dźwięki systemowe").to_string(), None)
        } else {
            match proc_info(pid) {
                Some((name, path)) => (name, Some(path)),
                None => (format!("PID {pid}"), None),
            }
        };
        out.push((pid, name, path));
    }
    out.sort_by_key(|a| a.1.to_lowercase());
    out
}

fn app_volumes(pid: u32) -> Vec<ISimpleAudioVolume> {
    let v = if pid == 0 { Rc::new(sessions(default_device(false))) } else { all_sessions() };
    v.iter()
        .filter(|s| {
            let sys = unsafe { s.IsSystemSoundsSession() }.0 == 0;
            if pid == 0 { sys } else { !sys && unsafe { s.GetProcessId() }.ok() == Some(pid) }
        })
        .filter_map(|s| s.cast::<ISimpleAudioVolume>().ok())
        .collect()
}

// ---- volume and mute ----

/// 0.0..=1.0; None when there is no such device (or app).
pub fn volume(src: Src) -> Option<f32> {
    unsafe {
        match src {
            Src::Out | Src::Mic => endpoint(src == Src::Mic)?.GetMasterVolumeLevelScalar().ok(),
            Src::App(pid) => app_volumes(pid).first()?.GetMasterVolume().ok(),
        }
    }
}

pub fn set_volume(src: Src, v: f32) {
    let v = v.clamp(0.0, 1.0);
    unsafe {
        match src {
            Src::Out | Src::Mic => {
                if let Some(e) = endpoint(src == Src::Mic) {
                    let _ = e.SetMasterVolumeLevelScalar(v, null());
                }
            }
            Src::App(pid) => app_volumes(pid).iter().for_each(|a| drop(a.SetMasterVolume(v, null()))),
        }
    }
}

pub fn muted(mic: bool) -> Option<bool> {
    unsafe { Some(endpoint(mic)?.GetMute().ok()?.as_bool()) }
}

pub fn set_mute(mic: bool, m: bool) {
    if let Some(e) = endpoint(mic) {
        let _ = unsafe { e.SetMute(m, null()) };
    }
}
