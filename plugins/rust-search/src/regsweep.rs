// Registry traces of a deleted file/folder, in three steps so nothing is removed blind:
//   scan()   finds every value (name or string data) under HKCU\Software and HKLM\SOFTWARE that points at
//            the path, plus whole Uninstall / App Paths entries of a program that lived inside it;
//   backup() writes all of them to a .reg file (double-click restores);
//   delete() removes them.
// Not covered: lists that also name other paths, services, 8.3 short names, %ENV% forms, ROT13 UserAssist, binary blobs (ShellBags).
use std::{fs, io, path::Path};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::DELETE, System::Registry::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Root {
    Hkcu,
    Hklm,
}
impl Root {
    fn h(self) -> HKEY {
        if self == Root::Hkcu { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }
    }
    fn name(self) -> &'static str {
        if self == Root::Hkcu { "HKEY_CURRENT_USER" } else { "HKEY_LOCAL_MACHINE" }
    }
}

/// One thing to remove: a value (`value: Some(name)`, "" = the default value) or a whole key (`None`).
#[derive(Clone, Debug)]
pub struct Hit {
    pub root: Root,
    pub key: String, // relative to root, e.g. Software\Foo
    pub value: Option<String>,
}
impl Hit {
    /// One line for the UI: HKCU\Software\Foo  ·  Name   (or an explicit label for the entire key).
    pub fn describe(&self) -> String {
        let r = if self.root == Root::Hkcu { "HKCU" } else { "HKLM" };
        match self.value.as_deref() {
            Some(name) => {
                let name = if name.is_empty() {
                    winrust_common::t!("(По умолчанию)", "(Default)", ar: "(افتراضي)", zh: "（默认值）", tw: "（預設值）", ja: "（既定）", pt: "(Padrão)", cs: "(Výchozí)", es: "(Predeterminado)", de: "(Standard)", fr: "(Par défaut)", tr: "(Varsayılan)", ko: "(기본값)", uk: "(За замовчуванням)", it: "(Predefinito)")
                } else { name };
                format!("{r}\\{}  \u{00B7}  {name}", self.key)
            }
            None => {
                let label = winrust_common::t!("(весь раздел)", "(whole entry)", ar: "(الإدخال كاملًا)", zh: "（整个项）", tw: "（整個機碼）", ja: "（キー全体）", pt: "(chave inteira)", cs: "(celý klíč)", es: "(clave completa)", de: "(gesamter Schlüssel)", fr: "(clé entière)", tr: "(anahtarın tamamı)", ko: "(키 전체)", uk: "(увесь розділ)", it: "(voce intera)");
                format!("{r}\\{}  {label}", self.key)
            }
        }
    }
}

#[derive(Default)]
pub struct Report {
    pub removed: usize,
    pub denied: usize, // could not be deleted (HKLM without admin rights)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Whether a path ends where `rest` begins. A space may be part of a longer name (`Foo 2`): it ends the path only before
/// what looks like an argument (`/s`, `-x`, `"%1"`, `%1`) or nothing.
fn boundary_after(rest: &str) -> bool {
    let Some(args) = rest.strip_prefix(' ') else {
        return rest.chars().next().is_none_or(|c| matches!(c, '\\' | '"' | '\'' | ',' | ';' | '\n' | '/'));
    };
    let mut a = args.trim_start().chars();
    match a.next() {
        None | Some('"' | '%') => true,
        Some('/' | '-') => a.next().is_some_and(|c| c != ' '), // "Foo - Copy" is a name
        _ => false,
    }
}

/// True if `hay` contains `needle` (lowercase) as a whole path: not glued to a longer name on either side,
/// so C:\Foo does not match C:\Foobar\x.
fn refs(hay: &str, needle: &str) -> bool {
    if needle.is_empty() { return false; }
    let h = hay.to_lowercase();
    let mut from = 0;
    while let Some(i) = h[from..].find(needle) {
        let (s, e) = (from + i, from + i + needle.len());
        let before_ok = h[..s].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        if before_ok && boundary_after(&h[e..]) {
            return true;
        }
        from = e;
    }
    false
}

/// True if `text` refers to `needle` and to nothing else that would be lost with it: every line of a REG_MULTI_SZ and every
/// path of a `;` list has to be the deleted thing's. A search path that only mentions it stays as it is.
fn only_refs(text: &str, needle: &str) -> bool {
    let mut lines = text.split('\n').filter(|l| !l.trim().is_empty()).peekable();
    lines.peek().is_some() && lines.all(|l| refs(l, needle) && l.split(';').filter(|p| p.contains('\\')).all(|p| refs(p, needle)))
}

/// True if the path `hay` starts with (quotes stripped) lies at or inside `needle`.
fn under(hay: &str, needle: &str) -> bool {
    if needle.is_empty() { return false; }
    let h = hay.trim_start_matches([' ', '"']).to_lowercase();
    h.starts_with(needle) && boundary_after(&h[needle.len()..])
}

struct Val {
    name: String,
    ty: u32,
    data: Vec<u8>,
}
impl Val {
    fn text(&self) -> Option<String> {
        matches!(self.ty, REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ).then(|| {
            let u: Vec<u16> = self.data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u).trim_end_matches('\0').replace('\0', "\n")
        })
    }
}

