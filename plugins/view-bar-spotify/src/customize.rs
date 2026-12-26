//! Janela Personalizar: cada mudanca vai para o settings.ini e o fundo 3D aplica na hora.
//! Desenhada aqui mesmo, no jeito do Windows 11, claro ou escuro; so existe na memoria enquanto esta aberta.
use crate::{app, design::*, gfx::*, settings, t, theme::Rgb, widget::{SCENERIES, TITLES}};
use std::cell::RefCell;
use windows::{Win32::{Foundation::*, Graphics::{Direct2D::ID2D1PathGeometry, Dwm::*, Gdi::*}, System::{Com::*, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::CF_UNICODETEXT, Registry::*}, UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*}}, core::*};

const COLORS: [&str; 8] = ["8B5CF6", "3B82F6", "06B6D4", "22C55E", "EAB308", "F97316", "EF4444", "EC4899"];
const CLASS: PCWSTR = w!("ViewBarSpotifyCustomize");
const EDGE: f64 = 24.0;
const LEFT: f64 = 172.0; // onde comecam os controles

type List = Vec<(&'static str, &'static str)>; // nome na tela, valor no settings.ini
enum Kind {
    Head, Note,
    Choice(&'static str, List),
    Num(&'static str, i32, i32, i32),
    Switch(&'static str),
    Write(&'static str, usize),
    Push(Run),
    Auto, Dots,
}
#[derive(Clone, Copy)]
enum Run { Places, Pick, Restore }
struct Item { kind: Kind, name: &'static str, y: f64, h: f64 }

struct Win {
    hwnd: HWND, g: Gfx, font: String, dark: bool, accent: Rgb, scale: f64, w: f64, h: f64, scroll: f64, total: f64, arrow: ID2D1PathGeometry, check: ID2D1PathGeometry,
    items: Vec<Item>, focus: Option<usize>, keys: bool, drop: Option<(usize, usize)>, drag: Option<usize>, bar: Option<f64>, over: (f64, f64), wait: Vec<(&'static str, Option<String>)>,
}
thread_local!(static WIN: RefCell<Option<Win>> = const { RefCell::new(None) });

fn hwnd() -> Option<HWND> { WIN.with(|w| w.try_borrow().ok().and_then(|w| w.as_ref().map(|w| w.hwnd))) }

/// "Imagem" sem arquivo escolhido, ou escolhida de novo, abre a escolha.
pub fn set_scenery(v: Scenery) {
    let file = settings::text("fundo_imagem").unwrap_or_default();
    if v == Scenery::Image && (Scenery::load() == v || !std::path::Path::new(&file).is_file()) { app::pick() } else { v.save() }
    if let Some(h) = hwnd() { unsafe { let _ = InvalidateRect(Some(h), None, false); } }
}

pub fn pick_image() {
    let file = unsafe {
        (|| -> Result<String> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetTitle(&HSTRING::from(t("Choose a picture", "Escolha uma imagem")))?;
            let name = HSTRING::from(t("Pictures", "Imagens"));
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.gif;*.tif;*.tiff") }])?;
            d.Show(hwnd())?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        })()
    };
    if let Ok(f) = file && !f.is_empty() { settings::set_many(&[("fundo_imagem", Some(&f)), ("fundo_tipo", Some("imagem"))]) }
    if let Some(h) = hwnd() { unsafe { let _ = InvalidateRect(Some(h), None, false); } }
}

fn dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)).is_ok().then_some(v) }
}

pub fn open() {
    unsafe {
        if let Some(h) = hwnd() {
            if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
            let _ = SetForegroundWindow(h);
            return;
        }
        let Ok(inst) = GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let mut room = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut room as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let title = HSTRING::from(t("View Bar Spotify · Customize", "View Bar Spotify · Personalizar"));
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, &title, WS_OVERLAPPEDWINDOW, room.left, room.top, 100, 100, None, None, Some(inst.into()), None) else { return };
        let (Ok(g), scale) = (Gfx::new(), GetDpiForWindow(h) as f64 / 96.0) else { let _ = DestroyWindow(h); return };
        let dark = dword(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) == Some(0);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &(dark as i32) as *const _ as _, 4);
        let a = dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).unwrap_or(0xFFD47800);
        let accent = crate::cover::readable(Rgb(a as u8, (a >> 8) as u8, (a >> 16) as u8), if dark { Rgb(32, 32, 32) } else { WHITE });
        let (Ok(arrow), Ok(check)) = (g.path("M0,0 L4,4 L8,0"), g.path("M0,4 L3.5,7.5 L10,0")) else { let _ = DestroyWindow(h); return };
        let font = g.font(&["Segoe UI Variable Text".into(), "Segoe UI".into()]);
        WIN.set(Some(Win { hwnd: h, g, font, dark, accent, scale, w: 0.0, h: 0.0, scroll: 0.0, total: 0.0, arrow, check, items: items(), focus: None, keys: false, drop: None, drag: None, bar: None, over: (-1.0, -1.0), wait: vec![] }));
        let (w, high) = ((460.0 * scale) as i32, ((820.0 * scale) as i32).min(room.bottom - room.top - 48));
        let _ = SetWindowPos(h, None, room.left + 24, room.top + (room.bottom - room.top - high) / 2, w, high, SWP_NOZORDER);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}

