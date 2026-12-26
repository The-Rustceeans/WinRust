//! topbar: Windows' own three-finger swipe setting while the bar runs. Takes the bar's directions out of it, tells Explorer, and
//! gives the user's values back (swipes.rs has the plan and the backup's format).

use super::*;
use swipes::{Backup, Raw};
use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_DEVNOTIFY, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices};

/// Explorer's settings cache, reached as a service of the immersive shell: what Settings calls after writing a touchpad value.
/// Its first method re-reads one value by id (swipes::IDS) and tells the shell's parts that it changed; its third reads the value
/// it holds.
#[windows::core::interface("4214f6fa-eb36-4e2f-9ca2-23fdc1832df7")]
unsafe trait IShellSettingsCache: windows::core::IUnknown {
    fn setting_changed(&self, id: u32) -> windows::core::HRESULT;
    fn unused(&self) -> windows::core::HRESULT; // not called: holds the second method's place
    fn value(&self, id: u32, out: *mut u32) -> windows::core::HRESULT;
}
const CLSID_IMMERSIVE_SHELL: windows::core::GUID = windows::core::GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239);
const SID_SETTINGS_CACHE: windows::core::GUID = windows::core::GUID::from_u128(0x53660488_8855_460b_a9ab_5cfc6b5012ca);
/// What the cache sends round (WM_SETTINGCHANGE) once it re-read a value, ours or Settings'.
const CACHE_CHANGED: &str = "SettingsCacheChangeMessage";

thread_local! {
    /// The values the bar gave Windows, to tell its own write coming back from a change the user made in Settings.
    static WRITTEN: Cell<Option<Raw>> = const { Cell::new(None) };
    /// The bar has given the swipes back (or is doing it): nothing is taken any more, until the next `start`.
    static STOPPED: Cell<bool> = const { Cell::new(false) };
    /// Whether `apply` last ran with Explorer's shell present (`Some(true)`) or absent (`Some(false)`).
    static EXPLORER_MODE: Cell<Option<bool>> = const { Cell::new(None) };
}

fn backup_file() -> PathBuf {
    appdata_file("topbar-touchpad-swipes.txt")
}

fn saved_backup() -> Option<Backup> {
    swipes::decode(&std::fs::read_to_string(backup_file()).ok()?)
}

/// Replaces the backup file whole: written beside it, then renamed over it, so a kill never leaves half a file.
fn save_backup(user: Raw, settled: bool) -> bool {
    let file = backup_file();
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, swipes::encode(Backup { user, settled })).is_ok() && std::fs::rename(&tmp, &file).is_ok()
}

fn read_windows() -> Raw {
    Raw(swipes::VALUES.map(|name| i18n::reg::get_dword(swipes::KEY, name)))
}

fn write_windows(r: Raw) -> bool {
    swipes::VALUES.iter().zip(r.0).fold(true, |ok, (name, v)| {
        ok & match v {
            Some(v) => i18n::reg::set_dword(swipes::KEY, name, v),
            None => i18n::reg::delete_value(swipes::KEY, name),
        }
    })
}

/// Explorer's settings cache. Immersive Shell runs as the interactive user (its AppID's RunAs), so this reaches the user's
/// Explorer from an elevated bar too. None: no Explorer (it reads the values when it starts).
unsafe fn settings_cache() -> Option<IShellSettingsCache> {
    use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IServiceProvider};
    CoCreateInstance::<_, IServiceProvider>(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER)
        .and_then(|sp| sp.QueryService::<IShellSettingsCache>(&SID_SETTINGS_CACHE))
        .ok()
}

/// The cache re-reads the five values under one set of ids (what Settings does after writing one), so a change applies at once.
/// A set that is not this build's makes it re-read settings that did not change.
unsafe fn reread(cache: &IShellSettingsCache, ids: [u32; 5]) {
    for id in ids {
        let _ = cache.setting_changed(id);
    }
}

