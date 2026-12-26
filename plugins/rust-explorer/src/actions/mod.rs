//! rust-explorer: open, new, rename, paste, properties and ZIP handling.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

/// Our own tools installed by the launcher (photoview): the exe in Program Files, None when not installed.
pub(super) fn tool(name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(env::var_os("ProgramFiles")?).join(name).join(format!("{name}.exe"));
    p.is_file().then_some(p)
}

/// Same list as photoview's EXTS.
/// Windows' "single-click to open an item" folder option (#139): a click opens, a click on empty space goes up.
pub(super) fn single_click() -> bool {
    let mut f: SHELLFLAGSTATE = unsafe { std::mem::zeroed() };
    unsafe { SHGetSettings(&mut f, SSF_DOUBLECLICKINWEBVIEW) };
    f._bitfield & 0x20 == 0 // fDoubleClickInWebView, the 6th flag
}

pub(super) fn is_pic(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "avif"].contains(&e.to_ascii_lowercase().as_str()))
}

pub(super) fn properties(path: &PathBuf) {
    let (f, v) = (w(&path.to_string_lossy()), w("properties"));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = 0x0C; // SEE_MASK_INVOKEIDLIST
    sei.lpVerb = v.as_ptr(); sei.lpFile = f.as_ptr(); sei.nShow = SW_SHOW;
    unsafe { ShellExecuteExW(&mut sei) };
}

pub(super) fn properties_many(h: HWND, paths: &[PathBuf]) {
    match paths {
        [] => {}
        [one] => properties(one),
        many => {
            if let Ok(data) = sh::data_object_for(h, many) {
                let _ = unsafe { windows::Win32::UI::Shell::SHMultiFileProperties(&data, 0) };
            }
        }
    }
}

/// "New" as the menus show it.
pub(super) fn new_label() -> &'static str { t!("Создать", "New", ar: "جديد", ja: "新規作成", pt: "Novo", zh: "新建", es: "Nuevo", de: "Neu", fr: "Nouveau", tr: "Yeni", tw: "新增", ko: "새로 만들기", uk: "Створити", it: "Nuovo") }

/// The menu entry that makes a folder.
pub(super) fn new_folder_label() -> &'static str { t!("Новая папка", "New folder", ar: "مجلد جديد", ja: "新しいフォルダー", pt: "Nova pasta", zh: "新建文件夹", es: "Nueva carpeta", de: "Neuer Ordner", fr: "Nouveau dossier", tr: "Yeni klasör", tw: "新增資料夾", ko: "새 폴더", uk: "Нова тека", it: "Nuova cartella") }

/// The menu entry that makes a text document.
pub(super) fn new_text_label() -> &'static str { t!("Новый текстовый файл", "New text file", ar: "ملف نصي جديد", ja: "新しいテキスト ドキュメント", pt: "Novo arquivo de texto", zh: "新建文本文件", es: "Nuevo archivo de texto", de: "Neue Textdatei", fr: "Nouveau fichier texte", tr: "Yeni metin dosyası", tw: "新增文字檔", ko: "새 텍스트 파일", uk: "Новий текстовий файл", it: "Nuovo file di testo") }

/// The name a new text document gets on disk.
pub(super) fn new_text_name() -> &'static str { t!("Новый текстовый документ.txt", "New text document.txt", ar: "مستند نصي جديد.txt", ja: "新しいテキスト ドキュメント.txt", pt: "Novo documento de texto.txt", zh: "新建文本文档.txt", es: "Nuevo documento de texto.txt", de: "Neues Textdokument.txt", fr: "Nouveau document texte.txt", tr: "Yeni metin belgesi.txt", tw: "新增文字文件.txt", ko: "새 텍스트 문서.txt", uk: "Новий текстовий документ.txt", it: "Nuovo documento di testo.txt") }

/// True when the current view can get new items: a real folder (not This PC, an archive, a phone or the Recycle Bin) and not search results.
pub(super) fn can_create(dir: &Path) -> bool {
    !ui::searching() && !this_pc(dir) && !is_bin(dir) && zipx::split_zip(dir).is_none() && !sh::is_portable(&dir.to_path_buf())
}

/// The name a new item gets on try `n`: "New folder", "New folder (2)", ...; a file keeps its extension.
pub(super) fn new_entry_name(base: &str, folder: bool, n: u32) -> String {
    if n <= 1 { return base.to_string(); }
    let (stem, ext) = match base.rsplit_once('.') { Some((s, e)) if !folder && !s.is_empty() => (s, format!(".{e}")), _ => (base, String::new()) };
    format!("{stem} ({n}){ext}")
}

