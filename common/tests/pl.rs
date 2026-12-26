//! Exercise the production language cache for Polish without writing the user's WinRust settings.
use std::{env, fs, process::Command};
use winrust_common::{Lang, lang, reload_lang, shortcuts::Action, tables};

#[test]
fn language_switch_activates_polish() {
    let root = env::temp_dir().join(format!("winrust-pl-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("WinRust");
    fs::create_dir(&dir).unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "isolated_switch"])
        .env("ProgramData", &root)
        .env("WINRUST_TEST_ROOT", &root)
        .status().unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "run with an isolated ProgramData from the parent test"]
fn isolated_switch() {
    let root = std::path::PathBuf::from(env::var_os("WINRUST_TEST_ROOT").unwrap());
    assert_eq!(Some(root.as_os_str()), env::var_os("ProgramData").as_deref());
    for (tag, want, label) in [
        ("en", Lang::En, "Open search"),
        ("\u{feff}pl\r\n", Lang::Pl, "Otwórz wyszukiwanie"),
        ("pl-PL", Lang::Pl, "Otwórz wyszukiwanie"),
        ("pl_PL", Lang::Pl, "Otwórz wyszukiwanie"),
        ("invalid", Lang::En, "Open search"),
    ] {
        fs::write(root.join("WinRust/lang.txt"), tag).unwrap();
        reload_lang();
        assert_eq!(lang(), want);
        assert_eq!(Action::SearchOpen.label(), label);
        assert_eq!(Action::SearchOpen.id(), "search.open");
        if want == Lang::Pl {
            assert_eq!(tables::extra("Text file", "Text file"), "Plik tekstowy");
            assert_eq!(tables::extra("Media file", "Media file"), "Plik multimedialny");
            assert_eq!(tables::extra("WinRust Notepad", "WinRust Notepad"), "WinRust Notatnik");
            assert_eq!(tables::extra("File search", "File search"), "Wyszukiwanie plików");
        }
    }
}
