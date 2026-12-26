//! topbar: the bottom bar instead of the taskbar, plus reshell hotkeys and the PowerShell profile block.
use super::lyrics;
use crate::*;

pub(crate) fn bar_dir() -> PathBuf {
    program_files().join("topbar")
}

/// The View Bar Spotify widget lives in the signed-in user's profile, so its settings.ini is writable even though the installer
/// runs elevated. Everything in that profile is done `launch::as_user`. None when nobody is signed in.
pub(crate) fn vbs_exe() -> Option<PathBuf> {
    user_local_appdata().map(|d| d.join(r"WinRust\spotify-widget\view-bar-spotify.exe"))
}

pub(crate) fn user_local_appdata() -> Option<PathBuf> {
    winrust_common::launch::user_profile().map(|p| p.join(r"AppData\Local"))
}

pub(crate) fn user_roaming_appdata() -> Option<PathBuf> {
    winrust_common::launch::user_profile().map(|p| p.join(r"AppData\Roaming"))
}

pub(crate) const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

// topbar.cfg next to topbar.exe (the bar re-reads it every few seconds). Missing file = OneDrive hidden.
pub(crate) fn cfg_path() -> PathBuf {
    bar_dir().join("topbar.cfg")
}

pub(crate) fn od_hidden() -> bool {
    fs::read_to_string(cfg_path()).map_or(true, |c| !c.contains("hide_onedrive=0"))
}

pub(crate) fn set_od_hidden(v: bool) -> Result<(), String> {
    fs::create_dir_all(bar_dir()).and_then(|_| fs::write(cfg_path(), format!("hide_onedrive={}\n", v as u8))).map_err(|e| e.to_string())
}

// PowerShell profile block (profile.ps1 next to this file: zoxide, grep->rg, ll->eza, cat->bat) that lives exactly as long as topbar is installed.
// Written to Windows PowerShell 5.1 and, if installed, pwsh 7 (each has its own $PROFILE).
// The profile is the signed-in user's (session.rs), also when UAC was answered with another administrator.
// $o = the profile as it is, $t = without our block, $c = the encoding to write it back with. PowerShell 5.1's Get-Content takes
// UTF-8 without a BOM for ANSI, so the file is read through .NET: UTF-8 or a BOM; anything else byte for byte as Latin-1.
pub(crate) fn ps_strip() -> String {
    format!(r"$ErrorActionPreference='Stop'; {} $c=New-Object Text.UTF8Encoding($true,$true); $o=''; if(Test-Path -LiteralPath $p){{try{{$r=New-Object IO.StreamReader($p,$c,$true); try{{$o=$r.ReadToEnd(); $c=$r.CurrentEncoding}}finally{{$r.Close()}}}}catch{{$c=[Text.Encoding]::GetEncoding(28591); $o=[IO.File]::ReadAllText($p,$c)}}}}; $t=[regex]::Replace($o,'(?s)# >>> topbar >>>.*?# <<< topbar <<<\r?\n?','');", profile_path())
}
pub(crate) const PS_BLOCK: &str = include_str!("profile.ps1");
pub(crate) const SHELLS: [&str; 2] = ["powershell", "pwsh"];

// Where scripts are not allowed (the Windows default is Restricted) a profile only prints an error in every new window, so
// there the block is not written and an earlier one is taken out. Process scope is ours, not the user's: skipped.
pub(crate) fn profile_install() -> Result<(), String> {
    let add = "New-Item -Force -ItemType Directory (Split-Path $p) | Out-Null; [IO.File]::WriteAllText($p, $t.TrimEnd() + [Environment]::NewLine + $b + [Environment]::NewLine, $c)";
    let remove = "if($t.Trim()){[IO.File]::WriteAllText($p, $t, $c)}else{Remove-Item -LiteralPath $p}";
    shells_run(&format!("{}$b=@'\n{PS_BLOCK}'@; $e=Get-ExecutionPolicy -List | Where-Object {{$_.Scope -ne 'Process' -and $_.ExecutionPolicy -ne 'Undefined'}} | Select-Object -First 1; if([string]$e.ExecutionPolicy -match '^(RemoteSigned|Unrestricted|Bypass)$'){{{add}}}elseif($o.Contains('# >>> topbar >>>')){{{remove}}}", ps_strip()))
}

pub(crate) fn profile_uninstall() -> Result<(), String> {
    // a profile without our block is left as it is; one with nothing but the block is deleted
    shells_run(&format!("{} if($t -ne $o){{if($t.Trim()){{[IO.File]::WriteAllText($p, $t, $c)}}else{{Remove-Item -LiteralPath $p}}}}", ps_strip()))
}

/// Runs `script` in every shell. Only the first (always present) can fail the call: a missing pwsh is not an error.
pub(crate) fn shells_run(script: &str) -> Result<(), String> {
    let r = run(&winrust_common::launch::system_program(SHELLS[0]), &["-NoProfile", "-Command", script]);
    let _ = run(&winrust_common::launch::system_program(SHELLS[1]), &["-NoProfile", "-Command", script]);
    r
}

