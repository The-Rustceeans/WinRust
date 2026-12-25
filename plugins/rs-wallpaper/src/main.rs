//! rs-wallpaper: video wallpapers behind the desktop icons, one window per display inside the desktop's "WorkerW" (the
//! place Wallpaper Engine uses; rust-explorer's desktop has it too). rust-settings writes what to play; the player follows
//! the file and exits once nothing is chosen.
#![windows_subsystem = "windows"]

use std::{ptr::null, ptr::null_mut, time::SystemTime};
use windows::Win32::{Media::MediaFoundation::*, System::Com::*};
use windows_core::{BSTR, Interface, implement};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, POINT},
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::{CreateMutexW, GetCurrentThreadId}},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
mod covering;
use covering::{covering, covers};
use winrust_common::live_wallpaper::{self, Display, Live, displays, fill_crop};

/// The video's size is known: the crop can be set.
const WM_LOADED: u32 = WM_APP + 1;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[implement(IMFMediaEngineNotify)]
struct Notify(u32);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, p1: usize, p2: u32) -> windows_core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32 {
            unsafe { PostThreadMessageW(self.0, WM_LOADED, 0, 0) };
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            eprintln!("playback error {p1} {p2:#x}");
        }
        Ok(())
    }
}

/// The window behind the desktop icons, asking the desktop to make it first.
fn host() -> Option<HWND> {
    let mut p = winrust_common::desktop::find_winrust_desktop();
    if p.is_null() {
        p = unsafe { FindWindowW(wide("Progman").as_ptr(), null()) };
    }
    if p.is_null() {
        return None;
    }
    unsafe { SendMessageTimeoutW(p, 0x052C, 0xD, 1, SMTO_ABORTIFHUNG, 1000, null_mut()) };
    let h = winrust_common::desktop::find_wallpaper_host(p);
    (!h.is_null()).then_some(h)
}

struct Surface {
    hwnd: HWND,
    display: Display,
    video: String,
    engine: IMFMediaEngine,
    paused: std::cell::Cell<bool>, // what was asked for last
}

impl Surface {
    fn new(host: HWND, display: Display, video: String) -> windows_core::Result<Surface> {
        let (l, t, r, b) = display.rect;
        unsafe {
            let mut at = POINT { x: l, y: t };
            ScreenToClient(host, &mut at);
            let class = wide("WinRustWallpaper");
            let hwnd = CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD, at.x, at.y, r - l, b - t, host, null_mut(), GetModuleHandleW(null()), null());
            if hwnd.is_null() {
                return Err(windows_core::Error::from_thread());
            }
            let made = (|| {
                let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
                let mut attrs = None;
                MFCreateAttributes(&mut attrs, 2)?;
                let attrs: IMFAttributes = attrs.ok_or_else(windows_core::Error::empty)?;
                let notify: IMFMediaEngineNotify = Notify(GetCurrentThreadId()).into();
                attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
                attrs.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, hwnd as usize as u64)?;
                let engine = factory.CreateInstance(0, &attrs)?;
                engine.SetLoop(true)?;
                engine.SetAutoPlay(true)?;
                engine.SetSource(&BSTR::from(video.as_str()))?;
                Ok::<_, windows_core::Error>(engine)
            })();
            match made {
                Ok(engine) => Ok(Surface { hwnd, display, video, engine, paused: Default::default() }),
                Err(e) => {
                    DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    /// `sound`: the same video on two displays must be heard once.
    fn apply(&self, live: &Live, sound: bool) {
        let e = &self.engine;
        let rate = live.speed as f64 / 100.0;
        unsafe {
            let _ = e.SetMuted(!sound || live.volume == 0);
            let _ = e.SetVolume(live.volume as f64 / 100.0);
            let _ = e.SetDefaultPlaybackRate(rate);
            let _ = e.SetPlaybackRate(rate);
            let (mut vw, mut vh) = (0u32, 0u32);
            if e.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)).is_err() || vw == 0 || vh == 0 {
                return; // not loaded yet: WM_LOADED brings us back
            }
            ShowWindow(self.hwnd, SW_SHOWNA); // only now: a video that cannot be played must not cover the wallpaper with black
            let (l, t, r, b) = self.display.rect;
            let (x, y, w, h) = if live.fit { (0, 0, vw as i32, vh as i32) } else { fill_crop(vw as i32, vh as i32, r - l, b - t) };
            let src = MFVideoNormalizedRect { left: x as f32 / vw as f32, top: y as f32 / vh as f32, right: (x + w) as f32 / vw as f32, bottom: (y + h) as f32 / vh as f32 };
            let dst = windows::Win32::Foundation::RECT { left: 0, top: 0, right: r - l, bottom: b - t };
            if let Ok(ex) = e.cast::<IMFMediaEngineEx>() {
                let _ = ex.UpdateVideoStream(Some(&src), Some(&dst), Some(&MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 }));
            }
        }
    }

    /// The file is missing or Windows cannot play it.
    fn failed(&self) -> bool {
        unsafe { self.engine.GetError() }.is_ok()
    }

    /// Asks the engine, not a flag of ours: autoplay starts a video that was paused before it had loaded.
    fn pause(&self, on: bool) {
        self.paused.set(on);
        unsafe {
            if self.engine.IsPaused().as_bool() != on {
                let _ = if on { self.engine.Pause() } else { self.engine.Play() };
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
            DestroyWindow(self.hwnd); // fails harmlessly when the desktop took it along
        }
    }
}

