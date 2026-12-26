use super::service_state::{
    NO_LONGER_TRIMMED, RestoreOutcome, ServiceError, ServiceOps, ServiceState, apply_service_trim_services,
    restore_service_setting, restore_service_trim_services,
};
use super::*;

const SPLIT_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control";
const SPLIT_VALUE: &str = "SvcHostSplitThresholdInKB";

pub(super) fn trim_subkey(key: &str) -> Vec<u16> {
    wide(key.strip_prefix(r"HKLM\").expect("service settings live under HKLM"))
}

pub(super) fn trim_registry_error(key: &str, name: &str, code: u32) -> String {
    format!(r"{key}\{name}: {}", std::io::Error::from_raw_os_error(code as i32))
}

fn trim_read_err((key, name): Dword<'_>) -> Result<Option<u32>, ServiceError> {
    let subkey = trim_subkey(key);
    let value_name = wide(name);
    let mut value = 0u32;
    let mut len = size_of::<u32>() as u32;
    let code = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), value_name.as_ptr(), RRF_RT_REG_DWORD,
            null_mut(), (&mut value as *mut u32).cast(), &mut len)
    };
    match code {
        ERROR_SUCCESS if len == size_of::<u32>() as u32 => Ok(Some(value)),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => Err(ServiceError::other(trim_registry_error(key, name, ERROR_INVALID_DATA))),
        _ => Err(ServiceError::new(code == ERROR_ACCESS_DENIED, trim_registry_error(key, name, code))),
    }
}

pub(super) fn trim_read(dword: Dword<'_>) -> Result<Option<u32>, String> {
    trim_read_err(dword).map_err(|e| e.message)
}

pub(super) fn trim_write((key, name): Dword<'_>, value: u32) -> Result<(), String> {
    let subkey = trim_subkey(key);
    let value_name = wide(name);
    let mut handle = null_mut();
    // Open an existing key so a removed service is not recreated during uninstall.
    let code = unsafe {
        RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut handle)
    };
    if code != ERROR_SUCCESS {
        return Err(trim_registry_error(key, name, code));
    }
    let bytes = value.to_le_bytes();
    let mut code = unsafe { RegSetValueExW(handle, value_name.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), bytes.len() as u32) };
    if code == ERROR_SUCCESS && key == RX_STATE {
        // The backup and the service setting are in different hives. Persist the backup first.
        code = unsafe { RegFlushKey(handle) };
    }
    unsafe { RegCloseKey(handle) };
    if code != ERROR_SUCCESS {
        return Err(trim_registry_error(key, name, code));
    }
    if trim_read((key, name))? != Some(value) {
        return Err(tf!("{key}: не удалось подтвердить запись {name}", "{key}: could not verify the write to {name}", ar: "{key}: تعذر التحقق من الكتابة إلى {name}", ja: "{key}: {name} への書き込みを確認できませんでした", pt: "{key}: não foi possível verificar a gravação em {name}", zh: "{key}：无法确认对 {name} 的写入", es: "{key}: no se pudo verificar la escritura en {name}", de: "{key}: Schreibvorgang auf {name} konnte nicht überprüft werden", fr: "{key} : impossible de vérifier l’écriture de {name}", tr: "{key}: yazma işlemi tamamlanamadı {name}", tw: "{key}：無法驗證寫入至 {name} 的結果", uk: "{key}: не вдалося підтвердити запис {name}", it: "{key}: impossibile verificare la scrittura di {name}"));
    }
    Ok(())
}

fn write_service_start(name: &str, start: u32) -> Result<(), ServiceError> {
    change_start(name, start)?;
    if trim_read_err((&svc_key(name), "Start"))? != Some(start) {
        return Err(ServiceError::other(tf!("{name}: не удалось подтвердить тип запуска", "{name}: could not verify the startup mode", ar: "{name}: تعذر التحقق من وضع بدء التشغيل", es: "{name}: no se pudo comprobar el tipo de inicio", de: "{name}: Starttyp konnte nicht überprüft werden", fr: "{name} : impossible de vérifier le mode de démarrage", tr: "{name}: başlangıç modu doğrulanamadı", tw: "{name}：無法驗證啟動模式", uk: "{name}: не вдалося підтвердити тип запуску", it: "{name}: impossibile verificare la modalità di avvio")));
    }
    Ok(())
}

struct WinServiceOps;

impl ServiceOps for WinServiceOps {
    fn read_service_dword(&self, name: &str, value: &str) -> Result<Option<u32>, ServiceError> {
        trim_read_err((&svc_key(name), value))
    }

    fn read_backup(&self, name: &str) -> Result<Option<u32>, ServiceError> {
        trim_read_err((RX_STATE, name))
    }

    fn write_backup(&self, name: &str, value: u32) -> Result<(), ServiceError> {
        trim_write((RX_STATE, name), value).map_err(ServiceError::other)
    }

