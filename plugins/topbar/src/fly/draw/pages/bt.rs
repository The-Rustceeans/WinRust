#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

#[allow(clippy::too_many_arguments)]
pub(in crate::fly::draw) unsafe fn paint_bt(dc: HDC, k: Kind, w: i32, f_txt: HFONT, f_small: HFONT, f_glyph: HFONT, f_title: HFONT, f_semi: HFONT, f_gs: HFONT) {
    let card = card();
    let over = OVER.get();
    let hot = |a: Act| over == Some(a);
    let g = |a: Act, rc: RECT, from: u32, to: u32, rad: i32| glow(dc, rc.top * 4096 + rc.left + 1_000_000, hot(a), rc, from, to, rad);
    let on = BT_ON.get() == Some(true);
    let ready = BT_READY.get();
    let note = NOTE.with_borrow(|n| n.clone());
    let sub = if !note.is_empty() {
        Some((note, pal().dim))
    } else if !ready {
        None
    } else if !on {
        Some((t!("Выключен", "Turned off", ar: "متوقف", ja: "オフ", pt: "Desligado", zh: "已关闭", es: "Apagado", de: "Ausgeschaltet", fr: "Désactivé", tr: "Kapatıldı", tw: "已關閉", uk: "Вимкнено", it: "Disattivato").into(), pal().dim))
    } else {
        None
    };
    SelectObject(dc, f_title);
    match &sub {
        Some((s, c)) => {
            text(dc, "Bluetooth", r(18, 13, w - 100, 33), pal().text, DT_LEFT);
            SelectObject(dc, f_small);
            text(dc, s, r(18, 33, w - 100, 51), *c, DT_LEFT);
        }
        None => text(dc, "Bluetooth", r(18, 18, w - 100, 42), pal().text, DT_LEFT),
    }
    if on {
        let b = r(w - 96, 14, w - 64, 46);
        g(Act::BtScan, b, card, mix(card, pal().text, 0.1), sc(32));
        let since = now_ms().saturating_sub(BT_SCAN_SPIN.get());
        if since < 1500 {
            spinner(dc, b, pal().accent, (since % 900) as f32 * 0.4);
            BUSY.set(true);
        } else {
            SelectObject(dc, f_glyph);
            text(dc, "\u{E72C}", b, pal().text, DT_CENTER);
        }
    }
    let sw = r(w - 58, 18, w - 16, 42);
    let ts = ease(hv(1_500_001, on));
    let swh = sw.bottom - sw.top;
    fill(dc, sw, mix(mix(card, pal().text, 0.18), pal().accent, ts), swh);
    let kr = swh / 2 - sc(2);
    let kx = sw.left + swh / 2 + ((sw.right - sw.left - swh) as f32 * ts) as i32;
    let ky = (sw.top + sw.bottom) / 2;
    fill(dc, RECT { left: kx - kr, top: ky - kr, right: kx + kr, bottom: ky + kr }, rgb(255, 255, 255), 2 * kr);

    let rs = rects(k);
    let (rows, label, _) = bt_rows();
    let busy_state = BT_BUSY.with_borrow(|b| b.clone());
    let age = now_ms().saturating_sub(T0.get()) as f32;
    let now = now_ms();
    BT_DEVS.with_borrow(|devs| {
        if devs.is_empty() {
            SelectObject(dc, f_txt);
            let msg = if !ready {
                t!("Поиск устройств…", "Looking for devices…", ar: "جارٍ البحث عن الأجهزة…", ja: "デバイスを検索中…", pt: "Procurando dispositivos…", zh: "正在查找设备…", es: "Buscando dispositivos…", de: "Suche nach Geräten…", fr: "Recherche d’appareils…", tr: "Cihazlar aranıyor…", tw: "正在尋找裝置…", uk: "Пошук пристроїв…", it: "Ricerca di dispositivi…")
            } else if on {
                t!("Нет сопряжённых устройств", "No paired devices", ar: "لا توجد أجهزة مقترنة", ja: "ペアリング済みデバイスはありません", pt: "Nenhum dispositivo pareado", zh: "没有已配对的设备", es: "No hay dispositivos emparejados", de: "Keine gekoppelten Geräte", fr: "Aucun appareil associé", tr: "Eşleştirilmiş cihaz yok", tw: "沒有已配對的裝置", uk: "Немає з'єднаних пристроїв", it: "Nessun dispositivo associato")
            } else {
                t!("Включите Bluetooth, чтобы увидеть устройства", "Turn Bluetooth on to see devices", ar: "شغّل Bluetooth لرؤية الأجهزة", ja: "デバイスを表示するには Bluetooth をオンにしてください", pt: "Ative o Bluetooth para ver os dispositivos", zh: "开启 Bluetooth 以查看设备", es: "Activa el Bluetooth para ver los dispositivos", de: "Bluetooth einschalten, um Geräte zu sehen", fr: "Activez le Bluetooth pour voir les appareils", tr: "Cihazları görmek için Bluetooth'u aç", tw: "開啟藍牙以檢視裝置", uk: "Увімкніть Bluetooth, щоб побачити пристрої", it: "Attiva il Bluetooth per vedere i dispositivi")
            };
            text(dc, msg, r(18, 70, w - 18, 110), pal().dim, DT_LEFT);
        }
        if let Some(ly) = label {
            SelectObject(dc, f_small);
            text(dc, t!("Сопряжённые устройства", "Paired devices", ar: "الأجهزة المقترنة", ja: "ペアリング済みデバイス", pt: "Dispositivos pareados", zh: "已配对设备", es: "Dispositivos emparejados", de: "Gekoppelte Geräte", fr: "Appareils associés", tr: "Eşleştirilmiş cihazlar", tw: "已配對裝置", uk: "Сполучені пристрої", it: "Dispositivi associati"), r(20, ly + 2, w - 16, ly + 22), pal().dim, DT_LEFT);
        }
        let others: Vec<usize> = (0..devs.len()).filter(|&i| !devs[i].connected).collect();
        if let (Some(&a), Some(&b)) = (others.first(), others.last()) {
            surface(dc, r(12, rows[a].0, w - 12, rows[b].1), card, sc(14));
        }
        for (i, d) in devs.iter().enumerate() {
            let Some(&(rc, _)) = rs.iter().find(|(_, a)| *a == Act::BtDev(i)) else { continue };
            let t = ease(((age - 40.0 * i as f32) / 220.0).clamp(0.0, 1.0));
            if t < 1.0 {
                BUSY.set(true);
            }
            let ink = |c: u32| mix(card, c, t);
            let dev_busy = busy_state.as_ref().filter(|(id, _, _)| *id == d.id).map(|(_, want, _)| *want);
            if d.connected {
                surface(dc, rc, card, sc(14));
            } else if others.last() != Some(&i) {
                fill(dc, RECT { left: rc.left + sc(48), top: rc.bottom - 1, right: rc.right - sc(14), bottom: rc.bottom }, mix(card, pal().text, 0.08), 0);
            }
            let open = hot(Act::BtDev(i)) || (d.connected && hot(Act::BtOff(i)));
            g(Act::BtDev(i), RECT { left: rc.left + sc(4), top: rc.top + sc(4), right: rc.right - sc(4), bottom: rc.bottom - sc(4) }, card, mix(card, pal().text, 0.045), sc(10));
            let cy = (rc.top + rc.bottom) / 2;
            SelectObject(dc, f_glyph);
            let gc = if d.connected || dev_busy.is_some() { pal().accent } else { pal().text };
            text(dc, "\u{E702}", RECT { left: rc.left + sc(12), right: rc.left + sc(42), ..rc }, ink(gc), DT_CENTER);
            let (st_text, st_col) = match dev_busy {
                Some(true) => {
                    BUSY.set(true);
                    (format!("{}{}", t!("Подключение", "Connecting", ar: "جارٍ الاتصال", ja: "接続中", pt: "Conectando", zh: "正在连接", es: "Conectando", de: "Verbindung wird hergestellt", fr: "Connexion en cours", tr: "Bağlanıyor", tw: "正在連線", uk: "Підключення", it: "Connessione in corso"), &"...."[..(now / 400 % 4) as usize]), pal().accent)
                }
                Some(false) => {
                    BUSY.set(true);
                    (format!("{}{}", t!("Отключение", "Disconnecting", ar: "جارٍ قطع الاتصال", ja: "切断中", pt: "Desconectando", zh: "正在断开", es: "Desconectando", de: "Wird getrennt", fr: "Déconnexion en cours", tr: "Bağlantı kesiliyor", tw: "正在中斷連線", uk: "Відключення", it: "Disconnessione in corso"), &"...."[..(now / 400 % 4) as usize]), pal().dim)
                }
                None if d.connected => (t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", it: "Connesso").into(), pal().dim),
                None => (t!("Сопряжено", "Paired", ar: "مقترن", ja: "ペアリング済み", pt: "Pareado", zh: "已配对", es: "Emparejado", de: "Gekoppelt", fr: "Associé", tr: "Eşleştirildi", tw: "已配對", uk: "Сполучено", it: "Associato").into(), pal().dim),
            };
            let right = rc.right - sc(118);
            SelectObject(dc, if d.connected { f_semi } else { f_txt });
            text(dc, &d.name, RECT { left: rc.left + sc(48), top: cy - sc(19), right, bottom: cy + sc(1) }, ink(pal().text), DT_LEFT);
            SelectObject(dc, f_small);
            text(dc, &st_text, RECT { left: rc.left + sc(48), top: cy, right, bottom: cy + sc(18) }, ink(st_col), DT_LEFT);
            if dev_busy.is_some() {
                let (l, rr) = (rc.left + sc(48), rc.right - sc(16));
                let span = rr - l;
                let p = (now % 1300) as f32 / 1300.0;
                let a = l + ((span as f32) * (ease(p) * 1.3 - 0.3)) as i32;
                let b = a + span * 3 / 10;
                fill(dc, RECT { left: l, top: rc.bottom - sc(5), right: rr, bottom: rc.bottom - sc(3) }, mix(card, pal().accent, 0.18), sc(2));
                fill(dc, RECT { left: a.max(l), top: rc.bottom - sc(5), right: b.min(rr), bottom: rc.bottom - sc(3) }, pal().accent, sc(2));
            }
            if d.connected {
                if open && dev_busy.is_none() {
                    if let Some(&(ob, _)) = rs.iter().find(|(_, a)| *a == Act::BtOff(i)) {
                        g(Act::BtOff(i), ob, card, mix(card, BAD, 0.14), ob.bottom - ob.top);
                        SelectObject(dc, f_semi);
                        text(dc, t!("Отключиться", "Disconnect", ar: "قطع الاتصال", ja: "切断", pt: "Desconectar", zh: "断开连接", es: "Desconectar", de: "Trennen", fr: "Déconnecter", tr: "Bağlantıyı kes", tw: "中斷連線", uk: "Відключитися", it: "Disconnetti"), ob, if hot(Act::BtOff(i)) { BAD } else { pal().dim }, DT_CENTER);
                    }
                } else if dev_busy.is_none() {
                    SelectObject(dc, f_glyph);
                    text(dc, "\u{E73E}", RECT { left: rc.right - sc(44), right: rc.right - sc(14), ..rc }, ink(pal().accent), DT_CENTER);
                }
            } else if open && dev_busy.is_none() {
                SelectObject(dc, f_semi);
                text(dc, t!("Подключить", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Connecter", tr: "Bağlan", tw: "連線", uk: "Підключити", it: "Connetti"), RECT { left: rc.right - sc(130), right: rc.right - sc(16), ..rc }, pal().accent, DT_RIGHT);
            }
        }
    });
    if let Some(&(lr, la)) = rs.iter().find(|(_, a)| matches!(a, Act::Settings(_))) {
        g(la, lr, pal().bg, mix(pal().bg, pal().text, 0.05), sc(10));
        SelectObject(dc, f_txt);
        text(dc, t!("Параметры Bluetooth", "Bluetooth settings", ar: "إعدادات Bluetooth", ja: "Bluetooth 設定", pt: "Configurações de Bluetooth", zh: "蓝牙设置", es: "Configuración de Bluetooth", de: "Bluetooth-Einstellungen", fr: "Paramètres Bluetooth", tr: "Bluetooth ayarları", tw: "藍牙設定", uk: "Параметри Bluetooth", it: "Impostazioni Bluetooth"), RECT { left: lr.left + sc(8), ..lr }, pal().accent, DT_LEFT);
        SelectObject(dc, f_gs);
        text(dc, "\u{E76C}", RECT { left: lr.right - sc(34), ..lr }, pal().dim, DT_CENTER);
    }
}
