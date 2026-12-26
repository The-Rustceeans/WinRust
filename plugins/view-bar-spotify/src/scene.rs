//! O desenho do fundo 3D: paisagem ou efeito, nome da musica com anel e esferas, painel inclinado, capa em bloco e relogio.
//! Cada parte e pintada uma vez e so de novo quando muda; por quadro, a placa de video apenas move as imagens prontas.
use crate::{cover::{self, Pic}, design::*, gfx::*, gpu::*, media::{self, Do, Repeat, Snap}, t, theme::Rgb, title, widget::Hit};
use std::{f64::consts::PI, sync::{Arc, mpsc::*}, time::{Duration, Instant}};
use windows::{Win32::{Globalization::*, Graphics::{Direct2D::ID2D1PathGeometry, Direct3D11::ID3D11ShaderResourceView}, System::{Registry::*, SystemInformation::GetLocalTime}}, core::*};
use windows_numerics::Matrix3x2;

const PW: f64 = 884.0; // painel, distancia da camera e barra de tarefas, em unidades do desenho
const PH: f64 = 446.0;
const NEAR: f64 = 1500.0;
const BAR: f64 = 48.0;
const HERO: (f64, f64) = (1560.0, 468.0);
const PAD: f64 = 6.0; // folga em volta de cada peca: a borda sai lisa
const X: f64 = 388.0;
const SOFT: f64 = 200.0 / 255.0;
const FAINT: f64 = 26.0 / 255.0;
const LINE: f64 = 56.0 / 255.0;
const BLACK: Rgb = Rgb(0, 0, 0);
const PURPLE: Rgb = Rgb(0xA9, 0x28, 0xFF);
const LOOKS: [(TitleFx, Fx); 3] = [(TitleFx::Neon, Fx::Neon), (TitleFx::Flame, Fx::Flame), (TitleFx::Chrome, Fx::Chrome)];
const ORBS: [[f64; 6]; 4] = [[150.0, 84.0, 40.0, 0.8, 13.0, 26.0], [1492.0, 424.0, 54.0, 0.62, 17.0, 38.0], [1424.0, 66.0, 20.0, 1.05, 10.0, 18.0], [74.0, 410.0, 24.0, 0.9, 11.0, 20.0]];
// botoes: lugar no painel e tamanho
const BUTTONS: [(Hit, f64, f64); 5] = [(Hit::Shuffle, 4.0, 62.0), (Hit::Prev, 91.0, 62.0), (Hit::Play, 178.0, 84.0), (Hit::Next, 287.0, 62.0), (Hit::Repeat, 374.0, 62.0)];

type P3 = [f64; 3];
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb { let m = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t) as u8; Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2)) }
fn f4(c: Rgb) -> [f32; 4] { [c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, 1.0] }
fn rot_x(p: P3, a: f64) -> P3 { let (s, c) = a.to_radians().sin_cos(); [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c] }
fn rot_y(p: P3, a: f64) -> P3 { let (s, c) = a.to_radians().sin_cos(); [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s] }

/// Mais viva: a media da capa costuma sair apagada para uma tela inteira.
fn vivid(c: Rgb) -> Rgb {
    let g = (c.0 as f64 + c.1 as f64 + c.2 as f64) / 3.0;
    let v = |v: u8| (g + (v as f64 - g) * 1.45).clamp(0.0, 255.0) as u8;
    Rgb(v(c.0), v(c.1), v(c.2))
}

/// Cor de contraste: a mesma vivacidade, do outro lado do circulo de cores.
fn opposite(c: Rgb) -> Rgb {
    let (r, g, b) = (c.0 as f64, c.1 as f64, c.2 as f64);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 { 0.0 } else if max == r { ((g - b) / d + 6.0) % 6.0 } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    let h = (h + 2.6) % 6.0;
    let f = |n: f64| { let k = (n + h) % 6.0; (255.0 * (1.0 - 0.86 * k.min(4.0 - k).clamp(0.0, 1.0))) as u8 };
    Rgb(f(5.0), f(3.0), f(1.0))
}

#[derive(Clone, Copy, Default)]
struct Colors { a: Rgb, m: Rgb, d: Rgb, edge: Rgb, hill: Rgb, warm: Rgb }
impl Colors {
    /// A partir de uma so: viva, media e escura.
    fn of(a: Rgb) -> Colors {
        let (m, d) = (mix(a, Rgb(8, 6, 20), 0.58), mix(a, Rgb(6, 5, 14), 0.91));
        Colors { a, m, d, edge: mix(a, WHITE, 0.35), hill: mix(d, m, 0.45), warm: opposite(a) }
    }
}

struct Shapes { planet_hills: [ID2D1PathGeometry; 2], icons: [ID2D1PathGeometry; 7] }

/// Imagens prontas do painel.
struct Panel { shadow: Sprite, back: Sprite, glass: Sprite, text: Sprite, seek: Sprite, bar: Sprite, cube: Target }

/// O que mudou e precisa ser pintado de novo.
#[derive(Default)]
struct Dirty { colors: bool, text: bool, seek: bool, bar: bool, clock: bool, any: bool }

/// O que cobre o fundo: nada, uma previa desenhada na cena ou o video do Spotify atras dela.
pub enum Cover<'a> { None, Clip(&'a Tex, f64), Behind }

pub struct Scene {
    w: f64, h: f64, k: f64, p: f64, n: f64, pub middle: bool,
    o: Option<Design>, m: Arc<Snap>, shapes: Shapes, face: String,
    c: Colors, from: Rgb, to: Rgb, fade: f64, dirty: Dirty,
    panel: Option<Panel>, land: Vec<Sprite>, sky: Option<Sprite>, low: Target, orb: Option<Sprite>, ring: Option<Sprite>, clock: Option<(Sprite, f64, f64)>,
    image: Option<(Tex, f64, f64, f64, f64)>, solid: Rgb, mode: Mode,
    word: Option<Tex>, look: usize, art: u32, arts: (Sender<(u32, usize, Pic)>, Receiver<(u32, usize, Pic)>), making: Option<String>, busy: bool,
    faces: [Option<Tex>; 2], track: String, shown: u32, seen: bool,
    time: [String; 2], clock_text: [String; 2], done: f64, toast: Option<(String, Instant)>, state: String,
    hero_at: (f64, f64), pub centre: (f64, f64), hot: Hit,
    x: f64, y: f64, t: f64, live: f64, spin: f64, spin_to: f64, amp: f64, veil: f64, pulse: f64, age: f64, turn: f64, force: f64, last: Vec<f32>,
    orbit: f64, tilt: (f64, f64), float: f64, lift: (f64, f64),
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Land, Smoke, Liquid, Picture, Solid }

