//! Pure DNS configuration logic: presets, validation, netsh command planning, and CLI argument encoding/parsing.

use super::Adapter;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

pub(crate) use super::dns_apply::{
    adapter_choices, adapter_text, addresses_text, choose_preset, custom_prefill, preset_choices,
    preset_text, run_cli, select_adapter, selected_adapter_from, submit_custom,
};

/// One-click DNS presets shown in the Network page dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsPreset { Automatic, Cloudflare, Google, Quad9, AdGuard, Custom }

impl DnsPreset {
    pub const ALL: [DnsPreset; 6] = [
        DnsPreset::Automatic, DnsPreset::Cloudflare, DnsPreset::Google,
        DnsPreset::Quad9, DnsPreset::AdGuard, DnsPreset::Custom,
    ];
}

/// Validated DNS configuration target for a network interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DnsConfig {
    Dhcp,
    StaticV4 { primary: Ipv4Addr, secondary: Option<Ipv4Addr> },
    StaticV6 { primary: Ipv6Addr, secondary: Option<Ipv6Addr> },
}

/// Validation errors for custom DNS input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsError { InvalidAddress, MixedFamily, Duplicate, TooMany }

impl DnsError {
    pub fn message(self) -> &'static str {
        match self {
            DnsError::InvalidAddress => t!("Укажите корректные адреса IPv4 или IPv6", "Enter valid IPv4 or IPv6 addresses", ar: "أدخل عناوين IPv4 أو IPv6 صالحة", ja: "有効な IPv4 または IPv6 アドレスを入力してください", pt: "Digite endereços IPv4 ou IPv6 válidos", zh: "请输入有效的 IPv4 或 IPv6 地址", cs: "Zadejte platné adresy IPv4 nebo IPv6", es: "Escribe direcciones IPv4 o IPv6 válidas", de: "Gültige IPv4- oder IPv6-Adressen eingeben", fr: "Saisissez des adresses IPv4 ou IPv6 valides", tr: "Geçerli IPv4 veya IPv6 adresleri girin", tw: "請輸入有效的 IPv4 或 IPv6 位址", ko: "올바른 IPv4 또는 IPv6 주소를 입력하세요", uk: "Вкажіть коректні адреси IPv4 або IPv6", it: "Inserisci indirizzi IPv4 o IPv6 validi"),
            DnsError::MixedFamily => t!("Основной и запасной DNS должны быть одной версии IP", "Primary and secondary DNS must use the same IP version", ar: "يجب أن يستخدم DNS الأساسي والثانوي نفس إصدار IP", ja: "優先と代替 DNS は同じ IP バージョンにしてください", pt: "O DNS primário e secundário devem usar a mesma versão de IP", zh: "首选和备用 DNS 必须使用相同的 IP 版本", cs: "Primární a sekundární DNS musí používat stejnou verzi IP", es: "El DNS primario y secundario deben usar la misma versión de IP", de: "Primärer und sekundärer DNS müssen dieselbe IP-Version nutzen", fr: "Les DNS primaire et secondaire doivent utiliser la même version IP", tr: "Birincil ve ikincil DNS aynı IP sürümünü kullanmalıdır", tw: "主要與次要 DNS 必須使用相同的 IP 版本", ko: "기본 및 보조 DNS는 같은 IP 버전을 사용해야 합니다", uk: "Основний і запасний DNS мають використовувати одну версію IP", it: "Il DNS primario e quello secondario devono usare la stessa versione di IP"),
            DnsError::Duplicate => t!("Основной и запасной DNS не должны совпадать", "Primary and secondary DNS must be different", ar: "يجب أن يختلف DNS الأساسي عن الثانوي", ja: "優先と代替 DNS は異なるアドレスにしてください", pt: "O DNS primário e secundário devem ser diferentes", zh: "首选和备用 DNS 不能相同", cs: "Primární a sekundární DNS se musí lišit", es: "El DNS primario y secundario deben ser distintos", de: "Primärer und sekundärer DNS müssen unterschiedlich sein", fr: "Les DNS primaire et secondaire doivent être différents", tr: "Birincil ve ikincil DNS farklı olmalıdır", tw: "主要與次要 DNS 不得相同", ko: "기본 및 보조 DNS는 서로 달라야 합니다", uk: "Основний і запасний DNS не повинні збігатися", it: "Il DNS primario e quello secondario devono essere diversi"),
            DnsError::TooMany => t!("Укажите один или два адреса DNS", "Enter one or two DNS addresses", ar: "أدخل عنوان DNS واحدًا أو عنوانين", ja: "DNS アドレスは 1 つまたは 2 つ入力してください", pt: "Digite um ou dois endereços DNS", zh: "请输入一个或两个 DNS 地址", cs: "Zadejte jednu nebo dvě adresy DNS", es: "Escribe una o dos direcciones DNS", de: "Eine oder zwei DNS-Adressen eingeben", fr: "Saisissez une ou deux adresses DNS", tr: "Bir veya iki DNS adresi girin", tw: "請輸入一個或兩個 DNS 位址", ko: "DNS 주소를 1개 또는 2개 입력하세요", uk: "Вкажіть одну або дві адреси DNS", it: "Inserisci uno o due indirizzi DNS"),
        }
    }
}

