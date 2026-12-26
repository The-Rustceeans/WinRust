use crate::*;

pub(crate) const WM_PROGRAMS: u32 = WM_APP + 11;
pub(crate) static PROGRAMS: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

// A slow directory on PATH must never delay opening Run. Reuse the previous list
// until the refresh finishes. At most one scan can be outstanding across reopens.
pub(crate) fn refresh_programs(h: HWND) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) { return; }
    let hw = h as isize;
    if std::thread::Builder::new().spawn(move || {
        let names = run::programs();
        *PROGRAMS.lock().unwrap() = Some(names);
        BUSY.store(false, Relaxed);
        unsafe { PostMessageW(hw as HWND, WM_PROGRAMS, 0, 0); }
    }).is_err() { BUSY.store(false, Relaxed); }
}

pub(crate) const WM_FOLDER: u32 = WM_APP + 12;
pub(crate) static FOLDERS: std::sync::Mutex<Vec<run::Folder>> = std::sync::Mutex::new(Vec::new());

/// Reads the folder typed into Run on a worker, once: the letters typed after it only filter its entries. A server that
/// does not answer holds a thread, not the card.
pub(crate) fn read_typed_folder(h: HWND) {
    let new = st(|s| {
        let text = String::from_utf16_lossy(&s.text);
        let dir = run::typed_folder(&text)?.0;
        (s.folder_asked != dir).then(|| { s.folder_asked = dir.into(); s.folder_asked.clone() })
    });
    let Some(dir) = new else { return };
    let hw = h as isize;
    let _ = std::thread::Builder::new().spawn(move || {
        let read = run::read_folder(dir);
        FOLDERS.lock().unwrap().push(read);
        unsafe { PostMessageW(hw as HWND, WM_FOLDER, 0, 0); }
    });
}

pub(crate) unsafe fn folder_read(h: HWND) {
    let read = std::mem::take(&mut *FOLDERS.lock().unwrap());
    // an answer for a folder the user has typed past is not wanted
    let wanted = st(|s| read.into_iter().find(|f| f.dir == s.folder_asked).map(|f| s.folder = f).is_some());
    if wanted { suggest_again(h); }
}

/// The rows once more, now that more is known; never moves a selection or changes the command under an open menu.
pub(crate) unsafe fn suggest_again(h: HWND) {
    if st(|s| s.run && s.ta > 0.0 && s.menu.is_none() && s.sel == 0 && !s.all && !s.text.is_empty()) { text_changed(h); }
}

pub(crate) const WM_GONE: u32 = WM_APP + 13;
pub(crate) static GONE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The recent files are shown at once; the ones that are gone leave the list when the disks have answered.
pub(crate) fn check_recent(h: HWND) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static BUSY: AtomicBool = AtomicBool::new(false);
    let paths = st(|s| if s.recent { s.results.clone() } else { vec![] });
    if paths.is_empty() || BUSY.swap(true, Relaxed) { return; }
    let hw = h as isize;
    if std::thread::Builder::new().spawn(move || {
        let gone = recent::gone(paths);
        BUSY.store(false, Relaxed);
        if gone.is_empty() { return; }
        *GONE.lock().unwrap() = gone;
        unsafe { PostMessageW(hw as HWND, WM_GONE, 0, 0); }
    }).is_err() { BUSY.store(false, Relaxed); }
}

pub(crate) unsafe fn drop_gone(h: HWND) {
    let gone = std::mem::take(&mut *GONE.lock().unwrap());
    let changed = st(|s| {
        // not under an open menu or a name box: they belong to a row
        if !s.recent || s.menu.is_some() || s.rename.is_some() || s.purge.is_some() { return false; }
        s.sel = recent::drop_gone(&mut s.results, s.sel, &gone);
        s.top = s.top.min(s.results.len().saturating_sub(MAX_ROWS)).min(s.sel);
        s.recent = !s.results.is_empty();
        s.th = target_height(s);
        true
    });
    if changed { start_anim(h); }
}

