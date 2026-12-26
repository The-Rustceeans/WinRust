use crate::*;

pub(crate) const TASK: &str = "rs-search";

pub(crate) fn ps(script: &str) -> Result<String, String> {
    let o = std::process::Command::new(winrust_common::launch::system_program("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| winrust_common::tf!("не удалось запустить PowerShell: {e}", "cannot run powershell: {e}", ar: "تعذر تشغيل powershell: {e}", zh: "无法启动 PowerShell：{e}", ja: "PowerShell を起動できません：{e}", pt: "Falha ao iniciar o PowerShell: {e}", cs: "Nelze spustit PowerShell: {e}", de: "PowerShell konnte nicht gestartet werden: {e}", fr: "Impossible de lancer PowerShell : {e}", tr: "PowerShell başlatılamadı: {e}", ko: "PowerShell을 실행할 수 없습니다: {e}", tw: "無法執行 PowerShell：{e}", uk: "не вдалося запустити powershell: {e}", es: "no se puede ejecutar powershell: {e}", pl: "nie można uruchomić programu PowerShell: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).into_owned())
    }
}

/// Escapes a value for a PowerShell single-quoted literal (`'...'`), including Unicode single-quote
/// characters that PowerShell also parses as string delimiters.
fn ps_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push(c);
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
    }
    out
}

pub(crate) fn whoami_script(whoami: &str) -> String {
    format!("& '{}' /user /fo csv /nh", ps_escape(whoami))
}

pub(crate) fn install_dir() -> std::path::PathBuf {
    PathBuf::from(winrust_common::launch::program_files_dir()).join("rs-search")
}

pub(crate) fn system_cache_dir() -> std::path::PathBuf {
    PathBuf::from(winrust_common::launch::windows_dir()).join(r"System32\config\systemprofile\AppData\Local\rs-search")
}

/// Registers and starts one boot task per drive. A drive whose task was disabled (Task Scheduler, `Disable-ScheduledTask`)
/// stays disabled and is not started: reinstalling or updating must not bring back a drive the user turned off.
pub(crate) fn task_script(drives: &[char], exe: &str, sid: &str) -> String {
    assert!(drives.iter().all(char::is_ascii_alphabetic), "invalid drive letters: {drives:?}");
    assert!(winrust_common::reg::valid_sid(sid), "invalid SID: {sid}");
    let list = drives.iter().map(|d| format!("'{d}'")).collect::<Vec<_>>().join(",");
    let exe = ps_escape(exe);
    format!(
        "$off = @(Get-ScheduledTask -TaskName '{TASK}-*' -ErrorAction SilentlyContinue | Where-Object State -eq 'Disabled' | ForEach-Object TaskName); \
         Unregister-ScheduledTask -TaskName {TASK} -Confirm:$false -ErrorAction SilentlyContinue; \
         $t = New-ScheduledTaskTrigger -AtStartup; \
         $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -Priority 4 -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1); \
         foreach ($d in {list}) {{ \
           $n = \"{TASK}-$d\"; \
           $a = New-ScheduledTaskAction -Execute '{exe}' -Argument \"-d $d --serve --allow {sid}\"; \
           Register-ScheduledTask -TaskName $n -Action $a -Trigger $t -Settings $s -User SYSTEM -RunLevel Highest -Force | Out-Null; \
           if ($off -contains $n) {{ Disable-ScheduledTask -TaskName $n | Out-Null; \"off $d\" }} else {{ Start-ScheduledTask -TaskName $n }} \
         }}"
    )
}