/// One `netsh.exe` invocation in a planned DNS apply sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetshStep {
    pub args: Vec<String>,
    pub optional: bool,
}

fn valid_dns_ip(ip: IpAddr) -> bool {
    if ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => !v4.is_broadcast(),
        IpAddr::V6(_) => true,
    }
}

/// Windows' built-in site-local IPv6 DNS placeholders (`fec0:0:0:ffff::1..3`).
pub(super) fn is_placeholder_dns(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V6(v6) if v6.segments()[..7] == [0xfec0, 0, 0, 0xffff, 0, 0, 0])
}

/// Parses 1 or 2 validated DNS server tokens (shared by user input and elevated CLI parsing).
pub(super) fn parse_dns_tokens(tokens: &[&str]) -> Result<DnsConfig, DnsError> {
    if tokens.is_empty() {
        return Err(DnsError::InvalidAddress);
    }
    if tokens.len() > 2 {
        return Err(DnsError::TooMany);
    }
    let first = IpAddr::from_str(tokens[0]).ok().filter(|&ip| valid_dns_ip(ip)).ok_or(DnsError::InvalidAddress)?;
    let second = match tokens.get(1) {
        Some(t) => Some(IpAddr::from_str(t).ok().filter(|&ip| valid_dns_ip(ip)).ok_or(DnsError::InvalidAddress)?),
        None => None,
    };
    if second == Some(first) {
        return Err(DnsError::Duplicate);
    }
    match (first, second) {
        (IpAddr::V4(primary), None) => Ok(DnsConfig::StaticV4 { primary, secondary: None }),
        (IpAddr::V4(primary), Some(IpAddr::V4(sec))) => Ok(DnsConfig::StaticV4 { primary, secondary: Some(sec) }),
        (IpAddr::V6(primary), None) => Ok(DnsConfig::StaticV6 { primary, secondary: None }),
        (IpAddr::V6(primary), Some(IpAddr::V6(sec))) => Ok(DnsConfig::StaticV6 { primary, secondary: Some(sec) }),
        _ => Err(DnsError::MixedFamily),
    }
}

/// Parses custom DNS prompt text: empty resets to DHCP; otherwise 1 or 2 IPv4/IPv6 addresses separated by `,`, `;`, or whitespace.
pub fn parse_dns_input(input: &str) -> Result<DnsConfig, DnsError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(DnsConfig::Dhcp);
    }
    let tokens: Vec<&str> = trimmed.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|s| !s.is_empty()).collect();
    parse_dns_tokens(&tokens)
}

/// Parses a `NameServer` REG_SZ value from `Tcpip\Parameters\Interfaces\{GUID}` (comma- or space-separated).
pub fn parse_registry_nameservers(raw: &str) -> Vec<IpAddr> {
    let mut out = Vec::new();
    for tok in raw.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()) {
        if let Ok(ip) = IpAddr::from_str(tok) {
            if valid_dns_ip(ip) && !out.contains(&ip) {
                out.push(ip);
            }
        }
    }
    out
}

