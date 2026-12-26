//! Автозагрузка: ключи Run в реестре и папки Startup; включение/выключение через StartupApproved
//! (так же, как это делает штатный диспетчер задач).
use std::{fs, ptr::null_mut};
use winapi::shared::minwindef::HKEY;
use winapi::um::{
    winnt::{KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ},
    winreg::*,
};
use winrust_common::{reg, startup::{self, Scope}};

mod apps;
mod boot_log;
mod sources;

pub use boot_log::{BootLog, boot_impact, boot_log};
#[cfg(test)]
pub use boot_log::parse_boot_log;
#[cfg(test)]
pub use sources::{parse_task, third_party_image};
use sources::{SERVICES_KEY, SVC_OFF, create, dword, services, tasks};

struct Source {
    label: &'static str,
    scope: Scope,
}

static SOURCES: std::sync::LazyLock<[Source; 5]> = std::sync::LazyLock::new(|| [
    Source { label: t!("Реестр, текущий пользователь", "Registry, current user", ar: "السجل، المستخدم الحالي", ja: "レジストリ (現在のユーザー)", pt: "Registro, usuário atual", zh: "注册表，当前用户", es: "Registro, usuario actual", de: "Registrierung, aktueller Benutzer", fr: "Registre, utilisateur actuel", tr: "Kayıt defteri, mevcut kullanıcı", tw: "登錄檔，目前使用者", uk: "Реєстр, поточний користувач", it: "Registro, utente corrente"), scope: Scope::HkcuRun },
    Source { label: t!("Реестр, все пользователи", "Registry, all users", ar: "السجل، جميع المستخدمين", ja: "レジストリ (全ユーザー)", pt: "Registro, todos os usuários", zh: "注册表，所有用户", es: "Registro, todos los usuarios", de: "Registrierung, alle Benutzer", fr: "Registre, tous les utilisateurs", tr: "Kayıt defteri, tüm kullanıcılar", tw: "登錄檔，所有使用者", uk: "Реєстр, усі користувачі", it: "Registro, tutti gli utenti"), scope: Scope::HklmRun },
    Source { label: t!("Реестр, все пользователи (32-бит)", "Registry, all users (32-bit)", ar: "السجل، جميع المستخدمين (32-bit)", ja: "レジストリ (全ユーザー、32 ビット)", pt: "Registro, todos os usuários (32 bits)", zh: "注册表，所有用户（32 位）", es: "Registro, todos los usuarios (32 bits)", de: "Registrierung, alle Benutzer (32 Bit)", fr: "Registre, tous les utilisateurs (32 bits)", tr: "Kayıt defteri, tüm kullanıcılar (32 bit)", tw: "登錄檔，所有使用者（32 位元）", uk: "Реєстр, усі користувачі (32-біт)", it: "Registro, tutti gli utenti (32 bit)"), scope: Scope::HklmRun32 },
    Source { label: t!("Папка автозагрузки (пользователь)", "Startup folder (user)", ar: "مجلد بدء التشغيل (المستخدم)", ja: "スタートアップ フォルダー (ユーザー)", pt: "Pasta Inicializar (usuário)", zh: "启动文件夹（当前用户）", es: "Carpeta Inicio (usuario)", de: "Autostart-Ordner (Benutzer)", fr: "Dossier de démarrage (utilisateur)", tr: "Başlangıç klasörü (kullanıcı)", tw: "啟動資料夾（目前使用者）", uk: "Тека автозавантаження (користувач)", it: "Cartella Esecuzione automatica (utente)"), scope: Scope::HkcuStartupFolder },
    Source { label: t!("Папка автозагрузки (все)", "Startup folder (all users)", ar: "مجلد بدء التشغيل (جميع المستخدمين)", ja: "スタートアップ フォルダー (全ユーザー)", pt: "Pasta Inicializar (todos os usuários)", zh: "启动文件夹（所有用户）", es: "Carpeta Inicio (todos los usuarios)", de: "Autostart-Ordner (alle)", fr: "Dossier de démarrage (tous les utilisateurs)", tr: "Başlangıç klasörü (tüm kullanıcılar)", tw: "啟動資料夾（所有使用者）", uk: "Тека автозавантаження (усі)", it: "Cartella Esecuzione automatica (tutti gli utenti)"), scope: Scope::HklmStartupFolder },
]);