/// The cache holds exactly `w` under `ids`.
unsafe fn holds(cache: &IShellSettingsCache, ids: [u32; 5], w: Raw) -> bool {
    ids.iter().zip(w.0).all(|(&id, want)| {
        let mut v = 0;
        cache.value(id, &mut v).is_ok() && Some(v) == want
    })
}

/// Tells Explorer the values changed, under every known set of ids (this build's is among them, if it is known).
unsafe fn tell_explorer() {
    if let Some(cache) = settings_cache() {
        for ids in swipes::IDS {
            reread(&cache, ids);
        }
    }
}

/// Windows gets the bar's values `w`, and Explorer must confirm it holds them: on a build whose ids are not known it would go on
/// doing the swipes itself, next to the bar. The user's values are in the backup first, marked unsettled until all is done, so a
/// run killed at any point leaves a way back (swipes::recover). false: no backup, a failed write, or Explorer did not confirm.
unsafe fn take_over(user: Raw, w: Raw) -> bool {
    if !save_backup(user, false) {
        return false;
    }
    if read_windows() != w && !write_windows(w) {
        return false;
    }
    let Some(cache) = settings_cache() else { return false };
    swipes::IDS.into_iter().any(|ids| {
        reread(&cache, ids);
        holds(&cache, ids, w)
    }) && save_backup(user, true)
}

/// Windows gets the user's values back. The backup stays (unsettled) until they are all written, so a run killed half-way, or a
/// failed write, is put right by the next start or `--restore`.
unsafe fn put_back(user: Raw) {
    if read_windows() != user {
        save_backup(user, false);
        let ok = write_windows(user);
        tell_explorer();
        if !ok {
            return;
        }
    }
    let _ = std::fs::remove_file(backup_file());
}

/// Takes the swipes the user's setting gives the bar, and listens to the pad only while it has something to do.
unsafe fn apply(bar: HWND, user: Raw) {
    let explorer_present = !find_other("Shell_TrayWnd").is_null() || settings_cache().is_some();
    EXPLORER_MODE.set(Some(explorer_present));
    let take = if explorer_present {
        let plan = swipes::plan(user);
        WRITTEN.set(plan.windows); // before Explorer is told: its notice can come in while take_over still waits for it
        let ours = plan.windows.filter(|&w| take_over(user, w));
        WRITTEN.set(ours);
        if ours.is_none() {
            put_back(user); // nothing to take, or no way back: Windows keeps the swipes
        }
        if ours.is_some() { plan.take } else { [Take::None; 4] }
    } else {
        WRITTEN.set(None);
        put_back(user); // no Explorer running to race us: keep the user's registry clean and handle swipes directly
        swipes::plan_without_explorer(user).take
    };
    TAKE.set(take);
    let rid = if swipes::has_take(take) {
        RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: TOUCH_PAD, dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwndTarget: bar }
    } else {
        RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: TOUCH_PAD, dwFlags: RIDEV_REMOVE, hwndTarget: null_mut() }
    };
    RegisterRawInputDevices(&rid, 1, size_of::<RAWINPUTDEVICE>() as u32);
}

/// At start. A backup left by a run that did not stop cleanly says what the user's setting is (swipes::recover).
pub(crate) unsafe fn start(bar: HWND) {
    STOPPED.set(false);
    EXPLORER_MODE.set(None);
    ChangeWindowMessageFilterEx(bar, WM_SETTINGCHANGE, MSGFLT_ALLOW, null_mut()); // the cache's notice comes from the unelevated shell
    apply(bar, swipes::recover(saved_backup(), read_windows()));
}

/// Explorer appeared or went away while the bar runs: switch between the Explorer-confirmed takeover and direct handling.
pub(crate) unsafe fn sync_explorer(bar: HWND) {
    if STOPPED.get() || bar.is_null() || BAR.load(Relaxed) != bar as isize {
        return;
    }
    let explorer_present = !find_other("Shell_TrayWnd").is_null() || settings_cache().is_some();
    if EXPLORER_MODE.get() != Some(explorer_present) {
        apply(bar, swipes::recover(saved_backup(), read_windows()));
    }
}