fn modified() -> Option<SystemTime> {
    std::fs::metadata(live_wallpaper::file()?).and_then(|m| m.modified()).ok()
}

/// Makes the windows match the settings and the displays. true = something was made or removed.
fn sync(surfaces: &mut Vec<Surface>, live: &Live) -> bool {
    let want: Vec<(Display, String)> = displays().into_iter().filter_map(|d| live.video_for(&d.key).map(|v| (d.clone(), v.to_string()))).collect();
    let before = surfaces.len();
    surfaces.retain(|s| unsafe { IsWindow(s.hwnd) != 0 } && want.iter().any(|(d, v)| *d == s.display && *v == s.video));
    let mut changed = surfaces.len() != before;
    let missing: Vec<_> = want.into_iter().filter(|(d, _)| !surfaces.iter().any(|s| s.display == *d)).collect();
    if missing.is_empty() {
        return changed;
    }
    let Some(host) = host() else { return changed };
    for (d, v) in missing {
        match Surface::new(host, d, v) {
            Ok(s) => {
                surfaces.push(s);
                changed = true;
            }
            Err(e) => eprintln!("player: {e}"),
        }
    }
    changed
}

fn apply_all(surfaces: &[Surface], live: &Live) {
    for (s, sound) in surfaces.iter().zip(heard(surfaces)) {
        s.apply(live, sound);
    }
}

/// Which surfaces are heard: of those that play the same video the first one that is not paused.
fn heard(surfaces: &[Surface]) -> Vec<bool> {
    let plays = |s: &Surface| !s.paused.get();
    surfaces.iter().enumerate().map(|(i, s)| plays(s) && !surfaces[..i].iter().any(|o| plays(o) && o.video == s.video)).collect()
}

fn main() -> windows_core::Result<()> {
    unsafe {
        let name = wide(r"Local\WinRustWallpaper");
        CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(()); // the running one follows the settings file
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let class = wide("WinRustWallpaper");
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hbrBackground: GetStockObject(BLACK_BRUSH) as _, ..std::mem::zeroed() };
        RegisterClassW(&wc);

        let mut surfaces = vec![];
        let (mut live, mut stamp) = (Live::load(), modified());
        let mut ticks = 0u32;
        SetTimer(null_mut(), 0, 500, None);
        let mut m: MSG = std::mem::zeroed();
        // one pass before the first tick
        PostThreadMessageW(GetCurrentThreadId(), WM_TIMER, 0, 0);
        while winrust_common::msg::next(&mut m) {
            match m.message {
                WM_TIMER if m.hwnd.is_null() => {
                    let now = modified();
                    let edited = now != stamp;
                    if edited {
                        (live, stamp) = (Live::load(), now);
                    }
                    if !live.active() {
                        break;
                    }
                    ticks = ticks.wrapping_add(1);
                    if ticks.is_multiple_of(60) {
                        surfaces.retain(|s: &Surface| !s.failed()); // tried again every 30 s: its drive may be back
                    }
                    if sync(&mut surfaces, &live) || edited {
                        apply_all(&surfaces, &live);
                    }
                    let front = covering();
                    let game = winrust_common::eco::game_on();
                    for s in &surfaces {
                        s.pause(live.pause && (game || front.iter().any(|&w| covers(w, s.display.rect))));
                    }
                    for (s, sound) in surfaces.iter().zip(heard(&surfaces)) {
                        let _ = s.engine.SetMuted(!sound || live.volume == 0); // a covered display hands the sound on
                    }
                }
                WM_LOADED if m.hwnd.is_null() => apply_all(&surfaces, &live),
                _ => {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        drop(surfaces);
        MFShutdown()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_window_over_the_whole_display_pauses_it() {
        let screen = (0, 0, 1920, 1080);
        assert!(super::covers((0, 0, 1920, 1080), screen));
        assert!(super::covers((-8, -8, 1928, 1088), screen));
        assert!(!super::covers((0, 0, 1920, 1032), screen)); // short of the screen: maximized windows count by their screen (see covering)
        assert!(!super::covers((1920, 0, 3840, 1080), screen));
    }
}