#[derive(Clone)]
pub struct Item {
    pub name: String, // имя значения реестра или имя файла; путь задачи; имя службы; Store app: its title
    pub command: String,
    pub source: usize, // индекс в SOURCES, либо TASK / SERVICE / APP
    pub enabled: bool,
}

/// Задача планировщика, запускаемая при входе или загрузке (вне папки \Microsoft).
pub const TASK: usize = 5;
/// Сторонняя служба с автозапуском (не из папки Windows).
pub const SERVICE: usize = 6;
/// A startup task of a Store (packaged) app.
pub const APP: usize = 7;

impl Item {
    pub fn source_label(&self) -> &'static str {
        match self.source {
            TASK => t!("Планировщик заданий (при входе или загрузке)", "Task Scheduler (at sign-in or boot)", ar: "جدولة المهام (عند تسجيل الدخول أو الإقلاع)", ja: "タスク スケジューラ (サインイン時または起動時)", pt: "Agendador de Tarefas (no logon ou na inicialização)", zh: "任务计划程序（登录或启动时）", es: "Programador de tareas (al iniciar sesión o arrancar)", de: "Aufgabenplanung (bei Anmeldung oder Start)", fr: "Planificateur de tâches (à l’ouverture de session ou au démarrage)", tr: "Görev Zamanlayıcı (oturum açılışında veya sistem açılışında)", tw: "工作排程器（登入或開機時）", uk: "Планувальник завдань (під час входу або завантаження)", it: "Utilità di pianificazione (all'accesso o all'avvio)"),
            SERVICE => t!("Служба с автозапуском (отключение = запуск вручную)", "Auto-start service (disabling = manual start)", ar: "خدمة بدء تلقائي (التعطيل = بدء يدوي)", ja: "自動開始サービス (無効にすると手動開始)", pt: "Serviço de início automático (desativar = início manual)", zh: "自动启动服务（禁用 = 手动启动）", es: "Servicio de inicio automático (deshabilitar = inicio manual)", de: "Dienst mit Autostart (Deaktivieren = manueller Start)", fr: "Service à démarrage automatique (la désactivation entraîne un démarrage manuel)", tr: "Otomatik hizmet (devre dışı bırakılınca elle başlar)", tw: "自動啟動服務（停用 = 手動啟動）", uk: "Служба з автозапуском (вимкнення = запуск вручну)", it: "Servizio ad avvio automatico (disabilitare = avvio manuale)"),
            APP => t!("Приложение из Store", "Store app", ar: "تطبيق المتجر", ja: "ストア アプリ", pt: "Aplicativo da Store", zh: "应用商店应用", cs: "Aplikace ze Storu", es: "Aplicación de la Store", de: "Store-App", fr: "Application du Store", tr: "Mağaza uygulaması", tw: "市集應用程式", ko: "스토어 앱", uk: "Застосунок зі Store", it: "App dello Store"),
            i => SOURCES[i].label,
        }
    }
    /// Для HKLM, задач и служб нужны права администратора.
    pub fn needs_admin(&self) -> bool {
        self.source != APP && (self.source >= TASK || SOURCES[self.source].scope.is_hklm())
    }
    /// Имя исполняемого файла в нижнем регистре (для сопоставления с журналом загрузки).
    pub fn exe_name(&self) -> Option<String> {
        let exe = crate::model::exe_from_command(&self.command)?;
        Some(exe.rsplit(['\\', '/']).next()?.to_lowercase())
    }
    pub fn key(&self) -> String {
        if self.source == APP {
            return format!("{APP}|{}|{}", self.name, self.command); // the title alone may repeat
        }
        format!("{}|{}", self.source, self.name)
    }
}

pub(super) fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(super) fn open(r: HKEY, path: &str, access: u32) -> Option<HKEY> {
    let mut k: HKEY = null_mut();
    (unsafe { RegOpenKeyExW(r, w(path).as_ptr(), 0, access, &mut k) } == 0).then_some(k)
}

pub(super) fn from_utf16_bytes(b: &[u8]) -> String {
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&u).trim_end_matches('\0').to_string()
}