impl Scene {
    pub fn new(gpu: &Gpu) -> Result<Scene> {
        let (w, h) = (gpu.w as f64, gpu.h as f64);
        let k = (w / 1920.0).min(h / 1080.0);
        let p = |s| gpu.g.path(s);
        let shapes = Shapes {
            planet_hills: [p("M0,900 V560 L110,470 L230,610 L340,560 L480,690 L620,610 L760,700 L900,720 L1080,620 L1200,690 L1350,540 L1470,610 L1600,500 V900 Z")?, p("M0,900 V690 L160,640 L330,760 L520,800 L800,830 L1100,790 L1290,730 L1430,660 L1600,720 V900 Z")?],
            icons: [p("M3,7 H7 L16,17 H21 M3,17 H7 L16,7 H21 M18,4 L21,7 L18,10 M18,14 L21,17 L18,20")?, p("M19,5 V19 L8,12 Z M5,5 V19")?, p("M7,5 H10 V19 H7 Z M14,5 H17 V19 H14 Z")?, p("M8,5 V19 L19,12 Z")?, p("M5,5 V19 L16,12 Z M19,5 V19")?, p("M4,12 V9 Q4,6 7,6 H20 M17,3 L20,6 L17,9 M20,12 V15 Q20,18 17,18 H4 M7,15 L4,18 L7,21")?, p("M11,10.5 L12.5,9.5 V14.5")?],
        };
        // fumaca nao tem detalhe fino: desenhada menor e esticada, custa bem menos
        let cut = 0.6 / k.max(1.0);
        let low = gpu.target((w * cut) as u32, (h * cut) as u32, false)?;
        Ok(Scene {
            w, h, k, p: k, n: k, middle: true, o: None, m: Default::default(), shapes, face: gpu.g.font(&["Segoe UI Variable Display".into(), "Segoe UI".into()]),
            c: Colors::of(PURPLE), from: PURPLE, to: PURPLE, fade: 1.0, dirty: Dirty::default(),
            panel: None, land: vec![], sky: None, low, orb: None, ring: None, clock: None, image: None, solid: BLACK, mode: Mode::Smoke,
            word: None, look: 0, art: 0, arts: channel(), making: None, busy: false, faces: [None, None], track: "?".into(), shown: u32::MAX, seen: false,
            time: Default::default(), clock_text: Default::default(), done: 0.0, toast: None, state: String::new(), hero_at: (0.0, 0.0), centre: (w / 2.0, h / 2.0), hot: Hit::None,
            x: 0.0, y: 0.0, t: 0.0, live: 0.0, spin: 0.0, spin_to: 0.0, amp: 0.0, veil: 0.0, pulse: 0.0, age: 9.0, turn: 34.0, force: 1.0, last: vec![], orbit: 0.0, tilt: (0.0, 0.0), float: 0.0, lift: (0.0, 0.0),
        })
    }

    fn o(&self) -> &Design { self.o.as_ref().expect("design") }
    pub fn has_fx(&self) -> bool { self.o.as_ref().is_some_and(|o| o.fx != TitleFx::Off) }
    fn music(&self) -> bool { self.m.id.is_some() && !self.m.title.is_empty() }
    pub fn has_panel(&self) -> bool { self.music() && self.o().panel }
    /// Onde o painel recebe o mouse, em pixels: esquerda, topo, direita, embaixo.
    pub fn area(&self) -> (f64, f64, f64, f64) {
        let (x, y) = ((PW / 2.0 + 26.0) * self.p, (PH / 2.0 + 26.0) * self.p);
        (self.centre.0 - x, self.centre.1 - y, self.centre.0 + x, self.centre.1 + y)
    }

    // ---------- escolhas do usuario ----------

    /// Poe na tela as escolhas do usuario. So refaz o que mudou.
    pub fn apply(&mut self, gpu: &Gpu, d: Design) {
        let old = self.o.replace(d.clone());
        let new = |f: fn(&Design) -> i32| old.as_ref().is_none_or(|o| f(o) != f(&d));
        // 100% = painel com um terco da largura da tela e nome com dois tercos
        (self.p, self.n) = (self.k * 0.7 * d.panel_size as f64 / 100.0, self.k * 0.85 * d.name_size as f64 / 100.0);
        if new(|d| d.panel_size) || new(|d| d.panel as i32) { self.panel = None }
        if new(|d| d.name_size) { (self.orb, self.ring) = (None, None) }
        if new(|d| d.orbs as i32) || new(|d| d.ring as i32) { (self.orb, self.ring) = (None, None) }
        if new(|d| d.panel_solid) { self.dirty.colors = true }
        if new(|d| d.clock_size) || new(|d| d.clock as i32) { self.clock = None }
        if old.as_ref().is_some_and(|o| o.color != d.color) { self.recolor(false) }
        if new(|d| d.fx as i32) { self.make_word() }
        if old.as_ref().is_none_or(|o| o.ring_text != d.ring_text) { self.ring = None }
        if old.as_ref().is_none_or(|o| (o.scenery, &o.file, o.fit, o.blur, o.fx) != (d.scenery, &d.file, d.fit, d.blur, d.fx)) { self.scenery(gpu) }
        self.arrange();
        self.dirty.any = true;
    }

    /// Nome e painel num eixo so, com o conjunto centrado na altura livre. Margem das bordas: 64; entre os dois: 56.
    /// Com icones na tela, o eixo vai para a direita.
    fn arrange(&mut self) {
        let (k, n, p, fx) = (self.k, self.n, self.p, self.has_fx());
        let o = self.o();
        let (edge, free) = (64.0 * k, self.h - BAR * k);
        let top = 70.0 * n;
        let name = if fx { (if o.ring { 484.0 } else { 360.0 } - 70.0) * n } else { 0.0 };
        let panel = if o.panel { PH * p } else { 0.0 };
        let gap = if name > 0.0 && panel > 0.0 { 56.0 * k } else { 0.0 };
        let y = ((free - name - gap - panel) / 2.0).max(edge / 2.0);
        let axis = if self.middle { self.w / 2.0 } else { self.w - edge - (if fx { 715.0 * n } else { 0.0 }).max(PW / 2.0 * p) };
        let at = (axis - HERO.0 / 2.0 * n + self.w * o.name_x as f64 / 100.0, y - top + self.h * o.name_y as f64 / 100.0);
        let to = o.place.map_or((axis, y + name + gap + PH * p / 2.0), |(x, y)| (x as f64, y as f64));
        self.hero_at = at;
        self.move_to(to);
    }

    pub fn move_to(&mut self, c: (f64, f64)) {
        let (x, y) = ((PW / 2.0 + 10.0) * self.p, (PH / 2.0 + 10.0) * self.p);
        self.centre = (c.0.clamp(x, x.max(self.w - x)), c.1.clamp(y, y.max(self.h - y - BAR * self.k)));
        self.dirty.any = true;
    }

    fn recolor(&mut self, still: bool) {
        let to = cover::readable(self.o().color.or(self.m.color.map(vivid)).unwrap_or(PURPLE), BLACK);
        (self.from, self.to, self.fade) = (self.c.a, to, if still { 1.0 } else { 0.0 });
        if still { self.c = Colors::of(to); self.dirty.colors = true }
        self.ring = None;
    }

