use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SearchScope {
    Folder,
    Drive,
    All,
}

/// Drive letter (`'C'`, `'D'`, ...) of a local disk path, if it has one.
pub(crate) fn drive_of(dir: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match dir.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(b) | Prefix::VerbatimDisk(b) => Some((b as char).to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn is_drive_root(dir: &Path) -> bool {
    drive_of(dir).is_some() && dir.parent().is_none()
}

/// Resolves the active scope for `dir`: This PC can only search all drives, a drive root promotes
/// `Folder` to `Drive`, and paths without a drive letter fall back from `Drive` to `Folder`.
pub(crate) fn effective_scope(preferred: SearchScope, dir: &Path) -> SearchScope {
    if this_pc(dir) { return SearchScope::All; }
    match preferred {
        SearchScope::Folder if is_drive_root(dir) => SearchScope::Drive,
        SearchScope::Drive if drive_of(dir).is_none() => SearchScope::Folder,
        other => other,
    }
}

/// Cycles to the next usable scope for `dir`.
pub(crate) fn next_scope(current: SearchScope, dir: &Path) -> SearchScope {
    if this_pc(dir) { return SearchScope::All; }
    if is_drive_root(dir) {
        return match current {
            SearchScope::Drive => SearchScope::All,
            _ => SearchScope::Drive,
        };
    }
    if drive_of(dir).is_none() {
        return match current {
            SearchScope::Folder => SearchScope::All,
            _ => SearchScope::Folder,
        };
    }
    match current {
        SearchScope::Folder => SearchScope::Drive,
        SearchScope::Drive => SearchScope::All,
        SearchScope::All => SearchScope::Folder,
    }
}

pub(crate) fn search_hint(scope: SearchScope, dir: &Path) -> String {
    match effective_scope(scope, dir) {
        SearchScope::Folder => {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.is_empty() {
                t!("Поиск в этой папке", "Search in this folder", ar: "البحث في هذا المجلد", ja: "このフォルダー内を検索", pt: "Pesquisar nesta pasta", zh: "在此文件夹中搜索", es: "Buscar en esta carpeta", de: "In diesem Ordner suchen", fr: "Rechercher dans ce dossier", tr: "Bu klasörde ara", tw: "在此資料夾中搜尋", ko: "이 폴더에서 검색", uk: "Пошук у цій теці", it: "Cerca in questa cartella").into()
            } else {
                tf!("Поиск в «{}»", "Search in {}", ar: "البحث في {}", ja: "{} 内を検索", pt: "Pesquisar em {}", zh: "在 {} 中搜索", es: "Buscar en {}", de: "In {} suchen", fr: "Rechercher dans {}", tr: "{} içinde ara", tw: "在 {} 中搜尋", ko: "{}에서 검색", uk: "Пошук у «{}»", it: "Cerca in {}", name)
            }
        }
        SearchScope::Drive => match drive_of(dir) {
            Some(d) => tf!("Поиск на диске {}:", "Search on {}:", ar: "البحث في {}:", ja: "{}: を検索", pt: "Pesquisar em {}:", zh: "在 {}: 中搜索", es: "Buscar en {}:", de: "Auf {}: suchen", fr: "Rechercher sur {} :", tr: "{}: üzerinde ara", tw: "在 {}: 中搜尋", ko: "{}:에서 검색", uk: "Пошук на диску {}:", it: "Cerca su {}:", d),
            None => t!("Поиск на этом диске", "Search on this drive", ar: "البحث في محرك الأقراص هذا", ja: "このドライブを検索", pt: "Pesquisar nesta unidade", zh: "在此驱动器中搜索", es: "Buscar en esta unidad", de: "Auf diesem Laufwerk suchen", fr: "Rechercher sur ce lecteur", tr: "Bu sürücüde ara", tw: "在此磁碟機中搜尋", ko: "이 드라이브에서 검색", uk: "Пошук на цьому диску", it: "Cerca in questa unità").into(),
        },
        SearchScope::All => t!("Поиск файлов на всех дисках", "Search files on every drive", ar: "البحث عن الملفات في كل محرك أقراص", ja: "すべてのドライブのファイルを検索", pt: "Pesquisar arquivos em todas as unidades", zh: "在所有驱动器中搜索文件", es: "Buscar archivos en todas las unidades", de: "Dateien auf allen Laufwerken suchen", fr: "Rechercher des fichiers sur tous les lecteurs", tr: "Tüm sürücülerde dosya ara", tw: "在所有磁碟機中搜尋檔案", ko: "모든 드라이브에서 파일 검색", uk: "Пошук файлів на всіх дисках", it: "Cerca file in tutte le unità").into(),
    }
}

pub(crate) fn scope_chip_label(scope: SearchScope, dir: &Path) -> String {
    match effective_scope(scope, dir) {
        SearchScope::Folder => t!("Эта папка", "This folder", ar: "هذا المجلد", ja: "このフォルダー", pt: "Esta pasta", zh: "当前文件夹", es: "Esta carpeta", de: "Dieser Ordner", fr: "Ce dossier", tr: "Bu klasör", tw: "目前資料夾", ko: "이 폴더", uk: "Ця тека", it: "Questa cartella").into(),
        SearchScope::Drive => match drive_of(dir) {
            Some(d) => tf!("Диск {}:", "{}: drive", ar: "{}: محرك أقراص", ja: "{}: ドライブ", pt: "Unidade {}:", zh: "{}: 驱动器", es: "Unidad {}:", de: "Laufwerk {}:", fr: "Lecteur {} :", tr: "{}: sürücüsü", tw: "{}: 磁碟機", ko: "{}: 드라이브", uk: "Диск {}:", it: "Unità {}:", d),
            None => t!("Этот диск", "This drive", ar: "محرك الأقراص هذا", ja: "このドライブ", pt: "Esta unidade", zh: "当前驱动器", es: "Esta unidad", de: "Dieses Laufwerk", fr: "Ce lecteur", tr: "Bu sürücü", tw: "目前磁碟機", ko: "이 드라이브", uk: "Цей диск", it: "Questa unità").into(),
        },
        SearchScope::All => t!("Все диски", "All drives", ar: "كل محركات الأقراص", ja: "全ドライブ", pt: "Todas as unidades", zh: "所有驱动器", es: "Todas las unidades", de: "Alle Laufwerke", fr: "Tous les lecteurs", tr: "Tüm sürücüler", tw: "所有磁碟機", ko: "모든 드라이브", uk: "Усі диски", it: "Tutte le unità").into(),
    }
}

/// True for a path inside any drive's Recycle Bin (`$Recycle.Bin\<SID>\$R…`): deleted files are never search hits.
pub(super) fn in_recycle_bin(path: &str) -> bool {
    path.split(['\\', '/']).any(|c| c.eq_ignore_ascii_case("$Recycle.Bin"))
}