/// Rusty lyrics: next to the bar. It ends at once until the user switches it on ("Rusty lyrics: on" in the search).
fn lyrics_install(payload: &Path) {
    let exe = bar_dir().join("rusty-lyrics.exe");
    let _ = run("taskkill", &["/f", "/im", "rusty-lyrics.exe"]);
    soft("rusty-lyrics", put(&payload.join("rusty-lyrics.exe"), &exe));
    if user_roaming_appdata().is_some_and(|d| winrust_common::launch::as_user(|| lyrics::add(&d.join(r"WinRust\mods"))) == Some(true)) {
        let _ = winrust_common::launch::program(&exe.to_string_lossy());
    }
}

/// View Bar Spotify, its mod file and the `viewbar` command, all in the signed-in user's profile.
fn widget_install(src: &Path) {
    let (Some(exe), Some(la), Some(ra)) = (vbs_exe(), user_local_appdata(), user_roaming_appdata()) else { return };
    let _ = run("taskkill", &["/f", "/im", "view-bar-spotify.exe"]);
    let placed = winrust_common::launch::as_user(|| {
        let _ = fs::create_dir_all(exe.parent().unwrap());
        let mods = ra.join(r"WinRust\mods");
        let _ = fs::create_dir_all(&mods);
        let _ = fs::write(mods.join("view-bar-spotify.txt"), include_str!("../../mods/view-bar-spotify.txt"));
        let wa = la.join(r"Microsoft\WindowsApps");
        let _ = fs::create_dir_all(&wa);
        let _ = fs::write(wa.join("viewbar.cmd"), format!("@echo off\r\nrem View Bar Spotify\r\nset \"how=\"\r\nif /i \"%~1\"==\"off\" set \"how=--close\"\r\nstart \"\" \"{}\" %how%\r\n", exe.display()));
        put(src, &exe)
    });
    soft("view-bar-spotify", placed.unwrap_or(Ok(())));
    let _ = winrust_common::launch::program(&exe.to_string_lossy());
}

pub(crate) fn bar_install() -> Result<(), String> {
    with_payload(&["topbar.exe", "rs-du.exe", "reshell.exe", "oxid-settings.exe", "view-bar-spotify.exe", "rusty-lyrics.exe"], |d| {
        fs::create_dir_all(bar_dir()).map_err(|e| e.to_string())?;
        let _ = run("taskkill", &["/f", "/im", "oxid-settings.exe"]);
        put(&d.join("oxid-settings.exe"), &bar_dir().join("oxid-settings.exe"))?;
        widget_install(&d.join("view-bar-spotify.exe"));
        let dst = bar_dir().join("topbar.exe");
        let _ = run("taskkill", &["/f", "/im", "topbar.exe"]);
        put(&d.join("topbar.exe"), &dst)?;
        fs::create_dir_all(tm_dir()).map_err(|e| e.to_string())?;
        put(&d.join("rs-du.exe"), &tm_dir().join("rs-du.exe"))?; // topbar menu "Чистильщик диска"
        let rsh = bar_dir().join("reshell.exe"); // Win+1/2/3 desktop hotkeys, no args = hotkeys
        let _ = run("taskkill", &["/f", "/im", "reshell.exe"]);
        put(&d.join("reshell.exe"), &rsh)?;
        if logon_task("reshell", &rsh) {
            let _ = run("reg", &["delete", RUN_KEY, "/v", "reshell", "/f"]);
        } else {
            run("reg", &["add", RUN_KEY, "/v", "reshell", "/t", "REG_SZ", "/d", &format!("\"{}\"", rsh.display()), "/f"])?; // fallback
        }
        let _ = winrust_common::launch::program(&rsh.to_string_lossy());
        run(dst.to_str().unwrap(), &["--restore"])?; // clean state in case a killed instance left the taskbar hidden
        // The bar runs elevated (a task with the highest run level starts it at logon without a UAC prompt): that lets it close
        // elevated windows and click elevated apps' tray icons. It starts everything else through explorer, i.e. unelevated.
        // Fallback when the task cannot be made: the plain Run key and a normal-rights bar.
        if user_task("topbar", &dst, "", true, crate::task::When::Logon).is_ok() && crate::task::run("topbar").is_ok() {
            let _ = run("reg", &["delete", RUN_KEY, "/v", "topbar", "/f"]);
        } else {
            WARN.lock().unwrap().push(t!("задача topbar не создана: запуск через Run, без прав администратора", "topbar task was not created: it starts via Run, without administrator rights", ar: "لم تُنشأ مهمة topbar: فهي تبدأ عبر Run، دون صلاحيات المسؤول", ja: "topbar タスクを作成できませんでした: 管理者権限なしで Run 経由で起動します", pt: "a tarefa topbar não foi criada: ela inicia pelo Run, sem direitos de administrador", zh: "topbar 计划任务未创建：它将通过 Run 启动，没有管理员权限", es: "no se creó la tarea topbar: se inicia mediante Run, sin permisos de administrador", de: "Aufgabe topbar wurde nicht erstellt: Sie startet über Run, ohne Administratorrechte", fr: "la tâche topbar n’a pas été créée : elle démarre via Run, sans droits d’administrateur", tr: "topbar görevi oluşturulamadı: yönetici izni olmadan Çalıştır üzerinden başlayacak", tw: "未建立 topbar 排程工作：它將透過 Run 機碼啟動，且不具系統管理員權限", uk: "завдання topbar не створено: запуск через Run, без прав адміністратора").into());
            run("reg", &["add", RUN_KEY, "/v", "topbar", "/t", "REG_SZ", "/d", &format!("\"{}\"", dst.display()), "/f"])?;
            let _ = winrust_common::launch::program(&dst.to_string_lossy()); // normal user token, like rs-launcher
        }
        lyrics_install(d);
        soft(t!("профиль PowerShell не записан", "PowerShell profile was not written", ar: "لم يُكتب ملف تعريف PowerShell", ja: "PowerShell プロファイルを書き込めませんでした", pt: "o perfil do PowerShell não foi gravado", zh: "PowerShell 配置文件未写入", es: "no se escribió el perfil de PowerShell", de: "Das PowerShell-Profil wurde nicht geschrieben", fr: "le profil PowerShell n’a pas été écrit", tr: "PowerShell profili yazılamadı", tw: "未寫入 PowerShell 設定檔", uk: "профіль PowerShell не записано"), profile_install()); // a shell nicety, must not fail the bar install
        Ok(())
    })
}

