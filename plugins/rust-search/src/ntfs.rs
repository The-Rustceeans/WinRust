use crate::*;
use std::{panic::{AssertUnwindSafe, catch_unwind}, sync::MutexGuard};

pub(crate) fn open_volume(drive: char) -> Result<HANDLE, String> {
    let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain([0]).collect();
    let h = unsafe {
        CreateFileW(path.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut())
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(winrust_common::tf!(
            "не удалось открыть {drive}: (ошибка {}). Запустите от имени администратора и проверьте, что том использует NTFS.",
            "cannot open {drive}: (error {}). Run from an elevated (admin) shell; volume must be NTFS.", ar: "تعذر فتح {drive}: (الخطأ {}). شغّله من موجه أوامر بصلاحيات المسؤول؛ يجب أن تكون وحدة التخزين NTFS.",
            zh: "无法打开 {drive}:（错误 {}）。请以管理员身份运行，并确认该卷使用 NTFS。", ja: "{drive}: を開けません（エラー {}）。管理者として実行し、NTFS ボリュームか確認してください。", pt: "Não foi possível abrir {drive}: (erro {}). Execute como administrador e use um volume NTFS.", cs: "Nelze otevřít {drive}: (chyba {}). Spusťte jako správce a ověřte, že svazek používá NTFS.", de: "{drive}: kann nicht geöffnet werden (Fehler {}). Als Administrator ausführen und NTFS-Format prüfen.", fr: "Impossible d’ouvrir {drive}: (erreur {}). Exécutez en tant qu’administrateur et vérifiez que le volume est en NTFS.", tr: "{drive}: açılamadı (hata {}). Yönetici olarak çalıştırın ve birimin NTFS olduğundan emin olun.", ko: "{drive}: 드라이브를 열 수 없습니다(오류 {}). 관리자 권한으로 실행하고 NTFS 볼륨인지 확인하세요.", tw: "無法開啟 {drive}:（錯誤 {}）。請以系統管理員身分執行，並確認磁碟區使用 NTFS。", uk: "не вдалося відкрити {drive}: (помилка {}). Запустіть з оболонки з правами адміністратора; том має бути NTFS.", es: "no se puede abrir {drive}: (error {}). Ejecuta desde una consola con privilegios elevados (administrador); el volumen debe ser NTFS.", it: "impossibile aprire {drive}: (errore {}). Esegui da una shell con privilegi elevati (admin); il volume deve essere NTFS.",
            unsafe { GetLastError() }
        ));
    }
    Ok(h)
}

/// Calls f(frn, parent frn, reason, name) for each USN_RECORD_V2 in an ioctl reply (first 8 bytes = next cursor).
pub(crate) fn records(b: &[u8], mut f: impl FnMut(u64, u64, u32, String)) {
    let mut off = 8;
    while off + 60 <= b.len() {
        let r = &b[off..];
        let len = u32::from_le_bytes(r[0..4].try_into().unwrap()) as usize;
        if len < 60 || len > r.len() || u16::from_le_bytes(r[4..6].try_into().unwrap()) != 2 {
            break; // only valid V2 (NTFS) records within buffer bounds
        }
        let frn = u64::from_le_bytes(r[8..16].try_into().unwrap());
        let parent = u64::from_le_bytes(r[16..24].try_into().unwrap());
        let reason = u32::from_le_bytes(r[40..44].try_into().unwrap());
        let nlen = u16::from_le_bytes(r[56..58].try_into().unwrap()) as usize;
        let noff = u16::from_le_bytes(r[58..60].try_into().unwrap()) as usize;
        if noff.saturating_add(nlen) > len {
            off += len;
            continue;
        }
        let name: Vec<u16> = r[noff..noff + nlen].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        f(frn, parent, reason, String::from_utf16_lossy(&name));
        off += len;
    }
}

/// All names on the drive.
pub(crate) fn scan(drive: char, h: HANDLE) -> Result<Index, String> {
    let mut idx = enumerate(h)?;
    learn_links(drive, h, &mut idx);
    Ok(idx)
}

