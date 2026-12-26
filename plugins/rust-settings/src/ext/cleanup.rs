//! Temporary files and Recycle Bin measurement and cleanup.

use winrust_common::files::{TEMP_AGE, clean_dir, dir_bytes};
use std::{
    ptr::null,
    sync::{Mutex, atomic::{AtomicU64, Ordering::Relaxed}},
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW}};

/// Do not run or report a cleanup unless the user explicitly answered Yes.
fn after_confirmation(answer: i32, run: impl FnOnce() -> bool) -> bool {
    answer == IDYES && run()
}

fn confirm_cleanup(hwnd: HWND, question: &str, run: impl FnOnce() -> bool) -> bool {
    let title = t!("Очистка диска", "Disk cleanup", ar: "تنظيف القرص", ja: "ディスク クリーンアップ", pt: "Limpeza de disco", zh: "磁盘清理", es: "Limpieza de disco", de: "Datenträgerbereinigung", fr: "Nettoyage de disque", tr: "Disk temizleme", tw: "磁碟清理", uk: "Очищення диска", it: "Pulizia disco");
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let answer = unsafe { MessageBoxW(hwnd, wide(question).as_ptr(), wide(title).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) };
    after_confirmation(answer, run)
}

static TEMP_BYTES: AtomicU64 = AtomicU64::new(u64::MAX);

pub(super) const BIN_UNSET: u64 = u64::MAX;
pub(super) const BIN_BUSY: u64 = u64::MAX - 1;
/// BIN_UNSET: not measured yet; BIN_BUSY: query in flight off the UI thread (#720).
pub static BIN_BYTES: AtomicU64 = AtomicU64::new(BIN_UNSET);

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

const TEMP_EVERY: Duration = Duration::from_secs(600);
static TEMP_AT: Mutex<Option<Instant>> = Mutex::new(None);

fn temp_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= TEMP_EVERY)
}

/// Measures the temp folder in a thread; `done` runs afterwards. Not again for 10 minutes: tens of thousands of files take
/// seconds of a core.
pub fn measure_temp(done: impl FnOnce() + Send + 'static) {
    {
        let Ok(mut at) = TEMP_AT.lock() else { return };
        if !temp_due(*at, Instant::now()) {
            return;
        }
        *at = Some(Instant::now());
    }
    std::thread::spawn(move || {
        TEMP_BYTES.store(dir_bytes(&temp_dir(), TEMP_AGE), Relaxed);
        done();
    });
}

/// Deletes the user's temp files older than a day, in a thread; `done` gets the message to show.
pub fn clean_temp(hwnd: HWND, started: impl FnOnce(), done: impl FnOnce(String) + Send + 'static) {
    let question = t!("Безвозвратно удалить временные файлы старше суток?", "Permanently delete temporary files older than a day?", ar: "هل تريد حذف الملفات المؤقتة الأقدم من يوم نهائيًا؟", ja: "1 日以上前の一時ファイルを完全に削除しますか？", pt: "Excluir permanentemente os arquivos temporários com mais de um dia?", zh: "永久删除超过一天的临时文件？", es: "¿Eliminar permanentemente los archivos temporales de más de un día?", de: "Temporäre Dateien, die älter als ein Tag sind, endgültig löschen?", fr: "Supprimer définitivement les fichiers temporaires de plus d’un jour ?", tr: "Bir günden eski geçici dosyalar kalıcı olarak silinsin mi?", tw: "永久刪除超過一天的暫存檔案？", uk: "Назавжди видалити тимчасові файли, старші за добу?", it: "Eliminare definitivamente i file temporanei più vecchi di un giorno?");
    confirm_cleanup(hwnd, question, || {
        started();
        std::thread::spawn(move || {
            let (b, n) = clean_dir(&temp_dir(), TEMP_AGE);
            TEMP_BYTES.store(dir_bytes(&temp_dir(), TEMP_AGE), Relaxed);
            done(tf!("Удалено файлов: {} ({})", "Files deleted: {} ({})", ar: "الملفات المحذوفة: {} ({})", ja: "削除したファイル: {} ({})", pt: "Arquivos excluídos: {} ({})", zh: "已删除文件：{}（{}）", es: "Archivos eliminados: {} ({})", de: "Gelöschte Dateien: {} ({})", fr: "Fichiers supprimés : {} ({})", tr: "Silinen dosyalar: {} ({})", tw: "已刪除檔案：{}（{}）", uk: "Видалено файлів: {} ({})", it: "File eliminati: {} ({})", n, crate::power::size(b)));
        });
        true
    });
}

fn measuring_text() -> String {
    t!("считаю…", "measuring…", ar: "جارٍ القياس…", ja: "測定中…", pt: "medindo…", zh: "正在计算…", es: "midiendo…", de: "wird gemessen …", fr: "mesure…", tr: "ölçülüyor…", tw: "正在計算…", uk: "обчислюю…", it: "misurazione…").into()
}

