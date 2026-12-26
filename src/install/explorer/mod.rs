//! rust-explorer: the file manager that replaces Explorer as folder handler and (with rs-shell) as the shell.
use crate::*;
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, RRF_RT_REG_DWORD,
    RegCloseKey, RegDeleteValueW, RegFlushKey, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};

mod dword_snapshot;
mod guests;
mod service_control;
mod service_state;
use dword_snapshot::{Dword, backup_and_set, restore, restore_once};
use service_control::{change_start, current_state, ensure_state, is_stopped};

pub(crate) fn rx_dir() -> PathBuf {
    program_files().join("rust-explorer")
}

// ---------- rust-explorer: file manager + Explorer replacement ----------
//
// Install: our files in Program Files, folders / drives opened from any program go to rust-explorer (HKCU class verbs of the
// installing user), rs-shell --overlay starts at sign-in and, with the ReplaceExplorer switch, ends the shell Explorer once topbar
// and the rust-explorer desktop are on screen. AutoRestartShell is set to 0 so Windows does not bring Explorer back.
// Uninstall puts everything back and starts Explorer again. rs-shell itself hands the session back to Explorer if topbar dies.
pub(crate) const RX_STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rust-explorer";
const RX_USER_SID: &str = "UserSid";
pub(crate) const WINLOGON_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
const RX_SETUP_PENDING: Dword<'static> = (RX_STATE, "SetupPending");
const AUTO_RESTART_SHELL: dword_snapshot::OptionalDwordBackup<'static> = dword_snapshot::OptionalDwordBackup {
    target: (WINLOGON_KEY, "AutoRestartShell"),
    saved: (RX_STATE, "AutoRestartShell"),
    absent: (RX_STATE, "AutoRestartShellAbsent"),
};
const MISSING_AUTO_RESTART_BACKUP: Tr = Tr(
    "нет копии AutoRestartShell: значение оставлено как есть",
    "no AutoRestartShell backup: the value was left in place",
    "AutoRestartShell のバックアップがないため、現在の値を維持しました",
    "não há backup de AutoRestartShell; o valor atual foi mantido",
    "未备份 AutoRestartShell；已保留当前值",
);
pub(crate) const RX_SWITCH: &str = r"HKCU\Software\rs-shell";
pub(crate) const RX_FOLDERS: [&str; 3] = [r"HKCU\Software\Classes\Directory\shell\open", r"HKCU\Software\Classes\Folder\shell\open", r"HKCU\Software\Classes\Drive\shell\open"];

mod folder_backup;
mod folder_bindings;
mod service_trim;

pub(crate) use folder_bindings::rx_folders_bak;
use folder_bindings::{clear_remaining_our_bindings, clear_user_switches, ensure_user_hive_loaded, export_folder_binding, export_sids, folder_verb_exists, our_folder_binding, restore_folder_bindings};
use service_trim::{
    apply_service_trim, give_back_services, restore_service_trim, trim_read, trim_registry_error, trim_subkey,
    trim_write,
};

pub(crate) fn rx_lnk() -> PathBuf {
    program_data().join(r"plugin-launcher\rs-overlay.lnk")
}

fn remove_dword((key, name): Dword<'_>) -> Result<(), String> {
    let subkey = trim_subkey(key);
    let value_name = wide(name);
    let mut handle = null_mut();
    let code = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut handle) };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(()),
        ERROR_SUCCESS => {}
        _ => return Err(trim_registry_error(key, name, code)),
    }
    let code = unsafe { RegDeleteValueW(handle, value_name.as_ptr()) };
    unsafe { RegCloseKey(handle) };
    if !matches!(code, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
        return Err(trim_registry_error(key, name, code));
    }
    if trim_read((key, name))?.is_some() {
        return Err(tf!("{key}: не удалось подтвердить удаление {name}", "{key}: could not verify the deletion of {name}", ar: "{key}: تعذر التحقق من حذف {name}", es: "{key}: no se pudo comprobar la eliminación de {name}", de: "{key}: Löschen von {name} konnte nicht überprüft werden", fr: "{key} : impossible de vérifier la suppression de {name}", tr: "{key}: silme işlemi doğrulanamadı {name}", tw: "{key}：無法驗證 {name} 的刪除結果", uk: "{key}: не вдалося підтвердити видалення {name}", it: "{key}: impossibile verificare l'eliminazione di {name}"));
    }
    Ok(())
}

