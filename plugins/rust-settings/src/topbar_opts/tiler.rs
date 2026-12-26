//! The bar's tiler on the Personalization page. Its choice is the first word of `%APPDATA%\topbar-tiler.txt` ("1" on);
//! the bar keeps the rest (layout, gap, places of the windows), so only that word is rewritten.
use super::*;

const FILE: &str = "topbar-tiler.txt";

fn is_on(text: &str) -> bool {
    text.split_whitespace().next() == Some("1")
}

fn flipped(text: &str) -> String {
    let rest = text.find(char::is_whitespace).map_or("\n", |i| &text[i..]);
    format!("{}{rest}", u8::from(!is_on(text)))
}

fn read() -> String {
    appdata_dir().and_then(|d| std::fs::read_to_string(d.join(FILE)).ok()).unwrap_or_default()
}

/// The number of the switch in `toggle_flag`, behind those of Start's power buttons.
pub(super) const FLAG: u8 = 97;

fn state() -> Option<bool> {
    Some(is_on(&read()))
}

pub(super) fn toggle() {
    if let Some(d) = appdata_dir() {
        let _ = std::fs::write(d.join(FILE), flipped(&read()));
    }
    reload_topbar(0);
}

pub(crate) fn row() -> Row {
    let label = t!("Тайлинг: раскладывать окна самому", "Tile windows automatically", ja: "ウィンドウを自動で並べる", pt: "Organizar janelas automaticamente", zh: "自动平铺窗口", es: "Organizar ventanas automáticamente", de: "Fenster automatisch kacheln", fr: "Disposer les fenêtres automatiquement", tr: "Pencereleri otomatik döşe", tw: "自動並排視窗", ko: "창 자동 타일링", uk: "Тайлінг: розкладати вікна самому", it: "Affianca le finestre automaticamente");
    Row::Switch(label.into(), state, Op::BarFlag(FLAG))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_other_switch_has_its_number() {
        assert!(!(super::super::START_POWER_FLAG_BASE..=96).contains(&FLAG));
        assert!(super::super::FLAGS.iter().all(|f| f.0 != FLAG as usize) && super::super::flag_state(FLAG).is_none());
    }

    #[test]
    fn off_without_a_file_and_only_the_first_word_changes() {
        assert!(!is_on(""));
        assert_eq!(flipped(""), "1\n");
        assert_eq!(flipped("1 dwindle 8 65 0\n12 3 1 0 0 9 9\n"), "0 dwindle 8 65 0\n12 3 1 0 0 9 9\n");
    }
}
