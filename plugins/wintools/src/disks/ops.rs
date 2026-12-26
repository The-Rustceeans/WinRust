use super::{HEADS, Volume, current, list_h, load};
use crate::gui::*;
use std::ptr::null;
use windows_sys::Win32::{
    Storage::FileSystem::{
        DeleteVolumeMountPointW, GetLogicalDrives, GetVolumeNameForVolumeMountPointW,
        SetVolumeLabelW, SetVolumeMountPointW,
    },
    UI::Shell::{SHFMT_ERROR, SHFMT_ID_DEFAULT, SHFMT_NOFORMAT, SHFormatDrive, ShellExecuteW},
};
use winrust_common::{t, tf};

pub(super) fn denied(h: HWND) {
    let e = std::io::Error::last_os_error();
    info(h, &format!("{e}\n\n{}", t!("Нужны права администратора: меню «Действие».", "Administrator rights are needed: see the Action menu.", tw: "需要系統管理員權限：請見「動作」選單。", uk: "Потрібні права адміністратора: меню «Дія».", ar: "حقوق المسؤول مطلوبة: راجع قائمة الإجراء.", es: "Se necesitan derechos de administrador: consulte el menú Acción.", fr: "Il faut les droits d’administrateur : voir le menu Action.", de: "Administratorrechte sind erforderlich: siehe Menü „Aktion“.", tr: "Yönetici hakları gerekiyor: Eylem menüsüne bakın.", it: "Servono i diritti di amministratore: vedi il menu Azione.")));
}

pub(super) fn rename(h: HWND) {
    let Some(v) = current(h) else { return };
    let Some(label) = prompt(h, t!("Новая метка тома", "New volume label", ar: "تسمية وحدة التخزين الجديدة", tw: "新磁碟區標籤", uk: "Нова мітка тома", es: "Etiqueta del nuevo volumen", fr: "Nouveau nom du volume", de: "Neue Volumebezeichnung", tr: "Yeni birim etiketi", it: "Nuova etichetta del volume"), &v.label) else { return };
    if unsafe { SetVolumeLabelW(w(&v.guid).as_ptr(), w(&label).as_ptr()) } == 0 {
        denied(h);
    }
    load();
}

/// "d", "D:" -> "D:\". A and B are left alone.
pub fn mount_point(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches(['\\', ':']);
    let c = s.chars().next()?.to_ascii_uppercase();
    (s.len() == 1 && ('C'..='Z').contains(&c)).then(|| format!("{c}:\\"))
}