/// Runs `rs --serve` for every fixed NTFS or ReFS drive at boot, as SYSTEM, from Program Files (admin-only writable:
/// a SYSTEM task must never run a binary from a user-writable folder). The installing user gets the pipes.
pub(crate) fn install() -> Result<(), String> {
    // the installer passes the signed-in user's SID when UAC was answered with another administrator
    let (sid, who) = match env::var(winrust_common::reg::SID_ENV).ok().filter(|s| winrust_common::reg::valid_sid(s)) {
        Some(sid) => (sid, String::new()),
        None => {
            let who = ps(&whoami_script(&winrust_common::launch::system_program("whoami")))?;
            (who.trim().rsplit('"').nth(1).unwrap_or("").to_string(), who) // "DOM\user","S-1-5-..."
        }
    };
    if !winrust_common::reg::valid_sid(&sid) {
        return Err(winrust_common::tf!("не удалось определить ваш SID по данным: {who}", "cannot determine your SID from: {who}", ar: "تعذر تحديد SID الخاص بك من: {who}", zh: "无法从以下信息确定用户 SID：{who}", ja: "SID を特定できません：{who}", pt: "Não foi possível identificar seu SID em: {who}", cs: "Nelze určit SID uživatele z: {who}", de: "Benutzer-SID konnte nicht ermittelt werden: {who}", fr: "Impossible de déterminer votre SID à partir de : {who}", tr: "SID belirlenemedi: {who}", ko: "사용자 SID를 확인할 수 없습니다: {who}", tw: "無法從以下內容判斷你的 SID：{who}", uk: "не вдалося визначити ваш SID із: {who}", es: "no se puede determinar tu SID a partir de: {who}", pl: "nie można ustalić identyfikatora SID na podstawie: {who}"));
    }
    let drives = fixed_indexed_drives();
    if drives.is_empty() {
        return Err(winrust_common::t!("не найдены локальные диски NTFS или ReFS", "no fixed NTFS or ReFS drives found", zh: "未找到使用 NTFS 或 ReFS 的固定磁盘", ja: "NTFS または ReFS の固定ドライブが見つかりません", pt: "Nenhuma unidade fixa NTFS ou ReFS encontrada", cs: "Nenalezen žádný pevný disk NTFS ani ReFS", de: "Keine lokalen NTFS- oder ReFS-Laufwerke gefunden", fr: "Aucun lecteur fixe NTFS ou ReFS trouvé", tr: "Sabit NTFS veya ReFS sürücüsü bulunamadı", ko: "NTFS 또는 ReFS 고정 드라이브를 찾을 수 없습니다", tw: "找不到使用 NTFS 或 ReFS 的固定式磁碟機", uk: "не знайдено фіксованих дисків NTFS або ReFS", es: "no se encontraron unidades NTFS o ReFS fijas", pl: "nie znaleziono stałych dysków NTFS ani ReFS").into());
    }
    let _ = ps(&format!("Get-ScheduledTask -TaskName '{TASK}*' -ErrorAction SilentlyContinue | Stop-ScheduledTask; Start-Sleep 1"));
    let dir = install_dir();
    let dst = dir.join("rs.exe");
    let me = env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| winrust_common::tf!("{}: {e} (запустите от имени администратора)", "{}: {e} (run as admin)", ar: "{}: {e} (شغّل كمسؤول)", zh: "{}：{e}（请以管理员身份运行）", ja: "{}: {e}（管理者として実行してください）", pt: "{}: {e} (execute como administrador)", cs: "{}: {e} (spusťte jako správce)", de: "{}: {e} (als Administrator ausführen)", fr: "{} : {e} (exécutez en tant qu’administrateur)", tr: "{}: {e} (yönetici olarak çalıştırın)", ko: "{}: {e} (관리자 권한으로 실행하세요)", tw: "{}：{e}（請以系統管理員身分執行）", uk: "{}: {e} (запустіть від імені адміністратора)", es: "{}: {e} (ejecuta como administrador)", pl: "{}: {e} (uruchom jako administrator)", dir.display()))?;
    if me.canonicalize().ok() != dst.canonicalize().ok() {
        std::fs::copy(&me, &dst).map_err(|e| winrust_common::tf!("ошибка копирования в {}: {e}", "copy to {}: {e}", ar: "النسخ إلى {}: {e}", zh: "复制到 {} 失败：{e}", ja: "{} へコピーできません：{e}", pt: "Erro ao copiar para {}: {e}", cs: "Chyba při kopírování do {}: {e}", de: "Fehler beim Kopieren nach {}: {e}", fr: "Échec de la copie vers {} : {e}", tr: "{} konumuna kopyalanamadı: {e}", ko: "{}에 복사하지 못했습니다: {e}", tw: "無法複製到 {}：{e}", uk: "копіювання до {}: {e}", es: "copiar a {}: {e}", pl: "kopiowanie do {}: {e}", dst.display()))?;
    }
    let off: Vec<String> = ps(&task_script(&drives, &dst.display().to_string(), &sid))?.lines().filter_map(|l| l.trim().strip_prefix("off ")).map(|d| format!("{d}:")).collect();
    let names: Vec<String> = drives.iter().map(|d| format!("{d}:")).filter(|d| !off.contains(d)).collect();
    println!("{}", winrust_common::tf!("установлено в {} для {} и запущено. Автозапуск при загрузке. Поиск: rs <запрос>", "installed to {} for {} and started; runs at every boot. Query with: rs <term>", ar: "ثُبّت في {} لـ{} وبُدئ؛ يعمل عند كل إقلاع. للاستعلام: rs <term>", zh: "已安装到 {}，为 {} 启动服务并设为开机启动。查询命令：rs <关键词>", ja: "{} にインストールし、{} 用に開始しました。起動時に自動実行します。検索: rs <検索語>", pt: "Instalado em {} para {} e iniciado. Inicia com o sistema. Pesquisa: rs <termo>", cs: "Nainstalováno do {} pro {} a spuštěno. Spouští se se systémem. Hledání: rs <výraz>", de: "Unter {} für {} installiert und gestartet. Startet bei jedem Systemstart. Suche: rs <Suchbegriff>", fr: "Installation dans {} pour {} effectuée. Démarrage automatique activé. Recherche : rs <terme>", tr: "{} konumuna {} için kuruldu ve başlatıldı. Her açılışta çalışır. Arama: rs <terim>", ko: "{}에 설치하고 {}용 서비스를 시작했습니다. 부팅 시 자동 실행됩니다. 검색: rs <검색어>", tw: "已安裝至 {}，並啟動 {} 的搜尋服務。服務會在每次開機時啟動。查詢方式：rs <關鍵字>", uk: "встановлено до {} для {} і запущено; запускається під час кожного завантаження. Запит: rs <term>", es: "instalado en {} para {} e iniciado; se ejecuta en cada arranque. Consulta con: rs <term>", pl: "zainstalowano w {} dla {} i uruchomiono; działa przy każdym rozruchu. Wyszukuj przez: rs <fraza>", dst.display(), names.join(" ")));
    if !off.is_empty() {
        println!("{}", winrust_common::tf!("оставлены отключёнными: {}", "kept disabled: {}", ar: "أُبقي معطلًا: {}", zh: "保持禁用：{}", ja: "無効のまま：{}", pt: "Permanecem desativados: {}", cs: "Zůstává vypnuto: {}", de: "Weiterhin deaktiviert: {}", fr: "Désactivation maintenue : {}", tr: "Devre dışı tutuldu: {}", ko: "비활성 상태 유지: {}", tw: "維持停用：{}", uk: "залишено вимкненим: {}", es: "se mantiene desactivado: {}", pl: "pozostawiono wyłączone: {}", off.join(" ")));
    }
    Ok(())
}

