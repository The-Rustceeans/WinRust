use crate::*;
use crate::exact as fs;
use super::{UndoAction, run::UndoOutcome};

pub(crate) fn already_exists_text(path: &Path) -> String {
    tf!("Уже существует: {}", "Already exists: {}", ar: "موجود بالفعل: {}", ja: "既に存在します: {}", pt: "Já existe: {}", zh: "已存在：{}", es: "Ya existe: {}", de: "Bereits vorhanden: {}", fr: "Existe déjà : {}", tr: "Zaten var: {}", tw: "已存在：{}", ko: "이미 있습니다: {}", uk: "Уже існує: {}", pl: "Już istnieje: {}", path.display())
}

pub(super) fn not_found_text(path: &Path) -> String {
    tf!("Не найдено: {}", "Not found: {}", ar: "غير موجود: {}", ja: "見つかりません: {}", pt: "Não encontrado: {}", zh: "找不到：{}", es: "No encontrado: {}", de: "Nicht gefunden: {}", fr: "Introuvable : {}", tr: "Bulunamadı: {}", tw: "找不到：{}", ko: "찾을 수 없습니다: {}", uk: "Не знайдено: {}", pl: "Nie znaleziono: {}", path.display())
}

pub(super) fn moved_missing_text(path: &Path) -> String {
    tf!("Перемещённый объект не найден: {}", "The moved item is no longer there: {}", ar: "لم يعد العنصر المنقول موجودًا هناك: {}", ja: "移動した項目はもうありません: {}", pt: "O item movido não está mais lá: {}", zh: "找不到被移动的项目：{}", es: "El elemento movido ya no está ahí: {}", de: "Das verschobene Element ist nicht mehr vorhanden: {}", fr: "L’élément déplacé n’est plus là : {}", tr: "Taşınan öğe artık orada değil: {}", tw: "找不到被移動的項目：{}", ko: "이동한 항목이 더 이상 없습니다: {}", uk: "Переміщений елемент не знайдено: {}", pl: "Przeniesiony element już tam nie istnieje: {}", path.display())
}

/// Removes a folder / file made by New folder / New text document, never anything that has been filled in, changed
/// since it was `made` or replaced by a link.
pub(super) fn remove_created(path: &Path, made: super::Made) -> Result<(), String> {
    let md = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let kind = md.file_type();
    if kind.is_symlink() {
        return Err(tf!("Объект {} теперь является ссылкой и не был удалён", "The item {} is now a link and was not removed", ar: "أصبح العنصر {} رابطًا الآن ولم تتم إزالته", ja: "項目 {} はリンクになったため削除されませんでした", pt: "O item {} agora é um link e não foi removido", zh: "项目 {} 现在是一个链接，因此未删除", es: "El elemento {} ahora es un vínculo y no se eliminó", de: "Das Element {} ist jetzt eine Verknüpfung und wurde nicht entfernt", fr: "L’élément {} est maintenant un lien et n’a pas été supprimé", tr: "{} artık bir bağlantı olduğu için kaldırılmadı", tw: "項目 {} 現在是連結，因此未刪除", ko: "항목 {}이(가) 이제 링크이므로 삭제하지 않았습니다", uk: "Елемент {} тепер є посиланням і його не було видалено", pl: "Element {} jest teraz dowiązaniem i nie został usunięty", path.display()));
    }
    if kind.is_dir() {
        let empty = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?.next().is_none();
        if !empty { return Err(tf!("Папка {} не пуста", "The folder {} is not empty", ar: "المجلد {} غير فارغ", ja: "フォルダー {} は空ではありません", pt: "A pasta {} não está vazia", zh: "文件夹 {} 不为空", es: "La carpeta {} no está vacía", de: "Der Ordner {} ist nicht leer", fr: "Le dossier {} n’est pas vide", tr: "{} klasörü boş değil", tw: "資料夾 {} 不是空的", ko: "{} 폴더가 비어 있지 않습니다", uk: "Тека {} не порожня", pl: "Folder {} nie jest pusty", path.display())); }
        fs::remove_dir(path).map_err(|e| format!("{}: {e}", path.display()))
    } else if kind.is_file() {
        if md.len() != made.0 || (made.0 != 0 && md.modified().ok() != made.1) { return Err(tf!("Файл {} был изменён", "The file {} has been changed", ar: "تغيّر الملف {}", ja: "ファイル {} は変更されています", pt: "O arquivo {} foi alterado", zh: "文件 {} 已被修改", es: "El archivo {} ha cambiado", de: "Die Datei {} wurde geändert", fr: "Le fichier {} a été modifié", tr: "{} dosyası değiştirildi", tw: "檔案 {} 已被修改", ko: "{} 파일이 변경되었습니다", uk: "Файл {} було змінено", pl: "Plik {} został zmieniony", path.display())); }
        fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
    } else {
        Err(tf!("Объект {} больше не является обычным файлом или папкой", "The item {} is no longer a regular file or folder", ar: "لم يعد العنصر {} ملفًا أو مجلدًا عاديًا", ja: "項目 {} は通常のファイルまたはフォルダーではなくなりました", pt: "O item {} não é mais um arquivo ou pasta comum", zh: "项目 {} 不再是普通文件或文件夹", es: "El elemento {} ya no es un archivo o carpeta normal", de: "Das Element {} ist kein normaler Datei- oder Ordner mehr", fr: "L’élément {} n’est plus un fichier ou dossier ordinaire", tr: "{} artık normal bir dosya veya klasör değil", tw: "項目 {} 不再是普通檔案或資料夾", ko: "항목 {}이(가) 더 이상 일반 파일이나 폴더가 아닙니다", uk: "Елемент {} більше не є звичайним файлом або текою", pl: "Element {} nie jest już zwykłym plikiem ani folderem", path.display()))
    }
}