pub(super) fn letter(h: HWND) {
    let Some(v) = current(h) else { return };
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
    if v.mount.eq_ignore_ascii_case(&system) {
        return info(h, t!("Букву системного диска менять нельзя", "The system drive keeps its letter", ar: "يحتفظ محرك أقراص النظام بحرفه", tw: "無法變更系統磁碟機的代號", uk: "Літеру системного диска змінювати не можна", es: "La unidad del sistema conserva su letra", fr: "Le lecteur système garde sa lettre", de: "Das Systemlaufwerk behält seinen Buchstaben", tr: "Sistem sürücüsü harfini korur", it: "L'unità di sistema mantiene la sua lettera"));
    }
    if !v.mount.is_empty() && v.mount.len() != 3 {
        return info(h, t!("Том подключён в папку, здесь его не переназначить", "The volume is mounted in a folder; it cannot be changed here", ar: "وحدة التخزين مثبّتة في مجلد؛ لا يمكن تغييرها هنا", tw: "此磁碟區已掛接至資料夾，無法在此變更", uk: "Том підключено до теки, тут його не перепризначити", es: "El volumen está montado en una carpeta; no se puede cambiar aquí", fr: "Le volume est monté dans un dossier ; il ne peut pas être modifié ici", de: "Das Volume ist in einem Ordner bereitgestellt; es kann hier nicht geändert werden", tr: "Birim bir klasöre bağlı; burada değiştirilemez", it: "Il volume è montato in una cartella; non può essere modificato da qui"));
    }
    let Some(s) = prompt(h, t!("Новая буква (пусто — убрать)", "New letter (empty removes it)", ar: "الحرف الجديد (الفارغ يزيله)", tw: "新磁碟機代號 (留空以移除)", uk: "Нова літера (порожньо — прибрати)", es: "Nueva letra (vacío la quita)", fr: "Nouvelle lettre (vide pour la retirer)", de: "Neuer Buchstabe (leer entfernt ihn)", tr: "Yeni harf (boş bırakmak kaldırır)", it: "Nuova lettera (vuoto la rimuove)"), v.mount.get(..1).unwrap_or("")) else { return };
    let new = if s.trim().is_empty() {
        None
    } else {
        match mount_point(&s) {
            Some(m) if unsafe { GetLogicalDrives() } & (1 << (m.as_bytes()[0] - b'A')) == 0 => Some(m),
            _ => return info(h, t!("Эта буква занята или не подходит", "That letter is taken or not valid", ar: "هذا الحرف مستخدم أو غير صالح", tw: "此磁碟機代號已被使用或無效", uk: "Ця літера зайнята або не підходить", es: "Esa letra está ocupada o no es válida", fr: "Cette lettre est déjà prise ou n’est pas valide", de: "Dieser Buchstabe ist vergeben oder ungültig", tr: "Bu harf kullanılıyor veya geçerli değil", it: "Quella lettera è occupata o non è valida")),
        }
    };
    if !v.mount.is_empty() && !confirm(h, &tf!("Программы, которые обращаются к {}, перестанут находить файлы. Продолжить?", "Programs that use {} will no longer find their files. Continue?", ar: "لن تعثر البرامج التي تستخدم {} على ملفاتها بعد الآن. متابعة؟", tw: "使用 {} 的程式將無法再找到檔案。確定要繼續嗎？", uk: "Програми, які звертаються до {}, перестануть знаходити файли. Продовжити?", es: "Los programas que usan {} dejarán de encontrar sus archivos. ¿Continuar?", fr: "Les programmes qui utilisent {} ne trouveront plus leurs fichiers. Continuer ?", de: "Programme, die {} verwenden, finden ihre Dateien nicht mehr. Fortfahren?", tr: "{} kullanan programlar dosyalarını artık bulamayacak. Devam edilsin mi?", it: "I programmi che usano {} non troveranno più i loro file. Continuare?", v.mount)) {
        return;
    }
    if !v.mount.is_empty() && !still_there(h, &v) {
        return;
    }
    // a volume holds one letter here: free the old one first and give it back if the new one fails
    if !v.mount.is_empty() && unsafe { DeleteVolumeMountPointW(w(&v.mount).as_ptr()) } == 0 {
        return denied(h);
    }
    if let Some(m) = new {
        if unsafe { SetVolumeMountPointW(w(&m).as_ptr(), w(&v.guid).as_ptr()) } == 0 {
            denied(h);
            if !v.mount.is_empty() {
                unsafe { SetVolumeMountPointW(w(&v.mount).as_ptr(), w(&v.guid).as_ptr()) };
            }
        }
    }
    load();
}

pub(super) fn open(h: HWND) {
    let Some(v) = current(h) else { return };
    if !v.mount.is_empty() {
        unsafe { ShellExecuteW(h, w("open").as_ptr(), w(&v.mount).as_ptr(), null(), null(), SW_SHOW) };
    }
}

/// The letter of a volume that may be formatted, deleted or resized: "D:\\" that is neither the system drive
/// nor the one holding `exe`.
pub fn destructible(mount: &str, system: &str, exe: &str) -> Option<char> {
    let m = mount_point(mount).filter(|m| mount.len() == 3 && m.eq_ignore_ascii_case(mount))?;
    let on = |path: &str| path.get(..2).is_some_and(|p| p.eq_ignore_ascii_case(&m[..2]));
    (!on(system) && !on(exe)).then(|| m.as_bytes()[0] as char)
}

/// The letter of `v` when it may be formatted, deleted or resized.
pub(super) fn erasable(v: &Volume) -> Option<char> {
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    destructible(&v.mount, &system, &exe)
}

pub(super) fn target(h: HWND) -> Option<(Volume, char)> {
    let v = current(h)?;
    match erasable(&v) {
        Some(c) => Some((v, c)),
        None => {
            info(h, t!("Здесь можно менять только тома с буквой, кроме системного", "Only lettered volumes other than the system one can be changed here", ar: "يمكن تغيير وحدات التخزين ذات الحروف فقط بخلاف وحدة النظام هنا", tw: "此處僅能變更系統磁碟區以外、具有磁碟機代號的磁碟區", uk: "Тут можна змінювати лише томи з літерою, окрім системного", es: "Solo se pueden cambiar aquí volúmenes con letra distintos del del sistema", fr: "Seuls les volumes avec une lettre, sauf celui du système, peuvent être modifiés ici", de: "Hier lassen sich nur Volumes mit Buchstaben ändern, das Systemvolume nicht", tr: "Burada yalnızca harfi olan ve sistem birimi olmayan birimler değiştirilebilir", it: "Qui si possono modificare solo i volumi con una lettera diversi da quello di sistema"));
            None
        }
    }
}