/// One name of every file.
pub(crate) fn enumerate(h: HANDLE) -> Result<Index, String> {
    let mut idx = Index::new();
    let mut med = MFT_ENUM_DATA_V0 { StartFileReferenceNumber: 0, LowUsn: 0, HighUsn: i64::MAX };
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_ENUM_USN_DATA,
                &med as *const _ as _,
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr() as _,
                buf.len() as u32,
                &mut n,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            let e = unsafe { GetLastError() };
            return if e == ERROR_HANDLE_EOF {
                idx.shrink();
                Ok(idx)
            } else { Err(winrust_common::tf!("сбой FSCTL_ENUM_USN_DATA (ошибка {e})", "FSCTL_ENUM_USN_DATA failed (error {e})", ar: "فشل FSCTL_ENUM_USN_DATA (الخطأ {e})", zh: "FSCTL_ENUM_USN_DATA 失败（错误 {e}）", ja: "FSCTL_ENUM_USN_DATA 失敗（エラー {e}）", pt: "Falha em FSCTL_ENUM_USN_DATA (erro {e})", cs: "Selhání FSCTL_ENUM_USN_DATA (chyba {e})", de: "FSCTL_ENUM_USN_DATA fehlgeschlagen (Fehler {e})", fr: "Échec de FSCTL_ENUM_USN_DATA (erreur {e})", tr: "FSCTL_ENUM_USN_DATA başarısız (hata {e})", ko: "FSCTL_ENUM_USN_DATA 실패(오류 {e})", tw: "FSCTL_ENUM_USN_DATA 失敗（錯誤 {e}）", uk: "Помилка FSCTL_ENUM_USN_DATA (код {e})", es: "FSCTL_ENUM_USN_DATA falló (error {e})", it: "FSCTL_ENUM_USN_DATA non riuscito (errore {e})")) };
        }
        let b = &buf[..n as usize];
        med.StartFileReferenceNumber = u64::from_le_bytes(b[..8].try_into().unwrap());
        records(b, |frn, parent, _, name| {
            idx.insert(frn, parent, &name);
        });
    }
}

pub(crate) fn journal(h: HANDLE) -> Result<USN_JOURNAL_DATA_V0, String> {
    let mut j: USN_JOURNAL_DATA_V0 = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let query = |j: &mut USN_JOURNAL_DATA_V0, n: &mut u32| unsafe {
        DeviceIoControl(h, FSCTL_QUERY_USN_JOURNAL, ptr::null(), 0, j as *mut _ as _, size_of::<USN_JOURNAL_DATA_V0>() as u32, n, ptr::null_mut()) != 0
    };
    if query(&mut j, &mut n) {
        return Ok(j);
    }
    let err = unsafe { GetLastError() };
    if err != ERROR_JOURNAL_NOT_ACTIVE {
        return Err(winrust_common::tf!("журнал USN недоступен (ошибка {err})", "USN journal not available (error {err})", ar: "سجل USN غير متاح (الخطأ {err})", zh: "USN 更改日志不可用（错误 {err}）", ja: "USN ジャーナルを使用できません（エラー {err}）", pt: "Diário USN indisponível (erro {err})", cs: "Deník USN není dostupný (chyba {err})", de: "USN-Journal nicht verfügbar (Fehler {err})", fr: "Journal USN indisponible (erreur {err})", tr: "USN günlüğü kullanılamıyor (hata {err})", ko: "USN 저널을 사용할 수 없습니다(오류 {err})", tw: "無法使用 USN 變更日誌（錯誤 {err}）", uk: "Журнал USN недоступний (помилка {err})", es: "el diario USN no está disponible (error {err})", it: "journal USN non disponibile (errore {err})"));
    }
    // A drive nobody asked for one yet (a games or data disk) has none and the search used to give up on it. Made with
    // Windows' own default size (32 MB, grown 8 MB at a time), as its indexer would; nothing else on the drive changes.
    let create = CREATE_USN_JOURNAL_DATA { MaximumSize: 32 << 20, AllocationDelta: 8 << 20 };
    let made = unsafe { DeviceIoControl(h, FSCTL_CREATE_USN_JOURNAL, &create as *const _ as _, size_of::<CREATE_USN_JOURNAL_DATA>() as u32, ptr::null_mut(), 0, &mut n, ptr::null_mut()) != 0 };
    if !made || !query(&mut j, &mut n) {
        return Err(winrust_common::tf!("журнал USN недоступен, создать его не удалось (ошибка {})", "USN journal not available and could not be made (error {})", ar: "سجل USN غير متاح وتعذر إنشاؤه (الخطأ {})", zh: "USN 更改日志不可用，创建也失败了（错误 {}）", ja: "USN ジャーナルを使用または作成できません（エラー {}）", pt: "Não foi possível acessar nem criar o diário USN (erro {})", cs: "Deník USN není dostupný a nelze jej vytvořit (chyba {})", de: "USN-Journal nicht verfügbar, Erstellung fehlgeschlagen (Fehler {})", fr: "Journal USN indisponible et création impossible (erreur {})", tr: "USN günlüğü kullanılamıyor ve oluşturulamadı (hata {})", ko: "USN 저널을 사용하거나 만들 수 없습니다(오류 {})", tw: "無法使用或建立 USN 變更日誌（錯誤 {}）", uk: "Журнал USN недоступний і не вдалося його створити (помилка {})", es: "el diario USN no está disponible y no se pudo crear (error {})", it: "journal USN non disponibile e impossibile da creare (errore {})", unsafe { GetLastError() }));
    }
    Ok(j)
}

