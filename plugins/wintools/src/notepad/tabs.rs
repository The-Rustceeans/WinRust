use super::codec::{Enc, MAX, bad_bytes_preview, decode, encode, mostly_lf, nul_preview, read_before_save, write_atomic};
use super::conflict::{Choice, compare_view, external_choice, read_only_view, reload};
use super::session::{clear_session, enabled as session_enabled, persist_session, schedule_save};
use super::state::*;
#[cfg(test)]
use super::close_tests::{info, msg_box, save_file};
use crate::{gui::*, richedit::*};
use std::path::{Path, PathBuf};
use windows_sys::Win32::{Graphics::Gdi::InvalidateRect, UI::Shell::SetWindowSubclass};
use winrust_common::{t, tf};

pub(super) fn switch(i: usize) {
    CUR.set(i);
    for (k, d) in DOCS.with_borrow(Clone::clone).iter().enumerate() {
        unsafe {
            ShowWindow(d.edit as HWND, if k == i { SW_SHOW } else { SW_HIDE });
            SetPropW(d.tab as HWND, w("wr-active").as_ptr(), (k == i) as usize as HANDLE);
            InvalidateRect(d.tab as HWND, std::ptr::null(), 0);
        }
    }
    titles();
    unsafe { SetFocus(edit()) };
    schedule_save();
}

