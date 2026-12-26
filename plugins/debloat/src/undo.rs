use crate::catalog::{Group, UPD_TASKS, WINGET_TASK, regs, services, upd_services};
use crate::probe::{
    hosts_path, ps, psq, read_hosts, reg_set, run, starts_with_any, strip_block, task_enabled, undo_path,
    write_hosts,
};
use std::{
    fs,
    io,
    path::Path,
};
use winrust_common::{
    reg, t, tf,
    tweaks::{TELEMETRY_TASKS, bg_regs, ntfs_regs, vbs_regs},
};

/// The left-margin marker of an undo line: eight columns in every language.
fn restored(ok: bool) -> &'static str {
    if ok {
        t!("восстановлено", "restored", ar: "تمت الاستعادة", ja: "復元    ", pt: "restaurado", zh: "已恢复  ", es: "restaurado", de: "wiederhergestellt", fr: "restauré", tr: "geri yüklendi", tw: "已還原", uk: "відновлено", it: "ripristinato")
    } else {
        t!("ОШИБКА  ", "FAILED  ", ar: "فشل  ", ja: "失敗    ", pt: "FALHOU   ", zh: "失败    ", es: "FALLÓ", de: "FEHLER  ", fr: "ÉCHEC  ", tr: "BAŞARISIZ  ", tw: "失敗    ", uk: "ПОМИЛКА  ", it: "ERRORE      ")
    }
}