/// The letter still leads to the volume that was picked: after a stick is swapped, the list still shows the old one.
pub(super) fn still_there(h: HWND, v: &Volume) -> bool {
    let mut guid = [0u16; 64];
    let same = unsafe { GetVolumeNameForVolumeMountPointW(w(&v.mount).as_ptr(), guid.as_mut_ptr(), 64) } != 0 && from_w(&guid).eq_ignore_ascii_case(&v.guid);
    if !same {
        info(h, &tf!("Диск {} сменился, список обновлён. Ничего не изменено.", "Drive {} has changed, the list was refreshed. Nothing was done.", ar: "تغيّر محرك الأقراص {}، وتم تحديث القائمة. لم يُنفّذ شيء.", tw: "磁碟機 {} 已變更，清單已重新整理。未進行任何修改。", uk: "Диск {} змінився, список оновлено. Нічого не змінено.", es: "La unidad {} ha cambiado, se actualizó la lista. No se hizo nada.", fr: "Le lecteur {} a changé, la liste a été actualisée. Rien n’a été fait.", de: "Laufwerk {} hat sich geändert, die Liste wurde aktualisiert. Es wurde nichts getan.", tr: "{} sürücüsü değişti, liste yenilendi. Hiçbir işlem yapılmadı.", it: "L'unità {} è cambiata, l'elenco è stato aggiornato. Non è stato fatto nulla.", v.mount));
        load();
    }
    same
}

pub(super) fn typed_letter(h: HWND, letter: char) -> bool {
    // the title bar has room for this only; what will happen was in the question before
    let ask = tf!("Введите {letter}, чтобы подтвердить", "Type {letter} to confirm", tw: "請輸入 {letter} 以確認", uk: "Введіть {letter}, щоб підтвердити", ar: "اكتب {letter} للتأكيد", es: "Escriba {letter} para confirmar", fr: "Tapez {letter} pour confirmer", de: "Zum Bestätigen {letter} eingeben", tr: "Onaylamak için {letter} yazın", it: "Digita {letter} per confermare");
    let Some(typed) = prompt(h, &ask, "") else { return false };
    let same = typed.trim().eq_ignore_ascii_case(&letter.to_string());
    if !same {
        info(h, t!("Введена другая буква. Ничего не изменено.", "That was not the letter. Nothing was done.", ar: "لم يكن ذلك الحرف. لم يُنفّذ شيء.", tw: "輸入的代號不符。未進行任何修改。", uk: "Введено іншу літеру. Нічого не змінено.", es: "Esa no era la letra. No se hizo ningún cambio.", fr: "Ce n’est pas la bonne lettre. Rien n’a été fait.", de: "Das war nicht der Buchstabe. Es wurde nichts getan.", tr: "Harf bu değildi. Hiçbir işlem yapılmadı.", it: "Non era quella la lettera. Non è stato fatto nulla."));
    }
    same
}

fn powershell_program() -> String {
    winrust_common::launch::system_program("powershell")
}

/// One Storage command; only numbers and a checked letter ever go into it.
pub(super) fn storage(h: HWND, command: String) {
    use std::os::windows::process::CommandExt;
    let script = format!("$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; try {{ {command} | Out-Null }} catch {{ [Console]::Out.Write($_.Exception.Message); exit 1 }}");
    // shortcut: the window waits for the command; move to a thread if a resize takes too long to sit through
    let out = std::process::Command::new(powershell_program())
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x0800_0000)
        .output();
    match out {
        Ok(o) if o.status.success() => {}
        Ok(o) => info(h, &format!("{}\n\n{}", String::from_utf8_lossy(&o.stdout).trim(), t!("Возможно, нужны права администратора: меню «Действие».", "Administrator rights may be needed: see the Action menu.", tw: "可能需要系統管理員權限：請見「動作」選單。", uk: "Можливо, потрібні права адміністратора: див. меню «Дія».", ar: "قد تكون حقوق المسؤول مطلوبة: راجع قائمة الإجراء.", es: "Pueden necesitarse derechos de administrador: consulte el menú Acción.", fr: "Les droits d’administrateur sont peut-être nécessaires : voir le menu Action.", de: "Möglicherweise sind Administratorrechte erforderlich: siehe Menü „Aktion“.", tr: "Yönetici hakları gerekebilir: Eylem menüsüne bakın.", it: "Potrebbero servire i diritti di amministratore: vedi il menu Azione."))),
        Err(e) => info(h, &e.to_string()),
    }
    load();
}

