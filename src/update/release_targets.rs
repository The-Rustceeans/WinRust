use super::*;

/// Where a released file lives once installed (debloat.exe in two places). Names are the ones in payload.txt.
/// Not view-bar-spotify.exe: it lives in the user's profile (`update_widget`).
pub(super) fn targets(name: &str) -> Vec<PathBuf> {
    let pf = program_files();
    match name {
        "WinRust.exe" => vec![self_exe()],
        "rs.exe" | "rs-launcher.exe" => vec![prog_dir().join(name)],
        "Task manager.exe" => vec![tm_dir().join("rtaskmgr-win32.exe")],
        "rs-du.exe" => vec![tm_dir().join(name)],
        "debloat.exe" => vec![tm_dir().join(name), db_dir().join(name)],
        "topbar.exe" | "reshell.exe" | "oxid-settings.exe" | "rusty-lyrics.exe" => vec![bar_dir().join(name)],
        "rust-explorer.exe" => vec![rx_dir().join(name), files_dir().join(FILES_EXE)],
        "rs-shell.exe" => vec![rx_dir().join(name)],
        "rs-wallpaper.exe" => vec![st_dir().join(name)],
        "wintools.exe" => vec![wt_dir().join(name)],
        "wiztree.exe" => vec![wz_dir().join(name)], // never Program Files\wiztree: that path is also the real WizTree.exe (#410)
        "photoview.exe" | "rust-settings.exe" | "rust-shortcuts.exe" | "purge.exe" => vec![pf.join(name.trim_end_matches(".exe")).join(name)],
        _ => vec![],
    }
}

/// The payload exes each updatable (non-cleanup) plugin installs, with the paths they live at.
/// Used to tell whether an installed component differs from the copy this installer carries (the Update page).
pub(super) fn plugin_files(plugin: &str) -> Vec<(&'static str, PathBuf)> {
    match plugin {
        "rust-search" => vec![("rs.exe", prog_dir().join("rs.exe")), ("rs-launcher.exe", prog_dir().join("rs-launcher.exe"))],
        "rtaskmgr-win32" => vec![("Task manager.exe", tm_dir().join("rtaskmgr-win32.exe")), ("rs-du.exe", tm_dir().join("rs-du.exe")), ("debloat.exe", tm_dir().join("debloat.exe"))],
        "topbar" => {
            let mut v = vec![("topbar.exe", bar_dir().join("topbar.exe")), ("reshell.exe", bar_dir().join("reshell.exe")), ("oxid-settings.exe", bar_dir().join("oxid-settings.exe")), ("rusty-lyrics.exe", bar_dir().join("rusty-lyrics.exe")), ("rs-du.exe", tm_dir().join("rs-du.exe"))];
            v.extend(crate::install::vbs_exe().map(|p| ("view-bar-spotify.exe", p)));
            v
        }
        "rust-explorer" => vec![("rust-explorer.exe", rx_dir().join("rust-explorer.exe")), ("rs-shell.exe", rx_dir().join("rs-shell.exe"))],
        "rust-explorer-app" => vec![("rust-explorer.exe", files_dir().join(FILES_EXE))],
        "wintools" => vec![("wintools.exe", wt_dir().join("wintools.exe"))],
        "wiztree" => vec![("wiztree.exe", wz_dir().join("wiztree.exe"))],
        "photoview" => vec![("photoview.exe", pv_dir().join("photoview.exe"))],
        "rust-settings" => vec![("rust-settings.exe", st_dir().join("rust-settings.exe")), ("rs-wallpaper.exe", st_dir().join("rs-wallpaper.exe"))],
        "rust-shortcuts" => vec![("rust-shortcuts.exe", ks_dir().join("rust-shortcuts.exe"))],
        _ => vec![],
    }
}

pub(super) fn embedded_hashes() -> &'static std::collections::HashMap<&'static str, String> {
    static CACHE: std::sync::OnceLock<std::collections::HashMap<&'static str, String>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| PAYLOAD.iter().map(|(n, bytes)| (*n, sha256_hex(bytes))).collect())
}

