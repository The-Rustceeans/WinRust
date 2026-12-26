use super::*;

/// In our Program Files folder (admin-only): a .reg a user could plant would be imported by the elevated uninstall.
pub(crate) fn rx_folders_bak(i: usize) -> PathBuf {
    rx_dir().join(format!("folders-{i}.reg"))
}

fn folder_subkey(sid: &str, verb: &str) -> String {
    format!(r"{sid}\{}", verb.strip_prefix("HKCU\\").expect("per-user folder binding"))
}

pub(super) fn folder_verb_exists(sid: &str, verb: &str) -> Result<bool, String> {
    use windows_sys::Win32::System::Registry::HKEY_USERS;
    let subkey = folder_subkey(sid, verb);
    let mut handle = null_mut();
    let code = unsafe { RegOpenKeyExW(HKEY_USERS, wide(&subkey).as_ptr(), 0, KEY_QUERY_VALUE, &mut handle) };
    match code {
        ERROR_SUCCESS => {
            unsafe { RegCloseKey(handle) };
            Ok(true)
        }
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(false),
        _ => Err(format!(r"HKU\{subkey}: {}", std::io::Error::from_raw_os_error(code as i32))),
    }
}

fn folder_string(subkey: &str, name: &str) -> Result<folder_backup::RegistryString, String> {
    use folder_backup::RegistryString;
    use windows_sys::Win32::System::Registry::{HKEY_USERS, RRF_RT_REG_SZ};

    let value_name = wide(name);
    // Read the whole value, up to the Windows process command-line limit (including NUL).
    let mut data = vec![0u16; 32_767];
    let mut bytes = (data.len() * size_of::<u16>()) as u32;
    let code = unsafe {
        RegGetValueW(HKEY_USERS, wide(subkey).as_ptr(), value_name.as_ptr(), RRF_RT_REG_SZ, null_mut(),
            data.as_mut_ptr().cast(), &mut bytes)
    };
    let key = format!(r"HKU\{subkey}");
    let label = if name.is_empty() { "(Default)" } else { name };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(RegistryString::Absent),
        ERROR_UNSUPPORTED_TYPE => return Ok(RegistryString::OtherType),
        ERROR_SUCCESS => {}
        _ => return Err(trim_registry_error(&key, label, code)),
    }
    let count = bytes as usize / size_of::<u16>();
    if !bytes.is_multiple_of(size_of::<u16>() as u32) || count == 0 || count > data.len() || data[count - 1] != 0 {
        return Err(trim_registry_error(&key, label, ERROR_INVALID_DATA));
    }
    String::from_utf16(&data[..count - 1]).map(RegistryString::Text).map_err(|e| format!(r"{key}\{label}: {e}"))
}

pub(super) fn our_folder_binding(sid: &str, verb: &str) -> Result<bool, String> {
    use folder_backup::RegistryString;
    let subkey = format!(r"{}\command", folder_subkey(sid, verb));
    let RegistryString::Text(command) = folder_string(&subkey, "")? else { return Ok(false) };
    let executable = rx_dir().join("rust-explorer.exe");
    if !folder_backup::uses_executable(&command, &executable.to_string_lossy()) {
        return Ok(false);
    }
    Ok(folder_string(&subkey, "DelegateExecute")?.allows_direct_command())
}

fn clear_folder_binding(sid: &str, verb: &str) -> Result<(), String> {
    if !folder_verb_exists(sid, verb)? {
        return Ok(());
    }
    let key = i18n::reg::for_user(verb, sid);
    run("reg", &["delete", &key, "/f"])?;
    if folder_verb_exists(sid, verb)? {
        return Err(tf!("{key}: не удалось удалить текущую привязку", "{key}: could not remove the current binding", ar: "{key}: تعذر إزالة الربط الحالي", ja: "{key}: 現在の関連付けを削除できませんでした", pt: "{key}: não foi possível remover a associação atual", zh: "{key}：无法删除当前关联", es: "{key}: no se pudo quitar la asociación actual", de: "{key}: Die aktuelle Zuordnung konnte nicht entfernt werden", fr: "{key} : impossible de supprimer l’association actuelle", tr: "{key}: mevcut bağlamayı kaldıramadı", tw: "{key}：無法移除目前的關聯", uk: "{key}: не вдалося видалити поточну прив'язку", pl: "{key}: nie udało się usunąć bieżącego powiązania"));
    }
    Ok(())
}

fn staged_folder_backup(backup: &Path) -> Result<PathBuf, String> {
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?.as_nanos();
    Ok(backup.with_extension(format!("stage-{}-{timestamp}.reg", std::process::id())))
}

pub(super) fn export_folder_binding(verb: &str, backup: &Path) -> Result<(), String> {
    let staging = staged_folder_backup(backup)?;
    let result = (|| {
        run("reg", &["export", verb, &staging.display().to_string(), "/y"])?;
        fs::OpenOptions::new().write(true).open(&staging)
            .and_then(|file| file.sync_all()).map_err(|e| e.to_string())?;
        // Publish a complete export and never overwrite the first copy.
        match fs::hard_link(&staging, backup) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    })();
    let _ = fs::remove_file(&staging);
    result.map_err(|e| format!("{}: {e}", backup.display()))
}