pub(super) fn recreate_created(path: &Path, dir: bool) -> Result<(), String> {
    let r = if dir {
        fs::create_dir(path)
    } else {
        fs::OpenOptions::new().write(true).create_new(true).open(fs::exact(path)).map(drop)
    };
    r.map_err(|e| format!("{}: {e}", path.display()))
}

enum Step {
    Done,
    Cancelled,
    Failed(String),
}

fn move_back_one(h: HWND, orig: &Path, cur: &Path) -> Step {
    if fs::symlink_metadata(orig).is_ok() { return Step::Failed(already_exists_text(orig)); }
    if fs::symlink_metadata(cur).is_err() { return Step::Failed(moved_missing_text(cur)); }
    let Some(parent) = orig.parent() else { return Step::Failed(orig.display().to_string()); };
    if let Err(e) = fs::create_dir_all(parent) { return Step::Failed(format!("{}: {e}", parent.display())); }
    if jobs::same_volume(cur, orig) {
        match recycle::move_no_replace(cur, orig) {
            Ok(()) => Step::Done,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Step::Failed(already_exists_text(orig)),
            Err(e) => Step::Failed(format!("{}: {e}", orig.display())),
        }
    } else {
        // Shell move with the exact destination name: no intermediate "cur_name" that could collide in `parent`.
        match sh::move_as(h, cur, orig) {
            sh::Outcome::Done => Step::Done,
            sh::Outcome::Cancelled => Step::Cancelled,
            sh::Outcome::Failed(e) => Step::Failed(e),
        }
    }
}

fn move_forward_one(h: HWND, orig: &Path, cur: &Path) -> Step {
    if fs::symlink_metadata(orig).is_err() { return Step::Failed(not_found_text(orig)); }
    if fs::symlink_metadata(cur).is_ok() { return Step::Failed(already_exists_text(cur)); }
    let Some(parent) = cur.parent() else { return Step::Failed(cur.display().to_string()); };
    if fs::symlink_metadata(parent).is_err() { return Step::Failed(not_found_text(parent)); }
    if jobs::same_volume(orig, cur) {
        match recycle::move_no_replace(orig, cur) {
            Ok(()) => Step::Done,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Step::Failed(already_exists_text(cur)),
            Err(e) => Step::Failed(format!("{}: {e}", cur.display())),
        }
    } else {
        match sh::move_as(h, orig, cur) {
            sh::Outcome::Done => Step::Done,
            sh::Outcome::Cancelled => Step::Cancelled,
            sh::Outcome::Failed(e) => Step::Failed(e),
        }
    }
}

pub(super) fn move_back(h: HWND, pairs: &[(PathBuf, PathBuf)]) -> UndoOutcome {
    let mut completed = Vec::new();
    let mut remaining = Vec::new();
    let mut errors = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let (orig, cur) = pair;
        match move_back_one(h, orig, cur) {
            Step::Done => completed.push(pair.clone()),
            Step::Cancelled => {
                remaining.extend_from_slice(&pairs[i..]);
                return UndoOutcome { remaining: Some(UndoAction::Move(remaining)), completed: (!completed.is_empty()).then_some(UndoAction::Move(completed)), error: None };
            }
            Step::Failed(e) => {
                errors.push(e);
                remaining.push(pair.clone());
            }
        }
    }
    UndoOutcome {
        remaining: (!remaining.is_empty()).then_some(UndoAction::Move(remaining)),
        completed: (!completed.is_empty()).then_some(UndoAction::Move(completed)),
        error: (!errors.is_empty()).then(|| tf!("Не удалось переместить обратно:\n{}", "Couldn't move back:\n{}", ar: "تعذر إعادة النقل:\n{}", ja: "元に戻せませんでした:\n{}", pt: "Não foi possível mover de volta:\n{}", zh: "无法移回：\n{}", es: "No se pudo mover de vuelta:\n{}", de: "Konnte nicht zurückverschoben werden:\n{}", fr: "Impossible de remettre en place :\n{}", tr: "Geri taşınamadı:\n{}", tw: "無法移回：\n{}", ko: "다시 이동할 수 없습니다:\n{}", uk: "Не вдалося перемістити назад:\n{}", pl: "Nie udało się przenieść z powrotem:\n{}", errors.join("\n"))),
    }
}