/// Recognizes the active DNS preset from an adapter's configured static DNS servers (empty = Automatic / DHCP).
pub fn detect_preset(static_dns: &[IpAddr]) -> DnsPreset {
    if static_dns.is_empty() {
        return DnsPreset::Automatic;
    }
    let v4: Vec<Ipv4Addr> = static_dns.iter().filter_map(|ip| match ip { IpAddr::V4(v) => Some(*v), _ => None }).collect();
    let v6: Vec<Ipv6Addr> = static_dns.iter().filter_map(|ip| match ip { IpAddr::V6(v) => Some(*v), _ => None }).collect();
    let matches_pair_v4 = |a: [u8; 4], b: [u8; 4]| v6.is_empty() && (v4 == [Ipv4Addr::from(a), Ipv4Addr::from(b)] || v4 == [Ipv4Addr::from(a)]);
    let matches_pair_v6 = |a: &str, b: &str| {
        v4.is_empty()
            && Ipv6Addr::from_str(a).ok().zip(Ipv6Addr::from_str(b).ok()).is_some_and(|(pa, pb)| v6 == [pa, pb] || v6 == [pa])
    };
    if matches_pair_v4([1, 1, 1, 1], [1, 0, 0, 1]) || matches_pair_v6("2606:4700:4700::1111", "2606:4700:4700::1001") {
        DnsPreset::Cloudflare
    } else if matches_pair_v4([8, 8, 8, 8], [8, 8, 4, 4]) || matches_pair_v6("2001:4860:4860::8888", "2001:4860:4860::8844") {
        DnsPreset::Google
    } else if matches_pair_v4([9, 9, 9, 9], [149, 112, 112, 112]) || matches_pair_v6("2620:fe::fe", "2620:fe::9") {
        DnsPreset::Quad9
    } else if matches_pair_v4([94, 140, 14, 14], [94, 140, 15, 15]) || matches_pair_v6("2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff") {
        DnsPreset::AdGuard
    } else {
        DnsPreset::Custom
    }
}

/// The target `DnsConfig` for a one-click preset (`None` for `Custom`, which opens the prompt).
pub fn preset_config(preset: DnsPreset) -> Option<DnsConfig> {
    match preset {
        DnsPreset::Automatic => Some(DnsConfig::Dhcp),
        DnsPreset::Cloudflare => Some(DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: Some(Ipv4Addr::new(1, 0, 0, 1)) }),
        DnsPreset::Google => Some(DnsConfig::StaticV4 { primary: Ipv4Addr::new(8, 8, 8, 8), secondary: Some(Ipv4Addr::new(8, 8, 4, 4)) }),
        DnsPreset::Quad9 => Some(DnsConfig::StaticV4 { primary: Ipv4Addr::new(9, 9, 9, 9), secondary: Some(Ipv4Addr::new(149, 112, 112, 112)) }),
        DnsPreset::AdGuard => Some(DnsConfig::StaticV4 { primary: Ipv4Addr::new(94, 140, 14, 14), secondary: Some(Ipv4Addr::new(94, 140, 15, 15)) }),
        DnsPreset::Custom => None,
    }
}

/// Trusted absolute path to Windows' `netsh.exe` in System32 (never bare `"netsh"` or `%SystemRoot%`).
pub fn netsh_program() -> String {
    winrust_common::launch::system_program("netsh.exe")
}

fn plan_static(family: &str, iface: &str, primary: IpAddr, secondary: Option<IpAddr>) -> Vec<NetshStep> {
    let mut steps = vec![NetshStep {
        args: vec!["interface".into(), family.into(), "set".into(), "dnsservers".into(), iface.into(), "source=static".into(), format!("address={primary}"), "register=primary".into(), "validate=no".into()],
        optional: false,
    }];
    if let Some(sec) = secondary {
        steps.push(NetshStep {
            args: vec!["interface".into(), family.into(), "add".into(), "dnsservers".into(), iface.into(), format!("address={sec}"), "index=2".into(), "validate=no".into()],
            optional: false,
        });
    }
    steps
}

/// Plans the exact `netsh.exe` argument vectors for applying `config` to numeric interface index `if_index`.
pub fn plan_netsh_commands(if_index: u32, config: &DnsConfig) -> Vec<NetshStep> {
    let iface = format!("name={if_index}");
    match *config {
        DnsConfig::Dhcp => vec![
            NetshStep { args: vec!["interface".into(), "ipv4".into(), "set".into(), "dnsservers".into(), iface.clone(), "source=dhcp".into()], optional: false },
            NetshStep { args: vec!["interface".into(), "ipv6".into(), "set".into(), "dnsservers".into(), iface, "source=dhcp".into()], optional: true },
        ],
        DnsConfig::StaticV4 { primary, secondary } => plan_static("ipv4", &iface, IpAddr::V4(primary), secondary.map(IpAddr::V4)),
        DnsConfig::StaticV6 { primary, secondary } => plan_static("ipv6", &iface, IpAddr::V6(primary), secondary.map(IpAddr::V6)),
    }
}

