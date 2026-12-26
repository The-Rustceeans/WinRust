//! topbar flyouts: Wi-Fi networks, the radio and brightness.
//! (split out of fly.rs; shares its items through `super::*`).

use super::*;

pub(super) fn auth_name(a: i32) -> &'static str {
    match a {
        1 => t!("Открытая", "Open", ar: "فتح", ja: "オープン", pt: "Aberta", zh: "开放", es: "Abierta", de: "Offen", fr: "Ouvert", tr: "Açık", tw: "開放", uk: "Відкрита", pl: "Otwarta"),
        2 => "WEP",
        3 => "WPA",
        4 => "WPA‑Personal",
        6 => "WPA2",
        7 => "WPA2‑Personal",
        8 => "WPA3",
        9 => "WPA3‑Personal",
        _ => t!("Защищено", "Secured", ar: "مؤمّنة", ja: "保護あり", pt: "Protegida", zh: "已加密", es: "Protegida", de: "Gesichert", fr: "Sécurisé", tr: "Güvenli", tw: "已加密", uk: "Захищено", pl: "Zabezpieczona"),
    }
}

pub(super) fn phy_name(t: i32) -> &'static str {
    match t {
        7 => "Wi‑Fi 4",
        8 => "Wi‑Fi 5",
        10 => "Wi‑Fi 6",
        11 => "Wi‑Fi 7",
        4..=6 => "802.11a/b/g",
        _ => "Wi‑Fi",
    }
}

/// Hex of an SSID's bytes, as a WLAN profile's `<SSID><hex>` wants it.
fn ssid_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

/// The row label and profile key of an SSID. Plain UTF-8 normally; an SSID that is not valid UTF-8 carries its bytes
/// in brackets, so two different networks that both decode to the same replacement character never share one row or
/// one profile name (#1338).
fn ssid_label(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => format!("{} [{}]", String::from_utf8_lossy(b), ssid_hex(b)),
    }
}


mod adapters;
mod brightness;
mod wlan;

pub(crate) use brightness::brightness_fast;
pub(in crate::fly) use adapters::{CTX_WAY, Way, ctx_w, join_with, open_ctx, row_of, same_adapter};
pub(in crate::fly) use brightness::{read_brightness, set_brightness};
pub(in crate::fly) use wlan::{with_iface, read_nets, apply_networks, start_connecting, forget, wifi_connect, wifi_join, wifi_portal_shown, wifi_rows, wifi_radio, wifi_on};
#[cfg(test)]
pub(in crate::fly) use wlan::{wifi_is_on, wifi_rows_for};
#[cfg(test)]
use wlan::join_auth;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_ssid_bytes_never_share_a_label() {
        assert_eq!(ssid_label(b"Home"), "Home");
        assert_eq!(ssid_label("café".as_bytes()), "café"); // valid UTF-8 is kept as it is
        let (a, b) = (ssid_label(&[0x41, 0xFE]), ssid_label(&[0x41, 0xFF]));
        assert_ne!(a, b, "two different SSIDs must stay two rows");
        assert!(a.starts_with('A') && b.starts_with('A'), "{a} {b}");
        assert!(a.contains("41FE") && b.contains("41FF"), "{a} {b}");
        assert_eq!(ssid_hex(&[0x41, 0xFE]), "41FE");
        assert_eq!(ssid_label(b""), "");
    }

    #[test]
    fn only_personal_networks_are_joined_from_a_password() {
        // open (no password), WPA, WPA2 and WPA3 personal build a profile themselves
        assert_eq!(join_auth(1), Some("open"));
        assert_eq!(join_auth(4), Some("WPAPSK"));
        assert_eq!(join_auth(7), Some("WPA2PSK"));
        assert_eq!(join_auth(9), Some("WPA3SAE"));
        // WEP has no passphrase, and enterprise (WPA, WPA2, WPA3, 192-bit) needs what Windows settings asks for (#1339)
        for a in [2, 3, 5, 6, 8, 10, 11, 0, -1] {
            assert_eq!(join_auth(a), None, "auth {a}");
        }
    }
}
