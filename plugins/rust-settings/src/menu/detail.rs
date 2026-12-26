//! What the Right-click menu page knows about a handler besides its name: the module it lives in (InprocServer32,
//! LocalServer32 or a packaged COM server with PackageId), the file version information (company, product, description),
//! the installed program it belongs to (matched against the Uninstall keys), and its known function (see `known.rs`).

use super::{bare_clsid, expand_env, installed::program_of, known};
use crate::sys;
use std::{path::Path, ptr::null_mut};
use windows_sys::Win32::System::Registry::*;

/// One line of an expanded handler. `File` is the module's file: its row gets the button that shows it in Explorer.
#[derive(Clone)]
pub enum Detail {
    Info(String, String),
    File { label: String, path: String },
}

/// What the page keeps about one CLSID between rebuilds of the rows.
#[derive(Clone)]
pub(super) struct Facts {
    pub name: String,
    pub clsid: String,
    pub key: String,
    /// DisplayName of the installed program whose folder contains the module; empty when none matches.
    pub program: String,
    pub company: String,
    pub path: String,
    /// The raw command (LocalServer32) or package name (PackageId) when there is no module path.
    pub raw: String,
    pub package: String,
    pub file_exists: bool,
    pub description: String,
    pub version: String,
}

#[derive(Clone)]
struct Module {
    /// The DLL or EXE the handler lives in; empty when it is only a package or a bare command.
    path: String,
    package: String,
    raw: String,
}

#[derive(Clone, Default)]
struct VersionInfo {
    description: String,
    product: String,
    company: String,
    version: String,
}

impl VersionInfo {
    /// FileDescription (else ProductName) when it is a usable short label — the rule the old `dll_label` used.
    fn label(&self) -> Option<&str> {
        [self.description.as_str(), self.product.as_str()].into_iter().map(str::trim).find(|s| !s.is_empty() && s.len() <= 64 && !s.contains('<') && !s.starts_with("TODO") && *s != "FileDescription")
    }
}

/// Whether `path` is inside the Windows folder (its own modules keep their registry key name as the title).
pub(super) fn is_system_path(path: &str) -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    under_root(path, &root)
}

fn under_root(path: &str, root: &str) -> bool {
    let (p, root) = (path.replace('/', "\\").to_ascii_lowercase(), root.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase());
    p == root || p.starts_with(&format!("{root}\\"))
}

