use crate::*;
use super::{Action, RawKind, invalidate_cache};
use winrust_common::reg;

pub(super) fn template_path(name: &str) -> PathBuf {
    let expanded = expand_env(name.trim().trim_matches('"'));
    let p = PathBuf::from(&expanded);
    if p.is_absolute() || p.has_root() {
        p
    } else {
        PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("ShellNew").join(p)
    }
}

pub(super) fn scan_registry() -> Vec<RawKind> {
    let mut out: Vec<RawKind> = Vec::new();
    let mut exts: Vec<String> = reg::subkeys("HKCR").into_iter().filter(|k| k.starts_with('.') && k.len() > 1).collect();
    exts.sort();
    for ext in exts {
        let ext_key = format!("HKCR\\{ext}");
        let progid = reg::get_text(&ext_key, "").map(|s| s.trim().trim_matches('"').to_string()).filter(|s| !s.is_empty() && !s.starts_with('.'));
        let mut candidates = Vec::new();
        if let Some(p) = &progid {
            // Office and WPS put ShellNew under the extension's ProgID, not directly under the extension
            candidates.push(format!("{ext_key}\\{p}\\ShellNew"));
            candidates.push(format!("HKCR\\{p}\\ShellNew"));
        }
        candidates.push(format!("{ext_key}\\ShellNew"));
        for sub in reg::subkeys(&ext_key) {
            if ["ShellNew", "OpenWithProgids", "PersistentHandler", "ShellEx"].iter().any(|n| sub.eq_ignore_ascii_case(n)) { continue; }
            candidates.push(format!("{ext_key}\\{sub}\\ShellNew"));
        }
        let Some(sn_key) = candidates.into_iter().find(|p| reg::exists(p, None)) else { continue };
        let vals = reg::values(&sn_key);
        let Some(action) = parse_action(&vals) else { continue };
        let label = menu_label(&vals).or_else(|| type_label(&ext, progid.as_deref())).unwrap_or_else(|| fallback_label(&ext));
        out.push(RawKind { ext, label, action });
    }
    out.sort_by_cached_key(|k| listing::name_key(&k.label));
    out.dedup_by(|a, b| a.ext.eq_ignore_ascii_case(&b.ext));
    out
}

pub(super) fn parse_action(vals: &[(String, u32, Vec<u8>)]) -> Option<Action> {
    let has = |name: &str| vals.iter().any(|(n, _, _)| n.eq_ignore_ascii_case(name));
    // a Handler/Command entry is made by a shell extension (shortcuts, libraries): we cannot make that ourselves
    if has("Handler") { return None; }
    if has("Directory") { return Some(Action::Directory); }
    if let Some(name) = str_value(vals, "FileName").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        return Some(Action::Template(name));
    }
    if let Some((_, _, bytes)) = vals.iter().find(|(n, ty, _)| n.eq_ignore_ascii_case("Data") && *ty == 3) {
        return Some(Action::Data(bytes.clone()));
    }
    // text is allowed as well: Windows 10 registers "Rich Text Document" (.rtf) this way
    if let Some(text) = str_value(vals, "Data") { return Some(Action::Data(text.into_bytes())); }
    if has("NullFile") { return Some(Action::Empty); }
    None
}

fn str_value(vals: &[(String, u32, Vec<u8>)], name: &str) -> Option<String> {
    vals.iter().find(|(n, ty, _)| n.eq_ignore_ascii_case(name) && (*ty == 1 || *ty == 2)).and_then(|(_, ty, b)| reg::text(*ty, b))
}

fn menu_label(vals: &[(String, u32, Vec<u8>)]) -> Option<String> {
    let s = str_value(vals, "MenuText")?;
    let r = clean(&resolve_string(&s));
    (!r.is_empty()).then_some(r)
}

