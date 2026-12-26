//! Wi-Fi through the documented WLAN API (wlanapi.dll): visible networks of the first adapter, connect (a new network gets a
//! profile built here from the password typed in the window; Windows keeps it, encrypted, like its own page does), disconnect,
//! forget, radio on/off (Windows.Devices.Radios, which needs no admin). Events (scan done, connection result) come as messages.
//! Every Wi-Fi adapter is used (a network is listed once, with the adapter that sees it best). 802.1X networks (WPA/WPA2-Enterprise,
//! PEAP with MSCHAPv2: user name and password) get a profile with the credentials stored for the user.
// shortcut: PEAP-MSCHAPv2 only; EAP-TLS (certificates) is not offered. The server certificate is checked against the trusted roots.
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::{
    Win32::{Foundation::*, NetworkManagement::WiFi::*, UI::WindowsAndMessaging::PostMessageW},
    core::GUID,
};

/// The message a WLAN event posts to the window: wParam = the ACM notification code.
/// For `wlan_notification_acm_connection_complete` lParam is a `Box<(u32 reason, String profile)>` the window takes back.
mod profile;
pub use profile::{add_and_connect, add_eap_and_connect, saved};

pub const WM_WIFI: u32 = 0x8000 + 1; // WM_APP + 1

/// What a profile for the network needs (from the auth/cipher it announces). None in `Net::sec`: 802.1X, left to Windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sec {
    Open,
    Owe, // "enhanced open": encrypted, no password
    Wep { shared: bool },
    Wpa { tkip: bool },
    Wpa2 { tkip: bool },
    Wpa3,
}

impl Sec {
    fn of(secured: bool, auth: i32, cipher: i32) -> Option<Sec> {
        let tkip = cipher == DOT11_CIPHER_ALGO_TKIP;
        let wep = matches!(cipher, DOT11_CIPHER_ALGO_WEP | DOT11_CIPHER_ALGO_WEP40 | DOT11_CIPHER_ALGO_WEP104);
        Some(match auth {
            DOT11_AUTH_ALGO_80211_OPEN if !secured => Sec::Open,
            DOT11_AUTH_ALGO_80211_OPEN if wep => Sec::Wep { shared: false },
            DOT11_AUTH_ALGO_80211_SHARED_KEY => Sec::Wep { shared: true },
            DOT11_AUTH_ALGO_OWE => Sec::Owe,
            DOT11_AUTH_ALGO_WPA_PSK => Sec::Wpa { tkip },
            DOT11_AUTH_ALGO_RSNA_PSK => Sec::Wpa2 { tkip },
            DOT11_AUTH_ALGO_WPA3_SAE => Sec::Wpa3,
            _ => return None,
        })
    }

    pub fn needs_key(self) -> bool {
        !matches!(self, Sec::Open | Sec::Owe)
    }
}

#[derive(Clone)]
pub struct Net {
    pub ssid: String,
    pub raw: Vec<u8>, // the SSID's bytes: the name may not be UTF-8
    pub quality: u32, // 0..=100
    pub connected: bool,
    pub profile: Option<String>, // saved profile name: these connect with one click
    pub sec: Option<Sec>,
    pub eap: Option<&'static str>, // 802.1X: the authentication the profile names ("WPA2", "WPA")
    pub iface: GUID,               // the adapter that sees it
}

pub fn same_iface(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// The enterprise authentication a network announces, when this window can sign in to it.
fn eap_of(secured: bool, auth: i32) -> Option<&'static str> {
    match auth {
        DOT11_AUTH_ALGO_RSNA if secured => Some("WPA2"),
        DOT11_AUTH_ALGO_WPA if secured => Some("WPA"),
        _ => None,
    }
}

pub(super) struct Client(pub(super) HANDLE);
impl Drop for Client { fn drop(&mut self) { unsafe { WlanCloseHandle(self.0, null()) }; } }

/// A WLAN handle and the GUIDs of all Wi-Fi adapters (None without any).
pub(super) fn open_all() -> Option<(Client, Vec<GUID>)> {
    let (mut ver, mut h) = (0u32, null_mut());
    if !winrust_common::wlan_api() || unsafe { WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut ver, &mut h) } != 0 {
        return None;
    }
    let c = Client(h);
    let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    if unsafe { WlanEnumInterfaces(h, null(), &mut list) } != 0 || list.is_null() {
        return None;
    }
    let guids: Vec<GUID> = unsafe { std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize).iter().map(|i| i.InterfaceGuid).collect() };
    unsafe { WlanFreeMemory(list as _) };
    (!guids.is_empty()).then_some((c, guids))
}

