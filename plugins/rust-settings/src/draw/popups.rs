//! What floats over the page: the bar at the bottom and the open drop-down list.

use super::*;

/// The floating bar at the bottom: a display change to confirm, a prompt, or a message.
pub(super) unsafe fn paint_bar(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    unsafe {
        let p = |v: i32| v * a.dpi / 96;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let body = a.fonts[0];
        let (r, e) = bar(cw, ch, a.dpi);
        let rad = rd(14) * 2;
        if a.pending > 0 {
            shape(mem, r, winrust_common::style::pal().accent, rad); // the plain accent: white on it stays readable
            let msg = tf!("Оставить этот режим? Enter: оставить, Esc или {} с: вернуть", "Keep this mode? Enter keeps it, Esc or {} s goes back", ar: "الاحتفاظ بهذا الوضع؟ يحتفظ به Enter، ويعود Esc أو {} s", ja: "このモードを維持しますか? Enter で維持、Esc または {} 秒後に元に戻ります", pt: "Manter este modo? Enter mantém, Esc ou {} s volta ao anterior", zh: "保留此模式？按 Enter 保留，按 Esc 或 {} s 后还原", es: "¿Mantener este modo? Enter lo mantiene; Esc o {} s lo revierten", de: "Diesen Modus beibehalten? Enter behält ihn, Esc oder {} s kehrt zurück", fr: "Conserver ce mode ? Entrée pour le garder, Échap ou {} s pour revenir en arrière", tr: "Bu mod kalsın mı? Enter ile onayla; Esc veya {} sn sonra geri döner", tw: "要保留此模式嗎？按 Enter 保留，按 Esc 或等待 {} 秒後還原", uk: "Залишити цей режим? Enter: залишити, Esc або {} с: повернути", it: "Mantenere questa modalità? Invio la mantiene, Esc o {} s per tornare indietro", a.pending);
            text(mem, body, &msg, RECT { left: r.left + p(18), right: r.right - p(18), ..r }, rgb(255, 255, 255), DT_LEFT);
        } else if let Some(pr) = &a.prompt {
            shape(mem, r, t.sep, rad);
            shape(mem, inset(r, 1), t.card, rad);
            shape(mem, inset(e, -p(2)), t.accent, rd(8) * 2);
            shape(mem, e, t.bg, rd(6) * 2);
            let ask = match pr {
                Prompt::HotName => t!("Имя сети точки доступа (до 32 байт)", "Hotspot network name (up to 32 bytes)", ja: "ホットスポットのネットワーク名 (32 バイトまで)", pt: "Nome da rede do hotspot (até 32 bytes)", zh: "热点网络名称（最多 32 字节）", es: "Nombre de red del punto de acceso (hasta 32 bytes)", de: "Netzwerkname des Hotspots (bis zu 32 Byte)", fr: "Nom du réseau du point d’accès (32 octets maximum)", tr: "Erişim noktası ağ adı (en fazla 32 bayt)", tw: "熱點網路名稱（最多 32 位元組）", uk: "Назва мережі точки доступу (до 32 байтів)", ar: "اسم شبكة نقطة الاتصال (حتى 32 بايت)", it: "Nome della rete dell'hotspot (fino a 32 byte)").into(),
                Prompt::HotPass => t!("Новый пароль точки доступа (8–63 символа, латиница)", "New hotspot password (8–63 ASCII characters)", ja: "ホットスポットの新しいパスワード (ASCII 8 ～ 63 文字)", pt: "Nova senha do hotspot (8–63 caracteres ASCII)", zh: "新的热点密码（8–63 个 ASCII 字符）", es: "Nueva contraseña del punto de acceso (8–63 caracteres ASCII)", de: "Neues Hotspot-Kennwort (8–63 ASCII-Zeichen)", fr: "Nouveau mot de passe du point d’accès (8 à 63 caractères ASCII)", tr: "Yeni erişim noktası parolası (8-63 ASCII karakter)", tw: "新熱點密碼（8–63 個 ASCII 字元）", uk: "Новий пароль точки доступу (8–63 символи, латиниця)", ar: "كلمة مرور نقطة اتصال جديدة (8–63 حرف ASCII)", it: "Nuova password dell'hotspot (8–63 caratteri ASCII)").into(),
                Prompt::NightSchedule => t!("Ночной свет: время ЧЧ:ММ-ЧЧ:ММ (пусто: выкл.)", "Night light times: HH:MM-HH:MM (empty: off)", ja: "夜間モード: 時刻 HH:MM-HH:MM (空欄でオフ)", pt: "Luz noturna: horários HH:MM-HH:MM (vazio: desligado)", zh: "夜间模式：时间 HH:MM-HH:MM（留空：关闭）", cs: "Noční světlo: časy HH:MM-HH:MM (prázdné: vypnuto)", es: "Luz nocturna: horas HH:MM-HH:MM (vacío: desactivado)", de: "Nachtlicht: Zeiten HH:MM-HH:MM (leer: aus)", fr: "Éclairage nocturne : heures HH:MM-HH:MM (vide : désactivé)", tr: "Gece ışığı: saatler SS:DD-SS:DD (boş: kapalı)", tw: "夜間光線：時間 HH:MM-HH:MM（留空：關閉）", ko: "야간 모드: 시각 HH:MM-HH:MM (비움: 끔)", uk: "Нічне світло: час ГГ:ХХ-ГГ:ХХ (порожньо: вимк.)", ar: "أوقات الإضاءة الليلية: HH:MM-HH:MM (فارغ: إيقاف)", it: "Orari della luce notturna: HH:MM-HH:MM (vuoto: disattivata)").into(),
                Prompt::Ssid => t!("Имя скрытой сети", "Hidden network name", ja: "非表示のネットワーク名", pt: "Nome da rede oculta", zh: "隐藏网络名称", es: "Nombre de la red oculta", de: "Name des ausgeblendeten Netzwerks", fr: "Nom du réseau masqué", tr: "Gizli ağ adı", tw: "隱藏網路名稱", uk: "Назва прихованої мережі", ar: "اسم شبكة مخفي", it: "Nome della rete nascosta").into(),
                Prompt::Proxy(false) => t!("Прокси: адрес:порт (пусто: убрать)", "Proxy: host:port (empty: remove)", ja: "プロキシ: ホスト:ポート (空欄で削除)", pt: "Proxy: host:porta (vazio: remover)", zh: "代理：主机:端口（留空：移除）", es: "Proxy: host:puerto (vacío: quitar)", de: "Proxy: Host:Port (leer: entfernen)", fr: "Proxy : hôte :port (vide : supprimer)", tr: "Proxy: sunucu:port (boş bırak: kaldır)", tw: "Proxy：主機:連接埠（留空：移除）", uk: "Проксі: адреса:порт (порожньо: прибрати)", ar: "الوكيل: host:port (فارغ: إزالة)", it: "Proxy: host:porta (vuoto: rimuovi)").into(),
                Prompt::Proxy(true) => t!("Адрес скрипта PAC (пусто: убрать)", "PAC script address (empty: remove)", ja: "PAC スクリプトのアドレス (空欄で削除)", pt: "Endereço do script PAC (vazio: remover)", zh: "PAC 脚本地址（留空：移除）", es: "Dirección del script PAC (vacío: quitar)", de: "Adresse des PAC-Skripts (leer: entfernen)", fr: "Adresse du script PAC (vide : supprimer)", tr: "PAC betiği adresi (boş bırak: kaldır)", tw: "PAC 指令碼位址（留空：移除）", uk: "Адреса скрипту PAC (порожньо: прибрати)", ar: "عنوان برنامج PAC النصي (فارغ: إزالة)", it: "Indirizzo dello script PAC (vuoto: rimuovi)").into(),
                Prompt::Dns(_) => t!("DNS: основной, запасной (пусто: DHCP)", "DNS: primary, secondary (empty: DHCP)", ar: "DNS: الأساسي، الثانوي (فارغ: DHCP)", ja: "DNS: 優先、代替 (空欄: DHCP)", pt: "DNS: primário, secundário (vazio: DHCP)", zh: "DNS：首选、备用（留空：DHCP）", cs: "DNS: primární, sekundární (prázdné: DHCP)", es: "DNS: primario, secundario (vacío: DHCP)", de: "DNS: primär, sekundär (leer: DHCP)", fr: "DNS\u{00a0}: primaire, secondaire (vide\u{00a0}: DHCP)", tr: "DNS: birincil, ikincil (boş: DHCP)", tw: "DNS：主要、次要（留空：DHCP）", ko: "DNS: 기본, 보조 (비움: DHCP)", uk: "DNS: основний, запасний (порожньо: DHCP)", it: "DNS: primario, secondario (vuoto: DHCP)").into(),
                Prompt::EapUser(n) => tf!("Имя пользователя для «{}» (домен\\имя)", "User name for \"{}\" (domain\\name)", ja: "「{}」のユーザー名 (ドメイン\\名前)", pt: "Nome de usuário para \"{}\" (domínio\\nome)", zh: "“{}”的用户名（域\\用户名）", es: "Nombre de usuario para «{}» (dominio\\nombre)", de: "Benutzername für „{}“ (Domäne\\Name)", fr: "Nom d’utilisateur pour « {} » (domain\\name)", tr: "\"{}\" için kullanıcı adı (etki alanı\\ad)", tw: "「{}」的使用者名稱（網域\\名稱）", uk: "Ім'я користувача для «{}» (домен\\ім'я)", ar: "اسم المستخدم لـ\"{}\" (domain\\name)", it: "Nome utente per \"{}\" (dominio\\nome)", n.ssid),
                Prompt::EapPass(n, _) => tf!("Пароль «{}»", "Password for \"{}\"", ja: "「{}」のパスワード", pt: "Senha de \"{}\"", zh: "“{}”的密码", es: "Contraseña para «{}»", de: "Kennwort für „{}“", fr: "Mot de passe pour « {} »", tr: "\"{}\" için parola", tw: "「{}」的密碼", uk: "Пароль «{}»", ar: "كلمة المرور لـ\"{}\"", it: "Password per \"{}\"", n.ssid),
                Prompt::Key(n, true) => tf!("Пароль «{}» (пусто: открытая)", "Password for \"{}\" (empty: open)", ja: "「{}」のパスワード (空欄: オープン)", pt: "Senha de \"{}\" (vazio: aberta)", zh: "“{}”的密码（留空：开放网络）", es: "Contraseña para «{}» (vacía: red abierta)", de: "Kennwort für „{}“ (leer: offen)", fr: "Mot de passe pour « {} » (vide : réseau ouvert)", tr: "\"{}\" için parola (boş bırakın: açık ağ)", tw: "「{}」的密碼（留空：開放式網路）", uk: "Пароль «{}» (порожньо: відкрита)", ar: "كلمة المرور لـ\"{}\" (فارغ: مفتوحة)", it: "Password per \"{}\" (vuoto: aperta)", n.ssid),
                Prompt::Key(n, false) => tf!("Пароль «{}»", "Password for \"{}\"", ja: "「{}」のパスワード", pt: "Senha de \"{}\"", zh: "“{}”的密码", es: "Contraseña para «{}»", de: "Kennwort für „{}“", fr: "Mot de passe pour « {} »", tr: "\"{}\" için parola", tw: "「{}」的密碼", uk: "Пароль «{}»", ar: "كلمة المرور لـ\"{}\"", it: "Password per \"{}\"", n.ssid),
            };
            let label = a.msg.clone().unwrap_or(ask);
            text(mem, body, &label, RECT { left: r.left + p(18), right: e.left - p(14), ..r }, if a.msg.is_some() { winrust_common::style::BAD } else { t.fg }, DT_LEFT);
        } else if let Some(m) = &a.msg {
            shape(mem, r, t.sep, rad);
            shape(mem, inset(r, 1), t.card, rad);
            let dot = p(8);
            let cy = (r.top + r.bottom) / 2;
            shape(mem, RECT { left: r.left + p(18), top: cy - dot / 2, right: r.left + p(18) + dot, bottom: cy + dot / 2 }, if a.connecting.is_some() { t.accent } else { t.dim }, rd(dot));
            text(mem, body, m, RECT { left: r.left + p(36), right: r.right - p(18), ..r }, t.fg, DT_LEFT);
        }
    }
}