pub(super) fn new_tab() {
    let h = main_h();
    let e = ctl(h, "RICHEDIT50W", "", WS_VSCROLL | WS_HSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL | ES_WANTRETURN) as u32, 0, 1);
    send(e, EM_SETTEXTMODE, TM_PLAINTEXT as usize, 0);
    send(e, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
    send(e, EM_SETUNDOLIMIT, 1000, 0);
    send(e, EM_SETEVENTMASK, 0, (ENM_CHANGE | ENM_SELCHANGE) as isize);
    send(e, 0xD3 /* EM_SETMARGINS */, 3, (px(14) | px(14) << 16) as isize);
    super::wrap::apply(e);
    apply_font(e); // sets the colour too, after the font
    unsafe { SetWindowSubclass(e, Some(super::actions::wheel_proc), 1, 0) };
    pub(super) static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(200);
    let tab = ctl(h, "BUTTON", "", BS_PUSHBUTTON as u32, 0, NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    set_kind(tab, KIND_TAB);
    DOCS.with_borrow_mut(|d| d.push(Doc { edit: e as isize, tab: tab as isize, path: None, enc: Enc::Utf8, lf: false, disk: None, text_id: 0, base_id: 0 }));
    layout();
    switch(DOCS.with_borrow(Vec::len) - 1);
}

/// true = the current text may be thrown away (saved, or the user said so).
pub(super) fn may_discard() -> bool {
    if !modified(edit()) {
        return true;
    }
    let ask = tf!("Сохранить изменения в «{}»?", "Save changes to '{}'?", ar: "حفظ التغييرات في '{}'؟", ja: "「{}」への変更を保存しますか?", pt: "Salvar alterações em '{}'?", zh: "是否保存对「{}」的更改？", cs: "Uložit změny v „{}“?", ko: "'{}'의 변경 내용을 저장할까요?", tw: "要儲存對「{}」所做的變更嗎？", uk: "Зберегти зміни в «{}»?", es: "¿Guardar los cambios en «{}»?", fr: "Enregistrer les modifications de « {} » ?", de: "Änderungen an „{}“ speichern?", tr: "\"{}\" değişiklikleri kaydedilsin mi?", it: "Salvare le modifiche a '{}'?", name(&doc()));
    match msg_box(main_h(), &ask, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(false),
        IDNO => true,
        _ => false,
    }
}

pub(super) fn close_tab(i: usize) {
    let before = CUR.get();
    if i != before {
        switch(i); // a cancelled close leaves the document we asked about visible
    }
    if !may_discard() {
        return;
    }
    if DOCS.with_borrow(Vec::len) == 1 {
        if OWNS_SESSION.get() {
            unsafe { KillTimer(main_h(), SAVE_TIMER) };
            clear_session();
        }
        unsafe { DestroyWindow(main_h()) };
        return;
    }
    let d = DOCS.with_borrow_mut(|d| d.remove(i));
    // before the windows go: destroying the focused one sends messages that look the current tab up
    let cur = if i < before { before - 1 } else { before.min(DOCS.with_borrow(Vec::len) - 1) };
    CUR.set(cur);
    unsafe {
        DestroyWindow(d.edit as HWND);
        DestroyWindow(d.tab as HWND);
    }
    invalidate_place();
    layout();
    switch(cur);
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    persist_session();
}

pub(super) fn close_all() {
    if OWNS_SESSION.get() && session_enabled() {
        unsafe { KillTimer(main_h(), SAVE_TIMER) };
        if persist_session() {
            unsafe { DestroyWindow(main_h()) };
            return;
        }
    }
    for i in 0..DOCS.with_borrow(Vec::len) {
        if modified(DOCS.with_borrow(|d| d[i].edit) as HWND) {
            switch(i);
            if !may_discard() {
                return;
            }
        }
    }
    unsafe { DestroyWindow(main_h()) };
}

pub(super) fn save(ask: bool) -> bool {
    let main = main_h();
    let mut d = doc();
    let picked = ask || d.path.is_none();
    if picked {
        let initial = d.path.as_ref().map_or(String::new(), |p| p.display().to_string());
        let Some(p) = save_file(main, &initial, "*.txt|*.txt|*.*|*.*|") else { return false };
        d.path = Some(p);
        d.disk = None;
    } else if let Some(p) = d.path.clone() {
        // the file may have changed on disk since it was opened or saved here
        let on_disk = match read_before_save(&p) {
            Ok(bytes) => bytes,
            Err(e) => {
                info(main, &tf!("Не удалось проверить файл {}: {}. Повторите сохранение или выберите «Сохранить как».", "Could not check the disk version of {}: {}. Retry saving or use Save As.", ar: "تعذّر التحقق من نسخة {} على القرص: {}. أعد محاولة الحفظ أو استخدم حفظ باسم.", ja: "{} のディスク版を確認できませんでした: {}。もう一度保存するか「名前を付けて保存」を使ってください。", pt: "Não foi possível verificar a versão em disco de {}: {}. Tente salvar novamente ou use Salvar como.", zh: "无法检查磁盘上的文件 {}：{}。请重试保存或使用另存为。", cs: "Nelze ověřit verzi souboru {} na disku: {}. Zkuste uložit znovu nebo použijte Uložit jako.", ko: "{}의 디스크 버전을 확인할 수 없습니다: {}. 다시 저장하거나 다른 이름으로 저장을 사용하세요.", tw: "無法檢查磁碟上的檔案 {}：{}。請重試儲存或使用另存新檔。", uk: "Не вдалося перевірити файл {}: {}. Повторіть збереження або виберіть «Зберегти як».", es: "No se pudo comprobar la versión en disco de {}: {}. Vuelve a guardar o usa Guardar como.", it: "Impossibile controllare la versione su disco di {}: {}. Riprova a salvare o usa Salva con nome.", p.display(), e));
                return false;
            }
        };
        if let Some(on_disk) = on_disk {
            if d.disk.as_deref() != Some(on_disk.as_slice()) {
                match external_choice(main, &name(&d)) {
                    Choice::Cancel => return false,
                    Choice::Reload => {
                        if reload(&mut d, on_disk) {
                            unsafe { KillTimer(main_h(), SAVE_TIMER) };
                            persist_session();
                        }
                        return false; // nothing was saved: a tab that was closing stays, with the text it asked to see
                    }
                    Choice::Compare => {
                        if let Some((old, _)) = decode(&on_disk) {
                            let norm = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
                            compare_view(main, &name(&d), &norm(&old), &norm(&text(d.edit as HWND)));
                        } else {
                            info(main, &tf!("{}: это не текстовый файл", "{}: not a text file", ar: "{}: ليس ملفًا نصيًا", ja: "{}: テキスト ファイルではありません", pt: "{}: não é um arquivo de texto", zh: "{}：不是文本文件", cs: "{}: není textový soubor", ko: "{}: 텍스트 파일이 아닙니다", tw: "{}: 這不是文字檔案", uk: "{}: це не текстовий файл", es: "{}: no es un archivo de texto", fr: "{} : n’est pas un fichier texte", de: "{}: keine Textdatei", tr: "{}: metin dosyası değil", it: "{}: non è un file di testo", name(&d)));
                        }
                        return false;
                    }
                    Choice::SaveAs => {
                        let initial = p.display().to_string();
                        let Some(np) = save_file(main, &initial, "*.txt|*.txt|*.*|*.*|") else { return false };
                        d.path = Some(np);
                        d.disk = None;
                    }
                }
            }
        }
    }
    let mut s = text(d.edit as HWND).replace("\r\n", "\n").replace('\r', "\n");
    if !d.lf {
        s = s.replace('\n', "\r\n");
    }
    let bytes = match encode(&s, d.enc) {
        Some(b) => b,
        None => {
            if !confirm(main, t!("Часть символов не помещается в кодировку ANSI. Сохранить в UTF-8?", "Some characters do not fit the ANSI code page. Save as UTF-8?", ar: "بعض الأحرف لا تناسب صفحة رموز ANSI. الحفظ بصيغة UTF-8؟", ja: "一部の文字は ANSI コード ページに収まりません。UTF-8 で保存しますか?", pt: "Alguns caracteres não cabem na página de código ANSI. Salvar como UTF-8?", zh: "部分字符无法保存到 ANSI 代码页。改为 UTF-8 保存？", cs: "Některé znaky se nevejdou do kódové stránky ANSI. Uložit jako UTF-8?", ko: "일부 문자가 ANSI 코드 페이지에 맞지 않습니다. UTF-8로 저장할까요?", tw: "部分字元無法以 ANSI 編碼儲存。要改存為 UTF-8 嗎？", uk: "Частина символів не вміщується в кодування ANSI. Зберегти в UTF-8?", es: "Algunos caracteres no caben en la página de códigos ANSI. ¿Guardar como UTF-8?", fr: "Certains caractères n’existent pas dans la page de codes ANSI. Enregistrer en UTF-8 ?", de: "Einige Zeichen gibt es in der ANSI-Codepage nicht. Als UTF-8 speichern?", tr: "Bazı karakterler ANSI kod sayfasında yok. UTF-8 olarak kaydedilsin mi?", it: "Alcuni caratteri non rientrano nella tabella codici ANSI. Salvare come UTF-8?")) {
                return false;
            }
            d.enc = Enc::Utf8;
            s.into_bytes()
        }
    };
    let p = d.path.clone().unwrap();
    if let Err(e) = write_atomic(&p, &bytes) {
        info(main, &format!("{}: {e}", p.display()));
        return false;
    }
    d.disk = Some(bytes.into());
    (d.text_id, d.base_id) = (0, 0);
    let e = d.edit as HWND;
    DOCS.with_borrow_mut(|all| all[CUR.get()] = d);
    send(e, EM_SETMODIFY, 0, 0);
    titles();
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    persist_session();
    true
}

/// A path as it is compared: Windows file names ignore case, and `/`, `\\?\` and a trailing slash change nothing.
pub(super) fn norm_key(s: &str) -> String {
    let s = s.replace('/', "\\");
    let s = match s.strip_prefix("\\\\?\\UNC\\") {
        Some(rest) => format!("\\\\{rest}"),
        None => s.strip_prefix("\\\\?\\").unwrap_or(&s).to_string(),
    };
    s.trim_end_matches('\\').to_lowercase()
}

/// Made absolute (and spelled as the disk spells it, when the file exists) before it is compared.
pub(super) fn same_key(p: &Path) -> String {
    norm_key(&std::fs::canonicalize(p).or_else(|_| std::path::absolute(p)).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy())
}

/// The tab of this window that has `p` open.
pub(super) fn tab_of(p: &Path) -> Option<usize> {
    let key = same_key(p);
    DOCS.with_borrow(|d| d.iter().position(|d| d.path.as_deref().is_some_and(|q| same_key(q) == key)))
}

/// WM_COPYDATA's dwData: "open this file" from a notepad that was just started (#685).
pub(super) const OPEN_MAGIC: usize = 0x5752_4E50;
pub(super) const WM_SHOW_ME: u32 = WM_APP + 21; // posted to ourselves: come to the front after the sender got its answer

/// Another notepad window asks whether `p` is open here: switch to its tab and come forward (1), or say no (0).
pub(super) fn open_request(h: HWND, lp: LPARAM) -> LRESULT {
    let c = unsafe { &*(lp as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT) };
    if c.dwData != OPEN_MAGIC || c.lpData.is_null() {
        return 0;
    }
    // a modal box ("Save changes?") is up: switching tabs under it would make its answer act on another tab
    if unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h) } == 0 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
    let u: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let Some(i) = tab_of(Path::new(&from_w(&u))) else { return 0 };
    switch(i);
    unsafe { PostMessageW(h, WM_SHOW_ME, 0, 0) };
    1
}

