//! Install logic, shared by the window and the command line so both do exactly the same thing:
//! process/registry helpers, the embedded payload, and one file per plugin with its install/uninstall pair.
use crate::*;
mod explorer;
mod journal;
mod lyrics;
mod put;
mod search;
mod session;
mod shell;
mod sid;
mod taskmgr;
mod tools;
mod topbar;
mod trial;
mod wintools_links;
pub(crate) use {explorer::*, journal::*, put::*, search::*, session::*, shell::*, sid::*, taskmgr::*, tools::*, topbar::*, trial::*};

pub(crate) fn out(prog: &str, args: &[&str]) -> Result<String, String> {
    // reg.exe: HKCU means the signed-in user's, not the elevated account's (see session.rs)
    let owned: Vec<String> = if prog == "reg" { i18n::reg::user_args(args) } else { args.iter().map(|a| a.to_string()).collect() };
    let resolved = winrust_common::launch::system_program(prog);
    let o = child_command(&resolved, &owned).output().map_err(|e| format!("{prog}: {e}"))?;
    // a console child pipes its bytes in the OEM code page, not UTF-8: decode before parsing or showing them (#1285)
    let stdout = winrust_common::oem_to_utf8(&o.stdout);
    let stderr = winrust_common::oem_to_utf8(&o.stderr);
    if o.status.success() {
        Ok(stdout)
    } else {
        let mut e = format!("{prog} {}: {}{}", owned.join(" "), stdout.trim(), stderr.trim());
        // an IFEO (image-hijack) write refused with access denied is a security-software or policy block, not a WinRust bug: say so (#1285)
        if prog == "reg" && owned.first().is_some_and(|a| a == "add") && owned.iter().any(|a| a.contains("Image File Execution Options")) {
            e.push('\n');
            e.push_str(t!("Windows отказал в записи ключа подмены изображений (IFEO). «Отказано в доступе» обычно значит: запись блокируют антивирус (защита от подделки Defender, Huorong, 360) или политика рабочей/учебной сети — проверьте его журнал блокировок, разрешите и установите снова. Подробности: install.log", "Windows refused this image-hijack (IFEO) key write. Access denied usually means security software (Defender tamper protection, Huorong, 360) or a work/school policy blocks it: check its block log, allow it and install again. Details: install.log", ar: "رفضت Windows كتابة مفتاح اختطاف الصور (IFEO). «تم رفض الوصول» يعني عادةً أن برنامج الأمان (حماية Defender من التلاعب، Huorong، 360) أو سياسة المؤسسة/المدرسة يمنع الكتابة: افحص سجل المنع واسمح ثم أعد التثبيت. التفاصيل في install.log", ja: "Windows がイメージハイジャック(IFEO)キーの書き込みを拒否しました。「アクセスが拒否されました」は、セキュリティソフト（Defender の改ざん防止、Huorong、360）または組織のポリシーが書き込みをブロックしていることを示します。ブロックログを確認して許可し、再インストールしてください。詳細は install.log", pt: "O Windows recusou esta gravação da chave de sequestro de imagem (IFEO). 'Acesso negado' geralmente significa que o software de segurança (proteção contra adulteração do Defender, Huorong, 360) ou uma política corporativa/escolar bloqueia: verifique o registro de bloqueios, permita e instale novamente. Detalhes: install.log", zh: "Windows 拒绝写入映像劫持(IFEO)键值。拒绝访问通常表示安全软件（Defender 篡改防护、火绒、360）或单位/学校策略阻止了写入：请检查其拦截记录，允许后重新安装。详见 install.log", es: "Windows rechazó esta escritura de la clave de secuestro de imágenes (IFEO). 'Acceso denegado' suele significar que el software de seguridad (protección contra manipulación de Defender, Huorong, 360) o una política corporativa/escolar lo bloquea: consulta su registro de bloqueos, permítelo e instala de nuevo. Detalles: install.log", de: "Windows hat diese IFEO-Schreiboperation (Image-Hijack-Schlüssel) abgelehnt. 'Zugriff verweigert' bedeutet meist, dass Sicherheitssoftware (Defender-Schutz vor Manipulation, Huorong, 360) oder eine Firmen-/Schulrichtlinie blockiert: prüfen Sie das Blockierprotokoll, erlauben Sie den Zugriff und installieren Sie erneut. Details: install.log", fr: "Windows a refusé cette écriture de clé d'étournement d'image (IFEO). « Accès refusé » signifie généralement qu'un logiciel de sécurité (protection anti-altération de Defender, Huorong, 360) ou une stratégie d'entreprise/école le bloque : consultez son journal de blocages, autorisez puis réinstallez. Détails : install.log", tr: "Windows, görüntü ele geçirme (IFEO) anahtarının bu yazılmasını reddetti. 'Erişim reddedildi' genellikle güvenlik yazılımının (Defender kurcalama koruması, Huorong, 360) veya iş/okul politikasının yazmayı engellediğini gösterir: engelleme günlüğünü kontrol edip izin verin ve yeniden kurun. Ayrıntılar: install.log", tw: "Windows 拒絕寫入映像劫持(IFEO)機碼。存取拒絕通常表示安全性軟體（Defender 篡改防護、火絨、360）或公司/學校原則封鎖了寫入：請檢查其封鎖記錄，允許後重新安裝。詳見 install.log", uk: "Windows відмовив у записі ключа підміни зображень (IFEO). «Відмовлено в доступі» зазвичай означає, що запис блокують антивірус (захист від підробки Defender, Huorong, 360) або політика робочої/навчальної мережі: перевірте його журнал блокувань, дайте дозвіл і встановіть повторно. Деталі: install.log", pl: "Windows odmówił zapisu tego klucza przechwytywania programów (IFEO). Odmowa dostępu zwykle oznacza, że blokuje go program zabezpieczający (ochrona przed naruszeniami w Defenderze, Huorong, 360) albo zasady w pracy lub szkole: sprawdź jego dziennik blokad, zezwól na zapis i zainstaluj ponownie. Szczegóły: install.log"));
        }
        Err(e)
    }
}

