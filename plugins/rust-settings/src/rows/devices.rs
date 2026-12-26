//! Row builders for network, display, sound, power, and Bluetooth pages.

use super::pages::{drive_name, topbar_installed};
use super::*;

/// Lit bars (1..=4) for a WLAN signal quality (0..=100).
pub(crate) fn bars(q: u32) -> u32 {
    match q {
        0..=19 => 1,
        20..=44 => 2,
        45..=69 => 3,
        _ => 4,
    }
}

pub(crate) fn wifi_note(n: &wifi::Net) -> String {
    use wifi::Sec::*;
    match (n.connected, &n.profile, n.sec) {
        (true, ..) => t!("Подключено  ·  правый клик: отключить, забыть", "Connected  ·  right click: disconnect, forget", ar: "متصل  ·  النقر بزر الماوس الأيمن: قطع الاتصال، النسيان", ja: "接続済み  ·  右クリック: 切断、削除", pt: "Conectado  ·  botão direito: desconectar, esquecer", zh: "已连接  ·  右键：断开、忘记", es: "Conectado  ·  clic derecho: desconectar, olvidar", de: "Verbunden  ·  Rechtsklick: trennen, entfernen", fr: "Connecté  ·  clic droit\u{00a0}: déconnecter ou oublier", tr: "Bağlı · sağ tık: bağlantıyı kes, unut", tw: "已連線  ·  按右鍵：中斷連線、忘記網路", uk: "Підключено  ·  правий клік: відключити, забути", it: "Connesso  ·  clic destro: disconnetti, dimentica").into(),
        (_, Some(_), _) => t!("Сохранена", "Saved", ar: "محفوظة", ja: "保存済み", pt: "Salva", zh: "已保存", es: "Guardada", de: "Gespeichert", fr: "Enregistré", tr: "Kaydedildi", tw: "已儲存", uk: "Збережено", it: "Salvata").into(),
        (_, _, None) if n.eap.is_some() => t!("Корпоративная (802.1X)  ·  имя и пароль", "Enterprise (802.1X)  ·  user name and password", ar: "المؤسسة (802.1X)  ·  اسم المستخدم وكلمة المرور", ja: "エンタープライズ (802.1X)  ·  ユーザー名とパスワード", pt: "Empresarial (802.1X)  ·  nome de usuário e senha", zh: "企业级 (802.1X)  ·  用户名和密码", es: "Empresarial (802.1X)  ·  nombre de usuario y contraseña", de: "Unternehmen (802.1X)  ·  Benutzername und Kennwort", fr: "Entreprise (802.1X)  ·  nom d’utilisateur et mot de passe", tr: "Kurumsal (802.1X) · kullanıcı adı ve parola", tw: "企業版 (802.1X)  ·  使用者名稱與密碼", uk: "Корпоративна (802.1X)  ·  ім'я та пароль", it: "Aziendale (802.1X)  ·  nome utente e password").into(),
        (_, _, None) => t!("Корпоративная, сертификатом: не поддерживается", "Enterprise with certificates: not supported", ar: "شبكة المؤسسة بالشهادات: غير مدعومة", ja: "証明書を使うエンタープライズ: 非対応", pt: "Empresarial com certificados: sem suporte", zh: "证书认证的企业级网络：不支持", es: "Empresarial con certificados: no compatible", de: "Unternehmen mit Zertifikaten: nicht unterstützt", fr: "Entreprise avec certificats\u{00a0}: non pris en charge", tr: "Sertifikalı kurumsal ağ: desteklenmiyor", tw: "不支援使用憑證的企業網路", uk: "Корпоративна, із сертифікатом: не підтримується", it: "Aziendale con certificati: non supportato").into(),
        (_, _, Some(Open | Owe)) => t!("Открытая сеть", "Open network", ar: "شبكة مفتوحة", ja: "オープン ネットワーク", pt: "Rede aberta", zh: "开放网络", es: "Red abierta", de: "Offenes Netzwerk", fr: "Réseau ouvert", tr: "Açık ağ", tw: "開放式網路", uk: "Відкрита мережа", it: "Rete aperta").into(),
        (_, _, Some(s)) => {
            let kind = match s {
                Wep { .. } => "WEP",
                Wpa { .. } => "WPA",
                Wpa3 => "WPA3",
                _ => "WPA2",
            };
            tf!("Защищена  ·  {}", "Secured  ·  {}", ar: "مؤمّنة  ·  {}", ja: "セキュリティ保護あり  ·  {}", pt: "Protegida  ·  {}", zh: "已加密  ·  {}", es: "Protegida  ·  {}", de: "Gesichert  ·  {}", fr: "Sécurisé  ·  {}", tr: "Güvenli · {}", tw: "已加密  ·  {}", uk: "Захищена  ·  {}", it: "Protetta  ·  {}", kind)
        }
    }
}

pub(crate) fn wifi_offline(adapters: &[net::Adapter], networks: &[wifi::Net]) -> bool {
    networks.iter().any(|n| n.connected) && adapters.iter().any(|a| a.wifi && a.up && a.internet == Some(false))
}

fn portal_row() -> Row {
    Row::Item(
        t!("Требуется вход", "Sign in required", ar: "يلزم تسجيل الدخول", ja: "サインインが必要です", pt: "Login necessário", zh: "需要登录", cs: "Vyžaduje přihlášení", es: "Inicio de sesión requerido", de: "Anmeldung erforderlich", fr: "Connexion requise", tr: "Oturum açma gerekli", tw: "需要登入", ko: "로그인 필요", uk: "Потрібен вхід", it: "Accesso richiesto").into(),
        t!("Открыть страницу входа", "Open login page", ar: "فتح صفحة تسجيل الدخول", ja: "ログイン ページを開く", pt: "Abrir página de login", zh: "打开登录页面", cs: "Otevřít přihlašovací stránku", es: "Abrir página de inicio de sesión", de: "Anmeldeseite öffnen", fr: "Ouvrir la page de connexion", tr: "Giriş sayfasını aç", tw: "開啟登入頁面", ko: "로그인 페이지 열기", uk: "Відкрити сторінку входу", it: "Apri la pagina di accesso").into(),
        Cmd::Portal,
    )
}