/// The live index plus the journal position it is consistent with. Index and position change together
/// under one lock, so a snapshot taken under that lock can always be resumed from `usn`.
pub(crate) struct Shared {
    pub(crate) idx: Index,
    pub(crate) jid: u64,
    pub(crate) usn: i64,
    pub(crate) saved: Option<i64>, // the journal position of the last snapshot; None: none that fits, write one
}

/// The index, also after a thread panicked while it held it: one bad query or record must not end the search for good
/// (`maintain` builds the index anew when it was the writer that failed).
pub(crate) fn lock(sh: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    sh.lock().unwrap_or_else(|e| e.into_inner())
}

/// Applies journal changes to the shared index. Returns only when the journal can no longer be followed.
pub(crate) fn tail(drive: char, sh: &Mutex<Shared>) {
    let h = match open_volume(drive) {
        Ok(h) => h,
        Err(e) => return eprintln!("{e}"),
    };
    let mask = USN_REASON_HARD_LINK_CHANGE | USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_NEW_NAME;
    let at_end = |usn| journal(h).is_ok_and(|j| usn >= j.NextUsn);
    let mut buf = vec![0u8; 1 << 16];
    let (jid, mut usn) = {
        let mut g = lock(sh);
        g.idx.current = at_end(g.usn); // on a quiet drive the first read below waits for the next change
        (g.jid, g.usn)
    };
    resolve(h, sh);
    loop {
        let rd = READ_USN_JOURNAL_DATA_V0 { StartUsn: usn, ReasonMask: mask, ReturnOnlyOnClose: 0, Timeout: 1, BytesToWaitFor: 1, UsnJournalID: jid };
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(h, FSCTL_READ_USN_JOURNAL, &rd as *const _ as _, size_of::<READ_USN_JOURNAL_DATA_V0>() as u32, buf.as_mut_ptr() as _, buf.len() as u32, &mut n, ptr::null_mut())
        };
        if ok == 0 {
            eprintln!("{}", winrust_common::tf!("ошибка чтения журнала (код {}), индекс создаётся заново", "journal read failed (error {}); rebuilding the index", ar: "فشلت قراءة السجل (الخطأ {})؛ جارٍ إعادة بناء الفهرس", zh: "读取日志失败（错误 {}），正在重建索引", ja: "ジャーナルの読み取りに失敗（エラー {}）。索引を再構築しています", pt: "Falha ao ler o diário (erro {}). Recriando o índice", cs: "Čtení deníku selhalo (chyba {}). Index se vytváří znovu.", de: "Journal konnte nicht gelesen werden (Fehler {}). Index wird neu erstellt.", fr: "Lecture du journal impossible (erreur {}). Reconstruction de l’index.", tr: "Günlük okunamadı (hata {}). Dizin yeniden oluşturuluyor.", ko: "저널 읽기 실패(오류 {}). 색인을 다시 만드는 중입니다.", tw: "無法讀取變更日誌（錯誤 {}），正在重建索引", uk: "не вдалося прочитати журнал (помилка {}); перебудова індексу", es: "no se pudo leer el diario (error {}); se reconstruye el índice", it: "lettura del journal non riuscita (errore {}); ricostruzione dell'indice", unsafe { GetLastError() }));
            unsafe { CloseHandle(h) };
            return;
        }
        let (b, from) = (&buf[..n as usize], usn);
        usn = i64::from_le_bytes(b[..8].try_into().unwrap());
        let mut g = lock(sh);
        if b.len() > 8 {
            records(b, |frn, parent, reason, name| apply(&mut g.idx, frn, parent, reason, &name));
        }
        g.usn = usn;
        let wait = caught_up(from, usn, buf.len());
        g.idx.current = wait || at_end(usn);
        drop(g);
        resolve(h, sh);
        if wait {
            thread::sleep(GATHER);
        }
    }
}

