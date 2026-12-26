//! The Security page: a "Security at a glance" card grid plus focused sub-pages backed by Security Center,
//! Defender WMI (`root\Microsoft\Windows\Defender`), DeviceGuard WMI (`root\Microsoft\Windows\DeviceGuard`),
//! `INetFwPolicy2` COM, and the registry. Documented Win32/COM/WMI/registry calls only (no shell, no `reg.exe`, no PowerShell).
//! Settings locked by Windows Tamper Protection (or without a direct API) open the matching `windowsdefender://` page.
use super::*;
use std::{
    ffi::c_void,
    rc::Rc,
    sync::{
        Mutex, OnceLock,
        atomic::AtomicBool,
    },
};

static BUSY: AtomicBool = AtomicBool::new(false);
/// The threat history; None until it is read (again).
static THREATS: Mutex<Option<Vec<Threat>>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);
/// Cached Defender status & preferences; None until read on a background thread.
static DEF: Mutex<Option<DefState>> = Mutex::new(None);
static DEF_READING: AtomicBool = AtomicBool::new(false);
/// Running Memory integrity (HVCI) state from `Win32_DeviceGuard` (fallback: initial registry state captured once).
static HVCI_RUNNING: OnceLock<Option<bool>> = OnceLock::new();
static HVCI_BOOT_FALLBACK: OnceLock<Option<bool>> = OnceLock::new();
thread_local! {
    static VIEW: std::cell::Cell<SecView> = const { std::cell::Cell::new(SecView::Home) };
    /// The cards as they were last read, for the frames of a hover or a scroll.
    static CARDS: RefCell<Option<Rc<Vec<CardInfo>>>> = const { RefCell::new(None) };
}

