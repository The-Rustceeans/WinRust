// purge              show what would be removed (nothing is modified)
// purge --apply      REMOVE it, for good (admin). There is no undo: only a log of what went is kept
// purge --ask        list, then ask to type YES before removing (what the topbar menu starts, in its own window)
// purge --all        (with --apply or --ask) also remove the apps people use every day (IN_USE): without it they stay
// purge --onedrive   (with --apply) also uninstall OneDrive      purge --edge   (with --apply) also try to uninstall Edge
//
// What Tiny11 cuts out of the image, done on a running system: bundled Store apps (installed and provisioned, so new
// users do not get them back) and the telemetry scheduled tasks. Never touched: the Store, Settings, the shell hosts,
// runtimes and everything in PROTECTED. Reinstalling an app means Store or winget; deleted tasks do not come back.
use std::{fs, io::Write, path::PathBuf, process::Command};
use winrust_common::{t, tf, tweaks::TELEMETRY_TASKS};

/// Apps to remove: exact package names (case-insensitive), or publisher prefixes ending with '.' ("Disney.", "AmazonVideo.", "king.com.").
/// A publisher or brand word alone is not enough: "Facebook.Muse" and "Contoso.NetflixRemote" are unrelated apps (#2568, #2893).
const JUNK: &[&str] = &[
    "Clipchamp.Clipchamp", "Microsoft.BingNews", "Microsoft.BingWeather", "Microsoft.BingSearch", "Microsoft.Copilot",
    "Microsoft.Windows.Ai.Copilot.Provider", "Microsoft.549981C3F5F10", // Cortana
    "Microsoft.GamingApp", "Microsoft.XboxGameOverlay", "Microsoft.XboxGamingOverlay", "Microsoft.XboxSpeechToTextOverlay", "Microsoft.Xbox.TCUI",
    "Microsoft.GetHelp", "Microsoft.Getstarted", "Microsoft.MicrosoftOfficeHub", "Microsoft.Office.OneNote", "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.People", "Microsoft.PowerAutomateDesktop", "Microsoft.Todos", "Microsoft.WindowsAlarms", "microsoft.windowscommunicationsapps",
    "Microsoft.WindowsFeedbackHub", "Microsoft.WindowsMaps", "Microsoft.WindowsSoundRecorder", "Microsoft.YourPhone", "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo", "MicrosoftCorporationII.MicrosoftFamily", "MicrosoftCorporationII.QuickAssist", "MicrosoftTeams", "MSTeams",
    "Microsoft.OutlookForWindows", "Microsoft.Windows.DevHome", "MicrosoftWindows.Client.WebExperience", // Widgets
    "Microsoft.SkypeApp", "Microsoft.MixedReality.Portal", "Microsoft.Microsoft3DViewer", "Microsoft.Print3D", "Microsoft.Wallet",
    "SpotifyAB.SpotifyMusic", "Disney.", "AmazonVideo.", "king.com.",
    "4DF9E0F8.Netflix", "BytedancePte.Ltd.TikTok", "5319275A.Facebook", "Facebook.Facebook", "Facebook.Instagram", "Facebook.InstagramBeta",
    "7EE7776C.LinkedInforWindows", "9E2F88E3.TWITTER", "D5EA27B7.Duolingo-LearnLanguagesforFree", "Duolingo-LearnLanguagesforFree",
];

/// JUNK that many people use every day: it stays unless `--all` asks for it (#2568).
const IN_USE: &[&str] = &[
    "Microsoft.OutlookForWindows", "microsoft.windowscommunicationsapps", // Mail and Calendar
    "MicrosoftTeams", "MSTeams", "Microsoft.Todos", "Microsoft.Office.OneNote", "Microsoft.YourPhone", // Phone Link
    "MicrosoftCorporationII.QuickAssist", "Microsoft.PowerAutomateDesktop", "Microsoft.WindowsAlarms", "Microsoft.WindowsSoundRecorder",
    "Microsoft.ZuneMusic", "Microsoft.GamingApp", // Media Player, Xbox
];

/// Never removed, whatever JUNK says: removing these breaks Settings, Start, the Store, sign-in or other apps.
const PROTECTED: &[&str] = &[
    "Microsoft.WindowsStore", "Microsoft.StorePurchaseApp", "Microsoft.DesktopAppInstaller", "windows.immersivecontrolpanel",
    "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.StartMenuExperienceHost", "MicrosoftWindows.Client.", "Microsoft.Windows.",
    "Microsoft.NET", "Microsoft.VCLibs", "Microsoft.UI.Xaml", "Microsoft.WindowsAppRuntime", "Microsoft.SecHealthUI", "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl", "Microsoft.LockApp", "Microsoft.XboxIdentityProvider", "Microsoft.GamingServices", "Microsoft.WindowsTerminal",
    "Microsoft.WindowsCalculator", "Microsoft.Paint", "Microsoft.ScreenSketch", "Microsoft.Windows.Photos", "Microsoft.WindowsNotepad",
];