fn items() -> Vec<Item> {
    use Kind::*;
    let i = |kind: Kind, en: &'static str, pt: &'static str| Item { kind, name: t(en, pt), y: 0.0, h: 0.0 };
    let l = |v: &[(&'static str, &'static str, &'static str)]| v.iter().map(|(e, p, k)| (t(e, p), *k)).collect::<List>();
    vec![
        i(Note, "With the 3D backdrop on, changes show on the desktop right away. Minimize other windows to watch them.", "Com o fundo 3D ligado, as mudanças aparecem na hora na área de trabalho. Minimize as outras janelas para acompanhar."),
        i(Head, "General", "Geral"),
        i(Choice("fundo", l(&[("Off", "Desligado", "desligado"), ("Calm", "Calmo", "calmo"), ("Strong", "Forte", "forte"), ("Still", "Parado", "parado")])), "3D backdrop", "Fundo 3D"),
        i(Auto, "Color", "Cor"),
        i(Dots, "", ""),
        i(Write("fundo_cor", 7), "Color code", "Código da cor"),
        i(Push(Run::Places), "Reset positions", "Voltar tudo ao lugar padrão"),
        i(Head, "Background", "Papel de parede"),
        i(Choice("fundo_tipo", SCENERIES.iter().zip(["paisagem", "imagem", "capa", "original"]).map(|(s, k)| (t(s.0, s.1), k)).collect()), "Type", "Tipo"),
        i(Push(Run::Pick), "Choose picture…", "Escolher imagem…"),
        i(Choice("fundo_ajuste", l(&[("Fill the screen", "Preencher a tela", "preencher"), ("Show it whole", "Mostrar inteira", "ajustar"), ("Actual size", "Tamanho real", "real")])), "Picture size", "Tamanho da imagem"),
        i(Num("fundo_escurecer", 0, 0, 90), "Darken", "Escurecer"),
        i(Num("fundo_desfoque", 0, 0, 100), "Blur", "Desfocar"),
        i(Head, "Track title", "Nome da música"),
        i(Note, "With the effect off, the title, ring and spheres are hidden.", "Com o efeito desligado, o nome, o anel e as esferas somem."),
        i(Choice("fundo_efeito", TITLES.iter().zip(["desligado", "neon", "chama", "cromado", "rodizio"]).map(|(s, k)| (t(s.0, s.1), k)).collect()), "Effect", "Efeito"),
        i(Num("nome_tamanho", 100, 50, 130), "Size", "Tamanho"),
        i(Num("nome_x", 0, -50, 50), "Left / right", "Esquerda / direita"),
        i(Num("nome_y", 0, -50, 50), "Up / down", "Cima / baixo"),
        i(Num("ritmo", 100, 0, 150), "Glow with the music", "Brilho no ritmo"),
        i(Switch("esferas"), "Metal spheres", "Esferas de metal"),
        i(Switch("anel"), "Spinning ring", "Anel girando"),
        i(Num("anel_velocidade", 100, 0, 300), "Ring speed", "Velocidade do anel"),
        i(Write("anel_texto", 60), "Ring text", "Texto do anel"),
        i(Note, "Empty: artist and album", "Vazio: artista e álbum"),
        i(Head, "Music video", "Clipe da música"),
        i(Note, "The full video shows here while Spotify plays it: choose Switch to video in Spotify and keep its window open, not minimized. For a sharp picture, Spotify's miniplayer opens by itself and stays out of sight. Otherwise a preview of about 30 seconds plays, from Apple Music, when there is one. With the backdrop on Still, no video plays.", "O clipe inteiro aparece aqui enquanto o Spotify o toca: escolha Mudar para vídeo no Spotify e deixe a janela dele aberta, sem minimizar. Para a imagem ficar nítida, o miniplayer do Spotify abre sozinho e fica fora da vista. Sem isso, entra uma prévia de uns 30 segundos, da Apple Music, quando houver. Com o fundo Parado, nenhum clipe toca."),
        i(Switch("clipe"), "Show videos", "Mostrar clipes"),
        i(Num("clipe_escurecer", 72, 0, 90), "Darken", "Escurecer"),
        i(Num("clipe_cor", 20, 0, 100), "Album color", "Cor da capa"),
        i(Num("clipe_fumaca", 80, 0, 100), "Edge smoke", "Fumaça nas bordas"),
        i(Head, "Player panel", "Painel do player"),
        i(Switch("painel"), "Show", "Mostrar"),
        i(Num("painel_tamanho", 100, 60, 170), "Size", "Tamanho"),
        i(Num("painel_solidez", 100, 15, 100), "Opacity", "Opacidade"),
        i(Note, "Drag the panel on the desktop to move it.", "Para mover, arraste o painel na área de trabalho."),
        i(Head, "Clock", "Relógio"),
        i(Choice("relogio", l(&[("Bottom right", "Inferior direito", "inferiordireito"), ("Bottom left", "Inferior esquerdo", "inferioresquerdo"), ("Top right", "Superior direito", "superiordireito"), ("Top left", "Superior esquerdo", "superioresquerdo"), ("Hidden", "Oculto", "oculto")])), "Corner", "Canto"),
        i(Num("relogio_tamanho", 100, 50, 200), "Size", "Tamanho"),
        i(Head, "", ""),
        i(Push(Run::Restore), "Restore defaults", "Restaurar o padrão"),
        i(Note, "Keeps your background, your picture and whether videos show.", "Mantém o papel de parede, a sua imagem e a escolha de mostrar clipes."),
    ]
}

/// Valor quando o settings.ini nao diz nada.
fn normal(key: &str) -> &'static str { match key { "fundo" => "desligado", "fundo_tipo" => "paisagem", "fundo_ajuste" => "preencher", "fundo_efeito" => "rodizio", _ => "inferiordireito" } }

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY { if let Some(w) = WIN.take() { w.flush_all() } return LRESULT(0) }
    let done = WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().and_then(|w| w.handle(msg, wp, lp))));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