pub(super) fn format_volume(h: HWND) {
    let Some((v, c)) = target(h) else { return };
    if !still_there(h, &v) {
        return;
    }
    // Windows' own dialog: it shows what will be lost and asks again
    let code = unsafe { SHFormatDrive(h, (c as u8 - b'A') as u32, SHFMT_ID_DEFAULT, 0) };
    if code == SHFMT_ERROR || code == SHFMT_NOFORMAT {
        info(h, t!("Форматирование не выполнено (нужны права администратора?)", "Not formatted (administrator rights needed?)", ar: "غير مهيأ (حقوق المسؤول مطلوبة؟)", tw: "未完成格式化 (是否需要系統管理員權限？)", uk: "Форматування не виконано (потрібні права адміністратора?)", es: "Sin formatear (¿se necesitan derechos de administrador?)", fr: "Non formaté (droits d’administrateur nécessaires ?)", de: "Nicht formatiert (Administratorrechte erforderlich?)", tr: "Biçimlendirilmedi (yönetici hakları gerekebilir)", it: "Non formattato (servono i diritti di amministratore?)"));
    }
    load();
}

pub(super) fn delete(h: HWND) {
    let Some((v, c)) = target(h) else { return };
    let what = tf!("Удалить раздел {c}: «{}» и все файлы на нём? Это не отменить.", "Delete partition {c}: '{}' and every file on it? This cannot be undone.", ar: "حذف القسم {c}: '{}' وكل ملف عليه؟ لا يمكن التراجع عن هذا.", tw: "要刪除磁碟分割 {c}:「{}」及其上的所有檔案嗎？此操作無法復原。", uk: "Видалити розділ {c}: «{}» і всі файли на ньому? Цю дію не можна скасувати.", es: "¿Eliminar la partición {c}: «{}» y todos sus archivos? Esto no se puede deshacer.", fr: "Supprimer la partition {c}: « {} » et tous ses fichiers ? Cette action est irréversible.", de: "Partition {c}: „{}“ mit allen Dateien darauf löschen? Das lässt sich nicht rückgängig machen.", tr: "{c}: \"{}\" bölümü ve içindeki tüm dosyalar silinsin mi? Bu işlem geri alınamaz.", it: "Eliminare la partizione {c}: '{}' e tutti i file che contiene? L'operazione non può essere annullata.", v.label);
    if confirm(h, &what) && typed_letter(h, c) && still_there(h, &v) {
        storage(h, format!("Remove-Partition -DriveLetter {c} -Confirm:$false"));
    }
}

/// "12,5" GB -> bytes.
pub fn gigabytes(s: &str) -> Option<u64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (0.01..1e7).contains(&v).then_some((v * (1u64 << 30) as f64) as u64)
}

pub(super) fn resize(h: HWND) {
    let Some((v, c)) = target(h) else { return };
    let Some(s) = prompt(h, &tf!("Новый размер {c}: в гигабайтах", "New size of {c}: in gigabytes", ar: "الحجم الجديد لـ {c}: بالغيغابايت", tw: "{c}: 的新大小 (GB)", uk: "Новий розмір {c}: у гігабайтах", es: "Nuevo tamaño de {c}: en gigabytes", fr: "Nouvelle taille de {c}: en gigaoctets", de: "Neue Größe von {c}: in Gigabyte", tr: "{c}: için gigabayt olarak yeni boyut", it: "Nuova dimensione di {c}: in gigabyte"), "") else { return };
    let Some(bytes) = gigabytes(&s) else { return info(h, t!("Это не размер", "That is not a size", ar: "هذا ليس حجمًا", tw: "這不是有效的大小", uk: "Це не розмір", es: "Ese no es un tamaño", fr: "Ce n’est pas une taille", de: "Das ist keine Größe", tr: "Bu bir boyut değil", it: "Non è una dimensione")) };
    let what = tf!("Изменить размер {c}: на {s} ГБ?", "Resize {c}: to {s} GB?", ar: "تغيير حجم {c}: إلى {s} GB؟", tw: "要將 {c}: 調整大小為 {s} GB 嗎？", uk: "Змінити розмір {c}: на {s} ГБ?", es: "¿Cambiar {c}: a {s} GB?", fr: "Redimensionner {c}: à {s} Go ?", de: "{c}: auf {s} GB ändern?", tr: "{c}: boyutu {s} GB yapılsın mı?", it: "Ridimensionare {c}: a {s} GB?");
    if confirm(h, &what) && typed_letter(h, c) && still_there(h, &v) {
        storage(h, format!("Resize-Partition -DriveLetter {c} -Size {bytes}"));
    }
}

