//! Running component staleness detection and restart helpers.
use super::{component_label, installed_components};
use crate::tf;
use std::{fs, path::{Path, PathBuf}};

/// Runtime status of an installed WinRust component relative to the latest check and running processes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompState {
    UpToDate,
    UpdateAvailable,
    RestartNeeded,
}

/// Returns the executable paths belonging to a component id under `%ProgramFiles%`.
pub fn component_exe_paths(id: &str) -> Vec<PathBuf> {
    let pf = PathBuf::from(crate::launch::program_files_dir());
    match id {
        "topbar" => vec![pf.join(r"topbar\topbar.exe"), pf.join(r"topbar\reshell.exe"), pf.join(r"topbar\oxid-settings.exe"), pf.join(r"topbar\rusty-lyrics.exe")],
        "rust-explorer" => vec![pf.join(r"rust-explorer\rs-shell.exe"), pf.join(r"rust-explorer\rust-explorer.exe")],
        "rust-explorer-app" => vec![pf.join(r"winrust-files\rs-files.exe")],
        "rust-search" => vec![pf.join(r"rs-search\rs-launcher.exe"), pf.join(r"rs-search\rs.exe")],
        "rtaskmgr-win32" => vec![pf.join(r"rtaskmgr\rtaskmgr-win32.exe")],
        "rust-settings" => vec![pf.join(r"rust-settings\rust-settings.exe"), pf.join(r"rust-settings\rs-wallpaper.exe")],
        "rust-shortcuts" => vec![pf.join(r"rust-shortcuts\rust-shortcuts.exe")],
        "photoview" => vec![pf.join(r"photoview\photoview.exe")],
        "wiztree" => vec![pf.join(r"winrust-disk\wiztree.exe")],
        "wintools" => vec![pf.join(r"wintools\wintools.exe")],
        "debloat" => vec![pf.join(r"debloat\debloat.exe")],
        "purge" => vec![pf.join(r"purge\purge.exe")],
        _ => vec![],
    }
}

pub fn matches_exe_or_old(proc_path_lower: &str, target_lower: &str) -> bool {
    proc_path_lower == target_lower || proc_path_lower.starts_with(&format!("{target_lower}.old"))
}

pub fn is_running_stale(proc_path_lower: &str, target_lower: &str, created_100ns: Option<u64>, file_mtime_100ns: Option<u64>) -> bool {
    if proc_path_lower.starts_with(&format!("{target_lower}.old")) {
        return true;
    }
    if proc_path_lower == target_lower {
        if let (Some(c), Some(m)) = (created_100ns, file_mtime_100ns) {
            return c.saturating_add(10_000_000) < m;
        }
    }
    false
}

fn file_mtime_100ns(path: &Path) -> Option<u64> {
    use std::os::windows::fs::MetadataExt;
    fs::metadata(path).ok().map(|m| m.last_write_time())
}

fn process_created_100ns(pid: u32) -> Option<u64> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let (mut created, mut exit, mut kern, mut user): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        let ok = GetProcessTimes(h, &mut created, &mut exit, &mut kern, &mut user) != 0;
        CloseHandle(h);
        ok.then_some(((created.dwHighDateTime as u64) << 32) | (created.dwLowDateTime as u64))
    }
}

/// Snapshot of running processes `(pid, lowercase_exe_path, created_100ns)`.
pub fn running_exe_snapshot() -> Vec<(u32, String, Option<u64>)> {
    crate::proc::list()
        .into_iter()
        .filter_map(|(pid, _)| {
            let p = crate::proc::exe_path(pid)?.to_lowercase();
            Some((pid, p, process_created_100ns(pid)))
        })
        .collect()
}

/// Returns the ids of installed components currently running an older (`.old*` or pre-update) binary.
pub fn stale_components(comps: &[(&'static str, &'static str)]) -> std::collections::HashSet<&'static str> {
    let procs = running_exe_snapshot();
    let mut out = std::collections::HashSet::new();
    for &(id, _) in comps {
        for path in component_exe_paths(id) {
            let target = path.to_string_lossy().to_lowercase();
            let mtime = file_mtime_100ns(&path);
            if procs.iter().any(|(_, p, created)| is_running_stale(p, &target, *created, mtime)) {
                out.insert(id);
                break;
            }
        }
    }
    out
}

