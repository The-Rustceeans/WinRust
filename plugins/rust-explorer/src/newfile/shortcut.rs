//! rust-explorer: "New" > "Shortcut…" (#1888): asks what the shortcut opens, its arguments and its name.
use crate::*;
use super::{dialog::{EN_CHANGE, WM_DLG_KEY, WM_DLG_LEAVE, button, cancel_label, dlg_edit_proc}, registry::expand_env};
use std::cell::RefCell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{EnableWindow, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_TAB}, Shell::SetWindowSubclass}};

const ID_EDIT: usize = 101; // the first field: `edits` holds the target, its arguments and the name
const CANCEL: usize = 1;
const CREATE: usize = 2;
const BROWSE: usize = 3;

struct Dlg {
    win: HWND,
    edits: [HWND; 3],
    dir: PathBuf,
    error: String,
    busy: bool, // the worker is making the shortcut
    done: bool,
    made: Option<PathBuf>,
    hot: usize, // 0 none, else CANCEL, CREATE, BROWSE
    tracking: bool,
    brush: HBRUSH,
}

thread_local! { static DLG: RefCell<Option<Dlg>> = const { RefCell::new(None) }; }

/// What the target field names, and the arguments typed after a quoted path. None: not a full path.
fn parse_target(text: &str) -> Option<(PathBuf, String)> {
    let text = expand_env(text.trim());
    let (path, args) = match text.strip_prefix('"') {
        Some(rest) => rest.split_once('"').unwrap_or((rest, "")),
        None => (text.as_str(), ""),
    };
    let path = PathBuf::from(path.trim());
    path.is_absolute().then(|| (path, args.trim().to_string()))
}

/// The shortcut's name when none was typed: the target's own, a file's without its extension, a drive's letter.
fn default_name(target: &Path, folder: bool) -> String {
    let name = if folder { target.file_name() } else { target.file_stem() };
    name.map_or_else(|| {
        let root = target.to_string_lossy();
        root.trim_end_matches(['\\', '/', ':']).rsplit(['\\', '/']).next().unwrap_or_default().to_string()
    }, |n| n.to_string_lossy().into_owned())
}

/// The typed name without the ".lnk" we add. None: a character no file name can have.
fn clean_name(typed: &str) -> Option<&str> {
    let name = typed.trim();
    let cut = name.len().saturating_sub(4);
    let name = if name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(".lnk") { name[..cut].trim_end() } else { name };
    (!name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])).then_some(name)
}