struct Scratch {
    name: Vec<u16>,
    data: Vec<u8>,
    sub: Vec<u16>,
}
impl Scratch {
    fn new() -> Self {
        Self { name: vec![0u16; 16384], data: vec![0u8; 1024], sub: vec![0u16; 256] }
    }
}

unsafe fn open(parent: HKEY, sub: &str, write: bool) -> Option<HKEY> {
    let mut k: HKEY = std::ptr::null_mut();
    let acc = if write { KEY_READ | KEY_SET_VALUE | DELETE } else { KEY_READ };
    (RegOpenKeyExW(parent, wide(sub).as_ptr(), 0, acc, &mut k) == ERROR_SUCCESS).then_some(k)
}

unsafe fn read_values(key: HKEY, scratch: &mut Scratch) -> Vec<Val> {
    let (mut out, mut i) = (Vec::new(), 0u32);
    loop {
        let (mut nlen, mut dlen, mut ty) = (scratch.name.len() as u32, scratch.data.len() as u32, 0u32);
        match RegEnumValueW(key, i, scratch.name.as_mut_ptr(), &mut nlen, std::ptr::null(), &mut ty, scratch.data.as_mut_ptr(), &mut dlen) {
            ERROR_SUCCESS => {
                out.push(Val { name: String::from_utf16_lossy(&scratch.name[..nlen as usize]), ty, data: scratch.data[..dlen as usize].to_vec() });
                i += 1;
            }
            ERROR_MORE_DATA => scratch.data.resize((dlen as usize).max(scratch.data.len() * 2), 0), // retry the same index
            _ => break, // ERROR_NO_MORE_ITEMS or unreadable
        }
    }
    out
}

unsafe fn subkeys(key: HKEY, scratch: &mut Scratch) -> Vec<String> {
    let (mut out, mut i) = (Vec::new(), 0u32);
    loop {
        let mut len = scratch.sub.len() as u32;
        if RegEnumKeyExW(key, i, scratch.sub.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&scratch.sub[..len as usize]));
        i += 1;
    }
    out
}

/// An Uninstall / App Paths entry belongs to the deleted thing only if the program's own location is inside it.
/// (Deleting just C:\App\icon.ico must not wipe App's uninstall entry: then only its DisplayIcon value goes.)
const OWNER_VALUES: [&str; 5] = ["installlocation", "uninstallstring", "quietuninstallstring", "", "path"];
fn owns(vals: &[Val], needle: &str) -> bool {
    vals.iter().any(|v| OWNER_VALUES.contains(&v.name.to_lowercase().as_str()) && v.text().is_some_and(|t| !t.is_empty() && under(&t, needle)))
}

unsafe fn walk(root: Root, key: HKEY, path: &str, needle: &str, depth: u32, hits: &mut Vec<Hit>, scratch: &mut Scratch) {
    for v in read_values(key, scratch) {
        if refs(&v.name, needle) || v.text().is_some_and(|t| only_refs(&t, needle)) {
            hits.push(Hit { root, key: path.into(), value: Some(v.name) });
        }
    }
    let leaf = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    let container = matches!(leaf.as_str(), "uninstall" | "app paths");
    for s in subkeys(key, scratch) {
        let Some(child) = open(key, &s, false) else { continue };
        let child_path = format!("{path}\\{s}");
        if container && owns(&read_values(child, scratch), needle) {
            hits.push(Hit { root, key: child_path, value: None }); // a program that lived there: the whole entry
        } else if depth < 40 {
            walk(root, child, &child_path, needle, depth + 1, hits, scratch);
        }
        RegCloseKey(child);
    }
}