    // ---------- fundo ----------

    fn scenery(&mut self, gpu: &Gpu) {
        let o = self.o.clone().expect("design");
        let wide = self.w as u32;
        let img = match o.scenery {
            Scenery::Image => Pic::file(&o.file, wide),
            // como o WinRust: destaque do Windows, slides ou arquivo apagado
            Scenery::Original => reg(w!("Control Panel\\Desktop"), w!("WallPaper")).and_then(|f| Pic::file(&f, wide)).or_else(|| Pic::file(&format!("{}\\Microsoft\\Windows\\Themes\\TranscodedWallpaper", std::env::var("APPDATA").unwrap_or_default()), wide)),
            Scenery::Cover => self.m.cover.as_ref().map(|c| c.small(64).blur()),
            Scenery::Land => None,
        };
        let img = match img { Some(i) if o.blur > 0 && matches!(o.scenery, Scenery::Image | Scenery::Original) => Some(i.wide((640.0 - 5.6 * o.blur as f64) as usize).blur()), i => i };
        let (w, h) = (self.w, self.h);
        self.mode = match (&img, o.scenery) {
            (Some(_), Scenery::Cover) => Mode::Liquid,
            (Some(_), _) => Mode::Picture,
            (None, Scenery::Original) => Mode::Solid,
            _ if o.fx != TitleFx::Off => Mode::Smoke,
            _ => Mode::Land,
        };
        self.image = img.and_then(|i| {
            let fit = if o.scenery == Scenery::Image { o.fit } else { Fit::Fill };
            let (iw, ih) = (i.w as f64, i.h as f64);
            let k = match fit { Fit::Fill => (w * 1.04 / iw).max(h * 1.04 / ih), Fit::Real if o.blur == 0 => 1.0, _ => (w / iw).min(h / ih) }; // sobra para o movimento nao mostrar a borda
            Some((gpu.picture(&i).ok()?, (w - iw * k) / 2.0, (h - ih * k) / 2.0, iw * k, ih * k))
        });
        // sem imagem, o Windows usa uma cor lisa
        let rgb: Vec<u8> = reg(w!("Control Panel\\Colors"), w!("Background")).unwrap_or_default().split(' ').filter_map(|v| v.parse().ok()).collect();
        if let [r, g, b] = rgb[..] { self.solid = Rgb(r, g, b) }
        (self.land, self.sky) = (vec![], None);
        self.dirty.any = true;
    }

    fn paint_land(&mut self, gpu: &Gpu) -> Result<()> {
        let s = (self.w / 1600.0).max(self.h / 900.0) * 1.1;
        if self.sky.is_none() {
            self.sky = Some(gpu.sprite(4.0, self.h, 1.0, false)?);
            for _ in 0..3 { self.land.push(gpu.sprite(1600.0, 900.0, s, false)?) }
        }
        let c = self.c;
        gpu.paint(self.sky.as_ref().unwrap(), |g| g.fill(rc(0.0, 0.0, 4.0, self.h), 0.0, g.linear(pt(0.0, 0.0), pt(0.0, self.h), &[(0.0, c.d, 1.0), (0.75, mix(c.m, c.d, 0.25), 1.0), (1.0, mix(c.a, c.d, 0.35), 1.0)])));
        gpu.paint(&self.land[0], |g| {
            let r = rc(320.0, 60.0, 1000.0, 1000.0);
            g.fill(r, 500.0, g.radial(pt(820.0, 60.0), 1000.0, 1000.0, pt(820.0, 60.0), &[(0.0, c.m, 1.0), (0.45, c.d, 1.0)]));
            g.line(rc(318.5, 58.5, 1003.0, 1003.0), 501.5, g.linear(pt(0.0, 0.0), pt(1.0, 0.0), &[(0.0, c.a, 1.0)]), 3.0);
        });
        for (i, color) in [c.hill, c.d].into_iter().enumerate() { gpu.paint(&self.land[i + 1], |g| g.shape(&self.shapes.planet_hills[i], 0.0, 0.0, 1.0, color, 1.0, None)) }
        Ok(())
    }

    // ---------- nome da musica ----------

    fn make_word(&mut self) {
        self.art += 1;
        let Some(o) = &self.o else { return };
        if o.fx == TitleFx::Off || self.m.title.is_empty() { return }
        self.look = if o.fx == TitleFx::Every { (self.look + 1) % 3 } else { LOOKS.iter().position(|l| l.0 == o.fx).unwrap_or(0) };
        self.making = Some(self.m.title.clone());
    }

    /// O mapa do nome fica pronto em outra tarefa, uma de cada vez: a cena nao para.
    fn next_word(&mut self, gpu: &Gpu) {
        if let Ok((art, look, map)) = self.arts.1.try_recv() {
            self.busy = false;
            if art == self.art && let Ok(t) = gpu.picture(&map) { (self.word, self.look, self.age) = (Some(t), look, 0.0) }
        }
        if !self.busy && let Some(title) = self.making.take() {
            let (tx, art, look) = (self.arts.0.clone(), self.art, self.look);
            self.busy = std::thread::Builder::new().spawn(move || {
                let map = title::make(&title, look == 2).unwrap_or(Pic { w: 1, h: 1, px: vec![0; 4] });
                let _ = tx.send((art, look, map));
            }).is_ok();
        }
    }

    /// Faixa de texto do anel: artista e album repetidos ate dar a volta.
    fn paint_ring(&mut self, gpu: &Gpu) -> Result<()> {
        let (wide, m) = (4020.0, &self.m);
        let mut one = if m.artist.is_empty() { m.title.clone() } else { m.artist.clone() };
        if !m.album.is_empty() && m.album != m.title { one += &format!("  ★  {}", m.album) }
        if !self.o().ring_text.is_empty() { one = self.o().ring_text.clone() }
        let one = one.to_uppercase() + "  ★  ";
        let s = gpu.sprite(wide, 54.0, (self.n * 1.25).min(1.0), true)?;
        let color = mix(opposite(self.to), WHITE, 0.35);
        gpu.paint(&s, |g| {
            let text = g.words(&one, "Segoe UI", 40.0, 900, None, 1e4, 1.0);
            let w = text.as_ref().map_or(wide, |t| t.width.max(1.0));
            // cada repeticao ocupa uma fatia igual, para a emenda da volta nao aparecer
            let times = (wide / w).round().max(1.0);
            let slot = wide / times;
            for i in 0..times as usize { g.moved(Matrix3x2 { m11: (slot / w).min(1.25) as f32, m12: 0.0, m21: 0.0, m22: 1.0, m31: (i as f64 * slot) as f32, m32: 0.0 }, || g.write(&text, 0.0, 0.0, color, 1.0, true)) }
        });
        self.ring = Some(s);
        Ok(())
    }