fn starts(name: &str, list: &[&str]) -> bool {
    let n = name.to_lowercase();
    list.iter().any(|p| n.starts_with(&p.to_lowercase()))
}

/// Removable junk. "Microsoft.Windows." is protected as a whole, except the few items that are JUNK by their full name.
fn is_junk(name: &str) -> bool {
    let keep = starts(name, PROTECTED) && !starts(name, &["Microsoft.Windows.Ai.Copilot.Provider", "Microsoft.Windows.DevHome", "MicrosoftWindows.Client.WebExperience"]);
    let n = name.to_lowercase();
    !keep && JUNK.iter().any(|p| {
        let p = p.to_lowercase();
        if p.ends_with('.') { n.starts_with(&p) } else { n == p }
    })
}

enum Item {
    Appx { full: String, name: String },
    Prov { pkg: String, name: String },
}

impl Item {
    fn name(&self) -> &str {
        match self { Item::Appx { name, .. } | Item::Prov { name, .. } => name }
    }
}

/// What to remove and what stays: without `all`, the IN_USE apps stay.
fn split(items: Vec<Item>, all: bool) -> (Vec<Item>, Vec<Item>) {
    items.into_iter().partition(|i| all || !starts(i.name(), IN_USE))
}

fn resolve_program(prog: &str) -> String {
    winrust_common::launch::system_program(prog)
}

fn run(prog: &str, args: &[&str]) -> (bool, String) {
    match Command::new(resolve_program(prog)).args(args).env("PSModulePath", winrust_common::launch::system_modules()).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()),
        Err(e) => (false, e.to_string()),
    }
}

fn ps(script: &str) -> (bool, String) {
    run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script])
}

/// `appx|FullName|Name|NonRemovable` and `prov|PackageName|DisplayName` lines of the listing script.
fn parse(out: &str) -> Vec<Item> {
    let mut v = vec![];
    for l in out.lines().map(str::trim) {
        let f: Vec<&str> = l.split('|').collect();
        // a name with a quote would break out of the removal command: such a package is left alone
        if f.iter().any(|x| x.contains('\'')) {
            continue;
        }
        match f.as_slice() {
            ["appx", full, name, nonremovable] if *nonremovable != "True" && is_junk(name) => v.push(Item::Appx { full: full.to_string(), name: name.to_string() }),
            ["prov", pkg, name] if is_junk(name) => v.push(Item::Prov { pkg: pkg.to_string(), name: name.to_string() }),
            _ => {}
        }
    }
    v
}

fn found() -> Result<Vec<Item>, String> {
    let (ok, out) = ps(r#"Get-AppxPackage -AllUsers | ForEach-Object { "appx|$($_.PackageFullName)|$($_.Name)|$($_.NonRemovable)" }; Get-AppxProvisionedPackage -Online | ForEach-Object { "prov|$($_.PackageName)|$($_.DisplayName)" }"#);
    if !ok && out.trim().is_empty() {
        return Err(t!("не удалось получить список приложений (нужны права администратора)", "cannot list apps (run as administrator)", ar: "تعذّر سرد التطبيقات (شغّله كمسؤول)", ja: "アプリの一覧を取得できません (管理者として実行してください)", pt: "não foi possível listar os aplicativos (execute como administrador)", zh: "无法列出应用（请以管理员身份运行）", es: "no se pueden listar las aplicaciones (ejecuta como administrador)", de: "Apps können nicht aufgelistet werden (als Administrator ausführen)", fr: "impossible de lister les applications (exécutez en tant qu’administrateur)", tr: "uygulamalar listelenemedi (yönetici olarak aç)", tw: "無法列出應用程式（請以系統管理員身分執行）", uk: "не вдалося отримати список програм (потрібні права адміністратора)", it: "impossibile elencare le app (esegui come amministratore)").into());
    }
    Ok(parse(&out))
}

fn task_exists(t: &str) -> bool {
    run("schtasks.exe", &["/Query", "/TN", t]).0
}

/// `%ProgramFiles(x86)%` as Windows reports it, not as the launcher environment says.
fn program_files_x86_dir() -> String {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_ProgramFilesX86, SHGetKnownFolderPath}};
    let mut p: *mut u16 = std::ptr::null_mut();
    if unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFilesX86, 0, std::ptr::null_mut(), &mut p) } != 0 || p.is_null() {
        return r"C:\Program Files (x86)".into();
    }
    let n = unsafe { (0..).take_while(|&i| *p.add(i) != 0).count() };
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    unsafe { CoTaskMemFree(p as *mut _) };
    s
}