/// Off the UI thread: the target may be on a slow network.
fn make(target: &Path, args: &str, name: &str, dir: &Path) -> Result<PathBuf, String> {
    let meta = fs::metadata(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let name = if name.is_empty() { default_name(target, meta.is_dir()) } else { name.to_string() };
    sh::write_shortcut(target, args, jobs::free_name(dir, &format!("{name}.lnk"), false))
}

#[derive(Clone, Copy)]
struct Lay { pills: [RECT; 3], browse: RECT, create: RECT, cancel: RECT }

/// Three fields under their labels, the target's with "Browse…" beside it.
fn lay(w: i32, h: i32) -> Lay {
    let (pad, bw, bh) = (ui::sc(24), ui::sc(92), ui::sc(32));
    let pills = [40, 106, 172].map(|y| RECT { left: pad, top: ui::sc(y), right: w - pad, bottom: ui::sc(y) + bh });
    let browse = RECT { left: w - pad - bw, ..pills[0] };
    let bottom = h - ui::sc(20);
    let create = RECT { left: w - pad - bw, top: bottom - bh, right: w - pad, bottom };
    let cancel = RECT { left: create.left - ui::sc(8) - bw, right: create.left - ui::sc(8), ..create };
    Lay { pills: [RECT { right: browse.left - ui::sc(8), ..pills[0] }, pills[1], pills[2]], browse, create, cancel }
}

unsafe fn client(win: HWND) -> RECT {
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(win, &mut rc);
    rc
}

unsafe fn paint(win: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(win, &mut ps);
    let (rc, p) = (client(win), ui::pal());
    ui::fill(dc, rc, p.bg, 0);
    let l = lay(rc.right, rc.bottom);
    let (f_lbl, f_btn) = (ui::font(13, 400, ui::ui_face()) as HFONT, ui::font(14, 400, ui::ui_face()) as HFONT);
    let old = SelectObject(dc, f_lbl);
    SetBkMode(dc, TRANSPARENT as i32);
    let labels = [
        t!("Расположение файла или папки", "Location of the file or folder", ar: "موقع الملف أو المجلد", ja: "ファイルまたはフォルダーの場所", pt: "Local do arquivo ou da pasta", zh: "文件或文件夹的位置", es: "Ubicación del archivo o la carpeta", de: "Speicherort der Datei oder des Ordners", fr: "Emplacement du fichier ou du dossier", tr: "Dosyanın veya klasörün konumu", tw: "檔案或資料夾的位置", ko: "파일 또는 폴더의 위치", uk: "Розташування файлу або папки", it: "Posizione del file o della cartella"),
        t!("Аргументы (необязательно)", "Arguments (optional)", ar: "الوسائط (اختياري)", ja: "引数 (省略可)", pt: "Argumentos (opcional)", zh: "参数（可选）", es: "Argumentos (opcional)", de: "Argumente (optional)", fr: "Arguments (facultatif)", tr: "Bağımsız değişkenler (isteğe bağlı)", tw: "引數（選填）", ko: "인수(선택 사항)", uk: "Аргументи (необов'язково)", it: "Argomenti (facoltativo)"),
        t!("Имя ярлыка (необязательно)", "Name of the shortcut (optional)", ar: "اسم الاختصار (اختياري)", ja: "ショートカットの名前 (省略可)", pt: "Nome do atalho (opcional)", zh: "快捷方式名称（可选）", es: "Nombre del acceso directo (opcional)", de: "Name der Verknüpfung (optional)", fr: "Nom du raccourci (facultatif)", tr: "Kısayolun adı (isteğe bağlı)", tw: "捷徑名稱（選填）", ko: "바로 가기 이름(선택 사항)", uk: "Назва ярлика (необов'язково)", it: "Nome del collegamento (facoltativo)"),
    ];
    let line = |top: i32| RECT { left: ui::sc(24), top, right: rc.right - ui::sc(24), bottom: top + ui::sc(20) };
    for (pill, label) in l.pills.iter().zip(labels) {
        ui::text(dc, label, line(pill.top - ui::sc(22)), p.dim, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        ui::fill(dc, *pill, ui::pill(), ui::sc(8));
    }
    let (error, hot) = DLG.with_borrow(|d| d.as_ref().map_or((String::new(), 0), |d| (d.error.clone(), d.hot)));
    if !error.is_empty() { ui::text(dc, &error, line(l.pills[2].bottom + ui::sc(6)), ui::error_red(), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS); }
    SelectObject(dc, f_btn);
    button(dc, l.browse, t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", de: "Durchsuchen…", fr: "Parcourir…", tr: "Gözat…", tw: "瀏覽…", ko: "찾아보기…", uk: "Огляд…", it: "Sfoglia…"), false, hot == BROWSE);
    button(dc, l.cancel, cancel_label(), false, hot == CANCEL);
    button(dc, l.create, t!("Создать", "Create", ar: "إنشاء", ja: "作成", pt: "Criar", zh: "创建", es: "Crear", de: "Erstellen", fr: "Créer", tr: "Oluştur", tw: "建立", ko: "만들기", uk: "Створити", it: "Crea"), true, hot == CREATE);
    SelectObject(dc, old);
    DeleteObject(f_lbl as _);
    DeleteObject(f_btn as _);
    EndPaint(win, &ps);
}

unsafe fn text_of(edit: HWND) -> String {
    let mut buf = vec![0u16; GetWindowTextLengthW(edit).max(0) as usize + 1];
    let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

unsafe fn fail(win: HWND, error: String) {
    DLG.with_borrow_mut(|d| if let Some(d) = d { d.error = error; d.busy = false; });
    InvalidateRect(win, ptr::null(), 0);
}

unsafe fn submit() {
    let Some((win, edits, dir)) = DLG.with_borrow(|d| d.as_ref().filter(|d| !d.busy).map(|d| (d.win, d.edits, d.dir.clone()))) else { return };
    let [target, args, name] = edits.map(|e| text_of(e));
    let Some((target, more)) = parse_target(&target) else {
        return fail(win, t!("Введите полный путь к файлу или папке", "Enter the full path of a file or folder", ar: "أدخل المسار الكامل لملف أو مجلد", ja: "ファイルまたはフォルダーの完全なパスを入力してください", pt: "Insira o caminho completo de um arquivo ou pasta", zh: "请输入文件或文件夹的完整路径", es: "Escribe la ruta completa de un archivo o una carpeta", de: "Geben Sie den vollständigen Pfad einer Datei oder eines Ordners ein", fr: "Entrez le chemin complet d’un fichier ou d’un dossier", tr: "Bir dosyanın veya klasörün tam yolunu girin", tw: "請輸入檔案或資料夾的完整路徑", ko: "파일 또는 폴더의 전체 경로를 입력하세요", uk: "Введіть повний шлях до файлу або папки", it: "Inserisci il percorso completo di un file o di una cartella").into());
    };
    let Some(name) = clean_name(&name).map(str::to_string) else { return warn(win, bad_name_text()) };
    let args = format!("{more} {}", args.trim()).trim().to_string();
    DLG.with_borrow_mut(|d| if let Some(d) = d { d.busy = true; });
    let to = win as isize;
    std::thread::spawn(move || {
        sh::init();
        let _ = wm::LINK_MADE.post(to, make(&target, &args, &name, &dir));
    });
}

/// "Browse…": a file. The name follows it while it is empty.
unsafe fn browse(win: HWND) {
    let label = t!("Все файлы", "All files", ar: "كل الملفات", ja: "すべてのファイル", pt: "Todos os arquivos", zh: "所有文件", es: "Todos los archivos", de: "Alle Dateien", fr: "Tous les fichiers", tr: "Tüm dosyalar", tw: "所有檔案", ko: "모든 파일", uk: "Усі файли", it: "Tutti i file");
    let Some(path) = winrust_picker::choose(win, &format!("{label}|*.*|"), || openwith::native_file(win, label, "*.*", title())) else { return };
    let Some([target, _, name]) = DLG.with_borrow(|d| d.as_ref().map(|d| d.edits)) else { return };
    SetWindowTextW(target, w(&path.to_string_lossy()).as_ptr());
    if GetWindowTextLengthW(name) == 0 { SetWindowTextW(name, w(&default_name(&path, false)).as_ptr()); }
    SetFocus(name);
}

fn close() { DLG.with_borrow_mut(|d| if let Some(d) = d { d.done = true; }); }

unsafe extern "system" fn proc(win: HWND, msg: u32, wp: usize, lp: isize) -> LRESULT {
    let hit = || {
        let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
        let (rc, inside) = (client(win), |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
        let l = lay(rc.right, rc.bottom);
        [(l.cancel, CANCEL), (l.create, CREATE), (l.browse, BROWSE)].iter().find(|(r, _)| inside(r)).map_or(0, |b| b.1)
    };
    let hover = |now: usize, tracking: bool| {
        let was = DLG.with_borrow_mut(|d| d.as_mut().map(|d| (std::mem::replace(&mut d.hot, now), std::mem::replace(&mut d.tracking, tracking))));
        if was.is_some_and(|w| w.0 != now) { InvalidateRect(win, ptr::null(), 0); }
        was.is_some_and(|w| w.1)
    };
    match msg {
        WM_PAINT => { paint(win); 0 }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, ui::pal().text);
            SetBkColor(wp as HDC, ui::pill());
            DLG.with_borrow(|d| d.as_ref().map_or(0, |d| d.brush as LRESULT))
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE => {
            if DLG.with_borrow_mut(|d| d.as_mut().is_some_and(|d| !std::mem::take(&mut d.error).is_empty())) { InvalidateRect(win, ptr::null(), 0); }
            0
        }
        WM_DLG_KEY => {
            match wp as u16 {
                VK_RETURN => submit(),
                VK_ESCAPE => close(),
                VK_TAB => if let Some(edits) = DLG.with_borrow(|d| d.as_ref().map(|d| d.edits)) {
                    let step = if GetKeyState(VK_SHIFT as i32) < 0 { 2 } else { 1 };
                    SetFocus(edits[(lp as usize - ID_EDIT + step) % 3]);
                },
                _ => {}
            }
            0
        }
        wm::WM_LINK_MADE => {
            match wm::LINK_MADE.take(wp) {
                Ok(lnk) => DLG.with_borrow_mut(|d| if let Some(d) = d { d.made = Some(lnk); d.done = true; }),
                Err(e) => fail(win, e),
            }
            0
        }
        WM_MOUSEMOVE => {
            if !hover(hit(), true) { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: win, dwHoverTime: 0 }); }
            0
        }
        WM_DLG_LEAVE => { hover(0, false); 0 }
        WM_LBUTTONUP => {
            match hit() { CANCEL => close(), CREATE => submit(), BROWSE => browse(win), _ => {} }
            0
        }
        WM_CLOSE => { close(); 0 }
        _ => DefWindowProcW(win, msg, wp, lp),
    }
}

fn title() -> &'static str { t!("Новый ярлык", "New shortcut", ar: "اختصار جديد", ja: "新しいショートカット", pt: "Novo atalho", zh: "新建快捷方式", es: "Nuevo acceso directo", de: "Neue Verknüpfung", fr: "Nouveau raccourci", tr: "Yeni kısayol", tw: "新增捷徑", ko: "새 바로 가기", uk: "Новий ярлик", it: "Nuovo collegamento") }

/// Asks for a new shortcut in `dir` and makes it. Modal: `h` is disabled meanwhile. Returns the file made, None when cancelled.
pub(super) unsafe fn ask(h: HWND, dir: &Path) -> Option<PathBuf> {
    if let Some(open) = DLG.with_borrow(|d| d.as_ref().map(|d| d.win)) { SetForegroundWindow(open); return None; } // the desktop stays usable behind it
    let (inst, class) = (GetModuleHandleW(ptr::null()), w("RxNewShortcut"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
    let owner = if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) };
    let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let mut r = RECT { left: 0, top: 0, right: ui::sc(480), bottom: ui::sc(294) };
    AdjustWindowRectEx(&mut r, style, 0, ex);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = appchooser::centred(owner, ww, wh);
    let win = CreateWindowExW(ex, class.as_ptr(), w(title()).as_ptr(), style, x, y, ww, wh, owner, ptr::null_mut(), inst, ptr::null());
    if win.is_null() { return None; }
    let (font, rc) = (ui::font(14, 400, ui::ui_face()), client(win));
    let mut id = ID_EDIT;
    let edits = lay(rc.right, rc.bottom).pills.map(|p| {
        let (dx, dy) = (ui::sc(10), ui::sc(5));
        let e = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32, p.left + dx, p.top + dy, p.right - p.left - 2 * dx, p.bottom - p.top - 2 * dy, win, id as _, inst, ptr::null());
        SendMessageW(e, WM_SETFONT, font as usize, 1);
        SetWindowSubclass(e, Some(dlg_edit_proc), id, 0);
        id += 1;
        e
    });
    DLG.set(Some(Dlg { win, edits, dir: dir.to_path_buf(), error: String::new(), busy: false, done: false, made: None, hot: 0, tracking: false, brush: CreateSolidBrush(ui::pill()) }));
    ui::dark_title(win);
    if !owner.is_null() { EnableWindow(owner, 0); }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edits[0]);
    let mut msg: MSG = std::mem::zeroed();
    while !DLG.with_borrow(|d| d.as_ref().is_none_or(|d| d.done)) {
        if !winrust_common::msg::next(&mut msg) { PostQuitMessage(msg.wParam as i32); break; } // not ours: the program is quitting
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if !owner.is_null() { EnableWindow(owner, 1); }
    DestroyWindow(win);
    if !owner.is_null() { SetForegroundWindow(owner); }
    DeleteObject(font as _);
    let d = DLG.take()?;
    DeleteObject(d.brush as _);
    d.made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_is_a_full_path_with_arguments_after_quotes() {
        let of = |s: &str| parse_target(s).map(|(p, a)| (p.to_string_lossy().into_owned(), a));
        let is = |p: &str, a: &str| Some((p.to_string(), a.to_string()));
        assert_eq!(of(r" C:\My Files\a b.txt "), is(r"C:\My Files\a b.txt", ""));
        assert_eq!(of(r#""C:\My Files\tool.exe" -x "one two""#), is(r"C:\My Files\tool.exe", r#"-x "one two""#));
        assert_eq!(of(r#""C:\a.txt"#), is(r"C:\a.txt", ""));
        for bad in ["", "  ", "notepad", r"docs\a.txt", "https://example.com"] { assert_eq!(of(bad), None, "{bad:?}"); }
    }

    #[test]
    fn an_empty_name_is_taken_from_the_target() {
        assert_eq!(default_name(Path::new(r"C:\a\Tool.v2.exe"), false), "Tool.v2");
        assert_eq!(default_name(Path::new(r"C:\a\My.Folder"), true), "My.Folder");
        assert_eq!(default_name(Path::new(r"D:\"), true), "D");
        assert_eq!(default_name(Path::new(r"\\server\share\"), true), "share");
    }

    #[test]
    fn typed_names_lose_the_extension_and_cannot_hold_path_characters() {
        assert_eq!(clean_name(" Notes "), Some("Notes"));
        assert_eq!(clean_name("Notes.LNK"), Some("Notes"));
        assert_eq!(clean_name("日本"), Some("日本"));
        assert_eq!(clean_name(""), Some(""));
        for bad in [r"a\b", "a/b", "a:b", "what?", "<x>"] { assert_eq!(clean_name(bad), None, "{bad:?}"); }
    }

    #[test]
    fn a_shortcut_is_made_beside_one_of_the_same_name() {
        let d = env::temp_dir().join(format!("rx-new-lnk-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let file = d.join("one.txt");
        fs::write(&file, "x").unwrap();
        sh::init();
        assert_eq!(make(&file, "-a", "", &d).unwrap(), d.join("one.lnk"));
        assert_eq!(make(&file, "", "one", &d).unwrap(), d.join("one (2).lnk"));
        assert!(make(&d.join("missing"), "", "", &d).is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