pub(crate) fn rx_installed() -> bool {
    // An interrupted or damaged installation can still have registry changes to undo.
    rx_dir().join("rust-explorer.exe").is_file()
        || !matches!(AUTO_RESTART_SHELL.load(trim_read), Ok(None))
}

/// Installed programs that stop working once Explorer is replaced, as a note for the question before the install.
/// Per-user installs are looked up in every signed-in user's hive: the elevated account may be another one.
pub(crate) fn rx_guests_note() -> Option<String> {
    use i18n::reg::{get_text, subkeys};
    let list = r"Microsoft\Windows\CurrentVersion\Uninstall";
    let mut roots = vec![format!(r"HKLM\SOFTWARE\{list}"), format!(r"HKLM\SOFTWARE\WOW6432Node\{list}")];
    roots.extend(subkeys("HKU").iter().map(|user| format!(r"HKU\{user}\Software\{list}")));
    guests::note(roots.iter().flat_map(|r| subkeys(r).into_iter().filter_map(move |k| get_text(&format!(r"{r}\{k}"), "DisplayName"))))
}

fn mismatched_exports_msg() -> String {
    t!("копии привязок папок относятся к разным учётным записям", "folder backup exports belong to different user accounts", ar: "تنتمي ملفات تصدير النسخ الاحتياطية للمجلدات إلى حسابات مستخدمين مختلفة", ja: "フォルダー関連付けのバックアップが異なるアカウントに属しています", pt: "os backups de associação de pastas pertencem a contas diferentes", zh: "文件夹关联备份属于不同的用户帐户", es: "las copias de asociaciones de carpetas pertenecen a distintas cuentas de usuario", de: "Ordnerzuordnungs-Sicherungen gehören zu verschiedenen Benutzerkonten", fr: "les sauvegardes d’associations de dossiers appartiennent à des comptes différents", tr: "klasör bağlama yedekleri farklı kullanıcı hesaplarına ait", tw: "資料夾關聯備份屬於不同的使用者帳戶", uk: "резервні копії прив’язок тек належать різним обліковим записам", cs: "zálohy přiřazení složek patří různým uživatelským účtům", ko: "폴더 연결 백업이 서로 다른 사용자 계정에 속해 있습니다", it: "le esportazioni di backup delle cartelle appartengono ad account utente diversi").into()
}