pub(super) fn creation_error(dir: &Path, name: &str, e: &std::io::Error) -> String {
    tf!("Не удалось создать «{}» в папке {}: {}", "Couldn't create \"{}\" in {}: {}", ar: "تعذر إنشاء \"{}\" في {}: {}", ja: "{} を {} に作成できませんでした: {}", pt: "Não foi possível criar \"{}\" em {}: {}", zh: "无法创建“{}”（{}）：{}", es: "No se pudo crear \"{}\" en {}: {}", de: "\"{}\" konnte in {} nicht erstellt werden: {}", fr: "Impossible de créer « {} » dans {} : {}", tr: "\"{}\" {} klasöründe oluşturulamadı: {}", tw: "無法建立「{}」（{}）：{}", ko: "{}을(를) {}에 만들 수 없습니다: {}", uk: "Не вдалося створити «{}» у теці {}: {}", it: "Impossibile creare \"{}\" in {}: {}", name, dir.display(), e)
}

/// New folder / new empty file with a free name ("New folder", "New folder (2)", ...); returns the name it got.
/// An existing item is never opened or truncated: folders are made with mkdir, files with CREATE_NEW, and a name taken
/// since the last try is simply the next number. Failures come back as a text for the user; None: the user was asked for
/// administrator rights and said no.
pub(super) fn new_entry(dir: &PathBuf, base: &str, folder: bool) -> Result<Option<String>, String> {
    new_entry_with(dir, base, folder, |_| Ok(()))
}

