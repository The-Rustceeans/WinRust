use crate::autostart::{
    autostart, autostart_handled, expected_autostart, fallback_commands, same_session, store,
    mark_autostart_done, mark_session_value, missing_autostart, record_running, start_night_light,
    startup_folder_ran, startup_run,
};
use crate::overlay_boot::{Handoff, claim_overlay_singleton, desktop_window, start_topbar_fast};
use crate::restarts::{PAUSE, Restarts};
use crate::schedule;
use crate::shell::{bar_up, dir, find_exe, find_explorer_exe, hotkey_loop, log, watch_stray_windows};
use crate::{NO_WINDOW, quiet};
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetShellWindow;
use winrust_common::reg;

/// `rs-shell --overlay`: runs next to explorer.exe, which stays the real shell (Win+D / Win+E / wallpaper / Run keys are
/// its job). Starts topbar and the rust-explorer desktop on top of it and keeps the bar alive. Started from the user's
/// Run key, so it can live in a folder the user owns (Windows stopped starting our own shell at logon).
/// The rust-explorer plugin's "replace Explorer" switch (HKCU\Software\rs-shell\ReplaceExplorer = 1).
pub(crate) fn replace_on() -> bool {
    winrust_common::reg::get_dword(r"HKCU\Software\rs-shell", "ReplaceExplorer") == Some(1)
}

/// Wallpaper/desktop organisers need Explorer's actual shell, not a second Progman
/// painted over it. NativeDesktop overrides replacement AND suppresses our desktop.
/// Keeping Explorer alive alone would still leave two competing desktop surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DesktopPolicy {
    pub(crate) replace: bool,
    pub(crate) custom_desktop: bool,
}

impl DesktopPolicy {
    pub(crate) fn new(replace: bool, native: bool) -> Self {
        Self { replace: replace && !native, custom_desktop: !native }
    }
}

/// Ends the Explorer that runs as the shell (started without arguments). Folder windows (started with a path) and the COM
/// host (`/factory ... -Embedding`) are other explorer.exe processes and keep running.
fn kill_shell_explorer() {
    let n = winrust_common::proc::kill_shell_explorers();
    log(&format!("explorer shell stopped: {n}"));
}


/// Store apps (Calculator) need the immersive shell services Explorer hosted: without them activation fails with "Class not
/// registered" or a hidden window (#242). ShellAppRuntime provides them without an Explorer shell.
pub(crate) fn start_app_runtime() {
    if winrust_common::settings::explorer_shell() { return; } // any other shell window (the topbar's, our desktop's) hosts no Store apps
    let Some(root) = std::env::var_os("SystemRoot") else { return };
    let runtime = PathBuf::from(root).join(r"System32\ShellAppRuntime.exe");
    if !runtime.exists() || winrust_common::proc::pids("ShellAppRuntime.exe").into_iter().any(same_session) { return; }
    mark_autostart_done(); // whoever calls this has run the autostart
    log(&format!("ShellAppRuntime spawn -> {:?}", quiet(runtime).spawn().map(|p| p.id())));
}

/// Gives the user Explorer back (with a normal, not elevated, token: the shell must never run elevated).
pub(crate) fn start_shell_explorer() {
    let r = winrust_common::proc::start_shell_explorer();
    log(&format!("explorer shell started -> {:?}", r.map(|_| ())));
}

/// Use the same desktop-session launcher as other WinRust programs: inheriting
/// an elevated overlay's token can break packaged shell experiences.
fn start_native_explorer() {
    let started = winrust_common::launch::program(r"C:\Windows\explorer.exe");
    log(&format!("native explorer start requested: {started}"));
}