pub(crate) fn uninstall_script() -> String {
    format!("Get-ScheduledTask -TaskName '{TASK}*' -ErrorAction SilentlyContinue | ForEach-Object {{ Stop-ScheduledTask -InputObject $_; Unregister-ScheduledTask -InputObject $_ -Confirm:$false }}; Start-Sleep 1")
}

pub(crate) fn uninstall() -> Result<(), String> {
    ps(&uninstall_script())?;
    let _ = std::fs::remove_dir_all(install_dir());
    // the service's saved indexes live in SYSTEM's profile
    let _ = std::fs::remove_dir_all(system_cache_dir());
    println!("{}", winrust_common::t!("удалено", "uninstalled", zh: "已卸载", ja: "アンインストールしました", pt: "Desinstalado", cs: "Odinstalováno", de: "Deinstalliert", fr: "Désinstallation terminée", tr: "Kaldırıldı", ko: "제거됨", tw: "已解除安裝", uk: "видалено", ar: "أُلغي التثبيت", es: "desinstalado", pl: "odinstalowano"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_script_escapes_single_quotes_in_exe() {
        let s = task_script(&['C'], r"C:\Program Files\O'Brien’s\rs.exe", "S-1-5-21-1-2-3-1001");
        assert!(s.contains(r"-Execute 'C:\Program Files\O''Brien’’s\rs.exe'"), "{s}");
    }

    #[test]
    fn whoami_script_quotes_full_path_and_escapes_quotes() {
        assert_eq!(whoami_script(r"C:\Windows\System32\whoami.exe"), r"& 'C:\Windows\System32\whoami.exe' /user /fo csv /nh");
        assert_eq!(whoami_script(r"C:\Win's\System32\whoami.exe"), r"& 'C:\Win''s\System32\whoami.exe' /user /fo csv /nh");
    }

    #[test]
    #[should_panic(expected = "invalid drive letters")]
    fn task_script_rejects_non_letter_drive() {
        let _ = task_script(&['C', '\''], r"C:\Program Files\rs-search\rs.exe", "S-1-5-21-1-2-3-1001");
    }

    #[test]
    #[should_panic(expected = "invalid SID")]
    fn task_script_rejects_invalid_sid() {
        let _ = task_script(&['C'], r"C:\Program Files\rs-search\rs.exe", "S-1-5-21-1\"; calc");
    }

    #[test]
    fn install_and_uninstall_scripts_cover_ntfs_and_refs_drives() {
        let install = task_script(&['C', 'E'], r"C:\Program Files\rs-search\rs.exe", "S-1-5-21-1-2-3-1001");
        assert!(install.contains("foreach ($d in 'C','E')"), "{install}");
        assert!(install.contains(r#"$n = "rs-search-$d""#), "{install}");
        assert!(install.contains(r#"-Argument "-d $d --serve --allow S-1-5-21-1-2-3-1001""#), "{install}");
        let un = uninstall_script();
        assert!(un.contains("Get-ScheduledTask -TaskName 'rs-search*'"), "{un}");
        assert!(un.contains("Unregister-ScheduledTask"), "{un}");
    }

    #[test]
    fn install_paths_ignore_bogus_environment() {
        let root = std::env::temp_dir().join(format!("rs-install-paths-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "install::tests::install_paths_ignore_bogus_environment_child"])
            .env("RS_TEST_BOGUS_PF", root.join("ProgramFiles"))
            .env("RS_TEST_BOGUS_WIN", root.join("Windows"))
            .status()
            .unwrap();
        assert!(status.success(), "child test failed");
    }

    #[test]
    #[ignore = "run by install_paths_ignore_bogus_environment with bogus environment variables"]
    fn install_paths_ignore_bogus_environment_child() {
        let bogus_pf = PathBuf::from(std::env::var_os("RS_TEST_BOGUS_PF").expect("bogus ProgramFiles"));
        let bogus_win = PathBuf::from(std::env::var_os("RS_TEST_BOGUS_WIN").expect("bogus Windows"));
        unsafe {
            std::env::set_var("ProgramFiles", &bogus_pf);
            std::env::set_var("SystemRoot", &bogus_win);
            std::env::set_var("windir", &bogus_win);
            std::env::remove_var("RS_TEST_BOGUS_PF");
            std::env::remove_var("RS_TEST_BOGUS_WIN");
        }
        assert_eq!(std::env::var_os("ProgramFiles").as_deref(), Some(bogus_pf.as_os_str()));
        assert_eq!(std::env::var_os("SystemRoot").as_deref(), Some(bogus_win.as_os_str()));
        assert_eq!(install_dir(), PathBuf::from(winrust_common::launch::program_files_dir()).join("rs-search"));
        assert!(!install_dir().starts_with(&bogus_pf));
        assert_eq!(system_cache_dir(), PathBuf::from(winrust_common::launch::windows_dir()).join(r"System32\config\systemprofile\AppData\Local\rs-search"));
        assert!(!system_cache_dir().starts_with(&bogus_win));
    }
}

