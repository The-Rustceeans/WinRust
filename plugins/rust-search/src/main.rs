// rs [-d X] <term>...   search file names on NTFS (MFT; needs admin) or ReFS (directory walk) volumes.
// rs [-d X] page:2 <term>...   next 100 filename matches per drive (also accepted by the service).
// rs [-d X] --serve     keep the index in memory (USN journal on NTFS, ReadDirectoryChangesW on ReFS), answer queries over a named pipe.
// `rs text:<phrase> [*.ext] [C:\folder]` searches inside files (needs the server).
// With a server running, `rs <term>` answers in milliseconds; without one it scans the volume itself.
// rs --install / --uninstall   (admin) run the server at every boot as a SYSTEM scheduled task.
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    mem::{size_of, ManuallyDrop},
    os::windows::io::FromRawHandle,
    path::PathBuf,
    ptr,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
mod common;
use common::*;
use winrust_common::content::{self, LIST};
use winrust_common::search::{Exclude, NAMED, NAMED_ALL, NAMED_MAX, REQUEST_MAX, ask_excluding, excludes, is_launchable_ext, parse_excludes, path_tier, strip_app_ext};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES},
    Storage::FileSystem::*,
    System::{IO::DeviceIoControl, Ioctl::*, Pipes::*},
};

mod index;
mod install;
mod links;
mod ntfs;
mod refs;
mod search;
mod watch;
use index::*;
use install::*;
use links::*;
use ntfs::*;
use search::*;

/// Pipe security: only SYSTEM, Administrators and `allow` (a user SID) get access. None = Windows' default for a pipe
/// (full control for SYSTEM, Administrators and the owner; others may read but cannot send a query).
fn pipe_security(allow: Option<&str>) -> Result<Option<SECURITY_ATTRIBUTES>, String> {
    let Some(sid) = allow else { return Ok(None) };
    let sddl: Vec<u16> = format!("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{sid})").encode_utf16().chain([0]).collect();
    let mut sd = ptr::null_mut();
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, ptr::null_mut()) };
    if ok == 0 {
        return Err(winrust_common::tf!("неверный SID для --allow (ошибка {})", "bad --allow SID (error {})", ar: "SID في --allow غير صالح (الخطأ {})", zh: "--allow 指定的 SID 无效（错误 {}）", ja: "--allow の SID が無効です（エラー {}）", pt: "SID inválido em --allow (erro {})", cs: "Neplatný SID pro --allow (chyba {})", de: "Ungültige SID für --allow (Fehler {})", fr: "SID non valide pour --allow (erreur {})", tr: "--allow için geçersiz SID (hata {})", ko: "--allow SID가 잘못되었습니다(오류 {})", tw: "--allow 指定的 SID 無效（錯誤 {}）", uk: "неправильний --allow SID (помилка {})", es: "--allow SID no válido (error {})", it: "SID non valido per --allow (errore {})", unsafe { GetLastError() }));
    }
    // sd is intentionally never freed: it lives as long as the pipe, i.e. the process
    Ok(Some(SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 }))
}

fn start_ntfs_service(drive: char) -> Result<(Arc<Mutex<Shared>>, bool, usize), String> {
    let h = open_volume(drive)?;
    let j = journal(h)?; // read the cursor BEFORE scanning so no change is missed
    // A saved snapshot is only a head start: the journal replays everything that changed since it was written.
    let (idx, usn, loaded) = match load_saved(drive, &j) {
        Some((idx, usn)) => (idx, usn, true),
        None => (scan(drive, h)?, j.NextUsn, false),
    };
    unsafe { CloseHandle(h) };
    let count = idx.len();
    let idx = Arc::new(Mutex::new(Shared { idx, jid: j.UsnJournalID, usn, saved: loaded.then_some(usn) }));
    let sh = idx.clone();
    thread::spawn(move || maintain(drive, sh));
    let sh = idx.clone();
    thread::spawn(move || loop {
        save(drive, &sh);
        thread::sleep(SAVE_EVERY);
    });
    Ok((idx, loaded, count))
}

fn scan_volume(drive: char) -> Result<Index, String> {
    match volume_fs(drive) {
        Ok(Some(VolumeFs::Refs)) => refs::scan_drive(drive),
        Ok(Some(VolumeFs::Ntfs)) | Err(_) => open_volume(drive).and_then(|h| {
            let r = scan(drive, h);
            unsafe { CloseHandle(h) };
            r
        }),
        Ok(None) => Err(refs::unsupported_fs_error(drive)),
    }
}