/// Asks the running notepad windows whether one has `p` open (in any tab). true = it does and has come forward.
pub(super) fn hand_over(p: &Path) -> bool {
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    let text = w(&std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy());
    let class = w("wintools-notepad");
    let mut prev: HWND = std::ptr::null_mut();
    loop {
        unsafe {
            prev = FindWindowExW(std::ptr::null_mut(), prev, class.as_ptr(), std::ptr::null());
            if prev.is_null() {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(prev, &mut pid);
            AllowSetForegroundWindow(pid);
            let c = COPYDATASTRUCT { dwData: OPEN_MAGIC, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
            let mut r = 0usize;
            if SendMessageTimeoutW(prev, WM_COPYDATA, 0, &c as *const _ as isize, SMTO_ABORTIFHUNG, 2000, &mut r) != 0 && r == 1 {
                return true;
            }
        }
    }
}

/// Into the current tab when it is new and untouched, else into a new one.
pub(super) fn open(p: PathBuf) {
    let main = main_h();
    if let Some(i) = tab_of(&p) {
        return switch(i);
    }
    let read = std::fs::metadata(&p).and_then(|m| if m.len() > MAX { Err(std::io::Error::other("> 50 MB")) } else { std::fs::read(&p) });
    let bytes = match read {
        Ok(b) => b,
        Err(e) => return info(main, &format!("{}: {e}", p.display())),
    };
    let Some((s, enc)) = decode(&bytes) else {
        if let Some(preview) = nul_preview(&bytes) {
            let file = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
            let title = tf!("Только чтение (␀ = NUL) - {file}", "Read-only preview (␀ = NUL) - {file}", ar: "معاينة للقراءة فقط (␀ = NUL) - {file}", ja: "読み取り専用プレビュー (␀ = NUL) - {file}", pt: "Pré-visualização somente leitura (␀ = NUL) - {file}", zh: "只读预览（␀ = NUL） - {file}", cs: "Náhled jen pro čtení (␀ = NUL) - {file}", ko: "읽기 전용 미리 보기 (␀ = NUL) - {file}", tw: "唯讀預覽（␀ = NUL） - {file}", uk: "Лише читання (␀ = NUL) - {file}", es: "Vista previa de solo lectura (␀ = NUL) - {file}", fr: "Aperçu en lecture seule (␀ = NUL) - {file}", de: "Schreibgeschützte Vorschau (␀ = NUL) - {file}", tr: "Salt okunur önizleme (␀ = NUL) - {file}", it: "Anteprima di sola lettura (\0 = NUL) - {file}");
            return read_only_view(main, &title, &preview);
        }
        if let Some(preview) = bad_bytes_preview(&bytes) {
            let file = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
            let title = tf!("Только чтение (\u{FFFD} = неизвестный символ) - {file}", "Read-only preview (\u{FFFD} = unknown character) - {file}", ar: "معاينة للقراءة فقط (� = حرف غير معروف) - {file}", ja: "読み取り専用プレビュー (\u{FFFD} = 不明な文字) - {file}", pt: "Pré-visualização somente leitura (\u{FFFD} = caractere desconhecido) - {file}", zh: "只读预览（\u{FFFD} = 未知字符） - {file}", cs: "Náhled jen pro čtení (\u{FFFD} = neznámý znak) - {file}", ko: "읽기 전용 미리 보기 (\u{FFFD} = 알 수 없는 문자) - {file}", tw: "唯讀預覽（\u{FFFD} = 未知字元） - {file}", uk: "Лише читання (\u{FFFD} = невідомий символ) - {file}", es: "Vista previa de solo lectura (\u{FFFD} = carácter desconocido) - {file}", fr: "Aperçu en lecture seule (\u{FFFD} = caractère inconnu) - {file}", de: "Schreibgeschützte Vorschau (\u{FFFD} = unbekanntes Zeichen) - {file}", tr: "Salt okunur önizleme (\u{FFFD} = bilinmeyen karakter) - {file}", it: "Anteprima di sola lettura (� = carattere sconosciuto) - {file}");
            return read_only_view(main, &title, &preview);
        }
        return info(main, &tf!("{}: это не текстовый файл", "{}: not a text file", ar: "{}: ليس ملفًا نصيًا", ja: "{}: テキスト ファイルではありません", pt: "{}: não é um arquivo de texto", zh: "{}：不是文本文件", cs: "{}: není textový soubor", ko: "{}: 텍스트 파일이 아닙니다", tw: "{}: 這不是文字檔案", uk: "{}: це не текстовий файл", es: "{}: no es un archivo de texto", fr: "{} : n’est pas un fichier texte", de: "{}: keine Textdatei", tr: "{}: metin dosyası değil", it: "{}: non è un file di testo", p.display()));
    };
    let d = doc();
    if d.path.is_some() || modified(d.edit as HWND) || !text(d.edit as HWND).is_empty() {
        new_tab();
    }
    let e = edit();
    let lf = mostly_lf(&s);
    set_text(e, &s);
    invalidate_place();
    send(e, EM_EMPTYUNDOBUFFER, 0, 0);
    send(e, EM_SETMODIFY, 0, 0);
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    DOCS.with_borrow_mut(|all| {
        let d = &mut all[CUR.get()];
        (d.path, d.enc, d.lf, d.disk, d.text_id, d.base_id) = (Some(p), enc, lf, Some(bytes.into()), 0, 0);
    });
    titles();
    persist_session();
}

