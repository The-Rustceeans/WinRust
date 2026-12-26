//! Bluetooth and airplane mode through Windows.Devices.Radios / Devices.Enumeration (no admin, no Settings app): the radio switch,
//! paired devices with their connection state, pairing a nearby device and removing a paired one. The WinRT calls wait, so they
//! run in a thread and leave their result in `STATE`, which the window reads on its next refresh.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use windows::{
    Devices::{
        Bluetooth::BluetoothDevice,
        Enumeration::DeviceInformation,
        Radios::{Radio, RadioKind, RadioState},
    },
    core::HSTRING,
};
use winrust_common::radios::switch;

mod device;
pub use device::{connect, disconnect, pair, unpair};

#[derive(Clone, Debug, PartialEq)]
pub struct Dev {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Default, Clone)]
pub struct State {
    pub bt: Option<bool>,        // a Bluetooth radio: on or off; None without one
    pub air: Option<bool>,       // every radio is off
    pub paired: Vec<Dev>,
    pub nearby: Vec<Dev>,
    pub scanning: bool,
    pub note: String,            // the outcome of the last pairing / removal
}

static STATE: Mutex<State> = Mutex::new(State { bt: None, air: None, paired: vec![], nearby: vec![], scanning: false, note: String::new() });
pub(super) static BUSY: AtomicBool = AtomicBool::new(false);
static PIN_SHOWN: AtomicBool = AtomicBool::new(false);

/// A device being paired waits for the PIN in the note: it stays until the pairing ends.
pub fn pin_shown() -> bool {
    PIN_SHOWN.load(Relaxed)
}

pub fn state() -> State {
    STATE.lock().map(|s| s.clone()).unwrap_or_default()
}

pub(super) fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.lock().ok().map(|mut s| f(&mut s))
}

fn radios() -> Vec<Radio> {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    Radio::GetRadiosAsync().and_then(|a| a.join()).map(|v| v.into_iter().collect()).unwrap_or_default()
}

/// Radio and device lists, read again in a thread (one at a time); `done` runs afterwards (to repaint).
pub fn refresh(done: impl FnOnce() + Send + 'static) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let rs = radios();
        let bt: Vec<_> = rs.iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth)).collect();
        let bt_on = (!bt.is_empty()).then(|| bt.iter().any(|r| r.State().is_ok_and(|s| s == RadioState::On)));
        let air = (!rs.is_empty()).then(|| rs.iter().all(|r| r.State().is_ok_and(|s| s != RadioState::On)));
        let paired = if bt_on == Some(true) { list(true) } else { vec![] };
        with(|s| (s.bt, s.air, s.paired) = (bt_on, air, paired));
        BUSY.store(false, Relaxed);
        done();
    });
}

fn list(paired: bool) -> Vec<Dev> {
    let Ok(sel) = BluetoothDevice::GetDeviceSelectorFromPairingState(paired) else { return vec![] };
    let Ok(all) = DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|a| a.join()) else { return vec![] };
    let mut out: Vec<Dev> = all
        .into_iter()
        .filter_map(|d| {
            let (id, name) = (d.Id().ok()?.to_string(), d.Name().ok()?.to_string());
            let connected = paired && BluetoothDevice::FromIdAsync(&HSTRING::from(&id)).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()).is_ok_and(|c| c.0 == 1);
            (!name.trim().is_empty()).then_some(Dev { id, name, connected })
        })
        .collect();
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// Windows answers `Ok(DeniedByUser)` and leaves the radio alone when its "let apps control device radios" privacy setting is
/// off; the switch then has to say so, or the row just stays where it was with nothing explaining it (#933).
pub(crate) fn denied_note() -> String {
    t!("Windows не разрешает приложениям управлять радио: Параметры → Конфиденциальность → Радиомодули", "Windows does not let apps control radios: Settings → Privacy → Radios", ar: "لا يسمح Windows للتطبيقات بالتحكم في أجهزة الراديو: الإعدادات → الخصوصية → أجهزة الراديو", ja: "Windows がアプリによる無線の操作を許可していません: 設定 → プライバシー → 無線", pt: "O Windows não permite que aplicativos controlem os rádios: Configurações → Privacidade → Rádios", zh: "Windows 不允许应用控制无线电：设置 → 隐私 → 无线电收发器", es: "Windows no permite que las aplicaciones controlen las radios: Configuración → Privacidad → Radios", de: "Windows lässt Apps die Funkgeräte nicht steuern: Einstellungen → Datenschutz → Funkgeräte", fr: "Windows n’autorise pas les applications à contrôler les radios : Paramètres → Confidentialité → Radios", tr: "Windows uygulamaların telsizleri denetlemesine izin vermiyor: Ayarlar → Gizlilik → Telsizler", tw: "Windows 不允許應用程式控制無線電：設定 → 隱私權 → 無線電", uk: "Windows не дозволяє програмам керувати радіомодулями: Параметри → Конфіденційність → Радіомодулі", pl: "Windows nie pozwala aplikacjom zarządzać modułami radiowymi: Ustawienia → Prywatność → Moduły radiowe").into()
}

/// Switches every radio of that kind (`None`: all radios, which is airplane mode) and re-reads the state.
pub fn set(kind: Option<RadioKind>, on: bool, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let state = if on { RadioState::On } else { RadioState::Off };
        let rs = radios();
        if switch(rs.iter().filter(|r| kind.is_none_or(|k| r.Kind().is_ok_and(|rk| rk == k))), state) == Some(false) {
            with(|s| s.note = denied_note());
        }
        BUSY.store(false, Relaxed);
        refresh(done);
    });
}

pub fn set_bluetooth(on: bool, done: impl FnOnce() + Send + 'static) {
    set(Some(RadioKind::Bluetooth), on, done);
}

pub fn set_airplane(on: bool, done: impl FnOnce() + Send + 'static) {
    // airplane mode: everything off; back from it: Wi-Fi and Bluetooth on (the radios that have a switch of their own)
    std::thread::spawn(move || {
        let state = if on { RadioState::Off } else { RadioState::On };
        let rs = radios();
        if switch(rs.iter().filter(|r| on || r.Kind().is_ok_and(|k| matches!(k, RadioKind::WiFi | RadioKind::Bluetooth))), state) == Some(false) {
            with(|s| s.note = denied_note());
        }
        BUSY.store(false, Relaxed);
        refresh(done);
    });
}

/// Looks for devices in range (it takes about ten seconds).
pub fn scan(done: impl FnOnce() + Send + 'static) {
    if with(|s| std::mem::replace(&mut s.scanning, true)) != Some(false) {
        return;
    }
    std::thread::spawn(move || {
        let found = list(false);
        with(|s| (s.nearby, s.scanning) = (found, false));
        done();
    });
}


pub fn take_note() -> Option<String> {
    with(|s| std::mem::take(&mut s.note)).filter(|n| !n.is_empty())
}
