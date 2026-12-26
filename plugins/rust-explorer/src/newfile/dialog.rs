use crate::*;
use super::{add_type, normalize_ext};
use std::cell::RefCell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{EnableWindow, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN, VK_TAB}, Shell::{DefSubclassProc, SetWindowSubclass}}};

pub(super) const WM_DLG_KEY: u32 = WM_APP + 50;
pub(super) const WM_DLG_LEAVE: u32 = 0x02A3;
pub(super) const EN_CHANGE: usize = 0x0300;
const ID_EXT: usize = 101;
const ID_NAME: usize = 102;

struct Dlg {
    win: HWND,
    ext: HWND,
    name: HWND,
    error: String,
    done: bool,
    hot: u8, // 0 none, 1 Cancel, 2 Add
    tracking: bool,
    brush: HBRUSH,
    font: isize,
}

thread_local! { static DLG: RefCell<Option<Dlg>> = const { RefCell::new(None) }; }

struct DlgLay { ext_pill: RECT, ext_edit: RECT, name_pill: RECT, name_edit: RECT, add: RECT, cancel: RECT }

fn dlg_lay(w: i32, h: i32) -> DlgLay {
    let pad = ui::sc(24);
    let eh = ui::sc(32);
    let ext_pill = RECT { left: pad, top: ui::sc(40), right: w - pad, bottom: ui::sc(40) + eh };
    let name_pill = RECT { left: pad, top: ui::sc(106), right: w - pad, bottom: ui::sc(106) + eh };
    let inset = |r: &RECT| RECT { left: r.left + ui::sc(10), top: r.top + ui::sc(5), right: r.right - ui::sc(10), bottom: r.bottom - ui::sc(5) };
    let (bw, bh) = (ui::sc(92), ui::sc(32));
    let bottom = h - ui::sc(20);
    let add = RECT { left: w - pad - bw, top: bottom - bh, right: w - pad, bottom };
    let cancel = RECT { left: add.left - ui::sc(8) - bw, top: add.top, right: add.left - ui::sc(8), bottom: add.bottom };
    DlgLay { ext_pill, ext_edit: inset(&ext_pill), name_pill, name_edit: inset(&name_pill), add, cancel }
}

pub(super) fn cancel_label() -> &'static str { t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати", it: "Annulla") }