fn utf16(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// One entry per SSID: Windows lists a saved network twice (with and without its profile), so the entries are merged
/// (strongest signal, the profile, the connected flag); the connected one first, then by signal.
fn tidy(v: Vec<Net>) -> Vec<Net> {
    let mut out: Vec<Net> = vec![];
    for n in v.into_iter().filter(|n| !n.raw.is_empty()) {
        match out.iter_mut().find(|o| o.raw == n.raw) {
            Some(o) => {
                // the adapter that is connected, else the one that has the profile (each keeps its own), else the better signal
                if n.connected || (!o.connected && (n.profile.is_some(), n.quality) > (o.profile.is_some(), o.quality)) {
                    o.iface = n.iface;
                    o.profile = n.profile.clone().or(o.profile.take());
                }
                o.quality = o.quality.max(n.quality);
                o.connected |= n.connected;
                if o.profile.is_none() {
                    o.profile = n.profile;
                }
            }
            None => out.push(n),
        }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.quality.cmp(&a.quality)));
    out
}

static SCANNING: AtomicBool = AtomicBool::new(false);

struct ScanGuard(&'static AtomicBool);
impl Drop for ScanGuard { fn drop(&mut self) { self.0.store(false, Ordering::Release); } }

fn try_start_scan_with(flag: &'static AtomicBool, spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> bool, run: impl FnOnce() + Send + 'static) -> bool {
    if flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() { return false; }
    let ok = spawn(Box::new(move || { let _guard = ScanGuard(flag); run(); }));
    if !ok { flag.store(false, Ordering::Release); }
    ok
}

fn try_start_scan(flag: &'static AtomicBool, run: impl FnOnce() + Send + 'static) -> bool {
    try_start_scan_with(flag, |job| std::thread::Builder::new().name("wifi-scan".into()).spawn(job).is_ok(), run)
}

/// Asks the adapter for a fresh scan on a background thread; the result comes later as
/// `wlan_notification_acm_scan_complete`. Single-flight so stalled drivers cannot pile up threads or
/// freeze the UI thread. Not on every refresh: a scan makes a connected adapter leave its channel for a moment (ping spikes).
pub fn scan() {
    let _ = try_start_scan(&SCANNING, || {
        if let Some((c, guids)) = open_all() {
            for g in guids {
                unsafe { WlanScan(c.0, &g, null(), null(), null()) };
            }
        }
    });
}

/// Windows 11 24H2 hides the networks while location access is off for desktop apps (#279).
pub static DENIED: AtomicBool = AtomicBool::new(false);

fn merge_denied(prev: bool, err: u32) -> bool {
    prev || err == ERROR_ACCESS_DENIED
}

/// Visible networks from the last scan. Empty without a Wi-Fi adapter or with the radio off.
pub fn list() -> Vec<Net> {
    let Some((c, guids)) = open_all() else { return vec![] };
    let mut out = vec![];
    let mut denied = false;
    for guid in guids {
        let mut nl: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
        let err = unsafe { WlanGetAvailableNetworkList(c.0, &guid, 0, null(), &mut nl) };
        denied = merge_denied(denied, err);
        if err != 0 || nl.is_null() {
            continue;
        }
        let items = unsafe { std::slice::from_raw_parts((*nl).Network.as_ptr(), (*nl).dwNumberOfItems as usize) };
        out.extend(items.iter().filter(|n| n.dot11BssType == dot11_BSS_type_infrastructure).map(|n| {
            let raw = n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)].to_vec();
            Net {
                ssid: String::from_utf8_lossy(&raw).into_owned(),
                raw,
                quality: n.wlanSignalQuality,
                connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                profile: (n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0).then(|| utf16(&n.strProfileName)),
                sec: Sec::of(n.bSecurityEnabled != 0, n.dot11DefaultAuthAlgorithm, n.dot11DefaultCipherAlgorithm),
                eap: eap_of(n.bSecurityEnabled != 0, n.dot11DefaultAuthAlgorithm),
                iface: guid,
            }
        }));
        unsafe { WlanFreeMemory(nl as _) };
    }
    DENIED.store(denied, Ordering::Relaxed);
    tidy(out)
}

