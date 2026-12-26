#![allow(unsafe_op_in_unsafe_fn)]
//! The three sections of the left pane — Quick access, Drives and Network: each heading folds its rows on a click.
//! The folded state lasts while the window is open (no file is written).
use super::*;
use super::nav_pins::NAV;
use std::cell::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section { Quick, Drives, Network }

thread_local! { static FOLDED: Cell<u8> = const { Cell::new(0) }; }

fn bit(s: Section) -> u8 { 1 << s as u8 }

/// Whether this window shows section `s` folded.
pub fn section_folded(s: Section) -> bool { FOLDED.get() & bit(s) != 0 }

/// Folds or unfolds section `s`; the caller lays the pane out again (`nav_refresh`).
pub fn set_section_folded(s: Section, folded: bool) {
    let b = bit(s);
    FOLDED.set(if folded { FOLDED.get() | b } else { FOLDED.get() & !b });
}

fn drives_label() -> &'static str { t!("Диски", "Drives", ar: "محركات الأقراص", ja: "ドライブ", pt: "Unidades", zh: "磁盘分区", cs: "Disky", es: "Unidades", de: "Laufwerke", fr: "Lecteurs", tr: "Sürücüler", tw: "磁碟分區", ko: "드라이브", uk: "Диски", pl: "Dyski") }
fn network_label() -> &'static str { t!("Сеть", "Network", ar: "الشبكة", ja: "ネットワーク", pt: "Rede", zh: "网络", cs: "Síť", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", ko: "네트워크", uk: "Мережа", pl: "Sieć") }

fn head(sec: Section, title: &str) -> NavItem {
    NavItem { title: title.into(), path: PathBuf::new(), glyph: "", cap: None, sec: Some(sec) }
}

fn drive_item(d: &Drive) -> NavItem {
    NavItem {
        title: d.title.clone(), path: PathBuf::from(&d.root), glyph: if d.icon == SIID_DRIVENET { "\u{E8CE}" } else { "\u{EDA2}" },
        cap: d.cap, sec: None,
    }
}

/// Paints a section heading: hover/drop tint, the hairline above it (not above the first), its title and fold chevron.
pub(crate) unsafe fn paint_heading(dc: HDC, it: &NavItem, i: usize, y: i32, right: i32, hot: i32, pin_hot: bool, f_head: HFONT, f_glyph: HFONT) {
    let drop = pin_hot && i == 0; // the Quick access heading is the drop target for pinning
    let hud = hot == i as i32;
    if drop || hud { fill(dc, rc(sc(8), y, right, y + sc(compact::cur().nav_head)), pal().hover, sc(8)); }
    if i > 0 { fill(dc, rc(sc(16), y, right - sc(8), y + sc(1).max(1)), pal().line, 0); } // hairline above each section but the first
    let ink = if drop { pal().accent } else if hud { pal().text } else { pal().dim };
    SelectObject(dc, f_head);
    text(dc, &it.title.to_uppercase(), rc(sc(18), y + sc(6), right - sc(22), y + sc(compact::cur().nav_head)), ink, DT_LEFT);
    // a chevron at the right: a click on the heading folds or unfolds its section
    SelectObject(dc, f_glyph);
    let chevron = if it.sec.is_some_and(section_folded) { "\u{E76C}" } else { "\u{E70D}" };
    text(dc, chevron, rc(right - sc(22), y + sc(6), right - sc(2), y + sc(compact::cur().nav_head)), ink, DT_CENTER);
}

