//! rust-explorer: the "New" submenu of the background menu — a folder plus the file types Windows registers under
//! `ShellNew` (per extension or under its ProgID), each with the icon Windows shows for that type.
//! (split out of main.rs; shares its items through `super::*`).
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use std::sync::Mutex;
use windows_sys::Win32::Graphics::Gdi::*;

/// What making a new entry of a kind does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Empty,
    Directory,
    /// Copy this template file (under `%SystemRoot%\ShellNew` unless absolute).
    Template(String),
    /// Write these bytes (the `ShellNew\Data` value).
    Data(Vec<u8>),
}

/// One row of the "New" submenu.
#[derive(Clone, Debug)]
pub(super) struct Kind {
    pub ext: String,
    pub label: String,
    pub base: String,
    pub action: Action,
}

impl Kind {
    pub fn is_folder(&self) -> bool { matches!(self.action, Action::Directory) }
}

/// Registry-owned part: independent of the UI language, cached until the user adds a type.
#[derive(Clone)]
struct RawKind {
    ext: String,
    label: String,
    action: Action,
}

static CACHE: Mutex<Option<Vec<RawKind>>> = Mutex::new(None);

fn raw_kinds() -> Vec<RawKind> {
    let mut cache = CACHE.lock().unwrap();
    if cache.is_none() { *cache = Some(scan_registry()); }
    cache.as_ref().unwrap().clone()
}

/// Drops the scanned list after a new type was registered, so the next menu shows it.
fn invalidate_cache() {
    *CACHE.lock().unwrap() = None;
}

/// Every registered "New" type, sorted by its display name, behind the built-in New folder.
pub(super) fn kinds() -> Vec<Kind> {
    let mut out = vec![Kind { ext: String::new(), label: new_folder_label().into(), base: new_folder_label().into(), action: Action::Directory }];
    let new_word = t!("Новый", "New", ar: "جديد", ja: "新しい", pt: "Novo", zh: "新建", es: "Nuevo", de: "Neu", fr: "Nouveau", tr: "Yeni", tw: "新增", uk: "Новий", it: "Nuovo");
    let raw = raw_kinds();
    let has_txt = raw.iter().any(|r| r.ext.eq_ignore_ascii_case(".txt"));
    let mut files: Vec<Kind> = raw.iter().map(|r| Kind {
        ext: r.ext.clone(),
        label: r.label.clone(),
        base: file_name(&format!("{new_word} {}{}", r.label, r.ext)),
        action: r.action.clone(),
    }).collect();
    if !has_txt {
        // Windows always offers a plain text document, even when no ShellNew key registers .txt
        files.push(Kind {
            ext: ".txt".into(),
            label: new_text_label().into(),
            base: new_text_name().into(),
            action: Action::Empty,
        });
    }
    files.sort_by_cached_key(|k| listing::name_key(&k.label));
    out.extend(files);
    out
}

/// A type may be called "C/C++ source": characters no file name can have become spaces.
fn file_name(name: &str) -> String {
    name.replace(|c: char| ui::has_invalid_name_chars(c.encode_utf8(&mut [0; 4])), " ")
}

/// The 32-bit icon bitmap for a "New" row (the type's shell icon, or the folder icon); null when none. The caller deletes it.
pub(super) unsafe fn icon_bitmap(kind: &Kind) -> HBITMAP {
    let (probe, attr) = if kind.is_folder() { ("Folder".to_string(), 0x10u32) } else { (format!("new{}", kind.ext), 0x80u32) }; // DIRECTORY / NORMAL
    let mut fi: SHFILEINFOW = std::mem::zeroed();
    let flags = SHGFI_ICON | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES;
    if SHGetFileInfoW(w(&probe).as_ptr(), attr, &mut fi, size_of::<SHFILEINFOW>() as u32, flags) == 0 || fi.hIcon.is_null() {
        return ptr::null_mut();
    }
    let bmp = openwith::hicon_bitmap(fi.hIcon);
    DestroyIcon(fi.hIcon);
    bmp
}

// IDs high above the other menu items (layouts use 1000+) so the two ranges never overlap.
const NEW_ID: i32 = 5000; // New folder, the registry's ShellNew types and the text file fallback
const NEW_SHORTCUT_ID: i32 = 4998; // "Shortcut…", after New folder as in Explorer
const NEW_TYPE_ID: i32 = 4999; // "New file type…" at the bottom of the New submenu

fn menu_label_for(kind: &Kind, key: winrust_common::shortcuts::Shortcut) -> String {
    if kind.is_folder() && !key.is_none() { format!("{}\t{}", kind.label, key.format()) } else { kind.label.clone() }
}

