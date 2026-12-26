//! Per-user options shared with other shell components. Only reset keys this build exposes.
use super::*;

const KEY: &str = r"HKCU\Software\WinRust\Enhancements";

pub(super) fn get(name: &str, default: u32) -> u32 {
    i18n::reg::get_dword(KEY, name).unwrap_or(default)
}

pub(super) fn put(name: &str, value: u32) {
    if !i18n::reg::set_dword(KEY, name, value) {
        unsafe {
            MessageBoxW(WIN.get(), wide(t!("Не удалось сохранить параметр", "Could not save setting", ar: "تعذّر حفظ الإعداد", tw: "無法儲存設定", fr: "Impossible d’enregistrer le réglage", de: "Einstellung konnte nicht gespeichert werden", tr: "Ayar kaydedilemedi", it: "Impossibile salvare l'impostazione")).as_ptr(),
                wide(title()).as_ptr(), MB_ICONERROR);
        }
    }
}

pub(super) fn switch(name: &'static str, label: &str, default: bool) -> Row {
    let on = get(name, u32::from(default)) != 0;
    toggle(label, on, move || put(name, u32::from(!on))).preference(name)
}

pub(super) unsafe fn reset() {
    for name in rows_extra::windows_rows().iter().filter_map(|row| row.preference) {
        i18n::reg::delete_value(KEY, name);
    }
}

#[test]
fn window_preferences_are_unique_and_searchable() {
    let rows = unsafe { rows_extra::windows_rows() };
    let mut keys = std::collections::HashSet::new();
    for row in rows.iter().filter(|row| row.preference.is_some()) {
        assert!(keys.insert(row.preference.unwrap()));
        assert!(row.live() && !row.label.is_empty());
        assert!(row_matches(&row.label, &row.hint, &row.label));
    }
    assert!(!keys.is_empty());
}
