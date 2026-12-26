use crate::*;

// ---------------------------------------------------------------- right-click actions

// item 4 is "Add to Start" / "Remove from Start", item 5 "Pin to top of search" / "Unpin from search" (labels picked when drawing)
pub(crate) fn menu_labels() -> [&'static str; 9] {
    [
        winrust_common::t!("Открыть", "Open", ar: "فتح", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити", it: "Apri"),
        winrust_common::t!("Запуск от имени администратора", "Run as administrator", ar: "تشغيل كمسؤول", ja: "管理者として実行", pt: "Executar como administrador", zh: "以管理员身份运行", es: "Ejecutar como administrador", de: "Als Administrator ausführen", fr: "Exécuter en tant qu’administrateur", tr: "Yönetici olarak çalıştır", tw: "以系統管理員身分執行", ko: "관리자 권한으로 실행", uk: "Запуск від імені адміністратора", it: "Esegui come amministratore"),
        winrust_common::t!("Показать в папке", "Show in folder", ar: "إظهار في المجلد", ja: "フォルダーで表示", pt: "Mostrar na pasta", zh: "在文件夹中显示", es: "Mostrar en la carpeta", de: "Im Ordner anzeigen", fr: "Afficher dans le dossier", tr: "Klasörde göster", tw: "在資料夾中顯示", ko: "폴더에서 보기", uk: "Показати в теці", it: "Mostra nella cartella"),
        winrust_common::t!("Копировать как путь", "Copy as path", ar: "نسخ كمسار", ja: "パスとしてコピー", pt: "Copiar como caminho", zh: "复制文件地址", es: "Copiar como ruta", de: "Als Pfad kopieren", fr: "Copier en tant que chemin d’accès", tr: "Yol olarak kopyala", tw: "複製為路徑", ko: "경로로 복사", uk: "Копіювати як шлях", it: "Copia come percorso"),
        winrust_common::t!("Добавить в Пуск", "Add to Start", ar: "الإضافة إلى ابدأ", ja: "スタートに追加", pt: "Adicionar ao Iniciar", zh: "添加到开始菜单", es: "Agregar a Inicio", de: "Zu Start hinzufügen", fr: "Ajouter à Démarrer", tr: "Başlat'a ekle", tw: "新增至開始功能表", ko: "시작 메뉴에 추가", uk: "Додати до Пуску", it: "Aggiungi a Start"),
        winrust_common::t!("Закрепить вверху поиска", "Pin to top of search", ar: "التثبيت في أعلى البحث", ja: "検索の先頭にピン留め", pt: "Fixar no topo da busca", zh: "在搜索中置顶", es: "Fijar al principio de la búsqueda", de: "In der Suche oben anheften", fr: "Épingler en haut de la recherche", tr: "Aramada en üste sabitle", tw: "在搜尋中置頂", ko: "검색 결과 맨 위에 고정", uk: "Закріпити вгорі пошуку", it: "Fissa in cima alla ricerca"),
        winrust_common::t!("Переименовать", "Rename", ar: "إعادة تسمية", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Cambiar nombre", de: "Umbenennen", fr: "Renommer", tr: "Yeniden adlandır", tw: "重新命名", ko: "이름 바꾸기", uk: "Перейменувати", it: "Rinomina"),
        winrust_common::t!("В корзину", "Move to Recycle Bin", ar: "النقل إلى سلة المحذوفات", ja: "ごみ箱に移動", pt: "Mover para a Lixeira", zh: "移动到回收站", es: "Mover a la Papelera de reciclaje", de: "In den Papierkorb verschieben", fr: "Déplacer vers la Corbeille", tr: "Geri Dönüşüm Kutusu'na taşı", tw: "移至資源回收筒", ko: "휴지통으로 이동", uk: "У Кошик", it: "Sposta nel Cestino"),
        winrust_common::t!("Удалить навсегда и очистить реестр", "Delete forever + clean registry", ar: "الحذف نهائيًا + تنظيف السجل", ja: "完全に削除してレジストリを整理", pt: "Excluir para sempre e limpar o registro", zh: "永久删除并清理注册表", es: "Eliminar para siempre + limpiar el registro", de: "Endgültig löschen + Registrierung bereinigen", fr: "Supprimer définitivement et nettoyer le registre", tr: "Kalıcı sil + kayıt defterini temizle", tw: "永久刪除並清理登錄檔", ko: "영구 삭제 및 레지스트리 정리", uk: "Видалити назавжди й очистити реєстр", it: "Elimina per sempre + pulisci il registro"),
    ]
}

/// topbar's Start list: one path per line (the same file topbar reads when its Start panel opens).
pub(crate) fn start_file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("topbar-start.txt")
}

pub(crate) fn start_pins() -> Vec<String> {
    fs::read_to_string(start_file()).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

pub(crate) fn start_pinned(p: &str) -> bool {
    start_pins().iter().any(|x| x.eq_ignore_ascii_case(p))
}

pub(crate) fn start_toggle(p: &str) {
    let mut v = start_pins();
    match v.iter().position(|x| x.eq_ignore_ascii_case(p)) {
        Some(i) => drop(v.remove(i)),
        None => v.push(p.to_string()),
    }
    let _ = fs::write(start_file(), v.join("\n"));
}
pub(crate) const MENU_W: i32 = 270;
pub(crate) const MENU_ITEM_H: i32 = 32;
pub(crate) const MENU_PAD: i32 = 6;
pub(crate) const DANGER: Rgb = (248, 113, 113);

pub(crate) struct MenuSt {
    pub(crate) len: usize,
    pub(crate) items: Vec<usize>, // which of menu_labels() it offers, in order (an app has no file to rename, delete or show)
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) hot: usize,
    pub(crate) path: String,
}

/// Modal box over the card; `busy` keeps the card from closing when it loses focus to the box.
pub(crate) unsafe fn ask_box(h: HWND, text: &str, flags: u32) -> i32 {
    st(|s| s.busy = true);
    let r = MessageBoxW(h, wide(text).as_ptr(), wide(launcher_title()).as_ptr(), flags | MB_TOPMOST | MB_SETFOREGROUND);
    st(|s| s.busy = false);
    r
}

/// Drive roots, system and profile folders are never touched from here.
pub(crate) fn protected(p: &str) -> bool {
    let l = p.trim_end_matches('\\').to_lowercase();
    if !l.contains('\\') {
        return true; // "c:"
    }
    let var = |k: &str| std::env::var(k).ok().map(|v| v.trim_end_matches('\\').to_lowercase());
    let win = var("SystemRoot");
    if win.as_ref().is_some_and(|w| l == *w || l.starts_with(&format!("{w}\\"))) {
        return true;
    }
    let profile = var("USERPROFILE");
    let users = profile.as_ref().and_then(|p| p.rsplit_once('\\').map(|(d, _)| d.to_string()));
    // any user's profile, Public and Default included
    if users.as_ref().is_some_and(|u| l.rsplit_once('\\').is_some_and(|(d, _)| d == u.as_str())) {
        return true;
    }
    // the folders themselves, not what is in them
    const OWN: [&str; 13] = ["appdata", r"appdata\local", r"appdata\local\programs", r"appdata\locallow", r"appdata\roaming", "desktop", "documents", "downloads", "pictures", "music", "videos", "favorites", "onedrive"];
    let homes = [profile.clone(), var("OneDrive"), var("PUBLIC")];
    if homes.iter().flatten().any(|h| l.strip_prefix(h.as_str()).and_then(|r| r.strip_prefix('\\')).is_some_and(|r| OWN.contains(&r))) {
        return true;
    }
    if var("ProgramFiles").is_some_and(|p| l == format!("{p}\\windowsapps")) {
        return true;
    }
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "CommonProgramFiles", "CommonProgramFiles(x86)", "CommonProgramW6432", "OneDrive", "PUBLIC"].iter().filter_map(|k| var(k)).chain(profile).chain(users).any(|x| l == x)
}

