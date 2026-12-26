use crate::*;

const AUMID: &str = "WinRust.Updater";
const AUMID_KEY: &str = r"HKCU\Software\Classes\AppUserModelId\WinRust.Updater";
const PROTO_KEY: &str = r"HKCU\Software\Classes\winrust-update";

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// Strictly parses `winrust-update://apply/v0.8.8` and returns `Some("v0.8.8")` only for valid version strings.
pub(crate) fn parse_apply_uri(uri: &str) -> Option<String> {
    i18n::install::parse_apply_uri(uri)
}

/// Opens `rust-settings` (`winrust-update://apply/<ver>`) when installed, or the standalone `WinRust Updater.exe` otherwise.
pub(crate) fn launch_update(ver: &str) {
    if i18n::install::settings_installed() {
        let uri = format!("winrust-update://apply/{ver}");
        let _ = winrust_common::launch::executable_args(&i18n::install::settings_exe(), &[&uri]);
    } else {
        let exe = {
            let u = i18n::install::updater_exe();
            if u.is_file() { u } else { i18n::install::self_exe() }
        };
        let _ = Command::new(exe).args(["--updater", "--apply", ver]).creation_flags(0x0800_0000).spawn();
    }
}

fn toast_exe_path() -> PathBuf {
    let u = i18n::install::updater_exe();
    if u.is_file() {
        return u;
    }
    let s = i18n::install::self_exe();
    if s.is_file() {
        return s;
    }
    env::current_exe().unwrap_or(s)
}

fn toast_command() -> String {
    if i18n::install::settings_installed() {
        // Point directly at unelevated rust-settings.exe so clicking the toast does not pop UAC twice.
        format!("\"{}\" \"%1\"", i18n::install::settings_exe().display())
    } else {
        format!("\"{}\" --apply-uri \"%1\"", toast_exe_path().display())
    }
}

fn register_toast() {
    let cmd = toast_command();
    let _ = run("reg", &["add", AUMID_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", "WinRust Updater", "/f"]);
    let _ = run("reg", &["add", AUMID_KEY, "/v", "ShowInSettings", "/t", "REG_DWORD", "/d", "1", "/f"]);
    let _ = run("reg", &["add", PROTO_KEY, "/ve", "/t", "REG_SZ", "/d", "URL:WinRust Update", "/f"]);
    let _ = run("reg", &["add", PROTO_KEY, "/v", "URL Protocol", "/t", "REG_SZ", "/d", "", "/f"]);
    let _ = run("reg", &["add", &format!(r"{PROTO_KEY}\shell\open\command"), "/ve", "/t", "REG_SZ", "/d", &cmd, "/f"]);
}

/// Keeps an existing `winrust-update://` protocol registration pointing at `rust-settings.exe` when Settings is
/// installed, or at `WinRust Updater.exe` when Settings is removed.
pub(crate) fn refresh_toast_if_registered() {
    if out("reg", &["query", PROTO_KEY]).is_ok() {
        register_toast();
    }
}

pub(crate) fn unregister_toast() {
    let _ = run("reg", &["delete", AUMID_KEY, "/f"]);
    let _ = run("reg", &["delete", PROTO_KEY, "/f"]);
    if let Ok(session) = init() {
        let _ = run("reg", &["delete", &i18n::reg::for_user(AUMID_KEY, &session.sid), "/f"]);
        let _ = run("reg", &["delete", &i18n::reg::for_user(PROTO_KEY, &session.sid), "/f"]);
    }
}

/// The popup has two reasons: a version to get, or one that is installed while programs still run their old copy.
fn installed(ver: &str) -> bool {
    use i18n::install::parse_ver;
    parse_ver(&update::tracked_version()).zip(parse_ver(ver)).is_some_and(|(cur, v)| cur >= v)
}

pub(super) fn notify_title(ver: &str) -> String {
    if installed(ver) {
        return tf!("WinRust обновлён до {ver}", "WinRust was updated to {ver}", ar: "حُدّث WinRust إلى {ver}", ja: "WinRust を {ver} に更新しました", pt: "WinRust foi atualizado para {ver}", zh: "WinRust 已更新到 {ver}", es: "WinRust se actualizó a {ver}", de: "WinRust wurde auf {ver} aktualisiert", fr: "WinRust a été mis à jour vers {ver}", tr: "WinRust {ver} sürümüne güncellendi", tw: "WinRust 已更新至 {ver}", ko: "WinRust가 {ver}(으)로 업데이트되었습니다", uk: "WinRust оновлено до {ver}", pl: "Zaktualizowano WinRust do {ver}");
    }
    tf!(
        "Доступно обновление WinRust {ver}",
        "WinRust {ver} is available", ar: "WinRust {ver} متوفر",
        ja: "WinRust {ver} が利用可能です",
        pt: "WinRust {ver} está disponível",
        zh: "WinRust {ver} 可用",
        es: "WinRust {ver} está disponible",
        de: "WinRust {ver} ist verfügbar",
        fr: "WinRust {ver} est disponible",
        tr: "WinRust {ver} kullanılabilir",
        tw: "WinRust {ver} 已推出",
        ko: "WinRust {ver} 업데이트 사용 가능", uk: "Доступне оновлення WinRust {ver}", pl: "Dostępny jest WinRust {ver}"
    )
}

pub(super) fn notify_body(ver: &str) -> &'static str {
    if installed(ver) {
        return t!("Перезапустите открытые программы, чтобы они перешли на новую версию.", "Restart the running programs to use the new version.", ar: "أعد تشغيل البرامج قيد التشغيل لاستخدام الإصدار الجديد.", ja: "実行中のプログラムを再起動すると、新しいバージョンになります。", pt: "Reinicie os programas em execução para usar a nova versão.", zh: "重启正在运行的程序即可使用新版本。", es: "Reinicia los programas en ejecución para usar la nueva versión.", de: "Starte die laufenden Programme neu, um die neue Version zu verwenden.", fr: "Redémarrez les programmes en cours pour utiliser la nouvelle version.", tr: "Yeni sürümü kullanmak için çalışan programları yeniden başlatın.", tw: "重新啟動執行中的程式即可使用新版本。", ko: "실행 중인 프로그램을 다시 시작하면 새 버전이 적용됩니다.", uk: "Перезапустіть відкриті програми, щоб вони перейшли на нову версію.", pl: "Uruchom ponownie działające programy, aby używać nowej wersji.");
    }
    t!(
        "Нажмите «Обновить», чтобы обновить установленные компоненты.",
        "Update your installed WinRust components when you're ready.", ar: "حدّث مكونات WinRust المثبّتة لديك عندما تكون مستعدًا.",
        ja: "準備ができたらインストール済みコンポーネントを更新できます。",
        pt: "Atualize seus componentes instalados do WinRust quando quiser.",
        zh: "随时更新已安装的 WinRust 组件。",
        es: "Actualiza los componentes instalados de WinRust cuando quieras.",
        de: "Aktualisiere deine installierten WinRust-Komponenten, wenn du bereit bist.",
        fr: "Mettez à jour vos composants WinRust installés quand vous êtes prêt.",
        tr: "Hazır olduğunuzda kurulu WinRust bileşenlerini güncelleyin.",
        tw: "準備好後即可更新已安裝的 WinRust 元件。",
        ko: "준비가 되면 설치된 WinRust 구성 요소를 업데이트하세요.", uk: "Натисніть «Оновити», щоб оновити встановлені компоненти.", pl: "Zaktualizuj zainstalowane składniki WinRust w dogodnym momencie."
    )
}

pub(super) fn label_not_now() -> &'static str {
    t!("Не сейчас", "Not now", ar: "ليس الآن", ja: "後で", pt: "Agora não", zh: "暂不更新", es: "Ahora no", de: "Nicht jetzt", fr: "Plus tard", tr: "Şimdi değil", tw: "稍後再說", ko: "나중에", uk: "Не зараз", pl: "Nie teraz")
}

