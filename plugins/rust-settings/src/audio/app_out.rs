//! The playback device of one app, as in Windows' own "Volume mixer". Windows keeps the choice for the program, also after a
//! restart. There is no documented API: this is the class behind that page, which other mixers (EarTrumpet) use as well. Only
//! its two methods for a program's device are called, by their place in the vtable.
use super::outputs;
use std::{ffi::c_void, mem::{transmute, transmute_copy}};
use windows::{
    Win32::{Media::Audio::{eConsole, eMultimedia, eRender}, System::WinRT::RoGetActivationFactory},
    core::{GUID, HRESULT, HSTRING, IUnknown, Interface},
};

/// Set/GetPersistedDefaultAudioEndpoint(this, process, data flow, role, device as an HSTRING)
type Set = unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut c_void) -> HRESULT;
type Get = unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut *mut c_void) -> HRESULT;
/// Their places, the same behind both ids below: 3 methods of IUnknown, 3 of IInspectable and 19 others come first. EarTrumpet
/// declares both interfaces that way and SoundSwitch calls 25 and 26 behind either id. Not tried on Windows 10.
const SET: usize = 25;
const GET: usize = 26;

/// The factory with these two methods: the interface has another id on Windows 11 than on Windows 10.
fn policy() -> Option<IUnknown> {
    unsafe {
        let f: IUnknown = RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig")).ok()?;
        [0xab3d4648_e242_459f_b02f_541c70306324, 0x2a59116d_6c4f_45e0_a74f_707e3fef9258].into_iter().find_map(|id| {
            let mut p = std::ptr::null_mut();
            f.query(&GUID::from_u128(id), &mut p).is_ok().then(|| IUnknown::from_raw(p))
        })
    }
}

/// `F` must be the type of method `n`.
unsafe fn method<F>(p: &IUnknown, n: usize) -> F {
    unsafe { transmute_copy(&*(*p.as_raw().cast::<*const *const c_void>()).add(n)) }
}

/// The name Windows knows a playback device by here, and back.
fn long_id(id: &str) -> String {
    format!(r"\\?\SWD#MMDEVAPI#{id}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}")
}

fn short_id(long: &str) -> Option<&str> {
    long.strip_prefix(r"\\?\SWD#MMDEVAPI#")?.split('#').next()
}

/// The device chosen for this process's program; None: it follows the default one.
fn chosen(pid: u32) -> Option<String> {
    let p = policy()?;
    let mut raw = std::ptr::null_mut();
    let got = unsafe { method::<Get>(&p, GET)(p.as_raw(), pid, eRender.0, eMultimedia.0, &mut raw) };
    got.ok().ok()?;
    let id: HSTRING = unsafe { transmute(raw) }; // ours to free once the call worked; null is the empty string
    short_id(&id.to_string()).map(str::to_string)
}

fn set(pid: u32, id: Option<&str>) -> bool {
    let Some(p) = policy() else { return false };
    let dev = id.map(|id| HSTRING::from(long_id(id))).unwrap_or_default();
    // the string is only lent for the calls
    [eConsole, eMultimedia].iter().all(|role| unsafe { method::<Set>(&p, SET)(p.as_raw(), pid, eRender.0, role.0, transmute_copy(&dev)).is_ok() })
}

/// Whether the page offers a device for this app: there is more than one, or it was given one before.
pub fn offered(pid: u32) -> bool {
    pid != 0 && (outputs().len() > 1 || chosen(pid).is_some())
}

/// The values of the list ("Default" first) and the index of the current one; None: the chosen device is unplugged.
pub fn choices(pid: u32) -> (Vec<String>, Option<usize>) {
    let (devs, now) = (outputs(), chosen(pid));
    let at = match &now {
        None => Some(0),
        Some(id) => devs.iter().position(|d| d.id.eq_ignore_ascii_case(id)).map(|i| i + 1),
    };
    let follows = t!("По умолчанию", "Default", ja: "既定", pt: "Padrão", zh: "默认", es: "Predeterminado", de: "Standard", fr: "Par défaut", tr: "Varsayılan", tw: "預設", ko: "기본값", uk: "За замовчуванням", ar: "افتراضي", it: "Predefinito");
    (std::iter::once(follows.to_string()).chain(devs.iter().map(|d| d.name.clone())).collect(), at)
}

pub fn text(pid: u32) -> String {
    let (mut names, at) = choices(pid);
    match at {
        Some(i) => names.swap_remove(i),
        None => t!("Не подключено", "Not connected", ja: "未接続", pt: "Não conectado", zh: "未连接", es: "No conectado", de: "Nicht verbunden", fr: "Non connecté", tr: "Bağlı değil", tw: "未連線", ko: "연결되지 않음", uk: "Не підключено", ar: "غير متصل", it: "Non connesso").into(),
    }
}

/// Takes entry `i` of `choices`.
pub fn choose(pid: u32, i: usize) -> bool {
    match i.checked_sub(1) {
        None => set(pid, None),
        Some(k) => outputs().get(k).is_some_and(|d| set(pid, Some(&d.id))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_keeps_its_id_through_the_long_name() {
        let id = "{0.0.0.00000000}.{6a4bd4a1-0e2f-4a3c-9a55-2f1d1c6a7b10}";
        assert_eq!(short_id(&long_id(id)), Some(id));
        assert_eq!(short_id(""), None);
    }

    /// Needs a playback device of this PC (Windows refuses the one of Remote Desktop): gives it to this test program and takes it back.
    #[test]
    #[ignore]
    fn a_program_gets_a_device_and_gives_it_back() {
        crate::audio::init();
        let (pid, dev) = (std::process::id(), winrust_common::audio::devices(false).into_iter().next().expect("no playback device"));
        assert_eq!(chosen(pid), None);
        assert!(choose(pid, 1));
        assert!(chosen(pid).is_some_and(|c| c.eq_ignore_ascii_case(&dev.id)));
        assert_eq!((text(pid), offered(pid)), (dev.name, true));
        assert!(choose(pid, 0));
        assert_eq!(chosen(pid), None);
    }
}