fn onedrive_candidates() -> [PathBuf; 2] {
    let root = PathBuf::from(winrust_common::launch::windows_dir());
    [root.join("SysWOW64").join("OneDriveSetup.exe"), root.join("System32").join("OneDriveSetup.exe")]
}

fn onedrive_setup() -> Option<PathBuf> {
    onedrive_candidates().into_iter().find(|p| p.is_file())
}

fn edge_base_dir() -> PathBuf {
    PathBuf::from(program_files_x86_dir()).join(r"Microsoft\Edge\Application")
}

fn edge_setup() -> Option<PathBuf> {
    newest(fs::read_dir(edge_base_dir()).ok()?.flatten().map(|e| e.path()).filter(|d| d.join(r"Installer\setup.exe").is_file())).map(|d| d.join(r"Installer\setup.exe"))
}

/// The folder named by the highest version: by number, since as text "9" comes after "10".
fn newest(dirs: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.max_by_key(|d| d.file_name().and_then(|n| winrust_common::install::parse_ver(&n.to_string_lossy())))
}

fn log_dir() -> PathBuf {
    PathBuf::from(winrust_common::launch::program_data_dir()).join("winrust-purge")
}

fn plan(od: bool, edge: bool, all: bool) {
    println!("{}", t!("Пробный прогон: ничего не удаляется. --apply УДАЛЯЕТ НАВСЕГДА (отмены нет).\n", "Dry run: nothing is removed. --apply REMOVES it FOR GOOD (no undo).\n", ar: "التشغيل التجريبي: لا يُزال شيء. و--apply يزيله نهائيًا (بلا تراجع).\n", ja: "確認のみ: 何も削除されません。--apply で完全に削除されます (元に戻せません)。\n", pt: "Simulação: nada é removido. --apply REMOVE DEFINITIVAMENTE (não há como desfazer).\n", zh: "试运行：不会移除任何内容。--apply 会永久移除（无法撤销）。\n", es: "Simulación: no se quita nada. --apply lo QUITA PARA SIEMPRE (sin deshacer).\n", de: "Testlauf: Es wird nichts entfernt. --apply ENTFERNT ES DAUERHAFT (kein Rückgängigmachen).\n", fr: "Simulation : rien n’est supprimé. --apply SUPPRIME DÉFINITIVEMENT (sans possibilité d’annulation).\n", tr: "Deneme: hiçbir şey kaldırılmaz. --apply uygulamaları KALICI OLARAK SİLER (geri alınamaz).\n", tw: "試執行：不會移除任何項目。--apply 將永久移除（無法復原）。\n", uk: "Пробний прогін: нічого не видаляється. --apply ВИДАЛЯЄ НАЗАВЖДИ (скасувати неможливо).\n", it: "Simulazione: non viene rimosso nulla. --apply RIMUOVE tutto PER SEMPRE (non si può annullare).\n"));
    match found() {
        Ok(items) => {
            let (items, stay) = split(items, all);
            for i in &items {
                match i {
                    Item::Appx { name, .. } => println!("{}", tf!("  приложение (установлено)  {name}", "  app (installed)    {name}", ar: "  تطبيق (مثبّت)    {name}", ja: "  アプリ (インストール済み)  {name}", pt: "  app (instalado)    {name}", zh: "  应用（已安装）    {name}", es: "  app (instalada)    {name}", de: "  App (installiert)     {name}", fr: "  application (installée)    {name}", tr: "  uygulama (yüklü)      {name}", tw: "  應用程式（已安裝）  {name}", uk: "  програма (встановлено)  {name}", it: "  app (installata)      {name}")),
                    Item::Prov { name, .. } => println!("{}", tf!("  приложение (подготовлено)  {name}", "  app (provisioned)  {name}", ar: "  تطبيق (مُجهّز)  {name}", ja: "  アプリ (プロビジョニング済み)  {name}", pt: "  app (provisionado) {name}", zh: "  应用（预置）      {name}", es: "  app (en imagen)    {name}", de: "  App (bereitgestellt)  {name}", fr: "  application (préinstallée)  {name}", tr: "  uygulama (ön yüklü)   {name}", tw: "  應用程式（預載）    {name}", uk: "  програма (підготовлено)  {name}", it: "  app (preinstallata)   {name}")),
                }
            }
            println!("{}", tf!("  найдено записей приложений: {}", "  {} app entries found", ar: "  عُثر على {} من إدخالات التطبيقات", ja: "  アプリのエントリが {} 件見つかりました", pt: "  {} entradas de aplicativos encontradas", zh: "  找到 {} 个应用条目", es: "  {} entradas de aplicaciones encontradas", de: "  {} App-Einträge gefunden", fr: "  {} entrées d’applications trouvées", tr: "  {} uygulama girdisi bulundu", tw: "  找到 {} 個應用程式項目", uk: "  знайдено записів програм: {}", it: "  {} voci di app trovate", items.len()));
            let mut names: Vec<&str> = stay.iter().map(Item::name).collect();
            names.sort_unstable();
            names.dedup();
            for n in &names {
                println!("{}", tf!("  остаётся           {n}", "  stays              {n}", ar: "  يبقى               {n}", ja: "  残す               {n}", pt: "  fica               {n}", zh: "  保留               {n}", es: "  se queda           {n}", de: "  bleibt             {n}", fr: "  conservée          {n}", tr: "  kalır              {n}", tw: "  保留               {n}", uk: "  залишається        {n}", it: "  resta              {n}"));
            }
            if !names.is_empty() {
                println!("{}", t!("  Этими приложениями часто пользуются, поэтому они остаются. Чтобы удалить и их, добавьте --all.", "  People often use these apps, so they stay. Add --all to remove them too.", ar: "  هذه تطبيقات يكثر استخدامها، لذلك تبقى. أضف --all لإزالتها أيضًا.", ja: "  よく使われるアプリなので残します。これらも削除するには --all を付けてください。", pt: "  Esses aplicativos são muito usados, por isso ficam. Adicione --all para removê-los também.", zh: "  这些应用很常用，因此会保留。如需一并移除，请加上 --all。", es: "  Estas aplicaciones se usan a menudo, por eso se quedan. Añade --all para quitarlas también.", de: "  Diese Apps werden oft benutzt und bleiben deshalb. Mit --all werden auch sie entfernt.", fr: "  Ces applications sont souvent utilisées, elles sont donc conservées. Ajoutez --all pour les supprimer aussi.", tr: "  Bu uygulamalar sık kullanıldığı için kalır. Onları da kaldırmak için --all ekleyin.", tw: "  這些應用程式很常用，因此會保留。若要一併移除，請加上 --all。", uk: "  Цими програмами часто користуються, тому вони залишаються. Щоб видалити і їх, додайте --all.", it: "  Queste app si usano spesso, quindi restano. Aggiungi --all per rimuovere anche queste."));
            }
        }
        Err(e) => println!("  {e}"),
    }
    for t in TELEMETRY_TASKS.iter().filter(|t| task_exists(t)) {
        println!("{}", tf!("  задача             {t}", "  task               {t}", ar: "  مهمة               {t}", ja: "  タスク             {t}", pt: "  tarefa             {t}", zh: "  任务               {t}", es: "  tarea              {t}", de: "  Aufgabe               {t}", fr: "  tâche              {t}", tr: "  görev                 {t}", tw: "  排程工作            {t}", uk: "  завдання           {t}", it: "  attività           {t}"));
    }
    if od {
        println!("{}", tf!("  OneDrive           {}", "  OneDrive           {}", ar: "  OneDrive           {}", ja: "  OneDrive           {}", pt: "  OneDrive           {}", zh: "  OneDrive           {}", es: "  OneDrive           {}", de: "  OneDrive              {}", tr: "  OneDrive             {}", tw: "  OneDrive            {}", uk: "  OneDrive           {}", it: "  OneDrive           {}", onedrive_setup().map_or(t!("не найден", "not present", ar: "غير موجود", ja: "見つかりません", pt: "não encontrado", zh: "未安装", es: "no existe", de: "nicht vorhanden", fr: "absent", tr: "mevcut değil", tw: "未安裝", uk: "не знайдено", it: "non presente").to_string(), |p| p.display().to_string())));
    }
    if edge {
        println!("{}", tf!("  Edge               {}", "  Edge               {}", ar: "  Edge               {}", ja: "  Edge               {}", pt: "  Edge               {}", zh: "  Edge               {}", es: "  Edge               {}", de: "  Edge                  {}", tr: "  Edge                 {}", tw: "  Edge                {}", uk: "  Edge               {}", it: "  Edge               {}", edge_setup().map_or(t!("не найден", "not present", ar: "غير موجود", ja: "見つかりません", pt: "não encontrado", zh: "未安装", es: "no existe", de: "nicht vorhanden", fr: "absent", tr: "mevcut değil", tw: "未安裝", uk: "не знайдено", it: "non presente").to_string(), |p| p.display().to_string())));
    }
}