/// A button of our dialogs: the accent for the main one, a step up from the background for the others.
pub(super) unsafe fn button(dc: HDC, r: RECT, label: &str, primary: bool, is_hot: bool) {
    let p = ui::pal();
    let bg = if primary {
        if is_hot { winrust_common::style::mix(p.accent, p.text, 0.15) } else { p.accent }
    } else if is_hot {
        winrust_common::style::mix(p.bg, p.text, 0.14)
    } else {
        winrust_common::style::mix(p.bg, p.text, 0.08)
    };
    ui::fill(dc, r, bg, ui::sc(16));
    let fg = if primary { winrust_common::style::on_accent() } else { p.text };
    ui::text(dc, label, r, fg, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
}

unsafe fn dlg_paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hw, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hw, &mut rc);
    let p = ui::pal();
    ui::fill(dc, rc, p.bg, 0);
    let l = dlg_lay(rc.right, rc.bottom);
    let pad = ui::sc(24);
    let (f_lbl, f_btn) = (ui::font(13, 400, ui::ui_face()) as HFONT, ui::font(14, 400, ui::ui_face()) as HFONT);
    let old = SelectObject(dc, f_lbl);
    SetBkMode(dc, TRANSPARENT as i32);
    let ext_lbl = t!("Расширение (например, .md)", "Extension (for example .md)", ar: "الامتداد (على سبيل المثال .md)", ja: "拡張子 (例: .md)", pt: "Extensão (por exemplo, .md)", zh: "文件扩展名（例如 .md）", es: "Extensión (por ejemplo, .md)", de: "Erweiterung (zum Beispiel .md)", fr: "Extension (par exemple .md)", tr: "Uzantı (örneğin .md)", tw: "副檔名（例如 .md）", uk: "Розширення (наприклад, .md)", it: "Estensione (per esempio .md)");
    ui::text(dc, ext_lbl, RECT { left: pad, top: ui::sc(18), right: rc.right - pad, bottom: ui::sc(38) }, p.dim, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let name_lbl = t!("Название типа (необязательно)", "Type name (optional)", ar: "اسم النوع (اختياري)", ja: "種類の名前 (省略可)", pt: "Nome do tipo (opcional)", zh: "类型名称（可选）", es: "Nombre del tipo (opcional)", de: "Typname (optional)", fr: "Nom du type (facultatif)", tr: "Tür adı (isteğe bağlı)", tw: "類型名稱（選填）", uk: "Назва типу (необов'язково)", it: "Nome del tipo (facoltativo)");
    ui::text(dc, name_lbl, RECT { left: pad, top: ui::sc(84), right: rc.right - pad, bottom: ui::sc(104) }, p.dim, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    ui::fill(dc, l.ext_pill, ui::pill(), ui::sc(8));
    ui::fill(dc, l.name_pill, ui::pill(), ui::sc(8));
    let err = DLG.with_borrow(|d| d.as_ref().map(|d| d.error.clone()).unwrap_or_default());
    if !err.is_empty() {
        ui::text(dc, &err, RECT { left: pad, top: ui::sc(142), right: rc.right - pad, bottom: ui::sc(162) }, ui::error_red(), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    SelectObject(dc, f_btn);
    let hot = DLG.with_borrow(|d| d.as_ref().map(|d| d.hot).unwrap_or(0));
    let add_lbl = t!("Добавить", "Add", ar: "إضافة", ja: "追加", pt: "Adicionar", zh: "添加", es: "Agregar", de: "Hinzufügen", fr: "Ajouter", tr: "Ekle", tw: "新增", uk: "Додати", it: "Aggiungi");
    button(dc, l.cancel, cancel_label(), false, hot == 1);
    button(dc, l.add, add_lbl, true, hot == 2);
    SelectObject(dc, old);
    DeleteObject(f_lbl as _);
    DeleteObject(f_btn as _);
    EndPaint(hw, &ps);
}

unsafe fn dlg_text(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

unsafe fn dlg_submit() {
    let Some((win, ext_h, name_h)) = DLG.with_borrow(|d| d.as_ref().map(|d| (d.win, d.ext, d.name))) else { return };
    let Some(ext) = normalize_ext(&dlg_text(ext_h)) else {
        DLG.with_borrow_mut(|d| if let Some(d) = d { d.error = t!("Введите правильное расширение, например .md", "Enter a valid extension, for example .md", ar: "أدخل امتدادًا صالحًا، على سبيل المثال .md", ja: "有効な拡張子を入力してください (例: .md)", pt: "Digite uma extensão válida, por exemplo .md", zh: "请输入有效的扩展名，例如 .md", es: "Escriba una extensión válida, por ejemplo .md", de: "Geben Sie eine gültige Erweiterung ein, zum Beispiel .md", fr: "Saisissez une extension valide, par exemple .md", tr: "Geçerli bir uzantı girin, örneğin .md", tw: "請輸入有效的副檔名，例如 .md", uk: "Введіть правильне розширення, наприклад .md", it: "Inserisci un'estensione valida, per esempio .md").into(); });
        InvalidateRect(win, ptr::null(), 0);
        return;
    };
    let name = dlg_text(name_h);
    let ok = add_type(&ext, &name);
    DLG.with_borrow_mut(|d| if let Some(d) = d {
        if ok { d.done = true; } else { d.error = t!("Не удалось записать в реестр", "Could not write to the registry", ar: "تعذرت الكتابة في السجل", ja: "レジストリに書き込めませんでした", pt: "Não foi possível gravar no registro", zh: "无法写入注册表", es: "No se pudo escribir en el registro", de: "Konnte nicht in die Registrierung schreiben", fr: "Impossible d’écrire dans le registre", tr: "Kayıt defterine yazılamadı", tw: "無法寫入登錄檔", uk: "Не вдалося записати в реєстр", it: "Impossibile scrivere nel registro").into(); }
    });
    if !ok { InvalidateRect(win, ptr::null(), 0); }
}

pub(super) unsafe extern "system" fn dlg_edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, id: usize, _data: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if matches!(wp as u16, VK_RETURN | VK_ESCAPE | VK_TAB) => {
            SendMessageW(GetParent(h), WM_DLG_KEY, wp, id as isize);
            return 0;
        }
        WM_CHAR if wp == 9 || wp == 13 || wp == 27 => return 0, // no beep; the parent handles the key
        WM_CHAR if wp == winrust_common::edits::CTRL_BACKSPACE => { winrust_common::edits::delete_word(h); return 0; }
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

unsafe extern "system" fn dlg_proc(hw: HWND, msg: u32, wp: usize, lp: isize) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    match msg {
        WM_PAINT => { dlg_paint(hw); 0 },
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, ui::pal().text);
            SetBkColor(wp as HDC, ui::pill());
            DLG.with_borrow(|d| d.as_ref().map_or(0, |d| d.brush as LRESULT))
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE => {
            let had = DLG.with_borrow_mut(|d| d.as_mut().is_some_and(|d| !std::mem::take(&mut d.error).is_empty()));
            if had { InvalidateRect(hw, ptr::null(), 0); }
            0
        }
        WM_DLG_KEY => {
            match wp as u16 {
                VK_RETURN => dlg_submit(),
                VK_ESCAPE => DLG.with_borrow_mut(|d| if let Some(d) = d { d.done = true; }),
                VK_TAB => {
                    let next = DLG.with_borrow(|d| d.as_ref().map(|d| if lp as usize == ID_EXT { d.name } else { d.ext }));
                    if let Some(n) = next { SetFocus(n); }
                }
                _ => {}
            }
            0
        }
        WM_MOUSEMOVE => {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hw, &mut rc);
            let l = dlg_lay(rc.right, rc.bottom);
            let hit = if inside(&l.cancel) { 1 } else if inside(&l.add) { 2 } else { 0 };
            let (changed, track) = DLG.with_borrow_mut(|d| d.as_mut().map_or((false, false), |d| {
                let changed = d.hot != hit;
                d.hot = hit;
                let track = !d.tracking;
                d.tracking = true;
                (changed, track)
            }));
            if track {
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 });
            }
            if changed { InvalidateRect(hw, ptr::null(), 0); }
            0
        }
        WM_DLG_LEAVE => {
            let changed = DLG.with_borrow_mut(|d| d.as_mut().is_some_and(|d| { d.tracking = false; std::mem::replace(&mut d.hot, 0) != 0 }));
            if changed { InvalidateRect(hw, ptr::null(), 0); }
            0
        }
        WM_LBUTTONUP => {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hw, &mut rc);
            let l = dlg_lay(rc.right, rc.bottom);
            if inside(&l.add) {
                dlg_submit();
            } else if inside(&l.cancel) {
                DLG.with_borrow_mut(|d| if let Some(d) = d { d.done = true; });
            }
            0
        }
        WM_CLOSE => {
            DLG.with_borrow_mut(|d| if let Some(d) = d { d.done = true; });
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}

