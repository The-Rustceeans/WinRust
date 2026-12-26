//! rust-settings: the text prompt and the Wi-Fi dialogs.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

pub(super) unsafe fn close_prompt(hwnd: HWND) {
    unsafe {
        let ed = APP.with_borrow_mut(|a| {
            a.prompt = None;
            std::mem::take(&mut a.edit)
        });
        if ed != 0 {
            SetWindowTextW(ed as HWND, wide("").as_ptr());
            DestroyWindow(ed as HWND);
            SetFocus(hwnd);
        }
    }
}

/// Shows the prompt with an empty text field (hidden characters for a password).
pub(super) unsafe fn open_prompt(hwnd: HWND, pr: Prompt) {
    unsafe {
        close_prompt(hwnd);
        let key = matches!(pr, Prompt::Key(..) | Prompt::EapPass(..) | Prompt::HotPass);
        let limit = match pr {
            Prompt::Ssid => 32,
            Prompt::Proxy(_) => 300,
            Prompt::EapUser(_) => 64,
            Prompt::HotName => 32,
            Prompt::HotPass => 63,
            _ => 128,
        };
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.fonts[0]));
        let (_, e) = bar(rc.right, rc.bottom, dpi);
        let style = WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32 | if key { ES_PASSWORD as u32 } else { 0 };
        let ed = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), style, e.left, e.top, e.right - e.left, e.bottom - e.top, hwnd, null_mut(), GetModuleHandleW(null()), null());
        if ed.is_null() {
            return;
        }
        SendMessageW(ed, WM_SETFONT, font as usize, 0);
        SendMessageW(ed, EM_LIMITTEXT, limit, 0);
        SendMessageW(ed, EM_SETMARGINS, 3, (6 * dpi / 96 * 0x10001) as isize); // left and right
        if let Prompt::Dns(prefill) = &pr {
            if !prefill.is_empty() {
                SetWindowTextW(ed, wide(prefill).as_ptr());
                SendMessageW(ed, EM_SETSEL, 0, -1);
            }
        }
        EDIT_PROC.store(SetWindowLongPtrW(ed, GWLP_WNDPROC, edit_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        SetFocus(ed);
        APP.with_borrow_mut(|a| (a.prompt, a.edit, a.msg) = (Some(pr), ed as isize, None));
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The field's text; the buffer it passed through is wiped (it may be a password).
pub(super) unsafe fn edit_text(ed: isize) -> String {
    unsafe {
        let mut buf = vec![0u16; 320];
        let n = GetWindowTextW(ed as HWND, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        let s = String::from_utf16_lossy(&buf[..n]);
        buf.fill(0);
        s
    }
}

/// A connection was started: the bottom bar says so until its result comes (or 30 s pass).
pub(super) unsafe fn start_wait(hwnd: HWND, ssid: String, profile: String, new: bool) {
    unsafe {
        APP.with_borrow_mut(|a| {
            a.msg = Some(tf!("Подключение к «{}»…", "Connecting to \"{}\"…", ar: "جارٍ الاتصال بـ\"{}\"…", ja: "「{}」に接続中…", pt: "Conectando a \"{}\"…", zh: "正在连接“{}”…", es: "Conectando a «{}»…", de: "Verbindung mit „{}“ wird hergestellt …", fr: "Connexion à « {} »…", tr: "\"{}\" ağına bağlanılıyor…", tw: "正在連線至「{}”…", uk: "Підключення до «{}»…", it: "Connessione a \"{}\"…", ssid));
            a.connecting = Some((ssid, profile, new));
        });
        SetTimer(hwnd, 3, 30_000, None);
    }
}

/// A new network: saves its profile and connects, or shows why not.
pub(super) unsafe fn add_network(hwnd: HWND, n: &wifi::Net, sec: wifi::Sec, key: &str, hidden: bool) -> bool {
    unsafe {
        // a typed name can be one Windows already knows: saving would overwrite it, and a failure would delete it
        if let Some(guid) = hidden.then(|| wifi::saved(&n.ssid, Some(&n.iface))).flatten() {
            let text = tf!("Сеть «{}» уже сохранена.\n\nДа — заменить введённым паролем.\nНет — подключиться с сохранённым.", "\"{}\" is already saved.\n\nYes: replace it with the typed password.\nNo: connect with the saved one.", ar: "\"{}\" محفوظة بالفعل.\n\nنعم: استبدلها بكلمة المرور المكتوبة.\nلا: اتصل باستخدام المحفوظة.", ja: "「{}」は保存済みです。\n\nはい: 入力したパスワードに置き換えます。\nいいえ: 保存済みのもので接続します。", pt: "\"{}\" já está salva.\n\nSim: substituir pela senha digitada.\nNão: conectar com a salva.", zh: "“{}”已保存。\n\n是：用输入的密码替换。\n否：使用已保存的配置连接。", es: "«{}» ya está guardada.\n\nSí: reemplazarla con la contraseña escrita.\nNo: conectar con la guardada.", de: "„{}“ ist bereits gespeichert.\n\nJa: durch das eingegebene Kennwort ersetzen.\nNein: mit dem gespeicherten verbinden.", fr: "« {} » est déjà enregistré.\n\nOui : remplacer par le mot de passe saisi.\nNon : se connecter avec celui enregistré.", tr: "\"{}\" zaten kayıtlı.\n\nEvet: yazılan parolayla değiştir.\nHayır: kayıtlı olanla bağlan.", tw: "「{}」已儲存。\n\n是：以輸入的密碼取代。\n否：使用已儲存的設定連線。", uk: "Мережу «{}» уже збережено.\n\nТак — замінити введеним паролем.\nНі — підключитися зі збереженим.", it: "\"{}\" è già salvata.\n\nSì: sostituiscila con la password digitata.\nNo: connetti con quella salvata.", n.ssid);
            match MessageBoxW(hwnd, wide(&text).as_ptr(), wide("Wi-Fi").as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2) {
                IDYES => {}
                answer => {
                    close_prompt(hwnd);
                    if answer == IDNO && wifi::connect(&n.ssid, &guid) {
                        start_wait(hwnd, n.ssid.clone(), n.ssid.clone(), false);
                    }
                    return true;
                }
            }
        }
        match wifi::add_and_connect(&n.ssid, &n.raw, sec, key, hidden, Some(&n.iface)) {
            Ok(p) => {
                close_prompt(hwnd);
                start_wait(hwnd, n.ssid.clone(), p, true);
                true
            }
            Err(e) => {
                APP.with_borrow_mut(|a| a.msg = Some(e));
                false
            }
        }
    }
}

/// Enter in the prompt: the hidden network's name leads to its password; a password saves the network and connects.
pub(super) unsafe fn submit_prompt(hwnd: HWND) {
    unsafe {
        let ed = APP.with_borrow(|a| a.edit);
        let mut s = edit_text(ed);
        match APP.with_borrow_mut(|a| a.prompt.take()) {
            Some(Prompt::Ssid) if s.trim().is_empty() || s.len() > 32 => {
                APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::Ssid), Some(t!("Имя сети: от 1 до 32 байт", "Network name: 1 to 32 bytes", ar: "اسم الشبكة: من 1 إلى 32 بايت", ja: "ネットワーク名: 1 ～ 32 バイト", pt: "Nome da rede: de 1 a 32 bytes", zh: "网络名称：1 到 32 字节", es: "Nombre de red: de 1 a 32 bytes", de: "Netzwerkname: 1 bis 32 Byte", fr: "Nom du réseau : 1 à 32 octets", tr: "Ağ adı: 1-32 bayt", tw: "網路名稱：1 至 32 位元組", uk: "Назва мережі: від 1 до 32 байтів", it: "Nome della rete: da 1 a 32 byte").into())));
            }
            Some(Prompt::Ssid) => {
                let n = wifi::Net { raw: s.as_bytes().to_vec(), ssid: s.clone(), quality: 0, connected: false, profile: None, sec: Some(wifi::Sec::Wpa2 { tkip: false }), eap: None, iface: std::mem::zeroed() };
                open_prompt(hwnd, Prompt::Key(n, true));
            }
            Some(Prompt::Proxy(pac)) => {
                let v = s.trim().to_string();
                if if pac { ext::valid_pac(&v) } else { ext::valid_proxy(&v) } {
                    ext::set_proxy(pac, &v);
                    close_prompt(hwnd);
                    refresh_page(hwnd);
                } else {
                    APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::Proxy(pac)), Some(t!("Неверный адрес", "Not a valid address", ar: "عنوان غير صالح", ja: "無効なアドレスです", pt: "Endereço inválido", zh: "地址无效", es: "No es una dirección válida", de: "Keine gültige Adresse", fr: "Adresse non valide", tr: "Geçerli bir adres değil", tw: "位址無效", uk: "Неправильна адреса", it: "Indirizzo non valido").into())));
                }
            }
            Some(Prompt::HotName) if !hotspot::valid_ssid(&s) => {
                APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::HotName), Some(t!("Имя сети: от 1 до 32 байт", "Network name: 1 to 32 bytes", ar: "اسم الشبكة: من 1 إلى 32 بايت", ja: "ネットワーク名: 1 ～ 32 バイト", pt: "Nome da rede: de 1 a 32 bytes", zh: "网络名称：1 到 32 字节", es: "Nombre de red: de 1 a 32 bytes", de: "Netzwerkname: 1 bis 32 Byte", fr: "Nom du réseau : 1 à 32 octets", tr: "Ağ adı: 1-32 bayt", tw: "網路名稱：1 至 32 位元組", uk: "Назва мережі: від 1 до 32 байтів", it: "Nome della rete: da 1 a 32 byte").into())));
            }
            Some(Prompt::HotPass) if !hotspot::valid_pass(&s) => {
                APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::HotPass), Some(t!("Пароль: от 8 до 63 символов латиницей", "Password: 8 to 63 ASCII characters", ar: "كلمة المرور: من 8 إلى 63 حرفًا من ASCII", ja: "パスワード: ASCII 8 ～ 63 文字", pt: "Senha: de 8 a 63 caracteres ASCII", zh: "密码：8 到 63 个 ASCII 字符", es: "Contraseña: de 8 a 63 caracteres ASCII", de: "Kennwort: 8 bis 63 ASCII-Zeichen", fr: "Mot de passe : 8 à 63 caractères ASCII", tr: "Parola: 8-63 ASCII karakter", tw: "密碼：8 至 63 個 ASCII 字元", uk: "Пароль: від 8 до 63 символів латиницею", it: "Password: da 8 a 63 caratteri ASCII").into())));
                SendMessageW(ed as HWND, EM_SETSEL, 0, -1);
            }
            Some(Prompt::HotName) => {
                close_prompt(hwnd);
                hotspot::configure(Some(s.trim().to_string()), None, ping);
            }
            Some(Prompt::HotPass) => {
                close_prompt(hwnd);
                hotspot::configure(None, Some(s.clone()), ping);
            }
            Some(Prompt::EapUser(n)) if s.trim().is_empty() => APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::EapUser(n)), Some(t!("Введите имя пользователя", "Enter the user name", ja: "ユーザー名を入力してください", pt: "Digite o nome de usuário", zh: "输入用户名", es: "Escribe el nombre de usuario", de: "Benutzernamen eingeben", fr: "Saisissez le nom d’utilisateur", tr: "Kullanıcı adını girin", tw: "請輸入使用者名稱", uk: "Введіть ім'я користувача", ar: "أدخل اسم المستخدم", it: "Inserisci il nome utente").into()))),
            Some(Prompt::EapUser(n)) => open_prompt(hwnd, Prompt::EapPass(n, s.trim().to_string())),
            Some(Prompt::EapPass(n, user)) => match wifi::add_eap_and_connect(&n.ssid, &n.raw, n.eap.unwrap_or("WPA2"), &user, &s, false, Some(&n.iface)) {
                Ok(profile) => {
                    close_prompt(hwnd);
                    start_wait(hwnd, n.ssid.clone(), profile, true);
                }
                Err(e) => {
                    APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::EapPass(n, user)), Some(e)));
                    SendMessageW(ed as HWND, EM_SETSEL, 0, -1);
                }
            },
            Some(Prompt::Key(n, hidden)) => {
                let sec = if hidden && s.is_empty() { wifi::Sec::Open } else { n.sec.unwrap_or(wifi::Sec::Wpa2 { tkip: false }) };
                if !add_network(hwnd, &n, sec, &s, hidden) {
                    APP.with_borrow_mut(|a| a.prompt = Some(Prompt::Key(n, hidden)));
                    SendMessageW(ed as HWND, EM_SETSEL, 0, -1);
                }
            }
            Some(Prompt::NightSchedule) => match ext::submit_schedule(&s) { Ok(()) => { close_prompt(hwnd); refresh_page(hwnd); } Err(m) => APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::NightSchedule), Some(m))) },
            Some(Prompt::Dns(prefill)) => match net::dns::submit_custom(&s) {
                Ok(msg) => {
                    close_prompt(hwnd);
                    APP.with_borrow_mut(|a| a.msg = msg);
                }
                Err(m) => {
                    APP.with_borrow_mut(|a| (a.prompt, a.msg) = (Some(Prompt::Dns(prefill)), Some(m)));
                    SendMessageW(ed as HWND, EM_SETSEL, 0, -1);
                }
            },
            None => {}
        }
        s.as_bytes_mut().fill(0);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// A click on a Wi-Fi network.
