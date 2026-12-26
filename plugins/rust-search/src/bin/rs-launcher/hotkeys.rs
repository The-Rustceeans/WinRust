use crate::*;

pub(crate) const MOD_KEY0: i32 = 100;

pub(crate) static LAST_HOTKEY_SIG: std::sync::Mutex<Option<([u32; 3], bool)>> = std::sync::Mutex::new(None);

pub(crate) fn launcher_hotkey_sig(table: &winrust_common::shortcuts::Table, bar: bool) -> ([u32; 3], bool) {
    use winrust_common::shortcuts::Action;
    ([table[Action::SearchOpen as usize].pack(), table[Action::SearchRun as usize].pack(), table[Action::SearchWinS as usize].pack()], bar)
}

/// (Re)registers the configurable hotkeys (winrust_common::shortcuts): 1 search, 2 Run, 4 search again. Win+key ones are
/// left to topbar's keyboard hook while it runs (it posts the same WM_HOTKEY).
/// Returns `None` when the relevant shortcuts and topbar state are unchanged (unless `force`), else `Some(search_open_ok)`.
pub(crate) unsafe fn sync_hotkeys(h: HWND, force: bool) -> Option<bool> {
    use winrust_common::shortcuts::{self as sc, Action};
    let bar = !FindWindowW(wide("topbar").as_ptr(), null()).is_null();
    let table = sc::snapshot();
    let sig = launcher_hotkey_sig(&table, bar);
    {
        let mut last = LAST_HOTKEY_SIG.lock().unwrap();
        if !force && *last == Some(sig) {
            return None;
        }
        *last = Some(sig);
    }
    let mut ok = true;
    for (id, a) in [(1, Action::SearchOpen), (2, Action::SearchRun), (4, Action::SearchWinS)] {
        UnregisterHotKey(h, id);
        let s = table[a as usize];
        if s.is_none() || (id != 1 && bar && s.mods & sc::MOD_WIN != 0) {
            continue;
        }
        if RegisterHotKey(h, id, s.mods | MOD_NOREPEAT, s.vk) == 0 && id == 1 {
            ok = false;
        }
    }
    Some(ok)
}

pub(crate) unsafe fn reload_hotkeys(h: HWND) {
    winrust_common::shortcuts::reload();
    if let Some(ok) = sync_hotkeys(h, false) {
        if !ok {
            let key = winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchOpen).display();
            std::thread::spawn(move || {
                let text = winrust_common::tf!("Горячая клавиша {} занята другой программой", "Shortcut {} is already in use by another program", ar: "الاختصار {} قيد الاستخدام بالفعل من برنامج آخر", ja: "ショートカット {} は他のプログラムで使用中です", pt: "O atalho {} já está em uso por outro programa", zh: "快捷键 {} 已被其他程序占用", es: "El atajo {} ya lo usa otro programa", tw: "快速鍵 {} 已被其他程式使用", uk: "Гаряча клавіша {} зайнята іншою програмою", fr: "Le raccourci {} est déjà utilisé par un autre programme", de: "Das Tastenkürzel {} wird bereits von einem anderen Programm verwendet", tr: "{} kısayolu başka bir program tarafından kullanılıyor", pl: "Skrót {} jest już używany przez inny program", key);
                MessageBoxW(null_mut(), wide(&text).as_ptr(), wide(launcher_title()).as_ptr(), MB_ICONERROR);
            });
        }
        InvalidateRect(h, null(), 0);
    }
}
pub(crate) unsafe fn load_mods(h: HWND) {
    use winrust_common::mods::Mod;
    // an elevated card would run a user-writable file as admin: mods only with normal rights
    if winrust_common::proc::elevated() {
        return;
    }
    let mut mods = winrust_common::mods::load();
    load_scripts();
    // a script's hotkeys and commands join the list as "rhai:<script>:<h|c><n>" commands
    let scripts = st(|s| s.scripts.iter().map(|x| x.2.clone()).collect::<Vec<_>>());
    for (si, sc) in scripts.iter().enumerate() {
        let Some(sc) = sc else { continue };
        for (i, (combo, _)) in sc.hotkeys.iter().enumerate() {
            if let Some((m, vk)) = winrust_common::mods::combo(combo) {
                mods.push(Mod::Hotkey { mods: m, vk, cmd: format!("{}{si}:h{i}", quick::SCRIPT) });
            }
        }
        for (i, (name, _)) in sc.commands.iter().enumerate() {
            mods.push(Mod::Command { name: name.clone(), cmd: format!("{}{si}:c{i}", quick::SCRIPT) });
        }
    }
    let old = st(|s| s.mod_keys.len());
    for i in 0..old {
        UnregisterHotKey(h, MOD_KEY0 + i as i32);
    }
    let mut keys = vec![];
    for m in &mods {
        if let Mod::Hotkey { mods, vk, cmd } = m {
            if RegisterHotKey(h, MOD_KEY0 + keys.len() as i32, mods | MOD_NOREPEAT, *vk) != 0 {
                keys.push(cmd.clone());
            } // taken by another program: skipped
        }
    }
    st(|s| (s.mods, s.mod_keys) = (mods, keys));
    mods_rt::reset(h);
}

/// The script mods, loaded again only when a file is new or changed (loading runs the script's top level). A script that
/// fails to load says why once, and stays out until it is edited.
pub(crate) unsafe fn load_scripts() {
    let Some(d) = winrust_common::mods::dir() else { return };
    let mut files: Vec<(std::path::PathBuf, std::time::SystemTime)> = fs::read_dir(&d).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("rhai")))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect();
    files.sort();
    let old = st(|s| std::mem::take(&mut s.scripts));
    let mut out = vec![];
    for (p, t) in files {
        if let Some(keep) = old.iter().find(|o| o.0 == p && o.1 == t) {
            out.push(keep.clone());
            continue;
        }
        let ctx = script::Ctx { name: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), dir: d.clone() };
        let loaded = fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|src| script::load(&src, std::sync::Arc::new(script_host::WinHost), ctx));
        match loaded {
            Ok(sc) => out.push((p, t, Some(std::sync::Arc::new(sc)))),
            Err(e) => {
                note(&winrust_common::tf!("Мод {} не загружен:\n{e}", "The mod {} did not load:\n{e}", ar: "لم يتم تحميل الإضافة {}:\n{e}", ja: "MOD {} を読み込めませんでした:\n{e}", pt: "O mod {} não carregou:\n{e}", zh: "模组 {} 加载失败：\n{e}", es: "El mod {} no se cargó:\n{e}", de: "Der Mod {} wurde nicht geladen:\n{e}", fr: "Le mod {} ne s’est pas chargé :\n{e}", tr: "{} modu yüklenemedi:\n{e}", tw: "模組 {} 載入失敗：\n{e}", uk: "Мод {} не завантажено:\n{e}", pl: "Modyfikacja {} nie została wczytana:\n{e}", p.display()), MB_ICONERROR);
                out.push((p, t, None));
            }
        }
    }
    st(|s| s.scripts = out);
}

