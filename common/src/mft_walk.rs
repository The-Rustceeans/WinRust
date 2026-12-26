// Directory-walk fallback for ReFS, FAT, exFAT and other file systems without an MFT.
use std::{collections::HashMap, mem::size_of, ptr, sync::{Condvar, Mutex, atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering}}, thread};
use crate::{mft::{fits_extended_path, path_string, IssueKind, Rec, ScanIssue, ScanResult, Volume, ROOT}, tf};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::DeviceIoControl, Ioctl::*}};

// 64 KiB is 16 pages: enough for ordinary directories to come back in one call, yet small enough to stay in L2 with the
// parsed records (256 KiB+ loses time in copies and cache pressure). Every worker owns one buffer, so memory is N * 64 KiB.
// Measurements (4 TB ReFS NVMe, ~390k entries, release) confirmed 64 KiB was fastest at 8 threads.
pub(crate) const WALK_BUF: usize = 64 << 10;
pub(crate) const WALK_ID_BLOCK: u32 = 4096;

/// Asks Windows whether the volume's device reports a seek penalty (spinning disk).
pub(crate) fn drive_seeks(drive: char) -> Result<bool, u32> {
    let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain([0]).collect();
    let h = unsafe { CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut()) };
    if h == INVALID_HANDLE_VALUE { return Err(unsafe { GetLastError() }); }
    let h = Volume(h);
    let query = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
    let mut out: DEVICE_SEEK_PENALTY_DESCRIPTOR = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let ok = unsafe { DeviceIoControl(h.0, IOCTL_STORAGE_QUERY_PROPERTY, &query as *const _ as _, size_of::<STORAGE_PROPERTY_QUERY>() as u32, &mut out as *mut _ as _, size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32, &mut n, ptr::null_mut()) };
    if ok == 0 { return Err(unsafe { GetLastError() }); }
    if (n as usize) < size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() { return Err(ERROR_INVALID_DATA); }
    Ok(out.IncursSeekPenalty)
}

// Directory enumeration is synchronous kernel I/O plus light user-mode parsing: one worker per logical CPU overlaps
// the waits, while the cap leaves cores for the window and flattens out on larger machines. A seek-penalty disk has
// one physical head; concurrent directory walks interleave reads and add seeks, so keep a single worker there.
// Unsupported property queries (ERROR_INVALID_FUNCTION / ERROR_NOT_SUPPORTED) use a conservative two-worker default
// without a warning; other query failures (for example ERROR_GEN_FAILURE on some virtual disks) are reported.
pub(crate) fn walk_threads(available: usize, seeks: Option<bool>) -> usize {
    match seeks {
        Some(true) => 1,
        Some(false) => available.clamp(1, 8),
        None => available.clamp(1, 2),
    }
}

pub(crate) fn device_query_warning(drive: char, code: u32) -> Option<ScanIssue> {
    if code == ERROR_INVALID_FUNCTION || code == ERROR_NOT_SUPPORTED { return None; }
    Some(ScanIssue { path: format!("{drive}:\\"), kind: IssueKind::DeviceQuery, code })
}

fn scan_threads(drive: char) -> (usize, Option<ScanIssue>) {
    let available = thread::available_parallelism().map_or(4, |n| n.get());
    match drive_seeks(drive) {
        Ok(seeks) => (walk_threads(available, Some(seeks)), None),
        Err(code) => (walk_threads(available, None), device_query_warning(drive, code)),
    }
}

struct Jobs {
    queue: Mutex<Vec<(u32, Vec<u16>)>>,
    ready: Condvar,
    active: AtomicUsize,
    next_id: AtomicU32,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
}

fn stop_with(jobs: &Jobs, message: String) {
    {
        let mut e = jobs.error.lock().unwrap_or_else(|e| e.into_inner());
        if e.is_none() { *e = Some(message); }
    }
    jobs.stop.store(true, Ordering::Relaxed);
    jobs.ready.notify_all();
}

enum ReadError { Os(u32), TooMany, Stopped }

/// Reads one directory into `recs` and queues its subdirectories. Root read failures are fatal; other directories are
/// recorded as issues and skipped.
pub(crate) fn next_walk_id(next: &mut u32, end: &mut u32, counter: &AtomicU32) -> Option<u32> {
    if *next == *end {
        let start = loop {
            let c = counter.load(Ordering::Relaxed);
            let n = c.checked_add(WALK_ID_BLOCK)?;
            if counter.compare_exchange_weak(c, n, Ordering::Relaxed, Ordering::Relaxed).is_ok() { break c; }
        };
        *next = start;
        *end = start + WALK_ID_BLOCK;
    }
    let id = *next;
    *next += 1;
    Some(id)
}