/// When the bar stops, and `topbar --restore` after it was killed: Windows gets the user's setting back (swipes::recover).
/// Explorer's notice of the change can reach the bar's window while this still waits for Explorer (a COM call lets sent messages
/// in), or later: STOPPED comes first, or the bar would take that for the user's choice, and take the swipes again on its way out.
pub(crate) unsafe fn give_back() {
    STOPPED.set(true);
    EXPLORER_MODE.set(None);
    TAKE.set([Take::None; 4]);
    WRITTEN.set(None);
    if let Some(b) = saved_backup() {
        put_back(swipes::recover(Some(b), read_windows()));
    }
}

/// WM_SETTINGCHANGE on the bar: after Explorer's cache re-read a value, a swipe value other than the bar's own is the user's new
/// choice in Settings, and the bar takes its part of that one. The values it did not change are the backup's (swipes::recover).
pub(crate) unsafe fn setting_changed(bar: HWND, lp: LPARAM) {
    if lp == 0 || STOPPED.get() || BAR.load(Relaxed) != bar as isize {
        return;
    }
    let s = lp as *const u16;
    let n = (0..64).take_while(|&i| *s.add(i) != 0).count();
    if String::from_utf16_lossy(std::slice::from_raw_parts(s, n)) != CACHE_CHANGED {
        return;
    }
    let now = read_windows();
    if swipes::takes_anew(STOPPED.get(), WRITTEN.get(), now) {
        apply(bar, swipes::recover(saved_backup(), now));
    }
}

#[cfg(test)]
mod live {
    //! `cargo test -p topbar --bin topbar live_swipe_setting -- --ignored --nocapture --test-threads=1`
    //! Drives the real registry values, backup file and Explorer's settings cache through each way the bar can stop, without
    //! starting a bar, and checks what Explorer's cache holds after each. `.._with_a_bar_window` does it with a hidden window in
    //! the bar's place, which gets Explorer's notices as the bar does. Puts the user's values and backup file back afterwards,
    //! also after a failure. Refuses to run next to a running bar, which would take each of its writes for the user's choice.
    use super::*;

    /// Puts the machine back as the test found it.
    struct Keep(Raw, Option<String>);
    impl Drop for Keep {
        fn drop(&mut self) {
            write_windows(self.0);
            match &self.1 {
                Some(text) => { let _ = std::fs::write(backup_file(), text); }
                None => { let _ = std::fs::remove_file(backup_file()); }
            }
            unsafe { tell_explorer(); }
        }
    }

    /// What Explorer's cache holds under `ids`.
    unsafe fn cached(cache: &IShellSettingsCache, ids: [u32; 5]) -> [Option<u32>; 5] {
        ids.map(|id| {
            let mut v = 0;
            cache.value(id, &mut v).is_ok().then_some(v)
        })
    }