pub(super) unsafe fn wifi_click(hwnd: HWND, n: wifi::Net) {
    unsafe {
        close_prompt(hwnd);
        match (&n.profile, n.sec) {
            _ if n.connected => APP.with_borrow_mut(|a| a.msg = Some(t!("Отключить или забыть: правая кнопка мыши", "Disconnect or forget: right click", ja: "切断または削除: 右クリック", pt: "Desconectar ou esquecer: botão direito", zh: "断开或忘记：右键", es: "Desconectar u olvidar: clic derecho", de: "Trennen oder entfernen: Rechtsklick", fr: "Déconnecter ou oublier : clic droit", tr: "Bağlantıyı kesmek veya unutmak için sağ tıklayın", tw: "中斷連線或忘記網路：按右鍵", uk: "Відключити або забути: права кнопка миші", ar: "لقطع الاتصال أو النسيان: انقر بزر الماوس الأيمن", it: "Disconnetti o dimentica: clic destro").into())),
            (Some(p), _) => {
                winrust_common::portal::clear();
                if wifi::connect(p, &n.iface) {
                    start_wait(hwnd, n.ssid.clone(), p.clone(), false);
                } else {
                    note(tf!("Не удалось подключиться к «{}»", "Could not connect to \"{}\"", ar: "تعذّر الاتصال بـ\"{}\"", ja: "「{}」に接続できませんでした", pt: "Não foi possível conectar a \"{}\"", zh: "无法连接到“{}”", es: "No se pudo conectar a «{}»", de: "Verbindung mit „{}“ nicht möglich", fr: "Impossible de se connecter à « {} »", tr: "\"{}\" ağına bağlanılamadı", tw: "無法連線至「{}」", uk: "Не вдалося підключитися до «{}»", it: "Impossibile connettersi a \"{}\"", n.ssid));
                }
            }
            (None, Some(s)) if !s.needs_key() => drop(add_network(hwnd, &n, s, "", false)),
            (None, Some(_)) => open_prompt(hwnd, Prompt::Key(n, false)),
            (None, None) if n.eap.is_some() => open_prompt(hwnd, Prompt::EapUser(n)),
            (None, None) => APP.with_borrow_mut(|a| a.msg = Some(t!("Эта сеть входит сертификатом: такие сети не поддерживаются", "This network signs in with a certificate: not supported", ar: "تسجّل هذه الشبكة الدخول بشهادة: غير مدعومة", ja: "このネットワークは証明書でサインインします: 非対応です", pt: "Esta rede entra com um certificado: sem suporte", zh: "此网络使用证书登录：不支持", es: "Esta red inicia sesión con un certificado: no compatible", de: "Dieses Netzwerk meldet sich mit einem Zertifikat an: nicht unterstützt", fr: "La connexion à ce réseau utilise un certificat : non pris en charge", tr: "Bu ağ sertifikayla oturum açıyor: desteklenmiyor", tw: "此網路使用憑證登入：不支援", uk: "Ця мережа входить за сертифікатом: такі мережі не підтримуються", it: "Questa rete richiede l'accesso con un certificato: non supportato").into())),
        }
        SetTimer(hwnd, 2, 1500, None); // look again soon: the list changes as the connection goes
    }
}