/// A busy disk writes its journal all the time and each record would wake this thread: what comes in this long is read at
/// once. A new file is found that much later.
const GATHER: Duration = Duration::from_millis(200);

/// Less than a buffer of the journal (its positions are bytes) was read: its end is reached, there is time to wait. Not
/// while the changes since the last start are replayed.
pub(crate) fn caught_up(from: i64, to: i64, buf: usize) -> bool {
    to - from < buf as i64
}

pub(crate) fn next_backoff(cur_secs: u64, ran: Duration) -> u64 {
    if ran >= Duration::from_secs(60) { 15 } else { (cur_secs * 2).min(120) }
}

/// Keeps the index current for as long as the process lives: follow the journal, and when that is no
/// longer possible (journal wrapped past us, recreated, volume remounted) index from scratch and go on.
pub(crate) fn maintain(drive: char, sh: Arc<Mutex<Shared>>) {
    let mut backoff = 15u64;
    loop {
        let t0 = Instant::now();
        if catch_unwind(AssertUnwindSafe(|| tail(drive, &sh))).is_err() {
            lock(&sh).saved = Some(i64::MAX); // half a change may be in it: not written to disk, scanned again below
        }
        lock(&sh).idx.current = false; // nobody follows the journal until then
        backoff = next_backoff(backoff, t0.elapsed());
        thread::sleep(Duration::from_secs(backoff)); // never spin or hammer a resetting disk
        loop {
            match open_volume(drive).and_then(|h| {
                // cursor first, then scan: nothing is missed
                let r = journal(h).and_then(|j| scan(drive, h).map(|idx| (idx, j)));
                unsafe { CloseHandle(h) };
                r
            }) {
                Ok((idx, j)) => {
                    *lock(&sh) = Shared { idx, jid: j.UsnJournalID, usn: j.NextUsn, saved: None };
                    eprintln!("{}", winrust_common::t!("индекс создан заново", "index rebuilt", ar: "أُعيد بناء الفهرس", zh: "索引已重建", ja: "索引を再構築しました", pt: "Índice recriado", cs: "Index byl znovu vytvořen", de: "Index neu erstellt", fr: "Index reconstruit", tr: "Dizin yeniden oluşturuldu", ko: "색인 다시 만들기 완료", tw: "已重建索引", uk: "індекс перебудовано", es: "índice reconstruido", it: "indice ricostruito"));
                    break;
                }
                Err(e) => {
                    backoff = (backoff * 2).min(120);
                    eprintln!("{}", winrust_common::tf!("не удалось пересоздать индекс: {e}. Повтор через {backoff} с", "rebuild failed: {e}; retrying in {backoff}s", ar: "فشلت إعادة البناء: {e}؛ إعادة المحاولة بعد {backoff}s", zh: "重建索引失败：{e}，{backoff} 秒后重试", ja: "索引の再構築に失敗：{e}。{backoff} 秒後に再試行します", pt: "Falha ao recriar o índice: {e}. Nova tentativa em {backoff} s", cs: "Obnovení indexu selhalo: {e}. Další pokus za {backoff} s", de: "Indexerstellung fehlgeschlagen: {e}. Neuer Versuch in {backoff} s", fr: "Échec de la reconstruction : {e}. Nouvel essai dans {backoff} s", tr: "Dizin oluşturulamadı: {e}. {backoff} sn sonra yeniden denenecek", ko: "색인을 다시 만들지 못했습니다: {e}. {backoff}초 후 재시도합니다.", tw: "重建失敗：{e}。將於 {backoff} 秒後重試。", uk: "не вдалося перебудувати: {e}; повтор через {backoff}с", es: "error al reconstruir: {e}; reintentando en {backoff}s", it: "ricostruzione non riuscita: {e}; nuovo tentativo tra {backoff}s"));
                    thread::sleep(Duration::from_secs(backoff));
                }
            }
        }
    }
}

