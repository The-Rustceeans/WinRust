//! Check that a registry export belongs to one folder verb before replaying it.
const HEADER: &str = "Windows Registry Editor Version 5.00";

pub(crate) fn export_sid(data: &[u8], verb: &str) -> Option<String> {
    let bytes = data.strip_prefix(&[0xff, 0xfe])?;
    let (pairs, extra) = bytes.as_chunks::<2>();
    if !extra.is_empty() {
        return None;
    }
    let words: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
    let text = String::from_utf16(&words).ok()?;
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return None;
    }
    let hku = r"HKEY_USERS\";
    let mut sid: Option<String> = None;
    let mut found_root = false;
    for line in lines {
        let Some(section) = line.trim_start().strip_prefix('[') else { continue };
        let section = section.trim_end().strip_suffix(']')?;
        let head = section.get(..hku.len())?;
        if !head.eq_ignore_ascii_case(hku) {
            return None;
        }
        let rest = &section[hku.len()..];
        let (key_sid, after_sid) = rest.split_once('\\')?;
        if !winrust_common::reg::valid_sid(key_sid) {
            return None;
        }
        let vhead = after_sid.get(..verb.len())?;
        let tail = &after_sid[verb.len()..];
        if !vhead.eq_ignore_ascii_case(verb) || (!tail.is_empty() && !tail.starts_with('\\')) {
            return None;
        }
        match &sid {
            Some(prev) if !prev.eq_ignore_ascii_case(key_sid) => return None,
            Some(_) => {}
            None => sid = Some(key_sid.to_string()),
        }
        found_root |= tail.is_empty();
    }
    found_root.then_some(sid?)
}

pub(crate) fn resolve_target_sid(saved: Option<&str>, export_sids: &[String], session: Option<&str>) -> Option<String> {
    if let Some(s) = saved.filter(|s| winrust_common::reg::valid_sid(s)) {
        return Some(s.to_string());
    }
    let mut unique: Option<&str> = None;
    for s in export_sids.iter().map(String::as_str).filter(|s| winrust_common::reg::valid_sid(s)) {
        match unique {
            Some(prev) if !prev.eq_ignore_ascii_case(s) => return None,
            Some(_) => {}
            None => unique = Some(s),
        }
    }
    unique.or_else(|| session.filter(|s| winrust_common::reg::valid_sid(s))).map(str::to_string)
}

pub(crate) fn retarget(data: &[u8], user: &str, verb: &str) -> Result<Vec<u8>, String> {
    let bytes = data.strip_prefix(&[0xff, 0xfe]).ok_or(winrust_common::t!("expected a UTF-16 registry export", "expected a UTF-16 registry export", ar: "كان المتوقع ملف تصدير سجل بترميز UTF-16", tw: "登錄匯出檔必須使用 UTF-16 編碼", uk: "очікувався експорт реєстру у форматі UTF-16", es: "se esperaba una exportación del Registro en UTF-16", it: "era attesa un'esportazione del registro in UTF-16"))?;
    let (pairs, extra) = bytes.as_chunks::<2>();
    if !extra.is_empty() {
        return Err(winrust_common::t!("truncated registry export", "truncated registry export", ar: "ملف تصدير السجل مقتطع", tw: "登錄匯出檔不完整", uk: "обрізаний експорт реєстру", es: "exportación del Registro truncada", it: "esportazione del registro troncata").into());
    }
    let words: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
    let text = String::from_utf16(&words).map_err(|e| e.to_string())?;

    let old_root = format!(r"HKEY_CURRENT_USER\{verb}");
    let root = format!(r"HKEY_USERS\{user}\{verb}");
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(winrust_common::t!("invalid registry export header", "invalid registry export header", ar: "ترويسة ملف تصدير السجل غير صالحة", tw: "登錄匯出檔的標頭無效", uk: "неприпустимий заголовок експорту реєстру", es: "cabecera de exportación del Registro no válida", it: "intestazione dell'esportazione del registro non valida").into());
    }
    let mut output = format!("{HEADER}\r\n");
    let mut found_root = false;
    for line in lines {
        if let Some(section) = line.trim_start().strip_prefix('[') {
            let section = section.trim_end().strip_suffix(']').ok_or(winrust_common::t!("invalid registry key section", "invalid registry key section", ar: "قسم مفتاح السجل غير صالح", tw: "登錄機碼區段無效", uk: "неприпустимий розділ ключа реєстру", es: "sección de clave del Registro no válida", it: "sezione di chiave del registro non valida"))?;
            let suffix = [&root, &old_root].iter().find_map(|prefix| {
                let head = section.get(..prefix.len())?;
                let tail = &section[prefix.len()..];
                (head.eq_ignore_ascii_case(prefix) && (tail.is_empty() || tail.starts_with('\\'))).then_some(tail)
            }).ok_or(winrust_common::t!("registry export targets a different account or folder verb", "registry export targets a different account or folder verb", ar: "يستهدف ملف تصدير السجل حسابًا مختلفًا أو أمر مجلد مختلفًا", tw: "登錄匯出檔指定了不同的帳戶或資料夾操作", uk: "експорт реєстру призначений для іншого облікового запису або дії теки", es: "la exportación del Registro apunta a otra cuenta o verbo de carpeta", it: "l'esportazione del registro riguarda un altro account o un altro verbo delle cartelle"))?;
            found_root |= suffix.is_empty();
            output.push_str(&format!("[{root}{suffix}]"));
        } else {
            output.push_str(line);
        }
        output.push_str("\r\n");
    }
    if !found_root {
        return Err(winrust_common::t!("registry export is missing its root key", "registry export is missing its root key", ar: "ينقص ملف تصدير السجل مفتاحه الجذري", tw: "登錄匯出檔缺少根機碼", uk: "в експорті реєстру відсутній кореневий ключ", es: "a la exportación del Registro le falta su clave raíz", it: "nell'esportazione del registro manca la chiave radice").into());
    }
    Ok([0xff, 0xfe].into_iter().chain(output.encode_utf16().flat_map(u16::to_le_bytes)).collect())
}