pub(crate) fn rx_install() -> Result<(), String> {
    // Honor a GPO-pinned shell: do not replace Explorer when an administrator has set a custom user interface.
    if winrust_common::policy::shell_is_gpo_managed(&winrust_common::policy::read_shell_policy()) {
        WARN.lock().unwrap().push(t!(
            "оболочка задана политикой (GPO): замена Explorer пропущена",
            "the shell is set by policy (GPO): replacing Explorer was skipped", ar: "الصدفة مضبوطة بالنهج (GPO): تم تخطي استبدال مستكشف الملفات", ja: "シェルはポリシー (GPO) で設定されています: Explorer の置き換えをスキップしました", pt: "o shell é definido por política (GPO): a substituição do Explorer foi ignorada", zh: "shell 由策略 (GPO) 设置：已跳过替换 Explorer", es: "el shell está definido por una política (GPO): se omitió la sustitución del Explorador", de: "die Shell ist durch eine Richtlinie (GPO) festgelegt: das Ersetzen des Explorers wurde übersprungen", fr: "l’interpréteur est défini par une stratégie (GPO) : le remplacement de l’Explorateur a été ignoré", tr: "kabuk bir ilke (GPO) tarafından ayarlanmış: Explorer'ın değiştirilmesi atlandı", tw: "殼層由原則 (GPO) 設定：已跳過取代檔案總管", uk: "оболонку задано політикою (GPO): заміну Провідника пропущено", it: "la shell è impostata da un criterio (GPO): la sostituzione di Explorer è stata saltata"
        ).into());
        return Ok(());
    }
    if !bar_dir().join("topbar.exe").is_file() {
        return Err(t!("сначала установите topbar: без него после отключения Explorer не будет панели", "install topbar first: without it there will be no bar after Explorer is disabled", ar: "ثبّت topbar أولًا: فبدونه لن يكون هناك شريط بعد تعطيل مستكشف الملفات", ja: "先に topbar をインストールしてください。ないとエクスプローラーを無効にした後にバーがなくなります", pt: "instale a topbar primeiro: sem ela não haverá barra depois que o Explorer for desativado", zh: "请先安装 topbar：否则禁用 Explorer 后将没有任务栏", es: "instala primero la topbar: sin ella no habrá barra cuando se desactive el Explorador", de: "Installieren Sie zuerst topbar: Ohne topbar gibt es nach dem Deaktivieren des Explorers keine Leiste", fr: "installez d’abord topbar : sans lui, aucune barre ne sera disponible après la désactivation de l’Explorateur", tr: "önce üst çubuğu yükleyin: Bu yükleme olmazsa, Explorer devre dışı bırakıldıktan sonra çubuğa veda etmeniz gerekecek", tw: "請先安裝 topbar：否則停用檔案總管後將沒有工作列", uk: "спочатку встановіть topbar: без неї після вимкнення Провідника не буде панелі", it: "installa prima topbar: senza, dopo la disattivazione di Explorer non ci sarà alcuna barra").into());
    }
    // An older installation may already have applied the tweaks without saving the originals.
    let has_snapshot = AUTO_RESTART_SHELL.load(trim_read)?.is_some();
    let setup_pending = trim_read(RX_SETUP_PENDING)? == Some(1);
    let first_setup = setup_pending || (!rx_dir().join("rust-explorer.exe").is_file() && !has_snapshot);
    let session_sid = init()?.sid.as_str();
    let saved_sid = winrust_common::reg::get_text(RX_STATE, RX_USER_SID);
    let sid = folder_backup::resolve_target_sid(saved_sid.as_deref(), &export_sids(), Some(session_sid))
        .ok_or_else(mismatched_exports_msg)?;
    let sid = sid.as_str();
    ensure_user_hive_loaded(sid)?;
    let mut stopped = false;
    let r = with_payload(&["rust-explorer.exe", "rs-shell.exe"], |d| {
        // an antivirus may delete a freshly unpacked exe: find out before the running copies are stopped
        for n in ["rust-explorer.exe", "rs-shell.exe"] {
            staged(&d.join(n))?;
        }
        for n in ["rs-shell.exe", "rust-explorer.exe"] {
            let _ = run("taskkill", &["/f", "/im", n]); // an update: a running exe cannot be overwritten
        }
        stopped = true;
        fs::create_dir_all(rx_dir()).map_err(|e| e.to_string())?;
        if first_setup && !setup_pending {
            run("reg", &["add", RX_STATE, "/f"])?;
            trim_write(RX_SETUP_PENDING, 1)?;
        }
        let (fm, sh) = (rx_dir().join("rust-explorer.exe"), rx_dir().join("rs-shell.exe"));
        put(&d.join("rust-explorer.exe"), &fm)?;
        put(&d.join("rs-shell.exe"), &sh)?;
        // folders and drives opened by other programs, the desktop, Win+R: rust-explorer. DelegateExecute is emptied on purpose:
        // while it is set, Windows ignores the command and uses Explorer's built-in handler.
        // Another file manager's verbs (Directory Opus, Total Commander) are exported first, once, and imported back on uninstall.
        for (i, k) in RX_FOLDERS.iter().enumerate() {
            let bak = rx_folders_bak(i);
            let exists = bak.try_exists().map_err(|e| format!("{}: {e}", bak.display()))?;
            if exists || (folder_verb_exists(sid, k)? && !our_folder_binding(sid, k)?) {
                if !exists {
                    export_folder_binding(&i18n::reg::for_user(k, sid), &bak)?;
                }
                // Check the same format and scope that uninstall requires before replacing a binding.
                let bytes = fs::read(&bak).map_err(|e| format!("{}: {e}", bak.display()))?;
                let verb = k.strip_prefix("HKCU\\").expect("per-user folder binding");
                folder_backup::retarget(&bytes, sid, verb).map_err(|e| format!("{}: {e}", bak.display()))?;
            }
        }
        // Save the baseline after staging the files, immediately before the first shell change.
        if first_setup && !has_snapshot {
            AUTO_RESTART_SHELL.capture(trim_read, trim_write)?;
        }
        if !winrust_common::reg::set_text(RX_STATE, RX_USER_SID, sid) {
            return Err(tf!(r"{RX_STATE}\{RX_USER_SID}: не удалось сохранить SID пользователя", r"{RX_STATE}\{RX_USER_SID}: could not save the user SID", ar: "{RX_STATE}\\{RX_USER_SID}: تعذر حفظ SID للمستخدم", ja: r"{RX_STATE}\{RX_USER_SID}: ユーザー SID を保存できませんでした", pt: r"{RX_STATE}\{RX_USER_SID}: não foi possível salvar o SID do usuário", zh: r"{RX_STATE}\{RX_USER_SID}：无法保存用户 SID", es: r"{RX_STATE}\{RX_USER_SID}: no se pudo guardar el SID del usuario", de: r"{RX_STATE}\{RX_USER_SID}: Benutzer-SID konnte nicht gespeichert werden", fr: "{RX_STATE}\\{RX_USER_SID}\u{00a0}: impossible d’enregistrer le SID utilisateur", tr: r"{RX_STATE}\{RX_USER_SID}: kullanıcı SID değeri kaydedilemedi", tw: r"{RX_STATE}\{RX_USER_SID}：無法儲存使用者 SID", uk: r"{RX_STATE}\{RX_USER_SID}: не вдалося зберегти SID користувача", cs: r"{RX_STATE}\{RX_USER_SID}: nepodařilo se uložit SID uživatele", ko: r"{RX_STATE}\{RX_USER_SID}: 사용자 SID를 저장하지 못했습니다", it: "{RX_STATE}\\{RX_USER_SID}: impossibile salvare il SID dell'utente"));
        }
        for k in RX_FOLDERS {
            let key = i18n::reg::for_user(k, sid);
            let c = format!(r"{key}\command");
            run("reg", &["add", &c, "/ve", "/t", "REG_SZ", "/d", &format!("\"{}\" \"%1\"", fm.display()), "/f"])?;
            run("reg", &["add", &c, "/v", "DelegateExecute", "/t", "REG_SZ", "/d", "", "/f"])?;
        }
        // A logon task starts the overlay right at sign-in; Explorer runs the Run key only after its own startup delay (~20 s of
        // plain Windows on screen). Limited run level: the shell side must never run elevated. Fallback: the Run key.
        let run_key = i18n::reg::for_user(RUN_KEY, sid);
        let switch_key = i18n::reg::for_user(RX_SWITCH, sid);
        let task_ok = crate::task::Task { name: "rs-overlay", exe: &sh, args: "--overlay", user: Some(sid), highest: false, when: crate::task::When::Logon }.register().is_ok();
        if task_ok {
            let _ = run("reg", &["delete", &run_key, "/v", "rs-overlay", "/f"]);
        } else {
            WARN.lock().unwrap().push(t!("задача rs-overlay не создана: запуск через Run, с задержкой Windows", "rs-overlay task was not created: it starts via Run, with a Windows startup delay", ar: "لم تُنشأ مهمة rs-overlay: فهي تبدأ عبر Run، مع تأخير بدء تشغيل Windows", ja: "rs-overlay タスクを作成できませんでした: Windows の起動遅延付きで Run 経由で起動します", pt: "a tarefa rs-overlay não foi criada: ela inicia pelo Run, com o atraso de inicialização do Windows", zh: "rs-overlay 计划任务未创建：它将通过 Run 启动，会有 Windows 启动延迟", es: "no se creó la tarea rs-overlay: se inicia mediante Run, con el retraso de inicio de Windows", de: "Aufgabe rs-overlay wurde nicht erstellt: Sie startet über Run, mit Windows-Startverzögerung", fr: "la tâche rs-overlay n’a pas été créée : elle démarre via Run, avec un délai au démarrage de Windows", tr: "rs-overlay görevi oluşturulmadı: Bu görev, “Çalıştır” üzerinden başlatılıyor ve Windows’un açılışında bir gecikme yaşanıyor", tw: "未建立 rs-overlay 排程工作：它將透過 Run 機碼啟動，並會有 Windows 啟動延遲", uk: "завдання rs-overlay не створено: запуск через Run, із затримкою Windows", it: "l'attività rs-overlay non è stata creata: si avvia tramite Run, con il ritardo di avvio di Windows").into());
            run("reg", &["add", &run_key, "/v", "rs-overlay", "/t", "REG_SZ", "/d", &format!("\"{}\" --overlay", sh.display()), "/f"])?;
        }
        // on by default, but an update keeps the user's choice: turning it off in the gear menu must survive a reinstall
        if first_setup || winrust_common::reg::get_dword(&switch_key, "ReplaceExplorer").is_none() {
            run("reg", &["add", &switch_key, "/v", "ReplaceExplorer", "/t", "REG_DWORD", "/d", "1", "/f"])?;
        }
        if first_setup || has_snapshot {
            trim_write(AUTO_RESTART_SHELL.target, 0)?;
        } else {
            WARN.lock().unwrap().push(MISSING_AUTO_RESTART_BACKUP.get().into());
        }
        give_back_services();
        if first_setup {
            apply_service_trim();
            remove_dword(RX_SETUP_PENDING)?;
        }
        // the bar's Start panel and the search list Start Menu shortcuts only: without one rust-explorer has no entry (and no icon) there
        soft(t!("ярлык «Rust Explorer» в меню Пуск не создан", "Start menu shortcut 'Rust Explorer' was not created", ar: "لم يُنشأ اختصار قائمة ابدأ 'Rust Explorer'", ja: "スタート メニューのショートカット「Rust Explorer」を作成できませんでした", pt: "O atalho 'Rust Explorer' do menu Iniciar não foi criado", zh: "开始菜单快捷方式「Rust Explorer」未创建", es: "no se creó el acceso directo «Rust Explorer» del menú Inicio", de: "Die Startmenü-Verknüpfung „Rust Explorer“ wurde nicht erstellt", fr: "le raccourci « Rust Explorer » du menu Démarrer n’a pas été créé", tr: "Başlat menüsünde 'Rust Explorer' oluşturamadım", tw: "未建立「開始」功能表捷徑「Rust Explorer」", uk: "ярлик «Rust Explorer» у меню «Пуск» не створено", it: "il collegamento 'Rust Explorer' nel menu Start non è stato creato"), shortcut(&start_lnk("Rust Explorer"), &fm, ""));
        // Start it now, with the user's normal token. The logon task does exactly that (the user's limited token, --overlay);
        // `explorer.exe <shortcut>` is only the fallback: with Explorer not the shell it shows "File system error
        // (-2147219195)" instead of opening the shortcut.
        let lnk = rx_lnk();
        let _ = fs::create_dir_all(lnk.parent().unwrap());
        soft(t!("overlay не запущен сейчас: он стартует при следующем входе", "overlay is not running now: it starts at the next logon", ar: "التراكب لا يعمل الآن: سيبدأ عند تسجيل الدخول التالي", ja: "オーバーレイは現在動作していません: 次回のログオン時に起動します", pt: "o overlay não está em execução agora: ele inicia no próximo logon", zh: "rs-overlay 当前未运行：它会在下次登录时启动", es: "el overlay no está en marcha ahora: se iniciará en el próximo inicio de sesión", de: "overlay läuft derzeit nicht: Es startet bei der nächsten Anmeldung", fr: "la surcouche n’est pas active pour le moment : elle démarrera à la prochaine ouverture de session", tr: "Arayüz şuan çalışmıyor:bir sonraki açışında belki gözükür", tw: "overlay 目前未執行：它將在下次登入時啟動", uk: "overlay зараз не запущено: він стартує під час наступного входу", it: "l'overlay non è in esecuzione ora: si avvia al prossimo accesso"), shortcut(&lnk, &sh, "--overlay"));
        if !(task_ok && crate::task::run("rs-overlay").is_ok()) {
            let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(&lnk).spawn();
        }
        Ok(())
    });
    // An update that failed after the overlay was stopped (the antivirus took the new rs-shell.exe, a registry write was
    // denied): start the installed one again instead of leaving the session without its desktop until the next sign-in.
    if r.is_err() && stopped && !first_setup && rx_dir().join("rs-shell.exe").is_file() && crate::task::run("rs-overlay").is_err() {
        let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(rx_lnk()).spawn();
    }
    r
}

