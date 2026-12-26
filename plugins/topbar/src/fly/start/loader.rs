//! Background Start menu shortcut and UWP app discovery.

use super::*;
use super::catalog::{Shown, replaced_by_wintools, shown_like_windows, windows_tools};
use super::layout::has_exe_suffix;
use super::catalog::catalog;
use super::layout::BORN;
use winrust_common::apps::{is_gone, program_path};

pub(super) struct Apartment(bool);
impl Apartment {
    pub(super) fn new() -> Self { Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() }) }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 { unsafe { windows::Win32::System::Com::CoUninitialize() }; }
    }
}

fn read_links(entries: &[&[u16]], next: &std::sync::atomic::AtomicUsize) -> Vec<(Vec<u16>, (String, bool))> {
    let _com = Apartment::new();
    // Reuse only the apartment-local factory. Each file gets a fresh shell link.
    use windows::Win32::System::Com::{CoGetClassObject, IClassFactory};
    let factory = unsafe { CoGetClassObject::<IClassFactory>(&ShellLink, CLSCTX_INPROC_SERVER, None) }.ok();
    let mut links = Vec::new();
    // A single slow shell extension must not hold up the other shortcuts behind it.
    while let Some(path) = entries.get(next.fetch_add(1, Relaxed)) {
        let mut args = false;
        let target = unsafe { read_link(path, Some(&mut args), factory.as_ref()) }.to_lowercase();
        links.push((path.to_vec(), (target, args)));
    }
    links
}

