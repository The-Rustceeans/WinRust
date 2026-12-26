//! rust-search: NTFS search service + Alt+Space launcher; disables Windows Search (reversibly) unless the user keeps it.
use crate::*;

/// Where launchers before the change journal kept the originals; turned into the journal's first lines, then deleted.
pub(crate) const STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rust-search";
pub(crate) const SB_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search";

pub(crate) const SH_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe";

pub(crate) fn prog_dir() -> PathBuf {
    program_files().join("rs-search")
}

/// What this plugin changed in the system (journal.rs). An install by an older launcher is read from STATE: the Windows
/// defaults where it saved nothing.
pub(crate) fn journal() -> Result<Journal, String> {
    let j = Journal::open("rust-search", || {
        if run("reg", &["query", STATE]).is_err() && !prog_dir().join("rs.exe").is_file() {
            return vec![]; // never installed
        }
        let ws = svc_mode(reg_dword(STATE, "WSearchStart"), reg_dword(STATE, "WSearchDelayed")).unwrap_or("delayed-auto");
        let sb = reg_dword(STATE, "SearchboxMode").unwrap_or(2);
        vec![
            Entry::Svc { name: "WSearch".into(), mode: ws.into() },
            Entry::Reg { key: SH_KEY.into(), name: "Debugger".into(), old: None },
            Entry::Reg { key: SB_KEY.into(), name: "SearchboxTaskbarMode".into(), old: Some(("REG_DWORD".into(), sb.to_string())) },
        ]
    })?;
    let _ = run("reg", &["delete", STATE, "/f"]);
    Ok(j)
}

/// Stripped Windows builds (LTSC ISOs run through a debloater) have no WSearch service: nothing to switch off, not an error.
pub(crate) fn has_wsearch() -> bool {
    run("sc.exe", &["query", "WSearch"]).is_ok()
}

/// The switch in the component's settings: Windows' own search stays on next to ours (#1011). No value = off. In HKLM, where only
/// an administrator writes; a preference, so it outlives an uninstall.
const KEEP_KEY: &str = r"HKLM\SOFTWARE\plugin-launcher";
const KEEP: &str = "KeepWindowsSearch";

pub(crate) fn keep_windows_search() -> bool {
    i18n::reg::get_dword(KEEP_KEY, KEEP) == Some(1)
}

/// What the component says instead of its usual text (which promises to switch Windows' search off) while that one is kept.
pub(crate) fn kept_text(plugin: &str) -> Option<&'static str> {
    (plugin == "rust-search" && keep_windows_search()).then(|| t!("Быстрый поиск файлов по NTFS (Alt+Space). Поиск Windows остаётся включённым рядом с ним: так выбрано в настройках компонента.", "Fast NTFS file search (Alt+Space). Windows' own search stays on next to it, as chosen in this component's settings.", ar: "بحث سريع عن ملفات NTFS (Alt+Space). يبقى بحث Windows نفسه يعمل بجانبه، كما اخترت في إعدادات هذا المكوّن.", ja: "NTFS の高速ファイル検索 (Alt+Space)。このコンポーネントの設定により、Windows 検索も有効のままになります。", pt: "Pesquisa rápida de arquivos em NTFS (Alt+Space). A pesquisa do Windows continua ativa ao lado dela, como escolhido nas configurações deste componente.", zh: "基于 NTFS 的快速文件搜索（Alt+Space）。按照此组件的设置，Windows 自带的搜索同时保持启用。", es: "Búsqueda rápida de archivos en NTFS (Alt+Espacio). La búsqueda de Windows sigue activa junto a ella, según la configuración de este componente.", de: "Schnelle NTFS-Dateisuche (Alt+Space). Die Windows-Suche bleibt daneben eingeschaltet, wie in den Einstellungen dieser Komponente gewählt.", fr: "Recherche rapide de fichiers NTFS (Alt+Espace). La recherche Windows reste active à côté, comme choisi dans les paramètres de ce composant.", tr: "Hızlı NTFS dosya araması (Alt+Space). Bu bileşenin ayarlarında seçildiği gibi Windows araması da açık kalır.", tw: "基於 NTFS 的快速檔案搜尋（Alt+Space）。依照此元件的設定，Windows 內建的搜尋會同時保持啟用。", ko: "빠른 NTFS 파일 검색(Alt+Space). 이 구성 요소의 설정에 따라 Windows 검색도 계속 켜져 있습니다.", uk: "Швидкий пошук файлів по NTFS (Alt+Space). Пошук Windows лишається ввімкненим поруч із ним: так вибрано в налаштуваннях компонента.", it: "Ricerca veloce di file NTFS (Alt+Space). La ricerca di Windows resta attiva accanto a questa, come scelto nelle impostazioni di questo componente."))
}

/// Turns the switch. With the search installed Windows changes at once; else the next install reads it. The choice is stored
/// last: after an error the switch stands where it was and the same click tries again.
pub(crate) fn set_keep_windows_search(keep: bool) -> Result<(), String> {
    WARN.lock().unwrap().clear();
    if prog_dir().join("rs.exe").is_file() {
        init()?; // whose taskbar setting it is
        let j = journal()?;
        // the launcher looks for the SearchHost block only when it starts, and from then on ends SearchHost
        let running = run("taskkill", &["/f", "/im", "rs-launcher.exe"]).is_ok();
        let r = if keep { give_back_windows_search(&j) } else { block_windows_search(&j) };
        if running {
            let _ = winrust_common::launch::program(&prog_dir().join("rs-launcher.exe").to_string_lossy());
        }
        r?;
    }
    run("reg", &["add", KEEP_KEY, "/v", KEEP, "/t", "REG_DWORD", "/d", if keep { "1" } else { "0" }, "/f"])?;
    log(&format!("rust-search: {KEEP}={} {}", keep as u8, WARN.lock().unwrap().join(" | ")));
    Ok(())
}