pub(super) fn move_forward(h: HWND, pairs: &[(PathBuf, PathBuf)]) -> UndoOutcome {
    let mut completed = Vec::new();
    let mut remaining = Vec::new();
    let mut errors = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let (orig, cur) = pair;
        match move_forward_one(h, orig, cur) {
            Step::Done => completed.push(pair.clone()),
            Step::Cancelled => {
                remaining.extend_from_slice(&pairs[i..]);
                return UndoOutcome { remaining: Some(UndoAction::Move(remaining)), completed: (!completed.is_empty()).then_some(UndoAction::Move(completed)), error: None };
            }
            Step::Failed(e) => {
                errors.push(e);
                remaining.push(pair.clone());
            }
        }
    }
    UndoOutcome {
        remaining: (!remaining.is_empty()).then_some(UndoAction::Move(remaining)),
        completed: (!completed.is_empty()).then_some(UndoAction::Move(completed)),
        error: (!errors.is_empty()).then(|| errors.join("\n")),
    }
}

/// Several renamed at once go back (`undo`) or forward again; one that cannot stays for the next try.
pub(super) fn rename_many(h: HWND, pairs: &[(PathBuf, PathBuf)], undo: bool) -> UndoOutcome {
    let way: Vec<(PathBuf, PathBuf)> = pairs.iter().map(|(orig, now)| if undo { (now.clone(), orig.clone()) } else { (orig.clone(), now.clone()) }).collect();
    let (at, error) = batch_rename::run(h, &way, false);
    let (completed, remaining) = sort_renamed(pairs, at, undo);
    let action = |v: Vec<_>| (!v.is_empty()).then_some(UndoAction::Renames(v));
    UndoOutcome { remaining: action(remaining), completed: action(completed), error }
}

type Pairs = Vec<(PathBuf, PathBuf)>;

/// (done, still to do) by where each file is after `rename_many`; both keep the name the file really has.
fn sort_renamed(pairs: &[(PathBuf, PathBuf)], at: Vec<PathBuf>, undo: bool) -> (Pairs, Pairs) {
    let (mut done, mut left) = (vec![], vec![]);
    for ((orig, now), at) in pairs.iter().zip(at) {
        let home = at == *orig;
        let pair = (orig.clone(), if home { now.clone() } else { at });
        if home == undo { done.push(pair) } else { left.push(pair) }
    }
    (done, left)
}

fn copy_forward_one(h: HWND, src: &Path, dst: &Path) -> Step {
    if fs::symlink_metadata(src).is_err() { return Step::Failed(not_found_text(src)); }
    if fs::symlink_metadata(dst).is_ok() { return Step::Failed(already_exists_text(dst)); }
    let Some(parent) = dst.parent() else { return Step::Failed(dst.display().to_string()); };
    if fs::symlink_metadata(parent).is_err() { return Step::Failed(not_found_text(parent)); }
    match sh::copy_as(h, src, dst) {
        sh::Outcome::Done => Step::Done,
        sh::Outcome::Cancelled => Step::Cancelled,
        sh::Outcome::Failed(e) => Step::Failed(e),
    }
}

pub(super) fn copy_forward(h: HWND, pairs: &[(PathBuf, PathBuf)]) -> UndoOutcome {
    let mut completed = Vec::new();
    let mut remaining = Vec::new();
    let mut errors = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let (src, dst) = pair;
        match copy_forward_one(h, src, dst) {
            Step::Done => completed.push(pair.clone()),
            Step::Cancelled => {
                remaining.extend_from_slice(&pairs[i..]);
                return UndoOutcome { remaining: Some(UndoAction::Copy(remaining)), completed: (!completed.is_empty()).then_some(UndoAction::Copy(completed)), error: None };
            }
            Step::Failed(e) => {
                errors.push(e);
                remaining.push(pair.clone());
            }
        }
    }
    UndoOutcome {
        remaining: (!remaining.is_empty()).then_some(UndoAction::Copy(remaining)),
        completed: (!completed.is_empty()).then_some(UndoAction::Copy(completed)),
        error: (!errors.is_empty()).then(|| errors.join("\n")),
    }
}

#[cfg(test)]
#[test]
fn undone_and_redone_renames_are_sorted_by_where_the_files_are() {
    let p = |v: &[(&str, &str)]| -> Pairs { v.iter().map(|(a, b)| (a.into(), b.into())).collect() };
    let batch = p(&[("a", "1"), ("b", "2"), ("c", "3")]);
    let at = |v: [&str; 3]| v.iter().map(PathBuf::from).collect::<Vec<_>>();
    // undo: a is back, b was locked, c is stuck under a temporary name
    assert_eq!(sort_renamed(&batch, at(["a", "2", "~c"]), true), (p(&[("a", "1")]), p(&[("b", "2"), ("c", "~c")])));
    // redo: b was locked and keeps its place in the redo list
    assert_eq!(sort_renamed(&batch, at(["1", "b", "3"]), false), (p(&[("a", "1"), ("c", "3")]), p(&[("b", "2")])));
}