// The menu is drawn inside the card (no system popup: that one is light-themed and its modal loop
// stalls the animation timers). x/y are client pixels of the click.
pub(crate) fn menu_rect(s: &St, m: &MenuSt) -> (i32, i32, i32, i32) {
    let p = |v: i32| (v as f32 * s.scale).round() as i32;
    let (w, h) = (p(MENU_W), p(MENU_PAD) * 2 + m.len as i32 * p(MENU_ITEM_H));
    let l = m.x.min(p(W) - w - p(6)).max(p(6));
    let t = m.y.min(s.height.round() as i32 - h - p(6)).max(0);
    (l, t, l + w, t + h)
}

/// None = no menu open; Some(None) = click outside it; Some(Some(i)) = on item i.
pub(crate) fn menu_hit(x: i32, y: i32) -> Option<Option<usize>> {
    st(|s| {
        let m = s.menu.as_ref()?;
        let (l, t, r, b) = menu_rect(s, m);
        let p = |v: i32| (v as f32 * s.scale).round() as i32;
        Some((x >= l && x < r && y >= t && y < b).then(|| (((y - t - p(MENU_PAD)) / p(MENU_ITEM_H)).max(0) as usize).min(m.len - 1)))
    })
}

pub(crate) unsafe fn open_menu(h: HWND, row: usize, x: i32, y: i32) {
    st(|s| {
        if let Some(path) = s.results.get(row).cloned() {
            s.sel = row;
            s.enter = None; // the user went on with the mouse
            let items: Vec<usize> = if s.run {
                (0..run::menu_len(&path)).collect()
            } else if winrust_common::apps::id_of(&path).is_some() {
                vec![0, 4, 5] // open, add to Start, pin in search
            } else {
                (0..menu_labels().len()).collect()
            };
            s.menu = Some(MenuSt { x, y, hot: 0, path, len: items.len(), items });
            s.th = target_height(s); // room for the menu even under a single result
        }
    });
    start_anim(h);
}

