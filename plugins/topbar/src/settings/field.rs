//! Bar settings: inline text field editing and saved-look rename/import helpers.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum FieldMode {
    Import,
    Rename(usize),
    ShotPrefix,
}

/// The one text box open in the settings window, drawn in its row (no pop-up window).
pub(super) struct Field {
    pub(super) mode: FieldMode,
    pub(super) line: Line,
    pub(super) error: String,
}

thread_local! {
    pub(super) static FIELD: RefCell<Option<Field>> = const { RefCell::new(None) };
    pub(super) static COPIED: Cell<Option<usize>> = const { Cell::new(None) }; // the look whose code was just copied
    pub(super) static ACTIVE_LOOK: RefCell<Option<String>> = const { RefCell::new(None) }; // the saved look clicked last
}

pub(super) fn clean_name(s: &str) -> String {
    let one: String = s.chars().map(|c| if matches!(c, '\t' | '\r' | '\n') { ' ' } else { c }).collect();
    one.trim().chars().take(60).collect::<String>().trim_end().to_string()
}

/// True when saved look `th` is on screen: its colors and opacity match now. The base theme may differ
/// (a look sits on top of any theme); a look that only changes the theme needs that theme.
pub(super) fn look_is_on(th: &i18n::style::Theme, now: &i18n::style::Theme) -> bool {
    let overlay = th.colors.iter().any(|&c| c != u32::MAX) || th.opacity != 100;
    th.colors == now.colors && th.opacity == now.opacity && (th.style == now.style || overlay)
}

/// The saved look that is lit in the list: the one clicked last while its colors are on, else one whose colors
/// match and whose base theme is current, else the first one whose colors match.
pub(super) fn active_look(list: &[i18n::style::Theme], now: &i18n::style::Theme) -> Option<usize> {
    let clicked = ACTIVE_LOOK.with(|a| a.borrow().clone());
    list.iter()
        .position(|t| clicked.as_deref() == Some(t.name.as_str()) && look_is_on(t, now))
        .or_else(|| list.iter().position(|t| look_is_on(t, now) && t.style == now.style))
        .or_else(|| list.iter().position(|t| look_is_on(t, now)))
}

pub(super) fn unique_look_name(list: &[i18n::style::Theme], base: &str) -> String {
    let taken = |n: &str| list.iter().any(|t| t.name.to_lowercase() == n.to_lowercase());
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base} ({i})")).find(|n| !taken(n)).unwrap_or_else(|| base.to_string())
}

pub(super) fn open_field(mode: FieldMode, text: String) {
    FIELD.set(Some(Field { mode, line: Line::selected(text), error: String::new() }));
    COPIED.set(None);
}

fn rename_look(k: usize, s: &str) -> Result<(), String> {
    let name = clean_name(s);
    if name.is_empty() {
        return Err(t!("Имя не может быть пустым", "The name cannot be empty", ar: "لا يمكن أن يكون الاسم فارغًا", ja: "名前は空にできません", pt: "O nome não pode ficar vazio", zh: "名称不能为空", es: "El nombre no puede estar vacío", tw: "名稱不可為空白", uk: "Ім'я не може бути порожнім", fr: "Le nom ne peut pas être vide", de: "Der Name darf nicht leer sein", tr: "Ad boş olamaz", it: "Il nome non può essere vuoto").to_string());
    }
    let mut list = i18n::style::themes();
    let Some(old) = list.get(k).map(|t| t.name.clone()) else {
        return Err(t!("Этот вид больше не существует", "This look no longer exists", ar: "لم يعد هذا المظهر موجودًا", ja: "この外観はもうありません", pt: "Esta aparência não existe mais", zh: "此外观已不存在", es: "Este aspecto ya no existe", tw: "此外觀已不存在", uk: "Цього вигляду більше не існує", fr: "Cette apparence n’existe plus", de: "Dieses Design gibt es nicht mehr", tr: "Bu görünüm artık yok", it: "Questo aspetto non esiste più").to_string());
    };
    if list.iter().enumerate().any(|(i, t)| i != k && t.name.to_lowercase() == name.to_lowercase()) {
        return Err(t!("Такое имя уже есть", "That name is already used", ar: "هذا الاسم مستخدم بالفعل", ja: "その名前はすでに使われています", pt: "Esse nome já está em uso", zh: "该名称已被使用", es: "Ese nombre ya está en uso", tw: "此名稱已被使用", uk: "Таке ім'я вже існує", fr: "Ce nom est déjà utilisé", de: "Dieser Name wird schon verwendet", tr: "Bu ad zaten kullanılıyor", it: "Questo nome è già in uso").to_string());
    }
    if name == old {
        return Ok(());
    }
    list[k].name = name.clone();
    i18n::style::save_themes(&list);
    let mut wn = i18n::style::windows_looks();
    let mut changed = false;
    if wn.light == old {
        wn.light = name.clone();
        changed = true;
    }
    if wn.dark == old {
        wn.dark = name;
        changed = true;
    }
    if changed {
        let _ = i18n::style::set_windows_looks(&wn);
    }
    Ok(())
}

