//! The quick-settings tiles that have a state of their own: Bluetooth and airplane mode (Windows.Devices.Radios), energy saver
//! (the "best power efficiency" power mode), accessibility (sticky keys, filter keys, and whether Narrator / Magnifier run).
//! Radio calls wait, so they run in a thread; the flyout reads the cached answer when it repaints.
use std::sync::atomic::{AtomicBool, AtomicI8, Ordering::Relaxed};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use winrust_common::radios::switch;
use windows_sys::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};

const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const THEME_KEYS: [&str; 2] = ["AppsUseLightTheme", "SystemUsesLightTheme"];

pub(crate) fn windows_light() -> [bool; 2] {
    THEME_KEYS.map(|key| winrust_common::reg::get_dword(PERSONALIZE, key).unwrap_or(1) != 0)
}

/// This is the system Colors switch. A mixed theme toggles according to the apps setting.
pub(crate) fn toggle_windows_theme() -> bool {
    let [apps, _] = windows_light();
    let light = !apps;
    let set = |i: usize, value: bool| winrust_common::reg::set_dword(PERSONALIZE, THEME_KEYS[i], value as u32);
    if !set(0, light) { return false; }
    if !set(1, light) {
        set(0, apps);
        return false;
    }
    crate::shared::spawn(crate::system_theme::broadcast_theme_change);
    true
}


mod radios;
mod system;
mod night_light;
mod media;
mod vpn;
mod hdr;

pub use radios::{refresh, take_radio_denied, wifi_radio, bluetooth, airplane, has_wifi, has_bluetooth, has_airplane, has_hotspot, set, set_wifi};
pub use system::{energy_saver, set_energy_saver, sticky_keys, filter_keys, set_keys, running, accessibility_on, hotspot, set_hotspot};
pub use night_light::{NIGHT_STEPS, night_strengths, night_kelvin, set_night_kelvin, night_light, set_night_light};
pub use media::{Media, wall_ms, MEDIA, media, seek};
pub(crate) use media::{preferred_session, read_media, media_matches_app};
mod source;
pub(crate) use source::open_source;
pub(crate) use hdr::{hdr_key, hdr_notice};
pub use vpn::{vpn_app, vpn_left_open, quit_vpn, vpn, has_vpn, vpn_connecting, toggle_vpn};
#[cfg(test)]
use night_light::{night_light_of, night_light_blob};
#[cfg(test)]
use vpn::{mullvad_state};
#[cfg(test)]
use radios::{wifi_available, bluetooth_available, airplane_available, hotspot_available};
#[cfg(test)]
use system::{exe_is, find_exes};

#[cfg(test)]
use media::{choose};
#[cfg(test)]
use vpn::{may_stop_mullvad, ras_up};