pub(super) fn new_entry_with(dir: &PathBuf, base: &str, folder: bool, mut fill: impl FnMut(&mut fs::File) -> std::io::Result<()>) -> Result<Option<String>, String> {
    if zipx::split_zip(dir).is_some() {
        return Err(t!("Эта папка находится внутри архива: здесь нельзя создавать файлы и папки", "This folder is inside an archive: new items cannot be created here", ar: "هذا المجلد داخل أرشيف: لا يمكن إنشاء عناصر جديدة هنا", ja: "このフォルダーはアーカイブ内にあります: ここでは新しい項目を作成できません", pt: "Esta pasta está dentro de um arquivo: não é possível criar novos itens aqui", zh: "此文件夹位于压缩文件内：无法在此创建新项目", es: "Esta carpeta está dentro de un archivo: no se pueden crear elementos nuevos aquí", de: "Dieser Ordner liegt in einem Archiv: Hier können keine neuen Elemente erstellt werden", fr: "Ce dossier se trouve dans une archive : impossible d’y créer de nouveaux éléments", tr: "Bu klasör bir arşivin içinde: burada yeni öğe oluşturulamaz", tw: "此資料夾位於壓縮檔內：無法在此建立新項目", ko: "이 폴더는 압축 파일 안에 있어 새 항목을 만들 수 없습니다", uk: "Ця тека всередині архіву: тут не можна створювати файли й теки", it: "Questa cartella si trova in un archivio: qui non si possono creare nuovi elementi").to_string());
    }
    let mut last = (new_entry_name(base, folder, 1), None);
    for n in 1..=9999u32 {
        let name = new_entry_name(base, folder, n);
        let path = dir.join(&name);
        let made = if folder {
            fs::create_dir(&path)
        } else {
            match fs::File::create_new(&path) {
                Ok(mut file) => {
                    if let Err(e) = fill(&mut file) {
                        drop(file);
                        let _ = fs::remove_file(&path);
                        return Err(creation_error(dir, &name, &e));
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        };
        match made {
            Ok(()) => {
                record_created(&path, folder);
                return Ok(Some(name));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = (name, Some(e)),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                if fs::symlink_metadata(&path).is_ok() { last = (name, Some(e)); continue; } // taken: the shell would offer to replace it
                return match as_admin::create(&path, folder, &mut fill) {
                    Ok(true) => { record_created(&path, folder); Ok(Some(name)) }
                    Ok(false) => Ok(None),
                    Err(_) => Err(creation_error(dir, &name, &e)),
                };
            }
            Err(e) => return Err(creation_error(dir, &name, &e)),
        }
    }
    let e = last.1.unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::AlreadyExists, "name not free"));
    Err(creation_error(dir, &last.0, &e))
}

/// Makes a new folder or text document in `dir`, reloads the view and opens the name box on the new row.
/// A failure is shown to the user; nothing changes silently.
pub(super) fn create_entry(h: HWND, dir: &PathBuf, folder: bool) {
    let base = if folder { new_folder_label() } else { new_text_name() };
    match new_entry(dir, base, folder) {
        Ok(name) => if name.is_some() { reload_then(h, || rename_new(name)) },
        Err(e) => warn(h, &e),
    }
}

/// After the reload that shows it: selects the new entry `name` and opens the name box on it, as Explorer does.
pub(super) fn rename_new(name: Option<String>) {
    let Some(name) = name else { return };
    select_row(&name);
    let (list, i) = ST.with_borrow(|st| (st.list, st.rows.iter().position(|r| r.name.eq_ignore_ascii_case(&name))));
    if let Some(i) = i { unsafe { SetFocus(list); } put(list, LVM_EDITLABELW, i, 0); }
}

// A same-drive move can merge two trees one file at a time. Keep the shell's conflict
// dialogs and undo, but never wait for PerformOperations in the browser's message loop.

mod as_admin;
mod folder;
pub(super) use folder::{folder_program, folder_program_label, switch_folder_program};
mod from_zip;
pub(super) use from_zip::{copy_paths, materialize, real_paths, taken, taken_out};
use from_zip::taken_by_job;
#[cfg(test)]
use from_zip::changed_after;
mod opening;
pub(super) use opening::{MOST, open_all, open_row};
mod open;
pub(crate) use open::{is_lnk, link_runas, shell_execute_path};
mod paste;
mod pasted;
pub(super) use pasted::{arrived, paste_here, show_pasted};
pub(super) use paste::*;

pub(super) fn in_zip() -> bool { zipx::split_zip(&cur_dir()).is_some() }

pub(super) fn warn(h: HWND, text: &str) {
    unsafe { MessageBoxW(h, w(text).as_ptr(), w("WinRust Explorer").as_ptr(), MB_ICONWARNING) };
}

/// What to say when `path` did not open; `why`: Windows' own words, if there are any.
pub(super) fn not_opened_text(path: &Path, why: &str) -> String {
    let header = tf!("Не удалось открыть «{}»", "Couldn't open \u{201C}{}\u{201D}", ja: "「{}」を開けませんでした", pt: "Não foi possível abrir \u{201C}{}\u{201D}", zh: "无法打开「{}」", es: "No se pudo abrir «{}»", de: "„{}“ konnte nicht geöffnet werden", fr: "Impossible d’ouvrir « {} »", tr: "\u{201C}{}\u{201D} açılamadı", tw: "無法開啟「{}」", uk: "Не вдалося відкрити «{}»", it: "Impossibile aprire “{}”", path.to_string_lossy());
    format!("{header}\n\n{why}").trim_end().to_string()
}

/// (archive, archive paths) when every one of `paths` is something inside one and the same .zip.
pub(super) fn zip_names(paths: &[PathBuf]) -> Option<(PathBuf, Vec<String>)> {
    let mut arc = None;
    let mut names = vec![];
    for p in paths {
        let (a, inner) = zipx::split_zip(p).filter(|(_, i)| !i.is_empty())?;
        if arc.get_or_insert_with(|| a.clone()) != &a { return None; }
        names.push(inner);
    }
    Some((arc?, names))
}

/// What activating a .zip file does (#1788): the user's default program when the folder menu's "Open .zip files with
/// the default app" option is on, its own window on the desktop, or the built-in viewer in a folder window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZipOpen { Shell, NewWindow, Viewer }

pub(super) fn zip_open(desktop: bool, default_app: bool) -> ZipOpen {
    if default_app { ZipOpen::Shell } else if desktop { ZipOpen::NewWindow } else { ZipOpen::Viewer }
}

/// Enter / double click on a row.
pub(super) unsafe fn activate(h: HWND, p: PathBuf, is_dir: bool) {
    // a file inside a zip: a real copy in the temp folder first
    if !is_dir && taken_by_job(h, std::slice::from_ref(&p), true) { return; }
    let p = match zip_names(std::slice::from_ref(&p)) {
        Some((arc, names)) if !is_dir => match materialize(&arc, &names) {
            Ok(mut v) => match v.pop() { Some(p) => p, None => return },
            Err(e) => return warn(h, &e),
        },
        _ => p,
    };
    let zip = (!is_dir && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && p.is_file()).then(|| zip_open(desk(), zip_default_app()));
    if is_bin(&p) { let _ = std::process::Command::new(env::current_exe().unwrap_or_default()).arg("--bin").spawn(); }
    else if is_dir && desk() { folder::open_desk_folder(h, p) }
    else if zip == Some(ZipOpen::NewWindow) { let _ = std::process::Command::new(env::current_exe().unwrap_or_default()).arg(p).spawn(); }
    else if is_dir { go(h, p) }
    else if sh::is_portable(&p) { let _ = sh::open_portable(h, &p); } // a file on a phone: the shell copies it out and opens it
    else if zip == Some(ZipOpen::Viewer) { load(h, p) } // a zip opens like a folder (on the desktop: in its own window, above, #738); "Extract here" is in its menu
    else if let Some(exe) = tool("photoview").filter(|_| is_pic(&p)) {
        winrust_common::files::add_to_recent(&p);
        let _ = std::process::Command::new(exe).arg(&p).spawn();
    }
    else {
        if !is_dir && p.is_file() {
            winrust_common::files::add_to_recent(&p);
        }
        shell_open(h, p);
    }
}

/// Opens a file with the user's default program on a worker thread (a zip too, when the folder menu's option is on,
/// #1788). Shortcuts marked "Run as administrator" (`SLDF_RUNAS_USER`) use the Shell's default context-menu verb so
/// elevation is preserved instead of running the unelevated `"open"` verb (#3106).
fn shell_open(h: HWND, p: PathBuf) {
    // On a worker: a handler can hold the call a long time (Media Player's "play" verb starts its COM
    // server, a phone or a slow network file), and the window's messages (right click, keys) must keep
    // running meanwhile. For regular files, "open" comes first: on Media Player's file types the default
    // verb is "play", a COM delegate that hands the file over through COM. Our Player only gets the file
    // as the argument of "open", so the default verb opened an empty Player and left the menu loop stuck.
    let hw = h as usize; // HWND is not Send
    let path = p;
    let (on_desk, request) = (desk(), wm::NETWORK_NAV.current());
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let lnk = open::is_lnk(&path);
        let run_as = lnk && open::link_runas(&path);
        // a normal shortcut to a folder is that folder: Windows would open it in its own Explorer (#2455)
        let folder_target = (lnk && !run_as).then(|| link_path(&path).filter(|t| t.is_dir())).flatten();
        match open::plan_open(lnk, run_as, folder_target) {
            open::OpenPlan::Folder(dir) => {
                if on_desk { return folder::open_desk_folder(hw as HWND, dir); }
                let _ = wm::NET.post(hw as isize, (request, dir, Ok(())));
                return;
            }
            open::OpenPlan::RunAs => open::shell_execute_path(hw as HWND, &path, None, true),
            open::OpenPlan::Open => open::shell_execute_path(hw as HWND, &path, None, false),
        }
        // an unassociated file makes Windows show its "How do you want to open this file?" chooser, which lands partly off
        // screen without Explorer as the shell (#191): pull it back in, as the context menu's own dialogs already are
        sh::keep_on_screen(sh::top_windows());
    });
}

