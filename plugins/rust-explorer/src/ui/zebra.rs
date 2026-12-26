//! rust-explorer: alternating row background colors ("Finder stripes") in Details view (#2773).

use super::*;
use std::sync::OnceLock;

const FILE: &str = "zebra-rows";
const TINT: f32 = 0.035;

static ON: AtomicBool = AtomicBool::new(false);
static INIT: OnceLock<()> = OnceLock::new();

fn dir() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("rust-explorer") }

/// Reads the persisted alternating-rows flag from `dir` (default false when absent).
pub(crate) fn load_in(dir: &Path) -> bool { dir.join(FILE).exists() }

/// Persists the alternating-rows flag inside `dir`.
pub(crate) fn set_in(dir: &Path, on: bool) {
    let p = dir.join(FILE);
    if on {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(p, "1");
    } else {
        let _ = fs::remove_file(p);
    }
}

fn ensure_loaded() { INIT.get_or_init(|| { ON.store(load_in(&dir()), Relaxed); }); }

/// Alternating row colors are switched on.
pub(crate) fn on() -> bool {
    ensure_loaded();
    ON.load(Relaxed)
}

/// Flips the alternating-rows setting, persists it, and repaints the active Details list.
pub(crate) fn toggle() {
    ensure_loaded();
    let next = !ON.fetch_xor(true, Relaxed);
    set_in(&dir(), next);
    let main = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |st| st.main_list));
    if !main.is_null() { unsafe { InvalidateRect(main, ptr::null(), 0) }; }
}

pub(crate) fn label() -> &'static str {
    t!("Чередование строк", "Alternating row colors", ja: "行の背景色を交互に変える", pt: "Cores alternadas nas linhas", zh: "交替行颜色", cs: "Střídavé barvy řádků", es: "Colores de fila alternos", de: "Abwechselnde Zeilenfarben", fr: "Couleurs de ligne alternées", tr: "Değişken satır renkleri", tw: "交替列色彩", ko: "교대 행 색상", uk: "Чергування кольорів рядків", pl: "Naprzemienne kolory wierszy")
}

/// Row background color for Details view: even rows, headers and the off state keep `base`; odd rows tint subtly
/// darker on light surfaces and subtly lighter on dark surfaces so bands stay calm yet clearly readable.
pub(crate) fn stripe_bg(base: u32, light: bool, zebra_on: bool, row_idx: usize, is_hdr: bool) -> u32 {
    if !zebra_on || is_hdr || row_idx.is_multiple_of(2) { return base; }
    let r = base & 0xFF;
    let g = (base >> 8) & 0xFF;
    let b = (base >> 16) & 0xFF;
    let luma = (r * 299 + g * 587 + b * 114) / 1000;
    let target = if (light && luma >= 40) || luma >= 160 { 0x0000_0000 } else { 0x00FF_FFFF };
    mix(base, target, TINT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripe_bg_leaves_even_header_and_disabled_rows_unchanged() {
        let dark = 0x0018_1616;
        let light = 0x00FF_FFFF;
        assert_eq!(stripe_bg(dark, false, false, 1, false), dark);
        assert_eq!(stripe_bg(light, true, false, 1, false), light);
        assert_eq!(stripe_bg(dark, false, true, 0, false), dark);
        assert_eq!(stripe_bg(dark, false, true, 2, false), dark);
        assert_eq!(stripe_bg(light, true, true, 4, false), light);
        assert_eq!(stripe_bg(dark, false, true, 1, true), dark);
        assert_eq!(stripe_bg(light, true, true, 3, true), light);
    }

    #[test]
    fn stripe_bg_is_visibly_distinct_yet_subtle_on_dark_and_light_themes() {
        let dark = 0x0018_1616; // #161618 in COLORREF
        let dark_odd = stripe_bg(dark, false, true, 1, false);
        assert_ne!(dark_odd, dark);
        assert!((dark_odd & 0xFF) > (dark & 0xFF), "dark bg odd row lifts subtly: {dark_odd:#08X}");
        assert!((dark_odd & 0xFF) - (dark & 0xFF) <= 16);

        let black = 0x0000_0000;
        let black_odd = stripe_bg(black, false, true, 1, false);
        assert_ne!(black_odd, black);
        assert!((black_odd & 0xFF) > 0);

        let light = 0x00FF_FFFF;
        let light_odd = stripe_bg(light, true, true, 1, false);
        assert_ne!(light_odd, light);
        assert!((light_odd & 0xFF) < (light & 0xFF), "light bg odd row darkens subtly: {light_odd:#08X}");
        assert!((light & 0xFF) - (light_odd & 0xFF) <= 16);

        // custom bright surface in a dark theme still contrasts by darkening
        let custom_bright = 0x00F0_F0F0;
        assert!((stripe_bg(custom_bright, false, true, 1, false) & 0xFF) < (custom_bright & 0xFF));
    }

    #[test]
    fn persistence_round_trips_in_temp_dir() {
        let tmp = std::env::temp_dir().join(format!("winrust-zebra-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(!load_in(&tmp), "defaults to off when missing");
        set_in(&tmp, true);
        assert!(load_in(&tmp));
        set_in(&tmp, false);
        assert!(!load_in(&tmp));
        let _ = fs::remove_dir_all(&tmp);
    }
}
