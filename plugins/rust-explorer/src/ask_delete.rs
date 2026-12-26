//! rust-explorer: the question before files go to the Recycle Bin (#1931). The switch is Windows' own "Display delete
//! confirmation dialog" (Properties of the Recycle Bin), so Explorer and this window always agree; Windows has it off.

use super::*;

const NO_CONFIRM: i32 = 0x4; // SHELLSTATE.fNoConfirmRecycle, the 3rd flag

/// The policy "Display confirmation dialog when deleting files" (user or machine) asks whatever the user picked.
fn forced() -> bool {
    ["HKCU", "HKLM"].iter().any(|root| winrust_common::reg::get_dword(&format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"), "ConfirmFileDelete") == Some(1))
}

pub(super) fn on() -> bool {
    let mut f: SHELLFLAGSTATE = unsafe { std::mem::zeroed() };
    unsafe { SHGetSettings(&mut f, SSF_NOCONFIRMRECYCLE) };
    f._bitfield & NO_CONFIRM == 0 || forced()
}

/// The menu switch: changes Windows' own setting, nothing else in it.
pub(super) fn flip() {
    let mut s: SHELLSTATEA = unsafe { std::mem::zeroed() };
    s._bitfield1 = if on() { NO_CONFIRM } else { 0 };
    unsafe { SHGetSetSettings(&mut s, SSF_NOCONFIRMRECYCLE, 1) };
}

pub(super) fn label() -> &'static str {
    t!("Спрашивать перед удалением в корзину", "Ask before moving to the Recycle Bin", ar: "السؤال قبل النقل إلى سلة المحذوفات", ja: "ごみ箱に移動する前に確認する", pt: "Perguntar antes de mover para a Lixeira", zh: "移到回收站前先询问", es: "Preguntar antes de mover a la Papelera de reciclaje", de: "Vor dem Verschieben in den Papierkorb nachfragen", fr: "Demander avant de placer dans la Corbeille", tr: "Geri Dönüşüm Kutusu'na taşımadan önce sor", tw: "移至資源回收筒前先詢問", ko: "휴지통으로 이동하기 전에 확인", uk: "Запитувати перед переміщенням до Кошика", pl: "Pytaj przed przeniesieniem do Kosza")
}

fn question(paths: &[PathBuf]) -> String {
    if let [p] = paths {
        let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return tf!("Переместить «{}» в корзину?", "Are you sure you want to move \"{}\" to the Recycle Bin?", ar: "هل أنت متأكد أنك تريد نقل \"{}\" إلى سلة المحذوفات؟", ja: "「{}」をごみ箱に移動しますか?", pt: "Tem certeza de que deseja mover \"{}\" para a Lixeira?", zh: "确实要把“{}”移到回收站吗？", es: "¿Seguro que quieres mover \"{}\" a la Papelera de reciclaje?", de: "Möchten Sie \"{}\" wirklich in den Papierkorb verschieben?", fr: "Voulez-vous vraiment placer « {} » dans la Corbeille ?", tr: "\"{}\" öğesini Geri Dönüşüm Kutusu'na taşımak istediğinizden emin misiniz?", tw: "確定要將「{}」移至資源回收筒嗎？", ko: "\"{}\"을(를) 휴지통으로 이동하시겠습니까?", uk: "Перемістити «{}» до Кошика?", pl: "Czy na pewno chcesz przenieść „{}” do Kosza?", name);
    }
    tf!("Переместить эти элементы ({}) в корзину?", "Are you sure you want to move these {} items to the Recycle Bin?", ar: "هل أنت متأكد أنك تريد نقل هذه العناصر الـ{} إلى سلة المحذوفات؟", ja: "これらの {} 個の項目をごみ箱に移動しますか?", pt: "Tem certeza de que deseja mover estes {} itens para a Lixeira?", zh: "确实要把这 {} 个项目移到回收站吗？", es: "¿Seguro que quieres mover estos {} elementos a la Papelera de reciclaje?", de: "Möchten Sie diese {} Elemente wirklich in den Papierkorb verschieben?", fr: "Voulez-vous vraiment placer ces {} éléments dans la Corbeille ?", tr: "Bu {} öğeyi Geri Dönüşüm Kutusu'na taşımak istediğinizden emin misiniz?", tw: "確定要將這 {} 個項目移至資源回收筒嗎？", ko: "이 {}개 항목을 휴지통으로 이동하시겠습니까?", uk: "Перемістити ці елементи ({}) до Кошика?", pl: "Czy na pewno chcesz przenieść te elementy ({}) do Kosza?", paths.len())
}

/// Asks once for the whole selection when the switch is on. None = the user said no; Some(true) = asked and agreed, so
/// the shell need not ask again for each file; Some(false) = nothing was asked. Not while ST is borrowed.
pub(super) fn confirm(h: HWND, paths: &[PathBuf]) -> Option<bool> {
    if !on() { return Some(false); }
    let title = t!("Удаление файлов", "Delete File", ar: "حذف الملف", ja: "ファイルの削除", pt: "Excluir arquivo", zh: "删除文件", es: "Eliminar archivo", de: "Datei löschen", fr: "Supprimer le fichier", tr: "Dosyayı sil", tw: "刪除檔案", ko: "파일 삭제", uk: "Видалення файлу", pl: "Usuwanie pliku");
    let yes = unsafe { MessageBoxW(h, w(&question(paths)).as_ptr(), w(title).as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) } == IDYES;
    yes.then_some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_one_file_and_counts_several() {
        let v = [PathBuf::from(r"C:\d\a.txt"), PathBuf::from(r"C:\d\b.txt")];
        assert_eq!(question(&v[..1]), "Переместить «a.txt» в корзину?");
        assert_eq!(question(&v), "Переместить эти элементы (2) в корзину?");
    }
}