pub(crate) fn run(prog: &str, args: &[&str]) -> Result<(), String> {
    out(prog, args).map(|_| ())
}

// Non-fatal failures of one install: shown as a count in the status line, spelled out in install.log.
pub(crate) static WARN: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn soft(what: &str, r: Result<(), String>) {
    if let Err(e) = r {
        WARN.lock().unwrap().push(format!("{what}: {e}"));
    }
}

pub(crate) fn program_data() -> PathBuf {
    PathBuf::from(winrust_common::launch::program_data_dir())
}

/// Start Menu shortcut: search and the bar's Start panel list Start Menu shortcuts only.
pub(crate) fn start_lnk(name: &str) -> PathBuf {
    program_data().join(format!(r"Microsoft\Windows\Start Menu\Programs\{name}.lnk"))
}

pub(crate) fn shortcut(lnk: &Path, target: &Path, args: &str) -> Result<(), String> {
    run("powershell", &["-NoProfile", "-Command", &format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.Arguments='{args}'; $s.Save()", lnk.display(), target.display())])
}

pub(crate) fn log(s: &str) {
    let d = program_data().join("plugin-launcher");
    // SYSTEM and admins append here: a folder another user made first must not stay theirs (a link in place of the log
    // would send the lines anywhere). A junction is removed, not followed: its target is somebody else's folder.
    if fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = fs::remove_dir(&d);
    }
    let _ = fs::create_dir_all(&d);
    static LOCK: std::sync::Once = std::sync::Once::new();
    LOCK.call_once(|| {
        let dir = d.display().to_string();
        let _ = run("icacls", &[&dir, "/setowner", "*S-1-5-32-544", "/Q"]);
        let _ = run("icacls", &[&dir, "/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-545:(OI)(CI)RX", "/Q"]);
    });
    let file = d.join("install.log");
    if fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = fs::remove_file(&file);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "[{t}] {s}"); // shortcut: unix seconds, no date formatting; upgrade if the log gets read by humans a lot
    }
}

pub(crate) fn reg_dword(key: &str, name: &str) -> Option<u32> {
    i18n::reg::dword(&out("reg", &["query", key, "/v", name]).ok()?)
}

/// A REG_SZ (or any string-like) value as text.
pub(crate) fn reg_str(key: &str, name: &str) -> Option<String> {
    i18n::reg::value(&out("reg", &["query", key, "/v", name]).ok()?).map(|(_, d)| d.to_string())
}

include!(concat!(env!("OUT_DIR"), "/payload.rs")); // PAYLOAD: the exes listed in payload.txt, embedded by build.rs

