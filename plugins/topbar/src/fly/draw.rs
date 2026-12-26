//! topbar flyouts: drawing the flyouts.
//! (split out of fly.rs; shares its items through `super::*`).
mod pages;
use pages::*;
pub(in crate::fly) use pages::{volume_key_delta, volume_rects, volume_size};
mod mac;
use mac::*;
pub(crate) mod win7;
pub(crate) use win7::*;
use super::*;

/// A raised rounded surface: a hairline edge (a soft shadow on the light style) around `base`.
pub(super) unsafe fn surface(dc: HDC, rc: RECT, base: u32, rad: i32) {
    let light = style().light();
    if light {
        fill(dc, RECT { top: rc.top + sc(1), bottom: rc.bottom + sc(2), ..rc }, mix(pal().bg, pal().dim, 0.16), rad);
    }
    fill(dc, rc, if light { mix(pal().bg, pal().line, 0.9) } else { mix(base, pal().text, 0.07) }, rad);
    fill(dc, RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 }, base, (rad - 2).max(0));
}

/// The hairline edge of a card: the light style draws a line, the dark one lifts the base a little.
pub(super) fn edge(base: u32) -> u32 {
    if style().light() { mix(pal().bg, pal().line, 0.9) } else { mix(base, pal().text, 0.07) }
}

/// A raised rounded surface with an explicit edge: the tiles of the quick panel turn their edge accent-coloured
/// when the switch is on.
pub(super) unsafe fn panel(dc: HDC, rc: RECT, base: u32, edge: u32, rad: i32) {
    if style().light() {
        fill(dc, RECT { top: rc.top + sc(1), bottom: rc.bottom + sc(2), ..rc }, mix(pal().bg, pal().dim, 0.16), rad);
    }
    fill(dc, rc, edge, rad);
    fill(dc, inset(rc, 1), base, (rad - 2).max(2));
}

/// The ground and the edge of what is switched on or chosen: `base` with a hint of the accent, the edge with more of it.
pub(super) fn lit(base: u32) -> (u32, u32) {
    let ground = mix(base, pal().accent, 0.2);
    (ground, mix(ground, pal().accent, 0.6))
}

/// Small grey text on a `lit` ground: `dim` moved towards `text`, as the accent in the ground takes contrast from `dim`.
pub(super) fn lit_dim(dim: u32, text: u32) -> u32 {
    mix(dim, text, 0.6)
}

pub(super) fn inset(rc: RECT, d: i32) -> RECT {
    RECT { left: rc.left + d, top: rc.top + d, right: rc.right - d, bottom: rc.bottom - d }
}

/// Fills a rounded rect with a semi-transparent ARGB colour through GDI+ (used for overlays and drag highlights).
pub(super) unsafe fn fill_alpha(dc: HDC, rc: RECT, argb: u32, rad: i32) {
    fill_outline_alpha(dc, rc, argb, 0, 0.0, rad);
}