fn restore_folder_binding(sid: &str, verb: &str, backup: &Path) -> Result<(), String> {
    let source = match fs::read(backup) {
        Ok(source) => source,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Older installs had no export when the verb originally did not exist.
            // With no snapshot, only remove a binding that still points to our executable.
            return if our_folder_binding(sid, verb)? { clear_folder_binding(sid, verb) } else { Ok(()) };
        }
        Err(e) => return Err(format!("{}: {e}", backup.display())),
    };
    let staging = staged_folder_backup(backup)?;
    let result = folder_backup::restore_export(
        &source,
        sid,
        verb.strip_prefix("HKCU\\").expect("per-user folder binding"),
        |data| {
            let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&staging).map_err(|e| e.to_string())?;
            f.write_all(&data).map_err(|e| e.to_string())
        },
        || clear_folder_binding(sid, verb),
        |()| {
            run("reg", &["import", &staging.display().to_string()])?;
            if !folder_verb_exists(sid, verb)? {
                return Err(tf!("{verb}: привязка не найдена после импорта", "{verb}: binding missing after import", ar: "{verb}: الربط مفقود بعد الاستيراد", ja: "{verb}: インポート後に関連付けが見つかりませんでした", pt: "{verb}: associação ausente após a importação", zh: "{verb}：导入后未找到关联", es: "{verb}: falta la asociación después de importar", de: "{verb}: Zuordnung nach dem Import nicht gefunden", fr: "{verb} : association manquante après l’importation", tr: "{verb}: bağlamadan sonra içeri aktarma kayıp", tw: "{verb}：匯入後找不到關聯", uk: "{verb}: прив'язку не знайдено після імпорту", pl: "{verb}: brak powiązania po imporcie"));
            }
            Ok(())
        },
    );
    let _ = fs::remove_file(&staging);
    result.map_err(|e| format!("{}: {e}", backup.display()))
}

pub(super) fn export_sids() -> Vec<String> {
    RX_FOLDERS.iter().enumerate().filter_map(|(i, k)| {
        let bytes = fs::read(rx_folders_bak(i)).ok()?;
        let verb = k.strip_prefix("HKCU\\")?;
        folder_backup::export_sid(&bytes, verb)
    }).collect()
}

pub(super) fn clear_user_switches(sid: &str) {
    let run_key = i18n::reg::for_user(RUN_KEY, sid);
    let _ = run("reg", &["delete", &run_key, "/v", "rs-overlay", "/f"]);
    // Only undo the installer-owned switch. NativeDesktop is a user preference that must survive a reinstall.
    let _ = winrust_common::reg::delete_value(&i18n::reg::for_user(RX_SWITCH, sid), "ReplaceExplorer");
}

pub(super) fn ensure_user_hive_loaded(sid: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::HKEY_USERS;
    let mut handle = null_mut();
    let code = unsafe { RegOpenKeyExW(HKEY_USERS, wide(sid).as_ptr(), 0, KEY_QUERY_VALUE, &mut handle) };
    match code {
        ERROR_SUCCESS => {
            unsafe { RegCloseKey(handle) };
            Ok(())
        }
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Err(tf!(r"HKU\{sid}: куст пользователя не загружен; войдите в эту учётную запись и повторите операцию", r"HKU\{sid}: user hive is not loaded; sign in as that user and retry", ar: "HKU\\{sid}: لم تُحمّل خلية المستخدم؛ سجّل الدخول بذلك المستخدم وحاول مرة أخرى", ja: r"HKU\{sid}: ユーザー ハイブが読み込まれていません。そのアカウントでサインインして再試行してください", pt: r"HKU\{sid}: o hive do usuário não está carregado; entre nessa conta e tente novamente", zh: r"HKU\{sid}：用户配置单元未加载；请登录该帐户后重试", es: r"HKU\{sid}: el subárbol del usuario no está cargado; inicia sesión con esa cuenta y vuelve a intentarlo", de: r"HKU\{sid}: Benutzerstruktur ist nicht geladen; melde dich mit diesem Konto an und versuche es erneut", fr: "HKU\\{sid}\u{00a0}: la ruche utilisateur n’est pas chargée\u{00a0}; ouvrez une session avec ce compte puis réessayez", tr: r"HKU\{sid}: kullanıcı kovanı yüklü değil; bu hesapla oturum açıp yeniden deneyin", tw: r"HKU\{sid}：使用者登錄區未載入；請登入該帳戶後重試", uk: r"HKU\{sid}: кущ користувача не завантажено; увійдіть під цим обліковим записом і повторіть операцію", cs: r"HKU\{sid}: registr uživatele není načten; přihlaste se k tomuto účtu a zkuste to znovu", ko: r"HKU\{sid}: 사용자 하이브가 로드되지 않았습니다. 해당 계정으로 로그인한 뒤 다시 시도하세요", pl: r"HKU\{sid}: gałąź użytkownika nie jest załadowana; zaloguj się jako ten użytkownik i spróbuj ponownie")),
        _ => Err(trim_registry_error(&format!(r"HKU\{sid}"), "(key)", code)),
    }
}

pub(super) fn restore_folder_bindings(sid: &str) -> Result<(), String> {
    ensure_user_hive_loaded(sid)?;
    let errors: Vec<_> = RX_FOLDERS.iter().enumerate()
        .filter_map(|(i, verb)| restore_folder_binding(sid, verb, &rx_folders_bak(i)).err()).collect();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

pub(super) fn clear_remaining_our_bindings(skip_sids: &[String]) -> Result<(), String> {
    let mut errors = Vec::new();
    for sid in winrust_common::reg::subkeys("HKU") {
        if !winrust_common::reg::valid_sid(&sid)
            || matches!(sid.as_str(), "S-1-5-18" | "S-1-5-19" | "S-1-5-20")
            || skip_sids.iter().any(|s| s.eq_ignore_ascii_case(&sid))
        {
            continue;
        }
        for verb in RX_FOLDERS {
            match our_folder_binding(&sid, verb) {
                Ok(true) => {
                    if let Err(e) = clear_folder_binding(&sid, verb) {
                        errors.push(e);
                    }
                }
                Ok(false) => {}
                Err(e) => WARN.lock().unwrap().push(e),
            }
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}
