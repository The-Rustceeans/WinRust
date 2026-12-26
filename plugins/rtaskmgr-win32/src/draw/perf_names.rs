//! What the Performance page calls disks and network connections.

/// Название подключения по имени адаптера: «Wi-Fi», «Ethernet», «Bluetooth» …
pub fn conn_name(adapter: &str) -> &'static str {
    let l = adapter.to_lowercase();
    if l.contains("wi-fi") || l.contains("wifi") || l.contains("wireless") || l.contains("wlan") || l.contains("802.11") {
        "Wi-Fi"
    } else if l.contains("bluetooth") {
        "Bluetooth"
    } else if l.contains("vmware") || l.contains("virtual") || l.contains("hyper-v") || l.contains("vethernet") || l.contains("vpn") || l.contains("tap-") || l.contains("tunnel") {
        t!("Виртуальный адаптер", "Virtual adapter", ja: "仮想アダプター", pt: "Adaptador virtual", zh: "虚拟适配器", es: "Adaptador virtual", de: "Virtueller Adapter", fr: "Adaptateur virtuel", tr: "Sanal bağdaştırıcı", tw: "虛擬介面卡", uk: "Віртуальний адаптер", it: "Scheda virtuale")
    } else {
        "Ethernet"
    }
}

/// "Disk 0 (C:)". A disk without a letter, of another system or not formatted, has nothing to put in the brackets.
pub(super) fn disk_title(number: u32, letters: &str) -> String {
    let mut title = tf!("Диск {} ({})", "Disk {} ({})", ja: "ディスク {} ({})", pt: "Disco {} ({})", zh: "磁盘 {}（{}）", es: "Disco {} ({})", de: "Datenträger {} ({})", fr: "Disque {} ({})", tw: "磁碟 {}（{}）", uk: "Диск {} ({})", it: "Disco {} ({})", number, letters);
    if letters.is_empty() { title.truncate(title.trim_end_matches([' ', '(', ')', '（', '）']).len()); }
    title
}

/// "Pool (H:)" across all UI languages; drops the brackets when the pool has no drive letter.
pub(super) fn pool_title(letters: &str) -> String {
    let mut title = tf!("Пул ({})", "Pool ({})", ja: "プール ({})", pt: "Pool ({})", zh: "存储池（{}）", cs: "Fond ({})", es: "Grupo ({})", de: "Pool ({})", fr: "Pool ({})", tr: "Havuz ({})", tw: "集區（{}）", ko: "풀 ({})", uk: "Пул ({})", it: "Pool ({})", letters);
    if letters.is_empty() { title.truncate(title.trim_end_matches([' ', '(', ')', '（', '）']).len()); }
    title
}
