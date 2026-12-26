//! Release version parsing, friendly update error formatting, and unelevated GitHub check.
use super::write_update_state;
use crate::{t, tf};

/// Official signed releases base URL.
pub const RELEASE_BASE: &str = "https://github.com/HuhDept/WinRust/releases";

/// Releases carry x64 exes only. A build for another CPU must not take them: the updater would replace its native programs
/// with emulated ones. Such a build is updated by building a newer one and running it.
pub const RELEASES_FIT_CPU: bool = super::releases_fit_arch(std::env::consts::ARCH);

/// What the update checks answer when `RELEASES_FIT_CPU` is false.
pub fn no_release_for_cpu() -> String {
    t!("Для ARM64 нет готовых выпусков: соберите новую версию из исходников.", "No ARM64 releases: build the newer version from source.", ar: "لا توجد إصدارات ARM64: ابنِ الإصدار الأحدث من المصدر.", ja: "ARM64 版のリリースはありません。新しいバージョンはソースからビルドしてください。", pt: "Não há versões para ARM64: compile a versão mais nova a partir do código-fonte.", zh: "没有 ARM64 版本：请从源代码构建新版本。", cs: "Pro ARM64 nejsou vydání: sestavte novější verzi ze zdrojového kódu.", es: "No hay versiones para ARM64: compila la versión nueva desde el código fuente.", de: "Keine ARM64-Releases: Die neuere Version aus dem Quellcode erstellen.", fr: "Pas de version ARM64 : compilez la nouvelle version à partir du code source.", tr: "ARM64 sürümü yok: yeni sürümü kaynak koddan derleyin.", tw: "沒有 ARM64 版本：請從原始碼建置新版本。", ko: "ARM64 릴리스가 없습니다. 새 버전은 소스에서 빌드하세요.", uk: "Для ARM64 немає готових випусків: зберіть нову версію з вихідного коду.", pl: "Brak wydań dla ARM64: zbuduj nowszą wersję ze źródeł.").into()
}

/// Parses a strict numeric version token like `v0.8.7` or `0.8.7` into numeric components.
/// Rejects whitespace, signs, quotes, control characters, and trailing arguments.
pub fn parse_ver(s: &str) -> Option<Vec<u64>> {
    let rest = s.strip_prefix(['v', 'V']).unwrap_or(s);
    if rest.is_empty() {
        return None;
    }
    rest.split('.').map(|p| (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u64>().ok()).flatten()).collect()
}

/// Strictly parses `winrust-update://apply/v0.8.8` and returns `Some("v0.8.8")` only for valid version strings.
pub fn parse_apply_uri(uri: &str) -> Option<String> {
    let raw = uri.trim().trim_matches('"');
    let rest = raw
        .strip_prefix("winrust-update://apply/")
        .or_else(|| {
            let (scheme, tail) = raw.split_once("://apply/")?;
            scheme.eq_ignore_ascii_case("winrust-update").then_some(tail)
        })?;
    let ver = rest.trim_end_matches('/');
    parse_ver(ver)?;
    Some(if ver.starts_with('v') || ver.starts_with('V') {
        format!("v{}", &ver[1..])
    } else {
        format!("v{ver}")
    })
}

/// Extracts the release version string (e.g. `v0.8.7`) from a `manifest.txt` body.
/// Handles `winrust-manifest 1` + `version v0.8.7`, `version=v0.8.7`, and a bare `v0.8.7` line.
pub fn parse_manifest_version(text: &str) -> Option<String> {
    let norm = |s: &str| match s.strip_prefix(['v', 'V']) {
        Some(rest) => format!("v{rest}"),
        None => format!("v{s}"),
    };
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("winrust-manifest") {
            continue;
        }
        if let Some(v) = l.strip_prefix("version=").or_else(|| l.strip_prefix("version ")) {
            let v = v.trim();
            if parse_ver(v).is_some() {
                return Some(norm(v));
            }
        }
        if parse_ver(l).is_some() {
            return Some(norm(l));
        }
    }
    None
}

/// What the updater logs and saves when there was nothing to replace.
pub fn up_to_date(version: &str) -> String {
    tf!("{}: всё актуально", "{}: up to date", ja: "{}: 最新です", pt: "{}: atualizado", zh: "{}：已是最新", es: "{}: al día", de: "{}: auf dem neuesten Stand", fr: "{} : à jour", tr: "{}: güncel", tw: "{}：已是最新版本", uk: "{}: усе актуально", pl: "{}: aktualne", version)
}