pub fn nav_init(h: HWND) {
    NAVWND.set(h as isize);
    NAVPINHOT.set(false);
    let home = PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default());
    let mut v = vec![head(Section::Quick, pins::heading())];
    let mut pin_count = 0;
    if !section_folded(Section::Quick) {
        v.push(NavItem { title: t!("Главная", "Home", ar: "الرئيسية", ja: "ホーム", pt: "Início", zh: "主页", es: "Inicio", de: "Start", fr: "Accueil", tr: "Ana sayfa", tw: "首頁", ko: "홈", uk: "Головна", pl: "Strona główna").into(), path: home, glyph: "\u{E80F}", cap: None, sec: None });
        let rows = pin_rows();
        pin_count = rows.len();
        v.extend(rows);
        if let Some(p) = onedrive().filter(|_| !onedrive_hidden()) {
            v.push(NavItem { title: "OneDrive".into(), path: p, glyph: ONEDRIVE_GLYPH, cap: None, sec: None });
        }
        if recent_allowed() { v.push(NavItem { title: recent_label().into(), path: RECENT.into(), glyph: "\u{E823}", cap: None, sec: None }); }
        let favorites = labels::folders();
        if !favorites.is_empty() {
            let folded = labels::folded();
            v.push(NavItem { title: labels::favorites_label().into(), path: FAVORITES.into(), glyph: if folded { "\u{E76C}" } else { "\u{E70D}" }, cap: None, sec: None });
            if !folded { v.extend(favorites.into_iter().map(|p| NavItem { title: label(&p), path: p, glyph: FAVORITE_GLYPH, cap: None, sec: None })); }
        }
        v.push(NavItem { title: t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", pl: "Kosz").into(), path: PathBuf::from(crate::BIN), glyph: "\u{E74D}", cap: None, sec: None });
        v.push(NavItem { title: pc_label().into(), path: THIS_PC.into(), glyph: "\u{E7F4}", cap: None, sec: None });
    }
    let drives = drive_inventory();
    v.push(head(Section::Drives, drives_label()));
    if !section_folded(Section::Drives) {
        v.extend(drives.iter().filter(|d| d.icon != SIID_DRIVENET).map(drive_item));
    }
    v.push(head(Section::Network, network_label()));
    if !section_folded(Section::Network) {
        v.extend(drives.iter().filter(|d| d.icon == SIID_DRIVENET).map(drive_item));
        for d in wsl_distros() {
            v.push(NavItem { path: PathBuf::from(format!(r"\\wsl.localhost\{d}\")), title: d, glyph: "\u{E756}", cap: None, sec: None });
        }
        if !crate::sh::portable_devices().is_empty() {
            v.push(NavItem { title: crate::sh::PORTABLE.into(), path: PathBuf::from(crate::sh::PORTABLE), glyph: "\u{E8EA}", cap: None, sec: None }); // cell phone glyph
        }
        v.push(NavItem { title: t!("Подключить сетевой диск…", "Map network drive…", ar: "تعيين محرك أقراص الشبكة…", ja: "ネットワーク ドライブの割り当て…", pt: "Mapear unidade de rede…", zh: "映射网络驱动器…", es: "Conectar a unidad de red…", fr: "Connecter un lecteur réseau…", ko: "네트워크 드라이브 연결…", tw: "連線網路磁碟機…", uk: "Підключити мережевий диск…", pl: "Mapuj dysk sieciowy…").into(), path: PathBuf::from(MAPDRIVE), glyph: "\u{E710}", cap: None, sec: None });
    }
    DRIVES.set(drives);
    nav_icons::ask_again();
    PIN_COUNT.set(pin_count);
    NAV.with_borrow_mut(|n| *n = v);
}

#[cfg(test)]
mod tests {
    use super::{Section, section_folded, set_section_folded};

    #[test]
    fn sections_fold_independently() {
        set_section_folded(Section::Drives, true);
        assert!(section_folded(Section::Drives));
        assert!(!section_folded(Section::Quick) && !section_folded(Section::Network));
        set_section_folded(Section::Quick, true);
        set_section_folded(Section::Drives, false);
        assert!(section_folded(Section::Quick) && !section_folded(Section::Drives) && !section_folded(Section::Network));
        set_section_folded(Section::Network, true);
        assert!(section_folded(Section::Quick) && section_folded(Section::Network));
        set_section_folded(Section::Quick, false);
        set_section_folded(Section::Network, false);
        assert!(!section_folded(Section::Quick) && !section_folded(Section::Drives) && !section_folded(Section::Network));
    }
}
