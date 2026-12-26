//! rust-explorer: the file manager's own theme (#1426), "Theme" in the View menu. As the bar unless chosen otherwise.

use super::*;
use winrust_common::style::{self, ALL, OwnStyle};

/// Menu ids: `FIRST` as the bar, then as Windows' apps, then the styles.
pub(super) const FIRST: usize = 250;
pub(super) const LAST: usize = FIRST + 1 + ALL.len();

/// The choice, for every window of this user; no file = as the bar.
fn file() -> PathBuf { icons_marker().with_file_name("folder-style.txt") }
fn saved() -> OwnStyle { OwnStyle::parse(&fs::read_to_string(file()).unwrap_or_default()) }

/// Takes the saved choice: at the start, and when a window (this one too) broadcasts a new look.
pub(super) fn load() { style::set_own_style(saved()); }

fn choice(id: usize) -> OwnStyle {
    match id.checked_sub(FIRST) {
        Some(1) => OwnStyle::Windows,
        Some(i @ 2..) => ALL.get(i - 2).map_or(OwnStyle::Bar, |&s| OwnStyle::Fixed(s)),
        _ => OwnStyle::Bar,
    }
}

/// Adds the "Theme" submenu to menu `m`, the choice in use ticked.
pub(super) unsafe fn append(m: HMENU) {
    let now = saved();
    unsafe {
        let sub = CreatePopupMenu();
        for id in FIRST..=LAST {
            let label = match choice(id) {
                OwnStyle::Bar => t!("Как у панели", "Same as the bar", ar: "مثل الشريط", ja: "バーと同じ", pt: "Igual à barra", zh: "与任务栏相同", es: "Igual que la barra", de: "Wie die Leiste", fr: "Comme la barre", tr: "Çubukla aynı", tw: "與工作列相同", ko: "작업 표시줄과 동일", uk: "Як у панелі", pl: "Taki sam jak pasek"),
                OwnStyle::Windows => t!("Как у приложений Windows (светлая или тёмная)", "Like Windows apps (light or dark)", ar: "مثل تطبيقات Windows (فاتح أو داكن)", ja: "Windows のアプリ モードに合わせる (ライト / ダーク)", pt: "Como os aplicativos do Windows (claro ou escuro)", zh: "跟随 Windows 应用模式（浅色或深色）", es: "Como las aplicaciones de Windows (claro u oscuro)", de: "Wie Windows-Apps (hell oder dunkel)", fr: "Comme les applications Windows (clair ou sombre)", tr: "Windows uygulamaları gibi (açık veya koyu)", tw: "跟隨 Windows 應用程式模式（淺色或深色）", ko: "Windows 앱 모드에 맞춤(밝게 또는 어둡게)", uk: "Як у програм Windows (світла або темна)", pl: "Jak aplikacje Windows (jasny lub ciemny)"),
                OwnStyle::Fixed(s) => s.title(),
            };
            if id == FIRST + 2 { menu::sep(sub); }
            menu::item(sub, id, "", label, choice(id) == now);
        }
        menu::submenu(m, "\u{E790}", t!("Тема", "Theme", ar: "السمة", ja: "テーマ", pt: "Tema", zh: "主题", es: "Tema", de: "Design", fr: "Thème", tr: "Tema", tw: "佈景主題", ko: "테마", uk: "Тема", pl: "Motyw"), sub);
    }
}

/// The theme picked as menu id `id`: saved, then every window takes it on the broadcast.
pub(super) fn pick(h: HWND, id: usize) {
    let (f, own) = (file(), choice(id));
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    match fs::write(&f, own.name()) {
        Ok(()) => style::broadcast(),
        Err(e) => warn(h, &e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_one_menu_id() {
        let all: Vec<OwnStyle> = (FIRST..=LAST).map(choice).collect();
        assert_eq!(all[..2], [OwnStyle::Bar, OwnStyle::Windows]);
        assert_eq!(all[2..], ALL.map(OwnStyle::Fixed));
        assert_eq!((choice(FIRST - 1), choice(LAST + 1)), (OwnStyle::Bar, OwnStyle::Bar));
    }
}