    /// Esfera de metal com halo.
    fn paint_orb(&mut self, gpu: &Gpu) -> Result<()> {
        if self.orb.is_none() { self.orb = Some(gpu.sprite(108.0, 108.0, self.n.max(0.5), true)?) }
        let c = self.c;
        gpu.paint(self.orb.as_ref().unwrap(), |g| {
            let mid = pt(54.0, 54.0);
            g.fill(rc(0.0, 0.0, 108.0, 108.0), 54.0, g.radial(mid, 54.0, 54.0, mid, &[(0.3, c.a, 0.5), (1.0, c.a, 0.0)]));
            let metal = [(0.0, WHITE, 1.0), (0.16, mix(c.a, WHITE, 0.55), 1.0), (0.45, mix(c.a, BLACK, 0.72), 1.0), (0.74, Rgb(10, 9, 14), 1.0), (0.93, mix(c.warm, BLACK, 0.15), 1.0), (1.0, mix(c.warm, WHITE, 0.5), 1.0)];
            g.fill(rc(27.0, 27.0, 54.0, 54.0), 27.0, g.radial(mid, 54.0 * 0.56, 54.0 * 0.56, pt(27.0 + 54.0 * 0.34, 27.0 + 54.0 * 0.26), &metal));
        });
        Ok(())
    }

    // ---------- painel ----------

    fn make_panel(&self, gpu: &Gpu) -> Result<Panel> {
        let s = |w: f64, h: f64| gpu.sprite(w + 2.0 * PAD, h + 2.0 * PAD, self.p * 1.25, false);
        let side = (480.0 * self.p).ceil() as u32;
        let p = Panel { shadow: gpu.sprite(PW + 80.0, PH + 60.0, 0.25, false)?, back: s(PW, PH)?, glass: s(PW, PH)?, text: s(440.0, 134.0)?, seek: s(440.0, 62.0)?, bar: s(440.0, 88.0)?, cube: gpu.target(side, side, true)? };
        gpu.paint(&p.shadow, |g| { let (w, h) = (PW + 80.0, PH + 60.0); let c = pt(w / 2.0, h / 2.0); g.fill(rc(0.0, 0.0, w, h), 0.0, g.radial(c, w / 2.0, h / 2.0, c, &[(0.35, BLACK, 170.0 / 255.0), (1.0, BLACK, 0.0)])) });
        Ok(p)
    }

    fn paint_glass(&self, gpu: &Gpu, p: &Panel) {
        let (c, solid) = (self.c, self.o().panel_solid as f64 / 100.0);
        let (r, a, low) = (rc(PAD, PAD, PW, PH), pt(PAD, PAD), pt(PAD, PAD + PH));
        // cantos opostos do retangulo, como no degrade de 0,0 a 1,1 de uma caixa
        let end = { let k = 2.0 * PW * PH / (PW * PW + PH * PH); pt(PAD + PH * k, PAD + PW * k) };
        gpu.paint(&p.back, |g| {
            g.fill(r, 44.0, g.linear(a, end, &[(0.0, c.m, 0.75 * solid), (1.0, c.m, 0.55 * solid)]));
            g.line(r, 44.0, g.linear(a, low, &[(0.0, c.a, 0.2), (1.0, c.a, 0.7)]), 1.5);
        });
        gpu.paint(&p.glass, |g| {
            g.fill(r, 44.0, g.linear(a, end, &[(0.0, mix(c.m, c.d, 0.35), 0.95 * solid), (0.45, c.d, 0.95 * solid), (1.0, mix(c.m, c.d, 0.7), 0.93 * solid)]));
            g.line(r, 44.0, g.linear(a, low, &[(0.0, WHITE, LINE)]), 1.5);
        });
    }

    fn paint_text(&self, gpu: &Gpu, p: &Panel) {
        gpu.paint(&p.text, |g| {
            let state = g.words(&self.state, &self.face, 21.0, 400, None, 418.0, 1.0);
            let title = g.words(&self.m.title, &self.face, 44.0, 600, None, 440.0, 1.0);
            let artist = g.words(&self.m.artist, &self.face, 25.0, 400, None, 440.0, 1.0);
            let high = |t: &Option<Text>, n: f64| t.as_ref().map_or(n, |t| t.height());
            let y = PAD + high(&state, 28.0);
            g.rect(rc(PAD, PAD + (high(&state, 28.0) - 15.0) / 2.0 + 4.0, 11.0, 11.0), 5.5, Rgb(61, 220, 132), if self.m.playing { 1.0 } else { 0.3 });
            g.write(&state, PAD + 22.0, PAD, WHITE, SOFT, false);
            g.write(&title, PAD, y + 2.0, WHITE, 1.0, false);
            g.write(&artist, PAD, y + 2.0 + high(&title, 58.0), WHITE, SOFT, false);
        });
    }

    fn paint_seek(&self, gpu: &Gpu, p: &Panel) {
        gpu.paint(&p.seek, |g| {
            let bar = |w: f64, a: f64| g.rect(rc(PAD, PAD + 18.0, w, 6.0), 3.0, WHITE, a);
            bar(440.0, LINE);
            bar(self.done, 1.0);
            g.rect(rc(PAD + (self.done - 9.0).clamp(0.0, 422.0), PAD + 12.0, 18.0, 18.0), 9.0, WHITE, 1.0);
            let [now, end] = [0, 1].map(|i| g.words(&self.time[i], &self.face, 19.0, 400, None, 200.0, 1.0));
            if let (Some(n), Some(e)) = (&now, &end) {
                let y = PAD + 61.0 - n.height();
                let w = e.width;
                g.write(&now, PAD, y, WHITE, SOFT, true);
                g.write(&end, PAD + 440.0 - w, y, WHITE, SOFT, true);
            }
        });
    }

    fn paint_bar(&self, gpu: &Gpu, p: &Panel) {
        let (m, a) = (&self.m, self.c.a);
        gpu.paint(&p.bar, |g| for (hit, x, size) in BUTTONS {
            let i = &self.shapes.icons;
            let (on, can) = state(m, hit);
            let (hot, o) = (self.hot == hit, if can { 1.0 } else { 0.35 });
            let grow = if hot { 1.1 } else { 1.0 };
            let (cx, cy, s) = (PAD + x + size / 2.0, PAD + 44.0, size * grow);
            let r = rc(cx - s / 2.0, cy - s / 2.0, s, s);
            if hit == Hit::Play {
                g.fill(r, s / 2.0, g.linear(pt(0.0, cy - s / 2.0), pt(0.0, cy + s / 2.0), &[(0.0, a, 0.4 * o), (1.0, a, 0.3 * o)]));
                g.line(r, s / 2.0, g.linear(pt(0.0, 0.0), pt(1.0, 0.0), &[(0.0, a, o)]), 2.5 * grow);
            } else {
                g.rect(r, 19.0 * grow, WHITE, o * if hot { 62.0 / 255.0 } else { FAINT });
                g.line(r, 19.0 * grow, g.linear(pt(0.0, 0.0), pt(1.0, 0.0), &[(0.0, WHITE, LINE * o)]), 1.0);
            }
            let icon = |n: usize, size: f64, fill: bool| {
                let (k, c) = (size * grow / 24.0, if on { a } else { WHITE });
                let (x, y) = (cx - size * grow / 2.0, cy - size * grow / 2.0);
                if fill { g.shape(&i[n], x, y, k, WHITE, o, None) }
                g.shape(&i[n], x, y, k, c, o, Some(2.0));
            };
            match hit {
                Hit::Shuffle => icon(0, 28.0, false),
                Hit::Prev => icon(1, 28.0, true),
                Hit::Play => icon(if m.playing { 2 } else { 3 }, 34.0, true),
                Hit::Next => icon(4, 28.0, true),
                _ => { icon(5, 28.0, false); if m.repeat == Repeat::One { icon(6, 28.0, false) } }
            }
        });
    }