pub(crate) enum UndoEntry<'a> {
    Service { name: &'a str, mode: &'a str },
    Registry { key: &'a str, value: &'a str, previous: &'a str },
    EnableTask(&'a str),
    DeleteTask(&'a str),
    DefenderExclusion { kind: &'static str, value: &'a str },
    HostsBlock,
}

pub(crate) fn parse_undo_line(line: &str) -> Option<UndoEntry<'_>> {
    if line.contains('\0') {
        return None;
    }
    let fields: Vec<_> = line.split('|').collect();
    let present = |field: &str| !field.trim().is_empty();
    Some(match fields.as_slice() {
        ["svc", name, mode @ ("auto" | "delayed-auto" | "demand" | "disabled")] if present(name) => {
            UndoEntry::Service { name, mode }
        }
        ["reg", key, value, previous] if present(key) && present(value)
            && (*previous == "-" || previous.parse::<u32>().is_ok()) =>
        {
            UndoEntry::Registry { key, value, previous }
        }
        ["task", name] if present(name) => UndoEntry::EnableTask(name),
        ["newtask", name] if present(name) => UndoEntry::DeleteTask(name),
        ["mpx", "path", value] if present(value) => UndoEntry::DefenderExclusion { kind: "Path", value },
        ["mpx", "proc", value] if present(value) => UndoEntry::DefenderExclusion { kind: "Process", value },
        ["hosts", "block"] => UndoEntry::HostsBlock,
        _ => return None,
    })
}

fn delete_saved_value(key: &str, value: &str) -> bool {
    let target = reg::user_path(key);
    if target != key {
        // A user's unloaded hive does not prove that the backed-up value is absent.
        let hive = target.splitn(3, '\\').take(2).collect::<Vec<_>>().join("\\");
        if !reg::exists(&hive, None) {
            return false;
        }
    }
    reg::delete_value(&target, value)
}

pub(crate) fn powershell_confirms_absence((ok, output): (bool, String)) -> bool {
    ok && output.trim() == "absent"
}

pub(crate) fn task_is_missing(path: &str, powershell: impl FnOnce(&str) -> (bool, String)) -> bool {
    let Some((folder, task)) = path.rsplit_once('\\') else { return false };
    if task.is_empty() {
        return false;
    }
    let folder = psq(if folder.is_empty() { r"\" } else { folder });
    let task = psq(task);
    // Ask for the exact task. Only file/path-not-found from the lookup proves absence.
    let script = format!(
        "$s=New-Object -ComObject Schedule.Service -ErrorAction Stop; $s.Connect(); \
         try {{ $null=$s.GetFolder({folder}).GetTask({task}) }} catch {{ \
             $e=$_.Exception; while ($null -ne $e) {{ \
                 if ($e.HResult -eq -2147024894 -or $e.HResult -eq -2147024893) {{ 'absent'; return }} \
                 $e=$e.InnerException \
             }}; throw \
         }}"
    );
    powershell_confirms_absence(powershell(&script))
}

pub(crate) fn restore_defender_exclusion(
    kind: &str,
    value: &str,
    mut powershell: impl FnMut(&str) -> (bool, String),
) -> bool {
    let value = psq(value);
    if powershell(&format!("Remove-MpPreference -ErrorAction Stop -Exclusion{kind} {value}")).0 {
        return true;
    }

    // A prior attempt can have removed it. A hidden or unverifiable list cannot prove absence.
    powershell_confirms_absence(powershell(&format!(
        "$p=Get-MpPreference -ErrorAction Stop; \
         if ($null -ne $p) {{ \
             $visibility = $p.PSObject.Properties['HideExclusionsFromLocalAdmins']; \
             if ($null -ne $visibility -and $null -ne $visibility.Value -and $visibility.Value -eq 0 \
                 -and $p.Exclusion{kind} -notcontains {value}) {{ 'absent' }} \
         }}"
    )))
}

/// An undo file sits in ProgramData, where another user could have planted one: only what debloat itself changes is put back.
pub(crate) fn known(entry: &UndoEntry<'_>) -> bool {
    match *entry {
        UndoEntry::Service { name, .. } => services().iter().chain(&upd_services()).any(|s| s.0.eq_ignore_ascii_case(name)),
        // debloat up to 0.8.8 wrote SubscribedContent-<id>Value, a name Windows does not read: its undo files must still work
        UndoEntry::Registry { key, value, .. } if value.starts_with("SubscribedContent-") && value.ends_with("Value") => known(&UndoEntry::Registry { key, value: &value.replace("Value", "Enabled"), previous: "-" }),
        UndoEntry::Registry { key, value, .. } => regs().into_iter().chain(ntfs_regs()).chain(bg_regs()).chain(vbs_regs()).any(|r| r.0.eq_ignore_ascii_case(key) && r.1.eq_ignore_ascii_case(value)),
        UndoEntry::EnableTask(name) => starts_with_any(name, UPD_TASKS) || starts_with_any(name, TELEMETRY_TASKS),
        UndoEntry::DeleteTask(name) => name == WINGET_TASK,
        UndoEntry::DefenderExclusion { .. } | UndoEntry::HostsBlock => true,
    }
}

pub(crate) fn restore_entry(entry: UndoEntry<'_>) -> bool {
    if !known(&entry) {
        return false;
    }
    match entry {
        // the program was uninstalled since and took its service along: nothing to put back
        UndoEntry::Service { name, mode } => winrust_common::svc::set_start(name, mode) || !winrust_common::svc::exists(name),
        UndoEntry::Registry { key, value, previous: "-" } => delete_saved_value(key, value),
        UndoEntry::Registry { key, value, previous } => {
            previous.parse().is_ok_and(|data| reg_set(key, value, data))
        }
        UndoEntry::EnableTask(name) => {
            run("schtasks.exe", &["/change", "/tn", name, "/enable"]).0 || task_enabled(name) == Some(true) || task_is_missing(name, ps)
        }
        UndoEntry::DeleteTask(name) => {
            run("schtasks.exe", &["/delete", "/tn", name, "/f"]).0 || task_is_missing(name, ps)
        }
        // Defender was removed from Windows: its cmdlets are gone too, only the registry can still hold the exclusion
        UndoEntry::DefenderExclusion { kind, value } if !winrust_common::svc::exists("WinDefend") => {
            let key = if kind == "Path" { "Paths" } else { "Processes" };
            reg::delete_value(&format!(r"HKLM\SOFTWARE\Microsoft\Windows Defender\Exclusions\{key}"), value)
        }
        UndoEntry::DefenderExclusion { kind, value } => restore_defender_exclusion(kind, value, ps),
        UndoEntry::HostsBlock => {
            let path = hosts_path();
            let ok = read_hosts(&path).is_ok_and(|text| {
                let new = strip_block(&text);
                new == text || write_hosts(&path, &new).is_ok() // without the block there is nothing to undo
            });
            let _ = run("ipconfig.exe", &["/flushdns"]);
            ok
        }
    }
}

pub(crate) fn undo_journal(path: &Path, read: io::Result<String>, mut restore: impl FnMut(UndoEntry<'_>) -> bool) -> Result<(), String> {
    let text = match read {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            println!("{}", t!("отменять нечего (нет файла отмены)", "nothing to undo (no undo file)", ar: "لا شيء للتراجع عنه (لا يوجد ملف تراجع)", ja: "元に戻すものはありません (元に戻すファイルがありません)", pt: "nada para desfazer (sem arquivo de desfazer)", zh: "没有可撤销的内容（没有撤销文件）", es: "nada que deshacer (no hay archivo para deshacer)", de: "nichts rückgängig zu machen (keine Rückgängig-Datei)", fr: "rien à annuler (aucun fichier d’annulation)", tr: "geri alınacak bir şey yok (geri alma dosyası yok)", tw: "沒有可還原的項目（找不到還原檔案）", uk: "скасовувати нічого (немає файлу скасування)", it: "niente da annullare (nessun file di annullamento)"));
            return Ok(());
        }
        Err(error) => return Err(tf!("Не удалось прочитать файл отмены {}: {error}", "Could not read undo file {}: {error}", ar: "تعذر قراءة ملف التراجع {}: {error}", ja: "元に戻すファイル {} を読み取れませんでした: {error}", pt: "Não foi possível ler o arquivo de desfazer {}: {error}", zh: "无法读取撤销文件 {}：{error}", es: "No se pudo leer el archivo para deshacer {}: {error}", de: "Rückgängig-Datei {} konnte nicht gelesen werden: {error}", fr: "Impossible de lire le fichier d’annulation {} : {error}", tr: "{} geri alma dosyası okunamadı: {error}", tw: "無法讀取還原檔案 {}：{error}", uk: "Не вдалося прочитати файл скасування {}: {error}", it: "Impossibile leggere il file di annullamento {}: {error}", path.display())),
    };
    let invalid = |line| tf!("Неверная строка {line} в файле отмены {}; файл сохранён", "Invalid line {line} in undo file {}; the file was kept", ar: "سطر غير صالح {line} في ملف التراجع {}؛ تم الاحتفاظ بالملف", ja: "元に戻すファイル {} の {line} 行目が無効です。ファイルは保持されました", pt: "Linha {line} inválida no arquivo de desfazer {}; o arquivo foi mantido", zh: "撤销文件 {} 的第 {line} 行无效，文件已保留", es: "Línea {line} no válida en el archivo para deshacer {}; el archivo se conservó", de: "Ungültige Zeile {line} in der Rückgängig-Datei {}; die Datei wurde beibehalten", fr: "Ligne {line} invalide dans le fichier d’annulation {} ; le fichier a été conservé", tr: "Geri alma dosyasında geçersiz satır {line}: {}; dosya korundu", tw: "還原檔案 {} 的第 {line} 行無效；檔案已保留", uk: "Неправильний рядок {line} у файлі скасування {}; файл збережено", it: "Riga {line} non valida nel file di annullamento {}; il file è stato conservato", path.display());
    let entries: Vec<_> = text.lines().enumerate().map(|(index, line)| {
        parse_undo_line(line).map(|entry| (line, entry)).ok_or_else(|| invalid(index + 1))
    }).collect::<Result<_, _>>()?;
    // The writer terminates each record before applying its change. A torn final record can still look valid.
    if !text.is_empty() && !text.ends_with('\n') {
        return Err(invalid(entries.len()));
    }

    let mut failed = 0;
    // The first entry for each item holds the original value, so play later entries back first.
    for (line, entry) in entries.into_iter().rev() {
        let ok = restore(entry);
        failed += !ok as u32;
        println!("{}", tf!("{0}  {1}", "{0}  {1}", ar: "{0}  {1}", ja: "{0}  {1}", pt: "{0}  {1}", zh: "{0}  {1}", es: "{0}  {1}", tw: "{0}  {1}", uk: "{0}  {1}", it: "{0}  {1}", restored(ok), line));
    }
    if failed > 0 {
        return Err(tf!("{failed} элемент(ов) не восстановлено; файл отмены сохранён в {}", "{failed} item(s) not restored; the undo file is kept at {}", ar: "لم تُستعد {failed} عنصر(ات)؛ يُحتفظ بملف التراجع في {}", ja: "{failed} 件を元に戻せませんでした。元に戻すファイルは {} に残っています", pt: "{failed} item(ns) não restaurado(s); o arquivo de desfazer foi mantido em {}", zh: "{failed} 项未能恢复；撤销文件保留在 {}", es: "{failed} elemento(s) sin restaurar; el archivo para deshacer se conserva en {}", de: "{failed} Element(e) nicht wiederhergestellt; die Rückgängig-Datei bleibt unter {} erhalten", fr: "{failed} élément(s) non restauré(s) ; le fichier d’annulation est conservé dans {}", tr: "{failed} öğe geri yüklenemedi; geri alma dosyası burada: {}", tw: "{failed} 個項目未能還原；還原檔案已保留於 {}", uk: "{failed} ел. не відновлено; файл скасування збережено в {}", it: "{failed} elementi non ripristinati; il file di annullamento è conservato in {}", path.display()));
    }
    fs::remove_file(path).map_err(|e| e.to_string())?;
    println!("{}", t!("\nВсё восстановлено (службы снова запустятся после перезагрузки или вручную).", "\nRestored (services start again after a reboot or by hand).", ar: "\nتمت الاستعادة (تبدأ الخدمات مجددًا بعد إعادة التشغيل أو يدويًا).", ja: "\n復元しました (サービスは再起動後、または手動で再び開始されます)。", pt: "\nRestaurado (os serviços voltam a iniciar após reiniciar ou manualmente).", zh: "\n已恢复（服务会在重启后或手动启动时重新运行）。", es: "\nRestaurado (los servicios vuelven a iniciarse tras reiniciar o a mano).", de: "\nWiederhergestellt (Dienste starten nach einem Neustart oder von Hand wieder).", fr: "\nRestauré (les services redémarreront après un redémarrage ou manuellement).", tr: "\nGeri yüklendi (hizmetler yeniden başlatınca veya elle çalışır).", tw: "\n已全部還原（服務將在重新啟動或手動啟動後再次執行）。", uk: "\nУсе відновлено (служби знову запустяться після перезавантаження або вручну).", it: "\nRipristinato (i servizi ripartono dopo un riavvio o avviandoli a mano)."));
    Ok(())
}

pub(crate) fn undo(g: Group) -> Result<(), String> {
    let path = undo_path(g);
    undo_journal(&path, fs::read_to_string(&path), restore_entry)
}