/// Update without rebuilding the launcher: from a cargo `target\release` build an exe in the repository's `payload\`
/// wins over the embedded copy (two levels up). Only that layout is trusted: a `payload\` next to the launcher could
/// be a user's Downloads folder, and an installer started from there must never unpack the user's exes into Program
/// Files and SYSTEM tasks.
pub(crate) fn disk_payload() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let d = exe.parent()?;
    d.ends_with(r"target\release").then(|| d.join(r"..\..\payload")).filter(|p| p.is_dir())
}

/// Unpacks the `need`ed bundled plugins, runs `f` on them, deletes them. The folder is under Program Files (admin-only writable),
/// not %TEMP%: a user-level process must not be able to swap an exe that is about to be installed as a SYSTEM task.
pub(crate) fn with_payload<T>(need: &[&str], f: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let d = program_files().join(format!("plugin-launcher-tmp-{}", std::process::id()));
    fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let disk = disk_payload();
    let unpack = |n: &&str| -> Result<(), String> {
        let bytes = PAYLOAD.iter().find(|(m, _)| m == n).ok_or(tf!("нет {n} в сборке", "{n} is missing from the build", ar: "{n} مفقود من الإصدار", ja: "{n} がビルドに含まれていません", pt: "{n} não está na compilação", zh: "构建中缺少 {n}", es: "falta {n} en la compilación", de: "{n} fehlt im Build", fr: "{n} est absent de la compilation", tr: "Derlemede {n} eksik", tw: "組建中缺少 {n}", uk: "{n} відсутній у збірці", pl: "w kompilacji brakuje {n}"))?.1;
        match disk.as_ref().map(|p| p.join(n)).filter(|p| p.is_file()) {
            Some(src) => {
                log(&tf!("{n}: из {}", "{n}: from {}", ar: "{n}: من {}", ja: "{n}: {} から", pt: "{n}: de {}", zh: "{n}：来自 {}", es: "{n}: desde {}", de: "{n}: aus {}", fr: "{n} : depuis {}", tr: "{n}: buradan {}", tw: "{n}：來自 {}", uk: "{n}: з {}", pl: "{n}: z {}", src.display()));
                fs::copy(src, d.join(n)).map(|_| ())
            }
            None => fs::write(d.join(n), bytes),
        }
        .map_err(|e| tf!("распаковка {n}: {e}", "unpacking {n}: {e}", ar: "فك ضغط {n}: {e}", ja: "{n} を展開中: {e}", pt: "descompactando {n}: {e}", zh: "正在解压 {n}：{e}", es: "desempaquetando {n}: {e}", de: "{n} wird entpackt: {e}", fr: "décompression de {n} : {e}", tr: "çıkarılıyor {n}: {e}", tw: "正在解壓縮 {n}：{e}", uk: "розпакування {n}: {e}", pl: "rozpakowywanie {n}: {e}"))
    };
    let r = need.iter().try_for_each(unpack).and_then(|_| f(&d));
    let _ = fs::remove_dir_all(&d);
    r
}

pub(crate) fn program_files() -> PathBuf {
    PathBuf::from(winrust_common::launch::program_files_dir())
}

// shortcut: Windows makes at most one restore point per 24 h and it needs System Protection on; failures are ignored.
pub(crate) fn checkpoint() -> Result<(), String> {
    // a stuck System Restore must not hold the whole install (#331); powershell is left to finish on its own
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(run("powershell", &["-NoProfile", "-Command", "Checkpoint-Computer -Description 'Plugin Launcher' -RestorePointType MODIFY_SETTINGS"])));
    rx.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or_else(|_| Err("Checkpoint-Computer: > 120 s".into()))
}