    fn paint_clock(&mut self, gpu: &Gpu) -> Result<()> {
        let k = self.k * self.o().clock_size as f64 / 100.0;
        let right = matches!(self.o().clock, Corner::LowRight | Corner::TopRight);
        let hour = gpu.g.words(&self.clock_text[0], &self.face, 72.0, 300, Some(76.0), 1e4, 1.0);
        let day = gpu.g.words(&self.clock_text[1], &self.face, 20.0, 400, None, 1e4, 1.0);
        let (a, b) = (hour.as_ref().map_or(0.0, |t| t.width), day.as_ref().map_or(0.0, |t| t.width));
        let (w, h) = (a.max(b), 76.0 + day.as_ref().map_or(27.0, |t| t.height()));
        if self.clock.as_ref().is_none_or(|c| (c.1, c.2) != (w, h)) { self.clock = Some((gpu.sprite(w, h, k, false)?, w, h)) }
        gpu.paint(&self.clock.as_ref().unwrap().0, |g| {
            g.write(&hour, if right { w - a } else { 0.0 }, 0.0, WHITE, 1.0, true);
            g.write(&day, if right { w - b } else { 0.0 }, 76.0, WHITE, SOFT, true);
        });
        Ok(())
    }

    // ---------- estado ----------

    /// Le o player atual. Com animacao, a capa gira para a musica nova.
    pub fn show_media(&mut self, gpu: &Gpu, m: Arc<Snap>, still: bool) {
        let first = !std::mem::replace(&mut self.seen, true);
        let key = |m: &Snap| (m.playing, m.shuffle, m.repeat, m.can_shuffle, m.can_repeat, m.can_prev, m.can_next);
        if first || key(&m) != key(&self.m) { self.dirty.bar = true }
        self.m = m;
        self.dirty.any = true;
        self.show_state();
        self.show_time();
        let id = format!("{}\n{}", self.m.title, self.m.artist);
        let song = id != self.track;
        if !song && self.shown == self.m.track { return }
        (self.track, self.shown) = (id, self.m.track);
        self.dirty.text = true;
        if song { self.spin_to += 180.0; if still { self.spin = self.spin_to } }
        let f = (self.spin_to / 180.0).round() as usize % 2;
        self.faces[f] = self.m.cover.as_ref().and_then(|c| gpu.picture(c).ok());
        self.recolor(still);
        if song { self.make_word() }
        if self.o().scenery == Scenery::Cover { self.scenery(gpu) }
    }

    fn show_state(&mut self) {
        if self.toast.as_ref().is_some_and(|t| t.1 <= Instant::now()) { self.toast = None }
        let s = self.toast.as_ref().map_or_else(|| if self.m.playing { t("Now playing", "Tocando agora") } else { t("Paused", "Em pausa") }.into(), |t| t.0.clone());
        if s != self.state { self.state = s; self.dirty.text = true }
    }

    pub fn toast(&mut self, text: String) { self.toast = Some((text, Instant::now() + Duration::from_millis(1500))); self.show_state() }

    pub fn show_time(&mut self) {
        let part = self.m.part();
        let time = [media::clock((self.m.end as f64 * part) as i64), media::clock(self.m.end)];
        let done = (440.0 * part * 2.0).round() / 2.0;
        if time != self.time || done != self.done { (self.time, self.done, self.dirty.seek) = (time, done, true) }
        self.show_state();
    }