    #[test]
    #[ignore = "changes the user's touchpad swipe setting for a moment, and tells Explorer"]
    fn live_swipe_setting() {
        unsafe {
            assert!(FindWindowW(wide("topbar").as_ptr(), null()).is_null(), "close the bar first: it would take the test's values for yours");
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let _keep = Keep(read_windows(), std::fs::read_to_string(backup_file()).ok());
            let cache = settings_cache().expect("Explorer's settings cache");
            // Windows' default set, written out: Explorer's cache must then hold exactly these values
            let user = Raw([Some(1), Some(1), Some(2), Some(1), Some(3)]);
            assert!(write_windows(user));
            let _ = std::fs::remove_file(backup_file());
            let w = swipes::plan(user).windows.unwrap();
            let half = |from: Raw, to: Raw| Raw([to.0[0], to.0[1], from.0[2], from.0[3], from.0[4]]); // killed after two writes

            if !take_over(user, w) {
                // a build whose ids are not known: the bar must leave the swipes to Windows, with the user's values in place
                put_back(user);
                assert_eq!(read_windows(), user, "registry");
                assert!(!backup_file().exists(), "backup file left");
                for ids in swipes::IDS {
                    println!("    known ids {ids:x?}: Explorer holds {:?}", cached(&cache, ids));
                }
                println!("ok  this Windows build's ids are not known: Explorer did not confirm, so the bar leaves the swipes to Windows");
                return;
            }
            let ids = swipes::IDS.into_iter().find(|&ids| holds(&cache, ids, w)).unwrap();
            let given_back = |user: Raw, what: &str| {
                assert_eq!(read_windows(), user, "{what}: registry");
                assert!(!backup_file().exists(), "{what}: backup file left");
                assert!(holds(&cache, ids, user), "{what}: Explorer's cache holds {:?}", cached(&cache, ids));
                println!("ok  {what}");
            };

            // the bar takes over: Explorer's cache has the directions on "Nothing" at once
            assert_eq!(read_windows(), w);
            assert_eq!(saved_backup(), Some(Backup { user, settled: true }));
            println!("ok  take over: ids {ids:x?}, Explorer's cache {:?}", cached(&cache, ids));

            // stops cleanly (WM_DESTROY)
            give_back();
            given_back(user, "bar closed");

            // killed while running, then started again: the next start finds the user's setting
            assert!(take_over(user, w));
            assert_eq!(swipes::recover(saved_backup(), read_windows()), user);
            println!("ok  killed, next start knows the user's setting");
            // ... or `--restore` (watchdog, uninstall, update, end of trial)
            give_back();
            given_back(user, "killed, then --restore");

            // killed half-way through taking over
            assert!(save_backup(user, false));
            assert!(write_windows(half(user, w)));
            give_back();
            given_back(user, "killed half-way taking over, then --restore");

            // killed half-way through giving back, then started again: takes over cleanly from the mix
            assert!(take_over(user, w));
            assert!(save_backup(user, false));
            assert!(write_windows(half(w, user)));
            let found = swipes::recover(saved_backup(), read_windows());
            assert_eq!(found, user);
            assert!(take_over(found, w));
            assert_eq!(read_windows(), w);
            give_back();
            given_back(user, "killed half-way giving back, next start, then closed");

            // killed, and the user picked another set in Settings before the bar ran again: their choice stays
            assert!(take_over(user, w));
            let chosen = Raw([Some(2), w.0[1], w.0[2], w.0[3], w.0[4]]); // Settings writes the set only
            assert!(write_windows(chosen));
            reread(&cache, ids); // what Settings does
            give_back();
            let chosen = Raw([Some(2), user.0[1], user.0[2], user.0[3], user.0[4]]); // the directions are the user's, not the bar's
            given_back(chosen, "killed, user changed Settings, then --restore");

            // ... or changed one direction of the preset: a custom set now, the other directions as the preset had them
            assert!(write_windows(user));
            assert!(take_over(user, w));
            assert!(write_windows(Raw([w.0[0], w.0[1], w.0[2], w.0[3], Some(13)]))); // Settings writes the direction only
            reread(&cache, ids);
            give_back();
            given_back(Raw([Some(0xFFFF), Some(1), Some(2), Some(1), Some(13)]), "killed, user changed a direction, then --restore");

            // a leftover temporary file from a kill during the backup's write changes nothing
            assert!(write_windows(user));
            std::fs::write(backup_file().with_extension("tmp"), "Three").unwrap();
            assert!(take_over(user, w));
            assert_eq!(saved_backup(), Some(Backup { user, settled: true }));
            give_back();
            given_back(user, "stale temporary file");
        }
    }