fn read_entries(jobs: &Jobs, h: HANDLE, buf: &mut [u64], dir: u32, path: &[u16], recs: &mut Vec<(u32, Rec)>, children: &mut Vec<(u32, Vec<u16>)>, issues: &mut Vec<ScanIssue>, next: &mut u32, end: &mut u32) -> Result<(), ReadError> {
    let field = std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
    // Vec<u64> keeps the buffer 8-byte aligned for FILE_ID_BOTH_DIR_INFO; a Vec<u8> is only 1-byte aligned.
    let buf_len = buf.len() * 8;
    let buf_ptr = buf.as_mut_ptr() as *mut u8;
    loop {
        if jobs.stop.load(Ordering::Relaxed) { return Err(ReadError::Stopped); }
        let ok = unsafe { GetFileInformationByHandleEx(h, FileIdBothDirectoryInfo, buf_ptr as _, buf_len as u32) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NO_MORE_FILES { return Ok(()); }
            if dir == ROOT { return Err(ReadError::Os(err)); }
            issues.push(ScanIssue { path: path_string(path), kind: IssueKind::List, code: err });
            return Ok(());
        }
        let base = buf.as_ptr() as *const u8;
        let mut off = 0usize;
        let mut invalid = false;
        while let Some(entry_end) = off.checked_add(field) {
            if entry_end > buf_len || entry_end % 2 != 0 { invalid = true; break; }
            let p = unsafe { base.add(off) };
            let next_off = unsafe { ptr::read_unaligned(p.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, NextEntryOffset)) as *const u32) } as usize;
            let attrs = unsafe { ptr::read_unaligned(p.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileAttributes)) as *const u32) };
            let name_bytes = unsafe { ptr::read_unaligned(p.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength)) as *const u32) };
            if name_bytes == 0 || name_bytes % 2 != 0 { invalid = true; break; }
            let name_len = name_bytes as usize / 2;
            let Some(name_end) = entry_end.checked_add(name_len * 2) else { invalid = true; break };
            if name_end > buf_len { invalid = true; break; }
            let units = unsafe { std::slice::from_raw_parts(base.add(entry_end) as *const u16, name_len) };
            if next_off != 0 && (next_off > buf_len - off || next_off < field + name_bytes as usize) { invalid = true; break; }
            let dot = units == [b'.' as u16];
            let dotdot = units == [b'.' as u16, b'.' as u16];
            if !dot && !dotdot {
                let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
                let reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
                // Folders carry no data of their own (same as the MFT reader); links are listed but not followed.
                let (alloc, logical) = if is_dir || reparse { (0, 0) } else {
                    let alloc = unsafe { ptr::read_unaligned(p.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, AllocationSize)) as *const i64) };
                    let logical = unsafe { ptr::read_unaligned(p.add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, EndOfFile)) as *const i64) };
                    (alloc.max(0) as u64, logical.max(0) as u64)
                };
                let Some(id) = next_walk_id(next, end, &jobs.next_id) else { return Err(ReadError::TooMany); };
                recs.push((id, Rec { parent: dir, name: String::from_utf16_lossy(units), dir: is_dir, alloc, logical }));
                if is_dir && !reparse {
                    let mut child = Vec::with_capacity(path.len() + 1 + name_len + 1);
                    child.extend_from_slice(&path[..path.len() - 1]); // drop the path's NUL
                    if child.last() != Some(&(b'\\' as u16)) { child.push(b'\\' as u16); }
                    child.extend_from_slice(units);
                    child.push(0);
                    if fits_extended_path(&child) {
                        children.push((id, child));
                    } else {
                        issues.push(ScanIssue { path: path_string(&child), kind: IssueKind::PathTooLong, code: ERROR_FILENAME_EXCED_RANGE });
                    }
                }
            }
            if next_off == 0 { break; }
            off += next_off;
        }
        if invalid {
            issues.push(ScanIssue { path: path_string(path), kind: IssueKind::InvalidEntry, code: ERROR_INVALID_DATA });
            return Ok(());
        }
    }
}