/// Keep each command tied to the exact ShellNew snapshot and bitmaps used to draw this popup.
pub(super) struct Choices {
    kinds: Vec<Kind>,
    icons: Vec<HBITMAP>,
}

pub(super) unsafe fn populate(new: HMENU) -> Choices {
    let new_kinds = kinds();
    let key = winrust_common::shortcuts::get(winrust_common::shortcuts::Action::ExplorerNewFolder);
    let mut new_icons = Vec::new();
    for (i, k) in new_kinds.iter().enumerate() {
        let label = menu_label_for(k, key);
        let bmp = icon_bitmap(k);
        let id = NEW_ID as usize + i;
        if bmp.is_null() {
            menu::item(new, id, if k.is_folder() { "\u{E8F4}" } else { "\u{E8A5}" }, &label, false);
        } else {
            menu::item_icon(new, id, &label, bmp);
            new_icons.push(bmp);
        }
        if i == 0 { menu::item(new, NEW_SHORTCUT_ID as usize, "\u{E71B}", t!("Ярлык…", "Shortcut…", ar: "اختصار…", ja: "ショートカット…", pt: "Atalho…", zh: "快捷方式…", es: "Acceso directo…", de: "Verknüpfung…", fr: "Raccourci…", tr: "Kısayol…", tw: "捷徑…", ko: "바로 가기…", uk: "Ярлик…", it: "Collegamento…"), false); }
    }
    menu::sep(new);
    menu::item(new, NEW_TYPE_ID as usize, "\u{E710}", t!("Добавить тип файла…", "Add new file type…", ar: "إضافة نوع ملف جديد…", ja: "ファイルの種類を追加…", pt: "Adicionar tipo de arquivo…", zh: "新建文件类型…", es: "Agregar tipo de archivo…", de: "Dateityp hinzufügen…", fr: "Ajouter un type de fichier…", tr: "Dosya türü ekle…", tw: "新增檔案類型…", uk: "Додати новий тип файлу…", it: "Aggiungi nuovo tipo di file…"), false);
    Choices { kinds: new_kinds, icons: new_icons }
}

impl Drop for Choices {
    fn drop(&mut self) {
        for b in self.icons.drain(..) { unsafe { DeleteObject(b as _); } }
    }
}

impl Choices {
    /// Called after track_at destroys the menu. Leave unrelated background commands to the caller.
    pub(super) fn run(self, h: HWND, id: i32) -> bool { self.run_at(h, id, None) }

    /// Like `run`, placing a newly created desktop item nearest the right-click screen point `at`.
    pub(super) fn run_at(self, h: HWND, id: i32, at: Option<POINT>) -> bool {
        if id == NEW_TYPE_ID {
            unsafe { add_type_dialog(h); }
            return true;
        }
        let dir = cur_dir();
        if id == NEW_SHORTCUT_ID {
            if !can_create(&dir) { return true; }
            if let Some(lnk) = unsafe { shortcut::ask(h, &dir) } {
                reload_then(h, move || if !desk() { unsafe { select_paths(&[lnk]) } });
            }
            return true;
        }
        let Some(k) = self.kinds.get((id - NEW_ID) as usize) else { return false };
        if !can_create(&dir) { return true; }
        let made = create_kind(&dir, k);
        if let Some(ref name) = made {
            if desk() {
                if let Some(pt) = at { desk::expect_new_at(name, pt); }
            }
            reload_then(h, || rename_new(made));
        }
        true
    }
}

/// Creates the entry in `dir` (with a free name if one is taken) and returns its name, as `new_entry` does.
pub(super) fn create_kind(dir: &PathBuf, kind: &Kind) -> Option<String> {
    if !can_create(dir) { return None; }
    match try_create_kind(dir, kind) {
        Ok(name) => name,
        Err(e) => {
            let list = ST.with_borrow(|st| st.list);
            warn(unsafe { GetParent(list) }, &e);
            None
        }
    }
}

fn try_create_kind(dir: &PathBuf, kind: &Kind) -> Result<Option<String>, String> {
    use std::io::Write;
    match &kind.action {
        Action::Directory | Action::Empty => new_entry(dir, &kind.base, kind.is_folder()),
        Action::Data(bytes) => new_entry_with(dir, &kind.base, false, |f| f.write_all(bytes)),
        Action::Template(name) => {
            let path = template_path(name);
            let mut src = fs::File::open(&path).map_err(|e| creation_error(dir, &kind.base, &e))?;
            new_entry_with(dir, &kind.base, false, |f| std::io::copy(&mut src, f).map(drop))
        }
    }
}