/// The open drop-down list: unfolds away from its row, items fade in, the current value has a check mark.
pub(super) unsafe fn paint_pick(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    unsafe {
        let p = |v: i32| v * a.dpi / 96;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        if let (Some((pr, n, down)), Some(pk)) = (pick_geom(a, cw, ch), a.pick.as_ref()) {
            let k = if winrust_common::motion::enabled() {
                let k = (pk.t0.elapsed().as_secs_f32() / 0.18).min(1.0);
                k * k * (3.0 - 2.0 * k)
            } else {
                1.0 // animation effects off: the list is open whole from its first frame
            };
            let hh = ((pr.bottom - pr.top) as f32 * (0.35 + 0.65 * k)) as i32;
            let r = if down { RECT { bottom: pr.top + hh, ..pr } } else { RECT { top: pr.bottom - hh, ..pr } };
            let rad = rd(12) * 2;
            glass::with_canvas(mem, |g| {
                for n in [5, 3, 1] {
                    // a soft shadow, a little lower than the list
                    let s = inset(r, -p(n));
                    glass::fill_rounded_on(g, RECT { top: s.top + p(3), bottom: s.bottom + p(3), ..s }, 0, if t.light { 0.05 } else { 0.13 }, if t.square { 0 } else { rad + 2 * p(n) });
                }
            });
            shape(mem, r, t.sep, rad);
            shape(mem, inset(r, 1), t.card, rad);
            let saved = SaveDC(mem);
            IntersectClipRect(mem, r.left, r.top + p(2), r.right, r.bottom - p(2));
            let off = if down { 0 } else { r.top - pr.top }; // unfolding upward: the items ride with the top edge
            let mut ink = Ink::new(RECT { top: r.top + p(2), bottom: r.bottom - p(2), ..r }, 1.0);
            for j in 0..n {
                let idx = pk.top + j;
                let ir = RECT { left: pr.left + p(6), top: pr.top + off + p(6 + PICK_ROW * j as i32), right: pr.right - p(6), bottom: pr.top + off + p(6 + PICK_ROW * (j as i32 + 1)) };
                let tone = |c: u32| mix(t.card, c, k);
                if pk.hover == Some(idx) {
                    shape(mem, ir, tone(t.hover), rd(8) * 2);
                }
                let sel = pk.cur == Some(idx);
                ink.body(14.5, &pk.items[idx], RECT { left: ir.left + p(12), right: ir.right - p(36), ..ir }, tone(if sel { t.accent } else { t.fg }), DT_LEFT);
                if sel {
                    ink.icon(13.0, "\u{E73E}", RECT { right: ir.right - p(12), ..ir }, tone(t.accent), DT_RIGHT);
                }
            }
            // a thin scroll thumb when not everything fits
            let total = pk.items.len();
            if total > n {
                let (th, tt) = (r.bottom - r.top - p(16), r.top + p(8));
                let (a0, a1) = (tt + th * pk.top as i32 / total as i32, tt + th * (pk.top + n) as i32 / total as i32);
                shape(mem, RECT { left: r.right - p(6), top: a0, right: r.right - p(3), bottom: a1 }, mix(t.card, t.dim, 0.6 * k), rd(3) * 2);
            }
            RestoreDC(mem, saved);
            ink.flush(mem, r, a);
        }
    }
}