/// Returns `(id, label, state)` for every installed component, matching the updater's real status.
pub fn component_statuses(latest: Option<&str>) -> Vec<(&'static str, &'static str, CompState)> {
    let comps = installed_components();
    let stale = stale_components(&comps);
    let has_update = latest.is_some();
    comps
        .into_iter()
        .map(|(id, label)| {
            let st = if stale.contains(id) {
                CompState::RestartNeeded
            } else if has_update {
                CompState::UpdateAvailable
            } else {
                CompState::UpToDate
            };
            (id, label, st)
        })
        .collect()
}

/// Reads the most recent `autoupdate:` line from `%ProgramData%\plugin-launcher\install.log`
/// (legacy releases write there instead of `update-state.txt`).
pub fn read_last_install_log_autoupdate() -> Option<String> {
    let pd = crate::launch::program_data_dir();
    let log = fs::read_to_string(PathBuf::from(pd).join(r"plugin-launcher\install.log")).ok()?;
    let line = log.lines().rev().find(|l| l.contains("autoupdate:"))?;
    let msg = line.split_once("autoupdate:").map(|(_, rest)| rest.trim()).unwrap_or(line.trim());
    (!msg.is_empty()).then(|| msg.to_string())
}

/// Restarts every stale running process belonging to `id` (skipping the current PID so an elevated helper
/// never terminates itself). Returns `Err` if a stale process could not be stopped.
pub fn restart_stale_component(
    id: &str,
    run_task: impl Fn(&str) -> bool,
    run_task_prefix: impl Fn(&str) -> usize,
) -> Result<(), String> {
    let paths = component_exe_paths(id);
    if paths.is_empty() {
        return Ok(());
    }
    let my_pid = std::process::id();
    let procs = running_exe_snapshot();
    let mut killed_any = false;
    let mut need_overlay = false;
    let mut need_rs_search = false;
    let mut relaunch: Vec<(PathBuf, Option<&'static str>)> = vec![];
    let mut night_light = None;

    for path in &paths {
        let target = path.to_string_lossy().to_lowercase();
        let mtime = file_mtime_100ns(path);
        let stale_pids: Vec<u32> = procs
            .iter()
            .filter(|(pid, p, created)| *pid != my_pid && is_running_stale(p, &target, *created, mtime))
            .map(|(pid, _, _)| *pid)
            .collect();
        if stale_pids.is_empty() {
            continue;
        }
        let windows = super::close::windows_of(&stale_pids);
        if id == "wintools" {
            super::close::close(&stale_pids, &windows);
            killed_any = true;
            continue;
        }
        for (pid, p, _) in &procs {
            if stale_pids.contains(pid) && matches_exe_or_old(p, &target) {
                crate::proc::kill(*pid);
                killed_any = true;
            }
        }
        if id == "rust-explorer" {
            need_overlay = true;
        } else if id == "rust-search" && target.ends_with(r"\rs.exe") {
            need_rs_search = true;
        } else if path.is_file() {
            let file_name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let (task, should_relaunch) = match file_name.as_str() {
                "topbar.exe" => (Some("topbar"), true),
                "reshell.exe" => (Some("reshell"), true),
                "rs-launcher.exe" => (Some("rs-launcher"), true),
                "rust-settings.exe" => {
                    // the night light is a hidden helper of the same exe; without it the filter goes at the next game or sleep
                    night_light = crate::reg::get_dword(r"HKCU\Software\WinRust\NightLight", "Kelvin").is_some_and(|k| k > 0).then(|| path.clone());
                    (None, !windows.is_empty())
                }
                "oxid-settings.exe" | "photoview.exe" | "debloat.exe" | "purge.exe" => (None, false),
                _ => (None, true),
            };
            if should_relaunch {
                relaunch.push((path.clone(), task));
            }
        }
    }

    if !killed_any {
        return Ok(());
    }
    std::thread::sleep(std::time::Duration::from_millis(250));

    if need_overlay && !run_task("rs-overlay") {
        let pf = PathBuf::from(crate::launch::program_files_dir());
        let sh = pf.join(r"rust-explorer\rs-shell.exe");
        // Prefer starting rs-shell directly with the desktop user's normal token: `explorer.exe <shortcut>`
        // shows error -2147219195 when Explorer is replaced by WinRust.
        if !(sh.is_file() && crate::launch::executable_args(&sh, &["--overlay"])) {
            let pd = crate::launch::program_data_dir();
            let lnk = PathBuf::from(pd).join(r"plugin-launcher\rs-overlay.lnk");
            if lnk.is_file() {
                let _ = std::process::Command::new(crate::launch::system_program("explorer.exe")).arg(&lnk).spawn();
            }
        }
    }
    if need_rs_search && run_task_prefix("rs-search-") == 0 {
        use std::os::windows::process::CommandExt;
        let pf = PathBuf::from(crate::launch::program_files_dir());
        let rs = pf.join(r"rs-search\rs.exe");
        if rs.is_file() {
            let _ = std::process::Command::new(rs).arg("--install").creation_flags(0x0800_0000).status();
        }
    }
    if let Some(exe) = night_light {
        crate::launch::executable_args(&exe, &["--nightlight"]);
    }
    for (exe, task) in relaunch {
        let started = task.is_some_and(&run_task);
        if !started {
            if matches!(task, Some("topbar")) {
                // Keep topbar elevated if task launch is unavailable (e.g. from Settings helper).
                let _ = std::process::Command::new(&exe).spawn();
            } else {
                let _ = crate::launch::program(&exe.to_string_lossy());
            }
        }
    }
    // Verify no stale process survived (e.g. access denied when terminating an elevated process).
    std::thread::sleep(std::time::Duration::from_millis(200));
    let still_procs = running_exe_snapshot();
    for path in &paths {
        let target = path.to_string_lossy().to_lowercase();
        let mtime = file_mtime_100ns(path);
        if still_procs.iter().any(|(pid, p, created)| *pid != my_pid && is_running_stale(p, &target, *created, mtime)) {
            return Err(tf!(
                "{} всё ещё запущен в старой версии",
                "{} is still running the old version", ar: "{} لا يزال يعمل بالإصدار القديم",
                ja: "{} は古いバージョンのまま実行中です",
                pt: "{} ainda está executando a versão antiga",
                zh: "{} 仍在运行旧版本",
                es: "{} sigue ejecutando la versión anterior",
                de: "{} läuft noch in der alten Version",
                fr: "{} exécute toujours l’ancienne version",
                tr: "{} hâlâ eski sürümü çalıştırıyor",
                tw: "{} 仍在執行舊版本",
                ko: "{}이(가) 아직 이전 버전으로 실행 중입니다", uk: "{} усе ще працює у старій версії", it: "{} sta ancora eseguendo la vecchia versione",
                component_label(id)
            ));
        }
    }
    Ok(())
}

/// Restarts all stale installed components, restarting `rust-settings` last.
pub fn restart_all_stale_components(
    run_task: impl Fn(&str) -> bool,
    run_task_prefix: impl Fn(&str) -> usize,
) -> Result<usize, String> {
    let mut comps = installed_components();
    comps.sort_by_key(|&(id, _)| usize::from(id == "rust-settings"));
    let stale = stale_components(&comps);
    let mut restarted = 0;
    let mut errs = vec![];
    for (id, _) in comps {
        if stale.contains(id) {
            match restart_stale_component(id, &run_task, &run_task_prefix) {
                Ok(()) => restarted += 1,
                Err(e) => errs.push(e),
            }
        }
    }
    if errs.is_empty() { Ok(restarted) } else { Err(errs.join("; ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_settings_component_tracks_wallpaper_player() {
        let pf = PathBuf::from(crate::launch::program_files_dir());
        assert_eq!(
            component_exe_paths("rust-settings"),
            vec![pf.join(r"rust-settings\rust-settings.exe"), pf.join(r"rust-settings\rs-wallpaper.exe")]
        );
    }
}