mod dialog;
mod registry;
mod shortcut; // "Shortcut…": the dialog for a new .lnk (#1888)
pub(super) use dialog::add_type_dialog;
pub(super) use registry::{add_type, normalize_ext};
use registry::{scan_registry, template_path};
#[cfg(test)]
use registry::{expand_env, parse_action};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_files_keep_contents_and_never_overwrite() {
        let d = env::temp_dir().join(format!("rx-new-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&d).unwrap();
        let mut k = Kind { label: "Test".into(), ext: ".bin".into(), base: "Test.bin".into(), action: Action::Data(vec![1, 0, 2]) };
        let original = d.join("Test.bin");
        fs::write(&original, b"original").unwrap();
        let data = try_create_kind(&d, &k).unwrap().unwrap();
        assert_eq!(data, "Test (2).bin");
        assert_eq!(fs::read(d.join(data)).unwrap(), [1, 0, 2]);
        k.action = Action::Template(original.to_string_lossy().into_owned());
        let copy = try_create_kind(&d, &k).unwrap().unwrap();
        assert_eq!(copy, "Test (3).bin");
        assert_eq!(fs::read(d.join(copy)).unwrap(), b"original");
        assert_eq!(fs::read(&original).unwrap(), b"original");
        k.action = Action::Template(d.join("missing").to_string_lossy().into_owned());
        assert!(try_create_kind(&d, &k).is_err());
        assert!(!d.join("Test (4).bin").exists());
        fs::remove_dir_all(d).unwrap();
    }

    fn sz(vals: &mut Vec<(String, u32, Vec<u8>)>, name: &str, s: &str) {
        let b: Vec<u8> = s.encode_utf16().flat_map(|c| c.to_le_bytes()).chain([0, 0]).collect();
        vals.push((name.into(), 1, b));
    }

    #[test]
    fn parses_the_creation_methods_shellnew_uses() {
        let mut v = vec![];
        sz(&mut v, "NullFile", "");
        assert_eq!(parse_action(&v), Some(Action::Empty));

        let mut v = vec![];
        sz(&mut v, "FileName", "excel12.xlsx");
        assert_eq!(parse_action(&v), Some(Action::Template("excel12.xlsx".into())));

        let v = vec![("Data".to_string(), 3, vec![1, 2, 3])];
        assert_eq!(parse_action(&v), Some(Action::Data(vec![1, 2, 3])));

        let mut v = vec![];
        sz(&mut v, "Data", r"{\rtf1}");
        assert_eq!(parse_action(&v), Some(Action::Data(br"{\rtf1}".to_vec())));

        let mut v = vec![];
        sz(&mut v, "NullFile", "");
        sz(&mut v, "Handler", "{ceefea1b-3e29-4ef1-b34c-fec79c4f70af}");
        assert_eq!(parse_action(&v), None, "shell extension handlers cannot be made by us");

        let mut v = vec![];
        sz(&mut v, "Command", "x.exe %1");
        assert_eq!(parse_action(&v), None);
    }

    #[test]
    fn only_folder_shows_the_active_binding() {
        use winrust_common::shortcuts::{Action::ExplorerNewFolder, NONE, Shortcut};
        let mut k = Kind { label: "Folder".into(), ext: String::new(), base: String::new(), action: Action::Directory };
        assert_eq!(menu_label_for(&k, ExplorerNewFolder.default()), "Folder\tCtrl+Shift+N");
        let key = Shortcut::parse("Ctrl+Alt+J", false).unwrap();
        assert_eq!(menu_label_for(&k, key), "Folder\tCtrl+Alt+J");
        assert_eq!(menu_label_for(&k, NONE), "Folder");
        k.action = Action::Empty;
        assert_eq!(menu_label_for(&k, key), "Folder");
    }

    #[test]
    fn a_type_label_makes_a_valid_file_name() {
        assert_eq!(file_name("New C/C++ source.cpp"), "New C C++ source.cpp");
        assert_eq!(file_name("新建 文本文档.txt"), "新建 文本文档.txt");
    }

    #[test]
    fn new_type_extensions_are_normalized() {
        assert_eq!(normalize_ext("md").as_deref(), Some(".md"));
        assert_eq!(normalize_ext(" .MD ").as_deref(), Some(".md"));
        assert_eq!(normalize_ext("*.log").as_deref(), Some(".log"));
        assert_eq!(normalize_ext("笔记").as_deref(), Some(".笔记"));
        for bad in ["", "  ", ".", "a b", "a/b", "a.b", "con:", "x\\y"] {
            assert_eq!(normalize_ext(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn names_and_template_paths() {
        assert_eq!(expand_env(r"%SystemRoot%\ShellNew\x.txt"), format!(r"{}\ShellNew\x.txt", env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())));
        assert_eq!(expand_env("no vars"), "no vars");
        assert_eq!(format!("{}{}", "New ", ".txt"), "New .txt");
        #[cfg(test)]
        assert!(kinds().iter().any(|k| k.is_folder()));
    }
}