/// How `up_to_date` ends in each language: the saved note stays in the language of the moment it was written.
const UP_TO_DATE: [&str; 11] = ["всё актуально", "up to date", "最新です", "atualizado", "已是最新", "al día", "auf dem neuesten Stand", "à jour", "güncel", "已是最新版本", "усе актуально"];

/// A saved update note or log line that says "nothing to update", in whatever language it was written.
pub fn is_up_to_date(note: &str) -> bool {
    note == "Up to date" || !note.is_empty() && note.split("; ").all(|n| {
        n.split_once([':', '：']).is_some_and(|(v, rest)| parse_ver(v.trim()).is_some() && UP_TO_DATE.contains(&rest.trim()))
    })
}

/// Turns raw curl / HTTP / network / updater errors into concise, user-friendly messages.
pub fn friendly_update_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("429")
        || lower.contains("rate limit")
        || lower.contains("too many requests")
        || lower.contains("secondary rate")
        || (lower.contains("403") && lower.contains("github"))
        || lower.contains("returned error: 403")
    {
        return t!(
            "Ошибка обновления: превышен лимит запросов GitHub. Попробуйте позже.",
            "Update failed: GitHub rate limit reached. Please try again later.", ar: "فشل التحديث: تم بلوغ حد معدل GitHub. حاول مرة أخرى لاحقًا.",
            ja: "更新エラー: GitHub のレート制限に達しました。しばらくしてから再試行してください。",
            pt: "Falha na atualização: limite de requisições do GitHub atingido. Tente novamente mais tarde.",
            zh: "更新失败：已达到 GitHub 请求频率限制，请稍后再试。",
            es: "Error al actualizar: se alcanzó el límite de solicitudes de GitHub. Inténtalo más tarde.",
            de: "Update fehlgeschlagen: GitHub-Ratenlimit erreicht. Bitte später erneut versuchen.",
            fr: "Échec de la mise à jour : limite de requêtes GitHub atteinte. Réessayez plus tard.",
            tr: "Güncelleme başarısız: GitHub istek sınırına ulaşıldı. Lütfen daha sonra tekrar deneyin.",
            tw: "更新失敗：已達 GitHub 請求頻率限制，請稍後再試。",
            ko: "업데이트 실패: GitHub 요청 한도에 도달했습니다. 잠시 후 다시 시도하세요.", uk: "Помилка оновлення: перевищено ліміт запитів GitHub. Спробуйте пізніше.", pl: "Aktualizacja nie powiodła się: przekroczono limit zapytań GitHuba. Spróbuj ponownie później."
        ).into();
    }
    if lower.contains("curl: (6)")
        || lower.contains("could not resolve")
        || lower.contains("no internet")
        || lower.contains("network is unreachable")
    {
        return t!(
            "Ошибка обновления: нет подключения к интернету или не найден GitHub.",
            "Update failed: No internet connection or could not reach GitHub.", ar: "فشل التحديث: لا يوجد اتصال بالإنترنت أو تعذر الوصول إلى GitHub.",
            ja: "更新エラー: インターネット接続がないか、GitHub に接続できません。",
            pt: "Falha na atualização: sem conexão com a internet ou não foi possível acessar o GitHub.",
            zh: "更新失败：没有网络连接或无法访问 GitHub。",
            es: "Error al actualizar: sin conexión a internet o no se pudo acceder a GitHub.",
            de: "Update fehlgeschlagen: Keine Internetverbindung oder GitHub nicht erreichbar.",
            fr: "Échec de la mise à jour : pas de connexion Internet ou impossible de joindre GitHub.",
            tr: "Güncelleme başarısız: İnternet bağlantısı yok veya GitHub’a ulaşılamadı.",
            tw: "更新失敗：沒有網路連線或無法連線至 GitHub。",
            ko: "업데이트 실패: 인터넷 연결이 없거나 GitHub에 연결할 수 없습니다.", uk: "Помилка оновлення: немає підключення до інтернету або не вдалося з'єднатися з GitHub.", pl: "Aktualizacja nie powiodła się: brak połączenia z internetem lub nie można połączyć się z GitHubem."
        ).into();
    }
    if lower.contains("curl: (28)") || lower.contains("timed out") || lower.contains("timeout") {
        return t!(
            "Ошибка обновления: время ожидания GitHub истекло. Попробуйте снова.",
            "Update failed: Connection to GitHub timed out. Please try again.", ar: "فشل التحديث: انتهت مهلة الاتصال بـ GitHub. حاول مرة أخرى.",
            ja: "更新エラー: GitHub への接続がタイムアウトしました。もう一度お試しください。",
            pt: "Falha na atualização: tempo esgotado ao conectar ao GitHub. Tente novamente.",
            zh: "更新失败：连接 GitHub 超时，请重试。",
            es: "Error al actualizar: se agotó el tiempo de conexión con GitHub. Inténtalo de nuevo.",
            de: "Update fehlgeschlagen: Zeitüberschreitung bei der Verbindung zu GitHub. Bitte erneut versuchen.",
            fr: "Échec de la mise à jour : délai de connexion à GitHub dépassé. Réessayez.",
            tr: "Güncelleme başarısız: GitHub bağlantısı zaman aşımına uğradı. Tekrar deneyin.",
            tw: "更新失敗：連線至 GitHub 逾時，請重試。",
            ko: "업데이트 실패: GitHub 연결 시간이 초과되었습니다. 다시 시도하세요.", uk: "Помилка оновлення: час очікування GitHub вичерпано. Спробуйте ще раз.", pl: "Aktualizacja nie powiodła się: przekroczono czas połączenia z GitHubem. Spróbuj ponownie."
        ).into();
    }
    if lower.contains("curl: (7)") || lower.contains("failed to connect") || lower.contains("connection refused") {
        return t!(
            "Ошибка обновления: не удалось подключиться к GitHub. Проверьте сеть.",
            "Update failed: Could not connect to GitHub. Check your network and try again.", ar: "فشل التحديث: تعذر الاتصال بـ GitHub. تحقق من الشبكة وحاول مرة أخرى.",
            ja: "更新エラー: GitHub に接続できませんでした。ネットワークを確認してください。",
            pt: "Falha na atualização: não foi possível conectar ao GitHub. Verifique sua rede.",
            zh: "更新失败：无法连接到 GitHub，请检查网络。",
            es: "Error al actualizar: no se pudo conectar con GitHub. Comprueba tu red.",
            de: "Update fehlgeschlagen: Verbindung zu GitHub fehlgeschlagen. Netzwerk prüfen.",
            fr: "Échec de la mise à jour : impossible de se connecter à GitHub. Vérifiez votre réseau.",
            tr: "Güncelleme başarısız: GitHub’a bağlanılamadı. Ağınızı kontrol edin.",
            tw: "更新失敗：無法連線至 GitHub，請檢查網路。",
            ko: "업데이트 실패: GitHub에 연결할 수 없습니다. 네트워크를 확인하세요.", uk: "Помилка оновлення: не вдалося підключитися до GitHub. Перевірте мережу.", pl: "Aktualizacja nie powiodła się: nie można połączyć się z GitHubem. Sprawdź sieć i spróbuj ponownie."
        ).into();
    }
    if lower.contains("502") || lower.contains("503") || lower.contains("504") || lower.contains("bad gateway") || lower.contains("service unavailable") {
        return t!(
            "Ошибка обновления: серверы GitHub временно недоступны. Попробуйте позже.",
            "Update failed: GitHub servers are temporarily unavailable. Please try again later.", ar: "فشل التحديث: خوادم GitHub غير متوفرة مؤقتًا. حاول مرة أخرى لاحقًا.",
            ja: "更新エラー: GitHub サーバーが一時的に利用できません。しばらくしてから再試行してください。",
            pt: "Falha na atualização: servidores do GitHub temporariamente indisponíveis. Tente novamente mais tarde.",
            zh: "更新失败：GitHub 服务器暂时不可用，请稍后再试。",
            es: "Error al actualizar: los servidores de GitHub no están disponibles temporalmente. Inténtalo más tarde.",
            de: "Update fehlgeschlagen: GitHub-Server vorübergehend nicht erreichbar. Bitte später erneut versuchen.",
            fr: "Échec de la mise à jour : les serveurs GitHub sont temporairement indisponibles. Réessayez plus tard.",
            tr: "Güncelleme başarısız: GitHub sunucuları geçici olarak kullanılamıyor. Daha sonra tekrar deneyin.",
            tw: "更新失敗：GitHub 伺服器暫時無法使用，請稍後再試。",
            ko: "업데이트 실패: GitHub 서버를 일시적으로 사용할 수 없습니다. 잠시 후 다시 시도하세요.", uk: "Помилка оновлення: сервери GitHub тимчасово недоступні. Спробуйте пізніше.", pl: "Aktualizacja nie powiodła się: serwery GitHuba są chwilowo niedostępne. Spróbuj ponownie później."
        ).into();
    }
    if lower.contains("returned error: 404") || lower.contains("http 404") {
        return t!(
            "Ошибка обновления: файлы релиза не найдены на GitHub.",
            "Update failed: Release files were not found on GitHub (404).", ar: "فشل التحديث: لم يتم العثور على ملفات الإصدار على GitHub (404).",
            ja: "更新エラー: GitHub 上にリリースファイルが見つかりませんでした (404)。",
            pt: "Falha na atualização: arquivos da versão não encontrados no GitHub (404).",
            zh: "更新失败：在 GitHub 上未找到发布文件 (404)。",
            es: "Error al actualizar: no se encontraron los archivos de la versión en GitHub (404).",
            de: "Update fehlgeschlagen: Release-Dateien wurden auf GitHub nicht gefunden (404).",
            fr: "Échec de la mise à jour : fichiers de version introuvables sur GitHub (404).",
            tr: "Güncelleme başarısız: Sürüm dosyaları GitHub’da bulunamadı (404).",
            tw: "更新失敗：在 GitHub 上找不到發行檔案 (404)。",
            ko: "업데이트 실패: GitHub에서 릴리스 파일을 찾을 수 없습니다 (404).", uk: "Помилка оновлення: файли релізу не знайдено на GitHub (404).", pl: "Aktualizacja nie powiodła się: nie znaleziono plików wydania na GitHubie (404)."
        ).into();
    }
    if lower.contains("access is denied") || lower.contains("os error 5") {
        return t!(
            "Ошибка обновления: нет прав доступа. Разрешите запрос UAC и попробуйте снова.",
            "Update failed: Permission denied. Approve the administrator prompt and try again.", ar: "فشل التحديث: تم رفض الإذن. وافق على مطالبة المسؤول وحاول مرة أخرى.",
            ja: "更新エラー: アクセスが拒否されました。管理者プロンプトを許可して再試行してください。",
            pt: "Falha na atualização: acesso negado. Aprove a permissão de administrador e tente novamente.",
            zh: "更新失败：权限不足，请允许管理员权限提示后重试。",
            es: "Error al actualizar: permiso denegado. Acepta la solicitud de administrador e inténtalo de nuevo.",
            de: "Update fehlgeschlagen: Zugriff verweigert. Administratorabfrage bestätigen und erneut versuchen.",
            fr: "Échec de la mise à jour : accès refusé. Approuvez la demande administrateur et réessayez.",
            tr: "Güncelleme başarısız: Erişim reddedildi. Yönetici iznini onaylayıp tekrar deneyin.",
            tw: "更新失敗：權限不足，請允許系統管理員提示後重試。",
            ko: "업데이트 실패: 권한이 거부되었습니다. 관리자 권한 요청을 승인한 뒤 다시 시도하세요.", uk: "Помилка оновлення: немає прав доступу. Підтвердіть запит UAC і спробуйте ще раз.", pl: "Aktualizacja nie powiodła się: brak uprawnień. Zatwierdź monit administratora i spróbuj ponownie."
        ).into();
    }
    if lower.contains("hash") || lower.contains("signature") || lower.contains("invalid sig") {
        return t!(
            "Ошибка обновления: проверка подписи или хеша не пройдена.",
            "Update failed: Verification failed (invalid signature or file hash).", ar: "فشل التحديث: فشل التحقق (توقيع أو تجزئة ملف غير صالحة).",
            ja: "更新エラー: 署名またはハッシュの検証に失敗しました。",
            pt: "Falha na atualização: falha na verificação (assinatura ou hash inválido).",
            zh: "更新失败：校验失败（签名或文件哈希无效）。",
            es: "Error al actualizar: falló la verificación (firma o hash no válido).",
            de: "Update fehlgeschlagen: Überprüfung fehlgeschlagen (ungültige Signatur oder Datei-Hash).",
            fr: "Échec de la mise à jour : échec de la vérification (signature ou hachage non valide).",
            tr: "Güncelleme başarısız: Doğrulama başarısız (geçersiz imza veya dosya karması).",
            tw: "更新失敗：驗證失敗（簽章或檔案雜湊無效）。",
            ko: "업데이트 실패: 검증에 실패했습니다 (잘못된 서명 또는 파일 해시).", uk: "Помилка оновлення: не пройдено перевірку підпису або хешу.", pl: "Aktualizacja nie powiodła się: weryfikacja nieudana (nieprawidłowy podpis lub suma kontrolna pliku)."
        ).into();
    }
    raw.trim().to_string()
}