    fn remove_backup(&self, name: &str) -> Result<(), ServiceError> {
        remove_dword((RX_STATE, name)).map_err(ServiceError::other)
    }

    fn current_state(&self, name: &str) -> Result<ServiceState, ServiceError> {
        current_state(name)
    }

    fn is_stopped(&self, name: &str) -> Result<bool, ServiceError> {
        is_stopped(name)
    }

    fn set_start(&self, name: &str, start: u32) -> Result<(), ServiceError> {
        write_service_start(name, start)
    }

    fn set_state(&self, name: &str, state: ServiceState) -> Result<(), ServiceError> {
        ensure_state(name, state)
    }

    fn invalid_saved_state(&self, name: &str, value: u32) -> String {
        tf!("{name}: неверное сохранённое состояние {value}",
            "{name}: invalid saved service state {value}", ar: "{name}: حالة خدمة محفوظة غير صالحة {value}", es: "{name}: estado guardado del servicio no válido {value}", de: "{name}: ungültiger gespeicherter Dienstzustand {value}", fr: "{name} : état de service enregistré invalide {value}", tr: "{name}: geçersiz kayıtlı hizmet durumu {value}", tw: "{name}：已儲存的服務狀態 {value} 無效", uk: "{name}: неприпустимий збережений стан {value}", it: "{name}: stato del servizio salvato non valido {value}")
    }

    fn protected_service_skipped(&self, _name: &str) -> String {
        t!("защищённая служба пропущена", "protected service was skipped", ar: "تم تخطي خدمة محمية", ja: "保護されたサービスをスキップしました", pt: "serviço protegido ignorado", zh: "已跳过受保护的服务", cs: "chráněná služba byla přeskočena", es: "se omitió el servicio protegido", de: "geschützter Dienst wurde übersprungen", fr: "service protégé ignoré", tr: "korumalı hizmet atlandı", tw: "已略過受保護的服務", ko: "보호된 서비스를 건너뛰었습니다", uk: "захищену службу пропущено", it: "un servizio protetto è stato saltato").into()
    }
}

/// An update gives back what an older version turned off, once: a service the user turns off later stays off.
pub(super) fn give_back_services() {
    let ops = WinServiceOps;
    for name in NO_LONGER_TRIMMED {
        let state = format!("{name}State");
        soft(name, restore_once([(RX_STATE, name), (RX_STATE, &state)], || {
            match restore_service_setting(&ops, name).map_err(|e| e.message)? {
                RestoreOutcome::NoBackup => Ok(false),
                RestoreOutcome::Restored => Ok(true),
                RestoreOutcome::ProtectedWarning(msg) => {
                    soft(name, Err(msg));
                    Ok(true)
                }
            }
        }, remove_dword).map(|_| ()));
    }
}

pub(super) fn apply_service_trim() {
    apply_service_trim_services(&WinServiceOps, |name, msg| soft(name, Err(msg)));
    soft(SPLIT_VALUE, backup_and_set((SPLIT_KEY, SPLIT_VALUE), (RX_STATE, SPLIT_VALUE),
        0x4000000, trim_read, trim_write, remove_dword).map(|_| ()));
}

pub(super) fn restore_service_trim() -> Result<(), String> {
    let mut restored = false;
    let mut errors = Vec::new();
    match restore_service_trim_services(&WinServiceOps, |name, msg| soft(name, Err(msg))) {
        Ok(saved) => restored |= saved,
        Err(mut errs) => errors.append(&mut errs),
    }
    match restore((SPLIT_KEY, SPLIT_VALUE), (RX_STATE, SPLIT_VALUE), trim_read, trim_write) {
        Ok(saved) => restored |= saved,
        Err(e) => errors.push(e),
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    if !restored && rx_dir().join("rust-explorer.exe").is_file() {
        WARN.lock().unwrap().push(t!(
            "исходные настройки служб не сохранены; текущие значения оставлены как есть",
            "no service settings were backed up; the current values were left in place", ar: "لم تُنسخ إعدادات أي خدمة احتياطيًا؛ وبقيت القيم الحالية كما هي", ja: "サービス設定のバックアップがありません。現在の値はそのままにしました", pt: "nenhuma configuração de serviço foi salva em backup; os valores atuais foram mantidos", zh: "未备份服务设置；已保留当前值", es: "no se guardó copia de la configuración de los servicios; se dejaron los valores actuales", de: "Es wurden keine Dienst-Einstellungen gesichert; die aktuellen Werte bleiben unverändert", fr: "aucun paramètre de service n’a été sauvegardé ; les valeurs actuelles ont été conservées", tr: "hiçbir hizmet ayarı yedeklenmedi; mevcut değerler olduğu gibi bırakıldı", tw: "未備份任何服務設定；已保留目前的值", uk: "початкові налаштування служб не збережено; поточні значення залишено як є", it: "nessuna impostazione dei servizi è stata salvata; i valori attuali sono stati lasciati come sono"
        ).into());
    }
    Ok(())
}