fn apply(od: bool, edge: bool, all: bool) -> Result<(), String> {
    let dir = log_dir();
    fs::create_dir_all(&dir).map_err(|e| tf!("{0}: {1} (нужны права администратора)", "{0}: {1} (run as admin)", ar: "{0}: {1} (شغّله كمسؤول)", ja: "{0}: {1} (管理者として実行してください)", pt: "{0}: {1} (execute como admin)", zh: "{0}: {1}（请以管理员身份运行）", es: "{0}: {1} (ejecuta como administrador)", de: "{0}: {1} (als Administrator ausführen)", fr: "{0} : {1} (exécutez en tant qu’administrateur)", tr: "{0}: {1} (yönetici olarak aç)", tw: "{0}: {1}（請以系統管理員身分執行）", uk: "{0}: {1} (потрібні права адміністратора)", it: "{0}: {1} (esegui come amministratore)", dir.display(), e))?;
    let mut log = fs::OpenOptions::new().create(true).append(true).open(dir.join("removed.txt")).map_err(|e| e.to_string())?;
    let mut failed = 0;
    let mut did = |what: String, ok: bool| {
        println!("{}  {what}", if ok { t!("удалено", "removed", ar: "أُزيل", ja: "削除しました", pt: "removido", zh: "已移除", es: "quitado", de: "entfernt", fr: "supprimé", tr: "kaldırıldı", tw: "已移除", uk: "видалено", it: "rimosso") } else { t!("ОШИБКА ", "FAILED ", ar: "فشل ", ja: "失敗   ", pt: "FALHOU ", zh: "失败   ", es: "FALLÓ", de: "FEHLER ", fr: "ÉCHEC ", tr: "BAŞARISIZ ", tw: "失敗   ", uk: "ПОМИЛКА ", it: "ERRORE ") });
        if ok {
            let _ = writeln!(log, "{what}");
        } else {
            failed += 1;
        }
    };
    for i in split(found()?, all).0 {
        match i {
            Item::Appx { full, name } => did(tf!("приложение {name}", "app {name}", ar: "تطبيق {name}", ja: "アプリ {name}", pt: "app {name}", zh: "应用 {name}", es: "aplicación {name}", de: "App {name}", fr: "application {name}", tr: "uygulama {name}", tw: "應用程式 {name}", uk: "програма {name}", it: "app {name}"), ps(&format!("Remove-AppxPackage -Package '{full}' -AllUsers -ErrorAction Stop")).0),
            Item::Prov { pkg, name } => did(tf!("подготовлено {name}", "provisioned {name}", ar: "مُجهّز {name}", ja: "プロビジョニング {name}", pt: "provisionado {name}", zh: "预置应用 {name}", es: "en imagen {name}", de: "bereitgestellt {name}", fr: "application préinstallée {name}", tr: "ön yüklü {name}", tw: "預載應用程式 {name}", uk: "підготовлено {name}", it: "app preinstallata {name}"), ps(&format!("Remove-AppxProvisionedPackage -Online -PackageName '{pkg}' -ErrorAction Stop")).0),
        }
    }
    for t in TELEMETRY_TASKS.iter().filter(|t| task_exists(t)) {
        did(tf!("задача {t}", "task {t}", ar: "مهمة {t}", ja: "タスク {t}", pt: "tarefa {t}", zh: "任务 {t}", es: "tarea {t}", de: "Aufgabe {t}", fr: "tâche {t}", tr: "görev {t}", tw: "排程工作 {t}", uk: "завдання {t}", it: "attività {t}"), run("schtasks.exe", &["/Delete", "/TN", t, "/F"]).0);
    }
    if od {
        let _ = run("taskkill", &["/f", "/im", "OneDrive.exe"]);
        match onedrive_setup() {
            Some(p) => did("OneDrive".into(), run(&p.display().to_string(), &["/uninstall"]).0),
            None => println!("{}", t!("пропуск  OneDrive: не найден", "skip     OneDrive: not present", ar: "تخطٍّ     OneDrive: غير موجود", ja: "スキップ OneDrive: 見つかりません", pt: "pular    OneDrive: não encontrado", zh: "跳过     OneDrive：未安装", es: "omite    OneDrive: no existe", de: "überspr. OneDrive: nicht vorhanden", fr: "ignoré     OneDrive : absent", tr: "atla     OneDrive: mevcut değil", tw: "略過     OneDrive：未安裝", uk: "пропуск  OneDrive: не знайдено", it: "salto    OneDrive: non presente")),
        }
    }
    if edge {
        match edge_setup() {
            // Windows only lets Edge go outside the EU when this value exists
            Some(p) => {
                let _ = run("reg", &["add", r"HKLM\SOFTWARE\Microsoft\EdgeUpdateDev", "/v", "AllowUninstall", "/t", "REG_SZ", "/d", "", "/f"]);
                did(t!("Edge (по возможности, Windows может отказать)", "Edge (best effort, Windows may refuse)", ar: "Edge (أفضل جهد ممكن، وقد يرفض Windows)", ja: "Edge (可能な範囲で。Windows が拒否することがあります)", pt: "Edge (melhor esforço, o Windows pode recusar)", zh: "Edge（尽力而为，Windows 可能会拒绝）", es: "Edge (con lo que se pueda, Windows puede negarse)", de: "Edge (nach Möglichkeit, Windows kann es verweigern)", fr: "Edge (dans la mesure du possible, Windows peut refuser)", tr: "Edge (mümkünse kaldırılır, Windows reddedebilir)", tw: "Edge（盡力嘗試，Windows 可能會拒絕）", uk: "Edge (за можливості, Windows може відмовити)", it: "Edge (per quanto possibile, Windows potrebbe rifiutare)").into(), run(&p.display().to_string(), &["--uninstall", "--system-level", "--verbose-logging", "--force-uninstall"]).0)
            }
            None => println!("{}", t!("пропуск  Edge: не найден", "skip     Edge: not present", ar: "تخطٍّ     Edge: غير موجود", ja: "スキップ Edge: 見つかりません", pt: "pular    Edge: não encontrado", zh: "跳过     Edge：未安装", es: "omite    Edge: no existe", de: "überspr. Edge: nicht vorhanden", fr: "ignoré     Edge : absent", tr: "atla     Edge: mevcut değil", tw: "略過     Edge：未安裝", uk: "пропуск  Edge: не знайдено", it: "salto    Edge: non presente")),
        }
    }
    println!("{}", tf!("\nОтменить это нельзя. Журнал удалённого: {}", "\nThis cannot be undone. A log of what was removed: {}", ar: "\nلا يمكن التراجع عن هذا. سجل بما أُزيل: {}", ja: "\nこの操作は元に戻せません。削除したもののログ: {}", pt: "\nIsto não pode ser desfeito. Registro do que foi removido: {}", zh: "\n此操作无法撤销。已移除内容的日志：{}", es: "\nEsto no se puede deshacer. Registro de lo que se quitó: {}", de: "\nDas lässt sich nicht rückgängig machen. Protokoll der entfernten Elemente: {}", fr: "\nCette opération est irréversible. Journal des éléments supprimés : {}", tr: "\nBu işlem geri alınamaz. Kaldırılanların günlüğü: {}", tw: "\n此操作無法復原。已移除項目的記錄檔：{}", uk: "\nСкасувати це не можна. Журнал видаленого: {}", it: "\nQuesta operazione non si può annullare. Registro di ciò che è stato rimosso: {}", dir.join("removed.txt").display()));
    if failed > 0 { Err(tf!("не удалось выполнить: {} (нужны права администратора)", "{} item(s) failed (run as administrator)", ar: "فشل {} عنصر (شغّله كمسؤول)", ja: "{} 件失敗しました (管理者として実行してください)", pt: "{} item(ns) falharam (execute como administrador)", zh: "{} 项失败（请以管理员身份运行）", es: "fallaron {} elemento(s) (ejecuta como administrador)", de: "{} Element(e) fehlgeschlagen (als Administrator ausführen)", fr: "{} élément(s) en échec (exécutez en tant qu’administrateur)", tr: "{} öğe başarısız (yönetici olarak aç)", tw: "{} 個項目失敗（請以系統管理員身分執行）", uk: "не вдалося виконати: {} (потрібні права адміністратора)", it: "{} elementi non riusciti (esegui come amministratore)", failed)) } else { Ok(()) }
}