const NO_WINDOW: u32 = 0x0800_0000;
const DEFENDER: &str = r"SOFTWARE\Microsoft\Windows Defender";
const FW_BASE: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
const EXPLORER_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
const SYSTEM_POL: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const EDGE_SMARTSCREEN_KEY: &str = r"Software\Microsoft\Edge\SmartScreenEnabled";
const EDGE_PUA_KEY: &str = r"Software\Microsoft\Edge\SmartScreenPuaEnabled";
const EDGE_POL: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const HVCI_KEY: &str = r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
const LSA_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Lsa";
const DEFENDER_NS: &str = r"root\Microsoft\Windows\Defender";
const DEVICE_GUARD_NS: &str = r"root\Microsoft\Windows\DeviceGuard";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SecView {
    Home,
    Threats,
    Firewall,
    AppBrowser,
    Device,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardTarget {
    View(SecView),
    Uri(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Badge {
    None,
    Ok,
    Warn,
}

struct CardInfo {
    title: String,
    sub: String,
    badge: Badge,
    target: CardTarget,
}

#[derive(Debug, Clone, Default)]
struct DefState {
    available: bool,
    tamper: bool,
    realtime: Option<bool>,
    behavior: Option<bool>,
    ioav: Option<bool>,
    script: Option<bool>,
    maps: Option<u8>,    // 0 off, 1 basic, 2 advanced
    samples: Option<u8>, // 0 prompt, 1 safe, 2 never, 3 all
    pua: Option<u8>,     // 0 off, 1 on, 2 audit
    cfa: Option<u8>,     // 0 off, 1 on, 2 audit
    version: Option<String>,
    exclusions: Option<Vec<String>>,
}

#[derive(Debug, PartialEq)]
struct Threat {
    name: String,
    date: String,
    action: String,
    quarantined: bool,
    path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SecOp {
    Firewall { profile: u8, on: bool }, // 1 domain, 2 private, 4 public
    SmartScreen(bool),
    MemoryIntegrity(bool),
    MpBool { prop: &'static str, value: bool },
    MpU8 { prop: &'static str, value: u8 },
    AddExclusion(String),
    RemoveExclusion(String),
}

pub(super) fn is_home() -> bool {
    VIEW.get() == SecView::Home
}

pub(super) fn close_view() {
    VIEW.set(SecView::Home);
}

pub(super) fn page_title() -> String {
    title_of(VIEW.get())
}

const VIEWS: [SecView; 5] = [SecView::Threats, SecView::Firewall, SecView::AppBrowser, SecView::Device, SecView::History];

/// The titles of the sub-pages, for the search.
pub(super) fn view_titles() -> Vec<String> {
    VIEWS.into_iter().map(title_of).collect()
}

/// Opens the sub-page with this title (none has an empty one: the cards stay).
pub(super) fn open_view(title: &str) {
    if let Some(v) = VIEWS.into_iter().find(|&v| title_of(v) == title) {
        VIEW.set(v);
    }
}

fn title_of(view: SecView) -> String {
    match view {
        SecView::Home => t!("Безопасность", "Security at a glance", ar: "الأمان في لمحة", ja: "セキュリティの概要", pt: "Segurança em detalhes", zh: "安全概览", es: "Seguridad de un vistazo", de: "Sicherheit auf einen Blick", fr: "Sécurité en un coup d’œil", tr: "Bir bakışta güvenlik", tw: "安全性概覽", ko: "한눈에 보는 보안", uk: "Огляд безпеки", pl: "Zabezpieczenia w skrócie").into(),
        SecView::Threats => t!("Защита от вирусов и угроз", "Virus & threat protection", ar: "الحماية من الفيروسات والمخاطر", ja: "ウイルスと脅威の防止", pt: "Proteção contra vírus e ameaças", zh: "病毒和威胁防护", es: "Protección contra virus y amenazas", de: "Viren- & Bedrohungsschutz", fr: "Protection contre les virus et menaces", tr: "Virüs ve tehdit koruması", tw: "病毒與威脅防護", ko: "바이러스 및 위협 방지", uk: "Захист від вірусів і загроз", pl: "Ochrona przed wirusami i zagrożeniami").into(),
        SecView::Firewall => t!("Брандмауэр и защита сети", "Firewall & network protection", ar: "جدار الحماية وحماية الشبكة", ja: "ファイアウォールとネットワーク保護", pt: "Firewall e proteção de rede", zh: "防火墙和网络保护", es: "Firewall y protección de red", de: "Firewall & Netzwerkschutz", fr: "Pare-feu et protection réseau", tr: "Güvenlik duvarı ve ağ koruması", tw: "防火牆與網路防護", ko: "방화벽 및 네트워크 보호", uk: "Брандмауер і захист мережі", pl: "Zapora i ochrona sieci").into(),
        SecView::AppBrowser => t!("Управление приложениями и браузером", "App & browser control", ar: "التحكم في التطبيقات والمستعرض", ja: "アプリとブラウザー コントロール", pt: "Controle de aplicativos e navegador", zh: "应用和浏览器控制", es: "Control de aplicaciones y navegador", de: "App- & Browsersteuerung", fr: "Contrôle des applications et du navigateur", tr: "Uygulama ve tarayıcı denetimi", tw: "應用程式與瀏覽器控制", ko: "앱 및 브라우저 컨트롤", uk: "Керування програмами та браузером", pl: "Kontrola aplikacji i przeglądarki").into(),
        SecView::Device => t!("Безопасность устройства", "Device security", ar: "أمان الجهاز", ja: "デバイス セキュリティ", pt: "Segurança do dispositivo", zh: "设备安全性", es: "Seguridad del dispositivo", de: "Gerätesicherheit", fr: "Sécurité de l’appareil", tr: "Cihaz güvenliği", tw: "裝置安全性", ko: "장치 보안", uk: "Безпека пристрою", pl: "Zabezpieczenia urządzenia").into(),
        SecView::History => t!("Журнал защиты", "Protection history", ar: "محفوظات الحماية", ja: "保護の履歴", pt: "Histórico de proteção", zh: "保护历史记录", es: "Historial de protección", de: "Schutzverlauf", fr: "Historique de protection", tr: "Koruma geçmişi", tw: "保護歷程記錄", ko: "보호 기록", uk: "Журнал захисту", pl: "Historia ochrony").into(),
    }
}


/// The next look at the page reads Defender state and threat history again.
pub(super) fn forget() {
    *THREATS.lock().unwrap() = None;
    *DEF.lock().unwrap() = None;
}


mod cards;
mod defender;
mod icons;
mod ops;
mod paint;
mod rows;
mod status;
mod title_fit;
mod wmi;

pub(super) use cards::{all_good, card_at, card_count, card_rect, click_card, home_max_scroll, stale};
pub(super) use defender::{add_exclusion, defender, open_uri, remove_exclusion, restore, toggle, toggle_defender};
pub(super) use ops::run_cli;
pub(super) use paint::{paint_home, subtitle};
pub(super) use rows::{on_label, rows};
pub(super) use status::{edge_smartscreen_on, pua_on};

#[cfg(test)]
mod tests {
    use super::*;
    use super::cards::*;
    use super::defender::*;
    use super::ops::*;

    #[test]
    fn one_row_per_detection_with_its_latest_action() {
        let event = |id: &str, action: &str| format!("<Event xmlns='x'><EventData><Data Name='Detection ID'>{id}</Data><Data Name='Detection Time'>2026-12-10T13:31:22Z</Data><Data Name='Threat Name'>Trojan:A&amp;B</Data><Data Name='Path'>file:_C:\\x.dll</Data><Data Name='Action Name'>{action}</Data><Data Name='Action ID'>2</Data></EventData></Event>");
        let got = parse(&(event("1", "Quarantine") + &event("1", "Not Applicable") + &event("2", "Remove")));
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], Threat { name: "Trojan:A&B".into(), date: "2026-12-10".into(), action: "Quarantine".into(), quarantined: true, path: r"C:\x.dll".into() });
        assert!(parse("").is_empty());
    }

    #[test]
    fn parse_op_accepts_only_allowlisted_ops_and_ranges() {
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_op(&s(&["fw", "1", "1"])), Some(SecOp::Firewall { profile: 1, on: true }));
        assert_eq!(parse_op(&s(&["fw", "2", "0"])), Some(SecOp::Firewall { profile: 2, on: false }));
        assert_eq!(parse_op(&s(&["fw", "4", "1"])), Some(SecOp::Firewall { profile: 4, on: true }));
        assert_eq!(parse_op(&s(&["fw", "3", "1"])), None);
        assert_eq!(parse_op(&s(&["smartscreen", "0"])), Some(SecOp::SmartScreen(false)));
        assert_eq!(parse_op(&s(&["hvci", "1"])), Some(SecOp::MemoryIntegrity(true)));
        assert_eq!(parse_op(&s(&["mp-bool", "realtime", "1"])), Some(SecOp::MpBool { prop: "DisableRealtimeMonitoring", value: true }));
        assert_eq!(parse_op(&s(&["mp-bool", "unknown", "1"])), None);
        assert_eq!(parse_op(&s(&["mp-u8", "pua", "2"])), Some(SecOp::MpU8 { prop: "PUAProtection", value: 2 }));
        assert_eq!(parse_op(&s(&["mp-u8", "pua", "3"])), None);
        assert_eq!(parse_op(&s(&["mp-u8", "samples", "3"])), Some(SecOp::MpU8 { prop: "SubmitSamplesConsent", value: 3 }));
        assert_eq!(parse_op(&s(&["excl-add", r"C:\Dev Folder"])), Some(SecOp::AddExclusion(r"C:\Dev Folder".into())));
        assert_eq!(parse_op(&s(&["excl-add", ""])), None);
        assert_eq!(parse_op(&s(&["excl-rm", "bad\npath"])), None);
    }

    #[test]
    fn sec_op_round_trips_through_cli_args() {
        for op in [
            SecOp::Firewall { profile: 2, on: true },
            SecOp::SmartScreen(false),
            SecOp::MemoryIntegrity(true),
            SecOp::MpBool { prop: "DisableIOAVProtection", value: false },
            SecOp::MpU8 { prop: "EnableControlledFolderAccess", value: 1 },
            SecOp::AddExclusion(r"C:\My Projects\Build\".into()),
            SecOp::RemoveExclusion(r"C:\Temp".into()),
        ] {
            let encoded = encode_op(&op);
            assert_eq!(encoded[0], "--sec");
            assert_eq!(parse_op(&encoded[1..]), Some(op));
        }
    }

    #[test]
    fn quote_win_arg_handles_spaces_quotes_and_trailing_backslashes() {
        assert_eq!(quote_win_arg("fw"), "fw");
        assert_eq!(quote_win_arg(r"C:\Program Files\"), r#""C:\Program Files\\""#);
        assert_eq!(quote_win_arg(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn only_windowsdefender_uris_are_allowed() {
        assert!(is_defender_uri("windowsdefender://threatsettings/"));
        assert!(is_defender_uri("windowsdefender://"));
        assert!(!is_defender_uri("https://example.com"));
        assert!(!is_defender_uri("cmd.exe"));
    }

    #[test]
    fn hvci_restart_flag_clears_when_reverted() {
        // Started On: flipping Off asks for restart, flipping back On clears it.
        assert!(!hvci_needs_restart(Some(true), Some(true)));
        assert!(hvci_needs_restart(Some(false), Some(true)));
        assert!(!hvci_needs_restart(Some(true), Some(true)));
        // Started Off: flipping On asks for restart, flipping back Off clears it.
        assert!(!hvci_needs_restart(Some(false), Some(false)));
        assert!(hvci_needs_restart(Some(true), Some(false)));
        assert!(!hvci_needs_restart(Some(false), Some(false)));
        assert!(!hvci_needs_restart(None, Some(true)));
        assert!(!hvci_needs_restart(Some(true), None));
        assert!(is_hvci_running_services(&[1, 2]));
        assert!(!is_hvci_running_services(&[1]));
        assert!(!is_hvci_running_services(&[]));
    }

    #[test]
    fn recent_detections_handles_singular_and_plural() {
        let zero = recent_detections_text(0);
        let one = recent_detections_text(1);
        let two = recent_detections_text(2);
        assert_ne!(zero, one);
        assert_ne!(one, two);
        assert!(one.contains('1') && !one.contains("(s)"));
        assert!(two.contains('2') && !two.contains("(s)"));
    }

    #[test]
    fn cards_stay_in_the_content_column_and_are_hit_where_they_are_drawn() {
        for (w, cols) in [(680, 2), (940, 3), (1200, 4)] {
            for dpi in [96, 120, 144, 192] {
                let (cw, ch) = (w * dpi / 96, 620 * dpi / 96);
                let (cl, cr) = col(cw, dpi);
                let rects: Vec<RECT> = (0..8).map(|i| card_rect(i, cw, dpi, 0)).collect();
                assert_eq!(rects.iter().filter(|r| r.top == rects[0].top).count(), cols, "at {w}");
                for (i, a) in rects.iter().enumerate() {
                    assert!(a.left >= cl && a.right <= cr && a.top >= HEAD * dpi / 96 && a.bottom > a.top, "card {i} off the column at {w}, dpi {dpi}");
                    for b in &rects[i + 1..] {
                        let disjoint = a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
                        assert!(disjoint, "cards overlapped at {w}, dpi {dpi}");
                    }
                    assert_eq!(card_at(cw, dpi, 0, (a.left + a.right) / 2, (a.top + a.bottom) / 2), Some(i));
                }
                assert_eq!(card_at(cw, dpi, 0, SIDE * dpi / 96 - 4, rects[0].top + 10), None);
                assert_eq!(card_at(cw, dpi, 0, rects[0].left + 10, 40), None);
                assert_eq!(home_max_scroll(cw, ch, dpi) > 0, cols < 4);
            }
        }
    }

    #[test]
    fn edge_flag_on_respects_policy_and_user_default_value() {
        use super::status::edge_flag_on;
        assert!(!edge_flag_on(Some(0), None));
        assert!(!edge_flag_on(Some(0), Some(1)));
        assert!(!edge_flag_on(Some(0), Some(0)));
        assert!(!edge_flag_on(None, Some(0)));
        assert!(edge_flag_on(None, None));
        assert!(edge_flag_on(None, Some(1)));
        assert!(edge_flag_on(Some(1), Some(1)));
        assert!(edge_flag_on(Some(1), Some(0)));
        assert!(edge_flag_on(Some(1), None));
        assert!(edge_flag_on(Some(2), Some(0)));
    }

    #[test]
    fn hkcu_default_dword_round_trips() {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW, RegDeleteTreeW};
        struct KeyGuard(String);
        impl Drop for KeyGuard {
            fn drop(&mut self) {
                unsafe {
                    RegDeleteTreeW(HKEY_CURRENT_USER, sys::wide(&self.0).as_ptr());
                    // Remove the parent only if empty (fails harmlessly when other subkeys exist).
                    RegDeleteKeyW(HKEY_CURRENT_USER, sys::wide(r"Software\WinRust").as_ptr());
                }
            }
        }
        let key = format!(r"Software\WinRust\test-edge-smartscreen-{}", std::process::id());
        let _guard = KeyGuard(key.clone());
        assert_eq!(sys::dword(HKEY_CURRENT_USER, &key, ""), None);
        assert!(sys::set_hkcu_dword(&key, "", 0));
        assert_eq!(sys::dword(HKEY_CURRENT_USER, &key, ""), Some(0));
        assert!(sys::set_hkcu_dword(&key, "", 1));
        assert_eq!(sys::dword(HKEY_CURRENT_USER, &key, ""), Some(1));
    }
}