/// (software switch on, hardware switch on) of the adapter's radio; None without a Wi-Fi adapter.
pub fn radio() -> Option<(bool, bool)> {
    let (c, guids) = open_all()?;
    let (mut soft, mut hard, mut any) = (false, true, false);
    for guid in guids {
        let (mut n, mut p, mut ty) = (0u32, null_mut(), 0);
        if unsafe { WlanQueryInterface(c.0, &guid, wlan_intf_opcode_radio_state, null(), &mut n, &mut p, &mut ty) } != 0 || p.is_null() {
            continue;
        }
        let st = unsafe { &*(p as *const WLAN_RADIO_STATE) };
        let phys = &st.PhyRadioState[..(st.dwNumberOfPhys as usize).min(64)];
        soft |= phys.iter().any(|x| x.dot11SoftwareRadioState == dot11_radio_state_on);
        hard &= phys.iter().all(|x| x.dot11HardwareRadioState == dot11_radio_state_on);
        any = true;
        unsafe { WlanFreeMemory(p) };
    }
    any.then_some((soft, hard))
}

/// Turns the Wi-Fi radio on or off, in a thread (the WinRT call waits). The window sees the change on its next refresh.
pub fn set_radio(on: bool) {
    std::thread::spawn(move || {
        use windows::Devices::Radios::{Radio, RadioKind, RadioState};
        let state = if on { RadioState::On } else { RadioState::Off };
        let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
        let Ok(radios) = Radio::GetRadiosAsync().and_then(|a| a.join()) else { return };
        let wifi: Vec<Radio> = radios.into_iter().filter(|r| r.Kind().is_ok_and(|k| k == RadioKind::WiFi)).collect();
        if winrust_common::radios::switch(&wifi, state) == Some(false) {
            crate::note(crate::bt::denied_note());
        }
    });
}

/// Starts the connection to a saved profile (the result comes as `wlan_notification_acm_connection_complete`).
pub fn connect(profile: &str, guid: &GUID) -> bool {
    let Some((c, _)) = open_all() else { return false };
    let name = wide(profile);
    let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: name.as_ptr(), pDot11Ssid: null_mut(), pDesiredBssidList: null_mut(), dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0 };
    unsafe { WlanConnect(c.0, guid, &p, null()) == 0 }
}

/// Drops the network of one adapter; another adapter keeps its own.
pub fn disconnect(iface: &GUID) -> bool {
    open_all().is_some_and(|(c, _)| unsafe { WlanDisconnect(c.0, iface, null()) == 0 })
}

/// Deletes a saved profile (Windows forgets the password; a connected network drops).
pub fn forget(profile: &str) -> bool {
    open_all().is_some_and(|(c, guids)| guids.iter().fold(false, |any, g| unsafe { WlanDeleteProfile(c.0, g, wide(profile).as_ptr(), null()) == 0 } || any))
}

/// Windows' own (localized) text for a WLAN reason code.
pub fn reason_text(code: u32) -> String {
    let mut buf = [0u16; 512];
    if winrust_common::wlan_api() && unsafe { WlanReasonCodeToString(code, buf.len() as u32, buf.as_mut_ptr(), null()) } == 0 {
        let s = utf16(&buf);
        if !s.is_empty() {
            return s;
        }
    }
    tf!("код {}", "code {}", ar: "الرمز {}", ja: "コード {}", pt: "código {}", zh: "代码 {}", es: "código {}", de: "Code {}", tr: "kod {}", tw: "代碼 {}", uk: "код {}", fr: "code {}", de: "Code {}", tr: "kod {}", it: "codice {}", code)
}