// Shared by the window and the command line, so both do exactly the same thing.
pub(crate) fn install_plugin(i: usize) -> Result<String, String> {
    let p = &PLUGINS[i];
    let (inst, uninst) = p.actions.ok_or(t!("установка недоступна", "installation is not available", ar: "التثبيت غير متوفر", ja: "インストールは利用できません", pt: "a instalação não está disponível", zh: "安装不可用", es: "la instalación no está disponible", de: "Installation nicht verfügbar", fr: "l’installation n’est pas disponible", tr: "yükleme maalesef mevcut değil", tw: "安裝功能無法使用", uk: "установлення недоступне", pl: "instalacja jest niedostępna"))?;
    init().inspect_err(|e| log(&tf!("{}: ОШИБКА {e}", "{}: ERROR {e}", ar: "{}: خطأ {e}", ja: "{}: エラー {e}", pt: "{}: ERRO {e}", zh: "{}：错误 {e}", es: "{}: ERROR {e}", de: "{}: FEHLER {e}", fr: "{} : ERREUR {e}", tr: "{}: HATA {e}", tw: "{}：錯誤 {e}", uk: "{}: ПОМИЛКА {e}", pl: "{}: BŁĄD {e}", p.name)))?; // before anything is written: no user, no install
    let was = (p.installed)(); // already installed = an update: a failure must not remove the working copy
    WARN.lock().unwrap().clear();
    // one per run is enough: Windows keeps at most one a day, and each try starts PowerShell
    static POINT: AtomicBool = AtomicBool::new(false);
    if !POINT.swap(true, Relaxed) {
        soft(t!("точка восстановления не создана", "restore point was not created", ar: "لم تُنشأ نقطة استعادة", ja: "復元ポイントを作成できませんでした", pt: "o ponto de restauração não foi criado", zh: "未创建还原点", es: "no se creó el punto de restauración", de: "Wiederherstellungspunkt wurde nicht erstellt", fr: "le point de restauration n’a pas été créé", tr: "geri yükleme noktası oluşturulmadı", tw: "未建立還原點", uk: "точку відновлення не створено", pl: "nie utworzono punktu przywracania"), checkpoint());
    }
    if let Err(e) = inst() {
        log(&tf!("{}: ОШИБКА {e}", "{}: ERROR {e}", ar: "{}: خطأ {e}", ja: "{}: エラー {e}", pt: "{}: ERRO {e}", zh: "{}：错误 {e}", es: "{}: ERROR {e}", de: "{}: FEHLER {e}", fr: "{} : ERREUR {e}", tr: "{}: HATA {e}", tw: "{}：錯誤 {e}", uk: "{}: ПОМИЛКА {e}", pl: "{}: BŁĄD {e}", p.name));
        if was {
            return Err(e);
        }
        let rollback = match uninst() {
            Ok(()) => t!("автоматический откат завершён", "automatic rollback completed", ar: "اكتمل التراجع التلقائي", ja: "自動ロールバックが完了しました", pt: "reversão automática concluída", zh: "自动回滚已完成", es: "reversión automática completada", de: "automatisches Zurücksetzen abgeschlossen", fr: "la restauration automatique est terminée", tr: "otomatik geri yüklersin diye halletik", tw: "自動復原已完成", uk: "автоматичний відкат завершено", pl: "ukończono automatyczne wycofanie zmian").to_string(),
            Err(u) => tf!("ошибка автоматического отката: {u}", "automatic rollback failed: {u}", ar: "فشل التراجع التلقائي: {u}", ja: "自動ロールバックに失敗しました: {u}", pt: "a reversão automática falhou: {u}", zh: "自动回滚失败：{u}", es: "falló la reversión automática: {u}", de: "automatisches Zurücksetzen fehlgeschlagen: {u}", fr: "échec de la restauration automatique : {u}", tr: "otomatik yüklersin diye yapacaktık hata aldık: {u}", tw: "自動復原失敗：{u}", uk: "помилка автоматичного відкату: {u}", pl: "automatyczne wycofanie zmian nie powiodło się: {u}"),
        };
        log(&format!("{}: {rollback}", p.name));
        return Err(format!("{e} ({rollback})"));
    }
    updater_sync(); // first install: the WinRust-update task appears (a failure is a warning)
    let w = WARN.lock().unwrap().clone();
    log(&format!("{}: {} {}", p.name, if was { t!("обновлён", "updated", ar: "محدّث", ja: "更新済み", pt: "atualizado", zh: "已更新", es: "actualizado", de: "aktualisiert", fr: "mis à jour", tr: "güncellendi", tw: "已更新", uk: "оновлено", pl: "zaktualizowano") } else { t!("установлен", "installed", ar: "مثبّت", ja: "インストール済み", pt: "instalado", zh: "已安装", es: "instalado", de: "installiert", fr: "installé", tr: "yüklendi", tw: "已安裝", uk: "установлено", pl: "zainstalowano") }, w.join(" | ")));
    let note = if w.is_empty() { String::new() } else { tf!(" Предупреждений: {} (см. %ProgramData%\\plugin-launcher\\install.log).", " Warnings: {} (see %ProgramData%\\plugin-launcher\\install.log).", ar: " التحذيرات: {} (راجع %ProgramData%\\plugin-launcher\\install.log).", ja: " 警告: {} 件 (%ProgramData%\\plugin-launcher\\install.log を参照)。", pt: " Avisos: {} (veja %ProgramData%\\plugin-launcher\\install.log).", zh: " 警告：{}（见 %ProgramData%\\plugin-launcher\\install.log）。", es: " Advertencias: {} (consulta %ProgramData%\\plugin-launcher\\install.log).", de: " Warnungen: {} (siehe %ProgramData%\\plugin-launcher\\install.log).", fr: " Avertissements : {} (voir %ProgramData%\\plugin-launcher\\install.log).", tr: " Uyarılar: {} (bkz. %ProgramData%\\plugin-launcher\\install.log).", tw: " 警告：{}（請參閱 %ProgramData%\\plugin-launcher\\install.log）。", uk: " Попереджень: {} (див. %ProgramData%\\plugin-launcher\\install.log).", pl: " Ostrzeżenia: {} (zobacz %ProgramData%\\plugin-launcher\\install.log).", w.len()) };
    Ok(format!("{} {}.{note}", p.name, if was { t!("обновлён", "updated", ar: "محدّث", ja: "更新済み", pt: "atualizado", zh: "已更新", es: "actualizado", de: "aktualisiert", fr: "mis à jour", tr: "güncellendi", tw: "已更新", uk: "оновлено", pl: "zaktualizowano") } else { t!("установлен", "installed", ar: "مثبّت", ja: "インストール済み", pt: "instalado", zh: "已安装", es: "instalado", de: "installiert", fr: "installé", tr: "yüklendi", tw: "已安裝", uk: "установлено", pl: "zainstalowano") }))
}