/// Encodes `(if_index, config)` into arguments for elevated `rust-settings.exe --set-dns ...`.
pub fn encode_cli(if_index: u32, config: &DnsConfig) -> Vec<String> {
    let mut out = vec!["--set-dns".into(), if_index.to_string()];
    match config {
        DnsConfig::Dhcp => out.push("dhcp".into()),
        DnsConfig::StaticV4 { primary, secondary } => {
            out.push(primary.to_string());
            if let Some(sec) = secondary {
                out.push(sec.to_string());
            }
        }
        DnsConfig::StaticV6 { primary, secondary } => {
            out.push(primary.to_string());
            if let Some(sec) = secondary {
                out.push(sec.to_string());
            }
        }
    }
    out
}

/// Parses elevated CLI arguments after `--set-dns`: `<if_index> dhcp` or `<if_index> <ip1> [ip2]`.
pub fn parse_cli(args: &[String]) -> Option<(u32, DnsConfig)> {
    let if_index: u32 = args.first()?.parse().ok().filter(|&i| i > 0)?;
    match &args[1..] {
        [mode] if mode == "dhcp" => Some((if_index, DnsConfig::Dhcp)),
        [ip1] => Some((if_index, parse_dns_tokens(&[ip1.as_str()]).ok()?)),
        [ip1, ip2] => Some((if_index, parse_dns_tokens(&[ip1.as_str(), ip2.as_str()]).ok()?)),
        _ => None,
    }
}

/// Picks the adapter whose DNS is being edited: explicit selection if still present, else active internet adapter, else first up, else first.
pub fn active_adapter<'a>(adapters: &'a [Adapter], selected_guid: Option<&str>) -> Option<&'a Adapter> {
    selected_guid
        .and_then(|g| adapters.iter().find(|a| a.guid == g))
        .or_else(|| adapters.iter().find(|a| a.up && a.internet == Some(true)))
        .or_else(|| adapters.iter().find(|a| a.up))
        .or_else(|| adapters.first())
}

/// Formats the current DNS addresses of `adapter` to pre-fill the Custom DNS prompt.
pub fn format_dns_input(adapter: &Adapter) -> String {
    if !adapter.static_dns.is_empty() {
        return adapter.static_dns.iter().take(2).map(ToString::to_string).collect::<Vec<_>>().join(", ");
    }
    if adapter.up {
        return adapter
            .dns
            .iter()
            .filter(|s| IpAddr::from_str(s).is_ok_and(|ip| !is_placeholder_dns(ip)))
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
    }
    String::new()
}

/// Short label shown in the `DNS server` row's picker pill.
pub fn preset_label(preset: DnsPreset) -> &'static str {
    match preset {
        DnsPreset::Automatic => t!("Автоматически (DHCP)", "Automatic (DHCP)", ar: "تلقائي (DHCP)", ja: "自動 (DHCP)", pt: "Automático (DHCP)", zh: "自动 (DHCP)", cs: "Automaticky (DHCP)", es: "Automático (DHCP)", de: "Automatisch (DHCP)", fr: "Automatique (DHCP)", tr: "Otomatik (DHCP)", tw: "自動 (DHCP)", ko: "자동 (DHCP)", uk: "Автоматично (DHCP)", it: "Automatica (DHCP)"),
        DnsPreset::Cloudflare => "Cloudflare (1.1.1.1)",
        DnsPreset::Google => "Google (8.8.8.8)",
        DnsPreset::Quad9 => "Quad9 (9.9.9.9)",
        DnsPreset::AdGuard => "AdGuard (94.140.14.14)",
        DnsPreset::Custom => t!("Свой", "Custom", ar: "مخصّص", ja: "カスタム", pt: "Personalizado", zh: "自定义", cs: "Vlastní", es: "Personalizado", de: "Benutzerdefiniert", fr: "Personnalisé", tr: "Özel", tw: "自訂", ko: "사용자 지정", uk: "Власний", it: "Personalizzato"),
    }
}