pub(crate) unsafe fn show(h: HWND, run: bool) {
    load_mods(h);
    let (x, y) = {
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let w = st(|s| (W as f32 * s.scale) as i32);
        (mi.rcWork.left + (mi.rcWork.right - mi.rcWork.left - w) / 2, mi.rcWork.top + (mi.rcWork.bottom - mi.rcWork.top) / 5)
    };
    let pins = if run { Vec::new() } else { winrust_common::search::pins() };
    winrust_common::apps::refresh_if_older(std::time::Duration::from_secs(30)); // apps installed or removed since
    st(|s| {
        s.pins = pins;
        s.run = run;
        (s.folder, s.folder_asked) = Default::default(); // read again: it may have changed since
        s.restore_query();
        // Run mode opens on the recent history; search opens on the recently opened files
        (s.results, s.run_src) = if run {
            run::suggest("", &run::history(), &[], None).into_iter().unzip()
        } else if s.text.is_empty() {
            (recent::paths(), vec![])
        } else {
            (vec![], vec![])
        };
        s.recent = !run && !s.results.is_empty();
        (s.rename, s.menu) = (None, None);
        s.set_stale(!run && !s.text.is_empty());
        if matches!(s.purge, Some(Purge::Confirm { .. })) { s.purge = None; next_purge_seq(); }
        (s.top, s.sel, s.sel_f, s.caret) = (0, 0, 0.0, true);
        s.th = target_height(s);
        if winrust_common::motion::enabled() {
            (s.height, s.alpha, s.ta, s.slide, s.x, s.y, s.last) = (s.th, 0.0, 1.0, 16.0 * s.scale, x, y, None);
        } else {
            // animation effects off: no fade and no slide, the card is there at its size at once
            (s.height, s.alpha, s.ta, s.slide, s.x, s.y, s.last) = (s.th, 1.0, 1.0, 0.0, x, y, None);
        }
    });
    let (w, hgt, slide, alpha) = st(|s| ((W as f32 * s.scale) as i32, s.height as i32, s.slide as i32, s.alpha));
    SetLayeredWindowAttributes(h, 0, (alpha * 255.0).round() as u8, LWA_ALPHA);
    SetWindowPos(h, HWND_TOPMOST, x, y + slide, w, hgt, SWP_SHOWWINDOW);
    winrust_common::fg::force(h); // a plain SetForegroundWindow may be refused: the card shows, typing goes elsewhere (#72)
    place_ime(h); // before the first keystroke: an IME turned on inside the card must not fall back to (0, 0)
    KillTimer(h, T_DEACTIVATE); // a re-check left over from an earlier open must not close this card
    SetTimer(h, T_CARET, 530, None);
    start_anim(h);
    check_recent(h);
    if run { refresh_programs(h); } else if st(|s| !s.text.is_empty()) { refresh(h); }
    mods_rt::search_card(!run);
}
pub(crate) unsafe fn hide(h: HWND) {
    finish_ime(h);
    KillTimer(h, T_DEACTIVATE); // the card closes on its own now: a pending re-check must not hide it again
    QUERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst); // stops a content search nobody waits for
    content::release(); // the cache is hundreds of MB: not kept while the card is hidden
    st(|s| {
        if s.ta > 0.0 { s.remember(); }
        s.ta = 0.0;
        s.edit.drag = false;
    });
    start_anim(h);
    mods_rt::search_card(false);
}

pub(crate) fn ease(v: &mut f32, target: f32, k: f32, eps: f32, moving: &mut bool) {
    *v += (target - *v) * k;
    if (*v - target).abs() < eps {
        *v = target;
    } else {
        *moving = true;
    }
}