fn main() {
    winrust_common::launch::trust_env();
    winrust_common::utf8_console();
    let a: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let has = |f: &str| a.iter().any(|x| x == f);
    let r = if has("--ask") {
        plan(has("--onedrive"), has("--edge"), has("--all"));
        print!("{}", t!("
Это УДАЛИТ эти приложения НАВСЕГДА, отмены нет. Введите YES, чтобы продолжить: ", "
This REMOVES the apps above FOR GOOD, there is no undo. Type YES to continue: ", ar: "
هذا يزيل التطبيقات أعلاه نهائيًا، ولا تراجع. اكتب YES للمتابعة: ", ja: "
上記のアプリを完全に削除します。元に戻せません。続けるには YES と入力してください: ", pt: "
Isto REMOVE os aplicativos acima DEFINITIVAMENTE, não há como desfazer. Digite YES para continuar: ", zh: "
这将永久删除上面的应用，无法撤销。输入 YES 继续: ", es: "
Esto QUITARÁ las aplicaciones anteriores PARA SIEMPRE; no se puede deshacer. Escribe YES para continuar: ", tw: "
這將永久移除上述應用程式，且無法復原。請輸入 YES 以繼續: ", uk: "
Це НАЗАВЖДИ ВИДАЛИТЬ зазначені вище програми, скасувати дію неможливо. Введіть YES, щоб продовжити: ", it: "\nLe app elencate sopra verranno RIMOSSE DEFINITIVAMENTE. L'operazione non può essere annullata. Digita YES per continuare: "));
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let r = if line.trim() == "YES" { apply(has("--onedrive"), has("--edge"), has("--all")) } else { println!("{}", t!("Ничего не удалено.", "Nothing removed.", ar: "لم يُزَل شيء.", ja: "何も削除されませんでした。", pt: "Nada foi removido.", zh: "未移除任何内容。", es: "No se quitó nada.", de: "Nichts entfernt.", fr: "Aucun élément supprimé.", tr: "Hiçbir şey kaldırılmadı.", tw: "未移除任何項目。", uk: "Нічого не видалено.", it: "Non è stato rimosso nulla.")); Ok(()) };
        println!("{}", t!("
Нажмите Enter, чтобы закрыть.", "
Press Enter to close.", ar: "
اضغط Enter للإغلاق.", ja: "
Enter キーを押すと閉じます。", pt: "
Pressione Enter para fechar.", zh: "
按 Enter 关闭。", es: "
Pulsa Enter para cerrar.", tw: "
請按 Enter 鍵關閉。", uk: "
Натисніть Enter, щоб закрити.", it: "\nPremi Invio per chiudere."));
        let _ = std::io::stdin().read_line(&mut line);
        r
    } else if has("--apply") {
        apply(has("--onedrive"), has("--edge"), has("--all"))
    } else {
        plan(has("--onedrive"), has("--edge"), has("--all"));
        Ok(())
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_goes_and_the_system_stays() {
        for n in ["Microsoft.BingNews", "Clipchamp.Clipchamp", "Microsoft.ZuneMusic", "MicrosoftTeams", "king.com.CandyCrushSaga", "Microsoft.Windows.DevHome", "MicrosoftWindows.Client.WebExperience", "5319275A.Facebook", "Facebook.Facebook", "Facebook.InstagramBeta", "4DF9E0F8.Netflix", "BytedancePte.Ltd.TikTok", "7EE7776C.LinkedInforWindows", "AmazonVideo.PrimeVideo"] {
            assert!(is_junk(n), "{n}");
        }
        for n in ["Microsoft.WindowsStore", "windows.immersivecontrolpanel", "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.StartMenuExperienceHost", "Microsoft.WindowsCalculator", "Microsoft.XboxIdentityProvider", "MicrosoftWindows.Client.CBS", "Microsoft.VCLibs.140.00", "Microsoft.Windows.Photos", "Facebook.Muse", "Contoso.NetflixRemote.Pro"] {
            assert!(!is_junk(n), "{n}");
        }
    }

    #[test]
    fn the_newest_edge_is_found_by_number() {
        let pick = |v: &[&str]| newest(v.iter().map(PathBuf::from));
        assert_eq!(pick(&["140.0.3485.54", "140.0.3485.9"]), Some("140.0.3485.54".into()));
        assert_eq!(pick(&["99.0.1.1", "100.0.0.0", "SetupMetrics"]), Some("100.0.0.0".into()));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn third_party_exact_match_rejects_unrelated_apps() {
        for n in [
            "5319275A.Facebook", "Facebook.Facebook", "Facebook.InstagramBeta", "Facebook.Instagram",
            "4DF9E0F8.Netflix", "BytedancePte.Ltd.TikTok", "7EE7776C.LinkedInforWindows",
            "9E2F88E3.TWITTER", "9e2f88e3.twitter", "D5EA27B7.Duolingo-LearnLanguagesforFree",
            "Duolingo-LearnLanguagesforFree", "MicrosoftTeams", "MSTeams", "Disney.37853FC22B2CE",
        ] {
            assert!(is_junk(n), "{n}");
        }
        for n in [
            "Contoso.NetflixRemote", "Contoso.Netflix", "AnyDev.TwitterClient",
            "ThirdParty.FacebookDownloader", "Corp.LinkedInSync", "App.DuolingoCards",
            "Dev.TikTokHelper", "Other.MicrosoftTeamsHelper", "MicrosoftTeamsHelper",
            "Facebook.Muse", "Contoso.NetflixRemote.Pro", "Microsoft.PeopleExperienceHost",
        ] {
            assert!(!is_junk(n), "{n}");
        }
    }

    #[test]
    fn everyday_apps_stay_unless_all_is_asked_for() {
        let out = "appx|a|Microsoft.OutlookForWindows|False\nappx|b|MSTeams|False\nappx|c|Microsoft.BingNews|False\nprov|d|Microsoft.ZuneMusic\nprov|e|Microsoft.ZuneVideo\n";
        let names = |v: &[Item]| v.iter().map(|i| i.name().to_string()).collect::<Vec<_>>();
        let (go, stay) = split(parse(out), false);
        assert_eq!(names(&go), ["Microsoft.BingNews", "Microsoft.ZuneVideo"]);
        assert_eq!(names(&stay), ["Microsoft.OutlookForWindows", "MSTeams", "Microsoft.ZuneMusic"]);
        let (go, stay) = split(parse(out), true);
        assert_eq!((go.len(), stay.len()), (5, 0));
        // every entry is really JUNK: a typo here would leave an app out of the list without a word
        for n in IN_USE { assert!(is_junk(n), "{n}"); }
    }

    #[test]
    fn parses_listing_and_skips_nonremovable_and_quotes() {
        let out = "appx|Microsoft.BingNews_1_x64__8wekyb|Microsoft.BingNews|False\nappx|Microsoft.ZuneMusic_1|Microsoft.ZuneMusic|True\nprov|Clipchamp.Clipchamp_1|Clipchamp.Clipchamp\nprov|X'Y|Microsoft.BingNews\nappx|a|Microsoft.WindowsStore|False\n";
        assert_eq!(parse(out).len(), 2);
    }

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
    fn trusted_paths_ignore_env_vars() {
        let bogus_root = r"C:\winrust-bogus-systemroot";
        let bogus_x86 = r"C:\winrust-bogus-pfx86";
        let bogus_data = r"C:\winrust-bogus-programdata";
        let _g1 = EnvGuard::set("SystemRoot", bogus_root);
        let _g2 = EnvGuard::set("ProgramFiles(x86)", bogus_x86);
        let _g3 = EnvGuard::set("ProgramData", bogus_data);

        for (prog, suffix) in [
            ("powershell", r"\system32\windowspowershell\v1.0\powershell.exe"),
            ("schtasks.exe", r"\system32\schtasks.exe"),
            ("taskkill", r"\system32\taskkill.exe"),
            ("reg", r"\system32\reg.exe"),
        ] {
            let p = resolve_program(prog);
            assert!(!p.to_ascii_lowercase().starts_with(&bogus_root.to_ascii_lowercase()), "{p}");
            assert!(p.to_ascii_lowercase().ends_with(suffix), "{p}");
            assert!(std::path::Path::new(&p).is_file(), "{p}");
        }
        let full = r"C:\Custom\OneDriveSetup.exe";
        assert_eq!(resolve_program(full), full);

        let od = onedrive_candidates();
        assert!(!od[0].to_string_lossy().to_ascii_lowercase().starts_with(&bogus_root.to_ascii_lowercase()));
        assert!(od[0].to_string_lossy().to_ascii_lowercase().ends_with(r"\syswow64\onedrivesetup.exe"), "{}", od[0].display());
        assert!(od[1].to_string_lossy().to_ascii_lowercase().ends_with(r"\system32\onedrivesetup.exe"), "{}", od[1].display());

        let x86 = program_files_x86_dir();
        assert!(!x86.to_ascii_lowercase().starts_with(&bogus_x86.to_ascii_lowercase()), "{x86}");
        assert!(std::path::Path::new(&x86).is_dir(), "{x86}");
        let edge = edge_base_dir();
        assert!(!edge.to_string_lossy().to_ascii_lowercase().starts_with(&bogus_x86.to_ascii_lowercase()));
        assert!(edge.to_string_lossy().to_ascii_lowercase().ends_with(r"\microsoft\edge\application"), "{}", edge.display());

        let log = log_dir();
        assert!(!log.to_string_lossy().to_ascii_lowercase().starts_with(&bogus_data.to_ascii_lowercase()));
        assert!(log.parent().is_some_and(|p| p.is_dir()), "{}", log.display());
        assert!(log.to_string_lossy().to_ascii_lowercase().ends_with(r"\winrust-purge"), "{}", log.display());
    }
}
