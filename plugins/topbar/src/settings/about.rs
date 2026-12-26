//! Bar settings: what is installed, where the project lives and whether a newer release is out (#2484).

use super::*;
use winrust_common::install;

pub(super) const SECTION: usize = 11;
/// Posted to the window when the check for a newer release is over.
pub(super) const CHECKED: u32 = WM_APP + 87;

#[derive(Clone, Debug, PartialEq)]
enum Check {
    No,
    Busy,
    Done(Option<String>), // the newer release
    Failed(String),
}

static CHECK: std::sync::Mutex<Check> = std::sync::Mutex::new(Check::No);

fn check() -> std::sync::MutexGuard<'static, Check> {
    CHECK.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the check says, beside its row.
fn said(c: &Check) -> String {
    match c {
        Check::No => String::new(),
        Check::Busy => t!("Проверка обновлений…", "Checking for updates…", ar: "جارٍ التحقق من وجود تحديثات…", ja: "更新を確認中…", pt: "Verificando atualizações…", zh: "正在检查更新…", es: "Buscando actualizaciones…", de: "Nach Updates wird gesucht…", fr: "Recherche de mises à jour…", tr: "Güncellemeler denetleniyor…", tw: "正在檢查更新…", ko: "업데이트 확인 중…", uk: "Перевірка оновлень…", it: "Ricerca di aggiornamenti…").into(),
        Check::Done(None) => t!("Установлена последняя версия", "This is the latest version", ar: "هذا هو أحدث إصدار", ja: "最新バージョンです", pt: "Esta é a versão mais recente", zh: "已是最新版本", es: "Es la versión más reciente", de: "Dies ist die neueste Version", fr: "C’est la dernière version", tr: "Bu en son sürüm", tw: "已是最新版本", ko: "최신 버전입니다", uk: "Встановлено найновішу версію", it: "Questa è la versione più recente").into(),
        Check::Done(Some(v)) => tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme var: {v}", tw: "有可用更新：{v}", ko: "업데이트 있음: {v}", uk: "Доступне оновлення: {v}", it: "Aggiornamento disponibile: {v}"),
        Check::Failed(e) => e.clone(),
    }
}

/// Asks GitHub on a worker: the answer can take 15 seconds.
fn start(installed: Option<String>) {
    if std::mem::replace(&mut *check(), Check::Busy) == Check::Busy {
        return;
    }
    let h = WIN.get() as usize; // HWND is not Send
    crate::shared::spawn(move || {
        let found = install::check_latest_unelevated(installed.as_deref().unwrap_or_default());
        *check() = found.map_or_else(Check::Failed, Check::Done);
        unsafe { PostMessageW(h as HWND, CHECKED, 0, 0) };
    });
}

pub(super) fn rows() -> Vec<Row> {
    let (installed, state) = (install::installed_version(), check().clone());
    let project = install::RELEASE_BASE.trim_end_matches("/releases");
    let version = installed.clone().unwrap_or_else(|| "-".into());
    let copied = t!("Скопировано", "Copied", ar: "نُسخ", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано", it: "Copiato");
    let mut v = vec![
        head("WinRust"),
        Row::new(t!("Установленная версия", "Installed version", ar: "الإصدار المثبّت", ja: "インストール済みバージョン", pt: "Versão instalada", zh: "已安装版本", es: "Versión instalada", de: "Installierte Version", fr: "Version installée", tr: "Kurulu sürüm", tw: "已安裝版本", ko: "설치된 버전", uk: "Встановлена версія", it: "Versione installata"), Kind::Action, {
            let version = version.clone();
            move |_| if unsafe { super::hist::set_text(WIN.get(), &version) } { COPIED.set(Some(0)) }
        }).hint(if COPIED.get() == Some(0) { copied } else { &version }),
        Row::new(t!("Скопировать лицензии значков", "Copy icon licenses", ar: "نسخ تراخيص الأيقونات", ja: "アイコンのライセンスをコピー", pt: "Copiar licenças dos ícones", zh: "复制图标许可证", es: "Copiar licencias de iconos", de: "Symbollizenzen kopieren", fr: "Copier les licences des icônes", tr: "Simge lisanslarını kopyala", tw: "複製圖示授權", ko: "아이콘 라이선스 복사", uk: "Скопіювати ліцензії значків", it: "Copia le licenze delle icone"), Kind::Action, |_| {
            if unsafe { super::hist::set_text(WIN.get(), include_str!("../status/system-icons-NOTICES.txt")) } { COPIED.set(Some(1)) }
        }).hint(if COPIED.get() == Some(1) { copied } else { "" }),
        Row::new(t!("Проект на GitHub", "The project on GitHub", ar: "المشروع على GitHub", ja: "GitHub のプロジェクト", pt: "O projeto no GitHub", zh: "GitHub 上的项目", es: "El proyecto en GitHub", de: "Das Projekt auf GitHub", fr: "Le projet sur GitHub", tr: "GitHub'daki proje", tw: "GitHub 上的專案", ko: "GitHub 프로젝트", uk: "Проєкт на GitHub", it: "Il progetto su GitHub"), Kind::Action, move |_| unsafe { crate::open(&wide(project)) }).hint(project.trim_start_matches("https://")),
        Row::new(t!("Проверить наличие обновлений", "Check for updates", ar: "التحقق من وجود تحديثات", ja: "更新プログラムのチェック", pt: "Verificar atualizações", zh: "检查更新", es: "Buscar actualizaciones", de: "Nach Updates suchen", fr: "Rechercher des mises à jour", tr: "Güncellemeleri denetle", tw: "檢查更新", uk: "Перевірити наявність оновлень", it: "Verifica disponibilità aggiornamenti"), Kind::Action, move |_| start(installed.clone())).hint(said(&state)),
    ];
    if let Check::Done(Some(new)) = state {
        v.push(Row::new(tf!("Обновить до {new}…", "Update to {new}…", ar: "التحديث إلى {new}…", ja: "{new} に更新…", pt: "Atualizar para {new}…", zh: "更新到 {new}…", es: "Actualizar a {new}…", de: "Auf {new} aktualisieren…", fr: "Mettre à jour vers {new}…", tr: "{new} sürümüne güncelle…", tw: "更新至 {new}…", ko: "{new}(으)로 업데이트…", uk: "Оновити до {new}…", it: "Aggiorna a {new}…"), Kind::Action, |_| {
            // our Settings has the page that installs it
            let page = if crate::winrust_settings().is_some() { "ms-settings:winrust-updates".into() } else { format!("{}/latest", install::RELEASE_BASE) };
            unsafe { crate::open(&wide(&page)) };
        }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_says_what_it_found() {
        assert!(said(&Check::No).is_empty());
        assert!(said(&Check::Done(Some("v9.9.9".into()))).contains("v9.9.9"));
        assert_eq!(said(&Check::Failed("offline".into())), "offline");
        assert_ne!(said(&Check::Busy), said(&Check::Done(None)));
    }

    #[test]
    fn the_section_is_the_last_one() {
        assert_eq!(sections().len(), SECTION + 1);
        assert_eq!(rows().iter().filter(|r| r.live()).count(), 4); // nothing was checked: no update to offer
    }
}