    pub fn show_clock(&mut self) {
        let (mut hour, mut day, mut month) = ([0; 40], [0; 60], [0; 60]);
        let text = unsafe {
            let now = GetLocalTime();
            GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&now), None, Some(&mut hour));
            GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&now), w!("dddd"), Some(&mut day), None);
            let mut form = [0; 80]; // "24 de dezembro", "December 24": cada idioma tem o seu
            GetLocaleInfoEx(PCWSTR::null(), LOCALE_SMONTHDAY, Some(&mut form));
            GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&now), PCWSTR(form.as_ptr()), Some(&mut month), None);
            let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            [s(&hour), format!("{}, {}", s(&day), s(&month))]
        };
        if text != self.clock_text { (self.clock_text, self.dirty.clock) = (text, true) }
    }

    /// Um quadro. mx e my vao de -1 a 1; force 0 = parado. Sem musica, tudo assenta e o desenho para de gastar.
    pub fn step(&mut self, dt: f64, mx: f64, my: f64, force: f64, beat: f64, covered: bool) {
        let near = |v: f64, to: f64, by: f64| if (to - v).abs() < 0.0008 { to } else { v + (to - v) * by };
        let on = |v: f64| if force > 0.0 { v } else { 0.0 };
        let soft = |s: f64| 1.0 - (-dt * s).exp();
        let play = if self.m.playing && force > 0.0 { 1.0 } else { 0.0 };
        self.force = force;
        self.live = near(self.live, play, soft(3.2));
        if self.live > 0.0 { self.t += dt }
        (self.x, self.y) = (near(self.x, on(mx), soft(3.2)), near(self.y, on(my), soft(3.2)));
        self.spin = if force > 0.0 { near(self.spin, self.spin_to, soft(4.5)) } else { self.spin_to };
        if self.spin == self.spin_to && self.spin >= 360.0 { self.spin -= 360.0; self.spin_to -= 360.0 }
        let (sway, t) = (force * self.live, self.t);
        self.tilt = (self.y * 2.6 * force + (t * 0.27).cos() * 0.8 * sway, self.x * 3.6 * force + (t * 0.32).sin() * 1.3 * sway);
        self.float = (t * 0.55).sin() * 5.0 * sway;
        self.turn = 34.0 + self.spin + (t * 0.45).sin() * 4.0 * sway;
        self.lift = ((t * 0.7 + 1.0).sin() * 4.0 * sway, (self.spin * PI / 180.0).sin().abs() * 95.0); // sobe ao girar, para nao entrar no painel
        if self.fade < 1.0 {
            self.fade = (self.fade + dt * 1.6).min(1.0);
            self.c = Colors::of(mix(self.from, self.to, self.fade));
            self.dirty.colors = true;
        }
        self.pulse = if self.has_fx() && force > 0.0 { beat * (0.6 + force * 0.3).min(1.0) * self.o().beat as f64 / 100.0 } else { 0.0 };
        self.age = (self.age + dt).min(9.0);
        if self.live > 0.0 { self.orbit = (self.orbit + dt * 9.0 * self.o().ring_speed as f64 / 100.0) % 360.0 }
        self.veil = near(self.veil, if covered { 1.0 } else { 0.0 }, if force > 0.0 { soft(3.0) } else { 1.0 });
        self.amp = near(self.amp, play, soft(4.0));
    }

    /// Pinta de novo o que mudou.
    fn prepare(&mut self, gpu: &Gpu) -> Result<()> {
        self.next_word(gpu);
        let d = std::mem::take(&mut self.dirty);
        if self.o().clock == Corner::Hidden { self.clock = None } else if d.clock || self.clock.is_none() { self.paint_clock(gpu)? }
        if self.mode == Mode::Land && (d.colors || self.sky.is_none()) { self.paint_land(gpu)? }
        if self.music() && self.has_fx() {
            if self.o().orbs && (d.colors || self.orb.is_none()) { self.paint_orb(gpu)? }
            if self.o().ring && self.ring.is_none() { self.paint_ring(gpu)? }
        }
        if !self.has_panel() { self.panel = None; return Ok(()) }
        let new = self.panel.is_none();
        if new { self.panel = Some(self.make_panel(gpu)?) }
        let p = self.panel.as_ref().unwrap();
        if new || d.colors { self.paint_glass(gpu, p) }
        if new || d.colors || d.bar { self.paint_bar(gpu, p) }
        if new || d.text || d.bar { self.paint_text(gpu, p) }
        if new || d.seek { self.paint_seek(gpu, p) }
        Ok(())
    }

    // ---------- desenho ----------

    fn rect(&self, x: f64, y: f64, w: f64, h: f64, uv: [f32; 2]) -> [V; 6] {
        let p = |x: f64, y: f64| [(x / self.w * 2.0 - 1.0) as f32, (1.0 - y / self.h * 2.0) as f32, 0.0, 1.0];
        quad([p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)], uv)
    }

    /// Ponto do espaco do painel (origem no centro dele) depois da inclinacao.
    fn lean(&self, p: P3) -> P3 { let p = rot_y(rot_x(p, self.tilt.0), self.tilt.1); [p[0], p[1] + self.float, p[2]] }

    /// Ponto do painel, contado do canto de cima, na tela.
    fn spot(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let p = self.lean([x - PW / 2.0, PH / 2.0 - y, z]);
        let k = self.p / (1.0 - p[2] / NEAR);
        (self.centre.0 + p[0] * k, self.centre.1 - p[1] * k)
    }

    fn piece(&self, x: f64, y: f64, w: f64, h: f64, z: f64) -> [V; 6] {
        let p = |x: f64, y: f64| project(self.lean([x - PW / 2.0, PH / 2.0 - y, z]), self.centre, self.p, (self.w, self.h));
        quad([p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)], [1.0, 1.0])
    }

    /// false quando nada mudou desde o ultimo quadro: nada a mostrar.
    pub fn draw(&mut self, gpu: &Gpu, cover: Cover, clip_new: bool) -> Result<bool> {
        let covers = match &cover { Cover::None => 0.0, Cover::Clip(_, a) => 1.0 + a, Cover::Behind => 3.0 };
        let still = self.dirty.any || self.dirty.colors || self.dirty.text || self.dirty.seek || self.dirty.bar || self.dirty.clock;
        let now: Vec<f32> = [self.x, self.y, if self.live > 0.0 { self.t } else { 0.0 }, self.live, self.spin, self.fade, self.veil, self.pulse, self.amp, self.age.min(0.95), covers].map(|v| v as f32).to_vec();
        self.prepare(gpu)?;
        if !still && !clip_new && now == self.last && self.age >= 0.95 { return Ok(false) }
        self.last = now;

        let (o, c) = (self.o(), self.c);
        let f = self.force.min(1.6);
        let all = Const { cold: f4(c.a), hot: f4(c.warm), mid: f4(c.m), t: [self.t as f32, self.pulse as f32, (self.x * f) as f32, (self.y * f) as f32], k: [1.0, 0.0, 0.0, 0.0] };
        let k = |a: f64| Const { k: [a as f32, 0.0, 0.0, 0.0], ..all };
        let img = |t: &Tex, v: &[V], a: f64| if a > 0.0 { gpu.draw(Fx::Image, Some(&t.srv), v, &k(a), true) };
        // efeito desenhado menor e depois esticado
        let small = |fx: Fx, map: Option<&ID3D11ShaderResourceView>, part: f64| {
            let (w, h) = (self.low.tex.w, self.low.tex.h);
            let (pw, ph) = (((w as f64 * part) as u32).max(1), ((h as f64 * part) as u32).max(1));
            gpu.begin(Some(&self.low), Some([0.0; 4]), Some((pw, ph)));
            gpu.draw(fx, map, &full([1.0, 1.0]), &all, false);
            [(pw as f32 - 0.5) / w as f32, (ph as f32 - 0.5) / h as f32]
        };
        let smoke = o.clip_smoke as f64 / 100.0 * self.veil;
        // as duas usam o mesmo alvo pequeno: a do fundo entra na tela antes de a outra ser desenhada
        let hidden = matches!(cover, Cover::Behind) || matches!(cover, Cover::Clip(_, a) if a >= 1.0);
        let under = match self.mode { _ if hidden => None, Mode::Smoke => Some(small(Fx::Smoke, None, 1.0)), Mode::Liquid => Some(small(Fx::Liquid, self.image.as_ref().map(|i| &i.0.srv), 2.0 / 3.0)), _ => None };
        gpu.begin(None, Some(if matches!(cover, Cover::Behind) { [0.0; 4] } else { [0.0, 0.0, 0.0, 1.0] }), None);
        let (dx, dy) = (-self.x * f, -self.y * 0.45 * f);
        if !hidden {
            if let Some(uv) = under { img(&self.low.tex, &full(uv), 1.0) }
            match self.mode {
                Mode::Land => if let Some(sky) = &self.sky {
                    img(&sky.tex, &full([1.0, 1.0]), 1.0);
                    let s = (self.w / 1600.0).max(self.h / 900.0) * 1.1;
                    for (l, depth) in self.land.iter().zip([12.0, 24.0, 46.0]) { img(&l.tex, &self.rect((self.w - 1600.0 * s) / 2.0 + dx * depth, (self.h - 900.0 * s) / 2.0 + dy * depth, 1600.0 * s, 900.0 * s, [1.0, 1.0]), 1.0) }
                },
                Mode::Picture => if let Some((t, x, y, w, h)) = &self.image { img(t, &self.rect(x + dx * 14.0, y + dy * 14.0, *w, *h, [1.0, 1.0]), 1.0) },
                Mode::Solid => gpu.draw(Fx::Flat, None, &full([1.0, 1.0]), &Const { cold: f4(self.solid), ..k(1.0) }, true),
                _ => {}
            }
            if o.dim > 0 { gpu.draw(Fx::Flat, None, &full([1.0, 1.0]), &Const { cold: [0.0; 4], ..k(o.dim as f64 / 100.0) }, true) }
        }
        if let Cover::Clip(t, a) = &cover {
            let (w, h) = (t.w as f64, t.h as f64);
            let s = (self.w / w).max(self.h / h);
            img(t, &self.rect((self.w - w * s) / 2.0, (self.h - h * s) / 2.0, w * s, h * s, [1.0, 1.0]), *a);
        }
        // efeito do clipe: mais escuro, com a cor da capa e as bordas fechadas, para o nome e o painel lerem bem
        if self.veil > 0.0 {
            let v = self.veil;
            gpu.draw(Fx::Veil, None, &full([1.0, 1.0]), &Const { k: [1.0, (v * o.clip_dim as f64 / 100.0) as f32, (v * o.clip_tint as f64 / 100.0 * (0.8 + 0.5 * self.pulse)) as f32, (v * (o.clip_dim as f64 / 50.0).min(1.0)) as f32], ..all }, true);
            if smoke > 0.0 {
                let uv = small(Fx::Fog, None, 2.0 / 3.0);
                gpu.begin(None, None, None);
                img(&self.low.tex, &full(uv), smoke);
            }
        }
        if self.music() && self.has_fx() { self.draw_hero(gpu, &all) }
        if let Some(p) = &self.panel { self.draw_panel(gpu, p, &all) }
        if let Some((s, w, h)) = &self.clock {
            let z = self.k * o.clock_size as f64 / 100.0;
            let (w, h, edge) = (w * z, h * z, 64.0 * self.k);
            let (right, low) = (matches!(o.clock, Corner::LowRight | Corner::TopRight), matches!(o.clock, Corner::LowRight | Corner::LowLeft));
            let (x, y) = (if right { self.w - edge - w } else { edge }, if low { self.h - BAR * self.k - edge - h } else { edge });
            img(&s.tex, &self.rect(x.round(), y.round(), s.tex.w as f64, s.tex.h as f64, [1.0, 1.0]), 1.0);
        }
        Ok(true)
    }

    /// Nome da musica com o efeito, um anel 3D girando por tras e pela frente dele e esferas soltas em volta.
    fn draw_hero(&self, gpu: &Gpu, all: &Const) {
        let (o, t, n, force, sway) = (self.o(), self.t, self.n, self.force, self.force * self.live);
        let come = 1.0 - (1.0 - (self.age / 0.9).min(1.0)).powi(3);
        let glow = 0.35 + 0.65 * come;
        let at = (self.hero_at.0 + self.x * 12.0 * force, self.hero_at.1 + ((t * 0.5).sin() * 6.0 * sway + (1.0 - come) * 26.0 + self.y * 6.0 * force) * self.k);
        let mid = (at.0 + HERO.0 / 2.0 * n, at.1 + HERO.1 / 2.0 * n);
        let mut ring = vec![];
        if let (true, Some(_)) = (o.ring, &self.ring) {
            let (ax, ay) = (10.5 + self.y * 3.0 * force.min(1.0) + (t * 0.4).sin() * 1.2 * sway, self.x * 6.0 * force);
            let v = |i: usize, s: f64| {
                let a = 2.0 * PI * i as f64 / 96.0;
                let p = rot_y(rot_x(rot_y([640.0 * a.sin(), s * 27.0, 640.0 * a.cos()], -self.orbit), ax), ay);
                V { p: project(p, mid, n, (self.w, self.h)), uv: [i as f32 / 96.0, if s > 0.0 { 0.0 } else { 1.0 }], e: p[2] as f32 }
            };
            for i in 0..96 { let q = [v(i, 1.0), v(i, -1.0), v(i + 1, 1.0), v(i + 1, -1.0)]; ring.extend([0, 1, 3, 0, 3, 2].map(|j| q[j])) }
        }
        let half = |side: f32, light: f64| if let Some(r) = &self.ring { gpu.draw(Fx::Image, Some(&r.tex.srv), &ring, &Const { k: [(light * glow) as f32, side, 0.0, 0.0], ..*all }, true) };
        half(-1.0, 0.5);
        if let Some(w) = &self.word {
            let (kx, ky) = (((t * 0.3).sin() * 0.8 * sway).to_radians().tan(), (self.x * 1.6 * force).to_radians().tan());
            let (hw, hh) = (HERO.0 / 2.0 * n, HERO.1 / 2.0 * n);
            let p = |x: f64, y: f64| { let (x, y) = (mid.0 + x + y * kx, mid.1 + y + x * ky); [(x / self.w * 2.0 - 1.0) as f32, (1.0 - y / self.h * 2.0) as f32, 0.0, 1.0] };
            gpu.draw(LOOKS[self.look].1, Some(&w.srv), &quad([p(-hw, -hh), p(hw, -hh), p(hw, hh), p(-hw, hh)], [1.0, 1.0]), &Const { k: [(come * glow) as f32, 0.0, 0.0, 0.0], ..*all }, true);
        }
        half(1.0, 1.0);
        if let (true, Some(s)) = (o.orbs, &self.orb) {
            for [x, y, size, speed, reach, depth] in ORBS {
                let (mx, my) = (self.x * depth * force, (t * speed + depth).sin() * reach + self.y * depth * force);
                gpu.draw(Fx::Image, Some(&s.tex.srv), &self.rect(at.0 + (x - size + mx) * n, at.1 + (y - size + my) * n, size * 2.0 * n, size * 2.0 * n, [1.0, 1.0]), &Const { k: [glow as f32, 0.0, 0.0, 0.0], ..*all }, true);
            }
        }
    }

    fn draw_panel(&self, gpu: &Gpu, p: &Panel, all: &Const) {
        // o bloco da capa primeiro, a parte, para as bordas sairem lisas
        let m = |q: P3| { let q = rot_y(rot_x(q, 3.0), self.turn); self.lean([q[0] * 0.86 - 244.0, q[1] * 0.86 + self.lift.0, q[2] * 0.86 + 60.0 + self.lift.1]) };
        let side = p.cube.tex.w as f64;
        let c = m([0.0; 3]);
        let z = self.p / (1.0 - c[2] / NEAR);
        let corner = ((self.centre.0 + c[0] * z - side / 2.0).round(), (self.centre.1 - c[1] * z - side / 2.0).round());
        let v = |q: P3, uv: [f64; 2]| V { p: project(m(q), (self.centre.0 - corner.0, self.centre.1 - corner.1), self.p, (side, side)), uv: uv.map(|v| v as f32), e: 0.0 };
        let rim: Vec<(f64, f64)> = [(1.0, 1.0, 0), (-1.0, 1.0, 90), (-1.0, -1.0, 180), (1.0, -1.0, 270)].into_iter().flat_map(|(x, y, from)| (0..=10).map(move |i| { let a = ((from + i * 9) as f64).to_radians(); (x * 124.0 + 28.0 * a.cos(), y * 124.0 + 28.0 * a.sin()) })).collect();
        let n = rim.len();
        // so o que esta de frente para a camera; num bloco convexo isso basta
        let front = |t: &[V; 3]| { let q = t.map(|v| (v.p[0] / v.p[3], v.p[1] / v.p[3])); (q[1].0 - q[0].0) * (q[2].1 - q[0].1) - (q[2].0 - q[0].0) * (q[1].1 - q[0].1) > 0.0 };
        gpu.begin(Some(&p.cube), Some([0.0; 4]), None);
        let mut tri = vec![];
        for i in 0..n {
            let (a, b) = (rim[i], rim[(i + 1) % n]);
            let q = [[a.0, a.1, 27.0], [a.0, a.1, -27.0], [b.0, b.1, -27.0], [b.0, b.1, 27.0]].map(|q| v(q, [0.0, 0.0]));
            for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] { if front(&t) { tri.extend(t) } }
        }
        gpu.draw(Fx::Flat, None, &tri, &Const { cold: f4(self.c.edge), ..*all }, true);
        for (f, dir) in [(0, 1.0), (1, -1.0)] {
            tri.clear();
            let q = |p: (f64, f64)| v([p.0 * dir, p.1, 27.0 * dir], [0.5 + p.0 / 304.0, 0.5 - p.1 / 304.0]);
            for i in 0..n { let t = [q((0.0, 0.0)), q(rim[i]), q(rim[(i + 1) % n])]; if front(&t) { tri.extend(t) } }
            let img = self.faces[f].as_ref();
            let cut = img.map_or([1.0, 1.0], |t| { let s = t.w.min(t.h) as f32; [s / t.w as f32, s / t.h as f32] });
            gpu.draw(Fx::Face, img.map(|t| &t.srv), &tri, &Const { mid: f4(self.c.d), k: [1.0, if img.is_some() { 1.0 } else { 0.0 }, cut[0], cut[1]], ..*all }, true);
        }
        gpu.end(&p.cube);
        gpu.begin(None, None, None);

        // de tras para a frente
        let put = |s: &Sprite, x: f64, y: f64, w: f64, h: f64, z: f64| gpu.draw(Fx::Image, Some(&s.tex.srv), &self.piece(x - PAD, y - PAD, w + 2.0 * PAD, h + 2.0 * PAD, z), all, true);
        gpu.draw(Fx::Image, Some(&p.shadow.tex.srv), &self.piece(-40.0, 40.0, PW + 80.0, PH + 60.0, -70.0), all, true);
        put(&p.back, 0.0, 0.0, PW, PH, -34.0);
        put(&p.glass, 0.0, 0.0, PW, PH, 0.0);
        // margem de 56 dos lados e 44 em cima e embaixo; capa e controles com o mesmo respiro
        put(&p.text, X, 44.0, 440.0, 134.0, 52.0);
        gpu.draw(Fx::Wave, None, &self.piece(X - PAD, 180.0 - PAD, 440.0 + 2.0 * PAD, 60.0 + 2.0 * PAD, 44.0), &Const { k: [1.0, self.amp as f32, 0.0, 0.0], ..*all }, true);
        put(&p.seek, X, 246.0, 440.0, 62.0, 40.0);
        put(&p.bar, X, 316.0, 440.0, 88.0, 50.0);
        gpu.draw(Fx::Image, Some(&p.cube.tex.srv), &self.rect(corner.0, corner.1, side, side, [1.0, 1.0]), all, true);
    }

    // ---------- mouse ----------

    fn button(&self, x: f64, y: f64) -> Hit {
        for (hit, bx, size) in BUTTONS {
            let (y0, y1) = (316.0 + 44.0 - size / 2.0, 316.0 + 44.0 + size / 2.0);
            let (a, b) = (self.spot(X + bx, y0, 50.0), self.spot(X + bx + size, y1, 50.0));
            if x >= a.0 && x <= b.0 && y >= a.1 && y <= b.1 && state(&self.m, hit).1 { return hit }
        }
        Hit::None
    }

    /// true quando ha algo para clicar embaixo do ponteiro.
    pub fn hover(&mut self, p: Option<(f64, f64)>) -> bool {
        let hit = p.map_or(Hit::None, |(x, y)| if self.has_panel() { self.button(x, y) } else { Hit::None });
        if hit != self.hot { (self.hot, self.dirty.bar) = (hit, true) }
        hit != Hit::None || p.is_some_and(|p| self.target(p).is_some())
    }

    /// O que esta embaixo do ponteiro: um botao, a linha do tempo ou nada (arrastar o painel).
    pub fn target(&self, (x, y): (f64, f64)) -> Option<Do> {
        match self.button(x, y) { Hit::Shuffle => return Some(Do::Shuffle), Hit::Prev => return Some(Do::Prev), Hit::Play => return Some(Do::Toggle), Hit::Next => return Some(Do::Next), Hit::Repeat => return Some(Do::Repeat), _ => {} }
        let (a, b) = (self.spot(X, 247.0, 40.0), self.spot(X + 440.0, 307.0, 40.0));
        (self.has_panel() && x >= a.0 && x <= b.0 && y >= a.1 && y <= b.1).then_some(Do::Seek((x - a.0) / (b.0 - a.0)))
    }

    /// Onde cada controle aparece na tela, para o teste clicar no lugar certo.
    pub fn spots(&self) -> String {
        let mut s: Vec<String> = BUTTONS.iter().map(|(h, x, z)| { let p = self.spot(X + x + z / 2.0, 360.0, 50.0); format!("{h:?}={:.0},{:.0}", p.0, p.1) }).collect();
        let p = self.spot(X + 330.0, 267.0, 40.0);
        s.push(format!("Seek={:.0},{:.0}", p.0, p.1));
        s.join(";")
    }
}

/// Aceso e disponivel agora.
fn state(m: &Snap, hit: Hit) -> (bool, bool) {
    match hit { Hit::Shuffle => (m.shuffle, m.can_shuffle), Hit::Repeat => (m.repeat != Repeat::Off, m.can_repeat), Hit::Prev => (false, m.can_prev), Hit::Next => (false, m.can_next), _ => (false, true) }
}

/// Camera a 1500 do plano, olhando para "at"; s = pixels por unidade no plano.
fn project(p: P3, at: (f64, f64), s: f64, size: (f64, f64)) -> [f32; 4] {
    let w = 1.0 - p[2] / NEAR;
    [((at.0 * w + p[0] * s) / size.0 * 2.0 - w) as f32, (w - (at.1 * w - p[1] * s) / size.1 * 2.0) as f32, 0.0, w as f32]
}

fn reg(key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut b = [0u16; 520];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, value, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
}
