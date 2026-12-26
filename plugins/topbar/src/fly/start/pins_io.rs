//! Start menu pin persistence, drag-drop file pinning, and loose exe search.

use super::*;
use winrust_common::apps::score_pre;

/// How well an app name matches the query (both lower-case): 0 the name starts with it, 1 a word does, 2 the word
/// initials do ("vsc" = Visual Studio Code), 3 it is somewhere inside; None = no match.
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::fly) fn score(name: &str, q: &str) -> Option<u8> {
    let initials: String = name.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
    score_pre(name, &initials, q, q.chars().count())
}

fn pin_file() -> PathBuf {
    appdata_file("topbar-start.txt")
}

pub(in crate::fly) fn pinned_load() {
    let next = match std::fs::read_to_string(pin_file()) {
        Ok(s) => crate::start_pins::PinLayout::parse_with_default(&s, default_group_name()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(_) => return, // unreadable: keep what we have rather than save an empty list over it
    };
    let mut g = lock_pins();
    if *g != next {
        *g = next;
        PINNED_GEN.set(PINNED_GEN.get().wrapping_add(1));
    }
}

pub(in crate::fly) fn save_pins(layout: &crate::start_pins::PinLayout) {
    PINNED_GEN.set(PINNED_GEN.get().wrapping_add(1));
    let _ = winrust_common::style::write_atomic_bytes(&pin_file(), layout.serialize().as_bytes()); // never half a list
}

fn resolved_pin_target(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.to_ascii_lowercase().ends_with(".lnk") {
        let target = unsafe { crate::lnk_target(&wide(trimmed)) };
        if !target.is_empty() {
            return target.to_lowercase();
        }
    }
    trimmed.to_lowercase()
}

fn pin_exe_name(target: &str) -> Option<String> {
    let name = std::path::Path::new(target).file_name()?.to_string_lossy().to_lowercase();
    name.ends_with(".exe").then_some(name)
}

/// Collapsed name of a pinned shortcut or exe, ignoring separators and a trailing "app" ("Simple Live.lnk",
/// "simple_live.lnk" and "simple_live_app.exe" all become "simplelive").
fn pin_name_key(path: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let key: String = stem.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    match key.strip_suffix("app") {
        Some(base) if !base.is_empty() => base.to_string(),
        _ => key,
    }
}

/// Whether two Start paths show the same app. Windows' Start catalog keeps one row per name, so two shortcuts of the
/// same app (for example an all-users shortcut and a per-user shortcut pointing at two install folders) collapse to
/// one visible tile; pinning and unpinning must treat them as that one app or the remaining copy looks like a no-op.
fn same_start_app(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let (ta, tb) = (resolved_pin_target(a), resolved_pin_target(b));
    if !ta.is_empty() && ta.eq_ignore_ascii_case(&tb) {
        return true;
    }
    match (pin_exe_name(&ta), pin_exe_name(&tb)) {
        (Some(fa), Some(fb)) if fa == fb => {
            let (na, nb) = (pin_name_key(a), pin_name_key(b));
            !na.is_empty() && na == nb
        }
        _ => false,
    }
}

pub fn start_pinned(path: &str) -> bool {
    let layout = lock_pins();
    layout.all_paths().into_iter().any(|p| same_start_app(p, path))
}

/// Files dropped on the open Start panel are added to it; the panel stays open and the new row pulses.
pub(in crate::fly) unsafe fn on_files(hw: HWND, hd: HDROP) {
    let n = DragQueryFileW(hd, u32::MAX, null_mut(), 0);
    let mut added = vec![];
    for i in 0..n {
        let len = DragQueryFileW(hd, i, null_mut(), 0) as usize;
        let mut b = vec![0u16; len + 1];
        DragQueryFileW(hd, i, b.as_mut_ptr(), b.len() as u32);
        let path = String::from_utf16_lossy(&b[..len]);
        if start_pin(&path) {
            added.push(std::path::Path::new(&path).file_stem().unwrap_or_default().to_string_lossy().to_string());
        }
    }
    DragFinish(hd);
    note(&match added.len() {
        0 => t!("Уже в Пуске", "Already in Start", ar: "موجود في قائمة ابدأ بالفعل", ja: "すでにスタートにあります", pt: "Já está no Iniciar", zh: "已在开始菜单中", es: "Ya está en Inicio", de: "Bereits im Start", fr: "Déjà dans Démarrer", tr: "Zaten Başlat'ta", tw: "已在開始功能表中", uk: "Уже в «Пуску»", pl: "Już w menu Start").to_string(),
        1 => winrust_common::tf!("Добавлено в «Пуск»: {}", "Added to Start: {}", ar: "أُضيف إلى قائمة ابدأ: {}", zh: "已添加到开始菜单：{}", es: "Agregado a Inicio: {}", tw: "已將「{}」釘選到「開始」", uk: "Додано до Пуску: {}", fr: "Ajouté à Démarrer : {}", de: "Zu Start hinzugefügt: {}", tr: "Başlat'a eklendi: {}", pl: "Dodano do menu Start: {}", added[0]),
        n => winrust_common::tf!("Добавлено в «Пуск» элементов: {n}", "Added {n} items to Start", ar: "أُضيفت {n} عناصر إلى قائمة ابدأ", zh: "已将 {n} 项添加到开始菜单", es: "Se agregaron {n} elementos a Inicio", tw: "已將 {n} 個項目釘選到「開始」", uk: "Додано елементів до Пуску: {n}", fr: "{n} éléments ajoutés à Démarrer", de: "{n} Elemente zu Start hinzugefügt", tr: "Başlat'a {n} öğe eklendi", pl: "Elementy dodane do menu Start: {n}"),
    });
    KillTimer(hw, 6);
    InvalidateRect(hw, null(), 0);
    force_fg(hw); // active again, so a later click elsewhere closes it as usual
}

/// Adds the app to the Start panel unless it is already there (a drop on the Start button). true = it was added.
pub fn start_pin(path: &str) -> bool {
    pinned_load();
    let added = {
        let mut layout = lock_pins();
        let added = if layout.all_paths().into_iter().any(|p| same_start_app(p, path)) {
            false
        } else {
            layout.pin(path)
        };
        if added {
            save_pins(&layout);
        }
        added
    };
    if added {
        JUST.set((path.to_string(), unsafe { now_ms() }));
    }
    added
}

/// Adds the app to the Start panel, or removes it when it is already there.
pub fn start_toggle(path: &str) {
    pinned_load(); // the search card writes the same file
    let empty_now = {
        let mut layout = lock_pins();
        let pinned_paths: Vec<String> = layout.all_paths().into_iter().filter(|p| same_start_app(p, path)).map(str::to_string).collect();
        if pinned_paths.is_empty() {
            layout.pin(path);
        } else {
            // Remove every visible copy of the app, not only the exact shortcut that was clicked.
            for p in pinned_paths {
                layout.unpin(&p);
            }
        }
        save_pins(&layout);
        layout.is_empty()
    };
    sync_start_after_pin_change(empty_now);
}

fn loose_worker() -> &'static (Mutex<Option<(u64, String, isize)>>, Condvar) {
    LOOSE_WORK.get_or_init(|| {
        let pair = (Mutex::new(None), Condvar::new());
        crate::shared::spawn(|| {
            let rs = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"rs-search\rs.exe");
            let (lock, cvar) = LOOSE_WORK.get().unwrap();
            let mut last_done = 0u64;
            loop {
                let (gen_, q, hw) = {
                    let mut g = lock.lock().unwrap();
                    loop {
                        if let Some((gn, ref qs, h)) = *g {
                            if gn != last_done {
                                break (gn, qs.clone(), h);
                            }
                        }
                        g = cvar.wait(g).unwrap();
                    }
                };
                // Debounce 150ms: if another keystroke arrives during the wait, wake up and restart on the newer query.
                let (g, _) = cvar.wait_timeout_while(lock.lock().unwrap(), std::time::Duration::from_millis(150), |req| {
                    req.as_ref().is_none_or(|(gn, ..)| *gn == gen_)
                }).unwrap();
                if g.as_ref().is_some_and(|(gn, ..)| *gn != gen_) {
                    continue;
                }
                drop(g);
                last_done = gen_;
                if q.chars().count() < 2 || !rs.is_file() {
                    continue;
                }
                // straight to the service's pipe: no rs.exe process per query (and no full disk scan when the service is down)
                let mut found = winrust_common::search::ask_all(&q);
                // like Windows' Start: no loose .exe (every app folder's helpers), only the desktop's shortcuts (#610)
                if crate::opt(crate::Opt::StartAll) == 0 {
                    found.retain(|p| p.to_lowercase().ends_with(".lnk"));
                }
                if EXE_GEN.load(Relaxed) != gen_ {
                    continue;
                }
                // the folders the Start shortcuts' programs run from: an .exe in there is a helper (OutlookUriLauncher.exe), no app
                let windir = std::env::var("SystemRoot").unwrap_or_default();
                let app_dirs = APP_NAMES.lock().unwrap().as_ref().map(|(exes, _)| crate::loose::app_dirs(exes.keys().map(String::as_str), &windir)).unwrap_or_default();
                let mut apps = APPS.lock().unwrap();
                apps.retain(|a| !a.loose);
                // one row per name, no build output or temp copies, no app's helpers, nothing Start already lists under that name
                let listed: Vec<&str> = apps.iter().map(|a| a.lower.as_str()).collect();
                let picked: Vec<(String, Vec<u16>)> = crate::loose::pick(&found, &listed, &app_dirs, 12).into_iter().map(|(n, p)| (n, wide(p))).collect();
                let added = !picked.is_empty();
                for (name, w) in picked {
                    apps.push(AppEntry::new(name, w, true));
                }
                drop(apps);
                if added {
                    APPS_GEN.fetch_add(1, Release);
                    if START_HW.load(Relaxed) == hw {
                        unsafe { PostMessageW(hw as HWND, WM_APP_APPS, 0, 0) };
                    }
                }
            }
        });
        pair
    })
}

/// Programs that have no Start menu shortcut (a loose loliland.exe): asks rust-search for .exe files matching what is typed
/// and adds them to the app list, where the normal ranking picks them up. Debounced on a single worker thread; never blocks UI.
pub(in crate::fly) fn find_loose_exes(hw: HWND) {
    let q = QUERY.with_borrow(|q| q.trim().to_string());
    let gen_ = EXE_GEN.fetch_add(1, Relaxed) + 1;
    if q.chars().count() < 2 {
        return;
    }
    let (lock, cvar) = loose_worker();
    *lock.lock().unwrap() = Some((gen_, q, hw as isize));
    cvar.notify_one();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_shortcut_names_collapse_to_one_app() {
        let a = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Simple Live.lnk";
        let b = r"C:\Users\June\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\simple_live.lnk";
        let c = r"C:\softwares\SimpleLive\simple_live_app.exe";
        assert_eq!(pin_name_key(a), "simplelive");
        assert_eq!(pin_name_key(a), pin_name_key(b));
        assert_eq!(pin_name_key(a), pin_name_key(c));
        assert_ne!(pin_name_key(r"C:\x\Chrome.lnk"), pin_name_key(r"C:\x\Chrome Beta.lnk"));
    }
}