    /// The bar's window as far as the swipes go: Explorer's notices, and giving the swipes back when it is destroyed.
    unsafe extern "system" fn bar_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_SETTINGCHANGE => setting_changed(h, lp),
            WM_DESTROY => give_back(),
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }

    /// The hidden window in the bar's place. Gone (and BAR cleared) before `Keep` puts the user's values back, also after a failure.
    struct Window(HWND);
    impl Drop for Window {
        fn drop(&mut self) {
            unsafe {
                if IsWindow(self.0) != 0 {
                    DestroyWindow(self.0);
                }
            }
            BAR.store(0, Relaxed);
        }
    }

    /// Handles what Explorer sends for a while: its notices may come after the call that caused them.
    unsafe fn pump(ms: u64) {
        let end = GetTickCount64() + ms;
        let mut m: MSG = zeroed();
        while GetTickCount64() < end {
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "changes the user's touchpad swipe setting for a moment, and tells Explorer"]
    fn live_swipe_setting_with_a_bar_window() {
        unsafe {
            assert!(FindWindowW(wide("topbar").as_ptr(), null()).is_null(), "close the bar first: it would take the test's values for yours");
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let _keep = Keep(read_windows(), std::fs::read_to_string(backup_file()).ok());
            let cache = settings_cache().expect("Explorer's settings cache");
            let class = wide("topbar_swipes_test");
            let hi = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(bar_proc), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
            let open = || {
                let h = CreateWindowExW(0, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
                assert!(!h.is_null(), "no window");
                BAR.store(h as isize, Relaxed);
                start(h);
                pump(500);
                Window(h)
            };
            let close = |bar: Window, user: Raw, what: &str| {
                DestroyWindow(bar.0);
                pump(500);
                assert_eq!(read_windows(), user, "{what}: registry");
                assert!(!backup_file().exists(), "{what}: backup file left");
                println!("ok  {what}");
            };
            // the user's values: none written (Windows' defaults), and the default set written out
            for user in [Raw::default(), Raw([Some(1), Some(1), Some(2), Some(1), Some(3)])] {
                assert!(write_windows(user));
                let _ = std::fs::remove_file(backup_file());
                let w = swipes::plan(user).windows.unwrap();
                let bar = open();
                if WRITTEN.get().is_none() {
                    assert_eq!(read_windows(), user, "registry");
                    println!("ok  this Windows build's ids are not known: the bar leaves the swipes to Windows");
                    return;
                }
                assert_eq!(read_windows(), w, "taken");
                close(bar, user, "bar window closed");

                // the bar opened again takes the swipes again; a set picked in Settings meanwhile is taken, and stays after it closes
                let bar = open();
                assert_eq!(read_windows(), w, "taken again");
                let chosen = Raw([Some(2), w.0[1], w.0[2], w.0[3], w.0[4]]); // Settings writes the set only
                assert!(write_windows(chosen));
                swipes::IDS.into_iter().for_each(|ids| reread(&cache, ids)); // what Settings does
                pump(500);
                let chosen = Raw([Some(2), user.0[1], user.0[2], user.0[3], user.0[4]]); // the directions are the user's, not the bar's
                assert_eq!(Some(read_windows()), swipes::plan(chosen).windows, "the user's new choice taken");
                close(bar, chosen, "user changed Settings while the bar ran, then closed");

                // one direction of the preset changed in Settings, then again: a custom set, the other directions as the preset had them
                assert!(write_windows(user));
                let bar = open();
                assert_eq!(read_windows(), w, "taken from the preset");
                let custom = |down| Raw([Some(0xFFFF), Some(1), Some(2), Some(1), Some(down)]);
                for down in [13, 11] {
                    let held = read_windows();
                    assert!(write_windows(Raw([held.0[0], held.0[1], held.0[2], held.0[3], Some(down)]))); // Settings writes the direction only
                    swipes::IDS.into_iter().for_each(|ids| reread(&cache, ids));
                    pump(500);
                    assert_eq!(Some(read_windows()), swipes::plan(custom(down)).windows, "the changed direction taken");
                    assert_eq!(saved_backup(), Some(Backup { user: custom(down), settled: true }));
                }
                close(bar, custom(11), "user changed a direction of the preset twice while the bar ran, then closed");
            }
        }
    }
}
