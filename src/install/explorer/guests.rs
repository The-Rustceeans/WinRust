//! Programs that live inside explorer.exe (Stardock Fences and its kind): with Explorer replaced they have nothing to attach to (#1749).
use winrust_common::tf;

/// How their names in the list of installed programs start, without the maker's.
const GUESTS: [&str; 6] = ["Fences", "Start11", "StartAllBack", "StartIsBack", "ExplorerPatcher", "Open-Shell"];

/// Is it one of them? The name goes on with a version or nothing ("Stardock Fences 5", "StartIsBack++"), not with more letters.
fn is_guest(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    let name = name.strip_prefix("stardock ").unwrap_or(&name);
    GUESTS.iter().any(|g| name.strip_prefix(&g.to_ascii_lowercase()).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric)))
}

/// The note for the question before the install; None when no such program is among the `installed` names.
pub(crate) fn note(installed: impl IntoIterator<Item = String>) -> Option<String> {
    let mut found: Vec<String> = installed.into_iter().filter(|n| is_guest(n)).map(|n| n.trim().to_string()).collect();
    found.sort();
    found.dedup(); // listed for the PC and for a user, or in both registry views
    (!found.is_empty()).then(|| tf!("Перестанут работать: {}. Такие программы живут внутри explorer.exe. Чтобы они остались, не выбирайте замену Проводника.", "Will stop working: {}. Programs like this live inside explorer.exe. To keep them, leave the Explorer replacement out.", ar: "سيتوقف عن العمل: {}. تعمل برامج كهذه داخل explorer.exe. للاحتفاظ بها، لا تُضمّن استبدال مستكشف الملفات.", ja: "動作しなくなります: {}。この種のプログラムは explorer.exe の中で動作します。使い続けるには、エクスプローラーの置き換えを選ばないでください。", pt: "Deixarão de funcionar: {}. Programas assim vivem dentro do explorer.exe. Para mantê-los, não escolha substituir o Explorer.", zh: "将停止工作：{}。这类程序运行在 explorer.exe 内部。如需继续使用，请不要选择替换资源管理器。", es: "Dejarán de funcionar: {}. Estos programas viven dentro de explorer.exe. Para conservarlos, no elijas reemplazar el Explorador.", de: "Funktioniert danach nicht mehr: {}. Solche Programme laufen innerhalb von explorer.exe. Um sie zu behalten, den Explorer-Ersatz nicht auswählen.", fr: "Ne fonctionneront plus : {}. Ces programmes vivent dans explorer.exe. Pour les garder, ne choisissez pas le remplacement de l’Explorateur.", tr: "Çalışmayı durduracak: {}. Bu tür programlar explorer.exe içinde çalışır. Kullanmaya devam etmek için Explorer'ı değiştirmeyi seçme.", tw: "將停止運作：{}。這類程式在 explorer.exe 內執行。若要繼續使用，請不要選擇取代檔案總管。", ko: "작동하지 않게 됩니다: {}. 이런 프로그램은 explorer.exe 안에서 실행됩니다. 계속 사용하려면 탐색기 교체를 선택하지 마세요.", uk: "Перестануть працювати: {}. Такі програми живуть усередині explorer.exe. Щоб вони лишилися, не вибирайте заміну Провідника.", it: "Smetteranno di funzionare: {}. Programmi come questi vivono dentro explorer.exe. Per mantenerli, non installare la sostituzione di Explorer.", found.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_programs_by_their_installed_names() {
        for n in ["Stardock Fences 4", "Stardock Fences 5", "Fences", " fences 3 ", "Stardock Start11", "StartAllBack", "StartIsBack++", "ExplorerPatcher", "Open-Shell"] {
            assert!(is_guest(n), "{n}");
        }
        for n in ["", "Stardock DeskScapes", "FencesBackup", "My Fences", "Start110", "Everything", "Notepad++"] {
            assert!(!is_guest(n), "{n}");
        }
    }

    #[test]
    fn the_note_names_each_program_once_and_is_absent_without_one() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(note(names(&["7-Zip", "Notepad++"])), None);
        let text = note(names(&["StartAllBack", "7-Zip", "Stardock Fences 5", "StartAllBack"])).unwrap();
        assert!(text.contains(": Stardock Fences 5, StartAllBack."), "{text}");
        assert!(!text.contains("7-Zip"), "{text}");
    }
}