pub(crate) enum RegistryString {
    Absent,
    Text(String),
    OtherType,
}

impl RegistryString {
    pub(crate) fn allows_direct_command(&self) -> bool {
        match self {
            Self::Absent => true,
            Self::Text(value) => value.is_empty(),
            Self::OtherType => false,
        }
    }
}

pub(crate) fn uses_executable(command: &str, executable: &str) -> bool {
    let command = command.trim_start_matches([' ', '\t']);
    let path = if let Some(quoted) = command.strip_prefix('"') {
        let Some((path, rest)) = quoted.split_once('"') else { return false };
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            return false;
        }
        path
    } else {
        command.split([' ', '\t']).next().unwrap_or_default()
    };
    path.eq_ignore_ascii_case(executable)
}

pub(crate) fn restore_export<P>(
    data: &[u8],
    user: &str,
    verb: &str,
    stage: impl FnOnce(Vec<u8>) -> Result<P, String>,
    clear: impl FnOnce() -> Result<(), String>,
    import: impl FnOnce(P) -> Result<(), String>,
) -> Result<(), String> {
    // Validate and stage the replacement before removing the current binding.
    let staged = stage(retarget(data, user, verb)?)?;
    clear()?;
    import(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const SID: &str = "S-1-5-21-123";
    const VERB: &str = r"Software\Classes\Directory\shell\open";

    fn export(sections: &str) -> Vec<u8> {
        [0xff, 0xfe].into_iter()
            .chain(format!("{HEADER}\r\n\r\n{sections}\r\n").encode_utf16().flat_map(u16::to_le_bytes))
            .collect()
    }

    #[test]
    fn a_nonempty_or_unrecognized_delegate_takes_precedence_over_ownership() {
        assert!(RegistryString::Absent.allows_direct_command());
        assert!(RegistryString::Text(String::new()).allows_direct_command());
        assert!(!RegistryString::Text("{3a1dc30d-1e33-4c77-8118-b6c6e6b71e2b}".into()).allows_direct_command());
        assert!(!RegistryString::OtherType.allows_direct_command());
    }

    #[test]
    fn matches_the_executable_even_with_argument_spacing() {
        let exe = r"C:\Program Files\rust-explorer\rust-explorer.exe";
        assert!(uses_executable(&format!(" \t\"{exe}\"  \t\"%1\""), exe));
        assert!(uses_executable(&format!("\"{}\" --open \"%1\"", exe.to_uppercase()), exe));
        assert!(!uses_executable(&format!("\"{exe}.old\" \"%1\""), exe));
        assert!(!uses_executable(&format!("other.exe \"{exe}\""), exe));
        assert!(!uses_executable(&format!("\"{exe}\".old \"%1\""), exe));
        assert!(uses_executable(r"C:\WinRust\rust-explorer.exe  %1", r"C:\WinRust\rust-explorer.exe"));
    }

    #[test]
    fn redirects_a_legacy_hkcu_backup_to_the_signed_in_user() {
        let source = export(&format!("[HKEY_CURRENT_USER\\{VERB}]\r\n\r\n[HKEY_CURRENT_USER\\{VERB}\\command]\r\n@=\"custom\""));
        let expected = export(&format!("[HKEY_USERS\\{SID}\\{VERB}]\r\n\r\n[HKEY_USERS\\{SID}\\{VERB}\\command]\r\n@=\"custom\""));
        assert_eq!(retarget(&source, SID, VERB).unwrap(), expected);
        assert_eq!(retarget(&expected, SID, VERB).unwrap(), expected);
    }

    #[test]
    fn rejects_exports_outside_the_requested_verb() {
        for key in [format!(r"HKEY_USERS\S-1-5-21-456\{VERB}"),
            format!(r"HKEY_CURRENT_USER\{VERB}Extra"),
            format!(r"-HKEY_CURRENT_USER\{VERB}"),
            format!(r"HKEY_CURRENT_USER\{VERB}\command")]
        {
            let source = export(&format!("[{key}]"));
            assert!(retarget(&source, SID, VERB).is_err(), "{key}");
        }
    }

    #[test]
    fn a_corrupt_or_unwritable_backup_leaves_the_current_key_in_place() {
        assert!(retarget(&[], SID, VERB).is_err());
        let result = restore_export::<()>(&[0xff, 0xfe, 1], SID, VERB,
            |_| panic!("staged invalid backup"), || panic!("cleared key"), |_| panic!("imported backup"));
        assert!(result.is_err());
        let source = export(&format!("[HKEY_CURRENT_USER\\{VERB}]"));
        let result = restore_export::<()>(&source, SID, VERB,
            |_| Err("disk full".into()), || panic!("cleared key"), |_| panic!("imported backup"));
        assert_eq!(result, Err("disk full".into()));
    }

    #[test]
    fn failed_delete_skips_import_and_failed_import_can_be_retried() {
        let source = export(&format!("[HKEY_CURRENT_USER\\{VERB}]"));
        let error = restore_export(&source, SID, VERB, Ok,
            || Err("cannot remove current key".into()), |_| panic!("imported backup"));
        assert_eq!(error, Err("cannot remove current key".into()));
        let actions = RefCell::new(Vec::new());
        for result in [Err("cannot import backup".into()), Ok(())] {
            assert_eq!(restore_export(&source, SID, VERB,
                |data| { actions.borrow_mut().push("stage"); Ok(data) },
                || { actions.borrow_mut().push("clear"); Ok(()) },
                |_| { actions.borrow_mut().push("import"); result.clone() }), result);
        }
        assert_eq!(actions.into_inner(), ["stage", "clear", "import", "stage", "clear", "import"]);
    }

    #[test]
    fn export_sid_accepts_single_valid_hku_sid_and_rejects_bad_exports() {
        let ok = export(&format!("[HKEY_USERS\\{SID}\\{VERB}]\r\n\r\n[HKEY_USERS\\{SID}\\{VERB}\\command]\r\n@=\"custom\""));
        assert_eq!(export_sid(&ok, VERB).as_deref(), Some(SID));
        let hkcu = export(&format!("[HKEY_CURRENT_USER\\{VERB}]"));
        assert_eq!(export_sid(&hkcu, VERB), None);
        for bad in ["not-a-sid", "S-1-S", "S-1--", "S-1-5-21-1001-", &format!("{SID}_Classes")] {
            let bad_export = export(&format!("[HKEY_USERS\\{bad}\\{VERB}]"));
            assert_eq!(export_sid(&bad_export, VERB), None, "{bad}");
        }
        let wrong_verb = export(&format!("[HKEY_USERS\\{SID}\\{VERB}Extra]"));
        assert_eq!(export_sid(&wrong_verb, VERB), None);
        let no_root = export(&format!("[HKEY_USERS\\{SID}\\{VERB}\\command]"));
        assert_eq!(export_sid(&no_root, VERB), None);
        let mixed = export(&format!("[HKEY_USERS\\{SID}\\{VERB}]\r\n[HKEY_USERS\\S-1-5-21-999\\{VERB}\\command]"));
        assert_eq!(export_sid(&mixed, VERB), None);
    }

    #[test]
    fn resolve_target_sid_prefers_saved_then_export_then_session() {
        let user_a = "S-1-5-21-1001".to_string();
        let user_b = "S-1-5-21-1002";
        assert_eq!(resolve_target_sid(Some("S-1-5-21-1000"), std::slice::from_ref(&user_a), Some(user_b)).as_deref(), Some("S-1-5-21-1000"));
        assert_eq!(resolve_target_sid(Some("invalid"), std::slice::from_ref(&user_a), Some(user_b)).as_deref(), Some("S-1-5-21-1001"));
        assert_eq!(resolve_target_sid(None, &[String::from("bad"), user_a.clone()], Some(user_b)).as_deref(), Some("S-1-5-21-1001"));
        assert_eq!(resolve_target_sid(None, &[user_a, String::from("S-1-5-21-1003")], Some(user_b)), None);
        assert_eq!(resolve_target_sid(None, &[], Some(user_b)).as_deref(), Some(user_b));
        assert_eq!(resolve_target_sid(Some("bad"), &[String::from("bad")], Some("S-1-S")), None);
    }
}
