use crate::catalog::{BLOCK, Group, HOSTS_BEGIN, HOSTS_END};
use std::{
    env,
    fs,
    io,
    path::{Path, PathBuf},
    process::Command,
};
use winrust_common::{reg, t};

pub(crate) fn run(prog: &str, args: &[&str]) -> (bool, String) {
    match Command::new(winrust_common::launch::system_program(prog)).args(args).env("PSModulePath", winrust_common::launch::system_modules()).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()),
        Err(e) => (false, e.to_string()),
    }
}

pub(crate) fn ps(script: &str) -> (bool, String) {
    // -ErrorAction does not cover a missing cmdlet: without this the script goes on and exits 0
    let script = format!("$ErrorActionPreference='Stop'; {script}");
    run("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", &script])
}

/// A PowerShell single-quoted string.
pub(crate) fn psq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Current start mode as `sc config` spells it. None = service missing, or boot/system driver (never touched).
pub(crate) fn start_mode(svc: &str) -> Option<&'static str> {
    winrust_common::svc::start_mode(svc)
}

#[derive(Debug, PartialEq)]
pub(crate) enum Val {
    Missing,
    Dword(u32),
    Other, // a value of another type: not ours to overwrite
}

/// The value now, read natively; HKCU = the signed-in user's (see `reg::user_path`).
pub(crate) fn reg_val(key: &str, value: &str) -> Val {
    let key = reg::user_path(key);
    match reg::get_dword(&key, value) {
        Some(d) => Val::Dword(d),
        None if reg::exists(&key, Some(value)) => Val::Other,
        None => Val::Missing,
    }
}

pub(crate) fn reg_set(key: &str, value: &str, data: u32) -> bool {
    reg::set_dword(&reg::user_path(key), value, data)
}

pub(crate) fn undo_path(g: Group) -> PathBuf {
    PathBuf::from(env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into())).join("winrust-debloat").join(g.file())
}

pub(crate) fn hosts_path() -> PathBuf {
    PathBuf::from(env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join(r"System32\drivers\etc\hosts")
}

/// Task paths (`\Folder\Name`) from `schtasks /query /fo csv /nh`: the first column, quoted.
pub(crate) fn parse_task_names(csv: &str) -> Vec<String> {
    let mut v: Vec<String> = csv.lines().filter_map(|l| l.strip_prefix('"')?.split('"').next().map(str::to_string)).filter(|n| n.starts_with('\\')).collect();
    v.dedup();
    v
}

pub(crate) fn starts_with_any(name: &str, list: &[&str]) -> bool {
    let name = name.to_lowercase();
    list.iter().any(|p| name.starts_with(&p.to_lowercase()))
}

/// The tasks of this Windows whose path starts with an entry of `list`.
pub(crate) fn tasks(list: &[&str]) -> Vec<String> {
    let (_, out) = run("schtasks.exe", &["/query", "/fo", "csv", "/nh"]);
    parse_task_names(&out).into_iter().filter(|n| starts_with_any(n, list)).collect()
}

/// The task's own Enabled flag (inside <Settings>; triggers carry their own flags).
pub(crate) fn task_enabled(name: &str) -> Option<bool> {
    let (ok, xml) = run("schtasks.exe", &["/query", "/tn", name, "/xml"]);
    if !ok {
        return None;
    }
    let settings = xml.split("<Settings>").nth(1)?.split("</Settings>").next()?;
    Some(!settings.contains("<Enabled>false</Enabled>"))
}

pub(crate) fn has_winget() -> bool {
    run("where.exe", &["winget"]).0
}

/// Folders where a build or a game reads thousands of files: caches of cargo, rustup, npm, pip, NuGet, and game libraries.
pub(crate) fn defender_paths() -> Vec<String> {
    let mut v = vec![];
    if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in [".cargo", ".rustup", r".nuget\packages", r".gradle\caches", r".m2\repository"] {
            v.push(home.join(d));
        }
    }
    if let Some(la) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        v.push(la.join("npm-cache"));
        v.push(la.join(r"pip\cache"));
        v.push(la.join(r"Yarn\Cache"));
        v.push(la.join(r"pnpm\store"));
    }
    if let Some(pf) = env::var_os("ProgramFiles").map(PathBuf::from) {
        v.push(pf.join("Epic Games"));
    }
    v.extend(steam_libraries());
    // SteamPath is stored with forward slashes and in lower case: one spelling per folder
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|p| p.is_dir()).map(|p| p.display().to_string().replace('/', "\\")).filter(|p| seen.insert(p.to_lowercase())).collect()
}

