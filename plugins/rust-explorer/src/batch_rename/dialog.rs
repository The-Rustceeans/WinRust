//! The window of a batch rename, made like "New file type…": two ways to name, a preview, Rename and Cancel.
use super::layout::{Lay, ROW, in_view, lay};
use super::plan::{Item, Plan, Problem, Rule, name_of, plan, split};
use crate::*;
use crate::wm::WM_KEYSTEP;
use std::{cell::Cell, collections::HashSet};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{EnableWindow, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB}};

const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features
const EN_CHANGE: usize = 0x0300;
const EM_LIMITTEXT: u32 = 0x00C5;

#[derive(Clone, Copy, PartialEq)]
enum Hot { None, Number, Replace, Cancel, Rename }

struct Dlg {
    win: HWND,
    edits: [HWND; 2], // the name or what to find, what to put there
    replace: bool, // "Find and replace", else "Name and number"
    items: Vec<Item>,
    taken: HashSet<String>,
    plan: Plan,
    first: usize, // the topmost line of the preview
    ok: bool, // closed with Rename
    done: bool,
    hot: Hot,
    tracking: bool,
    brush: HBRUSH,
    fonts: [isize; 2], // labels, the rest
}

impl Dlg {
    fn ready(&self) -> bool { !self.plan.pairs.is_empty() && self.plan.problem.is_none() }
}

thread_local! {
    static DLG: RefCell<Option<Dlg>> = const { RefCell::new(None) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

fn with<T>(f: impl FnOnce(&mut Dlg) -> T) -> Option<T> { DLG.with_borrow_mut(|d| d.as_mut().map(f)) }

unsafe fn lay_of(hw: HWND) -> Lay {
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hw, &mut rc);
    lay(rc.right, rc.bottom, with(|d| d.replace).unwrap_or(false))
}

fn problem_text(p: &Problem) -> String {
    match p {
        Problem::Bad { old, new } => tf!("«{}» нельзя переименовать в «{}»", "\"{}\" can't be renamed to \"{}\"", ar: "لا يمكن إعادة تسمية \"{}\" إلى \"{}\"", ja: "「{}」を「{}」に変更することはできません", pt: "\"{}\" não pode ser renomeado para \"{}\"", zh: "无法将“{}”重命名为“{}”", es: "No se puede cambiar el nombre de \"{}\" a \"{}\"", de: "\"{}\" kann nicht in \"{}\" umbenannt werden", fr: "Impossible de renommer « {} » en « {} »", tr: "\"{}\" adı \"{}\" olarak değiştirilemez", tw: "無法將「{}」重新命名為「{}」", ko: "\"{}\"의 이름을 \"{}\"(으)로 바꿀 수 없습니다", uk: "«{}» не можна перейменувати на «{}»", it: "Impossibile rinominare \"{}\" in \"{}\"", old, new),
        Problem::Twice(name) => tf!("Одинаковое имя у нескольких объектов: {}", "Several items would get the same name: {}", ar: "ستحصل عدة عناصر على الاسم نفسه: {}", ja: "複数の項目が同じ名前になります: {}", pt: "Vários itens ficariam com o mesmo nome: {}", zh: "多个项目将使用相同的名称：{}", es: "Varios elementos tendrían el mismo nombre: {}", de: "Mehrere Elemente bekämen denselben Namen: {}", fr: "Plusieurs éléments auraient le même nom : {}", tr: "Birden çok öğe aynı adı alırdı: {}", tw: "多個項目會使用相同的名稱：{}", ko: "여러 항목의 이름이 같아집니다: {}", uk: "Кілька елементів матимуть однакове ім'я: {}", it: "Più elementi avrebbero lo stesso nome: {}", name),
        Problem::Taken(name) => already_exists_text(Path::new(name)),
        Problem::Nested(name) => tf!("Папка, в которой лежит этот объект, тоже переименовывается: {}", "The folder of this item is being renamed too: {}", ar: "يُعاد تسمية مجلد هذا العنصر أيضًا: {}", ja: "この項目のフォルダーも名前が変更されます: {}", pt: "A pasta deste item também está sendo renomeada: {}", zh: "此项目所在的文件夹也将被重命名：{}", es: "También se cambia el nombre de la carpeta de este elemento: {}", de: "Der Ordner dieses Elements wird ebenfalls umbenannt: {}", fr: "Le dossier de cet élément est aussi renommé : {}", tr: "Bu öğenin klasörü de yeniden adlandırılıyor: {}", tw: "此項目所在的資料夾也會重新命名：{}", ko: "이 항목이 있는 폴더의 이름도 바뀝니다: {}", uk: "Тека цього елемента теж перейменовується: {}", it: "Anche la cartella di questo elemento viene rinominata: {}", name),
    }
}

/// Painted off screen first: the preview changes with every key.
unsafe fn on_paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hw, &mut rc);
    let dc = CreateCompatibleDC(wdc);
    let bmp = CreateCompatibleBitmap(wdc, rc.right, rc.bottom);
    let old = SelectObject(dc, bmp as _);
    SetBkMode(dc, TRANSPARENT as i32);
    let focus = GetFocus() == hw;
    with(|d| draw(dc, rc, d, focus));
    BitBlt(wdc, 0, 0, rc.right, rc.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp as _);
    DeleteDC(dc);
    EndPaint(hw, &ps);
}