impl Win {
    // ---------- ler e gravar ----------

    fn text(&self, key: &str) -> String { self.wait.iter().find(|w| w.0 == key).map_or_else(|| settings::text(key).unwrap_or_default(), |w| w.1.clone().unwrap_or_default()) }
    fn later(&mut self, key: &'static str, v: Option<String>) {
        self.wait.retain(|w| w.0 != key);
        self.wait.push((key, v));
        unsafe { SetTimer(Some(self.hwnd), 1, 80, None); }
    }
    fn flush_all(&self) { if !self.wait.is_empty() { settings::set_many(&self.wait.iter().map(|(k, v)| (*k, v.as_deref())).collect::<Vec<_>>()) } }
    fn flush(&mut self) {
        unsafe { let _ = KillTimer(Some(self.hwnd), 1); }
        self.flush_all();
        let motion = self.wait.iter().any(|w| w.0 == "fundo");
        self.wait.clear();
        if motion { app::keep() }
    }
    fn clear(&mut self, keys: &[&'static str]) { self.wait.clear(); settings::set_many(&keys.iter().map(|k| (*k, None)).collect::<Vec<_>>()) }

    fn index(&self, key: &str, list: &List) -> usize { let v = self.text(key).to_lowercase(); let f = |v: &str| list.iter().position(|l| l.1 == v); f(&v).or_else(|| f(normal(key))).unwrap_or(0) }
    fn number(&self, key: &str, n: i32, min: i32, max: i32) -> i32 { self.text(key).parse::<i32>().map_or(n, |v| v.clamp(min, max)) }

    fn choose(&mut self, i: usize, n: usize) {
        let Kind::Choice(key, list) = &self.items[i].kind else { return };
        let (key, v) = (*key, list[n.min(list.len() - 1)].1);
        if key == "fundo_tipo" { set_scenery(match v { "imagem" => Scenery::Image, "capa" => Scenery::Cover, "original" => Scenery::Original, _ => Scenery::Land }) } else { self.later(key, Some(v.into())) }
    }

    fn slide(&mut self, i: usize, to: i32) {
        let Kind::Num(key, n, min, max) = self.items[i].kind else { return };
        let v = to.clamp(min, max);
        self.later(key, (v != n).then(|| v.to_string()));
    }

    fn write(&mut self, i: usize, s: String) {
        let Kind::Write(key, max) = self.items[i].kind else { return };
        let s: String = s.chars().filter(|c| !c.is_control()).take(max).collect();
        // um codigo pela metade fica guardado como esta; o fundo so aceita o completo
        self.later(key, (!s.trim().is_empty()).then_some(s));
    }

    fn act(&mut self, i: usize) {
        match &self.items[i].kind {
            Kind::Switch(key) => { let key = *key; let on = self.text(key) != "nao"; self.later(key, on.then(|| "nao".into())) }
            Kind::Auto => { let on = self.text("fundo_cor").is_empty(); self.later("fundo_cor", on.then(|| COLORS[0].into())) }
            Kind::Choice(key, list) => { let n = self.index(key, list); self.drop = if self.drop.is_some() { None } else { Some((i, n)) } }
            Kind::Push(Run::Places) => self.clear(&["fundo_lugar", "nome_x", "nome_y"]),
            Kind::Push(Run::Restore) => self.clear(&KEYS),
            Kind::Push(Run::Pick) => app::pick(),
            _ => {}
        }
    }

    // ---------- lugar ----------

    fn layout(&mut self) {
        let mut y = 8.0;
        let width = self.w - 2.0 * EDGE;
        for i in &mut self.items {
            i.y = y;
            i.h = match i.kind {
                Kind::Head => 28.0 + if i.name.is_empty() { 0.0 } else { 27.0 },
                Kind::Note => 8.0 + self.g.text(i.name, &self.font, 14.0, false, Some(19.0), width, 30.0).map_or(19.0, |t| t.rows() * 19.0),
                Kind::Push(_) => 44.0,
                Kind::Dots => 34.0,
                _ => 40.0,
            };
            y += i.h;
        }
        self.total = y + EDGE;
        self.scroll = self.scroll.clamp(0.0, (self.total - self.h).max(0.0));
    }

    /// Retangulo do controle da linha: x, y, largura, altura.
    fn control(&self, i: usize) -> (f64, f64, f64, f64) {
        let it = &self.items[i];
        let y = it.y - self.scroll + it.h - 32.0;
        if matches!(it.kind, Kind::Push(_)) { (EDGE, y, self.w - 2.0 * EDGE, 32.0) } else { (LEFT, y, self.w - EDGE - LEFT, 32.0) }
    }
    /// Trilho do numero, sem o texto da porcentagem.
    fn rail(&self, i: usize) -> (f64, f64) { let (x, _, w, _) = self.control(i); (x + 10.0, w - 20.0 - 52.0) }
    fn list_rect(&self, i: usize, n: usize) -> (f64, f64, f64, f64) {
        let (x, y, w, h) = self.control(i);
        let high = n as f64 * 32.0 + 8.0;
        (x, if y + h + high > self.h && y > high { y - high - 2.0 } else { y + h + 2.0 }, w, high)
    }
    fn at(&self, p: (f64, f64)) -> Option<usize> {
        (0..self.items.len()).find(|i| { let (x, y, w, h) = self.control(*i); !matches!(self.items[*i].kind, Kind::Head | Kind::Note) && p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h })
    }

    // ---------- desenho ----------

    fn draw(&self, s: &Surface) {
        let (dark, a, g) = (self.dark, self.accent, &self.g);
        let (bg, ink) = if dark { (Rgb(32, 32, 32), WHITE) } else { (Rgb(243, 243, 243), Rgb(27, 27, 27)) };
        let (box_, list_bg) = if dark { (Rgb(45, 45, 45), Rgb(44, 44, 44)) } else { (Rgb(253, 253, 253), Rgb(249, 249, 249)) };
        let word = |s: &str, x: f64, y: f64, a: f64, max: f64| { let t = g.text(s, &self.font, 14.0, false, None, max, 1.0); let h = t.as_ref().map_or(19.0, |t| t.height()); g.write(&t, x, y - h / 2.0, ink, a, false); t.map_or(0.0, |t| t.width.min(max)) };
        let _ = g.paint(s, self.scale, |g| {
            g.rect(rc(0.0, 0.0, self.w + 1.0, self.h + 1.0), 0.0, bg, 1.0);
            let hot = if self.drop.is_none() { self.at(self.over) } else { None };
            for (i, it) in self.items.iter().enumerate() {
                let top = it.y - self.scroll;
                if top > self.h || top + it.h < 0.0 { continue }
                let (x, y, w, h) = self.control(i);
                let (mid, over) = (y + h / 2.0, hot == Some(i));
                let field = |x: f64, w: f64| { g.rect(rc(x, y, w, h), 4.0, box_, if over { 0.8 } else { 1.0 }); g.border(rc(x, y, w, h), 4.0, ink, 0.12) };
                let name = |g: &Gfx| { let t = g.text(it.name, &self.font, 14.0, false, Some(18.0), LEFT - EDGE - 8.0, 2.0); let rows = t.as_ref().map_or(1.0, |t| t.rows().min(2.0)); g.write(&t, EDGE, mid - rows * 9.0, ink, 1.0, false) };
                let tick = |on: bool| {
                    let r = rc(x, mid - 10.0, 20.0, 20.0);
                    if on { g.rect(r, 4.0, a, 1.0); g.shape(&self.check, x + 5.0, mid - 3.5, 1.0, if dark { Rgb(0, 0, 0) } else { WHITE }, 1.0, Some(1.5)) } else { g.rect(r, 4.0, box_, 1.0); g.border(r, 4.0, ink, 0.5) }
                };
                match &it.kind {
                    Kind::Head => g.write(&g.text(it.name, &self.font, 17.0, true, None, self.w, 1.0), EDGE, top + 28.0, ink, 1.0, false),
                    Kind::Note => g.write(&g.text(it.name, &self.font, 14.0, false, Some(19.0), self.w - 2.0 * EDGE, 30.0), EDGE, top + 8.0, ink, 0.7, false),
                    Kind::Choice(key, list) => { name(g); field(x, w); word(list[self.index(key, list)].0, x + 11.0, mid, 1.0, w - 44.0); g.shape(&self.arrow, x + w - 22.0, mid - 2.0, 1.0, ink, 0.7, Some(1.2)) }
                    Kind::Num(key, n, min, max) => {
                        name(g);
                        let v = self.number(key, *n, *min, *max);
                        let (rx, rw) = self.rail(i);
                        let at = rx + rw * (v - min) as f64 / (max - min) as f64;
                        g.rect(rc(rx - 10.0, mid - 2.0, rw + 20.0, 4.0), 2.0, ink, 0.45);
                        g.rect(rc(rx - 10.0, mid - 2.0, at - rx + 10.0, 4.0), 2.0, a, 1.0);
                        g.rect(rc(at - 10.0, mid - 10.0, 20.0, 20.0), 10.0, if dark { Rgb(69, 69, 69) } else { WHITE }, 1.0);
                        g.border(rc(at - 10.0, mid - 10.0, 20.0, 20.0), 10.0, ink, 0.12);
                        let r = if over || self.drag == Some(i) { 7.0 } else { 6.0 };
                        g.rect(rc(at - r, mid - r, 2.0 * r, 2.0 * r), r, a, 1.0);
                        let t = g.text(&format!("{v}%"), &self.font, 14.0, false, None, 60.0, 1.0);
                        if let Some(l) = &t { g.write(&t, x + w - l.width, mid - l.height() / 2.0, ink, 0.7, true) }
                    }
                    Kind::Switch(key) => { name(g); tick(self.text(key) != "nao") }
                    Kind::Auto => { name(g); tick(self.text("fundo_cor").is_empty()); word(t("From the album art", "A cor da capa"), x + 28.0, mid, 1.0, w); }
                    Kind::Dots => for (n, c) in COLORS.iter().enumerate() {
                        let cx = x + 12.0 + n as f64 * w / 8.0;
                        if self.text("fundo_cor").eq_ignore_ascii_case(c) { g.rect(rc(cx - 12.0, mid - 12.0, 24.0, 24.0), 12.0, ink, 1.0) }
                        g.rect(rc(cx - 9.0, mid - 9.0, 18.0, 18.0), 9.0, hex(c).unwrap_or(ink), 1.0);
                    },
                    Kind::Write(key, _) => {
                        name(g);
                        field(x, w);
                        let s = self.text(key);
                        let s = if *key == "fundo_cor" && !s.is_empty() && !s.starts_with('#') { format!("#{s}") } else { s };
                        let full = g.text(&s, &self.font, 14.0, false, None, 1e4, 1.0);
                        let wide = full.as_ref().map_or(0.0, |t| t.width);
                        let shift = (wide - (w - 24.0)).max(0.0);
                        g.clip(rc(x + 8.0, y, w - 16.0, h), || { if let Some(l) = &full { g.write(&full, x + 11.0 - shift, mid - l.height() / 2.0, ink, 1.0, true) } });
                        if self.focus == Some(i) { g.rect(rc(x + 11.5 + wide - shift, mid - 9.0, 1.0, 18.0), 0.0, ink, 1.0); g.rect(rc(x + 1.0, y + h - 2.0, w - 2.0, 2.0), 1.0, a, 1.0) }
                    }
                    Kind::Push(_) => { field(x, w); let t = g.text(it.name, &self.font, 14.0, false, None, w, 1.0); if let Some(l) = &t { g.write(&t, x + (w - l.width) / 2.0, mid - l.height() / 2.0, ink, 1.0, true) } }
                }
                if self.keys && self.focus == Some(i) { g.line(rc(x - 3.0, y - 3.0, w + 6.0, h + 6.0), 6.0, g.linear(pt(0.0, 0.0), pt(1.0, 0.0), &[(0.0, ink, 1.0)]), 2.0) }
            }
            if self.total > self.h {
                let (y, h) = self.thumb();
                let wide = if self.over.0 > self.w - 14.0 || self.bar.is_some() { 6.0 } else { 2.0 };
                g.rect(rc(self.w - 4.0 - wide, y, wide, h), wide / 2.0, ink, 0.45);
            }
            if let Some((i, n)) = self.drop && let Kind::Choice(key, list) = &self.items[i].kind {
                let (x, y, w, h) = self.list_rect(i, list.len());
                g.rect(rc(x, y, w, h), 8.0, list_bg, 1.0);
                g.border(rc(x, y, w, h), 8.0, ink, 0.2);
                let now = self.index(key, list);
                for (j, l) in list.iter().enumerate() {
                    let top = y + 4.0 + j as f64 * 32.0;
                    if j == n { g.rect(rc(x + 4.0, top + 1.0, w - 8.0, 30.0), 4.0, ink, 0.08) }
                    if j == now { g.rect(rc(x + 4.0, top + 8.0, 3.0, 16.0), 1.5, a, 1.0) }
                    word(l.0, x + 15.0, top + 16.0, 1.0, w - 24.0);
                }
            }
        });
    }

    fn thumb(&self) -> (f64, f64) { let h = (self.h * self.h / self.total).max(30.0); (self.scroll / (self.total - self.h).max(1.0) * (self.h - h), h) }

    // ---------- mouse e teclado ----------

    fn show(&mut self, i: usize) {
        let it = &self.items[i];
        if it.y < self.scroll { self.scroll = it.y - 8.0 }
        if it.y + it.h > self.scroll + self.h - 8.0 { self.scroll = it.y + it.h - self.h + 8.0 }
        self.layout();
    }

    fn handle(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let p = ((lp.0 as i16) as f64 / self.scale, ((lp.0 >> 16) as i16) as f64 / self.scale);
        match msg {
            WM_PAINT => unsafe {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(self.hwnd, &mut ps);
                let (w, h) = ((self.w * self.scale).round() as i32, (self.h * self.scale).round() as i32);
                if w > 0 && h > 0 && let Ok(s) = Surface::new(w, h) { self.draw(&s); let _ = BitBlt(dc, 0, 0, w, h, Some(s.dc()), 0, 0, SRCCOPY); }
                let _ = EndPaint(self.hwnd, &ps);
                return Some(LRESULT(0));
            },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_GETMINMAXINFO => { let m = unsafe { &mut *(lp.0 as *mut MINMAXINFO) }; m.ptMinTrackSize = POINT { x: (400.0 * self.scale) as i32, y: (420.0 * self.scale) as i32 }; return Some(LRESULT(0)) }
            WM_SIZE => { (self.w, self.h) = ((lp.0 & 0xFFFF) as f64 / self.scale, ((lp.0 >> 16) & 0xFFFF) as f64 / self.scale); if self.w > 0.0 { self.layout() } }
            WM_DPICHANGED => {
                self.scale = (wp.0 & 0xFFFF) as f64 / 96.0;
                // o novo tamanho chega por WM_SIZE, depois desta mensagem
                let r = unsafe { *(lp.0 as *const RECT) };
                unsafe { let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); let _ = GetClientRect(self.hwnd, &mut RECT::default()); }
            }
            WM_TIMER => self.flush(),
            WM_ACTIVATE => {} // o arrasto do painel e o menu tambem mudam as opcoes
            WM_MOUSEWHEEL => { self.drop = None; self.scroll -= (wp.0 >> 16) as i16 as f64 / 120.0 * 60.0; self.layout() }
            WM_MOUSEMOVE => {
                self.over = p;
                if let Some(i) = self.drag { self.drag_to(i, p.0) }
                if let Some(from) = self.bar { let (_, h) = self.thumb(); self.scroll = (p.1 - from) / (self.h - h).max(1.0) * (self.total - self.h); self.layout() }
                if let Some((i, _)) = self.drop && let Some(n) = self.row(p) { self.drop = Some((i, n)) }
            }
            WM_LBUTTONDOWN => {
                self.keys = false;
                if let Some((i, _)) = self.drop.take() { if let Some(n) = self.row_of(i, p) { self.choose(i, n) } } else if p.0 > self.w - 14.0 && self.total > self.h {
                    let (y, h) = self.thumb();
                    self.bar = Some(if p.1 >= y && p.1 < y + h { p.1 - y } else { h / 2.0 });
                    unsafe { SetCapture(self.hwnd); }
                } else {
                    self.focus = self.at(p);
                    if let Some(i) = self.focus { match self.items[i].kind {
                        Kind::Num(..) => { self.drag = Some(i); unsafe { SetCapture(self.hwnd); } self.drag_to(i, p.0) }
                        Kind::Dots => { let (x, _, w, _) = self.control(i); self.later("fundo_cor", Some(COLORS[(((p.0 - x) / (w / 8.0)) as usize).min(7)].into())) }
                        Kind::Push(_) => {}
                        _ => self.act(i),
                    } }
                }
            }
            WM_LBUTTONUP => {
                if self.drag.take().is_some() | self.bar.take().is_some() { unsafe { let _ = ReleaseCapture(); } }
                else if let Some(i) = self.focus && matches!(self.items[i].kind, Kind::Push(_)) && self.at(p) == Some(i) { self.act(i); self.focus = None }
            }
            WM_CAPTURECHANGED => (self.drag, self.bar) = (None, None),
            WM_KEYDOWN => self.key(wp.0 as u16),
            WM_CHAR => {
                let c = char::from_u32(wp.0 as u32)?;
                if let Some(i) = self.focus && let Kind::Write(key, _) = self.items[i].kind {
                    let mut s = self.text(key);
                    match c { '\u{8}' => { s.pop(); } '\u{16}' => s += &paste(), c if c.is_control() => return Some(LRESULT(0)), c => s.push(c) }
                    self.write(i, s);
                }
            }
            _ => return None,
        }
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
        if msg == WM_ACTIVATE { None } else { Some(LRESULT(0)) }
    }

    fn row_of(&self, i: usize, p: (f64, f64)) -> Option<usize> {
        let Kind::Choice(_, list) = &self.items[i].kind else { return None };
        let (x, y, w, h) = self.list_rect(i, list.len());
        (p.0 >= x && p.0 < x + w && p.1 >= y + 4.0 && p.1 < y + h - 4.0).then_some(((p.1 - y - 4.0) / 32.0) as usize)
    }
    fn row(&self, p: (f64, f64)) -> Option<usize> { self.row_of(self.drop?.0, p) }

    fn drag_to(&mut self, i: usize, x: f64) {
        let Kind::Num(_, _, min, max) = self.items[i].kind else { return };
        let (rx, rw) = self.rail(i);
        self.slide(i, min + ((x - rx) / rw * (max - min) as f64).round() as i32);
    }

    fn key(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        if let Some((i, n)) = self.drop {
            let Kind::Choice(_, list) = &self.items[i].kind else { return };
            let last = list.len() - 1;
            match k { VK_UP => self.drop = Some((i, n.saturating_sub(1))), VK_DOWN => self.drop = Some((i, (n + 1).min(last))), VK_RETURN | VK_SPACE => { self.drop = None; self.choose(i, n) } VK_ESCAPE | VK_TAB => self.drop = None, _ => {} }
            return;
        }
        match k {
            VK_TAB => {
                let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let n = self.items.len();
                let mut i = self.focus.unwrap_or(if back { 0 } else { n - 1 });
                loop { i = (i + if back { n - 1 } else { 1 }) % n; if !matches!(self.items[i].kind, Kind::Head | Kind::Note | Kind::Dots) { break } }
                (self.focus, self.keys) = (Some(i), true);
                self.show(i);
            }
            VK_PRIOR | VK_NEXT => { self.scroll += if k == VK_NEXT { self.h * 0.8 } else { -self.h * 0.8 }; self.layout() }
            _ => if let Some(i) = self.focus { match (&self.items[i].kind, k) {
                (Kind::Num(key, n, min, max), VK_LEFT | VK_RIGHT) => { let v = self.number(key, *n, *min, *max); self.slide(i, v + if k == VK_RIGHT { 1 } else { -1 }) }
                (Kind::Choice(key, list), VK_LEFT | VK_RIGHT) => { let n = self.index(key, list); self.choose(i, if k == VK_RIGHT { n + 1 } else { n.saturating_sub(1) }) }
                (Kind::Write(..), _) => {}
                (_, VK_SPACE | VK_RETURN) => self.act(i),
                _ => {}
            } },
        }
    }
}

fn paste() -> String {
    unsafe {
        if OpenClipboard(None).is_err() { return String::new() }
        let s = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() { return None }
            let n = (0..GlobalSize(g) / 2).take(200).take_while(|i| *p.add(*i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        s.unwrap_or_default()
    }
}
