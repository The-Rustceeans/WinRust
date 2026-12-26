use super::*;

// ---------- showing ----------

/// Called once the desktop window exists: shows the saved fences (and reads their file the first time).
pub(crate) fn load_and_show(h: HWND) {
    if !LOADED.swap(true, Relaxed) {
        let text = fs::read_to_string(file()).unwrap_or_default();
        let fences = load_text(&text);
        if let Ok(mut f) = FENCES.lock() { *f = fences; }
        save(); // normalize: a fresh install writes an empty file, so a later first save has something to grow from
    }
    refresh_folder_sheets(); // a mirror sheet's items are a runtime cache of its saved folder; fill it before painting
    prune_missing_item_members();
    let idxs: Vec<usize> = FENCES.lock().map(|f| (0..f.len()).collect()).unwrap_or_default();
    for i in idxs { show(h, i); }
}

/// The background menu's "New fence": an empty items sheet near the pointer.
pub(crate) fn create(h: HWND, at: Option<Option<POINT>>) {
    let n = FENCES.lock().map(|f| f.len()).unwrap_or(0);
    let mut pt = at.flatten().unwrap_or(POINT { x: sc(160), y: sc(120) });
    unsafe { ScreenToClient(h, &mut pt) };
    let (fw, fh) = (sc(320), sc(260));
    let title = t!("收纳格", "Fence", ja: "収納", pt: "Cerca", zh: "收纳格", es: "Valla", de: "Fence", fr: "Fence", tr: "Çit", tw: "收納格", ko: "펜스", pl: "Zagroda").to_string();
    let fence = Fence { sheets: vec![Sheet::new(&format!("{title} {}", n + 1))], active: 0, x: pt.x, y: pt.y, w: fw, h: fh, hwnd: std::cell::Cell::new(0), sel: std::cell::RefCell::new(Selection::default()) };
    if let Ok(mut f) = FENCES.lock() { f.push(fence); }
    let i = FENCES.lock().map(|f| f.len() - 1).unwrap_or(0);
    show(h, i);
    save();
}

pub(crate) fn show(h: HWND, i: usize) {
    register_class();
    let (fx, fy, fw, fh, title) = FENCES.lock().map(|f| {
        let f = &f[i];
        (f.x, f.y, f.w, f.h, format!("fence {i}"))
    }).unwrap_or((0, 0, 0, 0, String::new()));
    let inst = unsafe { GetModuleHandleW(ptr::null()) };
    // an owned popup, not a child: the owner contract keeps the fence above the desktop (whose own reloads raise the
    // full-screen icon list and would fight a sibling) and below every normal application window, like Fences does.
    // Layered: the body's alpha follows the bar's opacity. Activatable: the inline rename box needs the keyboard,
    // and a WS_EX_NOACTIVATE host loses the focus the moment the box takes it.
    let hwnd = unsafe {
        CreateWindowExW(WS_EX_LAYERED, w("WinRustFence").as_ptr(), w(&title).as_ptr(), WS_POPUP | WS_VISIBLE,
            fx, fy, fw, fh, h, ptr::null_mut(), inst, ptr::null())
    };
    if !hwnd.is_null() {
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, i as isize) };
        lower_fence(hwnd);
        register_drop(hwnd as isize, i);
        if let Ok(f) = FENCES.lock() { if let Some(f) = f.get(i) { f.hwnd.set(hwnd as isize); } }
        apply_opacity(hwnd);
    }
}

/// The bar's opacity reaches the fence through its own paint (the body's alpha), so a change just repaints it.
pub(crate) fn apply_opacity(hwnd: HWND) {
    unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
}

/// Every fence takes the bar's current opacity and colour: the desktop's 2 s tick calls it.
pub(crate) fn refresh_look() {
    refresh_folder_sheets(); // mapped folders also pick up added/removed files on this periodic refresh
    prune_missing_item_members(); // Shell delete/cut/rename from an item menu removes or renames the real desktop file
    let hwnds: Vec<isize> = FENCES.lock().map(|f| f.iter().map(|f| f.hwnd.get()).collect()).unwrap_or_default();
    for hwnd in hwnds { if hwnd != 0 { lower_fence(hwnd as *mut _); apply_opacity(hwnd as *mut _); unsafe { InvalidateRect(hwnd as *mut _, ptr::null(), 0) }; } }
}

// (the former self-probe on the 2 s timer is gone: the UI thread probing itself proved nothing; the independent
// watchdog thread below is the real hang detector)

pub(crate) fn register_class() {
    if CLASS.swap(true, Relaxed) { return; }
    let cls = w("WinRustFence"); // the wide name must outlive the class registration
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS, // without it a second click within the double-click time never becomes WM_LBUTTONDBLCLK
        lpfnWndProc: Some(fence_proc),
        hInstance: unsafe { GetModuleHandleW(ptr::null()) },
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        lpszClassName: cls.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassExW(&wc) };
}

/// Tells the desktop to relist its rows (a fence took or gave back names). The fence is an owned popup: the
/// message goes to its owner, the desktop window.
pub(crate) fn reload_desktop(h: HWND) { unsafe { let owner = GetWindow(h, GW_OWNER); if !owner.is_null() { let _ = PostMessageW(owner, WM_DESKCHANGED, 0, 0); } } }