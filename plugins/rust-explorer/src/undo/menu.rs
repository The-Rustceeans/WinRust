//! Undo and Redo in the folder's menu, with the name of what they take back, as in Explorer.

use super::*;

/// Menu ids.
pub(crate) const UNDO: usize = 28;
pub(crate) const REDO: usize = 29;

fn name(action: &UndoAction) -> &'static str {
    match action {
        UndoAction::Rename { .. } | UndoAction::Renames(_) => t!("переименование", "rename", ja: "名前の変更", pt: "renomeação", zh: "重命名", cs: "přejmenování", es: "cambio de nombre", de: "Umbenennen", fr: "renommage", tr: "yeniden adlandırma", tw: "重新命名", ko: "이름 바꾸기", uk: "перейменування", pl: "zmiana nazwy"),
        UndoAction::Recycle(_) => t!("удаление", "delete", ja: "削除", pt: "exclusão", zh: "删除", cs: "odstranění", es: "eliminación", de: "Löschen", fr: "suppression", tr: "silme", tw: "刪除", ko: "삭제", uk: "видалення", pl: "usunięcie"),
        UndoAction::Created { .. } => t!("создание", "new item", ja: "新規作成", pt: "criação", zh: "新建", cs: "vytvoření", es: "creación", de: "Erstellen", fr: "création", tr: "oluşturma", tw: "新增", ko: "새로 만들기", uk: "створення", pl: "nowy element"),
        UndoAction::Move(_) => t!("перемещение", "move", ja: "移動", pt: "movimentação", zh: "移动", cs: "přesunutí", es: "movimiento", de: "Verschieben", fr: "déplacement", tr: "taşıma", tw: "移動", ko: "이동", uk: "переміщення", pl: "przeniesienie"),
        UndoAction::Copy(_) => t!("копирование", "copy", ja: "コピー", pt: "cópia", zh: "复制", cs: "kopírování", es: "copia", de: "Kopieren", fr: "copie", tr: "kopyalama", tw: "複製", ko: "복사", uk: "копіювання", pl: "kopiowanie"),
        UndoAction::Layout { .. } => t!("расстановку значков", "icon arrangement", ja: "アイコンの配置", pt: "organização dos ícones", zh: "图标排列", cs: "uspořádání ikon", es: "organización de iconos", de: "Symbolanordnung", fr: "disposition des icônes", tr: "simge düzeni", tw: "圖示排列", ko: "아이콘 정렬", uk: "розташування значків", pl: "rozmieszczenie ikon"),
    }
}

/// What Ctrl+Z and Ctrl+Y would do now; None = nothing.
fn labels() -> (Option<String>, Option<String>) {
    STACK.with_borrow(|s| (
        s.items.last().map(|a| tf!("Отменить {}", "Undo {}", ja: "元に戻す - {}", pt: "Desfazer {}", zh: "撤消{}", cs: "Zpět: {}", es: "Deshacer {}", de: "{} rückgängig machen", fr: "Annuler : {}", tr: "Geri al: {}", tw: "復原{}", ko: "{} 실행 취소", uk: "Скасувати {}", pl: "Cofnij: {}", name(a))),
        s.redo.last().map(|a| tf!("Повторить {}", "Redo {}", ja: "やり直し - {}", pt: "Refazer {}", zh: "恢复{}", cs: "Znovu: {}", es: "Rehacer {}", de: "{} wiederholen", fr: "Rétablir : {}", tr: "Yinele: {}", tw: "取消復原{}", ko: "{} 다시 실행", uk: "Повторити {}", pl: "Ponów: {}", name(a))),
    ))
}

/// Adds the rows to menu `m`; what there is none of gets no row, like Paste with nothing to paste.
pub(crate) unsafe fn append(m: HMENU) {
    use winrust_common::shortcuts::{Action, get};
    let (undo, redo) = labels();
    for (id, glyph, label, key) in [(UNDO, "\u{E7A7}", undo, get(Action::ExplorerUndo)), (REDO, "\u{E7A6}", redo, get(Action::ExplorerRedo))] {
        let Some(label) = label else { continue };
        let label = if key.is_none() { label } else { format!("{label}\t{}", key.format()) };
        unsafe { crate::menu::item(m, id, glyph, &label, false) };
    }
}

#[cfg(test)]
#[test]
fn the_menu_names_the_last_operation() {
    assert_eq!(labels(), (None, None));
    record_created(Path::new(r"C:\x"), true);
    record(UndoAction::Copy(vec![]));
    assert_eq!(labels(), (Some("Отменить копирование".into()), None));
    let Take::Action { action, .. } = STACK.with_borrow_mut(|s| s.take()) else { panic!() };
    STACK.with_borrow_mut(|s| s.push_redo(action));
    assert_eq!(labels(), (Some("Отменить создание".into()), Some("Повторить копирование".into())));
    record_unsupported();
    assert_eq!(labels(), (None, None));
}