fn push_wifi_rows(rows: &mut Vec<Row>, networks: Vec<wifi::Net>, has_portal: bool) {
    for n in networks.into_iter().take(12) {
        let connected = n.connected;
        let note = wifi_note(&n);
        rows.push(Row::Wifi(n, note));
        if connected && has_portal {
            rows.push(portal_row());
        }
    }
}

/// Adapters with their addresses, Wi-Fi on/off, the visible networks, then the system pages for VPN and proxy.
pub(crate) fn network_rows() -> Vec<Row> {
    let Some(data) = netdata::get() else {
        return vec![Row::Header(t!("Загрузка…", "Loading…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…", es: "Cargando…", de: "Wird geladen …", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…", ar: "جارٍ التحميل…", it: "Caricamento…").into())];
    };
    let portal = if wifi_offline(&data.adapters, &data.networks) { winrust_common::portal::current() } else { None };
    let mut rows = vec![];
    let adapters = data.adapters;
    if !adapters.is_empty() {
        rows.push(Row::Header(t!("Подключения", "Connections", ar: "الاتصالات", ja: "接続", pt: "Conexões", zh: "连接", es: "Conexiones", de: "Verbindungen", fr: "Connexions", tr: "Bağlantılar", tw: "連線", uk: "Підключення", it: "Connessioni").into()));
    }
    let multi_ad = adapters.len() > 1;
    let dns_hint = net::dns::selected_adapter_from(&adapters).map(|ad| net::dns::preset_hint(ad, !multi_ad));
    for a in adapters {
        let open = EXPANDED.with_borrow(|e| e.as_deref() == Some(a.name.as_str()));
        let details = if open { a.details() } else { vec![] };
        rows.push(Row::Adapter(a, open));
        rows.extend(details.into_iter().map(|(l, v)| Row::Info(l, v)));
    }
    if let Some(hint) = dns_hint {
        rows.push(Row::Header("DNS".into()));
        if multi_ad {
            rows.push(Row::Cycle(t!("Адаптер", "Adapter", ar: "المحوّل", ja: "アダプター", pt: "Adaptador", zh: "适配器", cs: "Adaptér", es: "Adaptador", de: "Adapter", fr: "Carte réseau", tr: "Bağdaştırıcı", tw: "介面卡", ko: "어댑터", uk: "Адаптер", it: "Scheda").into(), net::dns::adapter_text, Op::DnsAdapter));
        }
        let preset_row = Row::Cycle(t!("DNS-сервер", "DNS server", ar: "خادم DNS", ja: "DNS サーバー", pt: "Servidor DNS", zh: "DNS 服务器", cs: "Server DNS", es: "Servidor DNS", de: "DNS-Server", fr: "Serveur DNS", tr: "DNS sunucusu", tw: "DNS 伺服器", ko: "DNS 서버", uk: "DNS-сервер", it: "Server DNS").into(), net::dns::preset_text, Op::DnsPreset);
        rows.push(Row::Hint(Box::new(preset_row), hint));
        rows.push(Row::Cycle(t!("Адреса DNS", "DNS addresses", ar: "عناوين DNS", ja: "DNS アドレス", pt: "Endereços DNS", zh: "DNS 地址", cs: "Adresy DNS", es: "Direcciones DNS", de: "DNS-Adressen", fr: "Adresses DNS", tr: "DNS adresleri", tw: "DNS 位址", ko: "DNS 주소", uk: "Адреси DNS", it: "Indirizzi DNS").into(), net::dns::addresses_text, Op::DnsCustom));
    }
    let radio = data.radio;
    RADIO.set(radio);
    if let Some((_, hw)) = radio {
        rows.push(Row::Header("Wi-Fi".into()));
        let label = if hw { "Wi-Fi".into() } else { t!("Wi-Fi выключен кнопкой на устройстве", "Wi-Fi is off by the hardware switch", ar: "Wi-Fi متوقف بمفتاح الأجهزة", ja: "Wi-Fi がハードウェア スイッチでオフになっています", pt: "O Wi-Fi está desligado pela chave de hardware", zh: "Wi-Fi 已被硬件开关关闭", es: "El Wi-Fi está apagado con el interruptor físico", de: "Wi-Fi ist über den Hardwareschalter ausgeschaltet", fr: "Le Wi-Fi est désactivé par le commutateur matériel", tr: "Wi-Fi donanım anahtarıyla kapalı", tw: "Wi-Fi 已被硬體開關關閉", uk: "Wi-Fi вимкнено апаратним перемикачем на пристрої", it: "Il Wi-Fi è spento dall'interruttore hardware").into() };
        rows.push(Row::Switch(label, radio_on, Op::Radio));
        push_wifi_rows(&mut rows, data.networks, portal.is_some());
        if wifi::DENIED.load(std::sync::atomic::Ordering::Relaxed) {
            rows.push(Row::Info(t!("Список сетей скрыт Windows", "Windows hides the networks", ar: "يُخفي Windows الشبكات", ja: "Windows がネットワークを非表示にしています", pt: "O Windows oculta as redes", zh: "Windows 隐藏了网络列表", es: "Windows oculta las redes", de: "Windows blendet die Netzwerke aus", fr: "Windows masque les réseaux", tr: "Windows ağları gizliyor", tw: "Windows 已隱藏網路清單", uk: "Список мереж приховано Windows", it: "Windows nasconde le reti").into(), t!("включите геолокацию для приложений", "turn on location for desktop apps", ar: "تشغيل الموقع لتطبيقات سطح المكتب", ja: "アプリの位置情報を有効にしてください", pt: "ative a localização para aplicativos", zh: "请为桌面应用开启定位", es: "activa la ubicación para las aplicaciones de escritorio", de: "Standort für Desktop-Apps aktivieren", fr: "activez la localisation pour les applications de bureau", tr: "masaüstü uygulamaları için konumu aç", tw: "請為桌面應用程式開啟位置權限", uk: "увімкніть геолокацію для програм", it: "attiva la posizione per le app desktop").into()));
        }
        if radio.is_some_and(|r| r.0 && r.1) {
            rows.push(Row::Cycle(t!("Другая сеть…", "Other network…", ar: "شبكة أخرى…", ja: "その他のネットワーク…", pt: "Outra rede…", zh: "其他网络…", es: "Otra red…", de: "Anderes Netzwerk …", fr: "Autre réseau…", tr: "Diğer ağ…", tw: "其他網路…", uk: "Інша мережа…", it: "Altra rete…").into(), String::new, Op::Hidden));
        }
    }
    rows.push(Row::Header(t!("Мобильная точка доступа", "Mobile hotspot", ar: "نقطة اتصال محمولة", ja: "モバイル ホットスポット", pt: "Hotspot móvel", zh: "移动热点", es: "Punto de acceso móvil", de: "Mobiler Hotspot", fr: "Point d’accès mobile", tr: "Mobil erişim noktası", tw: "行動熱點", uk: "Мобільна точка доступу", it: "Hotspot mobile").into()));
    let hs = hotspot::state();
    let label = if hs.on.is_some() { t!("Раздавать интернет по Wi-Fi", "Share the internet over Wi-Fi", ar: "مشاركة الإنترنت عبر Wi-Fi", ja: "Wi-Fi でインターネットを共有", pt: "Compartilhar a internet por Wi-Fi", zh: "通过 Wi-Fi 共享网络", es: "Compartir internet por Wi-Fi", de: "Internet über Wi-Fi teilen", fr: "Partager la connexion Internet via le Wi-Fi", tr: "İnterneti Wi-Fi üzerinden paylaş", tw: "透過 Wi-Fi 分享網路", uk: "Роздавати інтернет через Wi-Fi", it: "Condividi Internet tramite Wi-Fi") } else { t!("Точка доступа: нет подключения к интернету для раздачи", "Hotspot: no internet connection to share", ar: "نقطة الاتصال: لا يوجد اتصال بالإنترنت لمشاركته", ja: "ホットスポット: 共有できるインターネット接続がありません", pt: "Hotspot: sem conexão com a internet para compartilhar", zh: "移动热点：没有可共享的互联网连接", es: "Punto de acceso: no hay conexión a internet para compartir", de: "Hotspot: keine Internetverbindung zum Teilen", fr: "Point d’accès\u{00a0}: aucune connexion Internet à partager", tr: "Erişim noktası: paylaşılacak internet bağlantısı yok", tw: "行動熱點：沒有可分享的網際網路連線", uk: "Точка доступу: немає підключення до інтернету для роздачі", it: "Hotspot: nessuna connessione a Internet da condividere") };
    rows.push(Row::Switch(label.into(), hot_on, Op::Hot));
    if hs.on.is_some() {
        rows.push(Row::Cycle(t!("Имя сети", "Network name", ar: "اسم الشبكة", ja: "ネットワーク名", pt: "Nome da rede", zh: "网络名称", es: "Nombre de red", de: "Netzwerkname", fr: "Nom du réseau", tr: "Ağ adı", tw: "網路名稱", uk: "Назва мережі", it: "Nome della rete").into(), hot_name, Op::HotName));
        rows.push(Row::Cycle(t!("Пароль сети", "Network password", ar: "كلمة مرور الشبكة", ja: "ネットワーク パスワード", pt: "Senha da rede", zh: "网络密码", es: "Contraseña de red", de: "Netzwerkkennwort", fr: "Mot de passe du réseau", tr: "Ağ parolası", tw: "網路密碼", uk: "Пароль мережі", it: "Password della rete").into(), hot_pass, Op::HotPass));
    }
    if !hs.note.is_empty() {
        rows.push(Row::Info(t!("Последняя ошибка", "Last error", ar: "آخر خطأ", ja: "最後のエラー", pt: "Último erro", zh: "上次错误", es: "Último error", de: "Letzter Fehler", fr: "Dernière erreur", tr: "Son hata", tw: "上次錯誤", uk: "Остання помилка", it: "Ultimo errore").into(), hs.note));
    }
    rows.push(Row::Header("VPN".into()));
    let vpns = data.vpns;
    if vpns.is_empty() {
        rows.push(Row::Info(t!("VPN-подключения", "VPN connections", ar: "اتصالات VPN", ja: "VPN 接続", pt: "Conexões VPN", zh: "VPN 连接", es: "Conexiones VPN", de: "VPN-Verbindungen", fr: "Connexions VPN", tr: "VPN bağlantıları", tw: "VPN 連線", uk: "VPN-підключення", it: "Connessioni VPN").into(), t!("не настроены", "none set up", ar: "لم يُعدّ أي شيء", ja: "未設定", pt: "nenhuma configurada", zh: "尚未设置", es: "ninguna configurada", de: "keine eingerichtet", fr: "aucune configuration", tr: "henüz ayarlanmamış", tw: "尚未設定", uk: "не налаштовано", it: "nessuna configurata").into()));
    }
    for v in vpns {
        let state = if v.on { t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", it: "Connesso") } else { t!("Отключено", "Disconnected", ar: "منقطع الاتصال", ja: "切断", pt: "Desconectado", zh: "已断开", es: "Desconectado", de: "Getrennt", fr: "Déconnecté", tr: "Bağlı değil", tw: "已中斷連線", uk: "Відключено", it: "Disconnesso") };
        rows.push(Row::Item(v.name.clone(), state.into(), Cmd::Vpn(v)));
    }
    rows.push(Row::Header(t!("Прокси-сервер", "Proxy", ar: "الوكيل", ja: "プロキシ", pt: "Proxy", zh: "代理", es: "Proxy", tw: "Proxy", uk: "Проксі-сервер", fr: "Proxy", de: "Proxy", tr: "Proxy", it: "Proxy").into()));
    rows.push(toggle_row(t!("Использовать прокси-сервер", "Use a proxy server", ar: "استخدام خادم وكيل", ja: "プロキシ サーバーを使う", pt: "Usar um servidor proxy", zh: "使用代理服务器", es: "Usar un servidor proxy", de: "Proxyserver verwenden", fr: "Utiliser un serveur proxy", tr: "Proxy sunucusu kullan", tw: "使用 Proxy 伺服器", uk: "Використовувати проксі-сервер", it: "Usa un server proxy"), ext::INET, "ProxyEnable", 1, 0));
    rows.push(Row::Cycle(t!("Адрес прокси-сервера", "Proxy address", ar: "عنوان الوكيل", ja: "プロキシ アドレス", pt: "Endereço do proxy", zh: "代理地址", es: "Dirección del proxy", de: "Proxyadresse", fr: "Adresse du proxy", tr: "Proxy adresi", tw: "Proxy 位址", uk: "Адреса проксі-сервера", it: "Indirizzo del proxy").into(), ext::proxy_text, Op::Proxy));
    rows.push(Row::Cycle(t!("Скрипт настройки (PAC)", "Setup script (PAC)", ar: "برنامج الإعداد النصي (PAC)", ja: "セットアップ スクリプト (PAC)", pt: "Script de configuração (PAC)", zh: "设置脚本 (PAC)", es: "Script de configuración (PAC)", de: "Konfigurationsskript (PAC)", fr: "Script de configuration (PAC)", tr: "Kurulum betiği (PAC)", tw: "設定指令碼 (PAC)", uk: "Скрипт налаштування (PAC)", it: "Script di configurazione (PAC)").into(), ext::pac_text, Op::Pac));
    rows
}

pub(crate) fn toggle_row(label: &str, key: &'static str, name: &'static str, on_when: u32, default: u32) -> Row {
    Row::Toggle { label: label.into(), key, name, on_when, default }
}

pub(crate) fn display_rows() -> Vec<Row> {
    // One read of the layout per refresh: each read enumerates every display device and its current mode.
    display_rows_for(display::layout().len())
}

/// The Display page for `monitors` attached displays.
pub(super) fn display_rows_for(monitors: usize) -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let multi = monitors > 1;
    let mut rows = vec![head(t!("Дисплеи", "Displays", ar: "الشاشات", ja: "ディスプレイ", pt: "Telas", zh: "显示器", es: "Pantallas", de: "Bildschirme", fr: "Écrans", tr: "Ekranlar", tw: "顯示器", ko: "디스플레이", uk: "Дисплеї", it: "Schermi"))];
    if multi {
        rows.extend((0..4).map(Row::Arrange));
    }
    rows.extend([
        Row::Cycle(t!("Дисплей", "Display", ar: "العرض", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Дисплей", it: "Schermo").into(), monitor_text, Op::Monitor),
        Row::Cycle(t!("Несколько экранов", "Multiple displays", ar: "شاشات متعددة", ja: "複数のディスプレイ", pt: "Várias telas", zh: "多显示器", es: "Varias pantallas", de: "Mehrere Bildschirme", fr: "Écrans multiples", tr: "Birden çok ekran", tw: "多個顯示器", ko: "다중 디스플레이", uk: "Кілька екранів", it: "Più schermi").into(), topo_text, Op::Topology),
        Row::Cycle(t!("Основной дисплей", "Main display", ar: "الشاشة الرئيسية", ja: "メイン ディスプレイ", pt: "Tela principal", zh: "主显示器", es: "Pantalla principal", de: "Hauptbildschirm", fr: "Écran principal", tr: "Ana ekran", tw: "主顯示器", ko: "기본 디스플레이", uk: "Основний дисплей", it: "Schermo principale").into(), primary_text, Op::Primary),
        head(t!("Выбранный дисплей", "Selected display", ar: "الشاشة المحددة", ja: "選択したディスプレイ", pt: "Tela selecionada", zh: "所选显示器", es: "Pantalla seleccionada", de: "Ausgewählter Bildschirm", fr: "Écran sélectionné", tr: "Seçili ekran", tw: "選取的顯示器", ko: "선택한 디스플레이", uk: "Вибраний дисплей", it: "Schermo selezionato")),
        Row::Cycle(t!("Разрешение", "Resolution", ar: "الدقة", ja: "解像度", pt: "Resolução", zh: "分辨率", es: "Resolución", de: "Auflösung", fr: "Résolution", tr: "Çözünürlük", tw: "解析度", ko: "해상도", uk: "Роздільна здатність", it: "Risoluzione").into(), res_text, Op::Res),
        Row::Cycle(t!("Частота обновления", "Refresh rate", ar: "معدل التحديث", ja: "リフレッシュ レート", pt: "Taxa de atualização", zh: "刷新率", es: "Frecuencia de actualización", de: "Bildwiederholrate", fr: "Fréquence de rafraîchissement", tr: "Yenileme hızı", tw: "重新整理率", ko: "새로 고침 빈도", uk: "Частота оновлення", it: "Frequenza di aggiornamento").into(), hz_text, Op::Hz),
        Row::Cycle(t!("Масштаб", "Scale", ar: "المقياس", ja: "拡大縮小", pt: "Escala", zh: "缩放", es: "Escala", de: "Skalierung", fr: "Échelle", tr: "Ölçek", tw: "縮放比例", ko: "배율", uk: "Масштаб", it: "Scala").into(), scale_text, Op::Scale),
        Row::Cycle(t!("Ориентация", "Orientation", ar: "الاتجاه", ja: "向き", pt: "Orientação", zh: "方向", es: "Orientación", de: "Ausrichtung", tr: "Yön", tw: "顯示方向", ko: "화면 방향", uk: "Орієнтація", fr: "Orientation", de: "Ausrichtung", tr: "Yönlendirme", it: "Orientamento").into(), orient_text, Op::Orient),
        Row::Switch(t!("HDR", "HDR", ar: "HDR", ja: "HDR", pt: "HDR", zh: "HDR", es: "HDR", tw: "HDR", uk: "HDR", fr: "HDR", de: "HDR", tr: "HDR", it: "HDR").into(), hdr_on, Op::Hdr),
    ]);
    if bright::level().is_some() {
        rows.push(Row::Slider(brightness_text().into(), Dial::Bright, None));
    }
    // the topbar's bar on a second display, or none there; the main display always keeps its own
    if multi && topbar_installed() {
        rows.push(Row::Switch(t!("Панель задач на этом дисплее", "Taskbar on this display", ar: "شريط المهام على هذه الشاشة", ja: "このディスプレイにタスクバーを表示", pt: "Barra de tarefas nesta tela", zh: "在此显示器上显示任务栏", es: "Barra de tareas en esta pantalla", de: "Taskleiste auf diesem Bildschirm", fr: "Barre des tâches sur cet écran", tr: "Bu ekranda görev çubuğu", tw: "在此顯示器上顯示工作列", ko: "이 디스플레이에 작업 표시줄 표시", uk: "Панель завдань на цьому дисплеї", it: "Barra su questo schermo").into(), bar_here_on, Op::BarHere));
    }
    rows.extend([
        head(t!("Цвет", "Colour", ar: "اللون", ja: "色", pt: "Cor", zh: "颜色", es: "Color", de: "Farbe", fr: "Couleur", tr: "Renk", tw: "色彩", ko: "색상", uk: "Колір", it: "Colore")),
        Row::Cycle(t!("Ночной свет", "Night light", ar: "الإضاءة الليلية", ja: "夜間モード", pt: "Luz noturna", zh: "夜间模式", es: "Luz nocturna", de: "Nachtlicht", fr: "Éclairage nocturne", tr: "Gece ışığı", tw: "夜間光線", ko: "야간 모드", uk: "Нічне світло", it: "Luce notturna").into(), ext::night_text, Op::Night),
        Row::Cycle(t!("Расписание ночного света", "Night light schedule", ar: "جدولة الإضاءة الليلية", ja: "夜間モードのスケジュール", pt: "Horário da luz noturna", zh: "夜间模式定时", cs: "Plán nočního světla", es: "Programación de la luz nocturna", de: "Nachtlicht-Zeitplan", fr: "Programmation de l’éclairage nocturne", tr: "Gece ışığı zamanlaması", tw: "夜間光線排程", ko: "야간 모드 일정", uk: "Розклад нічного світла", it: "Pianificazione della luce notturna").into(), ext::schedule_text, Op::NightSchedule),
    ]);
    rows
}

pub(crate) fn sound_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let mut rows = vec![
        head(t!("Вывод", "Output", ar: "الإخراج", ja: "出力", pt: "Saída", zh: "输出", es: "Salida", de: "Ausgabe", fr: "Sortie", tr: "Çıkış", tw: "輸出", ko: "출력", uk: "Вивід", it: "Output")),
        Row::Cycle(t!("Устройство вывода", "Output device", ar: "جهاز الإخراج", ja: "出力デバイス", pt: "Dispositivo de saída", zh: "输出设备", es: "Dispositivo de salida", de: "Ausgabegerät", fr: "Périphérique de sortie", tr: "Çıkış aygıtı", tw: "輸出裝置", ko: "출력 장치", uk: "Пристрій виводу", it: "Dispositivo di output").into(), out_dev_text, Op::OutDev),
        Row::Slider(t!("Громкость", "Volume", ar: "مستوى الصوت", ja: "音量", pt: "Volume", zh: "音量", es: "Volumen", de: "Lautstärke", tr: "Ses düzeyi", tw: "音量", ko: "볼륨", uk: "Гучність", fr: "Volume", de: "Lautstärke", tr: "Ses", it: "Volume").into(), Dial::Sound(audio::Src::Out), None),
        Row::Switch(t!("Без звука", "Mute", ar: "كتم الصوت", ja: "ミュート", pt: "Silenciar", zh: "静音", es: "Silenciar", de: "Stumm", fr: "Muet", tr: "Sessize al", tw: "靜音", ko: "음소거", uk: "Вимкнути звук", it: "Disattiva audio").into(), sound_muted, Op::Mute),
        head(t!("Ввод", "Input", ar: "الإدخال", ja: "入力", pt: "Entrada", zh: "输入", es: "Entrada", de: "Eingabe", fr: "Entrée", tr: "Giriş", tw: "輸入", ko: "입력", uk: "Введення", it: "Input")),
        Row::Cycle(t!("Устройство ввода", "Input device", ar: "جهاز الإدخال", ja: "入力デバイス", pt: "Dispositivo de entrada", zh: "输入设备", es: "Dispositivo de entrada", de: "Eingabegerät", fr: "Périphérique d’entrée", tr: "Giriş aygıtı", tw: "輸入裝置", ko: "입력 장치", uk: "Пристрій вводу", it: "Dispositivo di input").into(), in_dev_text, Op::InDev),
        Row::Slider(t!("Микрофон", "Microphone", ar: "الميكروفون", ja: "マイク", pt: "Microfone", zh: "麦克风", es: "Micrófono", de: "Mikrofon", tr: "Mikrofon", tw: "麥克風", ko: "마이크", uk: "Мікрофон", fr: "Microphone", de: "Mikrofon", tr: "Mikrofon", it: "Microfono").into(), Dial::Sound(audio::Src::Mic), None),
        Row::Switch(t!("Микрофон выключен", "Microphone muted", ar: "الميكروفون مكتوم", ja: "マイクをミュート中", pt: "Microfone silenciado", zh: "麦克风已静音", es: "Micrófono silenciado", de: "Mikrofon stummgeschaltet", fr: "Microphone coupé", tr: "Mikrofon sessizde", tw: "麥克風已靜音", ko: "마이크 음소거", uk: "Мікрофон вимкнено", it: "Microfono disattivato").into(), mic_muted, Op::MicMute),
        head(t!("Громкость приложений", "Volume per app", ar: "مستوى الصوت لكل تطبيق", ja: "アプリごとの音量", pt: "Volume por app", zh: "应用音量", es: "Volumen por aplicación", de: "Lautstärke pro App", fr: "Volume par application", tr: "Uygulama başına ses düzeyi", tw: "應用程式音量", ko: "앱별 볼륨", uk: "Гучність програм", it: "Volume per app")),
    ];
    audio::forget(); // read again: the timer asks before anything marked the values stale
    let apps = audio::apps();
    if apps.is_empty() {
        rows.push(Row::Info(t!("Приложения со звуком", "Apps with sound", ar: "التطبيقات ذات الصوت", ja: "音を出しているアプリ", pt: "Apps com som", zh: "正在发声的应用", es: "Aplicaciones con sonido", de: "Apps mit Ton", fr: "Applications avec du son", tr: "Ses kullanan uygulamalar", tw: "正在播放音效的應用程式", uk: "Програми зі звуком", it: "App con audio").into(), t!("сейчас нет", "none right now", ar: "لا شيء الآن", ja: "現在なし", pt: "nenhum no momento", zh: "当前没有", es: "ninguna por ahora", de: "derzeit keine", fr: "aucune pour le moment", tr: "şu anda yok", tw: "目前無項目", uk: "зараз немає", it: "nessuna al momento").into()));
    }
    for (pid, name, path) in apps {
        rows.push(Row::Slider(name, Dial::Sound(audio::Src::App(pid)), path.map(|p| (p, 0))));
        if audio::app_out::offered(pid) {
            rows.push(Row::Cycle(t!("Устройство вывода", "Output device", ja: "出力デバイス", pt: "Dispositivo de saída", zh: "输出设备", es: "Dispositivo de salida", de: "Ausgabegerät", fr: "Périphérique de sortie", tr: "Çıkış aygıtı", tw: "輸出裝置", ko: "출력 장치", uk: "Пристрій виводу", ar: "جهاز الإخراج", it: "Dispositivo di output").into(), String::new, Op::AppOut(pid)));
        }
    }
    rows
}

pub(crate) fn power_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    [
        vec![
            head(t!("Питание", "Power", ar: "الطاقة", ja: "電源", pt: "Energia", zh: "电源", es: "Energía", de: "Energie", fr: "Alimentation", tr: "Güç", tw: "電源", ko: "전원", uk: "Живлення", it: "Alimentazione")),
            Row::Cycle(t!("Батарея", "Battery", ar: "البطارية", ja: "バッテリー", pt: "Bateria", zh: "电池", es: "Batería", de: "Akku", fr: "Batterie", tr: "Pil", tw: "電池", ko: "배터리", uk: "Батарея", it: "Batteria").into(), power::battery_text, Op::Nop),
            Row::Cycle(t!("Схема питания", "Power plan", ar: "خطة الطاقة", ja: "電源プラン", pt: "Plano de energia", zh: "电源计划", es: "Plan de energía", de: "Energiesparplan", fr: "Mode de gestion de l’alimentation", tr: "Güç planı", tw: "電源計畫", ko: "전원 관리 옵션", uk: "Схема живлення", it: "Combinazione per il risparmio di energia").into(), power::plan_text, Op::Plan),
            Row::Cycle(t!("Режим питания", "Power mode", ar: "وضع الطاقة", ja: "電源モード", pt: "Modo de energia", zh: "电源模式", cs: "Režim napájení", es: "Modo de energía", de: "Energiemodus", fr: "Mode d’alimentation", tr: "Güç modu", tw: "電源模式", ko: "전원 모드", uk: "Режим живлення", it: "Modalità di risparmio energia").into(), power_mode::text, if power_mode::choosable() { Op::PowerMode } else { Op::Nop }),
            Row::Cycle(t!("Отключать экран через", "Turn screen off after", ar: "إيقاف تشغيل الشاشة بعد", ja: "ディスプレイの電源を切るまでの時間", pt: "Desligar a tela após", zh: "在此时间后关闭屏幕", es: "Apagar la pantalla después de", de: "Bildschirm ausschalten nach", fr: "Éteindre l’écran après", tr: "Ekranı şu süre sonra kapat", tw: "關閉螢幕時間", ko: "화면 끄기", uk: "Вимикати екран через", it: "Spegni lo schermo dopo").into(), screen_text, Op::Screen),
            Row::Cycle(t!("Переходить в сон через", "Sleep after", ar: "السكون بعد", ja: "スリープするまでの時間", pt: "Suspender após", zh: "在此时间后进入睡眠", es: "Suspender después de", de: "Energiesparmodus nach", fr: "Mise en veille après", tr: "Şu süre sonra uykuya geç", tw: "進入睡眠時間", ko: "절전 모드 전환", uk: "Переходити в сон через", it: "Sospendi dopo").into(), sleep_text, Op::Sleep),
        ],
        power::saver_at().map_or_else(Vec::new, |_| vec![
            Row::Cycle(t!("Включать экономию энергии при заряде", "Turn energy saver on at battery level", ar: "تشغيل موفّر الطاقة عند مستوى بطارية", ja: "省エネを自動的にオンにするバッテリー残量", pt: "Ativar a economia de energia com a bateria em", cs: "Zapnout spořič energie při úrovni baterie", es: "Activar el modo ahorro con la batería al", de: "Energiesparmodus einschalten bei Akkustand", tr: "Enerji tasarrufunu şu pil düzeyinde aç", tw: "電量低於此值時開啟省電模式", ko: "에너지 절약 모드를 켤 배터리 수준", zh: "电量低于此值时开启节能模式", fr: "Activer l’économiseur d’énergie à partir de", uk: "Вмикати енергозбереження за рівня заряду", it: "Attiva il risparmio energia a questo livello di batteria").into(), power::saver_text, Op::SaverAt),
        ]),
        power::lid_actions().map_or_else(Vec::new, |actions| vec![
            Row::Cycle(t!("Действие при закрытии крышки (от батареи)", "Lid close action (on battery)", ar: "إجراء إغلاق الغطاء (على البطارية)", ja: "カバーを閉じたときの動作（バッテリー使用時）", pt: "Ação ao fechar a tampa (na bateria)", cs: "Akce při zavření víka (na baterii)", es: "Acción al cerrar la tapa (con batería)", de: "Aktion beim Zuklappen (Akkubetrieb)", tr: "Kapak kapatma eylemi (pilde)", tw: "闔上蓋子時的動作（使用電池）", ko: "덮개를 닫을 때 수행할 작업(배터리 사용)", zh: "合上盖子时的操作（使用电池）", fr: "Action à la fermeture du capot (sur batterie)", uk: "Дія під час закриття кришки (від батареї)", it: "Azione alla chiusura del coperchio (a batteria)").into(), || power::lid_text(true), Op::Lid { battery: true, actions }),
            Row::Cycle(t!("Действие при закрытии крышки (от сети)", "Lid close action (plugged in)", ar: "إجراء إغلاق الغطاء (عند التوصيل بالكهرباء)", ja: "カバーを閉じたときの動作（電源接続時）", pt: "Ação ao fechar a tampa (na tomada)", cs: "Akce při zavření víka (při napájení ze sítě)", es: "Acción al cerrar la tapa (con corriente)", de: "Aktion beim Zuklappen (Netzbetrieb)", tr: "Kapak kapatma eylemi (prize takılı)", tw: "闔上蓋子時的動作（接通電源）", ko: "덮개를 닫을 때 수행할 작업(전원 연결)", zh: "合上盖子时的操作（接通电源）", fr: "Action à la fermeture du capot (sur secteur)", uk: "Дія під час закриття кришки (від мережі)", it: "Azione alla chiusura del coperchio (collegato alla corrente)").into(), || power::lid_text(false), Op::Lid { battery: false, actions }),
        ]),
        vec![
            head(t!("Хранилище", "Storage", ar: "التخزين", ja: "ストレージ", pt: "Armazenamento", zh: "存储", es: "Almacenamiento", de: "Speicher", fr: "Stockage", tr: "Depolama", tw: "儲存空間", uk: "Сховище", it: "Archiviazione")),
            toggle_row(t!("Контроль памяти (автоочистка)", "Storage Sense (auto cleanup)", ar: "مستشعر التخزين (التنظيف التلقائي)", ja: "ストレージ センサー (自動クリーンアップ)", pt: "Sensor de Armazenamento (limpeza automática)", zh: "存储感知（自动清理）", es: "Sensor de almacenamiento (limpieza automática)", de: "Speicheroptimierung (automatische Bereinigung)", fr: "Storage Sense (nettoyage automatique)", tr: "Akıllı Depolama (otomatik temizlik)", tw: "儲存空間感知器（自動清理）", uk: "Контроль пам'яті (автоочищення)", it: "Sensore memoria (pulizia automatica)"), STORAGE_SENSE, "01", 1, 0),
        ],
        power::drives()
            .into_iter()
            .map(|(l, free, total)| {
                // "Drive C: · Samsung SSD 990 PRO 2TB · SSD": the disk's model and type when Windows reports them
                let drive = drive_name(l);
                let label = match disk::text(l, total) {
                    Some(d) => format!("{drive} · {d}"),
                    None => drive,
                };
                Row::Info(label, tf!("{} свободно из {}", "{} free of {}", ar: "{} حرة من {}", ja: "{} 空き / {}", pt: "{} livres de {}", zh: "{} 可用，共 {}", es: "{} libres de {}", de: "{} frei von {}", fr: "{} libres sur {}", tr: "{} boş / {} toplam", tw: "可用 {}，共 {}", uk: "{} вільно з {}", it: "{} liberi su {}", power::size(free), power::size(total)))
            })
            .collect(),
        vec![
            head(t!("Очистка диска", "Disk cleanup", ar: "تنظيف القرص", ja: "ディスク クリーンアップ", pt: "Limpeza de disco", zh: "磁盘清理", es: "Limpieza de disco", de: "Datenträgerbereinigung", fr: "Nettoyage de disque", tr: "Disk temizleme", tw: "磁碟清理", uk: "Очищення диска", it: "Pulizia disco")),
            Row::Item(t!("Временные файлы (старше суток)", "Temporary files (older than a day)", ar: "الملفات المؤقتة (الأقدم من يوم)", ja: "一時ファイル (1 日以上前)", pt: "Arquivos temporários (com mais de um dia)", zh: "临时文件（超过一天）", es: "Archivos temporales (de más de un día)", de: "Temporäre Dateien (älter als ein Tag)", fr: "Fichiers temporaires (de plus d’un jour)", tr: "Geçici dosyalar (bir günden eski)", tw: "暫存檔案（超過一天）", uk: "Тимчасові файли (старші за добу)", it: "File temporanei (più vecchi di un giorno)").into(), ext::temp_text(), Cmd::CleanTemp),
            Row::Item(t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", it: "Cestino").into(), ext::bin_text(), Cmd::EmptyBin),
        ],
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(crate) fn bt_rows() -> Vec<Row> {
    let s = bt::state();
    let head = |x: &str| Row::Header(x.into());
    let label = if s.bt.is_some() { "Bluetooth".into() } else { t!("Bluetooth: адаптера нет", "Bluetooth: no adapter", ar: "Bluetooth: لا يوجد محوّل", ja: "Bluetooth: アダプターなし", pt: "Bluetooth: sem adaptador", zh: "蓝牙：没有适配器", es: "Bluetooth: no hay adaptador", de: "Bluetooth: kein Adapter", fr: "Bluetooth\u{00a0}: aucun adaptateur", tr: "Bluetooth: bağdaştırıcı yok", tw: "藍牙：找不到介面卡", uk: "Bluetooth: адаптера немає", it: "Bluetooth: nessuna scheda").into() };
    let mut rows = vec![head("Bluetooth"), Row::Switch(label, bt_on, Op::Bt), Row::Switch(t!("Режим «в самолёте»", "Airplane mode", ar: "وضع الطيران", ja: "機内モード", pt: "Modo avião", zh: "飞行模式", es: "Modo avión", de: "Flugzeugmodus", fr: "Mode avion", tr: "Uçak modu", tw: "飛航模式", uk: "Режим польоту", it: "Modalità aereo").into(), air_on, Op::Air)];
    if s.bt == Some(true) {
        rows.push(head(t!("Сопряжённые устройства", "Paired devices", ar: "الأجهزة المقترنة", ja: "ペアリング済みデバイス", pt: "Dispositivos pareados", zh: "已配对设备", es: "Dispositivos emparejados", de: "Gekoppelte Geräte", fr: "Appareils associés", tr: "Eşleştirilmiş aygıtlar", tw: "已配對裝置", uk: "Сполучені пристрої", it: "Dispositivi associati")));
        if s.paired.is_empty() {
            rows.push(Row::Info(t!("Устройства", "Devices", ar: "الأجهزة", ja: "デバイス", pt: "Dispositivos", zh: "设备", es: "Dispositivos", de: "Geräte", fr: "Appareils", tr: "Aygıtlar", tw: "裝置", uk: "Пристрої", it: "Dispositivi").into(), t!("нет", "none", ar: "لا شيء", ja: "なし", pt: "nenhum", zh: "无", es: "ninguno", de: "keine", fr: "aucun", tr: "yok", tw: "無", uk: "немає", it: "nessuno").into()));
        }
        for d in &s.paired {
            let st = if d.connected { t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", it: "Connesso") } else { t!("Сопряжено", "Paired", ar: "مقترن", ja: "ペアリング済み", pt: "Pareado", zh: "已配对", es: "Emparejado", de: "Gekoppelt", fr: "Associé", tr: "Eşleştirildi", tw: "已配對", uk: "Сполучено", it: "Associato") };
            rows.push(Row::Item(d.name.clone(), st.into(), Cmd::BtDevice(d.id.clone())));
        }
        rows.push(head(t!("Устройства поблизости", "Nearby devices", ar: "الأجهزة القريبة", ja: "近くのデバイス", pt: "Dispositivos próximos", zh: "附近的设备", es: "Dispositivos cercanos", de: "Geräte in der Nähe", fr: "Appareils à proximité", tr: "Yakındaki aygıtlar", tw: "附近的裝置", uk: "Пристрої поблизу", it: "Dispositivi nelle vicinanze")));
        rows.push(Row::Item(t!("Найти устройства", "Find devices", ar: "البحث عن الأجهزة", ja: "デバイスを検索", pt: "Procurar dispositivos", zh: "查找设备", es: "Buscar dispositivos", de: "Geräte suchen", fr: "Rechercher des appareils", tr: "Aygıtları bul", tw: "尋找裝置", uk: "Знайти пристрої", it: "Trova dispositivi").into(), if s.scanning { t!("поиск…", "searching…", ar: "جارٍ البحث…", ja: "検索中…", pt: "procurando…", zh: "正在搜索…", es: "buscando…", de: "Suche läuft …", fr: "recherche…", tr: "aranıyor…", tw: "正在搜尋…", uk: "пошук…", it: "ricerca…").into() } else { String::new() }, Cmd::BtScan));
        for d in s.nearby.iter().filter(|d| !s.paired.iter().any(|p| p.id == d.id)) {
            rows.push(Row::Item(d.name.clone(), t!("Сопрячь", "Pair", ar: "إقران", ja: "ペアリング", pt: "Parear", zh: "配对", es: "Emparejar", de: "Koppeln", fr: "Associer", tr: "Eşleştir", tw: "配對", uk: "Сполучити", it: "Associa").into(), Cmd::BtPair(d.id.clone())));
        }
        // Explorer's tray icon for this is gone without Explorer (#341)
        rows.push(head(t!("Передача файлов", "File transfer", ar: "نقل الملفات", ja: "ファイル転送", pt: "Transferência de arquivos", zh: "文件传输", es: "Transferencia de archivos", de: "Dateiübertragung", fr: "Transfert de fichiers", tr: "Dosya aktarımı", tw: "檔案傳輸", uk: "Передача файлів", it: "Trasferimento file")));
        rows.push(Row::Item(t!("Отправить файлы", "Send files", ar: "إرسال الملفات", ja: "ファイルを送信", pt: "Enviar arquivos", zh: "发送文件", es: "Enviar archivos", de: "Dateien senden", fr: "Envoyer des fichiers", tr: "Dosya gönder", tw: "傳送檔案", uk: "Надіслати файли", it: "Invia file").into(), String::new(), Cmd::BtFiles("-send")));
        rows.push(Row::Item(t!("Получить файлы", "Receive files", ar: "تلقّي الملفات", ja: "ファイルを受信", pt: "Receber arquivos", zh: "接收文件", es: "Recibir archivos", de: "Dateien empfangen", fr: "Recevoir des fichiers", tr: "Dosya al", tw: "接收檔案", uk: "Отримати файли", it: "Ricevi file").into(), String::new(), Cmd::BtFiles("-receive")));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(wifi: bool, up: bool, internet: Option<bool>) -> net::Adapter {
        net::Adapter {
            name: "Net".into(), desc: String::new(), guid: "{00000000-0000-0000-0000-000000000001}".into(),
            if_index: 1, ipv6_if_index: 1, wifi, up, speed: 0,
            ipv4: vec![], ipv6: vec![], gateway: vec![], dns: vec![], static_dns: vec![],
            mac: String::new(), traffic: (0, 0), dhcp: true, internet,
        }
    }

    fn wifi_net(connected: bool) -> wifi::Net {
        wifi::Net { ssid: "Campus".into(), raw: b"Campus".to_vec(), quality: 80, connected, profile: Some("Campus".into()), sec: Some(wifi::Sec::Open), eap: None, iface: windows_sys::core::GUID::from_u128(1) }
    }

    #[test]
    fn wifi_offline_requires_connected_wifi_adapter_without_internet() {
        assert!(wifi_offline(&[adapter(true, true, Some(false))], &[wifi_net(true)]));
        assert!(!wifi_offline(&[adapter(true, true, Some(true))], &[wifi_net(true)]));
        assert!(!wifi_offline(&[adapter(true, true, None)], &[wifi_net(true)]));
        assert!(!wifi_offline(&[adapter(true, false, Some(false))], &[wifi_net(true)]));
        assert!(!wifi_offline(&[adapter(false, true, Some(false))], &[wifi_net(true)]));
        assert!(!wifi_offline(&[adapter(true, true, Some(false))], &[wifi_net(false)]));
    }

    #[test]
    fn push_wifi_rows_places_portal_only_under_connected_network() {
        let mut with_portal = vec![];
        push_wifi_rows(&mut with_portal, vec![wifi_net(true), wifi_net(false)], true);
        assert_eq!(with_portal.len(), 3);
        assert!(matches!(with_portal[0], Row::Wifi(ref n, _) if n.connected));
        assert!(matches!(with_portal[1], Row::Item(_, _, Cmd::Portal)));
        assert!(matches!(with_portal[2], Row::Wifi(ref n, _) if !n.connected));

        let mut without_portal = vec![];
        push_wifi_rows(&mut without_portal, vec![wifi_net(true), wifi_net(false)], false);
        assert_eq!(without_portal.len(), 2);
        assert!(without_portal.iter().all(|r| !matches!(r, Row::Item(_, _, Cmd::Portal))));
    }
}