/// The "New file type…" dialog: asks for an extension and an optional type name, registers it per user.
pub(crate) unsafe fn add_type_dialog(h: HWND) {
    if let Some(open) = DLG.with_borrow(|d| d.as_ref().map(|d| d.win)) { SetForegroundWindow(open); return; } // the desktop stays usable behind it
    let inst = GetModuleHandleW(ptr::null());
    let cls = w("RxNewFileType");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(dlg_proc), hInstance: inst, lpszClassName: cls.as_ptr(),
        hCursor: LoadCursorW(0 as _, IDC_ARROW), hbrBackground: GetSysColorBrush(1) as _, ..std::mem::zeroed()
    });
    let title = t!("Новый тип файла", "New file type", ar: "نوع ملف جديد", ja: "新しいファイルの種類", pt: "Novo tipo de arquivo", zh: "新建文件类型", es: "Nuevo tipo de archivo", de: "Neuer Dateityp", fr: "Nouveau type de fichier", tr: "Yeni dosya türü", tw: "新增檔案類型", uk: "Новий тип файлу", it: "Nuovo tipo di file");
    let owner = if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) };
    let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let mut r = RECT { left: 0, top: 0, right: ui::sc(420), bottom: ui::sc(228) };
    AdjustWindowRectEx(&mut r, style, 0, ex);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = if owner.is_null() {
        let mut wrc: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wrc as *mut _ as _, 0);
        ((wrc.left + wrc.right - ww) / 2, (wrc.top + wrc.bottom - wh) / 2)
    } else {
        let mut orc: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut orc);
        ((orc.left + orc.right - ww) / 2, (orc.top + orc.bottom - wh) / 2)
    };
    let brush = CreateSolidBrush(ui::pill());
    let font = ui::font(14, 400, ui::ui_face());
    let win = CreateWindowExW(ex, cls.as_ptr(), w(title).as_ptr(), style, x, y, ww, wh, owner, ptr::null_mut(), inst, ptr::null());
    if win.is_null() { DeleteObject(brush as _); DeleteObject(font as _); return; }
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(win, &mut cr);
    let l = dlg_lay(cr.right, cr.bottom);
    DLG.replace(Some(Dlg { win, ext: ptr::null_mut(), name: ptr::null_mut(), error: String::new(), done: false, hot: 0, tracking: false, brush, font }));
    let mk = |rect: &RECT, id: usize, cue: &str| -> HWND {
        let e = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32, rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, win, id as _, inst, ptr::null());
        SendMessageW(e, WM_SETFONT, font as usize, 1);
        SendMessageW(e, 0x1501, 1, w(cue).as_ptr() as isize); // EM_SETCUEBANNER
        SetWindowSubclass(e, Some(dlg_edit_proc), id, 0);
        e
    };
    let ext = mk(&l.ext_edit, ID_EXT, ".md");
    let name_cue = t!("Например, Документ Markdown", "For example, Markdown document", ar: "على سبيل المثال، مستند Markdown", ja: "例: Markdown ドキュメント", pt: "Por exemplo, documento Markdown", zh: "例如 Markdown 文档", es: "Por ejemplo, documento Markdown", de: "Zum Beispiel Markdown-Dokument", fr: "Par exemple, document Markdown", tr: "Örneğin Markdown belgesi", tw: "例如 Markdown 文件", uk: "Наприклад, Документ Markdown", it: "Per esempio, documento Markdown");
    let name = mk(&l.name_edit, ID_NAME, name_cue);
    DLG.with_borrow_mut(|d| if let Some(d) = d { d.ext = ext; d.name = name; });
    ui::dark_title(win);
    if !owner.is_null() { EnableWindow(owner, 0); }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(ext);
    let mut msg: MSG = std::mem::zeroed();
    while !DLG.with_borrow(|d| d.as_ref().is_none_or(|d| d.done)) {
        let got = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
        if got <= 0 {
            if got == 0 { PostQuitMessage(msg.wParam as i32); }
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if !owner.is_null() { EnableWindow(owner, 1); }
    DestroyWindow(win);
    if !owner.is_null() { SetForegroundWindow(owner); }
    if let Some(d) = DLG.take() { DeleteObject(d.brush as _); DeleteObject(d.font as _); }
}