pub(crate) unsafe fn close_menu(h: HWND) {
    st(|s| {
        if s.menu.take().is_some() {
            s.th = target_height(s);
        }
    });
    start_anim(h);
    InvalidateRect(h, null(), 0);
}

pub(crate) unsafe fn run_menu(h: HWND, i: usize) {
    let Some((p, item)) = st(|s| s.menu.as_ref().and_then(|m| Some((m.path.clone(), *m.items.get(i)?)))) else { return };
    close_menu(h);
    if st(|s| s.run) {
        return run_selected(h, &p, item == 1);
    }
    match item {
        0 => open(h, false),
        1 => {
            hide(h);
            if quick::split(&p).is_none() {
                recent::remember(&p);
            }
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&p).as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        2 => open(h, true),
        3 => set_clip(&format!("\"{p}\"")), // quoted, as Explorer writes it (#847)
        4 => start_toggle(&p),
        5 => match winrust_common::search::toggle_pin(&p) {
            Ok(_) => {
                let pins = winrust_common::search::pins();
                st(|s| s.pins = pins);
                refresh(h); // re-rank now: the pinned row moves to the top (an unpinned one back to its place)
            }
            Err(e) => {
                ask_box(h, &winrust_common::tf!("Не удалось сохранить закрепление:\n{}", "Cannot save the pin:\n{}", ar: "تعذر حفظ التثبيت:\n{}", ja: "ピン留めを保存できません:\n{}", pt: "Não foi possível salvar o item fixado:\n{}", zh: "无法保存固定项：\n{}", es: "No se puede guardar el anclaje:\n{}", de: "Anheften kann nicht gespeichert werden:\n{}", fr: "Impossible d’enregistrer l’épingle :\n{}", tr: "Sabitleme kaydedilemedi:\n{}", tw: "無法儲存釘選項目：\n{}", uk: "Не вдалося зберегти закріплення:\n{}", it: "Impossibile salvare l'elemento fissato:\n{}", e), MB_OK | MB_ICONERROR);
            }
        },
        6 => begin_rename(h, &p),
        _ => remove(h, &p, i == 8),
    }
}

/// What "Copy as path" gives for a result: quoted, as Explorer writes it (#847). An app found by name gives its program;
/// a Store app and an instant row (calculator, mods) have no path.
pub(crate) fn path_text(row: &str) -> Option<String> {
    if quick::split(row).is_some() { return None; }
    let path = match winrust_common::apps::id_of(row) {
        Some(id) => winrust_common::apps::program_path(id)?,
        None => row.to_string(),
    };
    Some(format!("\"{path}\""))
}

/// Ctrl+Shift+C (configurable): copies the path of the selected result (#1775); the card stays open.
/// False when the key is another one or the card shows no results to copy from: the key keeps its usual meaning.
pub(crate) unsafe fn copy_path_key(vk: u32) -> bool {
    use winrust_common::shortcuts::{Action, current_mods, get};
    if !get(Action::SearchCopyPath).matches(current_mods(), vk) || st(|s| s.run || s.rename.is_some() || s.menu.is_some() || s.purge.is_some()) {
        return false;
    }
    if let Some(text) = st(|s| s.results.get(s.sel).cloned()).and_then(|r| path_text(&r)) { set_clip(&text); }
    true
}