pub(crate) fn steam_libraries() -> Vec<PathBuf> {
    let Some(root) = reg::get_text(&reg::user_path(r"HKCU\Software\Valve\Steam"), "SteamPath") else { return vec![] };
    let root = root.as_str();
    let vdf = fs::read_to_string(Path::new(root).join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut libs = vec![PathBuf::from(root)];
    libs.extend(parse_vdf_paths(&vdf).into_iter().map(PathBuf::from));
    libs.into_iter().map(|l| l.join(r"steamapps\common")).collect()
}

/// `"path"		"D:\\SteamLibrary"` lines of libraryfolders.vdf (backslashes are escaped there).
pub(crate) fn parse_vdf_paths(vdf: &str) -> Vec<String> {
    vdf.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('"').collect();
            (f.len() >= 4 && f[1] == "path").then(|| f[3].replace(r"\\", r"\"))
        })
        .collect()
}

/// Current Defender exclusions (paths and processes), lower case. Err when Defender is not running (another antivirus).
pub(crate) fn defender_exclusions() -> Result<Vec<String>, String> {
    let (ok, out) = ps("$p=Get-MpPreference -ErrorAction Stop; $p.ExclusionPath; $p.ExclusionProcess");
    if !ok {
        return Err(t!("Microsoft Defender здесь не активен (другой антивирус?): исключать нечего", "Microsoft Defender is not active here (another antivirus?): nothing to exclude", ar: "Microsoft Defender غير نشط هنا (مضاد فيروسات آخر؟): لا شيء لاستثنائه", ja: "ここでは Microsoft Defender が動作していません (別のウイルス対策ソフト?)。除外するものはありません", pt: "O Microsoft Defender não está ativo aqui (outro antivírus?): nada a excluir", zh: "此处 Microsoft Defender 未启用（装了其他杀毒软件？）：没有可添加的排除项", es: "Microsoft Defender no está activo aquí (¿otro antivirus?): no hay nada que excluir", de: "Microsoft Defender ist hier nicht aktiv (anderes Antivirenprogramm?): nichts auszuschließen", fr: "Microsoft Defender n’est pas actif ici (un autre antivirus ?) : rien à exclure", tr: "Microsoft Defender burada etkin değil (başka antivirüs mü var?): istisna eklenecek bir şey yok", tw: "Microsoft Defender 在此未啟用（是否安裝了其他防毒軟體？）：無項目可排除", uk: "Microsoft Defender тут не активний (інший антивірус?): виключати нічого", pl: "Microsoft Defender nie jest tu aktywny (inny antywirus?): brak elementów do wykluczenia").into());
    }
    Ok(out.lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect())
}

/// hosts may be in any code page: read and written one char per byte, so nothing of the user's is lost.
pub(crate) fn read_hosts(path: &Path) -> io::Result<String> {
    Ok(fs::read(path)?.into_iter().map(char::from).collect())
}

pub(crate) fn write_hosts(path: &Path, text: &str) -> io::Result<()> {
    let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
    // protection tools like to make it read-only: that stays so afterwards
    let Some(was) = fs::metadata(path).ok().map(|m| m.permissions()).filter(|p| p.readonly()) else { return fs::write(path, bytes) };
    let mut open = was.clone();
    #[allow(clippy::permissions_set_readonly_false)] // Windows only: the attribute
    open.set_readonly(false);
    fs::set_permissions(path, open)?;
    let done = fs::write(path, bytes);
    let _ = fs::set_permissions(path, was);
    done
}

pub(crate) fn hosts_block() -> String {
    let mut s = format!("{HOSTS_BEGIN}\r\n");
    for d in BLOCK {
        s += &format!("0.0.0.0 {d}\r\n");
    }
    s + HOSTS_END + "\r\n"
}

/// The hosts text without our block (and without the empty line we put before it).
pub(crate) fn strip_block(text: &str) -> String {
    let (Some(a), Some(b)) = (text.find(HOSTS_BEGIN), text.find(HOSTS_END)) else { return text.to_string() };
    if b < a {
        return text.to_string();
    }
    let mut end = b + HOSTS_END.len();
    let rest = &text[end..];
    end += if rest.starts_with("\r\n") { 2 } else { rest.starts_with('\n') as usize };
    let head = text[..a].trim_end_matches(['\r', '\n']);
    let tail = &text[end..];
    if head.is_empty() { tail.to_string() } else { format!("{head}\r\n{tail}") }
}

