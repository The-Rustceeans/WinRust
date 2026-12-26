//! Exercise the production language cache for Italian without writing the user's WinRust settings.
use std::{env, fs, path::PathBuf, process::Command, time::{SystemTime, UNIX_EPOCH}};
use winrust_common::{Lang, lang, reload_lang, shortcuts::Action, tables};

struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn language_switch_activates_italian() {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let root = TempDir(env::temp_dir().join(format!("winrust-it-{}-{nanos}", std::process::id())));
    fs::create_dir_all(root.0.join("WinRust")).unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "isolated_switch"])
        .env("ProgramData", &root.0)
        .env("WINRUST_TEST_ROOT", &root.0)
        .status().unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "run with an isolated ProgramData from the parent test"]
fn isolated_switch() {
    let root = std::path::PathBuf::from(env::var_os("WINRUST_TEST_ROOT").unwrap());
    assert_eq!(Some(root.as_os_str()), env::var_os("ProgramData").as_deref());
    for (tag, want, label) in [
        ("en", Lang::En, "Open search"),
        ("\u{feff}it\r\n", Lang::It, "Apri la ricerca"),
        ("it-IT", Lang::It, "Apri la ricerca"),
        ("it_CH", Lang::It, "Apri la ricerca"),
        ("invalid", Lang::En, "Open search"),
    ] {
        fs::write(root.join("WinRust/lang.txt"), tag).unwrap();
        reload_lang();
        assert_eq!(lang(), want);
        assert_eq!(Action::SearchOpen.label(), label);
        assert_eq!(Action::SearchOpen.id(), "search.open");
        if want == Lang::It {
            assert_eq!(tables::extra("Text file", "Text file"), "File di testo");
            assert_eq!(tables::extra("Media file", "Media file"), "File multimediale");
            assert_eq!(tables::extra("WinRust Notepad", "WinRust Notepad"), "WinRust Blocco note");
            assert_eq!(tables::extra("File search", "File search"), "Ricerca di file");
            assert_eq!(tables::extra("Terminal (Admin)", "Terminal (Admin)"), "Terminale (amministratore)");
            assert_eq!(tables::extra("Unknown label", "Fallback"), "Fallback");
            assert_eq!(tables::start_name("WinRust Notepad"), "WinRust Blocco note");
            assert_eq!(tables::start_name("My Notepad"), "My Notepad");
        }
    }
}
