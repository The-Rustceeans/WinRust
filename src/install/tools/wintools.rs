use super::*;
use super::super::wintools_links::{self, WT_LINKS};
use std::sync::atomic::AtomicU16;
use winrust_common::assoc::{WT_REPLACES, WT_TYPES};
use winrust_common::wintools::{SELECTION_FILE, WtSelection, WtTool};

/// Explicit selection override for the next `wt_install()` run (`u16::MAX` = use saved or default all).
static WT_TARGET: AtomicU16 = AtomicU16::new(u16::MAX);

pub(crate) fn wt_dir() -> PathBuf {
    program_files().join("wintools")
}

pub(crate) fn wt_selection_file() -> PathBuf {
    wt_dir().join(SELECTION_FILE)
}

/// What is currently installed on disk (`EMPTY` if `wintools.exe` is absent, `ALL` if legacy install has no file yet).
pub(crate) fn wt_installed_selection() -> WtSelection {
    if !wt_dir().join("wintools.exe").is_file() {
        return WtSelection::EMPTY;
    }
    winrust_common::wintools::load_from(&wt_selection_file())
}

pub(crate) fn set_wt_target(sel: Option<WtSelection>) {
    WT_TARGET.store(sel.map_or(u16::MAX, |s| s.bits() as u16), Relaxed);
}

pub(crate) fn wt_target() -> Option<WtSelection> {
    let raw = WT_TARGET.load(Relaxed);
    (raw <= u8::MAX as u16).then(|| WtSelection::from_bits(raw as u8))
}

pub(crate) fn wt_effective_selection() -> WtSelection {
    wt_target().unwrap_or_else(|| {
        if wt_dir().join("wintools.exe").is_file() {
            wt_installed_selection()
        } else {
            WtSelection::ALL
        }
    })
}

/// Warning text describing the actual system changes for `selected`.
pub(crate) fn wt_warning(selected: WtSelection, full_warn: &str) -> String {
    if selected.is_all() {
        return full_warn.to_string();
    }
    let replaced: Vec<&str> = selected
        .tools()
        .into_iter()
        .filter(|t| t.replaces_hint().is_some())
        .map(WtTool::label)
        .collect();
    if replaced.is_empty() {
        return t!(
            "Ничего системного не меняется: добавится только ярлык «Уведомления WinRust» в меню Пуск.",
            "Nothing in Windows is replaced: only WinRust Notifications is added (Start menu shortcut).",
            ja: "Windows の機能は置き換わりません: スタート メニューに「WinRust 通知」のショートカットだけが追加されます。",
            pt: "Nada no Windows é substituído: apenas o atalho 'WinRust Notificações' é adicionado ao menu Iniciar.",
            zh: "不替换任何 Windows 程序：仅在开始菜单中添加「WinRust 通知」快捷方式。",
            cs: "Nic ve Windows se nenahrazuje: do nabídky Start přibude jen zástupce «WinRust Oznámení».",
            es: "No se reemplaza nada en Windows: solo se agrega el acceso directo «WinRust Notificaciones» en el menú Inicio.",
            de: "Nichts in Windows wird ersetzt: Nur die Verknüpfung «WinRust Benachrichtigungen» wird im Startmenü hinzugefügt.",
            fr: "Rien n’est remplacé dans Windows : seul le raccourci « WinRust Notifications » est ajouté au menu Démarrer.",
            tr: "Windows'ta hiçbir şey değiştirilmez: yalnızca Başlat menüsüne «WinRust Bildirimler» kısayolu eklenir.",
            tw: "不取代任何 Windows 程式：僅在開始功能表中新增「WinRust 通知」捷徑。",
            ko: "Windows 프로그램은 바뀌지 않습니다. 시작 메뉴에 'WinRust 알림' 바로 가기만 추가됩니다.",
            uk: "У системі нічого не замінюється: додасться лише ярлик «WinRust Сповіщення» в меню Пуск.",
            it: "Non viene sostituito nulla in Windows: viene solo aggiunto WinRust Notifiche (collegamento nel menu Start)."
        )
        .to_string();
    }
    let list = replaced.join(", ");
    tf!(
        "Выбранные приложения заменят стандартные программы Windows (через реестр, системные файлы не меняются): {list}. Удаление wintools всё возвращает.",
        "Selected apps will replace Windows' versions (through the registry, system files stay): {list}. Uninstalling wintools brings them back.",
        ja: "選択したアプリは Windows 標準のものを置き換えます (レジストリ経由、システム ファイルは変更しません): {list}。wintools を削除すると元に戻ります。",
        pt: "Os apps selecionados substituirão os do Windows (pelo registro, os arquivos do sistema não mudam): {list}. Desinstalar o wintools restaura tudo.",
        zh: "所选应用将通过注册表替换对应的 Windows 程序（不修改系统文件）：{list}。卸载 wintools 即可恢复。",
        cs: "Vybrané aplikace nahradí výchozí programy Windows (přes registr, systémové soubory zůstávají): {list}. Odinstalace wintools vše vrátí.",
        es: "Las aplicaciones seleccionadas reemplazarán las de Windows (mediante el registro, los archivos del sistema no cambian): {list}. Desinstalar wintools lo restaura.",
        de: "Ausgewählte Apps ersetzen die Windows-Versionen (über die Registry, Systemdateien bleiben unverändert): {list}. Deinstallieren von wintools stellt alles wieder her.",
        fr: "Les applications sélectionnées remplaceront celles de Windows (via le registre, les fichiers système restent intacts) : {list}. Désinstaller wintools rétablit tout.",
        tr: "Seçilen uygulamalar Windows sürümlerinin yerini alacak (kayıt defteri üzerinden, sistem dosyaları değişmez): {list}. wintools kaldırıldığında her şey geri döner.",
        tw: "所選應用程式將透過登錄取代對應的 Windows 程式（系統檔案不變）：{list}。解除安裝 wintools 即可還原。",
        ko: "선택한 앱이 Windows 기본 프로그램을 대체합니다(레지스트리 사용, 시스템 파일은 변경되지 않음): {list}. wintools를 제거하면 원래대로 돌아갑니다.",
        uk: "Вибрані програми замінять стандартні програми Windows (через реєстр, системні файли залишаться): {list}. Видалення wintools усе поверне.",
        it: "Le app selezionate sostituiranno le versioni di Windows (tramite il registro, i file di sistema restano): {list}. Disinstallando wintools si ripristinano le app originali."
    )
}