pub fn temp_text() -> String {
    match TEMP_BYTES.load(Relaxed) {
        u64::MAX => measuring_text(),
        b => crate::power::size(b),
    }
}

/// Size of the recycle bin (all drives).
pub fn bin_bytes() -> u64 {
    use windows_sys::Win32::UI::Shell::*;
    let mut i: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    if unsafe { SHQueryRecycleBinW(null(), &mut i) } == 0 { i.i64Size.max(0) as u64 } else { 0 }
}

pub(super) fn begin_bin(slot: &AtomicU64) -> bool {
    slot.swap(BIN_BUSY, Relaxed) != BIN_BUSY
}

pub(super) fn finish_bin(slot: &AtomicU64, bytes: u64) -> bool {
    slot.compare_exchange(BIN_BUSY, bytes.min(BIN_BUSY - 1), Relaxed, Relaxed).is_ok()
}

/// Measures the recycle bin in a thread: SHQueryRecycleBinW walks every drive and can stall on an empty card reader (#720).
/// Every visit of the page counts again, one query at a time; a stale result is dropped if `empty_bin` cleared the bin meanwhile.
pub fn measure_bin(done: impl FnOnce() + Send + 'static) {
    if !begin_bin(&BIN_BYTES) {
        return;
    }
    std::thread::spawn(move || {
        if finish_bin(&BIN_BYTES, bin_bytes()) {
            done();
        }
    });
}

pub(super) fn format_bin(raw: u64) -> String {
    match raw {
        BIN_UNSET | BIN_BUSY => measuring_text(),
        0 => t!("пуста", "empty", ar: "فارغ", ja: "空", pt: "vazia", zh: "空", es: "vacía", de: "leer", fr: "vide", tr: "boş", tw: "空白", uk: "порожня", it: "vuoto").into(),
        b => crate::power::size(b),
    }
}

pub fn bin_text() -> String {
    format_bin(BIN_BYTES.load(Relaxed))
}

/// Ask explicitly before calling the shell: a successful HRESULT alone does not establish a Yes from the user.
pub fn empty_bin(hwnd: HWND) -> bool {
    use windows_sys::Win32::UI::Shell::*;
    let question = t!("Безвозвратно удалить все файлы из корзины?", "Permanently delete all files in the Recycle Bin?", ar: "هل تريد حذف جميع الملفات في سلة المحذوفات نهائيًا؟", ja: "ごみ箱のすべてのファイルを完全に削除しますか？", pt: "Excluir permanentemente todos os arquivos da Lixeira?", zh: "永久删除回收站中的所有文件？", es: "¿Eliminar permanentemente todos los archivos de la Papelera de reciclaje?", de: "Alle Dateien im Papierkorb endgültig löschen?", fr: "Supprimer définitivement tous les fichiers de la Corbeille ?", tr: "Geri Dönüşüm Kutusu'ndaki tüm dosyalar kalıcı olarak silinsin mi?", tw: "永久刪除資源回收筒中的所有檔案？", uk: "Назавжди видалити всі файли з кошика?", it: "Eliminare definitivamente tutti i file nel Cestino?");
    confirm_cleanup(hwnd, question, || {
        // The application's explicit Yes/No prompt has already asked; don't show a second prompt.
        let ok = unsafe { SHEmptyRecycleBinW(hwnd, null(), SHERB_NOSOUND | SHERB_NOCONFIRMATION) == 0 };
        if ok {
            BIN_BYTES.store(0, Relaxed);
        }
        ok
    })
}

// ---- night light ----
// Windows' own night light is an undocumented per-build registry blob, so this is a colour-temperature filter of its own:
// a gamma ramp on every display, kept by a small background process of this exe (`--nightlight`) that follows the setting.


#[cfg(test)]
mod temp_tests {
    use super::*;

    #[test]
    fn cleanup_requires_an_explicit_yes_and_only_reports_success_from_the_action() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDNO};
        let calls = std::cell::Cell::new(0);
        let success = || { calls.set(calls.get() + 1); true };
        for answer in [IDNO, IDCANCEL, 0] {
            assert!(!after_confirmation(answer, success));
        }
        assert_eq!(calls.get(), 0);
        assert!(after_confirmation(IDYES, success));
        assert_eq!(calls.get(), 1);
        assert!(!after_confirmation(IDYES, || false));
    }

    #[test]
    fn temp_is_measured_again_only_after_ten_minutes() {
        let t = Instant::now();
        assert!(temp_due(None, t));
        assert!(!temp_due(Some(t), t + TEMP_EVERY - Duration::from_secs(1)));
        assert!(temp_due(Some(t), t + TEMP_EVERY));
    }
}