fn serve(drive: char, allow: Option<String>) -> Result<(), String> {
    let sa = pipe_security(allow.as_deref())?;
    winrust_common::mem::enable_privilege("SeBackupPrivilege"); // `names_of` / ReFS walk also opens files closed to SYSTEM
    let t = Instant::now();
    let (idx, loaded, count) = match volume_fs(drive) {
        Ok(Some(VolumeFs::Refs)) => refs::start_service(drive)?,
        Ok(Some(VolumeFs::Ntfs)) | Err(_) => start_ntfs_service(drive)?,
        Ok(None) => return Err(refs::unsupported_fs_error(drive)),
    };
    eprintln!("{}", if loaded {
        winrust_common::tf!("загружено {} записей за {:?}, канал {}", "loaded {} entries in {:?}, serving {}", zh: "已加载 {} 条记录，用时 {:?}，服务管道 {}", tw: "已載入 {} 筆記錄，耗時 {:?}，服務管道 {}", ja: "{} 件を {:?} で読み込みました。パイプ {}", pt: "{} entradas carregadas em {:?}, canal {}", cs: "Načteno {} položek za {:?}, kanál {}", es: "{} entradas cargadas en {:?}, canal {}", de: "{} Einträge in {:?} geladen, Pipe {}", fr: "{} entrées chargées en {:?}, canal {}", tr: "{} kayıt {:?} içinde yüklendi, kanal {}", ko: "{}개 항목을 {:?} 동안 불러옴, 파이프 {}", uk: "завантажено {} записів за {:?}, канал {}", it: "caricate {} voci in {:?}, servizio attivo per {}", count, t.elapsed(), pipe_name(drive))
    } else {
        winrust_common::tf!("просканировано {} записей за {:?}, канал {}", "scanned {} entries in {:?}, serving {}", zh: "已扫描 {} 条记录，用时 {:?}，服务管道 {}", tw: "已掃描 {} 筆記錄，耗時 {:?}，服務管道 {}", ja: "{} 件を {:?} でスキャンしました。パイプ {}", pt: "{} entradas verificadas em {:?}, canal {}", cs: "Prohledáno {} položek za {:?}, kanál {}", es: "{} entradas examinadas en {:?}, canal {}", de: "{} Einträge in {:?} gescannt, Pipe {}", fr: "{} entrées analysées en {:?}, canal {}", tr: "{} kayıt {:?} içinde tarandı, kanal {}", ko: "{}개 항목을 {:?} 동안 검색함, 파이프 {}", uk: "проскановано {} записів за {:?}, канал {}", it: "analizzate {} voci in {:?}, servizio attivo per {}", count, t.elapsed(), pipe_name(drive))
    });

    let name: Vec<u16> = pipe_name(drive).encode_utf16().chain([0]).collect();
    // the index names every file on the drive, other users' too: it is answered on this PC only, never over the network
    // All instances are made at once and never closed: with the maximum reached, nobody who may write to the pipe (which
    // includes making instances) can add one of their own. Several, so a client that connects and says nothing holds up only one.
    const INSTANCES: u32 = 8;
    let mut pipes = Vec::new();
    for i in 0..INSTANCES {
        let first = if i == 0 { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let pipe = unsafe {
            CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, INSTANCES, 1 << 16, 1 << 16, 0, sa.as_ref().map_or(ptr::null(), |s| s as *const _))
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(winrust_common::tf!("не удалось создать канал (ошибка {}), возможно, сервер уже запущен", "cannot create pipe (error {}); is a server already running?", ar: "تعذر إنشاء الأنبوب (الخطأ {})؛ هل يعمل خادم بالفعل؟", zh: "无法创建管道（错误 {}），服务器是否已在运行？", ja: "パイプを作成できません（エラー {}）。サーバーは既に起動していますか？", pt: "Falha ao criar o canal (erro {}). O servidor já está em execução?", cs: "Nelze vytvořit kanál (chyba {}). Je už server spuštěn?", de: "Pipe konnte nicht erstellt werden (Fehler {}). Läuft der Server bereits?", fr: "Création du canal impossible (erreur {}). Le serveur est-il déjà lancé ?", tr: "Kanal oluşturulamadı (hata {}). Sunucu zaten çalışıyor mu?", ko: "파이프를 만들 수 없습니다(오류 {}). 서버가 이미 실행 중인가요?", tw: "無法建立管道（錯誤 {}）。服務可能已在執行。", uk: "не вдалося створити канал (помилка {}); можливо, сервер уже запущено?", es: "no se puede crear la tubería (error {}); ¿ya hay un servidor en ejecución?", it: "impossibile creare la pipe (errore {}); c'è già un server in esecuzione?", unsafe { GetLastError() }));
        }
        pipes.push(pipe as usize);
    }
    let own = pipes.pop().unwrap_or_default();
    for pipe in pipes {
        let idx = idx.clone();
        thread::spawn(move || answer(pipe as HANDLE, drive, &idx));
    }
    answer(own as HANDLE, drive, &idx)
}

/// One pipe instance: a client at a time, for ever.
fn answer(pipe: HANDLE, drive: char, idx: &Mutex<Shared>) -> ! {
    let watch = watch::Watch::new();
    loop {
        let ok = unsafe { ConnectNamedPipe(pipe, ptr::null_mut()) };
        if ok != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED {
            // ManuallyDrop: the pipe handle is reused for the next client, so File must not close it
            let mut f = ManuallyDrop::new(unsafe { File::from_raw_handle(pipe as _) });
            let mut buf = [0u8; REQUEST_MAX];
            if let Ok(n) = watch.within(watch::REQUEST_TIME, || f.read(&mut buf)) {
                // the typed text, then the client's exclusions, one per line (common/src/search.rs, request)
                let req = String::from_utf8_lossy(&buf[..n]);
                let (q, rest) = req.split_once('\n').unwrap_or((&req, ""));
                let list = q.strip_prefix(LIST);
                let terms = if list.is_some() { vec![] } else { split_terms(q) };
                let rules: Vec<Exclude> = parse_excludes(rest).into_iter().filter(|r| r.drive.is_none_or(|d| d == drive)).collect();
                // a query that panics gets no answer, the pipe goes on to the next one
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match list {
                    Some(l) => Some(list_files(&lock(idx).idx, drive, l, &rules)),
                    None => (!terms.is_empty()).then(|| render(&lock(idx).idx, drive, &terms, &rules)),
                })).ok().flatten();
                if let Some(out) = out {
                    // sync_all is FlushFileBuffers: wait until the client has read the reply
                    let _ = watch.within(watch::REPLY_TIME, || f.write_all(out.as_bytes()).and_then(|_| f.sync_all()));
                }
            }
        }
        unsafe { DisconnectNamedPipe(pipe) };
    }
}