pub(crate) fn overlay() {
    unsafe { windows_sys::Win32::System::Console::FreeConsole() };
    if !claim_overlay_singleton() {
        log("overlay already running: duplicate start skipped");
        return;
    }
    let policy = DesktopPolicy::new(replace_on(), reg::get_dword(r"HKCU\Software\rs-shell", "NativeDesktop") == Some(1));
    let replace = policy.replace;
    log(&format!("overlay start (replace explorer: {replace}, native desktop: {})", !policy.custom_desktop));
    if !policy.custom_desktop && winrust_common::proc::shell_explorers().is_empty() {
        start_native_explorer();
    }
    // Explorer kept as the shell: it must be up before the bar and our desktop (each waits for it too), or it never becomes the
    // shell; and the watch below must not count the waiting bar as one that keeps dying
    if !replace {
        let t = Instant::now();
        let ok = winrust_common::settings::wait_for_explorer(Duration::from_secs(45));
        log(&format!("explorer shell {} after {} s", if ok { "up" } else { "not up" }, t.elapsed().as_secs()));
    }
    if replace { watch_stray_windows(); } // Explorer is ended below: keep its dialogs on screen (#191)
    let wp = thread::spawn(|| winrust_common::wallpaper::bmp(false)); // the BMP the desktop window paints; the system wallpaper stays Explorer's
    start_night_light();
    schedule::apply(); // the Night Light schedule saved in rust-settings (#1831), also at logon
    start_topbar_fast();
    // Win+I / Win+E / Win+D live in reshell: its Run entry may be missing (another account's HKCU), and without it Explorer's own Win+I
    // fails once the shell is gone. A second copy exits at once (one hook per session).
    let hk = find_exe("reshell.exe");
    if hk.exists() { log(&format!("reshell spawn -> {:?}", quiet(&hk).spawn().map(|_| ()))); }
    let _ = wp.join(); // the BMP conversion (only on a fresh install or a new wallpaper) finishes before the desktop paints it
    let desktop = find_explorer_exe().unwrap_or_else(|| dir().join("rust-explorer.exe"));
    let up = || !desktop_window().is_null();
    if policy.custom_desktop && desktop.exists() && !up() {
        let ok = winrust_common::launch::executable_args(&desktop, &["--desktop"]);
        log(&format!("desktop spawn (user token) -> {ok}"));
    }
    if replace {
        // Explorer is being replaced: this thread watches, the main one owns Win+D / Win+E
        thread::spawn(move || overlay_watch(policy, desktop, up));
        hotkey_loop();
    } else {
        overlay_watch(policy, desktop, up);
    }
}

