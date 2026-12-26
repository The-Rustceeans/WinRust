//! Эвристики «подозрительных» процессов. Это подсказки для внимания, а не антивирус:
//! совпадение с правилом не значит, что программа вредоносная (и наоборот).
use std::{
    collections::HashMap,
    ptr::{null, null_mut},
    sync::{mpsc, Arc, Mutex},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Reason {
    pub sev: u8, // 1 — низкая, 2 — средняя, 3 — высокая
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sig {
    Unknown,   // ещё проверяется или проверить нельзя
    Signed,    // действительная цифровая подпись
    Microsoft, // действительная цифровая подпись Microsoft (WinVerifyTrust + издатель)
    Unsigned,  // подписи нет
    Invalid,   // подпись есть, но недействительна или не вызывает доверия
}

pub fn label(sev: u8) -> &'static str {
    match sev {
        3 => t!("⚠ Высокая", "⚠ High", ar: "⚠ عالية", ja: "⚠ 高", pt: "⚠ Alta", zh: "⚠ 高", es: "⚠ Alta", de: "⚠ Hoch", fr: "⚠ Élevée", tr: "↑ Yüksek", tw: "⚠ 高", uk: "⚠ Висока", pl: "⚠ Wysokie"),
        2 => t!("▲ Средняя", "▲ Medium", ar: "▲ متوسطة", ja: "▲ 中", pt: "▲ Média", zh: "▲ 中", es: "▲ Media", de: "▲ Mittel", fr: "▲ Moyenne", tr: "→ Orta", tw: "▲ 中", uk: "▲ Середня", pl: "▲ Średnie"),
        1 => t!("● Низкая", "● Low", ar: "● منخفضة", ja: "● 低", pt: "● Baixa", zh: "● 低", es: "● Baja", de: "● Niedrig", fr: "● Faible", tr: "↓ Düşük", tw: "● 低", uk: "● Низька", pl: "● Niskie"),
        _ => "",
    }
}

pub fn sev_word(sev: u8) -> &'static str {
    match sev {
        3 => t!("Высокая", "High", ar: "عالية", ja: "高", pt: "Alta", zh: "高", es: "Alta", de: "Hoch", fr: "Élevée", tr: "Yüksek", tw: "高", uk: "Висока", pl: "Wysokie"),
        2 => t!("Средняя", "Medium", ar: "متوسط", ja: "中", pt: "Média", zh: "中", es: "Media", de: "Mittel", fr: "Moyenne", tr: "Orta", tw: "中", uk: "Середня", pl: "Średni"),
        _ => t!("Низкая", "Low", ar: "منخفضة", ja: "低", pt: "Baixa", zh: "低", es: "Baja", de: "Niedrig", fr: "Faible", tr: "Düşük", tw: "低", uk: "Низька", pl: "Niskie"),
    }
}

/// Системные процессы, под которые любят маскироваться вредоносные программы.
const SYSTEM_NAMES: [&str; 12] = [
    "svchost.exe", "lsass.exe", "csrss.exe", "winlogon.exe", "services.exe", "smss.exe", "wininit.exe", "spoolsv.exe", "taskhostw.exe",
    "dwm.exe", "explorer.exe", "conhost.exe",
];

