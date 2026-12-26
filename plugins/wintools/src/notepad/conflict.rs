use super::codec::{decode, mostly_lf};
use super::state::{CUR, DOCS, Doc, invalidate_place, main_h, name, titles};
use crate::{draw::{self, Font}, gui::*, richedit::*, theme};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::pal;
use winrust_common::{t, tf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Choice {
    Reload,
    Compare,
    SaveAs,
    Cancel,
}

thread_local! {
    pub(super) static ASK: Cell<i32> = const { Cell::new(0) }; // 0 open, else the picked button id
    pub(super) static ASK_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The file changed outside Notepad: a themed window with the four choices. Esc = cancel, Enter = reload.
pub(super) const ASK_COMPARE: i32 = 100;
pub(super) const ASK_SAVE_AS: i32 = 101;

pub(super) unsafe extern "system" fn ask_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if lp != 0 && ((wp >> 16) as u32) == BN_CLICKED => {
            let id = (wp & 0xffff) as i32;
            if id == IDOK || id == IDCANCEL || id == ASK_COMPARE || id == ASK_SAVE_AS {
                ASK.set(id);
            }
            0
        }
        WM_CLOSE => {
            ASK.set(IDCANCEL);
            0
        }
        WM_PAINT => {
            let p = pal();
            let content = ASK_TEXT.with_borrow(Clone::clone);
            draw::paint(h, |dc, r| {
                draw::fill(dc, &r, p.bg);
                let heading_font = draw::Font::new(theme::ui_face(), 12, 600);
                let body_font = draw::Font::new(theme::ui_face(), 9, 400);
                let heading = t!("Файл изменён вне Блокнота", "The file changed outside Notepad", ar: "تغيّر الملف خارج Notepad", ja: "ファイルがメモ帳の外で変更されました", pt: "O arquivo foi alterado fora do Bloco de Notas", zh: "文件已在记事本外被修改", cs: "Soubor byl změněn mimo Poznámkový blok", ko: "메모장 외부에서 파일이 변경되었습니다", tw: "檔案已在記事本外變更", uk: "Файл змінено поза межами Блокнота", es: "El archivo cambió fuera del Bloc de notas", fr: "Le fichier a été modifié hors du Bloc-notes", de: "Die Datei wurde außerhalb des Editors geändert", tr: "Dosya Not Defteri dışında değişti", it: "Il file è stato modificato fuori dal Blocco note");
                draw::text(dc, heading, RECT { left: px(20), top: px(18), right: r.right - px(20), bottom: px(44) }, p.text, &heading_font, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
                draw::text(dc, &content, RECT { left: px(20), top: px(52), right: r.right - px(20), bottom: r.bottom - px(64) }, p.dim, &body_font, DT_LEFT | DT_WORDBREAK);
            });
            0
        }
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// The file changed on disk: ask what to do with the open tab.
pub(super) fn external_choice(owner: HWND, name: &str) -> Choice {
    let title = super::state::app_title_for(winrust_common::lang!());
    let content = tf!(
        "«{name}» изменён на диске. Загрузить его, сравнить или сохранить в другой файл?",
        "'{name}' changed on disk. Reload it, compare, or save to another file?", ar: "تغيّر '{name}' على القرص. إعادة تحميله أو مقارنته أو حفظه في ملف آخر؟",
        ja: "「{name}」がディスク上で変更されました。再読み込み、比較、または別のファイルに保存しますか?", pt: "'{name}' foi alterado no disco. Recarregar, comparar ou salvar em outro arquivo?", zh: "「{name}」已在磁盘上被修改。要重新加载、比较，还是另存为其他文件？", cs: "Soubor „{name}“ byl na disku změněn. Znovu jej načíst, porovnat, nebo uložit do jiného souboru?", ko: "'{name}' 파일이 디스크에서 변경되었습니다. 다시 불러오거나 비교하거나 다른 파일로 저장할까요?",
        tw: "「{name}」已在磁碟上變更。要重新載入、比較，或另存到其他檔案嗎？", uk: "«{name}» змінено на диску. Перезавантажити його, порівняти чи зберегти в інший файл?", es: "«{name}» cambió en el disco. ¿Recargarlo, compararlo o guardar en otro archivo?", fr: "« {name} » a changé sur le disque. Le recharger, comparer ou enregistrer dans un autre fichier ?", de: "„{name}“ wurde auf dem Datenträger geändert. Neu laden, vergleichen oder in einer anderen Datei speichern?", tr: "\"{name}\" diskte değişti. Yeniden yüklensin mi, karşılaştırılsın mı, başka bir dosyaya mı kaydedilsin?", it: "'{name}' è cambiato sul disco. Ricaricarlo, confrontare o salvare in un altro file?"
    );
    ASK_TEXT.with_borrow_mut(|c| *c = content);
    let h = window("wintools-ask", title, 540, 210, ask_proc, WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let reload = ctl(h, "BUTTON", t!("Загрузить с диска", "Reload from disk", ar: "إعادة التحميل من القرص", ja: "ディスクから再読み込み", pt: "Recarregar do disco", zh: "从磁盘重新加载", cs: "Znovu načíst z disku", ko: "디스크에서 다시 불러오기", tw: "從磁碟重新載入", uk: "Перезавантажити з диска", es: "Recargar del disco", fr: "Recharger", de: "Neu laden", tr: "Diskten yükle", it: "Ricarica dal disco"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, IDOK as usize);
    let compare = ctl(h, "BUTTON", t!("Сравнить", "Compare", ar: "مقارنة", ja: "比較", pt: "Comparar", zh: "比较", cs: "Porovnat", ko: "비교", tw: "比較", uk: "Порівняти", es: "Comparar", fr: "Comparer", de: "Vergleichen", tr: "Karşılaştır", it: "Confronta"), WS_TABSTOP, 0, ASK_COMPARE as usize);
    let save_as = ctl(h, "BUTTON", t!("Сохранить как…", "Save as…", ar: "حفظ باسم…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", cs: "Uložit jako…", ko: "다른 이름으로 저장…", tw: "另存新檔…", uk: "Зберегти як…", es: "Guardar como…", fr: "Enregistrer sous…", de: "Speichern unter…", tr: "Farklı kaydet…", it: "Salva con nome…"), WS_TABSTOP, 0, ASK_SAVE_AS as usize);
    let cancel = ctl(h, "BUTTON", t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", ko: "취소", tw: "取消", uk: "Скасувати", es: "Cancelar", fr: "Annuler", de: "Abbrechen", tr: "İptal", it: "Annulla"), WS_TABSTOP, 0, IDCANCEL as usize);
    set_kind(reload, KIND_ACCENT);
    let (cx, cy) = client(h);
    let (y, bh) = (cy - px(42), px(30));
    let mut right = cx - px(16);
    for (b, w) in [(cancel, 92), (save_as, 108), (compare, 96), (reload, 148)] {
        place(b, right - px(w), y, px(w), bh);
        right -= px(w + 8);
    }
    theme::attach(h);
    ASK.set(0);
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut r);
        SetWindowPos(h, std::ptr::null_mut(), r.left + px(100), r.top + px(120), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        EnableWindow(owner, 0);
        crate::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(reload);
        let mut m: MSG = std::mem::zeroed();
        while ASK.get() == 0 && winrust_common::msg::next(&mut m) {
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let picked = ASK.get();
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        match picked {
            id if id == IDOK => Choice::Reload,
            ASK_COMPARE => Choice::Compare,
            ASK_SAVE_AS => Choice::SaveAs,
            _ => Choice::Cancel,
        }
    }
}

/// Puts the file's current bytes into the tab and clears the edited state. true = the tab matches the disk again.
pub(super) fn reload(d: &mut Doc, bytes: Vec<u8>) -> bool {
    let Some((s, enc)) = decode(&bytes) else {
        info(main_h(), &tf!("{}: это не текстовый файл", "{}: not a text file", ar: "{}: ليس ملفًا نصيًا", ja: "{}: テキスト ファイルではありません", pt: "{}: não é um arquivo de texto", zh: "{}：不是文本文件", cs: "{}: není textový soubor", ko: "{}: 텍스트 파일이 아닙니다", tw: "{}: 這不是文字檔案", uk: "{}: це не текстовий файл", es: "{}: no es un archivo de texto", fr: "{} : n’est pas un fichier texte", de: "{}: keine Textdatei", tr: "{}: metin dosyası değil", it: "{}: non è un file di testo", name(d)));
        return false;
    };
    let e = d.edit as HWND;
    let lf = mostly_lf(&s);
    set_text(e, &s);
    invalidate_place();
    send(e, EM_EMPTYUNDOBUFFER, 0, 0);
    send(e, EM_SETMODIFY, 0, 0);
    (d.enc, d.lf, d.disk, d.text_id, d.base_id) = (enc, lf, Some(bytes.into()), 0, 0);
    let updated = d.clone();
    DOCS.with_borrow_mut(|all| all[CUR.get()] = updated);
    titles();
    true
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Change {
    Same,
    Disk,
    Editor,
}

/// Line diff for the compare view: disk lines that differ come before the editor's replacement lines.
/// None when the two sides are too large for a line-by-line table.
pub(super) fn diff(disk: &str, editor: &str) -> Option<Vec<(Change, String)>> {
    let a: Vec<&str> = disk.split('\n').collect();
    let b: Vec<&str> = editor.split('\n').collect();
    let (mut start, mut end_a, mut end_b) = (0, a.len(), b.len());
    while start < end_a && start < end_b && a[start] == b[start] {
        start += 1;
    }
    while end_a > start && end_b > start && a[end_a - 1] == b[end_b - 1] {
        end_a -= 1;
        end_b -= 1;
    }
    let (mid_a, mid_b) = (&a[start..end_a], &b[start..end_b]);
    let (n, m) = (mid_a.len(), mid_b.len());
    if n.saturating_mul(m) > 4_000_000 {
        return None;
    }
    let mut out: Vec<(Change, String)> = a[..start].iter().map(|l| (Change::Same, (*l).to_string())).collect();
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * (m + 1) + j] = if mid_a[i] == mid_b[j] {
                dp[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                dp[(i + 1) * (m + 1) + j].max(dp[i * (m + 1) + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if mid_a[i] == mid_b[j] {
            out.push((Change::Same, mid_a[i].to_string()));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * (m + 1) + j] >= dp[i * (m + 1) + j + 1] {
            out.push((Change::Disk, mid_a[i].to_string()));
            i += 1;
        } else {
            out.push((Change::Editor, mid_b[j].to_string()));
            j += 1;
        }
    }
    out.extend(mid_a[i..].iter().map(|l| (Change::Disk, (*l).to_string())));
    out.extend(mid_b[j..].iter().map(|l| (Change::Editor, (*l).to_string())));
    out.extend(a[end_a..].iter().map(|l| (Change::Same, (*l).to_string())));
    Some(out)
}

pub(super) unsafe extern "system" fn read_only_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLOSE || (msg == WM_COMMAND && matches!((wp & 0xffff) as i32, IDOK | IDCANCEL)) {
        unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, 1) }; // let the modal loop re-enable its owner before destroying this window
        return 0;
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

/// Side window with the line diff: `-` lines are only on disk, `+` lines only in Notepad.
pub(super) fn compare_view(owner: HWND, file: &str, disk: &str, editor: &str) {
    let Some(lines) = diff(disk, editor) else {
        info(owner, t!("Файл слишком велик для построчного сравнения.", "The file is too large to compare line by line.", ar: "الملف كبير جدًا للمقارنة سطرًا بسطر.", ja: "ファイルが大きすぎて行単位で比較できません。", pt: "O arquivo é grande demais para comparar linha por linha.", zh: "文件太大，无法逐行比较。", cs: "Soubor je příliš velký pro porovnání po řádcích.", ko: "파일이 너무 커서 줄 단위로 비교할 수 없습니다.", tw: "檔案太大，無法逐行比較。", uk: "Файл завеликий для порядкового порівняння.", es: "El archivo es demasiado grande para compararlo línea por línea.", fr: "Le fichier est trop grand pour être comparé ligne par ligne.", de: "Die Datei ist zu groß für einen zeilenweisen Vergleich.", tr: "Dosya satır satır karşılaştırmak için çok büyük.", it: "Il file è troppo grande per un confronto riga per riga."));
        return;
    };
    let mut body = format!("{}\r\n", t!("- только на диске, + только в Блокноте", "- only on disk, + only in Notepad", ar: "- على القرص فقط، + في Notepad فقط", ja: "- ディスクのみ、+ メモ帳のみ", pt: "- apenas no disco, + apenas no Bloco de Notas", zh: "- 仅在磁盘上，+ 仅在记事本中", cs: "- pouze na disku, + pouze v Poznámkovém bloku", ko: "- 디스크에만 있음, + 메모장에만 있음", tw: "- 僅在磁碟上，+ 僅在記事本中", uk: "- лише на диску, + лише в Блокноті", es: "- solo en el disco, + solo en el Bloc de notas", fr: "- : seulement sur le disque, + : seulement dans le Bloc-notes", de: "- nur auf dem Datenträger, + nur im Editor", tr: "- yalnızca diskte, + yalnızca Not Defteri'nde", it: "- solo sul disco, + solo nel Blocco note"));
    for (kind, line) in &lines {
        let sign = match kind {
            Change::Same => ' ',
            Change::Disk => '-',
            Change::Editor => '+',
        };
        body.push_str(&format!("{sign} {line}\r\n"));
    }
    let title = tf!("Сравнение — {file}", "Compare — {file}", ar: "مقارنة — {file}", ja: "比較 — {file}", pt: "Comparar — {file}", zh: "比较 — {file}", cs: "Porovnat — {file}", ko: "비교 — {file}", tw: "比較 — {file}", uk: "Порівняння — {file}", es: "Comparar — {file}", fr: "Comparer — {file}", de: "Vergleichen — {file}", tr: "Karşılaştır — {file}", it: "Confronta — {file}");
    read_only_view(owner, &title, &body);
}

/// A scrollable view, deliberately outside DOCS and with no save or edit commands.
pub(super) fn read_only_view(owner: HWND, title: &str, body: &str) {
    let h = window("wintools-read-only", title, 760, 540, read_only_proc, WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let e = ctl(h, "RICHEDIT50W", "", WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32, WS_EX_CLIENTEDGE, 100);
    send(e, EM_SETTEXTMODE, TM_PLAINTEXT as usize, 0);
    let font = Font(crate::gui::font("Consolas", 10));
    send(e, WM_SETFONT, font.0 as usize, 1);
    crate::theme::colour(e);
    set_text(e, body);
    let close = ctl(h, "BUTTON", t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", cs: "Zavřít", ko: "닫기", tw: "關閉", uk: "Закрити", es: "Cerrar", fr: "Fermer", de: "Schließen", tr: "Kapat", it: "Chiudi"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, IDOK as usize);
    let (cx, cy) = client(h);
    place(e, px(10), px(10), cx - px(20), cy - px(56));
    place(close, cx - px(110), cy - px(40), px(96), px(28));
    theme::attach(h);
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut r);
        SetWindowPos(h, std::ptr::null_mut(), r.left + px(60), r.top + px(60), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        let was_enabled = EnableWindow(owner, 0) == 0;
        crate::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(close);
        let mut m: MSG = std::mem::zeroed();
        while IsWindow(h) != 0 && GetWindowLongPtrW(h, GWLP_USERDATA) == 0 {
            let got = GetMessageW(&mut m, std::ptr::null_mut(), 0, 0);
            if got <= 0 {
                if got == 0 { PostQuitMessage(m.wParam as i32); }
                break;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if was_enabled && IsWindow(owner) != 0 { EnableWindow(owner, 1); }
        if IsWindow(h) != 0 { DestroyWindow(h); }
        if was_enabled && IsWindow(owner) != 0 { SetForegroundWindow(owner); }
    }
}