/// Keeps topbar and the desktop alive. With `replace` it also ends the shell Explorer once both are up, and gives it back
/// (so the user is never left without a shell) if the bar will not stay up.
fn overlay_watch(policy: DesktopPolicy, desktop: PathBuf, up: impl Fn() -> bool) {
    let replace = policy.replace;
    let mut native_retry = Instant::now();
    let (mut misses, mut dmiss, mut killed) = (0, 0, false);
    let mut handoff = Handoff::default();
    let mut runtime_check: Option<Instant> = None;
    let began = Instant::now();
    let (mut bar, mut desk, mut desk_rest) = (Restarts::new(began), Restarts::new(began), began); // desk_rest: no desktop is started before
    let (list, expected) = if replace {
        let list = autostart();
        let (expected, untracked) = expected_autostart(&list);
        log(&format!("autostart to watch: {} exe(s) {:?}, {} other entr(ies)", expected.len(), expected, untracked));
        (list, expected)
    } else {
        (Vec::new(), Vec::new())
    };
    let relaunch = replace && !autostart_handled();
    let mut pending = if relaunch { store::enabled() } else { vec![] };
    let mut seen_procs = std::collections::HashSet::new();
    loop {
        // Poll every second until the handoff so the bar and the desktop only need ~3 s of stable checks before
        // Explorer is ended; after that the slower 3 s watch is enough.
        thread::sleep(if replace && !killed { Duration::from_secs(1) } else { Duration::from_secs(3) });
        schedule::apply(); // turns Night Light on and off at the user's times while the session runs
        if !policy.custom_desktop && native_retry.elapsed() >= Duration::from_secs(15) {
            native_retry = Instant::now();
            if winrust_common::proc::shell_explorers().is_empty() { start_native_explorer(); }
        }
        if replace && !killed {
            let processes = winrust_common::proc::list();
            record_running(&mut seen_procs, &processes);
            store::observe(&mut pending, &processes);
            // Hand over as soon as the bar and the desktop have been stable for three checks in a row (`replace`
            // implies `custom_desktop` via `DesktopPolicy::new`): waiting for Explorer's serial Run/Startup pass
            // keeps a second Progman alive while live-wallpaper apps attach to it (#1232), and the overlay starts
            // every missing entry itself right after the handover.
            if handoff.ready() {
                let missing = missing_autostart(&expected, &seen_procs);
                log(&format!("handoff to WinRust desktop (markers: {}, after {} s, not running: {:?})", startup_run(), began.elapsed().as_secs(), missing));
                kill_shell_explorer();
                killed = true;
                // Also with no Explorer to end: one that never became the shell ran no Run entry (#2954).
                thread::sleep(Duration::from_millis(600));
                // Pre-create rs-desktop's WorkerW before any autostart app runs so a live wallpaper app finds
                // its host window on the first try.
                let progman = desktop_window();
                if !progman.is_null() {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG};
                    let mut res: usize = 0;
                    unsafe { SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_ABORTIFHUNG, 1000, &mut res) };
                }
                let include_untracked_startup = !startup_folder_ran();
                let processes = winrust_common::proc::list();
                record_running(&mut seen_procs, &processes);
                store::observe(&mut pending, &processes);
                let missing_cmds = fallback_commands(&list, &seen_procs, relaunch, include_untracked_startup);
                mark_autostart_done();
                mark_session_value("StartupHasBeenRun");
                mark_session_value("WinRustAutostartDone");
                if !pending.is_empty() {
                    start_app_runtime();
                    runtime_check = Some(Instant::now());
                }
                // Keep the heavy launches 800 ms apart on one worker, even on Store-only sign-ins.
                if !missing_cmds.is_empty() || !pending.is_empty() {
                    let tasks = std::mem::take(&mut pending);
                    thread::spawn(move || store::replay(missing_cmds, tasks));
                }
                crate::runonce::start_hkcu_run_once(replace);
            }
        }
        // The runtime can exit later, leaving Snipping Tool's clipboard formats without image data.
        // Once Explorer has ended, a shell window does not mean the runtime is up: the topbar can own it, and then no Store app opens.
        if replace && runtime_check.is_none_or(|last| last.elapsed() >= Duration::from_secs(30))
            && (unsafe { GetShellWindow().is_null() } || (killed && !winrust_common::settings::explorer_lent()))
        {
            start_app_runtime();
            runtime_check = Some(Instant::now());
        }
        // after we ended Explorer, a shell Explorer is back only because Settings needs it (common/src/settings.rs ends our
        // desktop for that and brings it back when Settings closes): a desktop raised under it leaves Store apps cloaked
        // asked only when the desktop is missing: a process snapshot plus a PEB read per explorer.exe every 3 s was for nothing
        // the marker first: Settings sets it before it ends our desktop, so the gap until Explorer shows up is covered too
        let lent = || winrust_common::settings::explorer_lent() || (replace && killed && !winrust_common::proc::shell_explorers().is_empty());
        dmiss = if policy.custom_desktop && desktop.exists() && !up() && !lent() { dmiss + 1 } else { 0 };
        if dmiss >= 2 && Instant::now() >= desk_rest && !desk.allow(Instant::now()) {
            log("overlay: the desktop keeps dying, left alone for 5 minutes");
            (desk_rest, dmiss) = (Instant::now() + PAUSE, 0);
        }
        if dmiss >= 2 && Instant::now() >= desk_rest { let ok = winrust_common::launch::executable_args(&desktop, &["--desktop"]); log(&format!("desktop respawn (user token) -> {ok}")); dmiss = 0; }
        // After we ended the shell Explorer, a stray one may come back (Settings, an app, or a restart). End it again,
        // unless it is only lent by Settings. Kill promptly (no long cooldown) so a stray never stays visible for more
        // than one 3 s poll tick; the tick itself bounds how often we act.
        if replace && killed && !winrust_common::settings::explorer_lent() {
            let explorers = winrust_common::proc::shell_explorers();
            if !explorers.is_empty() {
                log(&format!("stray shell explorer detected: {}", explorers.len()));
                kill_shell_explorer();
            }
        }
        if bar_up() { misses = 0; continue; }
        misses += 1;
        if misses < 2 { continue; }
        if !bar.allow(Instant::now()) {
            // the bar will not stay up: give the system's taskbar (and, if we ended it, Explorer) back and stop
            restore_and_exit(
                replace,
                || { let _ = quiet(find_exe("topbar.exe")).arg("--restore").creation_flags(NO_WINDOW).status(); },
                start_shell_explorer,
                || log("overlay: topbar keeps dying, system shell restored"),
                std::process::exit,
            );
        }
        log("topbar respawn via scheduled task"); // a failed start counts as one of the tries
        start_topbar_fast();
        misses = 0;
    }
}