/// rs --bench <term>: scan once, then time the query 5 times (separates query cost from pipe/process overhead).
fn bench(drive: char, args: &[String]) -> Result<(), String> {
    let terms = split_terms(&args.join(" "));
    if terms.is_empty() {
        return Err(winrust_common::t!("использование: rs --bench <запрос>", "usage: rs --bench <term>", ar: "الاستخدام: rs --bench <term>", zh: "用法：rs --bench <关键词>", ja: "使い方: rs --bench <検索語>", pt: "Uso: rs --bench <termo>", cs: "Použití: rs --bench <výraz>", de: "Aufruf: rs --bench <Suchbegriff>", fr: "Utilisation : rs --bench <terme>", tr: "Kullanım: rs --bench <terim>", ko: "사용법: rs --bench <검색어>", tw: "用法：rs --bench <關鍵字>", uk: "використання: rs --bench <term>", es: "uso: rs --bench <term>", it: "uso: rs --bench <termine>").into());
    }
    let idx = scan_volume(drive)?;
    for _ in 0..5 {
        let t = Instant::now();
        let (_, total) = query(&idx, drive, &terms, &[]);
        println!("{}", winrust_common::tf!("запрос {:?} → найдено {total} за {:?}", "query {:?} -> {total} hits in {:?}", ar: "الاستعلام {:?} -> {total} نتيجة في {:?}", zh: "查询 {:?}，找到 {total} 条，用时 {:?}", ja: "検索 {:?}：{total} 件、所要時間 {:?}", pt: "Consulta {:?} → {total} resultados em {:?}", cs: "Dotaz {:?} → {total} výsledků za {:?}", de: "Suche {:?} → {total} Treffer in {:?}", fr: "Recherche {:?} → {total} résultats en {:?}", tr: "Sorgu {:?} → {total} sonuç, süre {:?}", ko: "검색 {:?} → {total}개, 소요 시간 {:?}", tw: "查詢 {:?}，找到 {total} 筆結果，耗時 {:?}", uk: "запит {:?} -> {total} збігів за {:?}", es: "consulta {:?} -> {total} resultados en {:?}", it: "query {:?} -> {total} risultati in {:?}", terms, t.elapsed()));
    }
    Ok(())
}


fn split_terms(s: &str) -> Vec<String> {
    s.split_whitespace().map(|t| t.to_lowercase()).collect()
}

/// The boot task has no console, so stderr would go nowhere: when run from Program Files, send it to serve-<drive>.log there
/// (admin-only writable, unlike ProgramData where a user could plant a link for SYSTEM to follow). Restarted at 1 MB.
fn serve_log(drive: char) {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};
    if !env::current_exe().is_ok_and(|e| e.starts_with(install_dir())) {
        return;
    }
    let p = install_dir().join(format!("serve-{drive}.log"));
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::remove_file(&p);
    }
    let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) else { return };
    unsafe { SetStdHandle(STD_ERROR_HANDLE, f.into_raw_handle() as _) };
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    eprintln!("{}", winrust_common::tf!("[{t}] запуск службы для {drive}:", "[{t}] serve {drive}: start", ar: "[{t}] خدمة {drive}: بدء", zh: "[{t}] 启动 {drive}: 的搜索服务", ja: "[{t}] {drive}: のサービスを開始", pt: "[{t}] Início do serviço de {drive}:", cs: "[{t}] Spouštění služby pro {drive}:", de: "[{t}] Dienst für {drive}: wird gestartet", fr: "[{t}] Démarrage du service pour {drive}:", tr: "[{t}] {drive}: hizmeti başlatılıyor", ko: "[{t}] {drive}: 서비스 시작", tw: "[{t}] 正在啟動 {drive}: 的搜尋服務", uk: "[{t}] serve {drive}: старт", es: "[{t}] serve {drive}: inicio", it: "[{t}] servizio per {drive}: avvio")); // unix seconds, like the launcher's install.log
}