#[cfg(test)]
mod tests {
    #[test]
    fn media_session_matches_app_by_exe_or_aumid() {
        use super::media_matches_app;
        assert!(media_matches_app("Spotify.exe", r"C:\Users\u\AppData\Roaming\Spotify\Spotify.exe", ""));
        assert!(media_matches_app("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", ""));
        assert!(media_matches_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", r"C:\Windows\System32\ApplicationFrameHost.exe", "spotifyab.spotifymusic_zpdnekdrzrea0!spotify"));
        assert!(media_matches_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", r"C:\Program Files\Spotify\Spotify.exe", ""));
        assert!(!media_matches_app("Spotify.exe", r"C:\Users\u\AppData\Local\Programs\Microsoft VS Code\Code.exe", ""));
        assert!(!media_matches_app("", r"C:\Program Files\Spotify\Spotify.exe", ""));
    }

    #[test]
    fn prefer_playing_session_and_keep_it_when_paused() {
        use super::choose;
        assert_eq!(choose(Some(1), None, [1, 2], |s| *s == 2), Some(2));
        assert_eq!(choose(Some(1), Some(2), [2, 1], |_| true), Some(1));
        assert_eq!(choose(Some(1), Some(2), [1, 2], |_| false), Some(2));
        assert_eq!(choose(Some(1), Some(2), [1], |_| false), Some(1));
        assert_eq!(choose(None, None, [2], |_| true), Some(2));
    }

    #[test]
    fn night_light_blob_round_trip() {
        let mut off = vec![0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06, 0x10, 0x20, 0x30, 0x40, 0x50, 0x00, 0x2A, 0x2B, 0x0E, 0x10, 0x43, 0x42, 0x01, 0x00, 0xD0, 0x0A, 0x02, 0xC6, 0x14, 0x00, 0x00];
        off[18] = 0x13;
        assert_eq!(super::night_light_of(&off), Some(false));
        let on = super::night_light_blob(&off, true).unwrap();
        assert_eq!((super::night_light_of(&on), on.len(), &on[23..25], on[10]), (Some(true), off.len() + 2, &[0x10u8, 0x00][..], 0x11));
        assert!(super::night_light_blob(&on, true).is_none()); // already on
        let back = super::night_light_blob(&on, false).unwrap();
        assert_eq!((super::night_light_of(&back), back.len(), back[11]), (Some(false), off.len(), 0x20)); // the counter moved on: [10] is 0x12
        assert_eq!(back[10], 0x12);
        assert_eq!(super::night_light_of(&[0u8; 5]), None);
    }

    #[test]
    fn radio_capability_rules_hide_absent_hardware_only() {
        use super::{airplane_available, bluetooth_available, hotspot_available, wifi_available};
        // Desktop PC without Wi-Fi or Bluetooth hardware: hide all three.
        assert!(!wifi_available(Some(false), -1));
        assert!(!wifi_available(Some(false), -2));
        assert!(!bluetooth_available(-1));
        assert!(!airplane_available(-1));
        assert!(!hotspot_available(false, false, -1));
        // Laptop with Wi-Fi / Bluetooth turned off (0) or on (1): keep tiles visible.
        assert!(wifi_available(Some(true), 0));
        assert!(wifi_available(Some(true), -1));
        assert!(wifi_available(Some(false), 0)); // WlanSvc stopped, WinRT still reports Wi-Fi radio
        assert!(bluetooth_available(0));
        assert!(bluetooth_available(1));
        assert!(airplane_available(0));
        assert!(airplane_available(1));
        assert!(hotspot_available(true, false, -1));
        assert!(hotspot_available(false, true, -1));
        assert!(hotspot_available(false, false, 0));
        // Unread initial state defaults to visible so nothing flashes away before probing.
        assert!(wifi_available(None, -2));
        assert!(bluetooth_available(-2));
        assert!(airplane_available(-2));
    }

    #[test]
    fn exe_names_match_as_the_lossy_string_compare_did() {
        use super::exe_is;
        let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0, b'x' as u16]).collect() }; // past the NUL is ignored
        let old = |n: &[u16], e: &str| String::from_utf16_lossy(&n[..n.iter().position(|&c| c == 0).unwrap_or(n.len())]).eq_ignore_ascii_case(e);
        let names = [w("Narrator.exe"), w("NARRATOR.EXE"), w("narrator.ex"), w("Narrator.exe2"), w("\u{DC}n\u{EF}.exe"), w(""), vec![0xD800, b'a' as u16, 0]];
        for n in &names {
            for e in ["Narrator.exe", "narrator.EXE", "Narrator.ex", "\u{DC}n\u{EF}.exe", "\u{FC}N\u{EF}.exe", "", "\u{FFFD}a"] {
                assert_eq!(exe_is(n, e), old(n, e), "{:?} vs {e:?}", String::from_utf16_lossy(n));
            }
        }
        assert!(exe_is(&w("MAGNIFY.EXE"), "Magnify.exe"));
        assert!(!exe_is(&w("Magnify.exe"), "Magnify.exe "));
    }

    #[test]
    fn one_walk_finds_every_exe_and_stops_once_all_are_found() {
        use super::find_exes;
        let names: Vec<Vec<u16>> = ["System", "Magnify.exe", "explorer.exe", "narrator.EXE", "svchost.exe"].iter().map(|s| s.encode_utf16().collect()).collect();
        let read = std::cell::Cell::new(0);
        let walk = || names.iter().map(|n| { read.set(read.get() + 1); &n[..] });
        assert_eq!(find_exes(walk(), &["Narrator.exe", "Magnify.exe"]), 0b11);
        assert_eq!(read.replace(0), 4, "stops at the last one found, as two separate walks never could");
        assert_eq!(find_exes(walk(), &["mullvad-daemon.exe", "Magnify.exe"]), 0b10);
        assert_eq!(read.replace(0), 5, "a missing one reads everything once, not once per name");
        assert_eq!(find_exes(walk(), &["System"]), 0b1);
        assert_eq!(read.replace(0), 1);
    }

    #[test]
    fn vpn_states_are_read_from_the_clients() {
        use super::mullvad_state;
        assert_eq!(mullvad_state("Connected to se-got-wg-001 in Gothenburg, Sweden\n"), 1);
        assert_eq!(mullvad_state("Connecting to se-got-wg-001...\n"), 2);
        assert_eq!(mullvad_state("Reconnecting to se-got-wg-001...\n"), 2);
        assert_eq!(mullvad_state("Disconnected\n"), 0);
        assert_eq!(mullvad_state("Blocked: no relays\n"), 0);
    }

    #[test]
    fn mullvad_is_closed_only_once_the_tunnel_is_down_and_nothing_blocks() {
        use super::may_stop_mullvad as may;
        assert!(may("Disconnected\n", "Block traffic when the VPN is disconnected: off\n"));
        assert!(!may("Disconnected\n", "Block traffic when the VPN is disconnected: on\n"), "lockdown keeps the internet blocked");
        assert!(!may("Disconnecting...\n", "Block traffic when the VPN is disconnected: off\n"));
        assert!(!may("Blocked: no relays\n", "Block traffic when the VPN is disconnected: off\n"));
        assert!(!may("", ""), "no answer: leave it alone");
    }

    #[test]
    fn windows_vpn_connections_are_listed() {
        // nothing is connected on a test machine; the list is read (the DLL loads, the buffer is sized) without failing,
        // twice, as the tile does
        assert!(super::ras_up().iter().all(|n| !n.is_empty()));
        assert!(super::ras_up().iter().all(|n| !n.is_empty()));
    }
}