/// Per-refresh staleness checker: reads `version.txt` and `disk_payload()` once, caches embedded payload digests
/// across the process, and caches on-disk file hashes within a single `refresh()` pass (e.g. shared `rs-du.exe`).
pub(crate) struct StaleCheck {
    outdated: bool,
    disk_dir: Option<PathBuf>,
    expected_cache: std::collections::HashMap<String, Option<String>>,
    installed_cache: std::collections::HashMap<PathBuf, Option<String>>,
}

impl StaleCheck {
    pub(crate) fn new() -> Self {
        let outdated = fs::read_to_string(version_file()).is_ok_and(|s| marker_outdated(current(), &s));
        Self {
            outdated,
            disk_dir: disk_payload(),
            expected_cache: std::collections::HashMap::new(),
            installed_cache: std::collections::HashMap::new(),
        }
    }

    /// Whether a component's installed files are missing, unreadable, or differ from the copies this installer
    /// carries (#1411). A downloaded installer older than the installed release offers nothing (#836).
    pub(crate) fn is_stale(&mut self, plugin: &str) -> bool {
        if self.outdated {
            return false;
        }
        let disk_dir = &self.disk_dir;
        let expected_cache = &mut self.expected_cache;
        let installed_cache = &mut self.installed_cache;
        let mut expected = |name: &str| {
            expected_cache
                .entry(name.to_string())
                .or_insert_with(|| {
                    if let Some(bytes) = disk_dir.as_ref().and_then(|d| fs::read(d.join(name)).ok()) {
                        return Some(sha256_hex(&bytes));
                    }
                    embedded_hashes().get(name).cloned()
                })
                .clone()
        };
        let mut installed = |path: &Path| {
            installed_cache
                .entry(path.to_path_buf())
                .or_insert_with(|| fs::read(path).ok().map(|b| sha256_hex(&b)))
                .clone()
        };
        engine::plugin_stale(&plugin_files(plugin), &mut expected, &mut installed)
    }
}

/// curl.exe ships with Windows 10 1803+ and Windows 11 (schannel TLS, the system's certificates).
/// shortcut: no proxy from the user's settings (the task runs as SYSTEM); switch to WinHTTP if someone needs one.
pub(super) struct CurlTransport;

impl ReleaseTransport for CurlTransport {
    fn fetch(&self, url: &str, dst: &Path) -> Result<(), String> {
        let o = Command::new(i18n::launch::system_program("curl.exe"))
            // -q first: the .curlrc of the user would be read with our rights, and it can name a file to write
            .args(["-q", "-sSL", "--proto", "=https", "--proto-redir", "=https", "--retry", "2", "--max-time", "600", "-w", "%{http_code}", "-o", &dst.to_string_lossy(), url])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| i18n::install::friendly_update_error(&e.to_string()))?;
        let code = String::from_utf8_lossy(&o.stdout).trim().parse::<u16>().unwrap_or(0);
        let stderr = String::from_utf8_lossy(&o.stderr);
        if code == 429 || code == 403 {
            let _ = fs::remove_file(dst);
            return Err(i18n::install::friendly_update_error(&format!("GitHub HTTP {code} rate limit")));
        }
        if code == 404 {
            let _ = fs::remove_file(dst);
            return Err(i18n::install::friendly_update_error("HTTP 404"));
        }
        if code >= 500 {
            let _ = fs::remove_file(dst);
            return Err(i18n::install::friendly_update_error(&format!("HTTP {code}")));
        }
        if !o.status.success() || (code != 0 && code >= 400) {
            let _ = fs::remove_file(dst);
            let raw = if !stderr.trim().is_empty() { stderr.trim().to_string() } else { format!("HTTP {code}") };
            return Err(i18n::install::friendly_update_error(&raw));
        }
        Ok(())
    }
}

