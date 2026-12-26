//! Pure CLI argument parser for `--wintools=...` / `--wintools <list>` (tested via `[[test]] cli-wintools`).
use winrust_common::wintools::WtSelection;

pub(crate) const VALID_WT_LIST: &str = "notepad, calc, regedit, events, devices, disks, player, notify, all";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WtArgError {
    MissingValue,
    InvalidTool(String),
}

/// Extract `--wintools=<list>` or `--wintools <list>` from `args`, returning the parsed selection (if any)
/// and the remaining arguments in order.
pub(crate) fn extract_wintools_arg(args: &[String]) -> Result<(Option<WtSelection>, Vec<&str>), WtArgError> {
    let mut selected = None;
    let mut rest = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if let Some(val) = a.strip_prefix("--wintools=") {
            selected = Some(parse_value(val)?);
        } else if a == "--wintools" {
            let Some(next) = args.get(i + 1).map(String::as_str) else {
                return Err(WtArgError::MissingValue);
            };
            if next.starts_with('-') {
                return Err(WtArgError::MissingValue);
            }
            selected = Some(parse_value(next)?);
            i += 1;
        } else {
            rest.push(a);
        }
        i += 1;
    }
    Ok((selected, rest))
}

fn parse_value(raw: &str) -> Result<WtSelection, WtArgError> {
    WtSelection::parse_list(raw).map_err(|bad| {
        if bad.is_empty() {
            WtArgError::MissingValue
        } else {
            WtArgError::InvalidTool(bad)
        }
    })
}

pub(crate) fn format_wintools_error(err: &WtArgError) -> String {
    match err {
        WtArgError::MissingValue => winrust_common::tf!(
            "укажите приложения после --wintools ({})",
            "specify apps after --wintools ({})",
            ja: "--wintools の後にアプリを指定してください ({})",
            pt: "especifique os apps após --wintools ({})",
            zh: "请在 --wintools 后指定应用（{}）",
            cs: "zadejte aplikace za --wintools ({})",
            es: "indica las aplicaciones después de --wintools ({})",
            de: "Apps nach --wintools angeben ({})",
            fr: "indiquez des applications après --wintools ({})",
            tr: "--wintools sonrasında uygulamaları belirtin ({})",
            tw: "請在 --wintools 後指定應用程式（{}）",
            ko: "--wintools 뒤에 앱을 지정하세요 ({})",
            uk: "вкажіть програми після --wintools ({})",
            it: "indica le app dopo --wintools ({})",
            VALID_WT_LIST
        ),
        WtArgError::InvalidTool(bad) => winrust_common::tf!(
            "неизвестное приложение wintools: {bad} (доступны: {VALID_WT_LIST})",
            "unknown wintools app: {bad} (available: {VALID_WT_LIST})",
            ja: "不明な wintools アプリ: {bad} (利用可能: {VALID_WT_LIST})",
            pt: "app wintools desconhecido: {bad} (disponíveis: {VALID_WT_LIST})",
            zh: "未知的 wintools 应用：{bad}（可用：{VALID_WT_LIST}）",
            cs: "neznámá aplikace wintools: {bad} (dostupné: {VALID_WT_LIST})",
            es: "aplicación wintools desconocida: {bad} (disponibles: {VALID_WT_LIST})",
            de: "unbekannte wintools-App: {bad} (verfügbar: {VALID_WT_LIST})",
            fr: "application wintools inconnue : {bad} (disponibles : {VALID_WT_LIST})",
            tr: "bilinmeyen wintools uygulaması: {bad} (kullanılabilir: {VALID_WT_LIST})",
            tw: "未知的 wintools 應用程式：{bad}（可用：{VALID_WT_LIST}）",
            ko: "알 수 없는 wintools 앱: {bad} (사용 가능: {VALID_WT_LIST})",
            uk: "невідома програма wintools: {bad} (доступні: {VALID_WT_LIST})",
            it: "app wintools sconosciuta: {bad} (disponibili: {VALID_WT_LIST})"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::wintools::WtTool;

    fn owned(words: &[&str]) -> Vec<String> {
        words.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_equals_and_space_forms_and_preserves_other_args() {
        let a = owned(&["install", "wintools", "--wintools=notepad,calc", "--yes"]);
        let (sel, rest) = extract_wintools_arg(&a).unwrap();
        assert_eq!(sel, Some(WtSelection::EMPTY.with(WtTool::Notepad, true).with(WtTool::Calc, true)));
        assert_eq!(rest, vec!["install", "wintools", "--yes"]);

        let b = owned(&["install", "--wintools", "events,notify", "wintools", "--yes"]);
        let (sel, rest) = extract_wintools_arg(&b).unwrap();
        assert_eq!(sel, Some(WtSelection::EMPTY.with(WtTool::Events, true).with(WtTool::Notify, true)));
        assert_eq!(rest, vec!["install", "wintools", "--yes"]);

        let c = owned(&["install", "wintools", "--yes"]);
        let (sel, rest) = extract_wintools_arg(&c).unwrap();
        assert_eq!(sel, None);
        assert_eq!(rest, vec!["install", "wintools", "--yes"]);

        let d = owned(&["install", "wintools", "--wintools=all", "--yes"]);
        assert_eq!(extract_wintools_arg(&d).unwrap().0, Some(WtSelection::ALL));
    }

    #[test]
    fn rejects_missing_empty_and_unknown_tool_names() {
        assert_eq!(extract_wintools_arg(&owned(&["install", "wintools", "--wintools"])), Err(WtArgError::MissingValue));
        assert_eq!(extract_wintools_arg(&owned(&["install", "wintools", "--wintools", "--yes"])), Err(WtArgError::MissingValue));
        assert_eq!(extract_wintools_arg(&owned(&["install", "wintools", "--wintools="])), Err(WtArgError::MissingValue));
        assert_eq!(extract_wintools_arg(&owned(&["install", "wintools", "--wintools=notepad,"])), Err(WtArgError::MissingValue));
        assert_eq!(
            extract_wintools_arg(&owned(&["install", "wintools", "--wintools=notepad,bogus"])),
            Err(WtArgError::InvalidTool("bogus".into()))
        );
        let msg = format_wintools_error(&WtArgError::InvalidTool("bogus".into()));
        assert!(msg.contains("bogus") && msg.contains("notepad"));
    }
}
