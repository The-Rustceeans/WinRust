//! Fundo 3D atras dos icones, num processo proprio ("--fundo"): so ele usa a placa de video, e a memoria volta quando e desligado.
//! Duas janelas dentro da area de trabalho: a cena, do tamanho do monitor, e uma invisivel sobre o painel, que recebe o mouse
//! (o WinRust entrega cliques a janelas menores que o monitor e deixa o resto para os icones).
use crate::{app::ask_name, clip::*, design::*, gpu::*, log, media::{self, Do}, mirror::{Mirror, main_dpi}, scene::{Cover, Scene}, settings, t, volume};
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Graphics::{DirectComposition::IDCompositionTarget, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, StationsAndDesktops::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::*};

const CLASS: PCWSTR = w!("ViewBarSpotifyFundo");
const WM_MEDIA: u32 = WM_APP + 1;
const WM_VOLUME: u32 = WM_APP + 2;
const WM_TEST: u32 = WM_APP + 3;
const FRAME: usize = 1;
const CHECK: usize = 2;

struct Back {
    desktop: HWND, host: HWND, picture: HWND, mouse: HWND, parent: HANDLE, pid: u32,
    gpu: Gpu, target: IDCompositionTarget, scene: Scene, clip: Clip, videos: Videos, mirror: Mirror, pulse: volume::Pulse,
    wide: i32, high: i32, scale: i32, origin: POINT, corner: (i32, i32),
    motion: Motion, design: Design, covered: bool, last: Instant, frames: u32, ticks: u32, wheel: i32,
    track: u32, title: String, since: Instant, down: (f64, f64), grab: (f64, f64), hit: Option<Do>, pressed: bool, dragging: bool, hand: bool,
    forced: Option<bool>, count: u32, counted: Instant, photo: Option<String>,
}

thread_local!(static BACK: RefCell<Option<Back>> = const { RefCell::new(None) });

fn child(parent: HWND, class: PCWSTR, title: PCWSTR) -> Option<HWND> { unsafe { FindWindowExW(Some(parent), None, class, title).ok() } }
/// Pede ao WinRust para olhar de novo quais janelas estao no fundo.
fn refresh(desktop: HWND) { unsafe { SendMessageTimeoutW(desktop, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None); } }
fn screen() -> (i32, i32) { unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } }

/// A area de trabalho do WinRust; sem ela nao ha onde abrir.
pub fn desktop() -> Option<HWND> {
    unsafe {
        let mut cur = None;
        while let Ok(h) = FindWindowExW(None, cur, w!("Progman"), PCWSTR::null()) {
            let p = GetPropW(h, w!("WinRustDesktop"));
            if !p.is_invalid() && !p.0.is_null() { return Some(h); }
            cur = Some(h);
        }
        FindWindowW(w!("Progman"), w!("rs-desktop")).ok()
    }
}

fn wallpaper_host(desktop: HWND) -> Option<HWND> {
    if let Some(h) = child(desktop, w!("WorkerW"), PCWSTR::null()) { return Some(h); }
    unsafe extern "system" fn find(top: HWND, lp: LPARAM) -> BOOL {
        if child(top, w!("SHELLDLL_DefView"), PCWSTR::null()).is_some() {
            if let Ok(w) = unsafe { FindWindowExW(None, Some(top), w!("WorkerW"), PCWSTR::null()) } {
                unsafe { *(lp.0 as *mut Option<HWND>) = Some(w); }
                return false.into();
            }
        }
        true.into()
    }
    let mut host = None;
    unsafe { let _ = EnumWindows(Some(find), LPARAM(&raw mut host as isize)); }
    host
}