/// Папки, откуда легитимные программы обычно не работают постоянно.
static RISKY_DIRS: std::sync::LazyLock<[(&'static str, &'static str); 4]> = std::sync::LazyLock::new(|| [
    (r"\temp\", t!("временной папки", "a temporary folder", ar: "مجلد مؤقت", ja: "一時フォルダー", pt: "uma pasta temporária", zh: "临时文件夹", es: "una carpeta temporal", de: "einem temporären Ordner", fr: "un dossier temporaire", tr: "geçici klasör", tw: "暫存資料夾", uk: "тимчасової теки", pl: "folder tymczasowy")),
    (r"\downloads\", t!("папки «Загрузки»", "the Downloads folder", ar: "مجلد التنزيلات", ja: "ダウンロード フォルダー", pt: "a pasta Downloads", zh: "下载文件夹", es: "la carpeta Descargas", de: "dem Ordner „Downloads“", fr: "le dossier Téléchargements", tr: "İndirilenler klasörü", tw: "下載資料夾", uk: "теки «Завантаження»", pl: "folder Pobrane")),
    (r"\$recycle.bin\", t!("корзины", "the Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "a Lixeira", zh: "回收站", es: "la Papelera de reciclaje", de: "dem Papierkorb", fr: "la Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", uk: "Кошика", pl: "Kosz")),
    (r"\users\public\", t!("общей папки Public", "the shared Public folder", ar: "مجلد Public المشترك", ja: "共有の「パブリック」フォルダー", pt: "a pasta Público compartilhada", zh: "共享的公用文件夹", es: "la carpeta pública compartida", de: "dem gemeinsamen Ordner „Public“", fr: "le dossier public partagé", tr: "paylaşılan Ortak klasörü", tw: "共用的公用資料夾", uk: "спільної теки Public", pl: "wspólny folder Publiczny")),
]);

/// Официальные издатели Microsoft в проверенной WinVerifyTrust цепочке сертификатов.
/// Сторонние подписи вроде «Microsoft 3rd Party Application Component» намеренно исключены.
const TRUSTED_MS_SIGNERS: [&str; 5] = [
    "Microsoft Corporation",
    "Microsoft Windows",
    "Microsoft Windows Publisher",
    "Microsoft Windows Hardware Compatibility Publisher",
    "Microsoft Windows Component Publisher",
];

/// Относительные пути собственных программ WinRust внутри защищённой папки `%ProgramFiles%`.
const WINRUST_EXES: [&str; 23] = [
    r"winrust\winrust.exe",
    r"winrust\winrust updater.exe",
    r"topbar\topbar.exe",
    r"topbar\reshell.exe",
    r"topbar\oxid-settings.exe",
    r"topbar\rusty-lyrics.exe",
    r"rust-explorer\rust-explorer.exe",
    r"rust-explorer\rs-shell.exe",
    r"winrust-files\rs-files.exe",
    r"rs-search\rs.exe",
    r"rs-search\rs-launcher.exe",
    r"rtaskmgr\rtaskmgr-win32.exe",
    r"rtaskmgr\rs-du.exe",
    r"rtaskmgr\debloat.exe",
    r"rust-settings\rust-settings.exe",
    r"rust-settings\rs-wallpaper.exe",
    r"rust-shortcuts\rust-shortcuts.exe",
    r"photoview\photoview.exe",
    r"winrust-disk\wiztree.exe",
    r"wiztree\wiztree.exe",
    r"wintools\wintools.exe",
    r"debloat\debloat.exe",
    r"purge\purge.exe",
];

pub struct Facts<'a> {
    pub name: &'a str,
    pub exe: Option<&'a str>,
    pub parent: Option<&'a str>,
    pub exists: bool,
    pub sig: Sig,
    pub windir: &'a str,
    pub progfiles: &'a str,
    pub is_self: bool,
}

fn short(p: &str) -> String {
    let n = p.chars().count();
    if n <= 70 { p.to_string() } else { format!("…{}", p.chars().skip(n - 68).collect::<String>()) }
}

fn norm_dir_prefix(dir: &str) -> String {
    let mut p = dir.to_lowercase().replace('/', "\\");
    if !p.ends_with('\\') {
        p.push('\\');
    }
    p
}

/// The files of a Store app are signed together, as a package, and many of them carry no signature of their own. Only Windows
/// can write to this folder; `AppData\Local\Microsoft\WindowsApps` is not it. Both paths in lower case.
fn in_store_package(exe: &str, windir: &str) -> bool {
    windir.get(..2).and_then(|drive| exe.strip_prefix(drive)).is_some_and(|e| e.starts_with(r"\program files\windowsapps\"))
}

/// True only for known WinRust binaries installed under the real `%ProgramFiles%` directory (including `.old*` copies
/// still running during an in-place update). Never matches user-writable folders or path traversal.
fn is_winrust_installed(exe_lower: &str, progfiles_prefix: &str) -> bool {
    if exe_lower.contains("..") {
        return false;
    }
    let Some(rel) = exe_lower.strip_prefix(progfiles_prefix) else { return false };
    WINRUST_EXES.iter().any(|&known| rel == known || rel.strip_prefix(known).is_some_and(|rest| rest.starts_with(".old")))
}

fn is_trusted_microsoft_signer(signer: &str) -> bool {
    let s = signer.trim();
    TRUSTED_MS_SIGNERS.iter().any(|ms| s.eq_ignore_ascii_case(ms))
}

pub fn assess(f: &Facts) -> Vec<Reason> {
    let mut out = vec![];
    let mut add = |sev: u8, text: String| out.push(Reason { sev, text });
    let name = f.name.to_lowercase();
    let parent = f.parent.map(str::to_lowercase);

    if let Some(exe) = f.exe {
        let e = exe.to_lowercase().replace('/', "\\");
        let windir_prefix = norm_dir_prefix(f.windir);
        let progfiles_prefix = norm_dir_prefix(f.progfiles);
        let in_windows = e.starts_with(&windir_prefix);
        if SYSTEM_NAMES.contains(&name.as_str()) && !in_windows {
            add(3, tf!("Имя совпадает с системным процессом «{}», но файл лежит не в папке Windows: {}", "The name matches the system process '{}' but the file is not in the Windows folder: {}", ar: "يطابق الاسم عملية النظام «{}» لكن الملف ليس في مجلد Windows: {}", ja: "名前がシステム プロセス '{}' と一致しますが、ファイルが Windows フォルダーにありません: {}", pt: "O nome coincide com o do processo do sistema '{}', mas o arquivo não está na pasta do Windows: {}", zh: "名称与系统进程「{}」相同，但文件不在 Windows 文件夹中：{}", es: "El nombre coincide con el proceso del sistema «{}», pero el archivo no está en la carpeta de Windows: {}", de: "Der Name entspricht dem Systemprozess „{}“, aber die Datei liegt nicht im Windows-Ordner: {}", fr: "Le nom correspond au processus système '{}', mais le fichier ne se trouve pas dans le dossier Windows : {}", tr: "Adı '{}' sistem işlemiyle aynı ama dosya Windows klasöründe değil: {}", tw: "名稱與系統處理程序「{}」相同，但檔案不在 Windows 資料夾中：{}", uk: "Ім'я збігається із системним процесом «{}», але файл лежить не в теці Windows: {}", pl: "Nazwa odpowiada procesowi systemowemu „{}”, ale plik nie znajduje się w folderze Windows: {}", f.name, short(exe)));
        }
        if !f.exists {
            add(3, t!("Файла процесса нет на диске — его удалили после запуска (так ведёт себя вредоносный код, а иногда и установщики)", "The process file is gone from disk - it was deleted after launch (malware does this, and sometimes installers)", ar: "اختفى ملف العملية من القرص - حُذف بعد التشغيل (تفعل البرامج الضارة ذلك، وأحيانًا برامج التثبيت)", ja: "プロセスのファイルがディスクから消えています - 起動後に削除されました (マルウェアが行う手口で、インストーラーでも起こることがあります)", pt: "O arquivo do processo sumiu do disco - foi excluído após a execução (malware faz isso, e às vezes instaladores também)", zh: "该进程文件已从磁盘上消失——它在启动后被删除了（恶意软件常这样做，安装程序有时也会）", es: "El archivo del proceso ya no está en el disco: se eliminó después de iniciarse (lo hace el malware y, a veces, los instaladores)", de: "Die Prozessdatei ist nicht mehr auf dem Datenträger - sie wurde nach dem Start gelöscht (Schadsoftware tut das, manchmal auch Installationsprogramme)", fr: "Le fichier du processus a disparu du disque : il a été supprimé après le lancement (c’est le cas de certains logiciels malveillants et parfois des installeurs)", tr: "İşlem dosyası diskten kaybolmuş; açıldıktan sonra silinmiş (zararlı yazılımlar ve bazen kurucular bunu yapar)", tw: "該處理程序檔案已從磁碟消失——它在啟動後遭到刪除（惡意軟體常這樣做，安裝程式有時也會）", uk: "Файла процесу немає на диску — його видалили після запуску (так поводиться шкідливий код, а інколи й інсталятори)", pl: "Plik procesu zniknął z dysku – został usunięty po uruchomieniu (robi tak złośliwe oprogramowanie, a czasem instalatory)").into());
        }
        // Подписанные самой Microsoft утилиты (например, Sysinternals RamMap/ProcExp) часто запускаются из Downloads
        // или распаковывают 64-битный/ARM64 исполняемый файл в Temp.
        let risky = RISKY_DIRS.iter().find(|(d, _)| {
            e.contains(d) && !(f.sig == Sig::Microsoft && matches!(*d, r"\temp\" | r"\downloads\"))
        });
        if let Some((_, what)) = risky {
            add(2, tf!("Запущен из {what}: {} — постоянные программы обычно стоят в Program Files или AppData\\Local\\Programs", "Started from {what}: {} - permanent programs usually live in Program Files or AppData\\Local\\Programs", ar: "بدأ من {what}: {} - تعيش البرامج الدائمة عادةً في Program Files أو AppData\\Local\\Programs", ja: "{what}から起動されました: {} - 常駐するプログラムは通常 Program Files または AppData\\Local\\Programs にあります", pt: "Iniciado de {what}: {} - programas permanentes costumam ficar em Program Files ou AppData\\Local\\Programs", zh: "从{what}启动：{}——常驻程序通常位于 Program Files 或 AppData\\Local\\Programs", es: "Iniciado desde {what}: {}; los programas permanentes suelen estar en Program Files o AppData\\Local\\Programs", de: "Gestartet aus {what}: {} - dauerhaft installierte Programme liegen meist in Program Files oder AppData\\Local\\Programs", fr: "Lancé depuis {what} : {} — les programmes installés se trouvent généralement dans Program Files ou AppData\\Local\\Programs", tr: "{what} konumundan başladı: {} - kalıcı programlar genellikle Program Files veya AppData\\Local\\Programs altında bulunur", tw: "從{what}啟動：{}——常駐程式通常位於 Program Files 或 AppData\\Local\\Programs", uk: "Запущено з {what}: {} — постійні програми зазвичай містяться в Program Files або AppData\\Local\\Programs", pl: "Uruchomiono z {what}: {} — stałe programy zwykle znajdują się w Program Files lub AppData\\Local\\Programs", short(exe)));
        }
        let trusted_unsigned = in_store_package(&e, &windir_prefix)
            || is_winrust_installed(&e, &progfiles_prefix)
            || (f.is_self && risky.is_none());
        if !in_windows {
            match f.sig {
                Sig::Invalid => add(2, t!("Цифровая подпись файла недействительна или не вызывает доверия", "The file's digital signature is invalid or not trusted", ar: "التوقيع الرقمي للملف غير صالح أو غير موثوق", ja: "ファイルのデジタル署名が無効、または信頼されていません", pt: "A assinatura digital do arquivo é inválida ou não é confiável", zh: "该文件的数字签名无效或不受信任", es: "La firma digital del archivo no es válida o no es de confianza", de: "Die digitale Signatur der Datei ist ungültig oder nicht vertrauenswürdig", fr: "La signature numérique du fichier est invalide ou non approuvée", tr: "Dosyanın dijital imzası geçersiz veya güvenilir değil", tw: "檔案的數位簽章無效或不受信任", uk: "Цифровий підпис файлу недійсний або не викликає довіри", pl: "Podpis cyfrowy pliku jest nieprawidłowy lub niezaufany").into()),
                Sig::Unsigned if trusted_unsigned => {}
                Sig::Unsigned if risky.is_some() => add(2, t!("Файл не подписан, а запущен из временной или пользовательской папки", "The file is unsigned and runs from a temporary or user folder", ar: "الملف غير موقّع ويعمل من مجلد مؤقت أو مجلد مستخدم", ja: "ファイルは署名されておらず、一時フォルダーまたはユーザー フォルダーから実行されています", pt: "O arquivo não é assinado e é executado de uma pasta temporária ou de usuário", zh: "该文件未签名，且从临时文件夹或用户文件夹运行", es: "El archivo no está firmado y se ejecuta desde una carpeta temporal o de usuario", de: "Die Datei ist nicht signiert und wird aus einem temporären oder Benutzerordner ausgeführt", fr: "Le fichier n’est pas signé et s’exécute depuis un dossier temporaire ou utilisateur", tr: "Dosya imzasız ve geçici ya da kullanıcı klasöründen çalışıyor", tw: "檔案未經簽署，且從暫存資料夾或使用者資料夾執行", uk: "Файл не підписаний і запущений із тимчасової або користувацької теки", pl: "Plik nie jest podpisany i działa z folderu tymczasowego lub folderu użytkownika").into()),
                Sig::Unsigned => add(1, t!("Файл не имеет цифровой подписи (издатель не подтверждён) — для самописных и портативных программ это нормально", "The file has no digital signature (publisher not verified) - normal for home-made and portable programs", ar: "لا يحتوي الملف على توقيع رقمي (لم يتم التحقق من الناشر) - أمر طبيعي للبرامج المصنوعة منزليًا والمحمولة", ja: "ファイルにデジタル署名がありません (発行元が未確認) - 自作やポータブル プログラムでは普通のことです", pt: "O arquivo não tem assinatura digital (editor não verificado) - normal para programas caseiros e portáteis", zh: "该文件没有数字签名（发布者未验证）——自制和便携程序属于正常情况", es: "El archivo no tiene firma digital (editor sin verificar); es normal en programas caseros y portables", de: "Die Datei hat keine digitale Signatur (Herausgeber nicht überprüft) - normal für selbstgeschriebene und portable Programme", fr: "Le fichier ne possède pas de signature numérique (éditeur non vérifié) — situation normale pour les programmes faits maison et portables", tr: "Dosyanın dijital imzası yok (yayıncı doğrulanmamış); kişisel ve taşınabilir programlarda normal olabilir", tw: "檔案沒有數位簽章（未驗證發行者）——自製或可攜式程式屬於正常情況", uk: "Файл не має цифрового підпису (видавця не підтверджено) — для самописних і портативних програм це нормально", pl: "Plik nie ma podpisu cyfrowego (niezweryfikowany wydawca) – to normalne w przypadku programów domowych i przenośnych").into()),
                _ => {}
            }
        }
    }
    match (name.as_str(), parent.as_deref()) {
        ("svchost.exe", Some(p)) if p != "services.exe" => add(3, tf!("svchost.exe запущен не службой services.exe, а процессом «{}»", "svchost.exe was started not by services.exe but by the process '{}'", ar: "لم يبدأ svchost.exe بواسطة services.exe بل بواسطة العملية «{}»", ja: "svchost.exe は services.exe ではなくプロセス '{}' によって起動されました", pt: "O svchost.exe foi iniciado não pelo services.exe, mas pelo processo '{}'", zh: "svchost.exe 不是由 services.exe 启动的，而是由进程「{}」启动", es: "svchost.exe no lo inició services.exe sino el proceso «{}»", de: "svchost.exe wurde nicht von services.exe, sondern vom Prozess „{}“ gestartet", fr: "svchost.exe a été démarré par le processus '{}' au lieu de services.exe", tr: "svchost.exe, services.exe yerine '{}' işlemi tarafından başlatılmış", tw: "svchost.exe 並非由 services.exe 啟動，而是由處理程序「{}」啟動", uk: "svchost.exe запущено не службою services.exe, а процесом «{}»", pl: "Proces svchost.exe nie został uruchomiony przez services.exe, lecz przez proces „{}”", f.parent.unwrap_or(""))),
        ("lsass.exe", Some(p)) if p != "wininit.exe" => add(3, tf!("lsass.exe запущен не wininit.exe, а процессом «{}»", "lsass.exe was started not by wininit.exe but by the process '{}'", ar: "لم يبدأ lsass.exe بواسطة wininit.exe بل بواسطة العملية «{}»", ja: "lsass.exe は wininit.exe ではなくプロセス '{}' によって起動されました", pt: "O lsass.exe foi iniciado não pelo wininit.exe, mas pelo processo '{}'", zh: "lsass.exe 不是由 wininit.exe 启动的，而是由进程「{}」启动", es: "lsass.exe no lo inició wininit.exe sino el proceso «{}»", de: "lsass.exe wurde nicht von wininit.exe, sondern vom Prozess „{}“ gestartet", fr: "lsass.exe a été démarré par le processus '{}' au lieu de wininit.exe", tr: "lsass.exe, wininit.exe yerine '{}' işlemi tarafından başlatılmış", tw: "lsass.exe 並非由 wininit.exe 啟動，而是由處理程序「{}」啟動", uk: "lsass.exe запущено не wininit.exe, а процесом «{}»", pl: "Proces lsass.exe nie został uruchomiony przez wininit.exe, lecz przez proces „{}”", f.parent.unwrap_or(""))),
        _ => {}
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.sev));
    out
}

/// Файл действительно отсутствует? Только ошибка «не найден»: отказ в доступе, занятость и прочие сбои — не повод считать файл удалённым.
pub fn file_missing(path: &str) -> bool {
    !path.is_empty() && matches!(std::fs::metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Извлекает имя издателя из уже проверенной WinVerifyTrust цепочки сертификатов (до WTD_STATEACTION_CLOSE).
unsafe fn verified_signer_name(state_data: *mut core::ffi::c_void) -> Option<String> {
    use windows_sys::Win32::Security::{
        Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW},
        WinTrust::{WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData},
    };
    if state_data.is_null() {
        return None;
    }
    let prov = unsafe { WTHelperProvDataFromStateData(state_data) };
    if prov.is_null() {
        return None;
    }
    let sgnr = unsafe { WTHelperGetProvSignerFromChain(prov, 0, 0, 0) };
    if sgnr.is_null() {
        return None;
    }
    let cert = unsafe { WTHelperGetProvCertFromChain(sgnr, 0) };
    if cert.is_null() || unsafe { (*cert).pCert }.is_null() {
        return None;
    }
    let pcert = unsafe { (*cert).pCert };
    let len = unsafe { CertGetNameStringW(pcert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), null_mut(), 0) };
    if len <= 1 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let got = unsafe { CertGetNameStringW(pcert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), buf.as_mut_ptr(), len) };
    if got <= 1 {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..(got as usize - 1)]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Проверка цифровой подписи файла (WinVerifyTrust, без обращения к сети).
pub fn verify(path: &str) -> Sig {
    use windows_sys::Win32::Security::WinTrust::*;
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut file = WINTRUST_FILE_INFO { cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: wide.as_ptr(), hFile: null_mut(), pgKnownSubject: null_mut() };
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut file;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let no_ui = -1isize as *mut core::ffi::c_void; // INVALID_HANDLE_VALUE: без окон
        let rc = WinVerifyTrust(no_ui, &mut action, &mut data as *mut _ as *mut core::ffi::c_void);
        let signer = if rc == 0 { verified_signer_name(data.hWVTStateData) } else { None };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(no_ui, &mut action, &mut data as *mut _ as *mut core::ffi::c_void);
        verdict_with_signer(rc as u32, signer.as_deref())
    }
}

fn verdict_with_signer(rc: u32, signer: Option<&str>) -> Sig {
    match rc {
        0 if signer.is_some_and(is_trusted_microsoft_signer) => Sig::Microsoft,
        0 => Sig::Signed,
        0x800B0100 => Sig::Unsigned,         // TRUST_E_NOSIGNATURE
        0x800B0003 | 0x800B0001 => Sig::Unknown, // формат файла не поддерживает подпись / нет провайдера
        0x80092003 => Sig::Unknown,          // CRYPT_E_FILE_ERROR: the file could not be read (no access, in use, gone)
        _ if rc >> 16 == 0x8007 => Sig::Unknown, // a Win32 error of the same kind: nothing is known about the signature
        _ => Sig::Invalid,
    }
}

/// Кэш проверок подписи: проверка идёт в фоновом потоке, чтобы не тормозить интерфейс.
pub struct SigCache {
    map: Arc<Mutex<HashMap<String, Sig>>>,
    tx: mpsc::Sender<String>,
}

impl SigCache {
    pub fn new() -> Self {
        let map = Arc::new(Mutex::new(HashMap::new()));
        let (tx, rx) = mpsc::channel::<String>();
        let m = map.clone();
        std::thread::spawn(move || {
            for p in rx {
                let s = verify(&p);
                if let Ok(mut g) = m.lock() {
                    g.insert(p, s);
                }
            }
        });
        Self { map, tx }
    }

    /// Сразу возвращает известный результат; для нового файла ставит проверку в очередь и отдаёт Unknown.
    pub fn get(&self, path: &str) -> Sig {
        let Ok(mut g) = self.map.lock() else { return Sig::Unknown };
        if let Some(s) = g.get(path) {
            return *s;
        }
        g.insert(path.to_string(), Sig::Unknown);
        let _ = self.tx.send(path.to_string());
        Sig::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>(name: &'a str, exe: &'a str, parent: Option<&'a str>, exists: bool, sig: Sig) -> Facts<'a> {
        Facts { name, exe: Some(exe), parent, exists, sig, windir: r"C:\Windows", progfiles: r"C:\Program Files", is_self: false }
    }
    fn sev(r: &[Reason]) -> u8 {
        r.iter().map(|x| x.sev).max().unwrap_or(0)
    }
    fn verdict(rc: u32) -> Sig {
        verdict_with_signer(rc, None)
    }

    #[test]
    fn normal_programs_are_not_flagged() {
        let r = assess(&facts("chrome.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe", Some("explorer.exe"), true, Sig::Signed));
        assert!(r.is_empty());
        let r = assess(&facts("svchost.exe", r"C:\Windows\System32\svchost.exe", Some("services.exe"), true, Sig::Unknown));
        assert!(r.is_empty());
    }

    #[test]
    fn fake_system_process_is_high() {
        let r = assess(&facts("svchost.exe", r"C:\Users\me\AppData\Local\Temp\svchost.exe", Some("services.exe"), true, Sig::Unsigned));
        assert_eq!(sev(&r), 3);
        assert!(r.iter().any(|x| x.text.contains("совпадает с системным")));
        assert!(r.iter().any(|x| x.text.contains("временной папки")));
    }

    #[test]
    fn wrong_parent_and_deleted_file_are_high() {
        assert_eq!(sev(&assess(&facts("svchost.exe", r"C:\Windows\System32\svchost.exe", Some("cmd.exe"), true, Sig::Unknown))), 3);
        assert_eq!(sev(&assess(&facts("lsass.exe", r"C:\Windows\System32\lsass.exe", Some("services.exe"), true, Sig::Unknown))), 3);
        assert_eq!(sev(&assess(&facts("a.exe", r"C:\Tools\a.exe", None, false, Sig::Signed))), 3);
    }

    #[test]
    fn downloads_and_signature_levels() {
        assert_eq!(sev(&assess(&facts("x.exe", r"C:\Users\me\Downloads\x.exe", None, true, Sig::Signed))), 2);
        assert_eq!(sev(&assess(&facts("x.exe", r"C:\Users\me\Downloads\x.exe", None, true, Sig::Unsigned))), 2);
        assert_eq!(sev(&assess(&facts("tool.exe", r"C:\Tools\tool.exe", None, true, Sig::Unsigned))), 1);
        assert_eq!(sev(&assess(&facts("tool.exe", r"C:\Tools\tool.exe", None, true, Sig::Invalid))), 2);
        // системные файлы из Windows подпись не проверяем (каталожные подписи) — не флагуем
        assert!(assess(&facts("notepad.exe", r"C:\Windows\notepad.exe", None, true, Sig::Unsigned)).is_empty());
    }

    #[test]
    fn store_apps_are_signed_as_a_package() {
        let dir = r"C:\Program Files\WindowsApps\Microsoft.WidgetsPlatformRuntime_1.6.19.0_x64__8wekyb3d8bbwe\WidgetService\WidgetService.exe";
        assert!(assess(&facts("WidgetService.exe", dir, None, true, Sig::Unsigned)).is_empty());
        assert_eq!(sev(&assess(&facts("WidgetService.exe", dir, None, true, Sig::Invalid))), 2, "a broken signature still counts");
        // folders of that name where anybody can put a file
        for exe in [r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\x.exe", r"D:\Program Files\WindowsApps\x.exe", r"C:\Program Files\WindowsAppsX\x.exe"] {
            assert_eq!(sev(&assess(&facts("x.exe", exe, None, true, Sig::Unsigned))), 1, "{exe}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_no_bad_signature() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = std::env::temp_dir().join(format!("rtaskmgr-sig-{}.exe", std::process::id()));
        std::fs::copy(std::env::current_exe().unwrap(), &f).unwrap();
        let path = f.display().to_string();
        assert_eq!(verify(&path), Sig::Unsigned);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        assert_eq!(verify(&path), Sig::Unknown, "in use by another program");
        drop(held);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(verify(&path), Sig::Unknown, "gone");
        assert_eq!(verdict(0x80070005), Sig::Unknown);
        // changed after signing, not trusted, expired
        assert_eq!([0x80096010, 0x800B0109, 0x800B0101].map(verdict), [Sig::Invalid; 3]);
    }

    #[test]
    fn missing_means_not_found_only() {
        assert!(file_missing(r"C:\no\such\file.exe"));
        assert!(!file_missing(r"C:\Windows\System32\cmd.exe"));
        assert!(!file_missing(r"C:\Windows\System32\..\System32\cmd.exe")); // путь с «..» (как у Git bash)
        assert!(!file_missing("")); // пустой путь — «неизвестно», а не «удалён»
    }

    #[test]
    fn real_signature_check_runs() {
        // cmd.exe лежит в каталоге Windows (подпись каталожная) — главное, что вызов не падает и даёт определённый ответ
        let s = verify(r"C:\Windows\System32\cmd.exe");
        assert!(matches!(s, Sig::Signed | Sig::Microsoft | Sig::Unsigned | Sig::Invalid | Sig::Unknown));
        // несуществующий файл не должен считаться подписанным
        assert!(!matches!(verify(r"C:\no\such\file.exe"), Sig::Signed | Sig::Microsoft));
        // Настоящий файл Microsoft со встроенной Authenticode-подписью должен распознаваться как Sig::Microsoft.
        for p in [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\PowerShell\7\pwsh.exe"] {
            if std::path::Path::new(p).is_file() {
                assert_eq!(verify(p), Sig::Microsoft, "{p}");
            }
        }
    }

    #[test]
    fn windows_prefix_requires_separator() {
        let r = assess(&facts("svchost.exe", r"C:\Windows.old\svchost.exe", Some("services.exe"), true, Sig::Unsigned));
        assert_eq!(sev(&r), 3);
        let r2 = assess(&facts("lsass.exe", r"C:\Windows2\lsass.exe", Some("wininit.exe"), true, Sig::Unsigned));
        assert_eq!(sev(&r2), 3);
        let trailing = Facts { name: "svchost.exe", exe: Some(r"C:\Windows\System32\svchost.exe"), parent: Some("services.exe"), exists: true, sig: Sig::Unknown, windir: r"C:\Windows\", progfiles: r"C:\Program Files", is_self: false };
        assert!(assess(&trailing).is_empty());
    }

    #[test]
    fn microsoft_signed_tools_in_downloads_or_temp_are_clean_while_unsigned_and_spoofed_stay_flagged() {
        // Sysinternals RAMMap (64-bit / ARM64) downloaded to Downloads or extracted to Temp with valid Microsoft sig.
        for exe in [
            r"C:\Users\me\Downloads\RAMMap\RAMMap64a.exe",
            r"C:\Users\me\Downloads\RAMMap64.exe",
            r"C:\Users\me\AppData\Local\Temp\RAMMap64a.exe",
            r"C:\Users\me\Desktop\RAMMap64a.exe",
        ] {
            let r = assess(&facts("RAMMap64a.exe", exe, Some("explorer.exe"), true, Sig::Microsoft));
            assert!(r.is_empty(), "expected clean for verified MS tool at {exe}: {r:?}");
        }
        // Unsigned or invalidly signed binary with the same name in Downloads/Temp still triggers Medium.
        for sig in [Sig::Unsigned, Sig::Invalid] {
            assert_eq!(sev(&assess(&facts("RAMMap64a.exe", r"C:\Users\me\Downloads\RAMMap64a.exe", None, true, sig))), 2);
            assert_eq!(sev(&assess(&facts("RAMMap64a.exe", r"C:\Users\me\AppData\Local\Temp\RAMMap64a.exe", None, true, sig))), 2);
        }
        // Even a Microsoft-signed binary stays flagged if running from Recycle Bin, masquerading, or deleted from disk.
        assert_eq!(sev(&assess(&facts("RAMMap64a.exe", r"C:\$Recycle.Bin\S-1-5-21\RAMMap64a.exe", None, true, Sig::Microsoft))), 2);
        assert_eq!(sev(&assess(&facts("svchost.exe", r"C:\Users\me\Downloads\svchost.exe", None, true, Sig::Microsoft))), 3);
        assert_eq!(sev(&assess(&facts("RAMMap64a.exe", r"C:\Users\me\Downloads\RAMMap64a.exe", None, false, Sig::Microsoft))), 3);
    }

    #[test]
    fn signer_verdict_distinguishes_official_microsoft_from_third_party_and_errors() {
        assert_eq!(verdict_with_signer(0, Some("Microsoft Corporation")), Sig::Microsoft);
        assert_eq!(verdict_with_signer(0, Some("Microsoft Windows Publisher")), Sig::Microsoft);
        assert_eq!(verdict_with_signer(0, Some("Microsoft 3rd Party Application Component")), Sig::Signed);
        assert_eq!(verdict_with_signer(0, Some("Some Other Vendor")), Sig::Signed);
        assert_eq!(verdict_with_signer(0, None), Sig::Signed);
        // Non-zero WinVerifyTrust codes never become trusted even if a signer name were present.
        assert_eq!(verdict_with_signer(0x800B0100, Some("Microsoft Corporation")), Sig::Unsigned);
        assert_eq!(verdict_with_signer(0x80096010, Some("Microsoft Corporation")), Sig::Invalid);
    }

    #[test]
    fn winrust_processes_in_program_files_and_self_are_clean_while_temp_decoys_stay_flagged() {
        for (name, exe) in [
            ("topbar.exe", r"C:\Program Files\topbar\topbar.exe"),
            ("topbar.exe", r"C:\Program Files\topbar\topbar.exe.old1"),
            ("rust-explorer.exe", r"C:\Program Files\rust-explorer\rust-explorer.exe"),
            ("rs-shell.exe", r"C:\Program Files\rust-explorer\rs-shell.exe"),
            ("rtaskmgr-win32.exe", r"C:\Program Files\rtaskmgr\rtaskmgr-win32.exe"),
            ("rust-settings.exe", r"C:\Program Files\rust-settings\rust-settings.exe"),
            ("wintools.exe", r"C:\Program Files\wintools\wintools.exe"),
            ("rs.exe", r"C:\Program Files\rs-search\rs.exe"),
        ] {
            let r = assess(&facts(name, exe, Some("explorer.exe"), true, Sig::Unsigned));
            assert!(r.is_empty(), "expected clean for installed WinRust binary {exe}: {r:?}");
        }
        // Broken signature or deleted file on a WinRust path still flags.
        assert_eq!(sev(&assess(&facts("topbar.exe", r"C:\Program Files\topbar\topbar.exe", None, true, Sig::Invalid))), 2);
        assert_eq!(sev(&assess(&facts("topbar.exe", r"C:\Program Files\topbar\topbar.exe", None, false, Sig::Unsigned))), 3);

        // Current rtaskmgr process itself is clean even when run outside Program Files (e.g. dev build),
        // unless it is in a risky directory or has an invalid signature.
        let self_dev = Facts { is_self: true, ..facts("rtaskmgr-win32.exe", r"C:\dev\WinRust\target\release\rtaskmgr-win32.exe", None, true, Sig::Unsigned) };
        assert!(assess(&self_dev).is_empty());
        let self_temp = Facts { is_self: true, ..facts("rtaskmgr-win32.exe", r"C:\Users\me\AppData\Local\Temp\rtaskmgr-win32.exe", None, true, Sig::Unsigned) };
        assert_eq!(sev(&assess(&self_temp)), 2);

        // Security guard: unsigned decoys named after WinRust binaries outside protected Program Files stay flagged!
        for exe in [
            r"C:\Users\me\AppData\Local\Temp\topbar.exe",
            r"C:\Users\me\Downloads\rust-explorer.exe",
            r"C:\Users\me\Downloads\rtaskmgr-win32.exe",
        ] {
            assert_eq!(sev(&assess(&facts("topbar.exe", exe, None, true, Sig::Unsigned))), 2, "{exe}");
        }
        for exe in [
            r"C:\Tools\topbar.exe",
            r"D:\Program Files\topbar\topbar.exe",
            r"C:\Program Files\topbar\evil.exe",
            r"C:\Program Files\Evil\topbar.exe",
            r"C:\Program Files\topbar\..\Evil\topbar.exe",
        ] {
            assert_eq!(sev(&assess(&facts("topbar.exe", exe, None, true, Sig::Unsigned))), 1, "{exe}");
        }
    }
}
