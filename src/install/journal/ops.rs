//! File-backed journal operations and entry playback (also a test target, std + winrust-common only).
use std::{fs, io::Write, path::Path};
use winrust_common::{journal::Entry, tf};

pub(crate) fn entries_at(file: &Path) -> Result<Vec<Entry>, String> {
    let path = file.display();
    let text = fs::read_to_string(file).map_err(|e| format!("{path}: {e}"))?;
    winrust_common::journal::parse_all(&text)
        .map_err(|line| tf!("{path}: повреждена строка журнала {line}", "{path}: invalid journal record on line {line}", ar: "{path}: سجل غير صالح في دفتر اليومية في السطر {line}", ja: "{path}: {line} 行目のジャーナル レコードが無効です", pt: "{path}: registro de diário inválido na linha {line}", zh: "{path}：第 {line} 行的日志记录无效", es: "{path}: registro del diario no válido en la línea {line}", de: "{path}: ungültiger Journaleintrag in Zeile {line}", fr: "{path} : enregistrement de journal invalide à la ligne {line}", tr: "{path}: {line} satırında geçersiz günlük kaydı", tw: "{path}：第 {line} 行的異動日誌記錄無效", uk: "{path}: пошкоджений рядок журналу {line}", pl: "{path}: nieprawidłowy wpis dziennika w wierszu {line}"))
}

fn cut_file(path: &Path, len: u64) {
    let _ = fs::OpenOptions::new().write(true).open(path).and_then(|f| {
        f.set_len(len)?;
        f.sync_all()
    });
}