fn ifeo(exe: &str) -> String {
    format!(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{exe}")
}

fn wt_redirected(key: &str) -> bool {
    reg_str(key, "Debugger").is_some_and(|d| d.to_lowercase().contains("wintools.exe"))
}

fn restore_one_ifeo(name: &str) -> Result<(), String> {
    let key = ifeo(name);
    if wt_redirected(&key) {
        run("reg", &["delete", &key, "/v", "Debugger", "/f"])?;
    }
    if reg_dword(&key, "WinRustUseFilter") == Some(1) {
        run("reg", &["add", &key, "/v", "UseFilter", "/t", "REG_DWORD", "/d", "1", "/f"])?;
        run("reg", &["delete", &key, "/v", "WinRustUseFilter", "/f"])?;
    }
    Ok(())
}

/// IFEO Debugger for selected tools; restores any previously redirected tool that is no longer selected.
/// Another program's Debugger is always left alone.
fn wt_sync_redirect(selected: WtSelection) -> Result<(), String> {
    let exe = format!("\"{}\"", wt_dir().join("wintools.exe").display());
    let targets = selected.ifeo_targets();
    for name in WT_REPLACES {
        if !targets.contains(&name) {
            restore_one_ifeo(name)?;
            continue;
        }
        let key = ifeo(name);
        if reg_str(&key, "Debugger").is_some() && !wt_redirected(&key) {
            soft(name, Err(tf!("уже заменён другой программой, не трогаю", "already replaced by another program, left alone", ar: "استُبدل بالفعل ببرنامج آخر، فتُرك كما هو", es: "ya reemplazado por otro programa, se deja como está", tw: "已由其他程式取代，保持不變", uk: "уже замінено іншою програмою, не чіпаю", it: "già sostituito da un altro programma, lasciato com'è")));
            continue;
        }
        // Windows 11 filters notepad.exe to its Store app, which skips the Debugger above
        if reg_dword(&key, "UseFilter") == Some(1) {
            run("reg", &["add", &key, "/v", "WinRustUseFilter", "/t", "REG_DWORD", "/d", "1", "/f"])?;
            run("reg", &["add", &key, "/v", "UseFilter", "/t", "REG_DWORD", "/d", "0", "/f"])?;
        }
        run("reg", &["add", &key, "/v", "Debugger", "/t", "REG_SZ", "/d", &exe, "/f"])?;
    }
    Ok(())
}

fn wt_restore() -> Result<(), String> {
    for name in WT_REPLACES {
        restore_one_ifeo(name)?;
    }
    Ok(())
}

fn wt_sync_links(selected: WtSelection) {
    let exe = wt_dir().join("wintools.exe");
    let quote = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
    for (i, (ru, en, tool)) in WT_LINKS.into_iter().enumerate() {
        let remove = !selected.has_id(tool);
        let candidates: Vec<PathBuf> = wintools_links::names(ru, en).into_iter().map(start_lnk).collect();
        if remove && !candidates.iter().any(|p| p.exists()) {
            continue;
        }
        let preferred = start_lnk(i18n::tables::extra(en, t!(ru, en)));
        let names = candidates.iter().map(|p| quote(p)).collect::<Vec<_>>().join(",");
        let script = format!("& {{\n{}\n}} {} '{tool}' {i} {} @({names}) ${remove}",
            include_str!("../wintools-link.ps1"), quote(&exe), quote(&preferred));
        soft(en, run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script]));
    }
}