pub(crate) fn rx_uninstall() -> Result<(), String> {
    let has_snapshot = AUTO_RESTART_SHELL.load(trim_read)?.is_some();
    if !has_snapshot && trim_read(RX_SETUP_PENDING)? == Some(1) {
        // The installer writes the shell associations only after it captures the baseline.
        let dir = rx_dir();
        match fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", dir.display())),
        }
        return remove_dword(RX_SETUP_PENDING);
    }
    if !has_snapshot && !rx_dir().join("rust-explorer.exe").is_file() {
        return Ok(());
    }
    let service_restore = restore_service_trim();
    // Windows may restart its shell again; our hooks off; then the shell back, unelevated, only if none is running
    if !AUTO_RESTART_SHELL.restore(trim_read, trim_write, remove_dword)? && rx_dir().join("rust-explorer.exe").is_file() {
        WARN.lock().unwrap().push(MISSING_AUTO_RESTART_BACKUP.get().into());
    }
    let saved_sid = winrust_common::reg::get_text(RX_STATE, RX_USER_SID);
    let exports = export_sids();
    let mut has_backup = false;
    for i in 0..RX_FOLDERS.len() {
        let bak = rx_folders_bak(i);
        has_backup |= bak.try_exists().map_err(|e| format!("{}: {e}", bak.display()))?;
    }
    let session_sid = init().ok().map(|s| s.sid.as_str());
    let target_sid = folder_backup::resolve_target_sid(saved_sid.as_deref(), &exports, session_sid);
    if let Some(ref sid) = target_sid {
        clear_user_switches(sid);
    }
    let _ = crate::task::delete("rs-overlay");
    let mut skip_sids = exports;
    let folder_restore = if target_sid.is_none() && skip_sids.is_empty() && has_backup {
        // Unparseable or legacy HKCU backups exist without a known user SID; keep bindings and backups intact.
        Err(init().err().unwrap_or_else(mismatched_exports_msg))
    } else {
        let mut errs = Vec::new();
        if let Some(sid) = target_sid.as_deref() {
            skip_sids.push(sid.to_string());
            if let Err(e) = restore_folder_bindings(sid) {
                errs.push(e);
            }
        } else if !skip_sids.is_empty() {
            errs.push(mismatched_exports_msg());
        }
        if let Err(e) = clear_remaining_our_bindings(&skip_sids) {
            errs.push(e);
        }
        if errs.is_empty() { Ok(()) } else { Err(errs.join("; ")) }
    };
    for n in ["rs-shell.exe", "rust-explorer.exe"] {
        let _ = run("taskkill", &["/f", "/im", n]);
    }
    winrust_common::settings::ensure_explorer_shell();
    // Hand back the shell even on a failed import. Keep the executable and every export for retry.
    folder_restore?;
    if let Some(sid) = session_sid.filter(|s| target_sid.as_deref() != Some(*s)) {
        clear_user_switches(sid);
    }
    let _ = fs::remove_file(rx_lnk());
    // Complete the shell hand-off even if a service failed to return to its saved state.
    service_restore?;
    let _ = fs::remove_file(start_lnk("Rust Explorer"));
    let remove_snapshot = run("reg", &["delete", RX_STATE, "/f"]);
    if has_snapshot || saved_sid.is_some() {
        remove_snapshot?;
    }
    let _ = fs::remove_dir_all(rx_dir());
    Ok(())
}