pub(super) fn read(root: HKEY, key: &str, name: &str) -> Option<String> {
    sys::string_long(root, key, name).or_else(|| sys::string(root, key, name)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The executable of a LocalServer32 command line: the quoted path, the word ending in `.exe`/`.com`/`.scr`, or the first word.
pub(super) fn exe_of_command(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if c.is_empty() { return None; }
    let exe = if let Some(rest) = c.strip_prefix('"') {
        &rest[..rest.find('"')?]
    } else {
        let low = c.to_ascii_lowercase();
        let mut cut: Option<usize> = None;
        for ext in [".exe", ".com", ".scr"] {
            if let Some(pos) = low.find(ext) {
                let end = pos + ext.len();
                if end == c.len() || c.as_bytes().get(end).is_some_and(|b| b.is_ascii_whitespace()) {
                    cut = Some(cut.map_or(end, |old| old.min(end)));
                }
            }
        }
        match cut {
            Some(end) => &c[..end],
            None => c.split_whitespace().next()?,
        }
    };
    let exe = expand_env(exe.trim().trim_matches('"'));
    (exe.contains(['\\', '/', ':'])).then_some(exe)
}

fn module_of(clsid: &str) -> Module {
    let id = bare_clsid(clsid);
    let class = format!(r"CLSID\{id}");
    let inproc = read(HKEY_CLASSES_ROOT, &format!(r"{class}\InprocServer32"), "").map(|s| s.trim_matches('"').trim().to_string()).filter(|s| !s.is_empty());
    if let Some(raw) = inproc {
        let path = expand_env(&raw);
        return Module { path, package: String::new(), raw };
    }
    // packaged / sparse COM servers: PackageId can be a value of the CLSID key, its PackageId subkey or InprocServer32
    let pkg = read(HKEY_CLASSES_ROOT, &class, "PackageId")
        .or_else(|| read(HKEY_CLASSES_ROOT, &format!(r"{class}\PackageId"), ""))
        .or_else(|| read(HKEY_CLASSES_ROOT, &format!(r"{class}\InprocServer32"), "PackageId"));
    let local = read(HKEY_CLASSES_ROOT, &format!(r"{class}\LocalServer32"), "");
    if let Some(package) = pkg {
        return Module { path: String::new(), package, raw: local.unwrap_or_default() };
    }
    if let Some(raw) = local {
        let path = exe_of_command(&raw).unwrap_or_default();
        return Module { path, package: String::new(), raw };
    }
    Module { path: String::new(), package: String::new(), raw: String::new() }
}

/// File version information of a module (company, product, description, version).
fn version_info(path: &str) -> VersionInfo {
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    unsafe {
        let w = sys::wide(path);
        let size = GetFileVersionInfoSizeW(w.as_ptr(), null_mut());
        if size == 0 { return VersionInfo::default(); }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, size, buf.as_mut_ptr() as _) == 0 { return VersionInfo::default(); }
        let mut langs: Vec<(u16, u16)> = vec![];
        let (mut p, mut n) = (null_mut(), 0u32);
        if VerQueryValueW(buf.as_ptr() as _, sys::wide(r"\VarFileInfo\Translation").as_ptr(), &mut p, &mut n) != 0 && n >= 4 {
            let pairs = std::slice::from_raw_parts(p as *const u16, (n / 2) as usize);
            for pair in pairs.chunks_exact(2) { langs.push((pair[0], pair[1])); }
        }
        langs.push((0x0409, 0x04B0)); // en-US Unicode, then en-US Windows-1252
        langs.push((0x0409, 0x04E4));
        let field = |keys: &[&str]| -> String {
            for &(lang, cp) in &langs {
                for key in keys {
                    let q = sys::wide(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{key}"));
                    let (mut v, mut vn) = (null_mut(), 0u32);
                    if VerQueryValueW(buf.as_ptr() as _, q.as_ptr(), &mut v, &mut vn) != 0 && vn > 1 {
                        let s = String::from_utf16_lossy(std::slice::from_raw_parts(v as *const u16, vn as usize - 1)).trim().to_string();
                        if !s.is_empty() { return s; }
                    }
                }
            }
            String::new()
        };
        VersionInfo { description: field(&["FileDescription"]), product: field(&["ProductName"]), company: field(&["CompanyName"]), version: field(&["FileVersion", "ProductVersion"]) }
    }
}

// ── public surface ─────────────────────────────────────────────────────────────────────────────────────────────

pub(super) fn facts(key: &str, clsid: &str) -> Facts {
    let m = module_of(clsid);
    let file_exists = !m.path.is_empty() && Path::new(&m.path).is_file();
    let ver = if file_exists { version_info(&m.path) } else { VersionInfo::default() };
    let program = if file_exists && !is_system_path(&m.path) { program_of(&m.path).unwrap_or_default() } else { String::new() };
    let name = super::display_name(key, clsid, &m.path, ver.label(), &program);
    Facts {
        name,
        clsid: clsid.to_string(),
        key: key.to_string(),
        program,
        company: ver.company.clone(),
        path: m.path,
        raw: m.raw,
        package: m.package,
        file_exists,
        description: ver.description,
        version: ver.version,
    }
}

/// The line under the row title: the program it belongs to and what it does, when both are known.
pub(super) fn subtitle(f: &Facts) -> String {
    let mut parts: Vec<&str> = vec![];
    if !f.program.is_empty() { parts.push(&f.program); }
    if let Some(feature) = known::describe(&f.clsid) { parts.push(feature); }
    parts.join(" · ")
}

/// The lines shown when the row is expanded: program, company, function (when known), file or package, version,
/// description and registry key.
pub(super) fn details(f: &Facts) -> Vec<Detail> {
    let dash = || "—".to_string();
    let mut out = vec![
        Detail::Info(t!("Программа", "Program", ar: "البرنامج", ja: "プログラム", pt: "Programa", zh: "所属程序", es: "Programa", de: "Programm", fr: "Programme", tr: "Program", tw: "所屬程式", uk: "Програма", it: "Programma").into(), if f.program.is_empty() { dash() } else { f.program.clone() }),
        Detail::Info(t!("Компания", "Company", ar: "الشركة", ja: "会社", pt: "Empresa", zh: "所属公司", es: "Empresa", de: "Unternehmen", fr: "Société", tr: "Şirket", tw: "所屬公司", uk: "Компанія", it: "Azienda").into(), if f.company.is_empty() { dash() } else { f.company.clone() }),
    ];
    if let Some(feature) = known::describe(&f.clsid) {
        out.push(Detail::Info(t!("Назначение", "Function", ar: "الوظيفة", ja: "機能", pt: "Função", zh: "功能", es: "Función", de: "Funktion", fr: "Fonction", tr: "İşlev", tw: "功能", uk: "Призначення", it: "Funzione").into(), feature.to_string()));
    }
    if !f.path.is_empty() {
        let label = t!("Файл", "File", ar: "الملف", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", uk: "Файл", it: "File").to_string();
        out.push(if f.file_exists { Detail::File { label, path: f.path.clone() } } else { Detail::Info(label, f.path.clone()) });
    } else if !f.package.is_empty() || !f.raw.is_empty() {
        let server = if !f.package.is_empty() { f.package.clone() } else { f.raw.clone() };
        out.push(Detail::Info(t!("Сервер / пакет", "Server / package", ar: "الخادم / الحزمة", ja: "サーバー / パッケージ", pt: "Servidor / pacote", zh: "程序 / 包", es: "Servidor / paquete", de: "Server / Paket", fr: "Serveur / package", tr: "Sunucu / paket", tw: "程式 / 套件", uk: "Сервер / пакет", it: "Server / pacchetto").into(), server));
    }
    if !f.version.is_empty() {
        out.push(Detail::Info(t!("Версия", "Version", ar: "الإصدار", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", de: "Version", fr: "Version", tr: "Sürüm", tw: "版本", uk: "Версія", it: "Versione").into(), f.version.clone()));
    }
    if !f.description.is_empty() && f.description != f.name {
        out.push(Detail::Info(t!("Описание", "Description", ar: "الوصف", ja: "説明", pt: "Descrição", zh: "描述", es: "Descripción", de: "Beschreibung", fr: "Description", tr: "Açıklama", tw: "描述", uk: "Опис", it: "Descrizione").into(), f.description.clone()));
    }
    out.push(Detail::Info(t!("Ключ реестра", "Registry key", ar: "مفتاح التسجيل", ja: "レジストリ キー", pt: "Chave do registro", zh: "注册表键", es: "Clave del registro", de: "Registrierungsschlüssel", fr: "Clé de registre", tr: "Kayıt defteri anahtarı", tw: "登錄機碼", uk: "Ключ реєстру", it: "Chiave del registro").into(), if f.key.is_empty() { dash() } else { f.key.clone() }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_paths_are_recognised_by_folder_boundary() {
        assert!(under_root(r"C:\Windows\System32\shell32.dll", r"C:\Windows"));
        assert!(under_root(r"c:/windows/system32/a.dll", r"C:\Windows\"));
        assert!(!under_root(r"C:\WindowsApps\app.dll", r"C:\Windows"));
        assert!(!under_root(r"D:\Program Files\7-Zip\7-zip.dll", r"C:\Windows"));
    }

    #[test]
    fn local_server_commands_yield_their_executable() {
        assert_eq!(exe_of_command(r#""C:\Program Files\App\app.exe" /Embedding"#).as_deref(), Some(r"C:\Program Files\App\app.exe"));
        assert_eq!(exe_of_command(r"C:\Program Files\App\app.exe /Embedding").as_deref(), Some(r"C:\Program Files\App\app.exe"));
        assert_eq!(exe_of_command(r"C:\Windows\System32\svchost.exe -k netsvcs -p").as_deref(), Some(r"C:\Windows\System32\svchost.exe"));
        assert_eq!(exe_of_command(r"C:\Apps\srv.com -x").as_deref(), Some(r"C:\Apps\srv.com"));
        assert_eq!(exe_of_command("sshsrv"), None, "a bare COM service name is no module");
        assert_eq!(exe_of_command(""), None);
    }

    #[test]
    fn version_labels_match_the_old_usability_rule() {
        let v = |d: &str, p: &str| VersionInfo { description: d.into(), product: p.into(), ..Default::default() };
        assert_eq!(v("7-Zip Shell Extension", "7-Zip").label(), Some("7-Zip Shell Extension"));
        assert_eq!(v("", "WinRAR").label(), Some("WinRAR"));
        assert_eq!(v("<no description>", "TODO: fill in").label(), None);
        assert_eq!(v(&"x".repeat(65), "Product").label(), Some("Product"));
    }
}