/// Normalizes a scan path and rejects empty, slash-only, or bare drive-root paths.
fn scan_needle(path: &str) -> Option<String> {
    let needle = path.trim_end_matches('\\').to_lowercase();
    (!needle.is_empty() && needle.contains('\\')).then_some(needle)
}

/// Everything in the registry that points at `path`. Reads only.
pub fn scan(path: &str) -> Vec<Hit> {
    let Some(needle) = scan_needle(path) else { return Vec::new() };
    let (mut hits, mut scratch) = (Vec::new(), Scratch::new());
    for (root, sub) in [(Root::Hkcu, "Software"), (Root::Hklm, "SOFTWARE")] {
        unsafe {
            if let Some(k) = open(root.h(), sub, false) {
                walk(root, k, sub, &needle, 0, &mut hits, &mut scratch);
                RegCloseKey(k);
            }
        }
    }
    hits
}

fn reg_line(v: &Val) -> String {
    let name = if v.name.is_empty() { "@".into() } else { format!("\"{}\"", v.name.replace('\\', "\\\\").replace('"', "\\\"")) };
    let hex = || v.data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",");
    let data = match v.ty {
        REG_DWORD if v.data.len() == 4 => format!("dword:{:08x}", u32::from_le_bytes(v.data[..4].try_into().unwrap())),
        REG_BINARY => format!("hex:{}", hex()),
        t => format!("hex({t:x}):{}", hex()), // exact bytes for every other type, strings included
    };
    // the decoded text as a comment, so a human can read the backup
    let note = v.text().map(|t| format!("; {}\r\n", t.replace("\r\n", "\n").replace(['\r', '\n'], " | "))).unwrap_or_default();
    format!("{note}{name}={data}\r\n")
}

unsafe fn dump_tree(root: Root, key: HKEY, path: &str, out: &mut String, depth: u32, scratch: &mut Scratch) {
    out.push_str(&format!("\r\n[{}\\{path}]\r\n", root.name()));
    for v in read_values(key, scratch) {
        out.push_str(&reg_line(&v));
    }
    for s in subkeys(key, scratch) {
        if let Some(c) = open(key, &s, false) {
            if depth < 40 {
                dump_tree(root, c, &format!("{path}\\{s}"), out, depth + 1, scratch);
            }
            RegCloseKey(c);
        }
    }
}

/// Writes every hit, exactly as it is now, to a .reg file (UTF-16, what regedit writes and imports).
pub fn backup(hits: &[Hit], file: &Path) -> io::Result<()> {
    let mut out = String::from("Windows Registry Editor Version 5.00\r\n");
    let (mut last_header, mut scratch) = (String::new(), Scratch::new());
    for h in hits {
        unsafe {
            let Some(k) = open(h.root.h(), &h.key, false) else { continue };
            match &h.value {
                None => {
                    dump_tree(h.root, k, &h.key, &mut out, 0, &mut scratch);
                    last_header.clear();
                }
                Some(name) => {
                    if let Some(v) = read_values(k, &mut scratch).into_iter().find(|v| v.name == *name) {
                        let header = format!("[{}\\{}]", h.root.name(), h.key);
                        if header != last_header {
                            out.push_str(&format!("\r\n{header}\r\n"));
                            last_header = header;
                        }
                        out.push_str(&reg_line(&v));
                    }
                }
            }
            RegCloseKey(k);
        }
    }
    if let Some(d) = file.parent() {
        fs::create_dir_all(d)?;
    }
    let mut b = vec![0xFF, 0xFE];
    b.extend(out.encode_utf16().flat_map(u16::to_le_bytes));
    fs::write(file, b)
}