pub fn list() -> Vec<Item> {
    let mut out = tasks();
    out.extend(services());
    out.extend(apps::apps().into_iter().map(|a| a.1));
    for (i, s) in SOURCES.iter().enumerate() {
        if let Some(path) = s.scope.run_path() {
            for (name, command) in startup::parse_run_values(&reg::values(&path)) {
                let enabled = startup::is_approved(s.scope, &name);
                out.push(Item { name, command, source: i, enabled });
            }
        } else if let Some(d) = s.scope.folder_path() {
            for e in fs::read_dir(d).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let enabled = startup::is_approved(s.scope, &name);
                out.push(Item { name, command: e.path().display().to_string(), source: i, enabled });
            }
        }
    }
    out
}

/// Err(код Win32) — например 5 (нет прав) для HKLM без администратора.
pub fn set_enabled(it: &Item, on: bool) -> Result<(), u32> {
    match it.source {
        APP => return apps::set(it, on),
        TASK => return cmd_ok("schtasks.exe", &["/change", "/tn", &it.name, if on { "/enable" } else { "/disable" }]),
        SERVICE => {
            // отложенный автозапуск помним в значении SVC_OFF (2), иначе включение сделало бы его обычным
            let value = |path: &str, name: &str| -> Option<u32> {
                let k = open(HKEY_LOCAL_MACHINE, path, KEY_READ)?;
                let v = dword(k, name);
                unsafe { RegCloseKey(k) };
                v
            };
            let delayed = if on { value(SVC_OFF, &it.name) == Some(2) } else { value(&format!(r"{SERVICES_KEY}\{}", it.name), "DelayedAutostart") == Some(1) };
            let start = if !on { "demand" } else if delayed { "delayed-auto" } else { "auto" };
            cmd_ok("sc.exe", &["config", &it.name, "start=", start])?;
            // отключённая здесь служба остаётся в списке: иначе её не включить обратно
            if let Some(k) = create(HKEY_LOCAL_MACHINE, SVC_OFF) {
                unsafe {
                    if on {
                        RegDeleteValueW(k, w(&it.name).as_ptr());
                    } else {
                        let kind = if delayed { 2u32 } else { 1 };
                        RegSetValueExW(k, w(&it.name).as_ptr(), 0, REG_DWORD, &kind as *const u32 as *const u8, 4);
                    }
                    RegCloseKey(k);
                }
            }
            return Ok(());
        }
        _ => {}
    }
    startup::set_approved(SOURCES[it.source].scope, &it.name, on)
}

// ---------- задачи планировщика ----------

/// Код 5 (нет прав), если команда не удалась: schtasks и sc без администратора отказывают именно так.
fn cmd_ok(prog: &str, args: &[&str]) -> Result<(), u32> {
    use std::os::windows::process::CommandExt;
    match std::process::Command::new(prog).args(args).creation_flags(0x0800_0000 /*CREATE_NO_WINDOW*/).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(_) => Err(5),
        Err(e) => Err(e.raw_os_error().unwrap_or(1) as u32),
    }
}


const SELF_NAME: &str = "RTaskMgr";

pub fn self_autostart() -> bool {
    // the Startup page and Windows' settings turn an entry off with a mark of its own and leave the value
    reg::get_text(&format!(r"HKCU\{}", startup::RUN_KEY), SELF_NAME).is_some() && startup::is_approved(Scope::HkcuRun, SELF_NAME)
}