/// Checks GitHub's latest release `manifest.txt` without administrator privileges.
/// Strictly read-only (for showing whether an update is available before prompting UAC).
/// Full Ed25519 signature + SHA-256 verification still runs in the elevated updater before applying anything.
pub fn check_latest_unelevated(installed_ver: &str) -> Result<Option<String>, String> {
    use std::os::windows::process::CommandExt;
    if !RELEASES_FIT_CPU {
        return Err(no_release_for_cpu());
    }
    let url = format!("{RELEASE_BASE}/latest/download/manifest.txt");
    let out = std::process::Command::new(crate::launch::system_program("curl.exe"))
        .args(["-sSL", "--retry", "1", "--max-time", "15", "-w", "\n__HTTP__%{http_code}", &url])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| friendly_update_error(&e.to_string()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let (body, code) = match stdout.rsplit_once("\n__HTTP__") {
        Some((b, c)) => (b, c.trim().parse::<u16>().unwrap_or(0)),
        None => (stdout.as_ref(), 0),
    };
    if code == 429 || code == 403 {
        return Err(friendly_update_error(&format!("GitHub HTTP {code} rate limit")));
    }
    if code == 404 {
        return Err(friendly_update_error("HTTP 404"));
    }
    if code >= 500 {
        return Err(friendly_update_error(&format!("HTTP {code}")));
    }
    if !out.status.success() || (code != 0 && code >= 400) {
        let msg = if !stderr.trim().is_empty() { stderr.trim().to_string() } else { format!("HTTP {code} {body}") };
        return Err(friendly_update_error(&msg));
    }
    let Some(latest) = parse_manifest_version(body) else {
        return Err(friendly_update_error(if !body.trim().is_empty() { body } else { "invalid manifest response" }));
    };
    let Some(cur) = parse_ver(installed_ver.trim()) else {
        return Err(t!(
            "Версия установленного WinRust не найдена.",
            "Installed WinRust version not found.", ar: "لم يتم العثور على إصدار WinRust المثبت.",
            ja: "インストール済み WinRust のバージョンが見つかりません。",
            pt: "Versão instalada do WinRust não encontrada.",
            zh: "未找到已安装的 WinRust 版本。",
            es: "No se encontró la versión instalada de WinRust.",
            de: "Installierte WinRust-Version nicht gefunden.",
            fr: "Version installée de WinRust introuvable.",
            tr: "Kurulu WinRust sürümü bulunamadı.",
            tw: "找不到已安裝的 WinRust 版本。",
            ko: "설치된 WinRust 버전을 찾을 수 없습니다.", uk: "Версію встановленого WinRust не знайдено.", pl: "Nie znaleziono zainstalowanej wersji WinRust."
        ).into());
    };
    let new_v = parse_ver(&latest).ok_or_else(|| format!("Invalid version: {latest}"))?;
    let newer = (new_v > cur).then_some(latest.clone());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let note = match &newer {
        Some(v) => format!("Update available: {v}"),
        None => "Up to date".into(),
    };
    let _ = write_update_state(now, newer.as_deref(), &note);
    Ok(newer)
}

/// True when the active desktop is in a fullscreen game/app, busy, or presenting (suppresses update popups).
pub fn is_fullscreen_or_busy() -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHQueryUserNotificationState(state: *mut i32) -> i32;
    }
    let mut state: i32 = 0;
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    if hr != 0 {
        return false;
    }
    // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
    matches!(state, 2..=4)
}