/// Restores the taskbar (and Explorer when replaced) and exits the process so `hotkey_loop()` does not stay alive (#2725).
fn restore_and_exit<R>(replace: bool, restore_bar: impl FnOnce(), restore_shell: impl FnOnce(), on_done: impl FnOnce(), exit: impl FnOnce(i32) -> R) -> R {
    restore_bar(); if replace { restore_shell(); } on_done(); exit(0)
}

/// Windows will not start a shell from a folder the user can write to (a boot from %LOCALAPPDATA% fell back to explorer),
/// so the copy in Program Files is only a loader: it runs the real rs-shell from %LOCALAPPDATA%\plugin-launcher\bin, which
/// can be updated without admin. true = the user-folder shell took over (the loader must not run the shell logic as well).
/// A missing copy or one that dies within 3 s (it started nothing yet) leaves false: the loader then does the job itself.
pub(crate) fn bootstrap() -> bool {
    let Ok(base) = std::env::var("LOCALAPPDATA") else { return false };
    let real = PathBuf::from(base).join(r"plugin-launcher\bin\rs-shell.exe");
    let me = std::env::current_exe().and_then(|p| p.canonicalize()).ok();
    let age = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    // an older user copy is a leftover (nothing writes there any more): the installed shell runs itself
    if !real.exists() || real.canonicalize().ok() == me || age(&real) < std::env::current_exe().ok().as_ref().and_then(age) {
        return false;
    }
    let t = Instant::now();
    match quiet(&real).spawn() {
        Ok(mut child) => {
            log(&format!("loader: started {}", real.display()));
            let _ = child.wait();
            t.elapsed() > Duration::from_secs(3)
        }
        Err(e) => {
            log(&format!("loader: cannot start {}: {e}", real.display()));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::restore_and_exit;
    use std::cell::RefCell;

    #[test]
    fn restore_and_exit_stops_process_after_restoring_shell_when_replacing() {
        let steps = RefCell::new(Vec::new());
        let code = restore_and_exit(
            true,
            || steps.borrow_mut().push("topbar"),
            || steps.borrow_mut().push("explorer"),
            || steps.borrow_mut().push("log"),
            |c| { steps.borrow_mut().push("exit"); c },
        );
        assert_eq!(code, 0);
        assert_eq!(*steps.borrow(), vec!["topbar", "explorer", "log", "exit"]);
    }

    #[test]
    fn restore_and_exit_skips_explorer_when_not_replacing() {
        let steps = RefCell::new(Vec::new());
        let code = restore_and_exit(
            false,
            || steps.borrow_mut().push("topbar"),
            || steps.borrow_mut().push("explorer"),
            || steps.borrow_mut().push("log"),
            |c| { steps.borrow_mut().push("exit"); c },
        );
        assert_eq!(code, 0);
        assert_eq!(*steps.borrow(), vec!["topbar", "log", "exit"]);
    }
}