/// Right click on a saved network: disconnect / connect, forget.
pub(super) unsafe fn wifi_menu(hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let device = APP.with_borrow(|a| {
            (!a.home).then(|| row_at_scrolled(a, rc.right, x, y)).flatten().and_then(|i| match a.pages.get(a.page)?.rows.get(i)? {
                Row::Item(name, _, Cmd::BtDevice(id)) => Some((name.clone(), id.clone())),
                _ => None,
            })
        });
        if let Some((name, id)) = device {
            let connected = bt::state().paired.iter().any(|d| d.id == id && d.connected);
            let act_label = if connected {
                wide(t!("Отключить", "Disconnect", ar: "قطع الاتصال", ja: "切断", pt: "Desconectar", zh: "断开连接", es: "Desconectar", de: "Trennen", fr: "Déconnecter", tr: "Bağlantıyı kes", tw: "中斷連線", uk: "Відключити", it: "Disconnetti"))
            } else {
                wide(t!("Подключить", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Connecter", tr: "Bağlan", tw: "連線", uk: "Підключити", it: "Connetti"))
            };
            let remove = wide(t!("Удалить устройство", "Remove device", ar: "إزالة الجهاز", ja: "デバイスを削除", pt: "Remover dispositivo", zh: "删除设备", es: "Quitar dispositivo", de: "Gerät entfernen", fr: "Supprimer l’appareil", tr: "Cihazı kaldır", tw: "移除裝置", uk: "Видалити пристрій", it: "Rimuovi dispositivo"));
            let m = CreatePopupMenu();
            AppendMenuW(m, MF_STRING, 1, act_label.as_ptr());
            AppendMenuW(m, MF_STRING, 2, remove.as_ptr());
            let mut pt = POINT { x, y };
            ClientToScreen(hwnd, &mut pt);
            winrust_common::style::menus();
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
            DestroyMenu(m);
            match cmd {
                1 if connected => bt::disconnect(id, name, ping),
                1 => bt::connect(id, name, ping),
                2 => bt::unpair(id, ping),
                _ => {}
            }
            return;
        }
        let hit = APP.with_borrow(|a| {
            (!a.home).then(|| row_at_scrolled(a, rc.right, x, y)).flatten().and_then(|i| match a.pages.get(a.page)?.rows.get(i)? {
                Row::Wifi(n, _) if n.profile.is_some() => Some(n.clone()),
                _ => None,
            })
        });
        let Some(n) = hit else { return };
        let Some(profile) = n.profile.clone() else { return };
        let (on, off, forget) = (wide(t!("Подключить", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Connecter", tr: "Bağlan", tw: "連線", uk: "Підключити", it: "Connetti")), wide(t!("Отключить", "Disconnect", ar: "قطع الاتصال", ja: "切断", pt: "Desconectar", zh: "断开连接", es: "Desconectar", de: "Trennen", fr: "Déconnecter", tr: "Bağlantıyı kes", tw: "中斷連線", uk: "Відключити", it: "Disconnetti")), wide(t!("Забыть сеть", "Forget network", ar: "نسيان الشبكة", ja: "ネットワークを削除", pt: "Esquecer rede", zh: "忘记网络", es: "Olvidar red", de: "Netzwerk entfernen", fr: "Oublier le réseau", tr: "Ağı unut", tw: "忘記網路", uk: "Забути мережу", it: "Dimentica rete")));
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, 1, if n.connected { off.as_ptr() } else { on.as_ptr() });
        AppendMenuW(m, MF_STRING, 2, forget.as_ptr());
        let mut pt = POINT { x, y };
        ClientToScreen(hwnd, &mut pt);
        winrust_common::style::menus();
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(m);
        match cmd {
            1 if n.connected => { winrust_common::portal::clear(); let _ = wifi::disconnect(&n.iface); }
            1 => wifi_click(hwnd, n),
            2 => { winrust_common::portal::clear(); let _ = wifi::forget(&profile); }
            _ => return,
        }
        SetTimer(hwnd, 2, 1500, None);
        InvalidateRect(hwnd, null(), 0);
    }
}