/// Background: collects the Start menu shortcuts and precomputes search keys.
pub fn load_apps() {
    if APPS_LOADING.swap(true, Acquire) {
        return;
    }
    fn walk(dir: &std::path::Path, depth: u8, out: &mut Vec<AppEntry>, born: &mut std::collections::HashMap<String, u64>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if depth < 4 && e.file_type().is_ok_and(|t| t.is_dir() || (t.is_symlink() && p.is_dir())) {
                walk(&p, depth + 1, out, born);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("appref-ms")) {
                // .appref-ms: a ClickOnce app's Start entry (it has no .lnk, and the Apps folder ids below skip it)
                let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let entry = AppEntry::new(winrust_common::tables::start_name(&name).to_owned(), wide(&p.to_string_lossy()), false);
                if !winrust_common::apps::is_uninstall_entry(&entry.lower) {
                    // On Windows the directory enumeration already returned these timestamps.
                    if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
                        && let Some(time) = e.metadata().and_then(|m| m.created()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
                        born.insert(entry.path_str.clone(), time.as_secs());
                    }
                    out.push(entry);
                }
            }
        }
    }
    let folder_worker = std::thread::Builder::new().spawn(catalog);
    let mut born = std::collections::HashMap::new();
    let mut v = Vec::new();
    for (var, sub) in [("ProgramData", r"Microsoft\Windows\Start Menu\Programs"), ("APPDATA", r"Microsoft\Windows\Start Menu\Programs")] {
        if let Some(b) = std::env::var_os(var) {
            walk(&PathBuf::from(b).join(sub), 0, &mut v, &mut born);
        }
    }
    let like = crate::opt(crate::Opt::StartAll) == 0;
    // like Windows' Start: a shortcut the Apps folder also lists (by its target) is one entry, under the Apps folder's name
    // ("Magnify.lnk" is "Magnifier"). Only a target that one shortcut alone has: several command prompts all point at cmd.exe
    let mut by_target = std::collections::HashMap::<String, Option<usize>>::new();
    // what each app is called, for the dock: a shortcut's name by the exe it starts (one without arguments first, then
    // the shorter name), a store app's by its app id
    // The Windows-style list needs current targets for deduplication and filtering.
    // The full list uses the previous cache for the dock as before.
    let mut links = LNK_SEEN.lock().unwrap().take().filter(|_| !like).unwrap_or_default();
    // Resolve the shortcuts concurrently with AppsFolder. Avoid creating a thread for every link.
    let missing: Vec<_> = v.iter().map(|a| a.path.as_slice()).filter(|p| !links.contains_key(*p)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let folder = std::thread::scope(|scope| {
        let workers = std::thread::available_parallelism().map_or(1, usize::from).min(12).min(missing.len().div_ceil(8));
        let mut jobs = Vec::new();
        for _ in 1..workers {
            match std::thread::Builder::new().spawn_scoped(scope, || read_links(&missing, &next)) {
                Ok(job) => jobs.push(job),
                Err(_) => break,
            }
        }
        if !missing.is_empty() { links.extend(read_links(&missing, &next)); }
        let folder = folder_worker.map_or_else(|_| catalog(), |job| job.join().unwrap());
        for job in jobs { links.extend(job.join().unwrap()); }
        folder
    });
    if like {
        // the shortcut of an uninstalled program (#2092). `links` has the targets in lower case, which is not always the same name
        // for the disk ("İ"): ask again with the name as written
        let _com = Apartment::new();
        v.retain(|a| !is_gone(&links[&a.path].0) || !is_gone(&unsafe { crate::lnk_path(&a.path) }));
    }
    {
        let mut exes = std::collections::HashMap::<String, (bool, String)>::new();
        for (i, AppEntry { name, path, .. }) in v.iter().enumerate() {
            let (target, args) = &links[path];
            if like && !target.is_empty() {
                by_target.entry(target.clone()).and_modify(|e| *e = None).or_insert(Some(i));
            }
            if !target.ends_with(".exe") {
                continue;
            }
            let better = exes.get(target).is_none_or(|old| (*args, name.len()) < (old.0, old.1.len()));
            if better {
                exes.insert(target.clone(), (*args, name.clone()));
            }
        }
        let ids = folder.iter().map(|(name, id, _, _)| (id.to_lowercase(), name.clone())).collect();
        *APP_NAMES.lock().unwrap() = Some((exes.into_iter().map(|(k, v)| (k, v.1)).collect(), ids));
    }
    // Store apps (Settings, Calculator, Terminal, Photos...) have no .lnk: the shell's Apps folder lists them
    let have: HashSet<String> = v.iter().map(|a| a.lower.clone()).collect();
    for (name, id, target, time) in folder {
        let ok = id.contains('!') || has_exe_suffix(&id) || id.starts_with("Microsoft.Windows."); // apps, not docs / web links
        if let Some(i) = target.and_then(|t| by_target.get(&t).copied().flatten()) {
            if v[i].name != name {
                let path = v[i].path.clone();
                v[i] = AppEntry::new(name, path, false);
            }
            continue;
        }
        if like && program_path(&id).is_some_and(|p| is_gone(&p)) {
            continue;
        }
        if ok && !uninstall::gone(&id) {
            let entry = AppEntry::new(name, wide(&format!(r"shell:AppsFolder\{id}")), false);
            if !have.contains(&entry.lower) && !winrust_common::apps::is_uninstall_entry(&entry.lower) {
                if time > 0 { born.insert(entry.path_str.clone(), time); }
                v.push(entry);
            }
        }
    }
    // the classic panels Windows' own search finds and neither list above has (#307)
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    for (name, file) in [
        (t!("Программы и компоненты", "Programs and Features", ar: "البرامج والميزات", ja: "プログラムと機能", pt: "Programas e Recursos", zh: "程序和功能", es: "Programas y características", de: "Programme und Features", fr: "Programmes et fonctionnalités", tr: "Programlar ve Özellikler", tw: "程式和功能", uk: "Програми та засоби", it: "Programmi e funzionalità"), "appwiz.cpl"),
        (t!("Диспетчер устройств", "Device Manager", ar: "إدارة الأجهزة", ja: "デバイス マネージャー", pt: "Gerenciador de Dispositivos", zh: "设备管理器", es: "Administrador de dispositivos", de: "Geräte-Manager", fr: "Gestionnaire de périphériques", tr: "Aygıt Yöneticisi", tw: "裝置管理員", uk: "Диспетчер пристроїв", it: "Gestione dispositivi"), "devmgmt.msc"),
        (t!("Управление дисками", "Disk Management", ar: "إدارة الأقراص", ja: "ディスクの管理", pt: "Gerenciamento de Disco", zh: "磁盘管理", es: "Administración de discos", de: "Datenträgerverwaltung", fr: "Gestion des disques", tr: "Disk Yönetimi", tw: "磁碟管理", uk: "Керування дисками", it: "Gestione disco"), "diskmgmt.msc"),
        (t!("Сетевые подключения", "Network Connections", ar: "اتصالات الشبكة", ja: "ネットワーク接続", pt: "Conexões de Rede", zh: "网络连接", es: "Conexiones de red", de: "Netzwerkverbindungen", fr: "Connexions réseau", tr: "Ağ Bağlantıları", tw: "網路連線", uk: "Мережеві підключення", it: "Connessioni di rete"), "ncpa.cpl"),
        (t!("Свойства системы", "System Properties", ar: "خصائص النظام", ja: "システムのプロパティ", pt: "Propriedades do Sistema", zh: "系统属性", es: "Propiedades del sistema", de: "Systemeigenschaften", fr: "Propriétés système", tr: "Sistem Özellikleri", tw: "系統內容", uk: "Властивості системи", it: "Proprietà del sistema"), "sysdm.cpl"),
    ] {
        v.push(AppEntry::new(name.to_string(), wide(&format!(r"{sys}\System32\{file}")), false));
    }
    // with wintools installed, list its programs instead of the ones it replaces
    if std::env::var_os("ProgramFiles").is_some_and(|p| PathBuf::from(p).join(r"wintools\wintools.exe").is_file()) {
        v.retain(|a| !replaced_by_wintools(&a.path_str));
    }
    // what Windows' own Start lists: no manuals, web links, installers or uninstallers; its own tools in one Windows Tools folder
    if like {
        let windir = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
        v.retain_mut(|a| {
            let shortcut = a.path_str.to_lowercase().ends_with(".lnk");
            let target = if let Some(id) = a.path_str.strip_prefix(r"shell:AppsFolder\") {
                id.to_lowercase()
            } else if shortcut {
                links.get(&a.path).map(|v| v.0.clone()).unwrap_or_default()
            } else {
                a.path_str.to_lowercase()
            };
            match shown_like_windows(a.group.as_deref(), &a.name, &target, &windir, shortcut) {
                Shown::No => false,
                Shown::Tool => { a.group = Some(windows_tools().to_string()); true }
                Shown::App => true,
            }
        });
    }
    *LNK_SEEN.lock().unwrap() = Some(links);
    v.sort_unstable_by(|a, b| a.lower.cmp(&b.lower));
    v.dedup_by(|a, b| a.lower == b.lower);
    // a row for every Start menu folder with several apps in it (#273): "group:<folder>" opens and closes it
    let mut count = std::collections::BTreeMap::<String, u32>::new();
    v.iter().filter_map(|a| a.group.clone()).for_each(|g| *count.entry(g).or_default() += 1);
    v.extend(count.into_iter().filter(|c| c.1 > 1).map(|(g, _)| { let id = wide(&format!("{GROUP}{g}")); AppEntry::new(g, id, false) }));
    v.sort_unstable_by(|a, b| a.lower.cmp(&b.lower));
    // Pre-warm every app icon so opening Start and scrolling down shows icons at once: warming only the first
    // screenful left the rows below it iconless until the worker caught up (a screenshot taken right after
    // scrolling caught blank rows).
    let px = icon_px().max(sc(48)).max(16);
    *BORN.lock().unwrap() = Some(born);
    uninstall::refresh(&v);
    // Only what was not there before: queueing the whole list again made the first Start after a minute reload every icon
    // and repaint itself whole for each of them, in the middle of its own animation.
    let mut apps = APPS.lock().unwrap();
    let same = apps.len() == v.len() && apps.iter().zip(&v).all(|(a, b)| a.name == b.name && a.path == b.path);
    let had: HashSet<&[u16]> = apps.iter().map(|a| a.path.as_slice()).collect();
    let warm: Vec<Vec<u16>> = v.iter().filter(|a| !a.is_group && !had.contains(a.path.as_slice())).map(|a| a.path.clone()).collect();
    if !same {
        *apps = v;
        APPS_GEN.fetch_add(1, Release);
    }
    drop(apps);
    LAST_APPS_LOAD.store(unsafe { now_ms() }, Relaxed);
    APPS_LOADING.store(false, Release);
    if same {
        return;
    }
    for path in warm {
        enqueue_icon(path, px);
    }
    let hw = START_HW.load(Relaxed);
    if hw != 0 {
        unsafe { PostMessageW(hw as HWND, WM_APP_APPS, 0, 0) };
    }
}