/// A new NTFS volume in the free space of the selected disk; nothing existing is touched.
pub(super) fn create(h: HWND) {
    let row = selected(list_h());
    let Some(n) = HEADS.with_borrow(|v| v.iter().find(|d| Some(d.0) == row).map(|d| d.1)) else {
        return info(h, t!("Выберите строку диска", "Select a disk line", ar: "تحديد سطر قرص", tw: "請選擇磁碟列", uk: "Виберіть рядок диска", es: "Seleccione una línea de disco", fr: "Sélectionnez la ligne d’un disque", de: "Wählen Sie die Zeile eines Datenträgers aus", tr: "Bir disk satırı seç", it: "Seleziona la riga di un disco"));
    };
    let Some(s) = prompt(h, t!("Размер в гигабайтах (пусто — всё свободное)", "Size in gigabytes (empty = all free space)", ar: "الحجم بالغيغابايت (فارغ = كل المساحة الحرة)", tw: "大小 (GB，留空代表使用全部可用空間)", uk: "Розмір у гігабайтах (порожньо — усе вільне)", es: "Tamaño en gigabytes (vacío = todo el espacio libre)", fr: "Taille en gigaoctets (vide = tout l’espace libre)", de: "Größe in Gigabyte (leer = gesamter freier Platz)", tr: "Gigabayt olarak boyut (boş = tüm boş alan)", it: "Dimensione in gigabyte (vuoto = tutto lo spazio libero)"), "") else { return };
    let size = if s.trim().is_empty() {
        "-UseMaximumSize".to_string()
    } else {
        match gigabytes(&s) {
            Some(b) => format!("-Size {b}"),
            None => return info(h, t!("Это не размер", "That is not a size", ar: "هذا ليس حجمًا", tw: "這不是有效的大小", uk: "Це не розмір", es: "Ese no es un tamaño", fr: "Ce n’est pas une taille", de: "Das ist keine Größe", tr: "Bu bir boyut değil", it: "Non è una dimensione")),
        }
    };
    if confirm(h, &tf!("Создать новый том NTFS на диске {n}?", "Create a new NTFS volume on disk {n}?", ar: "إنشاء وحدة تخزين NTFS جديدة على القرص {n}؟", tw: "要在磁碟 {n} 上建立新的 NTFS 磁碟區嗎？", uk: "Створити новий том NTFS на диску {n}?", es: "¿Crear un nuevo volumen NTFS en el disco {n}?", fr: "Créer un nouveau volume NTFS sur le disque {n} ?", de: "Ein neues NTFS-Volume auf Datenträger {n} erstellen?", tr: "{n} numaralı diskte yeni bir NTFS birimi oluşturulsun mu?", it: "Creare un nuovo volume NTFS sul disco {n}?")) {
        // only the partition made here is formatted
        storage(h, format!("New-Partition -DiskNumber {n} {size} -AssignDriveLetter | Format-Volume -FileSystem NTFS -Confirm:$false"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EnvGuard {
        key: &'static str,
        old: Option<std::ffi::OsString>,
    }

    impl EnvGuard {
        fn set(key: &'static str, val: &str) -> Self {
            let old = std::env::var_os(key);
            unsafe { std::env::set_var(key, val) };
            Self { key, old }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.old {
                Some(v) => unsafe { std::env::set_var(self.key, v) },
                None => unsafe { std::env::remove_var(self.key) },
            }
        }
    }

    #[test]
    fn powershell_program_ignores_system_root_env() {
        let bogus = r"C:\winrust-bogus-systemroot";
        let _guard = EnvGuard::set("SystemRoot", bogus);
        let p = powershell_program();
        assert!(!p.to_ascii_lowercase().starts_with(&bogus.to_ascii_lowercase()), "{p}");
        assert!(p.to_ascii_lowercase().ends_with(r"\system32\windowspowershell\v1.0\powershell.exe"), "{p}");
        assert!(std::path::Path::new(&p).is_file(), "{p}");
    }
}