pub(crate) fn uninstall_plugin(i: usize) -> Result<String, String> {
    let p = &PLUGINS[i];
    let (_, uninst) = p.actions.ok_or(t!("удаление недоступно", "uninstall is not available", ar: "إلغاء التثبيت غير متوفر", ja: "アンインストールは利用できません", pt: "a desinstalação não está disponível", zh: "卸载不可用", es: "la desinstalación no está disponible", de: "Deinstallation nicht verfügbar", fr: "la désinstallation n’est pas disponible", tr: "gerikaldırma'n mümkün değil", tw: "解除安裝功能無法使用", uk: "видалення недоступне", pl: "odinstalowanie jest niedostępne"))?;
    WARN.lock().unwrap().clear();
    init_soft();
    uninst().inspect_err(|e| log(&tf!("{}: ОШИБКА удаления {e}", "{}: uninstall ERROR {e}", ar: "{}: خطأ في إلغاء التثبيت {e}", ja: "{}: アンインストール エラー {e}", pt: "{}: ERRO ao desinstalar {e}", zh: "{}：卸载错误 {e}", es: "{}: ERROR al desinstalar {e}", de: "{}: FEHLER bei der Deinstallation {e}", fr: "{} : ERREUR de désinstallation {e}", tr: "{}: kaldırma HATASI {e}", tw: "{}：解除安裝錯誤 {e}", uk: "{}: ПОМИЛКА видалення {e}", pl: "{}: BŁĄD odinstalowywania {e}", p.name)))?;
    updater_sync();
    let w = WARN.lock().unwrap().clone();
    log(&format!("{}: {} {}", p.name, t!("удалён", "removed", ar: "أُزيل", ja: "削除済み", pt: "removido", zh: "已移除", es: "quitado", de: "entfernt", fr: "supprimé", tr: "kaldırıldı", tw: "已移除", uk: "видалено", pl: "usunięto"), w.join(" | ")));
    let note = if w.is_empty() { String::new() } else { tf!(" Предупреждений: {} (см. %ProgramData%\\plugin-launcher\\install.log).", " Warnings: {} (see %ProgramData%\\plugin-launcher\\install.log).", ar: " التحذيرات: {} (راجع %ProgramData%\\plugin-launcher\\install.log).", ja: " 警告: {} 件 (%ProgramData%\\plugin-launcher\\install.log を参照)。", pt: " Avisos: {} (veja %ProgramData%\\plugin-launcher\\install.log).", zh: " 警告：{}（见 %ProgramData%\\plugin-launcher\\install.log）。", es: " Advertencias: {} (consulta %ProgramData%\\plugin-launcher\\install.log).", de: " Warnungen: {} (siehe %ProgramData%\\plugin-launcher\\install.log).", fr: " Avertissements : {} (voir %ProgramData%\\plugin-launcher\\install.log).", tr: " Uyarılar: {} (bkz. %ProgramData%\\plugin-launcher\\install.log).", tw: " 警告：{}（請參閱 %ProgramData%\\plugin-launcher\\install.log）。", uk: " Попереджень: {} (див. %ProgramData%\\plugin-launcher\\install.log).", pl: " Ostrzeżenia: {} (zobacz %ProgramData%\\plugin-launcher\\install.log).", w.len()) };
    Ok(tf!("{} удалён.{note}", "{} removed.{note}", ar: "أُزيل {}.{note}", ja: "{} を削除しました。{note}", pt: "{} removido.{note}", zh: "{} 已移除。{note}", es: "{} quitado.{note}", de: "{} entfernt.{note}", fr: "{} supprimé.{note}", tr: "{} kaldırıldı.{note}", tw: "{} 已移除。{note}", uk: "{} видалено.{note}", pl: "Usunięto {}.{note}", p.name))
}