/// Labels shown inside the open `DNS server` dropdown list.
pub fn preset_choice_labels() -> Vec<String> {
    vec![
        preset_label(DnsPreset::Automatic).into(),
        "Cloudflare (1.1.1.1, 1.0.0.1)".into(),
        "Google (8.8.8.8, 8.8.4.4)".into(),
        "Quad9 (9.9.9.9, 149.112.112.112)".into(),
        "AdGuard (94.140.14.14, 94.140.15.15)".into(),
        t!("Свой…", "Custom…", ar: "مخصّص…", ja: "カスタム…", pt: "Personalizado…", zh: "自定义…", cs: "Vlastní…", es: "Personalizado…", de: "Benutzerdefiniert…", fr: "Personnalisé…", tr: "Özel…", tw: "自訂…", ko: "사용자 지정…", uk: "Власний…", it: "Personalizzato…").into(),
    ]
}

/// Hint line under `DNS server`: shows the adapter name when only one adapter is present so the target is always clear.
pub fn preset_hint(adapter: &Adapter, single_adapter: bool) -> String {
    if single_adapter {
        format!("{} · {}", adapter.name, adapter.status())
    } else {
        adapter.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_adapter(name: &str, guid: &str, up: bool, internet: Option<bool>, dns: &[&str], static_dns: &[&str]) -> Adapter {
        Adapter {
            name: name.into(), desc: String::new(), guid: guid.into(), if_index: 7, ipv6_if_index: 7,
            wifi: name == "Wi-Fi", up, speed: 1_000_000_000, ipv4: vec![], ipv6: vec![], gateway: vec![],
            dns: dns.iter().map(|s| (*s).into()).collect(),
            static_dns: static_dns.iter().map(|s| IpAddr::from_str(s).unwrap()).collect(),
            mac: String::new(), traffic: (0, 0), dhcp: true, internet,
        }
    }

    #[test]
    fn parse_dns_input_accepts_ipv4_ipv6_and_dhcp() {
        assert_eq!(parse_dns_input(""), Ok(DnsConfig::Dhcp));
        assert_eq!(parse_dns_input("   \t  "), Ok(DnsConfig::Dhcp));
        assert_eq!(
            parse_dns_input(" 1.1.1.1 "),
            Ok(DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: None })
        );
        assert_eq!(
            parse_dns_input("8.8.8.8, 8.8.4.4"),
            Ok(DnsConfig::StaticV4 { primary: Ipv4Addr::new(8, 8, 8, 8), secondary: Some(Ipv4Addr::new(8, 8, 4, 4)) })
        );
        assert_eq!(
            parse_dns_input("127.0.0.1 1.1.1.1"),
            Ok(DnsConfig::StaticV4 { primary: Ipv4Addr::new(127, 0, 0, 1), secondary: Some(Ipv4Addr::new(1, 1, 1, 1)) })
        );
        assert_eq!(
            parse_dns_input("2606:4700:4700::1111"),
            Ok(DnsConfig::StaticV6 { primary: Ipv6Addr::from_str("2606:4700:4700::1111").unwrap(), secondary: None })
        );
        assert_eq!(
            parse_dns_input("2606:4700:4700::1111, 2606:4700:4700::1001"),
            Ok(DnsConfig::StaticV6 {
                primary: Ipv6Addr::from_str("2606:4700:4700::1111").unwrap(),
                secondary: Some(Ipv6Addr::from_str("2606:4700:4700::1001").unwrap()),
            })
        );
    }

    #[test]
    fn parse_dns_input_rejects_invalid_unspecified_mixed_duplicate_and_injection() {
        assert_eq!(parse_dns_input("0.0.0.0"), Err(DnsError::InvalidAddress));
        assert_eq!(parse_dns_input("::"), Err(DnsError::InvalidAddress));
        assert_eq!(parse_dns_input("255.255.255.255"), Err(DnsError::InvalidAddress));
        assert_eq!(parse_dns_input("224.0.0.1"), Err(DnsError::InvalidAddress));
        assert_eq!(parse_dns_input(","), Err(DnsError::InvalidAddress));
        assert_eq!(parse_dns_input("not-an-ip"), Err(DnsError::InvalidAddress));
        assert!(parse_dns_input("1.1.1.1 & calc").is_err());
        assert!(parse_dns_input("1.1.1.1;calc.exe").is_err());
        assert_eq!(parse_dns_input("1.1.1.1, 2606:4700:4700::1111"), Err(DnsError::MixedFamily));
        assert_eq!(parse_dns_input("1.1.1.1, 1.1.1.1"), Err(DnsError::Duplicate));
        assert_eq!(parse_dns_input("1.1.1.1, 8.8.8.8, 9.9.9.9"), Err(DnsError::TooMany));
    }

    #[test]
    fn detect_preset_identifies_dhcp_known_providers_and_custom() {
        let ips = |xs: &[&str]| xs.iter().map(|s| IpAddr::from_str(s).unwrap()).collect::<Vec<_>>();
        assert_eq!(detect_preset(&[]), DnsPreset::Automatic);
        assert_eq!(detect_preset(&ips(&["1.1.1.1", "1.0.0.1"])), DnsPreset::Cloudflare);
        assert_eq!(detect_preset(&ips(&["1.1.1.1"])), DnsPreset::Cloudflare);
        assert_eq!(detect_preset(&ips(&["2606:4700:4700::1111", "2606:4700:4700::1001"])), DnsPreset::Cloudflare);
        assert_eq!(detect_preset(&ips(&["8.8.8.8", "8.8.4.4"])), DnsPreset::Google);
        assert_eq!(detect_preset(&ips(&["9.9.9.9", "149.112.112.112"])), DnsPreset::Quad9);
        assert_eq!(detect_preset(&ips(&["94.140.14.14", "94.140.15.15"])), DnsPreset::AdGuard);
        assert_eq!(detect_preset(&ips(&["192.168.1.53"])), DnsPreset::Custom);
        assert_eq!(detect_preset(&ips(&["1.1.1.1", "8.8.8.8"])), DnsPreset::Custom);
    }

    #[test]
    fn plan_netsh_commands_covers_dhcp_and_static_ipv4_ipv6() {
        let netsh = netsh_program();
        assert!(netsh.contains('\\') && netsh.to_ascii_lowercase().ends_with(r"\netsh.exe"), "trusted full path: {netsh}");
        assert_ne!(netsh.to_ascii_lowercase(), "netsh.exe");
        assert_ne!(netsh.to_ascii_lowercase(), "netsh");

        let dhcp = plan_netsh_commands(12, &DnsConfig::Dhcp);
        assert_eq!(dhcp.len(), 2);
        assert_eq!(dhcp[0], NetshStep { args: vec!["interface".into(), "ipv4".into(), "set".into(), "dnsservers".into(), "name=12".into(), "source=dhcp".into()], optional: false });
        assert_eq!(dhcp[1], NetshStep { args: vec!["interface".into(), "ipv6".into(), "set".into(), "dnsservers".into(), "name=12".into(), "source=dhcp".into()], optional: true });

        let v4_one = plan_netsh_commands(5, &DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: None });
        assert_eq!(v4_one.len(), 1);
        assert_eq!(v4_one[0].args, ["interface", "ipv4", "set", "dnsservers", "name=5", "source=static", "address=1.1.1.1", "register=primary", "validate=no"]);

        let v4_two = plan_netsh_commands(5, &DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: Some(Ipv4Addr::new(1, 0, 0, 1)) });
        assert_eq!(v4_two.len(), 2);
        assert_eq!(v4_two[1].args, ["interface", "ipv4", "add", "dnsservers", "name=5", "address=1.0.0.1", "index=2", "validate=no"]);

        let v6_two = plan_netsh_commands(9, &DnsConfig::StaticV6 {
            primary: Ipv6Addr::from_str("2606:4700:4700::1111").unwrap(),
            secondary: Some(Ipv6Addr::from_str("2606:4700:4700::1001").unwrap()),
        });
        assert_eq!(v6_two.len(), 2);
        assert_eq!(v6_two[0].args, ["interface", "ipv6", "set", "dnsservers", "name=9", "source=static", "address=2606:4700:4700::1111", "register=primary", "validate=no"]);
        assert_eq!(v6_two[1].args, ["interface", "ipv6", "add", "dnsservers", "name=9", "address=2606:4700:4700::1001", "index=2", "validate=no"]);
    }

    #[test]
    fn cli_encoding_round_trips_and_rejects_bad_args() {
        for (idx, cfg) in [
            (7, DnsConfig::Dhcp),
            (12, DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: None }),
            (12, DnsConfig::StaticV4 { primary: Ipv4Addr::new(1, 1, 1, 1), secondary: Some(Ipv4Addr::new(1, 0, 0, 1)) }),
            (3, DnsConfig::StaticV6 { primary: Ipv6Addr::from_str("2606:4700:4700::1111").unwrap(), secondary: None }),
        ] {
            let encoded = encode_cli(idx, &cfg);
            assert_eq!(encoded[0], "--set-dns");
            assert_eq!(parse_cli(&encoded[1..]), Some((idx, cfg)));
        }
        let s = |xs: &[&str]| xs.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        assert_eq!(parse_cli(&s(&[])), None);
        assert_eq!(parse_cli(&s(&["0", "dhcp"])), None);
        assert_eq!(parse_cli(&s(&["abc", "dhcp"])), None);
        assert_eq!(parse_cli(&s(&["12", "dhcp", "extra"])), None);
        assert_eq!(parse_cli(&s(&["12", "0.0.0.0"])), None);
        assert_eq!(parse_cli(&s(&["12", "1.1.1.1 & calc"])), None);
        assert_eq!(parse_cli(&s(&["12", "1.1.1.1", "2606:4700:4700::1111"])), None);
        assert_eq!(parse_cli(&s(&["12", "1.1.1.1", "1.1.1.1"])), None);
        assert_eq!(parse_cli(&s(&["12", "1.1.1.1", "1.0.0.1", "8.8.8.8"])), None);
    }

    #[test]
    fn active_adapter_prefers_selection_then_internet_then_up() {
        let down = mk_adapter("Ethernet", "{1}", false, None, &[], &[]);
        let lan = mk_adapter("Ethernet 2", "{2}", true, Some(false), &["192.168.1.1"], &[]);
        let wifi = mk_adapter("Wi-Fi", "{3}", true, Some(true), &["1.1.1.1"], &["1.1.1.1"]);
        let list = [down, lan, wifi];
        assert_eq!(active_adapter(&list, None).map(|a| a.guid.as_str()), Some("{3}"));
        assert_eq!(active_adapter(&list, Some("{2}")).map(|a| a.guid.as_str()), Some("{2}"));
        assert_eq!(active_adapter(&list, Some("{missing}")).map(|a| a.guid.as_str()), Some("{3}"));
        assert_eq!(format_dns_input(&list[2]), "1.1.1.1");
        assert_eq!(format_dns_input(&list[1]), "192.168.1.1");
        assert_eq!(format_dns_input(&list[0]), "");
    }

    #[test]
    fn registry_nameservers_parse_commas_and_spaces_and_filter_placeholders() {
        let parsed = parse_registry_nameservers("1.1.1.1, 1.0.0.1 1.1.1.1 0.0.0.0 bad");
        assert_eq!(parsed, vec![IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1))]);
        let placeholder = mk_adapter("Wi-Fi", "{4}", true, Some(true), &["fec0:0:0:ffff::1", "192.168.8.1"], &[]);
        assert_eq!(format_dns_input(&placeholder), "192.168.8.1");
        assert_eq!(preset_hint(&placeholder, true), "Wi-Fi · Интернет");
        assert_eq!(preset_hint(&placeholder, false), "Интернет");
    }

    #[test]
    fn preset_configs_round_trip_with_detect_preset() {
        for preset in DnsPreset::ALL {
            match preset_config(preset) {
                Some(DnsConfig::Dhcp) => assert_eq!(detect_preset(&[]), preset),
                Some(DnsConfig::StaticV4 { primary, secondary }) => {
                    let ips: Vec<IpAddr> = std::iter::once(IpAddr::V4(primary)).chain(secondary.map(IpAddr::V4)).collect();
                    assert_eq!(detect_preset(&ips), preset);
                }
                Some(DnsConfig::StaticV6 { primary, secondary }) => {
                    let ips: Vec<IpAddr> = std::iter::once(IpAddr::V6(primary)).chain(secondary.map(IpAddr::V6)).collect();
                    assert_eq!(detect_preset(&ips), preset);
                }
                None => assert_eq!(preset, DnsPreset::Custom),
            }
        }
        assert_eq!(preset_choice_labels().len(), DnsPreset::ALL.len());
    }
}