pub fn run(pid: u32) -> Result<()> {
    unsafe {
        let Some(desktop) = desktop() else { return Ok(()) }; // o widget tenta de novo em alguns segundos
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        refresh(desktop);
        let Some(host) = wallpaper_host(desktop) else { return Ok(()) };
        let (wide, high) = screen();
        let mut origin = POINT::default(); // canto do monitor principal dentro da area de trabalho
        let _ = ScreenToClient(host, &mut origin);
        let style = WS_CHILD | WS_CLIPSIBLINGS;
        let picture = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("View Bar Spotify backdrop"), style, origin.x, origin.y, wide, high, Some(host), None, Some(inst), None)?;
        // 1 de 255: o olho nao ve, o mouse acerta
        let mouse = CreateWindowExW(WS_EX_LAYERED, CLASS, w!("View Bar Spotify mouse"), style, 0, 0, 10, 10, Some(host), None, Some(inst), None)?;
        SetLayeredWindowAttributes(mouse, COLORREF(0), 1, LWA_ALPHA)?;

        let gpu = Gpu::new(wide as u32, high as u32)?;
        let target = gpu.place(picture)?;
        gpu.move_to(None, &target)?;
        let mut scene = Scene::new(&gpu)?;
        scene.middle = child(desktop, w!("SysListView32"), PCWSTR::null()).is_none_or(|h| !IsWindowVisible(h).as_bool()); // sem icones, fica no meio
        let design = Design::load();
        scene.apply(&gpu, design.clone());
        scene.show_clock();
        let now = Instant::now();
        let mut b = Back {
            desktop, host, picture, mouse, parent: OpenProcess(PROCESS_SYNCHRONIZE, false, pid).unwrap_or_default(), pid,
            gpu, target, scene, clip: Clip::default(), videos: Videos::new(), mirror: Mirror::new(desktop, wide, high), pulse: Default::default(),
            wide, high, scale: main_dpi(), origin, corner: (0, 0),
            motion: Motion::load(), design, covered: false, last: now, frames: 0, ticks: 0, wheel: 0,
            track: u32::MAX, title: String::new(), since: now, down: (0.0, 0.0), grab: (0.0, 0.0), hit: None, pressed: false, dragging: false, hand: false,
            forced: None, count: 0, counted: now, photo: None,
        };
        SetWindowPos(picture, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        b.place_mouse();
        BACK.set(Some(b));
        let to = mouse.0 as isize;
        let post = move |m: u32, l: isize| { let _ = PostMessageW(Some(HWND(to as _)), m, WPARAM(0), LPARAM(l)); };
        media::start(300, move |_| post(WM_MEDIA, 0));
        if media::testing() { std::thread::spawn(move || for l in std::io::stdin().lines().map_while(std::result::Result::ok) { post(WM_TEST, Box::into_raw(Box::new(l)) as isize) }); }
        SetTimer(Some(mouse), FRAME, 30, None);
        SetTimer(Some(mouse), CHECK, 500, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() { DispatchMessageW(&msg); }
        if let Some(mut b) = BACK.take() {
            b.pulse.run(false);
            b.mirror.close(&b.gpu, &b.target);
            b.clip.show(&b.gpu, None);
            b.mirror.end();
            let desktop = b.desktop;
            let _ = DestroyWindow(b.mouse);
            let _ = DestroyWindow(b.picture);
            drop(b);
            refresh(desktop);
        }
        std::process::exit(0)
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY && BACK.with(|b| b.try_borrow().is_ok_and(|b| b.as_ref().is_some_and(|b| b.picture == h))) { unsafe { PostQuitMessage(0) } } // a area de trabalho foi reiniciada
    let done = BACK.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().filter(|b| b.mouse == h).and_then(|b| b.handle(msg, wp, lp))));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

impl Back {
    fn handle(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let here = |s: &Back| ((s.corner.0 + lp.0 as i16 as i32) as f64, (s.corner.1 + (lp.0 >> 16) as i16 as i32) as f64);
        let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        match msg {
            WM_TIMER if wp.0 == FRAME => self.frame(),
            WM_TIMER => self.check(),
            WM_MEDIA => {
                let had = self.scene.has_panel();
                self.scene.show_media(&self.gpu, media::snap(), self.covered || self.motion == Motion::Still);
                if had != self.scene.has_panel() { self.place_mouse() }
                self.show_clip();
            }
            WM_VOLUME => self.scene.toast(if lp.0 < 0 { t("No audio", "Sem áudio").into() } else { format!("Volume {:.0}%", lp.0 as f64 / 10.0) }),
            WM_TEST => self.test(*unsafe { Box::from_raw(lp.0 as *mut String) }),
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)), // nao tira o foco do programa em uso
            WM_SETCURSOR => { unsafe { SetCursor(LoadCursorW(None, if self.hand { IDC_HAND } else { IDC_ARROW }).ok()); } return Some(LRESULT(1)) }
            WM_MOUSEMOVE => {
                let p = here(self);
                if self.pressed && self.hit.is_none() && (self.dragging || far(p, self.down) > 5.0) {
                    self.dragging = true;
                    self.scene.move_to((self.grab.0 + p.0 - self.down.0, self.grab.1 + p.1 - self.down.1));
                } else if !self.pressed { self.hand = self.scene.hover(Some(p)) }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                (self.down, self.grab, self.pressed, self.dragging) = (here(self), self.scene.centre, true, false);
                self.hit = self.scene.target(self.down);
                unsafe { SetCapture(self.mouse); }
            }
            WM_LBUTTONUP if self.pressed => {
                let click = !self.dragging && far(here(self), self.down) < 25.0;
                self.drop();
                unsafe { let _ = ReleaseCapture(); }
                if click && let Some(d) = self.hit.take() { media::send(d) }
            }
            WM_CAPTURECHANGED => self.drop(), // perdeu o mouse no meio (Alt+Tab, tela de senha): solta o painel
            WM_RBUTTONUP => unsafe { if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(ask_name(self.pid))) { let _ = SetEvent(e); let _ = CloseHandle(e); } },
            WM_MOUSEWHEEL => {
                self.wheel += (wp.0 >> 16) as i16 as i32;
                let n = self.wheel / 24;
                self.wheel -= n * 24;
                if n != 0 && let Some(app) = media::snap().process() {
                    let to = self.mouse.0 as isize;
                    std::thread::spawn(move || {
                        let v = volume::change(&app, n as f32 * 0.01).map_or(-1, |v| (v * 1000.0).round() as isize);
                        unsafe { let _ = PostMessageW(Some(HWND(to as _)), WM_VOLUME, WPARAM(0), LPARAM(v)); }
                    });
                }
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn drop(&mut self) {
        self.pressed = false;
        if !std::mem::take(&mut self.dragging) { return }
        settings::set("fundo_lugar", Some(&format!("{:.0},{:.0}", self.scene.centre.0, self.scene.centre.1)));
        self.place_mouse();
    }

    fn place_mouse(&mut self) {
        let (l, t, r, b) = self.scene.area();
        let (x, y) = ((l as i32).max(0), (t as i32).max(0));
        let flags = SWP_NOACTIVATE | if self.scene.has_panel() { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        unsafe { let _ = SetWindowPos(self.mouse, Some(HWND_TOP), self.origin.x + x, self.origin.y + y, (r as i32).min(self.wide) - x, (b as i32).min(self.high) - y, flags); }
        self.corner = (x, y);
        refresh(self.desktop);
    }

    /// O clipe inteiro, se o Spotify estiver mostrando o video; senao a previa, se houver. Pausa junto com a musica e quando ninguem ve.
    fn show_clip(&mut self) {
        let m = media::snap();
        let want = self.design.clip && self.motion != Motion::Still && m.id.is_some() && m.spotify();
        self.mirror.set(want, want && !self.covered && (m.playing || self.mirror.on())); // em pausa nao procura: varrer o Spotify custa caro
        if self.covered { return }
        if m.track != self.track { (self.track, self.since) = (m.track, Instant::now()) }
        if want && self.mirror.found().is_some() {
            if self.mirror.on() { if self.mirror.follow() { return } } else {
                self.clip.show(&self.gpu, None);
                if self.mirror.open(&self.gpu, CLASS, &self.target) { return }
            }
        }
        if self.mirror.on() { self.mirror.close(&self.gpu, &self.target) }
        // musica nova: a previa da anterior sai na hora
        if m.title != self.title { self.title = m.title.clone(); self.clip.show(&self.gpu, None) }
        // a previa so entra se o video do Spotify nao aparecer logo (o pedido de video leva uns segundos)
        let late = self.since.elapsed() > Duration::from_secs(6);
        let url = if want && late { self.videos.get(&m) } else { None };
        if !want || late || url.is_some() || !m.playing { self.clip.show(&self.gpu, url) }
    }

    // ---------- quadros ----------

    fn frame(&mut self) {
        let dt = self.last.elapsed().as_secs_f64().min(0.1);
        self.last = Instant::now();
        self.frames += 1;
        // a janela Personalizar mostra a mudanca enquanto arrasta
        if self.frames.is_multiple_of(4) && !self.pressed {
            let d = Design::load();
            if d != self.design { self.design = d.clone(); self.scene.apply(&self.gpu, d); self.place_mouse(); self.show_clip() }
        }
        let new = self.clip.step(&self.gpu, dt, media::snap().playing);
        self.mirror.step(dt);
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let inside = p.x >= 0 && p.y >= 0 && p.x < self.wide && p.y < self.high;
        let at = |v: i32, n: i32| if inside { v as f64 * 2.0 / n as f64 - 1.0 } else { 0.0 };
        let force = match self.motion { Motion::Strong => 2.2, Motion::Still => 0.0, _ => 1.0 };
        let beat = self.pulse.step(dt);
        let clip = self.clip.image();
        self.scene.step(dt, at(p.x, self.wide), at(p.y, self.high), force, beat, self.mirror.on() || clip.is_some());
        let cover = if self.mirror.on() { Cover::Behind } else { clip.map_or(Cover::None, |(t, a)| Cover::Clip(t, a)) };
        match self.scene.draw(&self.gpu, cover, new) {
            Ok(false) => {}
            r => {
                if let Some(f) = self.photo.take() && let Ok(p) = self.gpu.photo() { let _ = std::fs::write(f, p.px); }
                if let Err(e) = r.and_then(|_| self.gpu.show()) { log(&format!("backdrop {:?}", e.code())); unsafe { PostQuitMessage(0) } } // a placa de video reiniciou: o widget abre outro
                self.count += 1;
            }
        }
    }

    /// Duas vezes por segundo: coberto por janelas? configuracao mudou? o widget ainda esta aberto?
    fn check(&mut self) {
        unsafe {
            if WaitForSingleObject(self.parent, 0) != WAIT_TIMEOUT || Motion::load() == Motion::Off || !IsWindow(Some(self.host)).as_bool() || screen() != (self.wide, self.high) || main_dpi() != self.scale { return PostQuitMessage(0) }
        }
        let covered = !self.seen();
        if covered != self.covered {
            (self.covered, self.last) = (covered, Instant::now());
            if covered { self.clip.step(&self.gpu, 0.0, false); }
            self.show_clip();
            unsafe { if covered { let _ = KillTimer(Some(self.mouse), FRAME); } else { SetTimer(Some(self.mouse), FRAME, 30, None); } }
        }
        let playing = media::snap().playing;
        self.pulse.run(!covered && self.scene.has_fx() && playing && self.motion != Motion::Still); // sem musica, ninguem le o som
        if covered { return }
        self.motion = Motion::load();
        self.show_clip();
        self.scene.show_time();
        self.ticks += 1;
        if self.ticks.is_multiple_of(2) { self.scene.show_clock() }
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); if !self.pressed && !media::testing() && WindowFromPoint(p) != self.mouse { self.scene.hover(None); } }
    }

    /// Alguma parte do monitor ainda mostra a area de trabalho?
    fn seen(&self) -> bool {
        if let Some(f) = self.forced { return f }
        unsafe {
            // bloqueado, a area de trabalho em uso e outra: ninguem ve
            let Ok(d) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) else { return false };
            let _ = CloseDesktop(d);
            (0..54).any(|i| {
                let (x, y) = (i % 9, i / 9);
                let h = WindowFromPoint(POINT { x: (2 * x + 1) * self.wide / 18, y: (2 * y + 1) * (self.high - 40) / 12 });
                !h.is_invalid() && { let r = GetAncestor(h, GA_ROOT); r == self.desktop || r == self.host }
            })
        }
    }

    /// Comandos dos testes, pela entrada padrao.
    fn test(&mut self, line: String) {
        match line.as_str() {
            "ver" => self.forced = Some(true),
            "cobrir" => self.forced = Some(false),
            "quadros" => { println!("QUADROS {:.1}", self.count as f64 / self.counted.elapsed().as_secs_f64()); (self.count, self.counted) = (0, Instant::now()) }
            "pontos" => println!("PONTOS {},{} {}", self.corner.0, self.corner.1, self.scene.spots()),
            "estado" => { let m = media::snap(); println!("ESTADO {} | tocando {} | aleatorio {} | repetir {:?} | parte {:.2} | espelho {} | previa {:?} | coberto {}", m.title, m.playing, m.shuffle, m.repeat, m.part(), self.mirror.on(), self.clip.image().map(|i| (i.0.w, i.0.h, i.1)), self.covered) }
            l => if let Some(f) = l.strip_prefix("foto ") { self.photo = Some(f.into()); self.scene.move_to(self.scene.centre) },
        }
    }
}