pub(crate) unsafe fn step(h: HWND) {
    let (alpha, x, y, w, hgt, moving, gone, region) = st(|s| {
        let now = Instant::now();
        let dt = s.last.map_or(0.016, |l| (now - l).as_secs_f32()).min(0.05);
        s.last = Some(now);
        let (k, ks) = (1.0 - (-dt * 20.0).exp(), 1.0 - (-dt * 32.0).exp());
        let mut moving = false;
        let want_row = (s.sel - s.top) as f32;
        if winrust_common::motion::enabled() {
            ease(&mut s.alpha, s.ta, k, 0.004, &mut moving);
            ease(&mut s.height, s.th, k, 0.6, &mut moving);
            ease(&mut s.slide, 0.0, k, 0.6, &mut moving);
            ease(&mut s.sel_f, want_row, ks, 0.01, &mut moving);
        } else {
            // no easing: everything is at its target; a hide still runs through here to hide the window and drop the timers
            (s.alpha, s.height, s.slide, s.sel_f) = (s.ta, s.th, 0.0, want_row);
        }
        let gone = s.ta == 0.0 && s.alpha == 0.0;
        (s.alpha, s.x, s.y + s.slide as i32, (W as f32 * s.scale) as i32, s.height.round() as i32, moving, gone, s.round_with_region)
    });
    SetLayeredWindowAttributes(h, 0, (alpha * 255.0).round() as u8, LWA_ALPHA);
    // no z-order change: show() put the card on top, and raising it every frame covered the IME candidate list (#138)
    SetWindowPos(h, null_mut(), x, y, w, hgt, SWP_NOACTIVATE | SWP_NOZORDER);
    if region {
        let r = (RADIUS as f32 * st(|s| s.scale)) as i32 * 2;
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, w + 1, hgt + 1, r, r), 1);
    }
    InvalidateRect(h, null(), 0);
    if gone {
        ShowWindow(h, SW_HIDE);
        KillTimer(h, T_ANIM);
        KillTimer(h, T_CARET);
    } else if !moving {
        KillTimer(h, T_ANIM);
    } else if winrust_common::motion::enabled() {
        winrust_common::frames::next(h, T_ANIM);
    }
}

// The pipe query runs on a worker thread: a service that is slow or stuck must never freeze the card
// (Windows killed the launcher once for exactly that). Only the newest query's answer is applied.
pub(crate) const WM_RESULTS: u32 = WM_APP + 8;
pub(crate) static QUERY_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static ANSWER: std::sync::Mutex<Option<(u64, Vec<String>)>> = std::sync::Mutex::new(None);

pub(crate) unsafe fn refresh(h: HWND) {
    use std::sync::atomic::Ordering::SeqCst;
    let q = st(|s| String::from_utf16_lossy(&s.text));
    let seq = QUERY_SEQ.fetch_add(1, SeqCst) + 1;
    if q.trim().is_empty() {
        return apply_recent(h);
    }
    let hw = h as isize;
    let mods = st(|s| s.mods.clone());
    let scripts: Vec<_> = st(|s| s.scripts.iter().map(|x| x.2.clone()).collect());
    if q.trim_start().starts_with(content::PREFIX) {
        return search_text(h, seq, q);
    }
    std::thread::spawn(move || {
        // pinned matches lead ask()'s answer; they go above the calculator, command and mod rows too, so Enter opens them
        let mut found = ask(&q);
        let pins = winrust_common::search::pins();
        let n = found.iter().take_while(|p| winrust_common::search::is_pinned(&pins, p)).count();
        let mut res: Vec<String> = found.drain(..n).collect();
        // apps next, Start Menu shortcuts and Apps folder entries ranked together: Store apps (the new Outlook, Settings,
        // Calculator) have no file whose name is the app's, so only the Apps folder finds them. Among equally good
        // matches the ones launched more often (here or from Start) lead. A pinned one leads them all.
        let catalog = winrust_common::apps::catalog(); // read before the counts are held: the first read takes a second
        winrust_common::apps::drop_gone(&mut found);
        let apps = winrust_common::usage::with(|used| winrust_common::apps::app_rows_by(&mut found, &catalog, &q, |n| used.get(n).copied().unwrap_or(0)));
        let (pinned_apps, apps): (Vec<String>, Vec<String>) = apps.into_iter().partition(|p| winrust_common::search::is_pinned(&pins, p));
        res.extend(pinned_apps);
        res.extend(apps);
        res.extend(quick::answers(&q, &mods, winrust_common::proc::list));
        res.extend(mods_rt::search_rows(&q, &scripts));
        res.extend(found);
        if QUERY_SEQ.load(SeqCst) == seq {
            *ANSWER.lock().unwrap() = Some((seq, res));
            unsafe { PostMessageW(hw as HWND, WM_RESULTS, 0, 0) };
        }
    });
}