fn walk_worker(jobs: &Jobs, label: &str, buf_size: usize) -> (Vec<(u32, Rec)>, Vec<ScanIssue>) {
    let mut buf = vec![0u64; buf_size.div_ceil(8)];
    let mut recs = vec![];
    let mut children = vec![];
    let mut issues = vec![];
    let (mut next, mut end) = (0u32, 0u32);
    loop {
        let task = {
            let mut q = jobs.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if jobs.stop.load(Ordering::Relaxed) { break None; }
                if let Some(t) = q.pop() {
                    jobs.active.fetch_add(1, Ordering::Relaxed);
                    break Some(t);
                }
                if jobs.active.load(Ordering::Relaxed) == 0 { break None; }
                q = jobs.ready.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        let Some((dir, path)) = task else { break };
        children.clear();
        let h = unsafe { CreateFileW(path.as_ptr(), FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, ptr::null_mut()) };
        if h == INVALID_HANDLE_VALUE {
            let err = unsafe { GetLastError() };
            if dir == ROOT {
                stop_with(jobs, tf!("не удалось открыть папку {0} (нужны права администратора), код {1}", "cannot open folder {0} (run as administrator), error {1}", ar: "تعذر فتح المجلد {0} (شغّل كمسؤول)، الخطأ {1}", ja: "フォルダー {0} を開けません (管理者として実行してください)、エラー {1}", pt: "não foi possível abrir a pasta {0} (execute como administrador), erro {1}", zh: "无法打开文件夹 {0}（请以管理员身份运行），错误 {1}", cs: "nelze otevřít složku {0} (spusťte jako správce), chyba {1}", es: "no se puede abrir la carpeta {0} (ejecuta como administrador), error {1}", de: "Ordner {0} kann nicht geöffnet werden (als Administrator ausführen), Fehler {1}", fr: "Impossible d’ouvrir le dossier {0} (exécutez en tant qu’administrateur), erreur {1}", tr: "{0} klasörü açılamadı (yönetici olarak aç), hata {1}", tw: "無法開啟資料夾 {0}（請以系統管理員身分執行），錯誤 {1}", ko: "폴더 {0}을(를) 열 수 없습니다(관리자 권한으로 실행하세요). 오류 {1}", uk: "не вдалося відкрити папку {0} (потрібні права адміністратора), код {1}", pl: "nie można otworzyć folderu {0} (uruchom jako administrator), błąd {1}", label, err));
            } else {
                issues.push(ScanIssue { path: path_string(&path), kind: IssueKind::Open, code: err });
            }
        } else {
            let h = Volume(h);
            match read_entries(jobs, h.0, &mut buf, dir, &path, &mut recs, &mut children, &mut issues, &mut next, &mut end) {
                Ok(()) => {}
                Err(ReadError::Os(err)) => {
                    if dir == ROOT {
                        stop_with(jobs, tf!("не удалось прочитать папку {0} (код {1})", "cannot list folder {0} (error {1})", ar: "تعذر سرد المجلد {0} (الخطأ {1})", ja: "フォルダー {0} を列挙できません (エラー {1})", pt: "não foi possível listar a pasta {0} (erro {1})", zh: "无法列出文件夹 {0}（错误 {1}）", cs: "nelze vypsat složku {0} (chyba {1})", es: "no se puede listar la carpeta {0} (error {1})", de: "Ordner {0} kann nicht aufgelistet werden (Fehler {1})", fr: "Impossible de lister le dossier {0} (erreur {1})", tr: "{0} klasörü listelenemedi (hata {1})", tw: "無法列出資料夾 {0}（錯誤 {1}）", ko: "폴더 {0}의 내용을 나열할 수 없습니다(오류 {1})", uk: "не вдалося прочитати папку {0} (код {1})", pl: "nie można wyświetlić zawartości folderu {0} (błąd {1})", label, err));
                    } else {
                        issues.push(ScanIssue { path: path_string(&path), kind: IssueKind::List, code: err });
                    }
                }
                Err(ReadError::TooMany) => stop_with(jobs, tf!("слишком много файлов или папок для сканирования (предел {0} записей)", "too many files or folders to scan (limit {0} records)", ar: "عدد كبير جدًا من الملفات أو المجلدات للفحص (الحد {0} سجلًا)", ja: "ファイルまたはフォルダーが多すぎます (上限 {0} レコード)", pt: "Arquivos ou pastas demais para examinar (limite de {0} registros)", zh: "文件和文件夹过多，无法扫描（上限 {0} 条记录）", cs: "příliš mnoho souborů nebo složek ke skenování (limit {0} záznamů)", es: "Demasiados archivos o carpetas para analizar (límite de {0} registros)", de: "Zu viele Dateien oder Ordner zum Durchsuchen (Grenze {0} Einträge)", fr: "Trop de fichiers ou de dossiers à analyser (limite de {0} entrées)", tr: "Taranamayacak kadar çok dosya veya klasör (sınır {0} kayıt)", tw: "檔案或資料夾過多，無法掃描（上限 {0} 筆記錄）", ko: "스캔할 파일이나 폴더가 너무 많습니다(최대 {0}개 레코드)", uk: "занадто багато файлів або папок для сканування (межа {0} записів)", pl: "zbyt wiele plików lub folderów do przeskanowania (limit: {0} rekordów)", u32::MAX)),
                Err(ReadError::Stopped) => {}
            }
        }
        let stop = jobs.stop.load(Ordering::Relaxed);
        let wake = {
            let mut q = jobs.queue.lock().unwrap_or_else(|e| e.into_inner());
            if stop { children.clear(); }
            let pushed = !children.is_empty();
            if pushed { q.extend(children.drain(..)); }
            jobs.active.fetch_sub(1, Ordering::Relaxed);
            pushed || stop || (q.is_empty() && jobs.active.load(Ordering::Relaxed) == 0)
        };
        if wake { jobs.ready.notify_all(); }
    }
    (recs, issues)
}

pub(crate) fn walk_dir(root_path: Vec<u16>, label: &str, buf_size: usize, threads: usize) -> Result<ScanResult, String> {
    let jobs = Jobs {
        queue: Mutex::new(vec![(ROOT, root_path)]),
        ready: Condvar::new(),
        active: AtomicUsize::new(0),
        next_id: AtomicU32::new(16),
        error: Mutex::new(None),
        stop: AtomicBool::new(false),
    };
    let threads = threads.max(1);
    let max_buf = (u32::MAX as usize) & !7;
    let buf_size = buf_size.clamp(1024, max_buf).div_ceil(8) * 8;
    let (mut all, mut issues, mut spawn_error, mut worker_failed) = (vec![], vec![], None, false);
    thread::scope(|s| {
        let mut handles = vec![];
        for _ in 0..threads {
            match thread::Builder::new().name("winrust-walk".into()).spawn_scoped(s, || walk_worker(&jobs, label, buf_size)) {
                Ok(h) => handles.push(h),
                Err(e) => {
                    if spawn_error.is_none() { spawn_error = Some(e.raw_os_error().unwrap_or(0) as u32); }
                    break;
                }
            }
        }
        if handles.is_empty() {
            let (r, mut i) = walk_worker(&jobs, label, buf_size);
            all.extend(r);
            issues.append(&mut i);
        } else {
            for h in handles {
                match h.join() {
                    Ok((r, mut i)) => { all.extend(r); issues.append(&mut i); }
                    Err(_) => { worker_failed = true; }
                }
            }
        }
    });
    if let Some(e) = jobs.error.lock().unwrap_or_else(|e| e.into_inner()).take() { return Err(e); }
    if let Some(code) = spawn_error { issues.push(ScanIssue { path: String::new(), kind: IssueKind::WorkerStart, code }); }
    if worker_failed { return Err(tf!("поток сканирования неожиданно остановился", "scan worker stopped unexpectedly", ar: "توقف عامل الفحص بشكل غير متوقع", ja: "スキャン ワーカーが予期せず停止しました", pt: "um worker de verificação parou inesperadamente", zh: "扫描工作线程意外停止", cs: "pracovní vlákno skenování se neočekávaně zastavilo", es: "un trabajador de análisis se detuvo inesperadamente", de: "Ein Scan-Worker wurde unerwartet beendet", fr: "un worker d’analyse s’est arrêté de façon inattendue", tr: "bir tarama işçisi beklenmedik şekilde durdu", tw: "掃描工作執行緒意外停止", ko: "스캔 작업 스레드가 예기치 않게 중지되었습니다", uk: "потік сканування несподівано зупинився", pl: "wątek skanowania nieoczekiwanie zakończył działanie").to_string()); }
    let mut recs = HashMap::with_capacity(all.len() + 1);
    recs.insert(ROOT, Rec { parent: 0, name: String::new(), dir: true, alloc: 0, logical: 0 });
    recs.extend(all);
    issues.sort_by(|a, b| a.path.cmp(&b.path).then(a.kind.cmp(&b.kind)).then(a.code.cmp(&b.code)));
    issues.dedup();
    Ok(ScanResult { recs, issues })
}

/// Directory walk for volumes without an MFT (ReFS, FAT, exFAT): names and sizes through the Win32 APIs.
pub(crate) fn scan_tree(drive: char) -> Result<ScanResult, String> {
    // the \\?\ prefix lets paths past MAX_PATH be opened while walking
    let root: Vec<u16> = format!("\\\\?\\{drive}:\\").encode_utf16().chain([0]).collect();
    let (threads, warning) = scan_threads(drive);
    let mut out = walk_dir(root, &format!("{drive}:\\"), WALK_BUF, threads)?;
    if let Some(w) = warning {
        out.issues.push(w);
        out.issues.sort_by(|a, b| a.path.cmp(&b.path).then(a.kind.cmp(&b.kind)).then(a.code.cmp(&b.code)));
        out.issues.dedup();
    }
    Ok(out)
}