#[cfg(test)]
mod new_entry_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("rx-new-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_get_numbers_after_the_first() {
        assert_eq!(new_entry_name("New folder", true, 1), "New folder");
        assert_eq!(new_entry_name("New folder", true, 2), "New folder (2)");
        assert_eq!(new_entry_name("New text document.txt", false, 3), "New text document (3).txt");
        assert_eq!(new_entry_name("v1.2", true, 2), "v1.2 (2)");
    }

    #[test]
    fn creating_skips_taken_names_without_touching_existing_files() {
        let d = temp_dir("taken");
        fs::write(d.join("New text document.txt"), "keep me").unwrap();
        fs::create_dir(d.join("New folder")).unwrap();
        let file = new_entry(&d, "New text document.txt", false).unwrap().unwrap();
        let folder = new_entry(&d, "New folder", true).unwrap().unwrap();
        assert_eq!(file, "New text document (2).txt");
        assert_eq!(folder, "New folder (2)");
        assert_eq!(fs::read_to_string(d.join("New text document.txt")).unwrap(), "keep me");
        assert!(d.join(&file).is_file() && fs::metadata(d.join(&file)).unwrap().len() == 0);
        assert!(d.join(&folder).is_dir());
        fs::write(d.join("New text document (2).txt"), "").unwrap();
        assert_eq!(new_entry(&d, "New text document.txt", false).unwrap().unwrap(), "New text document (3).txt");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_zip_opens_with_the_default_app_only_when_the_option_is_on() {
        assert_eq!(zip_open(false, false), ZipOpen::Viewer); // a folder window: the built-in viewer
        assert_eq!(zip_open(true, false), ZipOpen::NewWindow); // the desktop: in its own window (#738)
        assert_eq!(zip_open(false, true), ZipOpen::Shell); // "Open .zip files with the default app"
        assert_eq!(zip_open(true, true), ZipOpen::Shell);
    }

    #[test]
    fn an_edited_temp_folder_is_noticed() {
        let d = temp_dir("edited");
        fs::create_dir(d.join("sub")).unwrap();
        fs::write(d.join("sub/a.txt"), "a").unwrap();
        let now = std::time::SystemTime::now();
        let hour = std::time::Duration::from_secs(3600);
        assert!(!changed_after(&d, now + hour));
        assert!(changed_after(&d, now - hour));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failed_creation_reports_the_reason() {
        let d = temp_dir("fail");
        let gone = d.join("missing");
        let err = new_entry(&gone, "New folder", true).unwrap_err();
        assert!(err.contains("New folder") && err.contains("missing"), "{err}");
        fs::remove_dir_all(&d).unwrap();
    }
}