/// Removes the hits. Values of one key that is also removed whole are covered by the key.
pub fn delete(hits: &[Hit]) -> Report {
    let mut r = Report::default();
    for h in hits {
        let ok = unsafe {
            match &h.value {
                None => RegDeleteTreeW(h.root.h(), wide(&h.key).as_ptr()) == ERROR_SUCCESS,
                Some(v) => match open(h.root.h(), &h.key, true) {
                    Some(k) => {
                        let ok = RegDeleteValueW(k, wide(v).as_ptr()) == ERROR_SUCCESS;
                        RegCloseKey(k);
                        ok
                    }
                    None => false,
                },
            }
        };
        if ok { r.removed += 1 } else { r.denied += 1 }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt; // no console window per reg.exe

    #[test]
    fn preview_distinguishes_default_named_and_whole_key() {
        let mut hit = Hit { root: Root::Hkcu, key: "Example".into(), value: Some("Settings".into()) };
        assert_eq!(hit.describe(), "HKCU\\Example  ·  Settings");
        hit.value = Some(String::new());
        assert_eq!(hit.describe(), "HKCU\\Example  ·  (По умолчанию)");
        hit.value = None;
        assert_eq!(hit.describe(), "HKCU\\Example  (весь раздел)");
    }

    #[test]
    #[ignore = "writes to the Windows registry; run only in a disposable Windows VM"]
    fn scan_backup_delete_restore_in_the_real_registry() {
        let p = "C:\\rs-sweep-test-9f3a\\App";
        let reg = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output().unwrap().status.success();
        let base = "HKCU\\Software\\rs-sweep-test-9f3a";
        let _ = reg(&["delete", base, "/f"]);
        assert!(reg(&["add", &format!("{base}\\Run"), "/v", "x", "/d", &format!("\"{p}\\a.exe\" /s"), "/f"]));
        assert!(reg(&["add", &format!("{base}\\Run"), "/v", "keep", "/d", "C:\\rs-sweep-test-9f3aXYZ\\a.exe", "/f"]));
        assert!(reg(&["add", &format!("{base}\\Run"), "/v", "n", "/t", "REG_DWORD", "/d", "7", "/f"]));
        assert!(reg(&["add", &format!("{base}\\Uninstall\\Prod"), "/v", "InstallLocation", "/d", p, "/f"]));
        assert!(reg(&["add", &format!("{base}\\Uninstall\\Prod\\Sub"), "/v", "Size", "/t", "REG_DWORD", "/d", "5", "/f"]));
        // a program elsewhere whose icon was the deleted thing: only that value may go, not the entry
        assert!(reg(&["add", &format!("{base}\\Uninstall\\Other"), "/v", "DisplayIcon", "/d", &format!("{p}\\icon.ico"), "/f"]));
        assert!(reg(&["add", &format!("{base}\\Uninstall\\Other"), "/v", "InstallLocation", "/d", "C:\\Elsewhere", "/f"]));

        let hits: Vec<Hit> = scan(p).into_iter().filter(|h| h.key.contains("rs-sweep-test-9f3a")).collect();
        assert_eq!(hits.len(), 3, "{hits:?}");
        assert!(hits.iter().any(|h| h.key.ends_with("Uninstall\\Prod") && h.value.is_none()));
        assert!(hits.iter().any(|h| h.key.ends_with("Uninstall\\Other") && h.value.as_deref() == Some("DisplayIcon")));

        let bak = std::env::temp_dir().join("rs-sweep-test-9f3a.reg");
        backup(&hits, &bak).unwrap();
        let r = delete(&hits);
        assert_eq!((r.removed, r.denied), (3, 0));
        assert!(!reg(&["query", &format!("{base}\\Run"), "/v", "x"]), "value must be gone");
        assert!(reg(&["query", &format!("{base}\\Run"), "/v", "keep"]), "look-alike path must stay");
        assert!(!reg(&["query", &format!("{base}\\Uninstall\\Prod")]), "uninstall key must be gone");
        assert!(reg(&["query", &format!("{base}\\Uninstall\\Other"), "/v", "InstallLocation"]), "other program's entry must stay");

        assert!(reg(&["import", bak.to_str().unwrap()]), "backup must import");
        assert!(reg(&["query", &format!("{base}\\Run"), "/v", "x"]), "value restored");
        assert!(reg(&["query", &format!("{base}\\Uninstall\\Prod\\Sub"), "/v", "Size"]), "whole tree restored");
        assert!(reg(&["query", &format!("{base}\\Uninstall\\Other"), "/v", "DisplayIcon"]), "icon value restored");
        assert_eq!(scan(p).into_iter().filter(|h| h.key.contains("rs-sweep-test-9f3a")).count(), 3, "restored exactly");
        let _ = fs::remove_file(bak);
        assert!(reg(&["delete", base, "/f"]));
    }

    #[test]
    fn a_list_with_other_paths_is_left_alone() {
        let n = r"c:\foo";
        for gone in [r"C:\Foo", r"C:\Foo\a.dll;1", r"C:\Foo\a;C:\Foo\b", "C:\\Foo\\a\nC:\\Foo\\b", r#""C:\Foo\a.exe" /s"#] {
            assert!(only_refs(gone, n), "{gone}");
        }
        for kept in ["", r"C:\A;C:\Foo;C:\B", r"%ProgramFiles%\A;C:\Foo", "C:\\Foo\nC:\\A", "C:\\Foo\nsetting", r"C:\Foobar"] {
            assert!(!only_refs(kept, n), "{kept}");
        }
    }

    #[test]
    fn matches_whole_paths_only() {
        let n = "c:\\tools\\foo";
        assert!(refs("C:\\Tools\\Foo", n));
        assert!(refs("\"C:\\Tools\\Foo\\bar.exe\" /x", n));
        assert!(refs("C:\\Tools\\Foo,0", n));
        assert!(!refs("C:\\Tools\\Foobar\\x.exe", n));
        assert!(!refs("xc:\\tools\\foo", n));
        assert!(under("\"C:\\Tools\\Foo\\u.exe\" /S", n));
        assert!(under("C:\\Tools\\Foo", n));
        assert!(!under("C:\\Tools\\Foobar", n));
        assert!(!under("C:\\Tools", n));
        for other in ["C:\\Tools\\Foo 2\\x.exe", "C:\\Tools\\Foo Bar", "C:\\Tools\\Foo - Copy\\x.exe"] {
            assert!(!refs(other, n) && !under(other, n), "{other}");
        }
        assert!(refs("C:\\Tools\\Foo /s", n) && refs("C:\\Tools\\Foo --tray", n) && refs("C:\\Tools\\Foo %1", n));
    }

    #[test]
    fn empty_needle_never_matches_or_loops() {
        for hay in ["anything", "", "C:\\Tools\\Foo", "/s"] {
            assert!(!refs(hay, ""), "{hay}");
            assert!(!under(hay, ""), "{hay}");
            assert!(!only_refs(hay, ""), "{hay}");
        }
    }

    #[test]
    fn scan_rejects_empty_and_drive_root_paths() {
        for bad in ["", "\\", "\\\\", "C:", "C:\\", "C:\\\\", "Foo"] {
            assert_eq!(scan_needle(bad), None, "{bad}");
            assert!(scan(bad).is_empty(), "{bad}");
        }
        assert_eq!(scan_needle("C:\\Tools\\Foo"), Some("c:\\tools\\foo".into()));
        assert_eq!(scan_needle("C:\\Tools\\Foo\\"), Some("c:\\tools\\foo".into()));
    }

    #[test]
    fn reg_line_escapes_cr_and_crlf_in_comments() {
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        for (ty, raw, expected_comment) in [
            (REG_SZ, "C:\\Foo\rbar\r\nbaz\nqux\0", "; C:\\Foo | bar | baz | qux"),
            (REG_MULTI_SZ, "C:\\Foo\rfirst\0C:\\Foo\r\nsecond\0\0", "; C:\\Foo | first | C:\\Foo | second"),
        ] {
            let v = Val { name: "Val".into(), ty, data: utf16(raw) };
            let out = reg_line(&v);
            let lines: Vec<&str> = out.strip_suffix("\r\n").unwrap().split("\r\n").collect();
            assert_eq!(lines.len(), 2, "{out:?}");
            assert_eq!(lines[0], expected_comment);
            assert!(lines[0].starts_with("; "));
            assert!(!lines[0].contains(['\r', '\n']));
            assert!(lines[1].starts_with("\"Val\"=hex("));
            assert!(!lines[1].contains(['\r', '\n']));
        }
    }
}