/// Rename happens in the input box itself: it shows the current name, Enter applies, Esc cancels.
pub(crate) unsafe fn begin_rename(h: HWND, p: &str) {
    if protected(p) {
        ask_box(h, winrust_common::t!("Это защищённое системное расположение.", "This is a protected system location.", ar: "هذا موقع نظام محمي.", ja: "これは保護されたシステムの場所です。", pt: "Este é um local protegido do sistema.", zh: "这是受保护的系统位置。", es: "Esta es una ubicación protegida del sistema.", de: "Dies ist ein geschützter Systemspeicherort.", fr: "Cet emplacement système est protégé.", tr: "Burası korumalı bir sistem konumu.", tw: "這是受保護的系統位置。", uk: "Це захищене системне розташування.", it: "Questa è una posizione di sistema protetta."), MB_OK | MB_ICONWARNING);
        return;
    }
    KillTimer(h, T_DEBOUNCE);
    st(|s| {
        let name = p.rsplit('\\').next().unwrap_or(p);
        s.saved = std::mem::replace(&mut s.text, name.encode_utf16().collect());
        s.rename = Some(p.to_string());
        s.pending_input = None;
        s.reset_edit(true);
        s.caret = true;
    });
    InvalidateRect(h, null(), 0);
}

pub(crate) unsafe fn end_rename(h: HWND, renamed_to: Option<String>) {
    st(|s| {
        if let (Some(old), Some(new)) = (s.rename.take(), renamed_to) {
            if let Some(r) = s.results.iter_mut().find(|r| **r == old) {
                *r = new;
            }
        }
        s.text = std::mem::take(&mut s.saved);
        s.pending_input = None;
        s.reset_edit(false);
    });
    if st(|s| s.stale) {
        refresh(h); // the rename stopped the query of the typed text
    }
    InvalidateRect(h, null(), 0);
}

pub(crate) unsafe fn finish_rename(h: HWND) {
    let Some(old) = st(|s| s.rename.clone()) else { return };
    let new = st(|s| String::from_utf16_lossy(&s.text)).trim().to_string();
    let (dir, cur) = old.rsplit_once('\\').unwrap_or(("", &old));
    if new.is_empty() || new.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        ask_box(h, winrust_common::t!("Имя не может быть пустым или содержать \\ / : * ? \" < > |", "A name cannot be empty or contain \\ / : * ? \" < > |", ar: "لا يمكن أن يكون الاسم فارغًا أو أن يحتوي على \\ / : * ؟ \" < > |", ja: "名前を空にしたり \\ / : * ? \" < > | を含めたりすることはできません", pt: "O nome não pode ficar vazio nem conter \\ / : * ? \" < > |", zh: "名称不能为空，也不能包含 \\ / : * ? \" < > |", cs: "Název nesmí být prázdný ani obsahovat \\ / : * ? \" < > |", es: "El nombre no puede estar vacío ni contener \\ / : * ? \" < > |", de: "Ein Name darf nicht leer sein und \\ / : * ? \" < > | nicht enthalten", fr: "Un nom ne peut pas être vide ni contenir \\ / : * ? \" < > |", tr: "Ad boş olamaz ve \\ / : * ? \" < > | içeremez", tw: "名稱不能空白，也不能包含 \\ / : * ? \" < > |", ko: "이름은 비워 둘 수 없으며 \\ / : * ? \" < > | 문자를 포함할 수 없습니다", uk: "Назва не може бути порожньою або містити \\ / : * ? \" < > |", it: "Un nome non può essere vuoto né contenere \\ / : * ? \" < > |"), MB_OK | MB_ICONWARNING);
        return; // stay in rename mode so it can be fixed
    }
    let dst = format!("{dir}\\{new}");
    if new != cur {
        // fs::rename replaces an existing file without a word; a change of letter case names the same one
        let taken = new.to_lowercase() != cur.to_lowercase() && fs::symlink_metadata(&dst).is_ok();
        let renamed = if taken { Err(std::io::ErrorKind::AlreadyExists.into()) } else { fs::rename(&old, &dst) };
        if let Err(e) = renamed {
            ask_box(h, &format!("{}:\n{e}", winrust_common::t!("Не удалось переименовать", "Cannot rename", ar: "تعذر إعادة التسمية", zh: "无法重命名", tw: "無法重新命名", ja: "名前を変更できません", pt: "Não foi possível renomear", cs: "Nelze přejmenovat", es: "No se puede cambiar el nombre", de: "Umbenennen nicht möglich", fr: "Impossible de renommer", tr: "Yeniden adlandırılamadı", ko: "이름을 바꿀 수 없습니다", uk: "Не вдалося перейменувати", it: "Impossibile rinominare")), MB_OK | MB_ICONERROR);
            return;
        }
        recent::rename(&old, &dst);
        let pins = winrust_common::search::pins();
        if winrust_common::search::is_pinned(&pins, &old) { // the pin follows the file
            let _ = winrust_common::search::toggle_pin(&old);
            if !winrust_common::search::is_pinned(&pins, &dst) { let _ = winrust_common::search::toggle_pin(&dst); }
            st(|s| s.pins = winrust_common::search::pins());
        }
    }
    end_rename(h, Some(dst));
}