pub(super) fn label_update_now(ver: &str) -> &'static str {
    if installed(ver) {
        return t!("Перезапустить…", "Restart…", ar: "إعادة التشغيل…", ja: "再起動…", pt: "Reiniciar…", zh: "重启…", es: "Reiniciar…", de: "Neu starten…", fr: "Redémarrer…", tr: "Yeniden başlat…", tw: "重新啟動…", ko: "다시 시작…", uk: "Перезапустити…", pl: "Uruchom ponownie…");
    }
    t!("Обновить", "Update now", ar: "التحديث الآن", ja: "今すぐ更新", pt: "Atualizar", zh: "立即更新", es: "Actualizar", de: "Jetzt aktualisieren", fr: "Mettre à jour", tr: "Şimdi güncelle", tw: "立即更新", ko: "지금 업데이트", uk: "Оновити", pl: "Zaktualizuj teraz")
}

/// Sends a real native Windows 10/11 Toast notification (Action Center) using WinRT COM.
pub(super) fn show_windows_toast(version: &str) -> Result<(), String> {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
        core::HSTRING,
    };
    register_toast();
    let title = xml_esc(&notify_title(version));
    let body = xml_esc(notify_body(version));
    let not_now = xml_esc(label_not_now());
    let update_now = xml_esc(label_update_now(version));
    let uri = xml_esc(&format!("winrust-update://apply/{version}"));
    let xml_str = format!(
        r#"<toast activationType="protocol" launch="{uri}"><visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual><actions><action content="{not_now}" activationType="system" arguments="dismiss"/><action content="{update_now}" activationType="protocol" arguments="{uri}"/></actions></toast>"#
    );
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let doc = XmlDocument::new().map_err(|e| e.to_string())?;
    doc.LoadXml(&HSTRING::from(xml_str)).map_err(|e| e.to_string())?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(|e| e.to_string())?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).map_err(|e| e.to_string())?;
    notifier.Show(&toast).map_err(|e| e.to_string())?;
    Ok(())
}