fn import_code(s: &str) -> Result<(), String> {
    let Some(mut th) = i18n::style::Theme::from_share_code(s) else {
        return Err(t!("Это не код вида WinRust", "This is not a WinRust look code", ar: "هذا ليس رمز مظهر WinRust", ja: "WinRust の外観コードではありません", pt: "Este não é um código de aparência do WinRust", zh: "这不是 WinRust 外观代码", es: "Este no es un código de aspecto de WinRust", tw: "這不是 WinRust 外觀代碼", uk: "Це не код вигляду WinRust", fr: "Ce n’est pas un code d’apparence WinRust", de: "Das ist kein WinRust-Designcode", tr: "Bu bir WinRust görünüm kodu değil", it: "Questo non è un codice di aspetto WinRust").to_string());
    };
    let mut list = i18n::style::themes();
    let name = clean_name(&th.name);
    let base = if name.is_empty() { t!("Импортированный вид", "Imported look", ar: "المظهر المستورد", ja: "インポートした外観", pt: "Aparência importada", zh: "导入的外观", es: "Aspecto importado", tw: "匯入的外觀", uk: "Імпортований вигляд", fr: "Apparence importée", de: "Importiertes Design", tr: "İçe aktarılan görünüm", it: "Aspetto importato").to_string() } else { name };
    th.name = unique_look_name(&list, &base);
    list.push(th);
    i18n::style::save_themes(&list);
    Ok(())
}

unsafe fn field_commit(h: HWND) {
    let Some((mode, text)) = FIELD.with_borrow(|f| f.as_ref().map(|f| (f.mode, f.line.text.clone()))) else { return };
    let res = match mode {
        FieldMode::Import => import_code(&text),
        FieldMode::ShotPrefix => screenshots::save_prefix(&text),
        FieldMode::Rename(k) => rename_look(k, &text),
    };
    match res {
        Ok(()) => FIELD.with(|f| *f.borrow_mut() = None),
        Err(e) => FIELD.with(|f| {
            if let Some(fl) = f.borrow_mut().as_mut() {
                fl.error = e;
                fl.line.collapse();
            }
        }),
    }
    InvalidateRect(h, null(), 0);
}

/// None denotes the search box. Inline fields keep their own paste rules and limits.
fn with_line<R>(op: impl FnOnce(&mut Line, Option<FieldMode>, usize) -> R) -> R {
    FIELD.with_borrow_mut(|field| match field {
        Some(f) => op(&mut f.line, Some(f.mode), if f.mode == FieldMode::Import { 1024 } else { 60 }),
        None => Q.with_borrow_mut(|q| op(q, None, 64)),
    })
}

fn changed() {
    FIELD.with_borrow_mut(|field| match field {
        Some(f) => f.error.clear(),
        None => {
            RESET_ARMED.set(false);
            SEARCH_F.set(true);
            IN_SIDE.set(false);
            FOCUS.set(None);
            SCROLL.set(0);
        }
    });
}

pub(super) unsafe fn edit_key(h: HWND, vk: u16) -> bool {
    let field = FIELD.with_borrow(Option::is_some);
    if field && vk == VK_RETURN {
        field_commit(h);
        return true;
    }
    if field && vk == VK_ESCAPE {
        FIELD.take();
        InvalidateRect(h, null(), 0);
        return true;
    }
    if !field && !SEARCH_F.get() && vk != VK_BACK {
        return false;
    }
    let (handled, modified) = with_line(|line, mode, limit| {
        let before = line.text.clone();
        (line.key(h, vk, mode, limit), line.text != before)
    });
    if modified {
        changed();
        super::invalidate(); // Delete can change search results without a WM_CHAR
    } else if handled {
        InvalidateRect(h, null(), 0);
    }
    handled || field
}

pub(super) unsafe fn edit_char(h: HWND, unit: u16) {
    with_line(|line, _, limit| line.character(unit, limit));
    changed();
    InvalidateRect(h, null(), 0);
}

thread_local! {
    pub(super) static SELECTING: Cell<bool> = const { Cell::new(false) };
}

pub(super) unsafe fn point(h: HWND, x: i32, press: bool) {
    let extend = !press || GetKeyState(VK_SHIFT as i32) < 0;
    with_line(|line, _, _| line.point(x, extend));
    if press {
        SELECTING.set(true);
        SetCapture(h);
    }
    InvalidateRect(h, null(), 0);
}