fn main() {
    if winrust_common::extract::serve_filter() {
        return;
    }
    let mut args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let (mut drive, mut explicit) = ('C', None);
    if args.first().map(|a| a == "-d").unwrap_or(false) && args.len() >= 2 {
        drive = args[1].chars().next().unwrap_or('C').to_ascii_uppercase();
        explicit = Some(drive);
        args.drain(..2);
    }
    let cmd = args.first().map(String::as_str);
    if cmd == Some("--serve") {
        serve_log(drive);
    }
    if matches!(cmd, Some("--serve" | "--install" | "--uninstall" | "--bench")) {
        let allow = args.iter().position(|a| a == "--allow").and_then(|i| args.get(i + 1)).cloned();
        let r = match cmd {
            Some("--serve") => serve(drive, allow),
            Some("--install") => install(),
            Some("--bench") => bench(drive, &args[1..]),
            _ => uninstall(),
        };
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let q = args.join(" ");
    if let Some(query) = content::parse(&q) {
        match content::search(&query, || true, |_| ()) {
            Some(paths) => paths.iter().for_each(|p| println!("{p}")),
            None => {
                eprintln!("{}", winrust_common::t!("для поиска по содержимому запустите службу rust-search и обновите её, если она устарела", "searching inside files needs the running rust-search service (update it if it is old)", ar: "يحتاج البحث داخل الملفات إلى خدمة rust-search العاملة (حدّثها إن كانت قديمة)", zh: "搜索文件内容需要运行 rust-search 服务。若版本过旧，请先更新", ja: "ファイル内を検索するには rust-search サービスを起動し、古い場合は更新してください", pt: "A pesquisa no conteúdo requer o serviço rust-search em execução. Atualize-o se for antigo.", cs: "Hledání v obsahu souborů vyžaduje spuštěnou službu rust-search. Starou verzi aktualizujte.", de: "Für die Inhaltssuche muss der Dienst rust-search laufen. Ältere Versionen bitte aktualisieren.", fr: "La recherche dans les fichiers nécessite le service rust-search en cours d’exécution. Mettez-le à jour si nécessaire.", tr: "Dosya içi arama için rust-search hizmetini başlatın. Eskiyse güncelleyin.", ko: "파일 내용 검색에는 실행 중인 rust-search 서비스가 필요합니다. 구버전이면 업데이트하세요.", tw: "搜尋檔案內容需要執行 rust-search 服務。如果版本過舊，請先更新。", uk: "для пошуку всередині файлів потрібна запущена служба rust-search (оновіть її, якщо вона застаріла)", es: "buscar dentro de archivos necesita el servicio rust-search en ejecución (actualízalo si está anticuado)", it: "la ricerca dentro i file richiede il servizio rust-search in esecuzione (aggiornalo se è vecchio)"));
                std::process::exit(1);
            }
        }
        return;
    }
    let terms = split_terms(&q);
    if terms.is_empty() {
        eprintln!("{}", winrust_common::t!("использование: rs [-d X] <запрос>...   |   rs [-d X] --serve", "usage: rs [-d X] <term>...   |   rs [-d X] --serve", ar: "الاستخدام: rs [-d X] <term>...   |   rs [-d X] --serve", zh: "用法：rs [-d X] <关键词>...   |   rs [-d X] --serve", ja: "使い方: rs [-d X] <検索語>...   |   rs [-d X] --serve", pt: "Uso: rs [-d X] <termo>...   |   rs [-d X] --serve", cs: "Použití: rs [-d X] <výraz>...   |   rs [-d X] --serve", de: "Aufruf: rs [-d X] <Suchbegriff>...   |   rs [-d X] --serve", fr: "Utilisation : rs [-d X] <terme>...   |   rs [-d X] --serve", tr: "Kullanım: rs [-d X] <terim>...   |   rs [-d X] --serve", ko: "사용법: rs [-d X] <검색어>...   |   rs [-d X] --serve", tw: "用法：rs [-d X] <關鍵字>...   |   rs [-d X] --serve", uk: "використання: rs [-d X] <term>...   |   rs [-d X] --serve", es: "uso: rs [-d X] <term>...   |   rs [-d X] --serve", it: "uso: rs [-d X] <termine>...   |   rs [-d X] --serve"));
        std::process::exit(2);
    }

    // Ask every drive's service; a missing pipe only means that drive has none (or the user excluded the whole drive).
    let rules = excludes();
    let mut answered = false;
    for d in explicit.map_or_else(drive_letters, |d| vec![d]) {
        match ask_excluding(d, &q, &rules) {
            Some(Ok(out)) => {
                answered = true;
                print!("{out}");
            }
            Some(Err(e)) => {
                eprintln!("{}", winrust_common::tf!("служба для {d}: недоступна: {e}", "cannot reach the {d}: service: {e}", ar: "تعذر الوصول إلى {d}: الخدمة: {e}", zh: "无法连接到 {d}: 的搜索服务：{e}", ja: "{d}: のサービスに接続できません：{e}", pt: "Serviço de {d}: inacessível: {e}", cs: "Služba pro {d}: není dostupná: {e}", de: "Dienst für {d}: nicht erreichbar: {e}", fr: "Service de {d}: inaccessible : {e}", tr: "{d}: hizmetine ulaşılamıyor: {e}", ko: "{d}: 서비스에 연결할 수 없습니다: {e}", tw: "無法連線至 {d}: 的搜尋服務：{e}", uk: "не вдалося зв'язатися зі службою {d}: {e}", es: "no se puede conectar al servicio de {d}: {e}", it: "impossibile raggiungere il servizio di {d}: {e}"));
                std::process::exit(1);
            }
            None => {}
        }
    }
    if answered {
        return;
    }
    // No service anywhere: scan the volume(s) ourselves (NTFS needs an admin shell).
    for d in explicit.map_or_else(fixed_indexed_drives, |d| vec![d]).into_iter().filter(|&d| !rules.iter().any(|r| r.hides_drive(d))) {
        let t = Instant::now();
        let idx = scan_volume(d).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });
        eprintln!("{}", winrust_common::tf!("сервер не запущен, проиндексировано {} записей на {d}: за {:?}", "no server running; indexed {} entries on {d}: in {:?}", ar: "لا يعمل خادم؛ فُهرس {} إدخال على {d}: في {:?}", zh: "服务器未运行，已为 {d}: 的 {} 个项目建立索引，用时 {:?}", ja: "サーバーが未起動のため、{d}: の {} 件を索引に登録しました（{:?}）", pt: "Servidor inativo, {} entradas indexadas em {d}: em {:?}", cs: "Server neběží, indexováno {} položek na {d}: za {:?}", de: "Server inaktiv, {} Einträge auf {d}: in {:?} indiziert", fr: "Serveur arrêté, {} entrées indexées sur {d}: en {:?}", tr: "Sunucu çalışmıyor, {d}: üzerinde {} kayıt dizine eklendi, süre {:?}", ko: "서버가 실행 중이 아닙니다. {d}: 항목 {}개 색인 완료, 소요 시간 {:?}", tw: "搜尋服務未啟動，已為 {d}: 的 {} 個項目建立索引，耗時 {:?}", uk: "сервер не запущено; проіндексовано {} записів на {d}: за {:?}", es: "no hay servidor en ejecución; se indexaron {} entradas en {d}: en {:?}", it: "nessun server in esecuzione; indicizzate {} voci su {d}: in {:?}", idx.len(), t.elapsed()));
        let rules: Vec<Exclude> = rules.iter().filter(|r| r.drive.is_none_or(|x| x == d)).cloned().collect();
        print!("{}", render(&idx, d, &terms, &rules));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Index {
        let mut idx = Index::new();
        idx.insert(5, 0, "Users"); // parent 0 is not in the index = volume root
        idx.insert(6, 5, "Docs");
        idx.insert(7, 6, "Report Final.TXT");
        idx.insert(8, 6, "report");
        idx.insert(10, 0, "WinSxS");
        idx.insert(11, 10, "hosts");
        idx.insert(12, 6, "hosts"); // longer path than the WinSxS one, but must still win
        idx
    }

    #[test]
    fn the_journal_is_waited_for_only_at_its_end() {
        assert!(caught_up(5000, 5200, 65536));
        assert!(!caught_up(5000, 5000 + 65536, 65536)); // a full buffer: more is there already
    }

    #[test]
    fn frn_sequence_bits_are_ignored_and_delete_rename_work() {
        let mut idx = sample();
        idx.insert((3 << 48) | 13, (9 << 48) | 6, "new.txt"); // real FRNs carry a sequence number up top
        assert_eq!(full_path(&idx, 'C', 13), "C:\\Users\\Docs\\new.txt");
        idx.insert(13, 6, "renamed.txt");
        idx.remove((3 << 48) | 7);
        assert_eq!(full_path(&idx, 'C', 13), "C:\\Users\\Docs\\renamed.txt");
        assert_eq!(query(&idx, 'C', &["report".into()], &[]).1, 1); // "Report Final.TXT" is gone
        assert_eq!(idx.len(), 7);
    }

    #[test]
    fn saving_does_not_hold_index_lock_or_lose_journal_changes() {
        let sh = Mutex::new(Shared { idx: sample(), jid: 42, usn: 100, saved: None });
        save_with(&sh, |bytes| {
            let (_, jid, usn) = Index::read_from(bytes).unwrap();
            assert_eq!((jid, usn), (42, 100));
            let mut g = sh.try_lock().expect("queries must run during disk I/O");
            g.usn += SAVE_STEP;
            Ok(())
        }).unwrap();
        assert_eq!(sh.lock().unwrap().saved, Some(100));
        assert!(save_with(&sh, |_| Err(io::Error::other("disk full"))).is_err());
        assert_eq!(sh.lock().unwrap().saved, None);
        save_with(&sh, |bytes| {
            assert_eq!(Index::read_from(bytes).unwrap().2, 100 + SAVE_STEP);
            Ok(())
        }).unwrap();
        sh.lock().unwrap().usn += SAVE_STEP - 1;
        save_with(&sh, |_| panic!("written again before the journal moved far enough")).unwrap();
    }

    #[test]
    fn the_index_answers_on_after_a_panic_under_its_lock() {
        let sh = Mutex::new(Shared { idx: sample(), jid: 42, usn: 100, saved: Some(i64::MAX) });
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _g = lock(&sh);
            panic!("a bad record");
        })).is_err());
        assert_eq!(query(&lock(&sh).idx, 'C', &["report".into()], &[]).1, 2);
        save_with(&sh, |_| panic!("a half changed index was written to disk")).unwrap();
    }

    #[test]
    fn non_ascii_terms_match_only_possible_names() {
        for name in ["", "ReadMe.TXT", "公司報表A.TXT", "ÄPFEL.txt", "ß", "abé", "測試🍎"] {
            for q in ["報表a", "🍎", "äpfel", "a", "", "txt", "é"] {
                assert_eq!(contains_ci(name, q), name.to_lowercase().contains(q));
            }
        }
    }

    fn snapshot(idx: &Index) -> Vec<u8> {
        let mut b = Vec::new();
        idx.write_to(&mut b, 42, 1000).unwrap();
        b
    }

    #[test]
    fn snapshot_roundtrips_including_garbage_and_deletes() {
        let mut idx = sample();
        idx.insert(13, 6, "old name");
        idx.insert(13, 6, "new name"); // leaves garbage in the arena
        idx.remove(7);
        let (back, jid, usn) = Index::read_from(&snapshot(&idx)).unwrap();
        assert_eq!((jid, usn, back.len(), back.garbage), (42, 1000, idx.len(), idx.garbage));
        assert_eq!(full_path(&back, 'C', 13), "C:\\Users\\Docs\\new name");
        assert_eq!(query(&back, 'C', &["report".into()], &[]).1, 1); // record 7 stays deleted
    }

    #[test]
    fn corrupt_snapshots_are_rejected_not_trusted() {
        let good = snapshot(&sample());
        assert!(Index::read_from(&good).is_some());
        assert!(Index::read_from(&good[..good.len() - 1]).is_none(), "truncated");
        assert!(Index::read_from(&[good.clone(), vec![0]].concat()).is_none(), "trailing bytes");
        let mut bad_magic = good.clone();
        bad_magic[0] ^= 0xff;
        assert!(Index::read_from(&bad_magic).is_none(), "magic");
        let mut bad_utf8 = good.clone();
        *bad_utf8.last_mut().unwrap() = 0xff; // last byte of the arena: not valid UTF-8 (read back unchecked otherwise)
        assert!(Index::read_from(&bad_utf8).is_none(), "utf-8");
        let mut bad_count = good.clone();
        bad_count[8 + 4 * 8] ^= 1; // the `live` counter no longer matches the slots
        assert!(Index::read_from(&bad_count).is_none(), "live count");
        assert!(Index::read_from(&[]).is_none());
    }

    #[test]
    fn start_menu_shortcuts_come_first() {
        let mut idx = sample();
        idx.insert(30, 0, "ProgramData");
        idx.insert(31, 30, "Start Menu");
        idx.insert(32, 31, "Programs");
        idx.insert(33, 32, "My Editor.lnk");
        idx.insert(34, 6, "editor"); // exact name match, but not an app shortcut
        idx.insert(35, 6, "My Editor.lnk"); // .lnk outside the Start Menu (not Recent): second tier, after the apps
        let (p, _) = query(&idx, 'C', &["editor".into()], &[]);
        assert_eq!(p[0], "C:\\ProgramData\\Start Menu\\Programs\\My Editor.lnk");
        assert!(p[1].ends_with("My Editor.lnk") && !p[1].contains("Start Menu"), "other shortcuts come right after the apps");
        assert_eq!(p[2], "C:\\Users\\Docs\\editor");
    }

    #[test]
    fn contains_ci_handles_ascii_and_unicode() {
        assert!(contains_ci("Report Final.TXT", "final"));
        assert!(!contains_ci("abc", "abcd"));
        assert!(contains_ci("ÄPFEL.txt", "äpfel")); // non-ASCII falls back to to_lowercase
        assert!(contains_ci("anything", ""));
    }

    #[test]
    fn leading_star_matches_a_name_suffix() {
        assert!(term_matches("report123", "*123"));
        assert!(!term_matches("report123.xls", "*123"));
        assert!(term_matches("report123.xls", "123"));
        assert!(term_matches("RÉSUMÉ", "*mé"));
        assert!(!term_matches("report123", "*"));
        assert!(term_matches("Song.MP3", "*.mp3"));
        assert!(!term_matches("song.mp3.txt", "*.mp3"));
        assert!(!term_matches("a", "*.mp3"));
        assert!(term_matches("my.mp3.bak", ".mp3"));
    }

    // cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_query_over_1_5m_names() {
        let mut idx = Index::new();
        for i in 1..1_500_000u64 {
            idx.insert(i, 5, &format!("Some_File_Name_{i}.dat"));
        }
        let t = std::time::Instant::now();
        let (_, total) = query(&idx, 'C', &["name_77".into()], &[]);
        eprintln!("query over {} names: {:?}, {total} hits", idx.len(), t.elapsed());
    }

    // cargo test --release bench_exclusions -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_exclusions_over_1_5m_names_six_folders_deep() {
        let mut idx = Index::new();
        for (i, n) in ["Users", "Alice", "src", "app", "node_modules", "pkg"].iter().enumerate() {
            idx.insert(10 + i as u64, if i == 0 { 0 } else { 9 + i as u64 }, n);
        }
        for i in 100..1_500_000u64 {
            idx.insert(i, 15, &format!("Some_File_Name_{i}.dat"));
        }
        // none of them matches: the worst case, every hit is walked up to the root and kept
        let rules = parse_excludes("C:\\Temp\nbuild\n.git\nAppData\\Local\\Temp");
        for terms in [["name_77".to_string()], ["file".to_string()]] {
            let t = Instant::now();
            let (_, all) = query(&idx, 'C', &terms, &[]);
            let plain = t.elapsed();
            let t = Instant::now();
            let (_, left) = query(&idx, 'C', &terms, &rules);
            eprintln!("{terms:?}: {all} hits in {plain:?}; with 4 exclusions {left} hits in {:?}", t.elapsed());
        }
    }

    #[test]
    #[ignore]
    fn bench_snapshot_of_1_5m_names() {
        let mut idx = Index::new();
        for i in 1..1_500_000u64 {
            idx.insert(i, 5, &format!("Some_File_Name_{i}.dat"));
        }
        let (t, b) = (Instant::now(), snapshot(&idx));
        let w = t.elapsed();
        let t = Instant::now();
        assert!(Index::read_from(&b).is_some());
        eprintln!("snapshot {} MB: write {w:?}, load+validate {:?}", b.len() >> 20, t.elapsed());
    }

    #[test]
    fn compaction_keeps_live_names() {
        let mut idx = sample();
        let big = "x".repeat(1000);
        for _ in 0..9000 {
            idx.insert(20, 6, &big); // each rewrite orphans 1000 bytes -> triggers compact() past 8 MB
        }
        assert!(idx.arena.len() < 4 << 20, "arena was not compacted: {}", idx.arena.len());
        assert_eq!(idx.get(20).unwrap().1, big);
        assert_eq!(full_path(&idx, 'C', 12), "C:\\Users\\Docs\\hosts");
    }

    #[test]
    fn os_component_stores_rank_last_within_a_tie() {
        let (p, total) = query(&sample(), 'C', &["hosts".into()], &[]);
        assert_eq!(total, 2);
        assert_eq!(p, vec!["C:\\Users\\Docs\\hosts", "C:\\WinSxS\\hosts"]);
    }

    #[test]
    fn exe_files_rank_first() {
        let mut idx = sample();
        idx.insert(20, 6, "tool.txt");
        idx.insert(21, 0, "tooling.exe"); // longer name and path than tool.txt, must still be first
        let (p, _) = query(&idx, 'C', &["tool".into()], &[]);
        assert_eq!(p[0], "C:\\tooling.exe");
    }

    #[test]
    fn url_and_bat_files_survive_caps_and_outrank_folders() {
        let mut idx = Index::new();
        idx.insert(1, 0, "Users");
        idx.insert(2, 1, "Desktop");
        idx.insert(6000, 2, "Marvel Rivals.url");
        idx.insert(6001, 2, "Grammar Correct.bat");
        idx.insert(6002, 2, "grammar.cmd");
        for i in 0..1050u64 {
            idx.insert(10 + i, 0, &format!("d{i}"));
            idx.insert(2000 + i, 10 + i, "grammar");
            idx.insert(4000 + i, 10 + i, "Marvel Rivals");
        }
        let (p, _) = query(&idx, 'C', &["grammar".into()], &[]);
        assert_eq!(p[0], "C:\\Users\\Desktop\\grammar.cmd");
        assert_eq!(p[1], "C:\\Users\\Desktop\\Grammar Correct.bat");
        let (p, _) = query(&idx, 'C', &["marvel".into(), "rivals".into()], &[]);
        assert_eq!(p[0], "C:\\Users\\Desktop\\Marvel Rivals.url");
    }

    #[test]
    fn content_search_lists_files_under_the_folder_by_extension() {
        let out = list_files(&sample(), 'C', "c:\\users\u{2}txt", &[]);
        assert_eq!(out, "\u{2}ok\nC:\\Users\\Docs\\Report Final.TXT");
        assert_eq!(list_files(&sample(), 'C', "C:\\WinSxS\u{2}txt", &[]), "\u{2}ok\n");
    }

    #[test]
    fn names_are_listed_below_one_folder_only() {
        let ask = |request: &str, rules: &str| {
            let mut lines: Vec<String> = list_files(&sample(), 'C', request, &parse_excludes(rules)).lines().map(String::from).collect();
            if !lines.is_empty() { assert_eq!(lines.remove(0), "\u{2}named"); }
            lines
        };
        assert_eq!(ask("c:\\users\u{2}\u{2}report f", ""), [r"C:\Users\Docs\Report Final.TXT"]);
        assert_eq!(ask("C:\\USERS\\docs\\\u{2}\u{2}hosts", ""), [r"C:\Users\Docs\hosts"]);
        assert!(ask("C:\\Users\\Docs\u{2}\u{2}docs", "").is_empty(), "the folder itself is not inside it");
        assert!(ask("C:\\Use\u{2}\u{2}hosts", "").is_empty());
        assert_eq!(ask("C:\\\u{2}\u{2}hosts", "\\WinSxS"), [r"C:\Users\Docs\hosts"]);
        assert_eq!(list_files(&sample(), 'C', "C:\\\u{2}\u{2}", &[]), "");
        let mut many = sample();
        for i in 0..=NAMED_MAX as u64 { many.insert(100 + i, 6, &format!("many{i}")); }
        assert_eq!(list_files(&many, 'C', "C:\\Users\u{2}\u{2}many", &[]), "", "the client walks the folder then");
    }

    #[test]
    fn resolves_paths() {
        assert_eq!(full_path(&sample(), 'C', 7), "C:\\Users\\Docs\\Report Final.TXT");
    }

    #[test]
    fn ranks_exact_then_prefix_and_requires_all_terms() {
        let idx = sample();
        let (p, total) = query(&idx, 'C', &["report".into()], &[]);
        assert_eq!(total, 2);
        assert_eq!(p[0], "C:\\Users\\Docs\\report");
        assert_eq!(p[1], "C:\\Users\\Docs\\Report Final.TXT");
        assert_eq!(query(&idx, 'C', &["report".into(), "txt".into()], &[]).1, 1);
        assert_eq!(query(&idx, 'C', &["nope".into()], &[]).1, 0);
    }

    #[test]
    fn rebuild_backoff_grows_and_resets_after_stable_run() {
        let b = next_backoff(15, Duration::from_secs(2));
        assert_eq!(b, 30);
        let b = next_backoff(b, Duration::from_secs(5));
        assert_eq!(b, 60);
        let b = next_backoff(b, Duration::from_secs(5));
        assert_eq!(b, 120);
        let b = next_backoff(b, Duration::from_secs(5));
        assert_eq!(b, 120);
        assert_eq!(next_backoff(b, Duration::from_secs(60)), 15);
    }

    #[test]
    fn filename_pages_reach_every_match_across_candidate_blocks() {
        let mut idx = sample();
        for i in 0..3939 {
            idx.insert(100 + i, 6, &format!("photo-{i:04}.jpg"));
        }
        let search = |q: &str| render(&idx, 'C', &split_terms(q), &[]);
        let first = search("photo *.jpg");
        assert_eq!(first, search("page:1 photo *.jpg"));
        assert!(first.ends_with("... 3839 more (page:2)\n"));
        let mut all = std::collections::HashSet::new();
        for page in 1..=40 {
            let reply = search(&format!("page:{page} photo *.jpg"));
            let paths: Vec<_> = reply.lines().filter(|l| !l.starts_with("... ")).collect();
            assert_eq!(paths.len(), if page == 40 { 39 } else { SHOW });
            for path in paths { assert!(all.insert(path.to_string()), "{path} listed twice"); }
        }
        assert_eq!(all.len(), 3939);
        assert!(search("page:41 photo").is_empty());
        assert_eq!(search("page:11 photo"), search("page:11 photo"));
    }

    #[test]
    fn pages_validate_offsets_and_exclude_before_counting() {
        let mut idx = sample();
        idx.insert(40, 0, "Tmp");
        for i in 0..202 {
            idx.insert(100 + i, if i % 2 == 0 { 40 } else { 6 }, &format!("photo-{i}.jpg"));
        }
        let search = |q: &str| render(&idx, 'C', &split_terms(q), &parse_excludes(r"C:\Tmp"));
        for bad in ["page:0 photo", "page:-1 photo", "page:no photo", "page:2", "page:18446744073709551615 photo"] {
            assert!(search(bad).is_empty());
        }
        let second = search("PAGE:2 photo");
        assert_eq!(second.lines().count(), 1);
        assert!(second.starts_with(r"C:\Users\Docs\photo-"));
        assert!(search("page:3 photo").is_empty());
    }

    #[test]
    fn excluded_folders_are_not_hits_and_cannot_crowd_out_the_rest() {
        let mut idx = sample();
        idx.insert(40, 0, "Tmp");
        for i in 0..150u64 {
            idx.insert(100 + i, 40, &format!("r{i}.json")); // C:\Tmp\r0.json: shorter than any real hit, so it fills the rows
        }
        idx.insert(41, 6, "real.json");
        let json = [".json".to_string()];
        let (p, total) = query(&idx, 'C', &json, &[]);
        assert_eq!((total, p.len()), (151, SHOW));
        assert!(!p.iter().any(|p| p.ends_with("real.json")), "without exclusions the folder takes every row");

        let (p, total) = query(&idx, 'C', &json, &parse_excludes(r"C:\Tmp"));
        assert_eq!((total, p), (1, vec![r"C:\Users\Docs\real.json".to_string()]));
        assert_eq!(query(&idx, 'C', &["tmp".into()], &parse_excludes(r"c:\tmp")).1, 0, "the folder itself");
        assert_eq!(query(&idx, 'C', &json, &parse_excludes(r"D:\Tmp")).1, 151, "another drive's folder");
        assert_eq!(query(&idx, 'C', &json, &parse_excludes("tmp")).1, 1, "a name without a drive: anywhere");
        assert_eq!(query(&idx, 'C', &["report".into()], &parse_excludes(r"Users\Docs")).1, 0);
        assert!(excluded(&idx, 'C', 7, &parse_excludes("docs")) && !excluded(&idx, 'C', 11, &parse_excludes("docs")));
    }

    #[test]
    fn reinstall_keeps_disabled_drive_tasks_off() {
        let s = task_script(&['C', 'W'], r"C:\Program Files\rs-search\rs.exe", "S-1-5-21-1-2-3-1001");
        let (off, reg) = (s.find("$off = ").unwrap(), s.find("Register-ScheduledTask").unwrap());
        assert!(off < reg, "the disabled tasks are read before they are replaced");
        assert!(s[..reg].contains("Where-Object State -eq 'Disabled'"));
        assert!(s.contains("foreach ($d in 'C','W')"));
        assert!(s[reg..].contains("if ($off -contains $n) { Disable-ScheduledTask -TaskName $n"), "{s}");
        assert!(s.contains(r#"-Execute 'C:\Program Files\rs-search\rs.exe' -Argument "-d $d --serve --allow S-1-5-21-1-2-3-1001""#), "{s}");
    }
}