/// Добавляет/убирает саму программу в автозагрузке текущего пользователя (запуск сразу в трей).
pub fn set_self_autostart(on: bool, exe: &str) -> bool {
    let Some(k) = open(HKEY_CURRENT_USER, startup::RUN_KEY, KEY_SET_VALUE) else { return false };
    let rc = if on {
        let v: Vec<u16> = format!("\"{exe}\" --tray").encode_utf16().chain(Some(0)).collect();
        unsafe { RegSetValueExW(k, w(SELF_NAME).as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32) }
    } else {
        unsafe { RegDeleteValueW(k, w(SELF_NAME).as_ptr()) }
    };
    unsafe { RegCloseKey(k) };
    if on && !startup::is_approved(Scope::HkcuRun, SELF_NAME) {
        let _ = startup::set_approved(Scope::HkcuRun, SELF_NAME, true);
    }
    rc == 0 || !on // удалить отсутствующее значение — тоже успех
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::boot_log::events_xml;
    use super::sources::decode_task_file;

    #[test]
    fn reads_the_live_event_log() {
        let xml = events_xml("System", "*", 40); // more than one EvtNext batch
        assert_eq!(xml.matches("<Event ").count(), 40);
        assert!(xml.trim_end().ends_with("</Event>") && !xml.contains('\0'));
        assert_eq!(events_xml("No-Such-Channel/winrust", "*", 5), "");
    }

    #[test]
    fn task_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-16"?><Task><Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
            <Settings><Enabled>false</Enabled></Settings><Actions Context="Author"><Exec><Command>C:\Program Files\App\up.exe</Command><Arguments>/silent &amp; /x</Arguments></Exec></Actions></Task>"#;
        assert_eq!(parse_task(xml), Some((r#""C:\Program Files\App\up.exe" /silent & /x"#.to_string(), false)));
        let two = xml.replace("<Exec>", r#"<Exec id="a">"#).replace("</Actions>", r#"<Exec/><Exec  id="b"><Command>b.exe</Command></Exec></Actions>"#);
        assert_eq!(parse_task(&two).unwrap().0, r#""C:\Program Files\App\up.exe" /silent & /x ; b.exe"#, "видны оба действия");
        assert_eq!(parse_task(&xml.replace("LogonTrigger", "TimeTrigger")), None, "по расписанию — не автозагрузка");
        assert!(parse_task(&xml.replace("<Settings><Enabled>false</Enabled></Settings>", "<Settings></Settings>")).unwrap().1);
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend("<a>й</a>".encode_utf16().flat_map(|c| c.to_le_bytes()));
        assert_eq!(decode_task_file(&bytes), "<a>й</a>");
    }

    #[test]
    fn service_images() {
        assert!(third_party_image(r#""C:\Program Files\Steam\steamservice.exe" /RunAsService"#));
        assert!(!third_party_image(r"C:\WINDOWS\system32\svchost.exe -k netsvcs"));
        assert!(!third_party_image(r"system32\DRIVERS\x.sys"));
        assert!(!third_party_image(r"\SystemRoot\System32\drivers\y.sys"));
        assert!(!third_party_image(""));
    }

    #[test]
    fn boot_log_events() {
        let xml = "<Events><Event xmlns='x'><System><EventID>100</EventID><TimeCreated SystemTime='2026-11-20T08:15:01.1Z'/></System><EventData><Data Name='BootTime'>41234</Data><Data Name='MainPathBootTime'>15000</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>101</EventID></System><EventData><Data Name='Name'>OneDrive.exe</Data><Data Name='FriendlyName'>Microsoft OneDrive</Data><Data Name='TotalTime'>3000</Data><Data Name='DegradationTime'>2100</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>101</EventID></System><EventData><Data Name='Name'>onedrive.exe</Data><Data Name='DegradationTime'>900</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>103</EventID></System><EventData><Data Name='Name'>Steam Client Service</Data><Data Name='FriendlyName'>Steam</Data><Data Name='DegradationTime'>3000</Data></EventData></Event></Events>";
        let log = parse_boot_log(xml);
        assert_eq!(log.boots, vec![("2026-11-20 08:15".to_string(), 41234, 15000)]);
        assert_eq!(log.slow, vec![("steam client service".to_string(), "Steam".to_string(), 3000), ("onedrive.exe".to_string(), "Microsoft OneDrive".to_string(), 2100)]);
        let it = Item { name: "OneDrive".into(), command: r#""C:\Users\a\OneDrive.exe" /background"#.into(), source: 0, enabled: true };
        assert_eq!(boot_impact(&it, &log), Some(2100));
        // two Store apps may have the same title: their rows are told apart by the program, and the user's own state needs no administrator
        let app = |dir: &str| Item { name: "OneDrive".into(), command: format!(r#""C:\{dir}\OneDrive.exe""#), source: APP, enabled: true };
        assert_ne!(app("A").key(), app("B").key());
        assert!(!app("").needs_admin() && Item { source: SERVICE, ..app("") }.needs_admin());
        assert_eq!(boot_impact(&app(""), &log), Some(2100));
        assert_eq!(parse_boot_log(""), BootLog::default());
    }

    #[test]
    fn utf16_bytes_decode() {
        assert_eq!(from_utf16_bytes(&[0x41, 0, 0x42, 0, 0, 0]), "AB");
    }
}