/// Windows Search off, every old value in the journal first.
fn block_windows_search(j: &Journal) -> Result<(), String> {
    if has_wsearch() {
        j.set_svc("WSearch", "disabled")?;
        let _ = run("sc.exe", &["stop", "WSearch"]);
    } else {
        WARN.lock().unwrap().push(t!("службы Windows Search (WSearch) нет в этой системе: шаг пропущен", "the Windows Search service (WSearch) does not exist on this system: step skipped", ar: "خدمة Windows Search (WSearch) غير موجودة في هذا النظام: تم تخطي الخطوة", ja: "Windows Search サービス (WSearch) がこのシステムに存在しません: 手順をスキップしました", pt: "o serviço Pesquisa do Windows (WSearch) não existe neste sistema: etapa ignorada", zh: "此系统上不存在 Windows Search 服务（WSearch）：已跳过该步骤", es: "el servicio Búsqueda de Windows (WSearch) no existe en este sistema: paso omitido", de: "Der Windows-Suchdienst (WSearch) existiert auf diesem System nicht: Schritt übersprungen", fr: "le service Windows Search (WSearch) n’existe pas sur ce système : étape ignorée", tr: "Bu sistemde Windows Arama hizmeti (WSearch) mevcut değil: adım atlandı", tw: "此系統上不存在 Windows Search 服務（WSearch）：已略過此步驟", uk: "служби Windows Search (WSearch) немає в цій системі: крок пропущено", it: "il servizio Windows Search (WSearch) non esiste in questo sistema: passaggio saltato").into());
    }
    // SearchHost.exe (the Start/Win+S search UI) is not a service, so it gets the same IFEO trick as taskmgr: Windows runs `cmd /c exit` instead.
    j.set_reg(SH_KEY, "Debugger", "REG_SZ", "cmd.exe /c exit")?;
    let _ = run("taskkill", &["/f", "/im", "SearchHost.exe"]);
    // cosmetic, and UCPD may deny it (#299)
    soft("SearchboxTaskbarMode", j.set_reg(SB_KEY, "SearchboxTaskbarMode", "REG_DWORD", "0"));
    Ok(())
}

/// Windows Search as it was before the install (one that was off stays off).
fn give_back_windows_search(j: &Journal) -> Result<(), String> {
    j.give_back()?;
    start_wsearch();
    Ok(())
}

fn start_wsearch() {
    let k = svc_key("WSearch");
    if svc_mode(reg_dword(&k, "Start"), reg_dword(&k, "DelayedAutostart")).is_some_and(|m| m.ends_with("auto")) {
        let _ = run("sc.exe", &["start", "WSearch"]);
    }
}

pub(crate) fn install() -> Result<(), String> {
    let j = journal()?; // before anything changes: a failed install is rolled back from it
    let keep = keep_windows_search();
    if keep {
        give_back_windows_search(&j)?; // an update; before the launcher starts, which ends SearchHost while the block is there
    }
    with_payload(&["rs.exe", "rs-launcher.exe"], |src| {
        run(src.join("rs.exe").to_str().unwrap(), &["--install"])?; // copies itself to Program Files, registers boot tasks
        let dst = prog_dir().join("rs-launcher.exe"); // must live somewhere stable: --autostart registers its own path
        let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
        put(&src.join("rs-launcher.exe"), &dst)?;
        if logon_task("rs-launcher", &dst) {
            let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/f"]);
        } else {
            run(dst.to_str().unwrap(), &["--autostart"])?; // fallback: Run key
        }
        // Before the launcher starts: it looks for the SearchHost block only then. Started first, a first install left it
        // without its guard, and Windows' search ran on until the next sign-in.
        let blocked = if keep { Ok(()) } else { block_windows_search(&j) };
        // with the desktop user's normal token (launch::program): started from here it would inherit admin rights, and
        // every file opened from search would run elevated too. Also after a failed block: an update keeps its launcher.
        let _ = winrust_common::launch::program(&dst.to_string_lossy());
        blocked
    })
}

pub(crate) fn uninstall() -> Result<(), String> {
    // Restore Windows Search before removing the launcher, keeping an empty journal until rs.exe is gone so a
    // retry never mistakes the already-restored install for a pre-journal one and replays legacy defaults (#3315).
    let j = journal()?;
    j.give_back()?;
    let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
    let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/f"]);
    let _ = crate::task::delete("rs-launcher");
    start_wsearch();
    // run the unpacked copy: an exe cannot delete itself, so the installed one would leave its folder behind
    let files = with_payload(&["rs.exe"], |src| run(src.join("rs.exe").to_str().unwrap(), &["--uninstall"]));
    let _ = fs::remove_dir_all(prog_dir());
    // what the text search remembered about the user's files (the registry backups next to it stay)
    if let Some(local) = user_local_appdata() {
        winrust_common::launch::as_user(|| fs::remove_file(local.join(r"rs-search\content.bin")));
    }
    j.finish_if(files.is_ok() && !prog_dir().join("rs.exe").is_file());
    files
}
