//! topbar: macOS dock app names, hover labels, and clock text.

use super::*;

thread_local! {
    static NAMES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new()); // exe -> product name
}

/// The product name of an exe ("Google Chrome"), else its file name; cached.
pub(crate) unsafe fn app_name(exe: &str) -> String {
    if let Some(n) = NAMES.with_borrow(|m| m.get(exe).cloned()) {
        return n;
    }
    let stem = || std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // the version resource's FileDescription, else its ProductName (`version_strings`)
    let mut name = crate::apps::version_strings(exe).into_iter().next().unwrap_or_default();
    if name.is_empty() {
        name = stem();
    }
    NAMES.with_borrow_mut(|m| m.insert(exe.to_string(), name.clone()));
    name
}

/// What people call the app: its name in the Start menu (a store app's by its app id, any other by the exe its
/// shortcut starts), else what the exe says of itself. "" when nothing is known. `w` is a window of it, if one is open;
/// `pin_id` the app id its pin carries, if it is pinned.
pub(crate) unsafe fn real_name(exe: &str, w: HWND, pin_id: &str) -> String {
    thread_local! { static IDS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new()); } // store app ids, by exe
    let low = exe.to_lowercase();
    let mut id = pin_id.to_lowercase();
    if id.is_empty() && !w.is_null() {
        if is_host(exe) {
            id = win_aumid(w); // a store app in Windows' frame window: the window carries the id
        } else if low.contains("\\windowsapps\\") {
            id = IDS.with_borrow(|m| m.get(&low).cloned()).unwrap_or_else(|| {
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                let id = proc_aumid(pid).to_lowercase();
                IDS.with_borrow_mut(|m| m.insert(low.clone(), id.clone()));
                id
            });
        }
    }
    // A store app that is not running (pinned to Start by its program file) has no window to ask for its id. Its
    // folder names the package: "...\WindowsApps\Microsoft.ScreenSketch_11.2610.23.0_x64__8wekyb3d8bbwe\..." is
    // the family microsoft.screensketch_8wekyb3d8bbwe, and the app ids of the Start menu begin with that and a "!".
    let family = low.split_once("\\windowsapps\\").and_then(|(_, rest)| {
        let parts: Vec<&str> = rest.split('\\').next()?.split('_').collect();
        (parts.len() >= 5).then(|| format!("{}_{}!", parts[0], parts[parts.len() - 1]))
    });
    let found = fly::APP_NAMES.lock().unwrap().as_ref().and_then(|(exes, ids)| {
        ids.get(&id)
            .filter(|_| !id.is_empty())
            .or_else(|| exes.get(&low))
            .or_else(|| family.as_ref().filter(|_| id.is_empty()).and_then(|f| ids.iter().find(|(k, _)| k.starts_with(f.as_str())).map(|(_, v)| v)))
            .cloned()
    });
    match found {
        Some(n) => n,
        None if low.is_empty() || is_host(exe) => String::new(),
        None if low.ends_with("\\explorer.exe") => t!("Проводник", "File Explorer", ar: "مستكشف الملفات", ja: "エクスプローラー", pt: "Explorador de Arquivos", zh: "文件资源管理器", es: "Explorador de archivos", tw: "檔案總管", uk: "Провідник", fr: "Explorateur de fichiers", de: "Explorer", tr: "Dosya Gezgini", pl: "Eksplorator plików").into(),
        None => app_name(exe),
    }
}

/// Dock button `i`'s app: (exe path, a window of it or null, its pin's app id, its pin's file name).
pub(super) unsafe fn button_app(i: usize) -> Option<(String, HWND, String, String)> {
    BTNS.with_borrow(|b| {
        let b = b.get(i)?;
        PINS.with_borrow(|pins| {
            let pin = b.pin.and_then(|p| pins.get(p));
            let w = b.wins.first().copied().unwrap_or(null_mut());
            let exe = if w.is_null() { pin.map(|p| p.target.clone()).unwrap_or_default() } else { exe_of(w) };
            let stem = pin.map(|p| std::path::Path::new(&wstr_of(&p.lnk)).file_stem().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
            Some((exe, w, pin.map(|p| p.aumid.clone()).unwrap_or_default(), stem))
        })
    })
}

/// The name label of dock button `i`: the app's name (not a window title, as on a Mac).
pub(crate) unsafe fn label(i: i32) -> String {
    if i == 0 {
        return t!("Пуск", "Start", ar: "ابدأ", ja: "スタート", pt: "Iniciar", zh: "开始", es: "Iniciar", tw: "開始", uk: "Пуск", fr: "Démarrer", de: "Start", tr: "Başlat", pl: "Start").into();
    }
    let Some((exe, w, pin_id, stem)) = button_app(i as usize) else { return String::new() };
    let name = real_name(&exe, w, &pin_id);
    if !name.is_empty() {
        name
    } else if !stem.is_empty() {
        stem
    } else if !w.is_null() {
        win_title(w)
    } else {
        String::new()
    }
}

/// The time and the date on one line.
pub(crate) unsafe fn clock_line() -> String {
    if settings::clock_format::custom() {
        let (a, b) = clock_texts();
        return if b.is_empty() { a } else { format!("{a}  •  {b}") };
    }
    let t = display_now(); // the clock's own time zone, as the time beside it
    let mut b = [0u16; 40];
    let n = GetDateFormatW(0x0400, 0, &t, wide("ddd d").as_ptr(), b.as_mut_ptr(), 40).max(1) as usize - 1;
    format!("{}  \u{2022}  {}", clock_texts().0, String::from_utf16_lossy(&b[..n]))
}