/// Install or reconfigure `wintools` for the chosen subset of apps. An empty selection performs a full uninstall.
pub(crate) fn wt_install_selected(selected: WtSelection) -> Result<(), String> {
    if selected.is_empty() {
        return wt_uninstall();
    }
    tool_install("wintools.exe", &wt_dir(), None)?;
    winrust_common::wintools::save_to(&wt_selection_file(), selected)?;
    wt_sync_links(selected);
    soft("Open with", wt_sync_open_with(selected));
    wt_sync_redirect(selected)
}

/// Default entry point used by `PLUGINS`: uses the pending target, or preserves the saved subset, or all 8 on fresh install.
pub(crate) fn wt_install() -> Result<(), String> {
    wt_install_selected(wt_effective_selection())
}

fn remove_open_with_entry(prog: &str, app: &str, tool: &str, exts: &[&str]) {
    for e in exts {
        let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), "/v", prog, "/f"]);
    }
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\RegisteredApplications", "/v", app, "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\{prog}"), "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\WinRust\wintools\{tool}"), "/f"]);
}

/// "Open with" and Default apps entries for selected tools; removes entries for deselected tools.
fn wt_sync_open_with(selected: WtSelection) -> Result<(), String> {
    let exe = wt_dir().join("wintools.exe").display().to_string();
    let add = |key: &str, name: Option<&str>, data: &str| {
        let mut a = vec!["add", key, "/d", data, "/f"];
        match name {
            Some(n) => a.extend(["/v", n]),
            None => a.push("/ve"),
        }
        run("reg", &a)
    };
    for (prog, app, tool, what, exts) in WT_TYPES {
        if !selected.has_id(tool) {
            remove_open_with_entry(prog, app, tool, exts);
            continue;
        }
        let what = i18n::tables::extra(what, what);
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}"), None, what)?;
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\shell\open\command"), None, &format!("\"{exe}\" {tool} \"%1\""))?;
        let caps = format!(r"SOFTWARE\WinRust\wintools\{tool}\Capabilities");
        add(&format!(r"HKLM\{caps}"), Some("ApplicationName"), i18n::tables::extra(app, app))?;
        add(&format!(r"HKLM\{caps}"), Some("ApplicationDescription"), what)?;
        for e in exts {
            add(&format!(r"HKLM\{caps}\FileAssociations"), Some(&format!(".{e}")), prog)?;
            add(&format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), Some(prog), "")?;
        }
        add(r"HKLM\SOFTWARE\RegisteredApplications", Some(app), &caps)?;
    }
    Ok(())
}

fn wt_open_without() {
    for (prog, app, tool, _, exts) in WT_TYPES {
        remove_open_with_entry(prog, app, tool, exts);
    }
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\WinRust\wintools", "/f"]);
}

pub(crate) fn wt_uninstall() -> Result<(), String> {
    wt_restore()?; // first: with the exe gone, Notepad and the rest would not start at all
    wt_sync_links(WtSelection::EMPTY);
    wt_open_without();
    let _ = fs::remove_file(wt_selection_file());
    tool_remove("wintools.exe", &wt_dir(), None);
    Ok(())
}