/// Something of the plugin is still there although its main exe is gone (an antivirus took it): it must stay removable.
pub(crate) fn leftovers(name: &str) -> bool {
    let dir = match name {
        // its uninstall replays the journal; a folder alone proves nothing
        "rust-search" => return program_files().join(r"WinRust\journal\rust-search.txt").is_file(),
        "topbar" => bar_dir(),
        "wiztree" => wz_dir(),
        "photoview" => pv_dir(),
        "rust-settings" => st_dir(),
        "rust-shortcuts" => ks_dir(),
        "rust-explorer-app" => files_dir(),
        "wintools" => wt_dir(), // Notepad and the rest are still redirected to the exe that is gone
        "purge" => pu_dir(),
        _ => return false,
    };
    dir.is_dir()
}

pub(crate) fn rollback() -> Result<String, String> {
    WARN.lock().unwrap().clear();
    init_soft();
    // reverse install order: rust-explorer (which switched Explorer off) goes before topbar, else the session is left with no panel and no shell
    let errs: Vec<String> = PLUGINS.iter().rev().filter(|p| (p.installed)() || leftovers(p.name)).filter_map(|p| p.actions.and_then(|a| a.1().err().map(|e| format!("{}: {e}", p.name)))).collect();
    updater_sync(); // nothing left: the update task and the installer copy go too
    let warnings = WARN.lock().unwrap().join(" | ");
    let note = if warnings.is_empty() { "" } else {
        log(&format!("rollback: {warnings}"));
        t!(" Есть предупреждения (см. %ProgramData%\\plugin-launcher\\install.log).", " See warnings in %ProgramData%\\plugin-launcher\\install.log.", ar: " راجع التحذيرات في %ProgramData%\\plugin-launcher\\install.log.", ja: " 警告は %ProgramData%\\plugin-launcher\\install.log を参照してください。", pt: " Veja os avisos em %ProgramData%\\plugin-launcher\\install.log.", zh: " 警告请见 %ProgramData%\\plugin-launcher\\install.log。", es: " Consulta las advertencias en %ProgramData%\\plugin-launcher\\install.log.", de: " Warnungen siehe %ProgramData%\\plugin-launcher\\install.log.", fr: " Voir les avertissements dans %ProgramData%\\plugin-launcher\\install.log.", tr: " %ProgramData%\\plugin-launcher\\install.log dosyasındaki uyarıları inceleyin.", tw: " 請參閱 %ProgramData%\\plugin-launcher\\install.log 中的警告。", uk: " Див. попередження у %ProgramData%\\plugin-launcher\\install.log.", pl: " Zobacz ostrzeżenia w %ProgramData%\\plugin-launcher\\install.log.")
    };
    if errs.is_empty() {
        Ok(tf!("Все плагины удалены.{note}", "All plugins removed.{note}", ar: "أُزيلت كل المكونات الإضافية.{note}", ja: "すべてのプラグインを削除しました。{note}", pt: "Todos os plugins foram removidos.{note}", zh: "所有插件已移除。{note}", es: "Se quitaron todos los plugins.{note}", de: "Alle Plugins entfernt.{note}", fr: "Tous les composants ont été supprimés.{note}", tr: "Bütün pluginler yok edildi 💥.{note}", tw: "所有外掛程式已移除。{note}", uk: "Усі плагіни видалено.{note}", pl: "Usunięto wszystkie wtyczki.{note}"))
    } else {
        Err(format!("{}{note}", errs.join("; ")))
    }
}