/// The task manager's Speed page can block the Windows Start menu and widgets (boost/shell.rs), but only while the bar stands in
/// for them: without the bar there would be no Start menu at all. Only our own value goes, not another program's debugger.
fn unblock_start() {
    for exe in i18n::shell_block::SHELL_EXES {
        let key = i18n::shell_block::ifeo_key(exe);
        if i18n::reg::get_text(&key, "Debugger").is_some_and(|d| i18n::shell_block::is_noop_debugger(&d)) {
            soft(exe, run("reg", &["delete", &key, "/v", "Debugger", "/f"]));
        }
    }
}

pub(crate) fn bar_uninstall() -> Result<(), String> {
    unblock_start();
    let _ = run("reg", &["delete", RUN_KEY, "/v", "topbar", "/f"]);
    let _ = crate::task::delete("topbar");
    let _ = run("reg", &["delete", RUN_KEY, "/v", "reshell", "/f"]);
    let _ = crate::task::delete("reshell");
    let _ = run("taskkill", &["/f", "/im", "reshell.exe"]);
    let _ = run("taskkill", &["/f", "/im", "topbar.exe"]);
    winrust_common::calm::wake_all(); // the bar was the one to wake the programs it had slowed
    let _ = run("taskkill", &["/f", "/im", "oxid-settings.exe"]);
    let _ = run("taskkill", &["/f", "/im", "rusty-lyrics.exe"]);
    let _ = run("taskkill", &["/f", "/im", "view-bar-spotify.exe"]);
    if let (Some(exe), Some(la), Some(ra)) = (vbs_exe(), user_local_appdata(), user_roaming_appdata()) {
        winrust_common::launch::as_user(|| {
            lyrics::remove(&ra.join(r"WinRust\mods"));
            let dir = exe.parent().unwrap();
            if super::owned::plain_dir(dir) == Ok(true) {
                let mut files = crate::update::target_files(&exe);
                if !files.is_empty() {
                    files.extend(["settings.ini", "settings.ini.novo", "errors.log"].map(|n| dir.join(n)).into_iter().filter(|p| p.is_file()));
                }
                let _ = super::owned::remove(dir, &files);
            }
            let _ = fs::remove_file(ra.join(r"WinRust\mods\view-bar-spotify.txt"));
            let _ = fs::remove_file(la.join(r"Microsoft\WindowsApps\viewbar.cmd"));
        });
    }
    let _ = profile_uninstall();
    // Claude Code must not keep calling an exe that is about to go. The copy runs as the user (their settings.json).
    let exe = bar_dir().join("topbar.exe");
    if exe.is_file() && winrust_common::launch::executable_args(&exe, &["--claude-hooks", "off"]) {
        std::thread::sleep(std::time::Duration::from_millis(1500)); // shortcut: not awaited, see that it ran if hooks stay behind
    }
    let exe = bar_dir().join("topbar.exe"); // a killed bar cannot restore the taskbar itself
    let r = if exe.is_file() { run(exe.to_str().unwrap(), &["--restore"]) } else { Ok(()) };
    if !rx_dir().join("rust-explorer.exe").is_file() {
        winrust_common::settings::ensure_explorer_shell(); // with rust-explorer still there, rs-shell keeps the session
    }
    if r.is_ok() {
        tool_remove("topbar"); // a failed restore keeps the exe, so the uninstall can be repeated
    }
    cleaner_release(tm_dir().join("rtaskmgr-win32.exe").is_file());
    r
}
