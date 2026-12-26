//! rust-explorer: "Select" in the folder's menu: everything, nothing, or what is not selected yet.

use super::*;

/// Menu ids.
pub(super) const ALL: usize = 67;
pub(super) const NONE: usize = 68;
pub(super) const INVERT: usize = 69;

/// Adds the submenu to menu `m`. What would change nothing is grey.
pub(super) unsafe fn append(m: HMENU) {
    let list = ST.with_borrow(|st| st.list);
    let any = ST.with_borrow(|st| st.rows.iter().any(|r| !r.hdr));
    let selected = put(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    let rows = [
        (ALL, any, "\u{E8B3}", format!("{}\tCtrl+A", t!("Выделить все", "Select all", ar: "تحديد الكل", ja: "すべて選択", pt: "Selecionar tudo", zh: "全选", cs: "Vybrat vše", es: "Seleccionar todo", de: "Alles auswählen", fr: "Sélectionner tout", tr: "Tümünü seç", tw: "全選", ko: "모두 선택", uk: "Виділити все"))),
        (NONE, selected, "\u{E8E6}", t!("Снять выделение", "Select none", ar: "إلغاء التحديد", ja: "選択解除", pt: "Limpar seleção", zh: "全部取消", cs: "Zrušit výběr", es: "No seleccionar nada", de: "Nichts auswählen", fr: "Ne rien sélectionner", tr: "Hiçbirini seçme", tw: "全部不選", ko: "선택 안 함", uk: "Зняти виділення").to_string()),
        (INVERT, any, "\u{E8AB}", t!("Обратить выделение", "Invert selection", ar: "عكس التحديد", ja: "選択の切り替え", pt: "Inverter seleção", zh: "反向选择", cs: "Invertovat výběr", es: "Invertir selección", de: "Auswahl umkehren", fr: "Inverser la sélection", tr: "Seçimi ters çevir", tw: "反向選擇", ko: "선택 영역 반전", uk: "Обернути виділення").to_string()),
    ];
    unsafe {
        let sub = CreatePopupMenu();
        for (id, live, glyph, label) in rows {
            if live { menu::item(sub, id, glyph, &label, false) } else { menu::item_off(sub, id, glyph, &label) }
        }
        menu::submenu(m, "\u{E762}", t!("Выделение", "Select", ar: "تحديد", ja: "選択", pt: "Selecionar", zh: "选择", cs: "Vybrat", es: "Seleccionar", de: "Auswählen", fr: "Sélection", tr: "Seç", tw: "選取", ko: "선택", uk: "Виділення"), sub);
    }
}

/// Selects or not row `i` of `list` (-1: every row).
fn mark(list: HWND, i: usize, on: bool) {
    let it = LVITEMW { stateMask: LVIS_SELECTED, state: if on { LVIS_SELECTED } else { 0 }, ..Default::default() };
    put(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
}

/// The choice with menu id `id`.
pub(super) fn pick(id: usize) {
    let list = ST.with_borrow(|st| st.list);
    if id != INVERT { return mark(list, usize::MAX, id == ALL); }
    // a date heading is no file: it is never selected
    let files: Vec<usize> = ST.with_borrow(|st| st.rows.iter().enumerate().filter(|(_, r)| !r.hdr).map(|(i, _)| i).collect());
    for i in files { mark(list, i, put(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) == 0); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_none_and_the_other_files() {
        unsafe {
            let inst = GetModuleHandleW(ptr::null());
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_POPUP | LVS_REPORT | LVS_OWNERDATA, 0, 0, 300, 200, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            ST.with_borrow_mut(|st| {
                st.list = list;
                st.rows = (0..4).map(|i| Row { display_date: None, name: format!("f{i}"), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: i == 0, grp: 0 }).collect();
            });
            put(list, LVM_SETITEMCOUNT, 4, 0);
            let selected = || [1, 2, 3].map(|i| put(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0);
            mark(list, 2, true);
            pick(INVERT);
            assert_eq!(selected(), [true, false, true]);
            assert_eq!(put(list, LVM_GETITEMSTATE, 0, LVIS_SELECTED as isize), 0, "the heading");
            pick(ALL);
            assert_eq!(selected(), [true; 3]);
            pick(NONE);
            assert_eq!(put(list, LVM_GETSELECTEDCOUNT, 0, 0), 0);
            DestroyWindow(list);
            ST.with_borrow_mut(|st| { st.rows.clear(); st.list = ptr::null_mut(); });
        }
    }
}