unsafe fn draw(dc: HDC, rc: RECT, d: &Dlg, focus: bool) {
    use winrust_common::style::{mix, on_accent};
    let p = ui::pal();
    ui::fill(dc, rc, p.bg, 0);
    let l = lay(rc.right, rc.bottom, d.replace);
    let old = SelectObject(dc, d.fonts[1] as _);
    let modes = [
        t!("Имя и номер", "Name and number", ar: "الاسم والرقم", ja: "名前と番号", pt: "Nome e número", zh: "名称和编号", es: "Nombre y número", de: "Name und Nummer", fr: "Nom et numéro", tr: "Ad ve numara", tw: "名稱和編號", ko: "이름과 번호", uk: "Ім'я та номер", it: "Nome e numero"),
        t!("Найти и заменить", "Find and replace", ar: "بحث واستبدال", ja: "検索と置換", pt: "Localizar e substituir", zh: "查找和替换", es: "Buscar y reemplazar", de: "Suchen und ersetzen", fr: "Rechercher et remplacer", tr: "Bul ve değiştir", tw: "尋找和取代", ko: "찾기 및 바꾸기", uk: "Знайти й замінити", it: "Trova e sostituisci"),
    ];
    for (i, (r, label)) in l.modes.iter().zip(modes).enumerate() {
        let on = d.replace == (i == 1);
        let hot = d.hot == [Hot::Number, Hot::Replace][i];
        ui::fill(dc, *r, mix(p.bg, p.text, if on { 0.16 } else if hot { 0.10 } else { 0.04 }), ui::sc(8));
        // the keyboard is here: Left / Right pick the other one
        if on && focus { ui::fill(dc, RECT { left: r.left + ui::sc(12), top: r.bottom - ui::sc(3), right: r.right - ui::sc(12), bottom: r.bottom - ui::sc(1) }, p.accent, 0); }
        ui::text(dc, label, *r, if on { p.text } else { p.dim }, DT_CENTER);
    }
    let labels = if d.replace {
        [t!("Найти", "Find", ar: "بحث", ja: "検索する文字列", pt: "Localizar", zh: "查找内容", es: "Buscar", de: "Suchen nach", fr: "Rechercher", tr: "Bul", tw: "尋找", ko: "찾을 내용", uk: "Знайти", it: "Trova"),
            t!("Заменить на", "Replace with", ar: "استبدال بـ", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", es: "Reemplazar por", de: "Ersetzen durch", fr: "Remplacer par", tr: "Şununla değiştir", tw: "取代為", ko: "바꿀 내용", uk: "Замінити на", it: "Sostituisci con")]
    } else {
        [t!("Новое имя", "New name", ar: "الاسم الجديد", ja: "新しい名前", pt: "Novo nome", zh: "新名称", es: "Nuevo nombre", de: "Neuer Name", fr: "Nouveau nom", tr: "Yeni ad", tw: "新名稱", ko: "새 이름", uk: "Нове ім'я", it: "Nuovo nome"), ""]
    };
    SelectObject(dc, d.fonts[0] as _);
    for (r, label) in l.pills.iter().zip(labels).filter(|(_, label)| !label.is_empty()) {
        ui::text(dc, label, RECT { top: r.top - ui::sc(22), bottom: r.top - ui::sc(2), ..*r }, p.dim, DT_LEFT);
        ui::fill(dc, *r, ui::pill(), ui::sc(8));
    }
    // the preview: old name → new name, as many as fit
    let (pairs, row, mid) = (&d.plan.pairs, ui::sc(ROW), rc.right / 2);
    let (first, shown) = in_view(pairs.len(), l.lines(), d.first);
    for (i, (from, to)) in pairs[first..first + shown].iter().enumerate() {
        let top = l.preview.top + i as i32 * row;
        let part = |left, right| RECT { left, top, right, bottom: top + row };
        ui::text(dc, &name_of(from), part(l.preview.left, mid - ui::sc(14)), p.dim, DT_LEFT);
        ui::text(dc, "→", part(mid - ui::sc(14), mid + ui::sc(14)), p.dim, DT_CENTER);
        ui::text(dc, &name_of(to), part(mid + ui::sc(14), l.preview.right), p.text, DT_LEFT);
    }
    let below = pairs.len() - first - shown;
    if below > 0 {
        let top = l.preview.top + shown as i32 * row;
        let more = tf!("…и ещё {}", "…and {} more", ar: "…و{} أخرى", ja: "…他 {} 件", pt: "…e mais {}", zh: "…还有 {} 个", es: "…y {} más", de: "…und {} weitere", fr: "…et {} de plus", tr: "…ve {} tane daha", tw: "…還有 {} 個", ko: "…외 {}개", uk: "…і ще {}", it: "…e altri {}", below);
        ui::text(dc, &more, RECT { top, bottom: top + row, ..l.preview }, p.dim, DT_LEFT);
    }
    if let Some(e) = &d.plan.problem { ui::text(dc, &problem_text(e), l.problem, ui::error_red(), DT_LEFT); }
    SelectObject(dc, d.fonts[1] as _);
    ui::fill(dc, l.cancel, mix(p.bg, p.text, if d.hot == Hot::Cancel { 0.14 } else { 0.08 }), ui::sc(16));
    ui::text(dc, t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати", it: "Annulla"), l.cancel, p.text, DT_CENTER);
    let (bg, fg) = if !d.ready() { (mix(p.bg, p.text, 0.05), p.dim) } else { (mix(p.accent, p.text, if d.hot == Hot::Rename { 0.15 } else { 0.0 }), on_accent()) };
    ui::fill(dc, l.rename, bg, ui::sc(16));
    ui::text(dc, rename_label(), l.rename, fg, DT_CENTER);
    SelectObject(dc, old);
}

unsafe fn typed(edit: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The names again, after every change of the text or of the way to name.
unsafe fn refresh(hw: HWND) {
    let Some([a, b]) = with(|d| d.edits) else { return };
    let (first, second) = (typed(a), typed(b));
    with(|d| d.plan = plan(&d.items, &if d.replace { Rule::Replace(&first, &second) } else { Rule::Number(first.trim()) }, &d.taken));
    InvalidateRect(hw, ptr::null(), 0);
}

/// Moves the preview `by` lines.
unsafe fn scroll(hw: HWND, by: isize) {
    let lines = lay_of(hw).lines();
    with(|d| {
        let at = |first| in_view(d.plan.pairs.len(), lines, first).0; // typing can have made the list shorter
        d.first = at(at(d.first).saturating_add_signed(by));
    });
    InvalidateRect(hw, ptr::null(), 0);
}

unsafe fn set_mode(hw: HWND, replace: bool) {
    let Some((edits, was)) = with(|d| (d.edits, std::mem::replace(&mut d.replace, replace))) else { return };
    if was == replace { return; }
    ShowWindow(edits[1], if replace { SW_SHOW } else { SW_HIDE });
    refresh(hw);
}

/// Enter, Esc, Tab, Page Up and Page Down from a field (`from`), and every key while the window itself has the keyboard: then it picks the way to name.
unsafe fn key(hw: HWND, vk: u16, from: HWND) {
    match vk {
        VK_RETURN => _ = with(|d| if d.ready() { (d.ok, d.done) = (true, true) }),
        VK_ESCAPE => _ = with(|d| d.done = true),
        VK_TAB => {
            let Some((edits, replace)) = with(|d| (d.edits, d.replace)) else { return };
            let stops = if replace { vec![hw, edits[0], edits[1]] } else { vec![hw, edits[0]] };
            let at = stops.iter().position(|&s| s == from).unwrap_or(0);
            let step = if GetKeyState(VK_SHIFT as i32) < 0 { stops.len() - 1 } else { 1 };
            let next = stops[(at + step) % stops.len()];
            SetFocus(next);
            if next != hw { SendMessageW(next, EM_SETSEL, 0, -1); }
        }
        VK_PRIOR | VK_NEXT => {
            let page = lay_of(hw).lines().saturating_sub(1) as isize;
            scroll(hw, if vk == VK_NEXT { page } else { -page });
        }
        VK_LEFT | VK_RIGHT | VK_SPACE if from == hw => if let Some(replace) = with(|d| d.replace) { set_mode(hw, !replace) },
        _ => {}
    }
}

unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if wp as u16 == VK_RETURN && lp & (1 << 30) != 0 => return 0, // still held from the menu that opened this window: not an answer
        WM_KEYDOWN if matches!(wp as u16, VK_RETURN | VK_ESCAPE | VK_TAB | VK_PRIOR | VK_NEXT) => { SendMessageW(GetParent(h), WM_KEYSTEP, wp, h as isize); return 0; }
        WM_CHAR if wp == 9 || wp == 13 || wp == 27 => return 0, // no beep; the parent handles the key
        WM_CHAR if wp == winrust_common::edits::CTRL_BACKSPACE => { winrust_common::edits::delete_word(h); return 0; }
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: usize, lp: isize) -> LRESULT {
    let hit = || {
        let (x, y, l) = (lp as i16 as i32, (lp >> 16) as i16 as i32, lay_of(hw));
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        [(&l.modes[0], Hot::Number), (&l.modes[1], Hot::Replace), (&l.cancel, Hot::Cancel), (&l.rename, Hot::Rename)].into_iter().find(|(r, _)| inside(r)).map_or(Hot::None, |(_, h)| h)
    };
    match msg {
        WM_PAINT => on_paint(hw),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, ui::pal().text);
            SetBkColor(wp as HDC, ui::pill());
            return with(|d| d.brush as LRESULT).unwrap_or(0);
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE => refresh(hw),
        WM_SETFOCUS | WM_KILLFOCUS => _ = InvalidateRect(hw, ptr::null(), 0),
        WM_KEYSTEP => key(hw, wp as u16, lp as HWND),
        WM_KEYDOWN => key(hw, wp as u16, hw),
        WM_MOUSEWHEEL => {
            let turned = WHEEL.get() - i32::from((wp >> 16) as i16); // a touchpad sends many small parts of a notch
            WHEEL.set(turned % 120);
            if turned / 120 != 0 { scroll(hw, (turned / 120 * 3) as isize); }
        }
        WM_MOUSEMOVE => {
            let hot = hit();
            let (changed, track) = with(|d| (std::mem::replace(&mut d.hot, hot) != hot, !std::mem::replace(&mut d.tracking, true))).unwrap_or_default();
            if track { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 }); }
            if changed { InvalidateRect(hw, ptr::null(), 0); }
        }
        WM_MOUSELEAVE => {
            with(|d| (d.hot, d.tracking) = (Hot::None, false));
            InvalidateRect(hw, ptr::null(), 0);
        }
        WM_LBUTTONUP => match hit() {
            Hot::Cancel => key(hw, VK_ESCAPE, hw),
            Hot::Rename => key(hw, VK_RETURN, hw),
            mode @ (Hot::Number | Hot::Replace) => {
                set_mode(hw, mode == Hot::Replace);
                if let Some(e) = with(|d| d.edits[0]) { SetFocus(e); }
            }
            Hot::None => {}
        },
        WM_CLOSE => key(hw, VK_ESCAPE, hw),
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}

/// Asks how to name `items`; the renames to do, None when cancelled. Modal: `h` is disabled meanwhile (the desktop is not).
pub(super) unsafe fn ask(h: HWND, items: Vec<Item>, taken: HashSet<String>) -> Option<Vec<(PathBuf, PathBuf)>> {
    if let Some(open) = with(|d| d.win) { SetForegroundWindow(open); return None; } // from the desktop
    let first = items.first()?;
    let name = name_of(&first.path);
    let stem = split(&name, first.dir).0.to_string();
    let title = tf!("Переименовать: {}", "Rename {} items", ar: "إعادة تسمية {} من العناصر", ja: "{} 個の項目の名前を変更", pt: "Renomear {} itens", zh: "重命名 {} 个项目", es: "Cambiar el nombre de {} elementos", de: "{} Elemente umbenennen", fr: "Renommer {} éléments", tr: "{} öğeyi yeniden adlandır", tw: "重新命名 {} 個項目", ko: "{}개 항목 이름 바꾸기", uk: "Перейменувати: {}", it: "Rinomina {} elementi", items.len());
    let (inst, class) = (GetModuleHandleW(ptr::null()), w("RxBatchRename"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
    let owner = if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) };
    let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME);
    let mut r = RECT { left: 0, top: 0, right: ui::sc(520), bottom: ui::sc(430) };
    AdjustWindowRectEx(&mut r, style, 0, ex);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = appchooser::centred(owner, ww, wh);
    let win = CreateWindowExW(ex, class.as_ptr(), w(&title).as_ptr(), style, x, y, ww, wh, owner, ptr::null_mut(), inst, ptr::null());
    if win.is_null() { return None; }
    let (brush, fonts) = (CreateSolidBrush(ui::pill()), [ui::font(13, 400, ui::ui_face()), ui::font(14, 400, ui::ui_face())]);
    DLG.set(Some(Dlg { win, edits: [ptr::null_mut(); 2], replace: false, items, taken, plan: Plan::default(), first: 0, ok: false, done: false, hot: Hot::None, tracking: false, brush, fonts }));
    let edits = lay_of(win).pills.map(|r| {
        let e = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | ES_AUTOHSCROLL as u32, r.left + ui::sc(10), r.top + ui::sc(5), r.right - r.left - ui::sc(20), r.bottom - r.top - ui::sc(10), win, 0 as _, inst, ptr::null());
        SendMessageW(e, WM_SETFONT, fonts[1] as usize, 1);
        SendMessageW(e, EM_LIMITTEXT, 255, 0);
        SetWindowSubclass(e, Some(edit_proc), 1, 0);
        e
    });
    with(|d| d.edits = edits);
    SetWindowTextW(edits[0], w(&stem).as_ptr()); // EN_CHANGE makes the first preview
    SendMessageW(edits[0], EM_SETSEL, 0, -1);
    ShowWindow(edits[0], SW_SHOW);
    ui::dark_title(win);
    if !owner.is_null() { EnableWindow(owner, 0); }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edits[0]);
    let mut msg: MSG = std::mem::zeroed();
    while with(|d| !d.done).unwrap_or(false) {
        if !winrust_common::msg::next(&mut msg) { PostQuitMessage(msg.wParam as i32); break; } // not ours: the program is quitting
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if !owner.is_null() { EnableWindow(owner, 1); } // before the window goes: or another program's window comes to the front
    DestroyWindow(win);
    if !owner.is_null() { SetForegroundWindow(owner); }
    let d = DLG.take()?;
    DeleteObject(d.brush as _);
    for f in d.fonts { DeleteObject(f as _); }
    d.ok.then_some(d.plan.pairs)
}