pub(crate) fn recycle(p: &str) -> Result<(), String> {
    let from: Vec<u16> = p.encode_utf16().chain([0, 0]).collect(); // double-NUL list
    let mut op: SHFILEOPSTRUCTW = unsafe { zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    // no FOF_NOCONFIRMATION: when an item is too big for the bin Windows asks before deleting it for good
    op.fFlags = (FOF_ALLOWUNDO | FOF_SILENT | FOF_NOERRORUI) as u16;
    let rc = unsafe { SHFileOperationW(&mut op) };
    let aborted = op.fAnyOperationsAborted;
    if rc != 0 || aborted != 0 { Err(winrust_common::tf!("Корзина не приняла файл (код {})", "Recycle Bin refused it (code {})", ar: "رفضته سلة المحذوفات (الرمز {})", ja: "ごみ箱が受け付けませんでした (コード {})", pt: "A Lixeira recusou (código {})", zh: "回收站拒绝了该项目（代码 {}）", es: "La Papelera lo rechazó (código {})", de: "Der Papierkorb hat es abgelehnt (Code {})", fr: "La Corbeille l’a refusé (code {})", tr: "Geri Dönüşüm Kutusu reddetti (kod {})", tw: "資源回收筒拒絕了（代碼 {}）", uk: "Кошик не прийняв файл (код {})", it: "Il Cestino lo ha rifiutato (codice {})", rc)) } else { Ok(()) }
}

pub(crate) fn note(text: &str, flags: u32) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide(launcher_title()).as_ptr(), flags | MB_TOPMOST | MB_SETFOREGROUND) };
}

/// Recycle Bin: reversible, no question asked. "Delete forever" opens the purge panel instead.
pub(crate) unsafe fn remove(h: HWND, p: &str, purge: bool) {
    if protected(p) {
        ask_box(h, winrust_common::t!("Это защищённое системное расположение.", "This is a protected system location.", ar: "هذا موقع نظام محمي.", ja: "これは保護されたシステムの場所です。", pt: "Este é um local protegido do sistema.", zh: "这是受保护的系统位置。", es: "Esta es una ubicación protegida del sistema.", de: "Dies ist ein geschützter Systemspeicherort.", fr: "Cet emplacement système est protégé.", tr: "Burası korumalı bir sistem konumu.", tw: "這是受保護的系統位置。", uk: "Це захищене системне розташування.", it: "Questa è una posizione di sistema protetta."), MB_OK | MB_ICONWARNING);
        return;
    }
    if purge {
        return begin_purge(h, p);
    }
    hide(h);
    recent::forget(p);
    let p = p.to_string();
    std::thread::spawn(move || {
        if let Err(e) = recycle(&p) {
            note(&format!("{}:\n{e}", winrust_common::t!("Не удалось удалить", "Cannot delete", ar: "تعذر الحذف", zh: "无法删除", tw: "無法刪除", ja: "削除できません", pt: "Não foi possível excluir", cs: "Nelze odstranit", es: "No se puede eliminar", de: "Löschen nicht möglich", fr: "Suppression impossible", tr: "Silinemedi", ko: "삭제할 수 없습니다", uk: "Не вдалося видалити", it: "Impossibile eliminare")), MB_OK | MB_ICONERROR);
        }
    });
}