/// Writes `e` down before the change it describes; a value already in the journal keeps its original.
/// Returns the previous file length when a new line was appended, or `None` when `e` was already present.
fn record_entry(path: &Path, e: Entry) -> Result<Option<u64>, String> {
    if entries_at(path)?.iter().any(|x| x.same(&e)) {
        return Ok(None);
    }
    let line = e.line().ok_or(tf!("не могу сохранить старое значение: {e:?}", "cannot save the old value: {e:?}", ar: "لا يمكن حفظ القيمة القديمة: {e:?}", ja: "古い値を保存できません: {e:?}", pt: "não foi possível salvar o valor antigo: {e:?}", zh: "无法保存旧值：{e:?}", es: "no se puede guardar el valor anterior: {e:?}", de: "Der alte Wert kann nicht gespeichert werden: {e:?}", fr: "impossible d’enregistrer l’ancienne valeur : {e:?}", tr: "Eski değer kaydedilemiyor: {e:?}", tw: "無法儲存舊值：{e:?}", uk: "не вдалося зберегти старе значення: {e:?}", pl: "nie można zapisać poprzedniej wartości: {e:?}"))?;
    let mut f = fs::OpenOptions::new().append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let before = f.metadata().map_err(|e| format!("{}: {e}", path.display()))?.len();
    if let Err(e) = writeln!(f, "{line}").and_then(|_| f.sync_all()) {
        drop(f);
        cut_file(path, before);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(Some(before))
}

/// Appends `e` to the journal before running `op`, truncating back to the previous length if `op` fails.
/// A pre-existing entry for the same key or service is never removed when `op` fails.
pub(crate) fn record_and_apply(path: &Path, e: Entry, op: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let before = record_entry(path, e)?;
    let res = op();
    if res.is_err() {
        if let Some(len) = before {
            cut_file(path, len);
        }
    }
    res
}

fn ucpd_soft(name: &str, err: String, on_soft: &mut dyn FnMut(&str, Result<(), String>)) -> Result<(), String> {
    // UCPD denies this cosmetic value: never block uninstall (#299)
    if !name.eq_ignore_ascii_case("SearchboxTaskbarMode") {
        return Err(err);
    }
    on_soft(name, Err(err));
    Ok(())
}

pub(crate) fn restore_with(
    e: &Entry,
    mut run_cmd: impl FnMut(&str, &[&str]) -> Result<(), String>,
    mut read_reg: impl FnMut(&str, &str) -> Result<Option<(String, String)>, String>,
    mut on_soft: impl FnMut(&str, Result<(), String>),
) -> Result<(), String> {
    match e {
        // the change itself may have failed: a value that is not there is already restored
        Entry::Reg { key, name, old: None } => run_cmd("reg", &["delete", key, "/v", name, "/f"]).or_else(|e| {
            if matches!(read_reg(key, name), Ok(None)) {
                Ok(())
            } else {
                ucpd_soft(name, e, &mut on_soft)
            }
        }),
        Entry::Reg { key, name, old: Some((ty, d)) } => run_cmd("reg", &["add", key, "/v", name, "/t", ty, "/d", d, "/f"]).or_else(|e| ucpd_soft(name, e, &mut on_soft)),
        // stripped builds may have lost the service since: nothing to restore
        Entry::Svc { name, mode } => run_cmd("sc.exe", &["config", name, "start=", mode]).or_else(|e| if run_cmd("sc.exe", &["query", name]).is_err() { Ok(()) } else { Err(e) }),
    }
}

/// Opens a journal file at `path`, seeding a missing one with `legacy()`.
pub(crate) fn open_at(path: &Path, legacy: impl FnOnce() -> Vec<Entry>) -> Result<(), String> {
    match fs::metadata(path) {
        Ok(_) => {
            entries_at(path)?;
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            let text: String = legacy().iter().filter_map(Entry::line).map(|l| l + "\n").collect();
            let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            f.write_all(text.as_bytes()).and_then(|_| f.sync_all())
                .map_err(|e| format!("{}: {e}", path.display()))
        }
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Leaves the journal file on disk, empty and synced, so a retry does not mistake a missing file for a pre-journal install.
pub(crate) fn clear_file(path: &Path) -> Result<(), String> {
    let f = fs::OpenOptions::new().write(true).truncate(true).open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.sync_all().map_err(|e| format!("{}: {e}", path.display()))
}

/// Deletes the journal file (and its parent directory when empty) only after uninstall cleanup finished cleanly.
pub(crate) fn remove_if_clean(path: &Path, clean: bool) {
    if !clean {
        return;
    }
    let _ = fs::remove_file(path);
    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir(dir); // only when empty
    }
}

/// Puts everything back, newest first. Nothing is taken out of the journal here, so a retry can finish.
pub(crate) fn play_back_with(path: &Path, mut restore_entry: impl FnMut(&Entry) -> Result<(), String>) -> Result<(), String> {
    let errs: Vec<String> = entries_at(path)?.iter().rev().filter_map(|e| restore_entry(e).err()).collect();
    if !errs.is_empty() {
        return Err(errs.join("; "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    const SB_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search";
    const SH_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe";

    fn temp_journal(content: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("winrust-install-journal-{}-{id}.txt", std::process::id()));
        fs::write(&path, content).unwrap();
        path
    }

    fn reg(key: &str, name: &str, old: Option<(&str, &str)>) -> Entry {
        Entry::Reg { key: key.into(), name: name.into(), old: old.map(|(t, d)| (t.into(), d.into())) }
    }

    #[test]
    fn restore_old_none_soft_warns_for_searchbox_when_ucpd_blocks_delete() {
        let entry = reg(SB_KEY, "SearchboxTaskbarMode", None);
        let mut warnings = Vec::new();
        let res = restore_with(
            &entry,
            |prog, args| {
                assert_eq!(prog, "reg");
                assert_eq!(args, ["delete", SB_KEY, "/v", "SearchboxTaskbarMode", "/f"]);
                Err("ERROR: Access is denied.".into())
            },
            |_, _| Ok(Some(("REG_DWORD".into(), "0".into()))),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Ok(()));
        assert_eq!(warnings, vec![("SearchboxTaskbarMode".into(), Err("ERROR: Access is denied.".into()))]);

        // Also soft-warns when reg_get itself fails to confirm absence, and matches case-insensitively.
        let mut warnings = Vec::new();
        let res = restore_with(
            &reg(SB_KEY, "searchboxtaskbarmode", None),
            |_, _| Err("denied".into()),
            |_, _| Err("read denied".into()),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Ok(()));
        assert_eq!(warnings, vec![("searchboxtaskbarmode".into(), Err("denied".into()))]);
    }

    #[test]
    fn restore_old_none_succeeds_silently_when_value_is_already_absent() {
        let mut warnings = Vec::new();
        for name in ["SearchboxTaskbarMode", "Debugger"] {
            let entry = reg(SB_KEY, name, None);
            let res = restore_with(
                &entry,
                |_, _| Err("not found".into()),
                |_, _| Ok(None),
                |what, r| warnings.push((what.to_string(), r)),
            );
            assert_eq!(res, Ok(()));
        }
        assert!(warnings.is_empty());
    }

    #[test]
    fn restore_old_none_returns_error_for_other_registry_values() {
        let entry = reg(SH_KEY, "Debugger", None);
        let mut warnings = Vec::new();
        let res = restore_with(
            &entry,
            |_, _| Err("access denied".into()),
            |_, _| Ok(Some(("REG_SZ".into(), "cmd.exe /c exit".into()))),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Err("access denied".into()));
        assert!(warnings.is_empty());

        let res = restore_with(
            &entry,
            |_, _| Err("access denied".into()),
            |_, _| Err("query failed".into()),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Err("access denied".into()));
        assert!(warnings.is_empty());
    }

    #[test]
    fn restore_old_some_soft_warns_only_for_searchbox() {
        let mut warnings = Vec::new();
        let res = restore_with(
            &reg(SB_KEY, "SearchboxTaskbarMode", Some(("REG_DWORD", "2"))),
            |prog, args| {
                assert_eq!(prog, "reg");
                assert_eq!(args, ["add", SB_KEY, "/v", "SearchboxTaskbarMode", "/t", "REG_DWORD", "/d", "2", "/f"]);
                Err("denied".into())
            },
            |_, _| panic!("reg_get must not run on old: Some"),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Ok(()));
        assert_eq!(warnings, vec![("SearchboxTaskbarMode".into(), Err("denied".into()))]);

        let mut warnings = Vec::new();
        let res = restore_with(
            &reg(SH_KEY, "Debugger", Some(("REG_SZ", "old.exe"))),
            |_, _| Err("denied".into()),
            |_, _| panic!("reg_get must not run on old: Some"),
            |what, r| warnings.push((what.to_string(), r)),
        );
        assert_eq!(res, Err("denied".into()));
        assert!(warnings.is_empty());
    }

    #[test]
    fn restore_svc_ignores_missing_service_and_propagates_existing_service_error() {
        let entry = Entry::Svc { name: "WSearch".into(), mode: "delayed-auto".into() };
        assert_eq!(
            restore_with(
                &entry,
                |prog, args| {
                    assert_eq!(prog, "sc.exe");
                    if args[0] == "config" { Err("missing".into()) } else { Err("1060".into()) }
                },
                |_, _| panic!("reg_get must not run for svc"),
                |_, _| panic!("soft must not run for svc"),
            ),
            Ok(())
        );
        assert_eq!(
            restore_with(
                &entry,
                |_, args| if args[0] == "config" { Err("denied".into()) } else { Ok(()) },
                |_, _| panic!("reg_get must not run for svc"),
                |_, _| panic!("soft must not run for svc"),
            ),
            Err("denied".into())
        );
    }

    #[test]
    fn record_and_apply_truncates_newly_appended_line_when_op_fails() {
        let path = temp_journal("");
        let entry = reg(SB_KEY, "SearchboxTaskbarMode", None);
        let err = record_and_apply(&path, entry, || {
            assert_eq!(fs::read_to_string(&path).unwrap(), format!("reg|{SB_KEY}|SearchboxTaskbarMode|-\n"));
            Err("ERROR: Access is denied.".into())
        });
        assert_eq!(err, Err("ERROR: Access is denied.".into()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn record_and_apply_keeps_prior_entries_when_new_entry_op_fails() {
        let first = format!("svc|WSearch|delayed-auto\nreg|{SH_KEY}|Debugger|-\n");
        let path = temp_journal(&first);
        let err = record_and_apply(&path, reg(SB_KEY, "SearchboxTaskbarMode", None), || {
            assert_eq!(fs::read_to_string(&path).unwrap(), format!("{first}reg|{SB_KEY}|SearchboxTaskbarMode|-\n"));
            Err("denied".into())
        });
        assert_eq!(err, Err("denied".into()));
        assert_eq!(fs::read_to_string(&path).unwrap(), first);

        // A later successful write appends cleanly after the preserved entries.
        record_and_apply(&path, reg(SB_KEY, "SearchboxTaskbarMode", Some(("REG_DWORD", "2"))), || Ok(())).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{first}reg|{SB_KEY}|SearchboxTaskbarMode|REG_DWORD|2\n")
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn record_and_apply_never_deletes_preexisting_entry_when_op_fails() {
        let initial = format!("svc|WSearch|delayed-auto\nreg|{SB_KEY}|SearchboxTaskbarMode|REG_DWORD|2\n");
        let path = temp_journal(&initial);

        // Same registry value (even different casing and new old-value) must not append or truncate on failure.
        let err = record_and_apply(&path, reg(&SB_KEY.to_lowercase(), "searchboxtaskbarmode", None), || {
            assert_eq!(fs::read_to_string(&path).unwrap(), initial);
            Err("denied".into())
        });
        assert_eq!(err, Err("denied".into()));
        assert_eq!(fs::read_to_string(&path).unwrap(), initial);

        // Same service (case-insensitive) must also remain intact on failure.
        let err = record_and_apply(&path, Entry::Svc { name: "wsearch".into(), mode: "disabled".into() }, || {
            Err("sc failed".into())
        });
        assert_eq!(err, Err("sc failed".into()));
        assert_eq!(fs::read_to_string(&path).unwrap(), initial);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn record_and_apply_rejects_unserializable_and_corrupt_journal_before_op() {
        let path = temp_journal("");
        let err = record_and_apply(&path, reg(SH_KEY, "Bad", Some(("REG_BINARY", "00ff"))), || {
            panic!("op must not run when entry cannot be serialized");
        });
        assert!(err.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_file(path);

        let corrupt = temp_journal("garbage\n");
        let err = record_and_apply(&corrupt, reg(SH_KEY, "Debugger", None), || {
            panic!("op must not run when journal is corrupt");
        });
        assert!(err.is_err());
        assert_eq!(fs::read_to_string(&corrupt).unwrap(), "garbage\n");
        let _ = fs::remove_file(corrupt);
    }

    #[test]
    fn play_back_runs_newest_first_and_completes_when_searchbox_old_none_soft_warns() {
        let content = format!(
            "svc|WSearch|delayed-auto\nreg|{SH_KEY}|Debugger|-\nreg|{SB_KEY}|SearchboxTaskbarMode|-\n"
        );
        let path = temp_journal(&content);
        let mut order = Vec::new();
        let mut warnings = Vec::new();
        play_back_with(&path, |entry| {
            order.push(entry.clone());
            restore_with(
                entry,
                |prog, args| {
                    if prog == "reg" && args.contains(&"SearchboxTaskbarMode") {
                        Err("ERROR: Access is denied.".into())
                    } else {
                        Ok(())
                    }
                },
                |_, _| Ok(Some(("REG_DWORD".into(), "0".into()))),
                |what, r| warnings.push((what.to_string(), r)),
            )
        })
        .unwrap();
        assert_eq!(order, vec![
            reg(SB_KEY, "SearchboxTaskbarMode", None),
            reg(SH_KEY, "Debugger", None),
            Entry::Svc { name: "WSearch".into(), mode: "delayed-auto".into() },
        ]);
        assert_eq!(warnings, vec![("SearchboxTaskbarMode".into(), Err("ERROR: Access is denied.".into()))]);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn interrupted_uninstall_keeps_empty_journal_so_retry_never_replays_legacy_defaults() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("winrust-uninstall-retry-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&root);
        let jdir = root.join("journal");
        let jpath = jdir.join("rust-search.txt");
        let exe = root.join("rs.exe");
        fs::create_dir_all(&root).unwrap();
        fs::write(&exe, b"placeholder").unwrap();

        open_at(&jpath, || vec![Entry::Svc { name: "WSearch".into(), mode: "disabled".into() }]).unwrap();
        let mut restored = Vec::new();
        play_back_with(&jpath, |e| {
            restored.push(e.clone());
            Ok(())
        }).unwrap();
        clear_file(&jpath).unwrap();
        assert_eq!(restored, vec![Entry::Svc { name: "WSearch".into(), mode: "disabled".into() }]);

        // Interrupted before rs.exe was deleted: the empty journal stays on disk.
        remove_if_clean(&jpath, !exe.is_file());
        assert!(jpath.is_file());
        assert_eq!(fs::read_to_string(&jpath).unwrap(), "");

        // Retry opens the empty journal without invoking legacy() or replaying defaults.
        open_at(&jpath, || panic!("legacy defaults must not be synthesized after restore")).unwrap();
        let mut retry = Vec::new();
        play_back_with(&jpath, |e| {
            retry.push(e.clone());
            Ok(())
        }).unwrap();
        assert!(retry.is_empty());

        // Failed uninstall step keeps the empty journal even if rs.exe is already gone.
        fs::remove_file(&exe).unwrap();
        remove_if_clean(&jpath, false);
        assert!(jpath.is_file());

        // Clean finish removes the empty journal and its empty directory.
        remove_if_clean(&jpath, !exe.is_file());
        assert!(!jpath.exists());
        assert!(!jdir.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