/// Per-drive snapshot path. Under the account's own LOCALAPPDATA: for the SYSTEM service that is its private
/// profile, so other users cannot read a listing of every file name on the disk.
pub(crate) fn index_path(drive: char) -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("rs-search").join(format!("index-{drive}.bin")))
}

/// The saved index and the journal position to resume from, if it still fits this volume's journal.
pub(crate) fn load_saved(drive: char, j: &USN_JOURNAL_DATA_V0) -> Option<(Index, i64)> {
    let (idx, jid, usn) = Index::read_from(&fs::read(index_path(drive)?).ok()?)?;
    (jid != refs::REFS_JID && jid == j.UsnJournalID && usn >= j.FirstUsn && usn <= j.NextUsn).then_some((idx, usn))
}

/// Only the periodic writer calls this. The position is noted while it and the names are consistent, so journal events
/// that come during the write count towards the next snapshot. A failed write leaves `saved` at None: tried again.
pub(crate) fn save_with_step(sh: &Mutex<Shared>, step: i64, persist: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    let mut bytes = Vec::new();
    {
        let mut g = lock(sh);
        if g.idx.lost || g.saved.is_some_and(|at| g.usn - at < step) {
            return Ok(());
        }
        // Reserve exactly one snapshot, transiently. A failed allocation leaves `saved` as it was.
        bytes.try_reserve_exact(g.idx.snapshot_len()).map_err(io::Error::other)?;
        g.idx.write_to(&mut bytes, g.jid, g.usn)?;
        g.saved = Some(g.usn);
    }
    persist(&bytes).inspect_err(|_| lock(sh).saved = None)
}

#[cfg(test)]
pub(crate) fn save_with(sh: &Mutex<Shared>, persist: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    save_with_step(sh, SAVE_STEP, persist)
}

/// Queries and journal updates can run while the filesystem writes and renames the snapshot.
pub(crate) fn save_drive(drive: char, sh: &Mutex<Shared>, step: i64) {
    let Some(path) = index_path(drive) else { return };
    let r = save_with_step(sh, step, |bytes| {
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path)
    });
    if let Err(e) = r {
        eprintln!("{}", winrust_common::tf!("не удалось сохранить индекс в {}: {e}", "cannot save index to {}: {e}", ar: "تعذر حفظ الفهرس في {}: {e}", zh: "无法将索引保存到 {}：{e}", ja: "索引を {} に保存できません：{e}", pt: "Não foi possível salvar o índice em {}: {e}", cs: "Index nelze uložit do {}: {e}", de: "Index kann nicht unter {} gespeichert werden: {e}", fr: "Impossible d’enregistrer l’index dans {} : {e}", tr: "Dizin {} konumuna kaydedilemedi: {e}", ko: "{}에 색인을 저장할 수 없습니다: {e}", tw: "無法將索引儲存至 {}：{e}", uk: "не вдалося зберегти індекс до {}: {e}", es: "no se puede guardar el índice en {}: {e}", it: "impossibile salvare l'indice in {}: {e}", path.display()));
    }
}

pub(crate) fn save(drive: char, sh: &Mutex<Shared>) {
    save_drive(drive, sh, SAVE_STEP);
}

pub(crate) const SAVE_EVERY: Duration = Duration::from_secs(600); // how often the writer looks whether a snapshot is due
/// How far the journal (its positions are bytes) runs on before the whole index, some 80 MB, is written again: a start
/// replays that much in a moment. Half of Windows' default journal of 32 MB: further back, the snapshot's position could
/// already be overwritten, and the start would have to scan the drive.
pub(crate) const SAVE_STEP: i64 = 16 << 20;