/// Fills and/or outlines a rounded rect with semi-transparent ARGB colours through GDI+.
pub(super) unsafe fn fill_outline_alpha(dc: HDC, rc: RECT, fill_argb: u32, stroke_argb: u32, stroke_w: f32, rad: i32) {
    let rad = if style().square() { 0 } else { rad };
    let (w, h) = ((rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (x, y, d) = (rc.left as f32, rc.top as f32, (rad as f32).min(w).min(h).max(1.0));
    let mut path: *mut GpPath = null_mut();
    if GdipCreatePath(FillModeAlternate, &mut path) != 0 || path.is_null() {
        GdipDeleteGraphics(g);
        return;
    }
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    if fill_argb != 0 {
        let mut br: *mut GpSolidFill = null_mut();
        if GdipCreateSolidFill(fill_argb, &mut br) == 0 && !br.is_null() {
            GdipFillPath(g, br as *mut GpBrush, path);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }
    if stroke_argb != 0 && stroke_w > 0.0 {
        let mut pen: *mut GpPen = null_mut();
        if GdipCreatePen1(stroke_argb, stroke_w, UnitPixel, &mut pen) == 0 && !pen.is_null() {
            windows_sys::Win32::Graphics::GdiPlus::GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
    }
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

// The open panel's picture and fonts, kept between its frames; released when it closes.
thread_local! { static CANVAS: RefCell<crate::surface::Surface> = RefCell::default(); }

pub(super) fn release_canvas() { CANVAS.take(); forget_moving(); }
pub(super) unsafe fn paint(hw: HWND, k: Kind) {
    let _t = crate::liquid::Span::new("panel-frame");
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hw, &mut cr);
    if cr.right <= 0 || cr.bottom <= 0 {
        EndPaint(hw, &ps);
        return;
    }
    BUSY.set(false);
    // Keep the many antialiased GDI+ writes in a CPU-accessible DIB.
    let glass = fly_glass(k);
    let needs_dib = matches!(k, Kind::Start | Kind::Menu | Kind::Quick | Kind::Volume) || glass;
    let mut canvas = CANVAS.take();
    if !canvas.resize(wdc, cr.right, cr.bottom, needs_dib) {
        EndPaint(hw, &ps);
        return;
    }
    let (dc, bits) = (canvas.dc, canvas.bits);
    let clean = SaveDC(dc); // a painter may leave a clip or colours behind
    if k == Kind::Start && !glass {
        // only what is out of date is drawn: under a moving pointer, a few rows (glass is presented as a whole)
        IntersectClipRect(dc, ps.rcPaint.left, ps.rcPaint.top, ps.rcPaint.right, ps.rcPaint.bottom);
    }
    PatBlt(dc, 0, 0, cr.right, cr.bottom, BLACKNESS); // the smooth corners blend with what is under them
    // rounded shapes go straight into the pixels: GDI+ took most of a frame for the tiles of the quick panel, which
    // clips nothing (the direct fill knows no clip region)
    let _frame = (glass || matches!(k, Kind::Quick | Kind::Volume)).then(|| crate::liquid::frame(dc, bits, cr.right, cr.bottom));
    let _pb = crate::liquid::Span::new("  p-base");
    if glass {
        crate::liquid::base(hw, bits, cr.right, cr.bottom, glass_radius(k), crate::liquid::Mat::Panel, false);
    } else {
        fill(dc, cr, if style().light() { mix(pal().bg, pal().dim, 0.3) } else { mix(pal().bg, pal().text, 0.12) }, sc(16));
        fill(dc, inset(cr, 1), pal().bg, sc(16));
    }
    if !glass {
        winrust_common::style::backdrop(dc, inset(cr, 1), sc(100) as f32 / 100.0); // the style's pattern; glass has its own surface
    }
    drop(_pb);
    let _pc = crate::liquid::Span::new("  p-content");
    SetBkMode(dc, TRANSPARENT as i32);
    let (face, gface) = (ui_face(), winrust_common::style::icon_face());
    let mut font = |f, px, wt| canvas.font(f, sc(if k == Kind::Cal { mz(px) } else { px }), wt);
    let (f_txt, f_small, f_glyph, f_title, f_big) = (font(face, 13, 400), font(face, 12, 400), font(gface, 16, 400), font(face, 15, 600), font(face, 30, 600));
    let (f_semi, _f_head, f_gs, f_label, f_tiny) = (font(face, 13, 600), font(face, 18, 700), font(gface, 11, 400), font(face, 12, 600), font(face, 11, 400));
    let of = SelectObject(dc, f_txt);
    let (w, h) = size(k);
    // hover highlight that fades; the key is the element's position (flyout keys start at 1_000_000)

    let over = OVER.get();
    let hot = |a: Act| over == Some(a);
    // one pass for all the labels: each on its own cost most of a millisecond (the calendar opens its own)
    if k != Kind::Cal { winrust_common::dwrite::begin_text_frame(dc, cr.right, cr.bottom); }
    match k {
        Kind::Quick if crate::mac() => mac_quick(dc, w, h, &hot, [f_txt, f_small, f_glyph, f_gs, f_semi]),
        Kind::Quick => paint_quick(dc, k, w, h, f_txt, f_small, f_glyph, f_semi, f_gs, f_tiny),
        Kind::Volume => paint_volume(dc, w, h, f_txt, f_small, f_glyph, f_semi, f_gs),
        Kind::Cal => {
            winrust_common::dwrite::begin_text_frame(dc, cr.right, cr.bottom);
            paint_cal(dc, w, f_txt, f_small, f_glyph, f_title, f_big, f_semi, f_gs, f_label, f_tiny);
            winrust_common::dwrite::finish_text_frame();
            quick_time::paint(dc, f_glyph, f_txt);
        }
        Kind::Wifi => paint_wifi(dc, k, w, f_txt, f_small, f_glyph, f_title, f_semi, f_gs),
        Kind::Bt => paint_bt(dc, k, w, f_txt, f_small, f_glyph, f_title, f_semi, f_gs),
        Kind::Menu => paint_menu(dc, k, w, f_txt, f_small, f_glyph, f_title, f_semi, f_gs),
        Kind::Tools => paint_tools(dc, w, h, f_glyph),
        Kind::Start if crate::start_win7() => paint_start_win7(dc, k, w, h, f_txt, f_small, f_glyph, f_semi, f_title),
        Kind::Start if crate::start_mac() => mac_start(dc, w, h, &hot, [f_txt, f_small, f_glyph, f_gs, f_semi]),
        Kind::Start => paint_start(dc, k, w, h, f_txt, f_small, f_glyph, f_semi, f_title, f_label),
    }
    if k == Kind::Start {
        start_bar::paint(dc);
    }

    if k != Kind::Cal { winrust_common::dwrite::finish_text_frame(); }
    panel_keys::ring(dc, k);
    drop(_pc);
    if glass {
        crate::liquid::present(hw, dc, bits, cr.right, cr.bottom);
    } else {
        BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    }
    SelectObject(dc, of);
    RestoreDC(dc, clean);
    CANVAS.set(canvas);
    if wants_frame() {
        winrust_common::frames::next(hw, 2); // next animation frame
    } else {
        KillTimer(hw, 2);
    }
    EndPaint(hw, &ps);
}

/// The section captions of the open menu (a jump list's "Tasks", "Recently closed"): small dim text over their rows, a
/// line above when they start a new section. They have no rect of their own, so they are drawn from the row layout.
pub(super) unsafe fn menu_heads(dc: HDC, f_small: HFONT, line: u32) {
    MITEMS.with_borrow(|items| {
        if !items.iter().any(|it| it.head) {
            return;
        }
        let w = mw();
        SelectObject(dc, f_small);
        for (it, (t, b)) in items.iter().zip(menu_rows().0).filter(|(it, _)| it.head) {
            if it.sep {
                fill(dc, r(12, t - 5, w - 12, t - 4), line, 0);
            }
            text(dc, &it.label, r(20, t + 8, w - 14, b), pal().dim, DT_LEFT | DT_END_ELLIPSIS);
        }
    });
}

/// A slider: a thick rounded track filled in the accent up to `frac`, and a white knob with a soft shadow.
/// What the nine tiles show now: the Wi-Fi signal (-1: not connected), which are switched on, and of each its icon,
/// name and state line.
unsafe fn tile_faces() -> (i32, [bool; TILES as usize], [(&'static str, String, String); TILES as usize]) {
    let (q, won) = (WIFI.get(), wifi_on());
    let ssid = NETS.with_borrow(|n| n.iter().find(|n| n.connected).map(|n| n.ssid.clone()));
    let wsub = match (q >= 0, ssid) {
        (true, Some(s)) => s,
        (true, None) => t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", it: "Connesso").into(),
        _ if !won => t!("Выключен", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", uk: "Вимкнено", it: "Disattivato").into(),
        _ => t!("Не подключено", "Not connected", ar: "غير متصل", ja: "未接続", pt: "Não conectado", zh: "未连接", es: "No conectado", de: "Nicht verbunden", fr: "Non connecté", tr: "Bağlı değil", tw: "未連線", uk: "Не підключено", it: "Non connesso").into(),
    };
    let QuickState { access: acc, saver: eco, night_light: night, night_k, light } = QUICK_CACHE.get();
    let (bt, air) = (crate::quick::bluetooth(), crate::quick::airplane());
    let onoff = |b: Option<bool>| match b {
        Some(true) => t!("Вкл.", "On", ar: "مفعّل", ja: "オン", pt: "Ligado", zh: "开", es: "Activado", de: "Ein", fr: "Activé", tr: "Açık", tw: "開啟", uk: "Увімк.", it: "Attivo").to_string(),
        Some(false) => t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", uk: "Вимк.", it: "Disattivato").to_string(),
        None => t!("Нет", "None", ar: "لا شيء", ja: "なし", pt: "Nenhum", zh: "无", es: "Ninguno", de: "Keine", fr: "Aucun", tr: "Yok", tw: "無", uk: "Немає", it: "Nessuno").to_string(),
    };
    let (hot, vpn) = (crate::quick::hotspot(), crate::quick::vpn());
    let bt_sub = {
        let connected: Vec<String> = BT_DEVS.with_borrow(|d| d.iter().filter(|x| x.connected).map(|x| x.name.clone()).collect());
        if bt == Some(true) && !connected.is_empty() { connected.join(", ") } else { onoff(bt) }
    };
    let states = [won, bt == Some(true), air == Some(true), acc, eco, false, hot == Some(true), night == Some(true), false, vpn == Some(true), !light[0], crate::quiet::on()];
    let vpn_sub = if crate::quick::vpn_connecting() { t!("Подключение…", "Connecting…", ar: "جارٍ الاتصال…", ja: "接続中…", pt: "Conectando…", zh: "正在连接…", es: "Conectando…", de: "Verbindung wird hergestellt…", fr: "Connexion…", tr: "Bağlanıyor…", tw: "正在連線…", uk: "Підключення…", it: "Connessione…").to_string() } else { onoff(vpn) };
    let mode = match light {
        [true, true] => t!("Светлый", "Light", ar: "فاتح", zh: "浅色", tw: "淺色", ja: "ライト", pt: "Claro", cs: "Světlý", es: "Claro", de: "Hell", fr: "Clair", tr: "Açık", ko: "라이트", uk: "Світлий", it: "Chiaro"),
        [false, false] => t!("Тёмный", "Dark", ar: "داكن", zh: "深色", tw: "深色", ja: "ダーク", pt: "Escuro", cs: "Tmavý", es: "Oscuro", de: "Dunkel", fr: "Sombre", tr: "Koyu", ko: "다크", uk: "Темний", it: "Scuro"),
        _ => t!("Особый", "Custom", ar: "مخصص", zh: "自定义", tw: "自訂", ja: "カスタム", pt: "Personalizado", cs: "Vlastní", es: "Personalizado", de: "Benutzerdefiniert", fr: "Personnalisé", tr: "Özel", ko: "사용자 지정", uk: "Настроюваний", it: "Personalizzato"),
    };
    let tiles = [
        ("\u{E701}", "Wi‑Fi".to_string(), wsub),
        ("\u{E702}", t!("Bluetooth", "Bluetooth", ar: "Bluetooth", ja: "Bluetooth", pt: "Bluetooth", zh: "蓝牙", es: "Bluetooth", tw: "藍牙", uk: "Bluetooth", it: "Bluetooth").to_string(), bt_sub),
        ("\u{E709}", t!("Авиарежим", "Airplane mode", ar: "وضع الطيران", ja: "機内モード", pt: "Modo avião", zh: "飞行模式", es: "Modo avión", de: "Flugzeugmodus", fr: "Mode avion", tr: "Uçak modu", tw: "飛航模式", uk: "Режим польоту", it: "Modalità aereo").to_string(), onoff(air)),
        ("\u{E776}", t!("Спец. возможности", "Accessibility", ar: "إمكانية الوصول", ja: "アクセシビリティ", pt: "Acessibilidade", zh: "辅助功能", es: "Accesibilidad", de: "Barrierefreiheit", fr: "Accessibilité", tr: "Erişilebilirlik", tw: "協助工具", uk: "Спец. можливості", it: "Accessibilità").to_string(), onoff(Some(acc))),
        ("\u{E945}", t!("Экономия энергии", "Energy saver", ar: "موفّر الطاقة", ja: "省エネ", pt: "Economia de energia", zh: "节能模式", es: "Modo ahorro", de: "Energiesparmodus", fr: "Économiseur d’énergie", tr: "Enerji tasarrufu", tw: "省電模式", uk: "Енергозбереження", it: "Risparmio energia").to_string(), onoff(Some(eco))),
        ("\u{E7F0}", t!("Субтитры", "Live captions", ar: "التسميات التوضيحية المباشرة", ja: "ライブ キャプション", pt: "Legendas ao vivo", zh: "实时字幕", es: "Subtítulos", de: "Live-Untertitel", fr: "Sous-titres en direct", tr: "Canlı altyazılar", tw: "即時字幕", uk: "Субтитри наживо", it: "Sottotitoli in tempo reale").to_string(), String::new()),
        ("\u{E704}", t!("Точка доступа", "Mobile hotspot", ar: "نقطة اتصال محمولة", ja: "モバイル ホットスポット", pt: "Hotspot móvel", zh: "移动热点", es: "Zona Wi-Fi", de: "Mobiler Hotspot", fr: "Point d’accès mobile", tr: "Mobil erişim noktası", tw: "行動熱點", uk: "Мобільна точка доступу", it: "Hotspot mobile").to_string(), onoff(hot)),
        ("\u{E708}", t!("Ночной свет", "Night light", ar: "الإضاءة الليلية", ja: "夜間モード", pt: "Luz noturna", zh: "去蓝光模式", cs: "Noční osvětlení", es: "Luz nocturna", de: "Nachtlicht", fr: "Éclairage nocturne", tr: "Gece ışığı", tw: "夜間光線", ko: "야간 모드", uk: "Нічне світло", it: "Luce notturna").to_string(), if night == Some(true) && night_k > 0 { format!("{night_k} K") } else { onoff(night) }),
        ("\u{E7F4}", t!("Проецировать", "Project", ar: "العرض", ja: "表示", pt: "Projetar", zh: "投影", es: "Proyectar", de: "Projizieren", fr: "Projeter", tr: "Yansıt", tw: "投影", uk: "Проєктувати", it: "Proietta").to_string(), String::new()),
        ("\u{E705}", "VPN".to_string(), vpn_sub),
        ("\u{E793}", t!("Режим Windows", "Windows mode", ar: "وضع Windows", zh: "深浅色模式", tw: "深淺色模式", ja: "Windows のモード", pt: "Modo do Windows", cs: "Režim Windows", es: "Modo de Windows", de: "Windows-Modus", fr: "Mode Windows", tr: "Windows modu", ko: "Windows 모드", uk: "Режим Windows", it: "Modalità di Windows").to_string(), mode.to_string()),
        ("\u{E7ED}", t!("Не беспокоить", "Do not disturb", ar: "عدم الإزعاج", ja: "応答不可", pt: "Não incomodar", zh: "勿扰", cs: "Nerušit", es: "No molestar", de: "Nicht stören", fr: "Ne pas déranger", tr: "Rahatsız etmeyin", tw: "勿擾模式", ko: "방해 금지", uk: "Не турбувати", it: "Non disturbare").to_string(), onoff(Some(crate::quiet::on()))),
    ];
    (q, states, tiles)
}

unsafe fn track(dc: HDC, rc: RECT, frac: f32) {
    let (l, rr, m, th) = (rc.left + sc(10), rc.right - sc(10 + SL_PCT_W), (rc.top + rc.bottom) / 2, sc(3));
    fill(dc, RECT { left: l, top: m - th, right: rr, bottom: m + th }, mix(card(), pal().text, 0.12), 2 * th);
    let x = l + ((rr - l) as f32 * frac.clamp(0.0, 1.0)) as i32;
    fill(dc, RECT { left: l, top: m - th, right: x.max(l + 2 * th), bottom: m + th }, pal().accent, 2 * th);
    let kr = sc(10);
    fill(dc, RECT { left: x - kr - 1, top: m - kr, right: x + kr + 1, bottom: m + kr + sc(2) }, mix(card(), 0, 0.22), 2 * kr + 2);
    fill(dc, RECT { left: x - kr, top: m - kr, right: x + kr, bottom: m + kr }, if style().light() { rgb(255, 255, 255) } else { mix(pal().text, card(), 0.04) }, 2 * kr);
}

/// Corner radius of a panel of glass: menus are tighter, like a Mac's.
fn glass_radius(k: Kind) -> i32 {
    match k {
        Kind::Menu => sc(12),
        Kind::Quick => sc(28), // rounder: what is in it is capsules and circles
        _ => sc(20),
    }
}

#[test]
fn small_text_on_the_lit_row_is_readable_in_every_style() {
    use winrust_common::style::{MAC_LIGHT, PALS};
    let luminance = |c: u32| {
        let part = |shift: u32| {
            let v = ((c >> shift) & 255) as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(0) + 0.7152 * part(8) + 0.0722 * part(16)
    };
    for p in PALS.iter().chain([&MAC_LIGHT]) {
        let card = if luminance(p.bg) > 0.4 { rgb(255, 255, 255) } else { mix(p.bg, p.text, 0.06) };
        let hovered = mix(mix(card, p.accent, 0.2), p.text, 0.05); // as `paint_menu` draws the current row under the pointer
        let (a, b) = (luminance(lit_dim(p.dim, p.text)), luminance(hovered));
        let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(contrast >= 4.5, "{contrast:.2} with the accent {:06x}", p.accent);
    }
}