unsafe extern "system" fn on_event(d: *mut L2_NOTIFICATION_DATA, ctx: *mut core::ffi::c_void) {
    let d = unsafe { &*d };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM {
        return;
    }
    let code = d.NotificationCode as i32;
    let lp = if code == wlan_notification_acm_connection_complete && !d.pData.is_null() && d.dwDataSize as usize >= size_of::<WLAN_CONNECTION_NOTIFICATION_DATA>() {
        let c = unsafe { &*(d.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA) };
        Box::into_raw(Box::new((c.wlanReasonCode, utf16(&c.strProfileName)))) as isize
    } else if [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail, wlan_notification_acm_disconnected, wlan_notification_acm_interface_arrival, wlan_notification_acm_interface_removal].contains(&code) {
        0
    } else {
        return;
    };
    if unsafe { PostMessageW(ctx as HWND, WM_WIFI, code as usize, lp) } == 0 && lp != 0 {
        drop(unsafe { Box::from_raw(lp as *mut (u32, String)) }); // the window is gone
    }
}

/// Sends the window WLAN events for as long as the process lives (the handle is kept open on purpose).
pub fn watch(hwnd: HWND) {
    let (mut ver, mut h) = (0u32, null_mut());
    if winrust_common::wlan_api() && unsafe { WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut ver, &mut h) } == 0 {
        unsafe { WlanRegisterNotification(h, WLAN_NOTIFICATION_SOURCE_ACM, 1, Some(on_event), hwnd as _, null(), null_mut()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::profile::{eap_profile_xml, eap_user_xml, profile_xml};

    fn n(s: &str, q: u32, c: bool, p: Option<&str>) -> Net {
        Net { ssid: s.into(), raw: s.as_bytes().to_vec(), quality: q, connected: c, profile: p.map(Into::into), sec: Some(Sec::Wpa2 { tkip: false }), eap: None, iface: unsafe { std::mem::zeroed() } }
    }

    #[test]
    fn duplicates_merge_and_the_connected_goes_first() {
        let v = tidy(vec![n("a", 40, false, Some("a")), n("a", 90, false, None), n("", 99, false, None), n("b", 20, true, Some("b")), n("b", 20, false, None), n("c", 60, false, None)]);
        let got: Vec<_> = v.iter().map(|x| (x.ssid.as_str(), x.quality, x.connected, x.profile.is_some())).collect();
        // "a" keeps its saved profile although the stronger entry had none
        assert_eq!(got, [("b", 20, true, true), ("a", 90, false, true), ("c", 60, false, false)]);
    }

    #[test]
    fn the_eap_documents_carry_escaped_credentials_and_split_the_domain() {
        let u = eap_user_xml("CORP\\ann<", "p&w");
        assert!(u.contains("<MsChapV2:Username>ann&lt;</MsChapV2:Username>") && u.contains("<MsChapV2:LogonDomain>CORP</MsChapV2:LogonDomain>") && u.contains("<MsChapV2:Password>p&amp;w</MsChapV2:Password>"));
        assert!(eap_user_xml("bob", "x").contains("<MsChapV2:LogonDomain></MsChapV2:LogonDomain>"));
        let p = eap_profile_xml("corp", b"corp", "WPA2", false);
        assert!(p.contains("<useOneX>true</useOneX>") && p.contains("<authentication>WPA2</authentication>") && p.contains("<hex>636F7270</hex>"));
        assert_eq!(eap_of(true, DOT11_AUTH_ALGO_RSNA), Some("WPA2"));
        assert_eq!(eap_of(true, DOT11_AUTH_ALGO_RSNA_PSK), None);
    }

    #[test]
    fn security_is_read_from_auth_and_cipher() {
        assert_eq!(Sec::of(false, DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_NONE), Some(Sec::Open));
        assert_eq!(Sec::of(true, DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_WEP), Some(Sec::Wep { shared: false }));
        assert_eq!(Sec::of(true, DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP), Some(Sec::Wpa2 { tkip: false }));
        assert_eq!(Sec::of(true, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_CIPHER_ALGO_CCMP), Some(Sec::Wpa3));
        assert_eq!(Sec::of(true, DOT11_AUTH_ALGO_RSNA, DOT11_CIPHER_ALGO_CCMP), None); // enterprise
    }

    #[test]
    fn keys_are_checked_before_windows_sees_them() {
        let w = Sec::Wpa2 { tkip: false };
        assert_eq!(w.key_type("1234567"), Err("Пароль: от 8 до 63 символов".into()));
        assert_eq!(w.key_type("12345678"), Ok("passPhrase"));
        assert_eq!(w.key_type(&"a".repeat(64)), Ok("networkKey"));
        assert!(w.key_type(&"z".repeat(64)).is_err());
        assert!(Sec::Wpa3.key_type(&"a".repeat(64)).is_err());
        assert_eq!(Sec::Wep { shared: false }.key_type("abcde"), Ok("networkKey"));
        assert!(Sec::Wep { shared: false }.key_type("abcdef").is_err());
        assert_eq!(Sec::Open.key_type(""), Ok(""));
    }

    #[test]
    fn profile_escapes_text_and_carries_the_ssid_as_hex() {
        let x = profile_xml("a<b", b"a<b", Sec::Wpa2 { tkip: false }, "p&ss</keyMaterial>", "passPhrase", true);
        assert!(x.contains("<hex>613C62</hex><name>a&lt;b</name>"));
        assert!(x.contains("<keyMaterial>p&amp;ss&lt;/keyMaterial&gt;</keyMaterial>"));
        assert!(x.contains("<nonBroadcast>true</nonBroadcast>") && x.contains("<authentication>WPA2PSK</authentication><encryption>AES</encryption>"));
        let o = profile_xml("open", b"open", Sec::Open, "", "", false);
        assert!(!o.contains("sharedKey") && !o.contains("nonBroadcast") && o.contains("<encryption>none</encryption>"));
    }

    #[test]
    fn access_denied_on_any_adapter_is_preserved() {
        assert!(!merge_denied(false, 0));
        assert!(merge_denied(false, ERROR_ACCESS_DENIED));
        assert!(merge_denied(true, 0));
        assert!(merge_denied(true, 1168));
    }

    #[test]
    fn single_flight_scan_blocks_concurrent_and_resets_after_completion() {
        use std::sync::{Arc, mpsc};
        use std::time::{Duration, Instant};

        static BUSY: AtomicBool = AtomicBool::new(false);
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();

        assert!(try_start_scan(&BUSY, move || {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        }));
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(BUSY.load(Ordering::Acquire));

        let second_ran = Arc::new(AtomicBool::new(false));
        let second_ran_bg = second_ran.clone();
        assert!(!try_start_scan(&BUSY, move || second_ran_bg.store(true, Ordering::SeqCst)));
        assert!(!second_ran.load(Ordering::SeqCst));

        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while BUSY.load(Ordering::Acquire) {
            assert!(Instant::now() < deadline, "SCANNING flag did not reset");
            std::thread::yield_now();
        }

        let (done_tx, done_rx) = mpsc::channel();
        assert!(try_start_scan(&BUSY, move || done_tx.send(()).unwrap()));
        done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while BUSY.load(Ordering::Acquire) {
            assert!(Instant::now() < deadline, "SCANNING flag did not reset after second scan");
            std::thread::yield_now();
        }
    }

    #[test]
    fn single_flight_scan_resets_on_spawn_failure_and_panic() {
        use std::sync::Arc;

        static BUSY: AtomicBool = AtomicBool::new(false);
        let ran = Arc::new(AtomicBool::new(false));
        let ran_bg = ran.clone();
        assert!(!try_start_scan_with(&BUSY, |_| false, move || ran_bg.store(true, Ordering::SeqCst)));
        assert!(!BUSY.load(Ordering::Acquire));
        assert!(!ran.load(Ordering::SeqCst));

        let panicked = std::panic::catch_unwind(|| {
            try_start_scan_with(&BUSY, |job| { job(); true }, || panic!("boom"))
        });
        assert!(panicked.is_err());
        assert!(!BUSY.load(Ordering::Acquire));

        let ran_after = Arc::new(AtomicBool::new(false));
        let ran_after_bg = ran_after.clone();
        assert!(try_start_scan_with(&BUSY, |job| { job(); true }, move || ran_after_bg.store(true, Ordering::SeqCst)));
        assert!(ran_after.load(Ordering::SeqCst));
        assert!(!BUSY.load(Ordering::Acquire));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore] // prints this machine's Wi-Fi: cargo test -p rust-settings live -- --ignored --nocapture
    fn print_wifi() {
        println!("radio: {:?}", radio());
        for n in list() {
            println!("{} q={} connected={} profile={:?} sec={:?} eap={:?}", n.ssid, n.quality, n.connected, n.profile, n.sec, n.eap);
        }
    }
}