/// `text:phrase`: reading files takes seconds, so the card says so at once and the files replace that row.
pub(crate) unsafe fn search_text(h: HWND, seq: u64, q: String) {
    use std::sync::atomic::Ordering::SeqCst;
    let hint = |title: &str| quick::row(title, r"text:phrase *.rs C:\folder", "\u{E721}", "");
    let Some(query) = content::parse(&q) else {
        return apply_results(h, vec![hint(winrust_common::t!("Введите текст для поиска в файлах", "Type the text to find inside files", ar: "اكتب النص المراد العثور عليه داخل الملفات", ja: "ファイル内で探すテキストを入力", pt: "Digite o texto a procurar nos arquivos", zh: "输入要在文件中查找的文字", es: "Escribe el texto que buscar en los archivos", de: "Text eingeben, der in Dateien gesucht wird", fr: "Saisissez le texte à chercher dans les fichiers", tr: "Dosyaların içinde aranacak metni yazın", tw: "輸入要在檔案中尋找的文字", ko: "파일에서 찾을 텍스트를 입력하세요", uk: "Введіть текст для пошуку у файлах", it: "Digita il testo da cercare dentro i file"))]);
    };
    apply_results(h, vec![hint(winrust_common::t!("Читаю файлы…", "Reading files…", ar: "جارٍ قراءة الملفات…", ja: "ファイルを読み取り中…", pt: "Lendo arquivos…", zh: "正在读取文件…", es: "Leyendo archivos…", de: "Dateien werden gelesen…", fr: "Lecture des fichiers…", tr: "Dosyalar okunuyor…", tw: "正在讀取檔案…", ko: "파일을 읽는 중…", uk: "Читаю файли…", it: "Lettura dei file…"))]);
    let hw = h as isize;
    std::thread::spawn(move || {
        let post = |res: Vec<String>| {
            if QUERY_SEQ.load(SeqCst) == seq {
                *ANSWER.lock().unwrap() = Some((seq, res));
                unsafe { PostMessageW(hw as HWND, WM_RESULTS, 0, 0) };
            }
        };
        // matches appear as they are found: a first search over cold files can take minutes
        let res = match content::search(&query, || QUERY_SEQ.load(SeqCst) == seq, |sofar| post(sofar.to_vec())) {
            Some(found) if !found.is_empty() => found,
            Some(_) => vec![hint(winrust_common::t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Hiçbir şey bulunamadı", tw: "找不到任何內容", ko: "결과 없음", uk: "Нічого не знайдено", it: "Nessun risultato"))],
            None => vec![hint(winrust_common::t!("Служба поиска не отвечает", "The search service does not answer", ar: "خدمة البحث لا تستجيب", ja: "検索サービスが応答しません", pt: "O serviço de busca não responde", zh: "搜索服务无响应", es: "El servicio de búsqueda no responde", de: "Der Suchdienst antwortet nicht", fr: "Le service de recherche ne répond pas", tr: "Arama hizmeti yanıt vermiyor", tw: "搜尋服務沒有回應", ko: "검색 서비스가 응답하지 않습니다", uk: "Служба пошуку не відповідає", it: "Il servizio di ricerca non risponde"))],
        };
        post(res);
    });
}

pub(crate) unsafe fn apply_results(h: HWND, res: Vec<String>) {
    st(|s| {
        // a content search adds rows under the old ones: the selection must not jump back
        let grown = !s.results.is_empty() && res.starts_with(&s.results);
        s.results = res;
        s.set_stale(false);
        s.recent = false;
        if !grown {
            s.menu = None;
            (s.top, s.sel, s.sel_f) = (0, 0, 0.0);
        }
        s.th = target_height(s);
    });
    start_anim(h);
}

/// Empty query: the files opened most recently.
pub(crate) unsafe fn apply_recent(h: HWND) {
    st(|s| {
        s.results = recent::paths();
        s.recent = !s.results.is_empty();
        s.menu = None;
        s.set_stale(false);
        (s.top, s.sel, s.sel_f) = (0, 0, 0.0);
        s.th = target_height(s);
    });
    start_anim(h);
    check_recent(h);
}