fn type_label(ext: &str, progid: Option<&str>) -> Option<String> {
    let ext_key = format!("HKCR\\{ext}");
    // a name the user gave this extension (our "Add new file type" dialog) wins over the ProgID's own text
    let s = reg::get_text(&ext_key, "FriendlyTypeName").unwrap_or_default();
    let r = clean(&resolve_string(&s));
    if !r.is_empty() { return Some(r); }
    if let Some(p) = progid {
        for key in [format!("HKCR\\{p}"), format!("{ext_key}\\{p}")] {
            if !reg::exists(&key, None) { continue; }
            let mut s = reg::get_text(&key, "").unwrap_or_default();
            if s.trim().is_empty() { s = reg::get_text(&key, "FriendlyTypeName").unwrap_or_default(); }
            let r = clean(&resolve_string(&s));
            if !r.is_empty() { return Some(r); }
        }
    }
    // an extension key may hold a friendly name itself when it has no ProgID key
    if let Some(d) = reg::get_text(&ext_key, "") {
        let d = d.trim();
        if !d.is_empty() && !d.starts_with('.') && !reg::exists(&format!("HKCR\\{d}"), None) && (d.starts_with('@') || d.contains(' ') || !d.is_ascii()) {
            let r = clean(&resolve_string(d));
            if !r.is_empty() { return Some(r); }
        }
    }
    None
}

fn fallback_label(ext: &str) -> String {
    tf!("Файл {}", "{} file", ar: "ملف {}", ja: "{} ファイル", pt: "Arquivo {}", zh: "{} 文件", es: "Archivo {}", de: "{}-Datei", fr: "{} fichier", tr: "{} dosyası", tw: "{} 檔案", uk: "Файл {}", it: "File {}", ext.trim_start_matches('.').to_uppercase())
}

/// `@dll,-id` resource strings (and `%VARS%`) as the text Windows shows; plain strings pass through.
fn resolve_string(s: &str) -> String {
    let s = expand_env(s.trim());
    if !s.starts_with('@') { return s; }
    let src = w(&s);
    let mut buf = vec![0u16; 1024];
    let hr = unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, ptr::null()) };
    if hr >= 0 {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let out = String::from_utf16_lossy(&buf[..n]);
        if !out.is_empty() && !out.starts_with('@') { return out; }
    }
    String::new()
}

/// Menu text without stray resource ampersands and outer whitespace.
fn clean(s: &str) -> String {
    let s = s.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
    s.trim().to_string()
}

pub(super) fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(j) = after.find('%') else { out.push('%'); out.push_str(after); return out };
        let var = &after[..j];
        if !var.is_empty() && var.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')')) {
            match env::var_os(var) {
                Some(v) => out.push_str(&v.to_string_lossy()),
                None => { out.push('%'); out.push_str(var); out.push('%'); }
            }
        } else {
            out.push('%'); out.push_str(var); out.push('%');
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

// ---------- adding a new file type (registered per user under HKCU\Software\Classes) ----------

/// Accepts "md", ".md" or "*.md" and returns ".md"; None for an unusable extension.
pub(crate) fn normalize_ext(input: &str) -> Option<String> {
    let s = input.trim();
    let s = s.strip_prefix('*').unwrap_or(s).trim_start_matches('.');
    if s.is_empty() || s.chars().count() > 32 || s.starts_with('.') || s.ends_with('.') { return None; }
    if !s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '.')) { return None; }
    Some(format!(".{}", s.to_ascii_lowercase()))
}

/// Registers a new-file type for the current user: `ShellNew\NullFile` plus, when given, a friendly name. The next
/// "New" submenu shows it with the icon Windows takes from the extension. true when the registry write worked.
pub(crate) fn add_type(ext: &str, name: &str) -> bool {
    let key = format!(r"HKCU\Software\Classes\{ext}");
    let sn = format!(r"{key}\ShellNew");
    if !reg::set_text(&sn, "NullFile", "") { return false; }
    let name = name.trim();
    if !name.is_empty() {
        let _ = reg::set_text(&key, "FriendlyTypeName", name);
        let has_progid = reg::get_text(&format!("HKCR\\{ext}"), "").is_some_and(|s| !s.trim().is_empty());
        if !has_progid {
            let pid = format!("WinRust.New{ext}");
            if reg::set_text(&format!(r"HKCU\Software\Classes\{pid}"), "", name) {
                let _ = reg::set_text(&key, "", &pid);
            }
        }
    }
    invalidate_cache();
    true
}

