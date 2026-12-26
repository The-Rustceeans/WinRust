//! Security sub-page row builders (Threats, Firewall, App & Browser, Device, History).

use super::defender::{def_snapshot, read_defender, read_threats};
use super::ops::{hvci_needs_restart, is_admin};
use super::status::{
    cfa_on, edge_pua_on, edge_smartscreen_on, fw_domain, fw_private, fw_public, health, hvci_on,
    hvci_running, pua_on, smartscreen_on, tpm,
};
use super::*;
use std::sync::atomic::Ordering::SeqCst;

// ---------- Sub-page rows ----------

pub(crate) fn on_label(x: bool) -> String {
    if x {
        t!("Вкл.", "On", ar: "مفعّل", ja: "オン", pt: "Ativado", zh: "开", es: "Activado", de: "Ein", fr: "Activé", tr: "Açık", tw: "開啟", ko: "켜짐", uk: "Увімк.", pl: "Wł.")
    } else {
        t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desativado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", ko: "꺼짐", uk: "Вимк.", pl: "Wył.")
    }.into()
}

pub(crate) fn rows() -> Vec<Row> {
    let def_opt = def_snapshot();
    if def_opt.is_none() {
        read_defender();
    }
    let def = def_opt.unwrap_or_default();
    let open_win = t!("В Безопасности Windows", "In Windows Security", ar: "في أمان Windows", ja: "Windows セキュリティで", pt: "No Segurança do Windows", zh: "在 Windows 安全中心", es: "En Seguridad de Windows", de: "In Windows-Sicherheit", fr: "Dans Sécurité Windows", tr: "Windows Güvenliği'nde", tw: "在 Windows 安全性中", ko: "Windows 보안에서", uk: "У Безпеці Windows", pl: "W Zabezpieczeniach systemu Windows");
    let unknown = t!("Неизвестно", "Unknown", ar: "غير معروف", ja: "不明", pt: "Desconhecido", zh: "未知", es: "Desconocido", de: "Unbekannt", fr: "Inconnu", tr: "Bilinmiyor", tw: "未知", ko: "알 수 없음", uk: "Невідомо", pl: "Nieznany");

    match VIEW.get() {
        SecView::Home => vec![],
        SecView::Threats => {
            let realtime_off = sys::dword(HKEY_LOCAL_MACHINE, &format!(r"{DEFENDER}\Real-Time Protection"), "DisableRealtimeMonitoring") == Some(1);
            let version = def.version.clone()
                .or_else(|| sys::string(HKEY_LOCAL_MACHINE, &format!(r"{DEFENDER}\Signature Updates"), "AVSignatureVersion"))
                .unwrap_or_else(|| unknown.into());
            let busy = |idle: &str| if BUSY.load(SeqCst) { t!("Выполняется…", "Working…", ar: "جارٍ العمل…", ja: "実行中…", pt: "Em andamento…", zh: "正在进行…", es: "En curso…", de: "Läuft …", fr: "En cours…", tr: "Sürüyor…", tw: "進行中…", ko: "진행 중…", uk: "Виконується…", pl: "Przetwarzanie…").to_string() } else { idle.to_string() };
            let tamper_tag = t!("Защита от подделки", "Tamper Protection", ar: "الحماية من العبث", ja: "改ざん防止", pt: "Proteção contra violação", zh: "篡改防护", es: "Protección contra alteraciones", de: "Manipulationsschutz", fr: "Protection contre les falsifications", tr: "Kurcalama koruması", tw: "竄改防護", ko: "변조 방지", uk: "Захист від підробки", pl: "Ochrona przed naruszeniami");
            let mp_val = |v: Option<bool>| match (v, def.tamper) {
                (Some(x), true) => format!("{}  ·  {tamper_tag}", on_label(x)),
                (Some(x), false) => on_label(x),
                (None, _) => unknown.into(),
            };
            let maps_val = match (def.maps, def.tamper) {
                (Some(0), true) => format!("{}  ·  {tamper_tag}", on_label(false)),
                (Some(0), false) => on_label(false),
                (Some(_), true) => format!("{}  ·  {tamper_tag}", on_label(true)),
                (Some(1), false) => t!("Базовая", "Basic", ar: "أساسي", ja: "基本", pt: "Básica", zh: "基本", es: "Básica", de: "Einfach", fr: "De base", tr: "Temel", tw: "基本", ko: "기본", uk: "Базова", pl: "Podstawowy").into(),
                (Some(_), false) => t!("Расширенная", "Advanced", ar: "متقدم", ja: "詳細", pt: "Avançada", zh: "高级", es: "Avanzada", de: "Erweitert", fr: "Avancée", tr: "Gelişmiş", tw: "進階", ko: "고급", uk: "Розширена", pl: "Zaawansowany").into(),
                (None, _) => unknown.into(),
            };
            let samples_val = match (def.samples, def.tamper) {
                (Some(2), true) => format!("{}  ·  {tamper_tag}", on_label(false)),
                (Some(2), false) => on_label(false),
                (Some(0), false) => t!("Всегда спрашивать", "Always prompt", ar: "المطالبة دائمًا", ja: "常に確認", pt: "Sempre perguntar", zh: "始终提示", es: "Preguntar siempre", de: "Immer fragen", fr: "Toujours demander", tr: "Her zaman sor", tw: "一律提示", ko: "항상 묻기", uk: "Завжди питати", pl: "Zawsze pytaj").into(),
                (Some(_), true) => format!("{}  ·  {tamper_tag}", on_label(true)),
                (Some(_), false) => on_label(true),
                (None, _) => unknown.into(),
            };
            let rt_val = if def.available { mp_val(def.realtime) } else { on_label(!realtime_off) };
            let mut rows = vec![
                Row::Header(t!("Защита", "Protection", ar: "الحماية", ja: "保護", pt: "Proteção", zh: "保护", es: "Protección", de: "Schutz", fr: "Protection", tr: "Koruma", tw: "保護", ko: "보호", uk: "Захист", pl: "Ochrona").into()),
                Row::Info(t!("Антивирус", "Antivirus", ar: "برنامج مكافحة الفيروسات", ja: "ウイルス対策", pt: "Antivírus", zh: "防病毒", es: "Antivirus", de: "Virenschutz", fr: "Antivirus", tr: "Virüsten koruma", tw: "防毒", ko: "바이러스 백신", uk: "Антивірус", pl: "Program antywirusowy").into(), health(4)),
                Row::Info(t!("Версия вирусных баз", "Virus definitions", ar: "تعريفات الفيروسات", ja: "ウイルス定義", pt: "Definições de vírus", zh: "病毒定义版本", es: "Definiciones de virus", de: "Virendefinitionen", fr: "Définitions de virus", tr: "Virüs tanımları", tw: "病毒定義", ko: "바이러스 정의", uk: "Вірусні бази", pl: "Definicje wirusów").into(), version),
                Row::Item(t!("Защита от подделки", "Tamper Protection", ar: "الحماية من العبث", ja: "改ざん防止", pt: "Proteção contra violação", zh: "篡改防护", es: "Protección contra alteraciones", de: "Manipulationsschutz", fr: "Protection contre les falsifications", tr: "Kurcalama koruması", tw: "竄改防護", ko: "변조 방지", uk: "Захист від підробки", pl: "Ochrona przed naruszeniami").into(), if def.available { format!("{}  ·  {open_win}", on_label(def.tamper)) } else { open_win.into() }, Cmd::DefenderUri("windowsdefender://threatsettings/")),
                Row::Item(t!("Защита в реальном времени", "Real-time protection", ar: "الحماية في الوقت الحقيقي", ja: "リアルタイム保護", pt: "Proteção em tempo real", zh: "实时保护", es: "Protección en tiempo real", de: "Echtzeitschutz", fr: "Protection en temps réel", tr: "Gerçek zamanlı koruma", tw: "即時保護", ko: "실시간 보호", uk: "Захист у реальному часі", pl: "Ochrona w czasie rzeczywistym").into(), rt_val, Cmd::SecToggle("realtime")),
                Row::Item(t!("Облачная защита", "Cloud-delivered protection", ar: "الحماية الموفّرة عبر السحابة", ja: "クラウド提供の保護", pt: "Proteção fornecida pela nuvem", zh: "云提供的保护", es: "Protección en la nube", de: "Cloudbasierter Schutz", fr: "Protection dans le cloud", tr: "Bulut tabanlı koruma", tw: "雲端提供的保護", ko: "클라우드 전송 보호", uk: "Хмарний захист", pl: "Ochrona dostarczana z chmury").into(), maps_val, Cmd::SecToggle("maps")),
                Row::Item(t!("Автоматическая отправка образцов", "Automatic sample submission", ar: "إرسال العينات تلقائيًا", ja: "サンプルの自動送信", pt: "Envio automático de amostras", zh: "自动提交样本", es: "Envío automático de muestras", de: "Automatische Übermittlung von Beispielen", fr: "Envoi automatique d’échantillons", tr: "Otomatik örnek gönderimi", tw: "自動提交範例", ko: "자동 샘플 전송", uk: "Автоматичне надсилання зразків", pl: "Automatyczne przesyłanie próbek").into(), samples_val, Cmd::SecToggle("samples")),
                Row::Item(t!("Мониторинг поведения", "Behavior monitoring", ar: "مراقبة السلوك", ja: "動作監視", pt: "Monitoramento de comportamento", zh: "行为监控", es: "Supervisión de comportamiento", de: "Verhaltensüberwachung", fr: "Surveillance comportementale", tr: "Davranış izleme", tw: "行為監視", ko: "동작 모니터링", uk: "Моніторинг поведінки", pl: "Monitorowanie zachowania").into(), mp_val(def.behavior), Cmd::SecToggle("behavior")),
                Row::Item(t!("Проверка загружаемых файлов", "Scan downloaded files (IOAV)", ar: "فحص الملفات التي تم تنزيلها (IOAV)", ja: "ダウンロード ファイルのスキャン", pt: "Verificar arquivos baixados", zh: "扫描下载的文件", es: "Examinar archivos descargados", de: "Downloads prüfen (IOAV)", fr: "Analyser les fichiers téléchargés", tr: "İndirilen dosyaları tara", tw: "掃描下載的檔案", ko: "다운로드한 파일 검사", uk: "Перевірка завантажуваних файлів", pl: "Skanuj pobrane pliki (IOAV)").into(), mp_val(def.ioav), Cmd::SecToggle("ioav")),
                Row::Item(t!("Проверка скриптов", "Script scanning", ar: "فحص البرامج النصية", ja: "スクリプトのスキャン", pt: "Verificação de scripts", zh: "脚本扫描", es: "Análisis de scripts", de: "Skriptprüfung", fr: "Analyse des scripts", tr: "Betik taraması", tw: "指令碼掃描", ko: "스크립트 검사", uk: "Перевірка скриптів", pl: "Skanowanie skryptów").into(), mp_val(def.script), Cmd::SecToggle("script")),

                Row::Header(t!("Действия", "Actions", ar: "الإجراءات", ja: "操作", pt: "Ações", zh: "操作", es: "Acciones", de: "Aktionen", fr: "Actions", tr: "İşlemler", tw: "動作", ko: "작업", uk: "Дії", pl: "Działania").into()),
                Row::Item(t!("Быстрая проверка", "Quick scan", ar: "فحص سريع", ja: "クイック スキャン", pt: "Verificação rápida", zh: "快速扫描", es: "Examen rápido", de: "Schnellüberprüfung", fr: "Analyse rapide", tr: "Hızlı tarama", tw: "快速掃描", ko: "빠른 검사", uk: "Швидка перевірка", pl: "Szybkie skanowanie").into(), busy(""), Cmd::Defender(&["-Scan", "-ScanType", "1"])),
                Row::Item(t!("Полная проверка", "Full scan", ar: "فحص كامل", ja: "フル スキャン", pt: "Verificação completa", zh: "全面扫描", es: "Examen completo", de: "Vollständige Überprüfung", fr: "Analyse complète", tr: "Tam tarama", tw: "完整掃描", ko: "전체 검사", uk: "Повна перевірка", pl: "Pełne skanowanie").into(), busy(t!("Может идти часами", "Can take hours", ar: "قد يستغرق ساعات", ja: "数時間かかることがあります", pt: "Pode levar horas", zh: "可能需要数小时", es: "Puede tardar horas", de: "Kann Stunden dauern", fr: "Peut durer des heures", tr: "Saatler sürebilir", tw: "可能需要數小時", ko: "몇 시간이 걸릴 수 있음", uk: "Може тривати годинами", pl: "Może potrwać kilka godzin")), Cmd::Defender(&["-Scan", "-ScanType", "2"])),
                Row::Item(t!("Проверить папку…", "Scan a folder…", ar: "فحص مجلد…", ja: "フォルダーをスキャン…", pt: "Verificar uma pasta…", zh: "扫描文件夹…", es: "Examinar una carpeta…", de: "Ordner überprüfen …", fr: "Analyser un dossier…", tr: "Klasör tara…", tw: "掃描資料夾…", ko: "폴더 검사…", uk: "Перевірити теку…", pl: "Skanuj folder…").into(), busy(""), Cmd::ScanFolder),
                Row::Item(t!("Обновить вирусные базы", "Update virus definitions", ar: "تحديث تعريفات الفيروسات", ja: "ウイルス定義を更新", pt: "Atualizar definições de vírus", zh: "更新病毒定义", es: "Actualizar definiciones de virus", de: "Virendefinitionen aktualisieren", fr: "Mettre à jour les définitions", tr: "Virüs tanımlarını güncelle", tw: "更新病毒定義", ko: "바이러스 정의 업데이트", uk: "Оновити бази вірусів", pl: "Aktualizuj definicje wirusów").into(), busy(""), Cmd::Defender(&["-SignatureUpdate"])),

                Row::Header(t!("Защита от программ-вымогателей и исключения", "Ransomware & exclusions", ar: "برامج الفدية والاستثناءات", ja: "ランサムウェア対策と除外", pt: "Ransomware e exclusões", zh: "勒索软件防护和排除项", es: "Ransomware y exclusiones", de: "Ransomware & Ausschlüsse", fr: "Rançongiciels et exclusions", tr: "Fidye yazılımı ve dışlamalar", tw: "勒索軟體與排除項目", ko: "랜섬웨어 및 제외", uk: "Захист від програм-вимагачів і виключення", pl: "Oprogramowanie wymuszające okup i wykluczenia").into()),
                Row::Switch(t!("Контролируемый доступ к папкам", "Controlled folder access", ar: "الوصول المتحكّم به إلى المجلدات", ja: "コントロールされたフォルダー アクセス", pt: "Acesso controlado a pastas", zh: "受控文件夹访问", es: "Acceso controlado a carpetas", de: "Überwachter Ordnerzugriff", fr: "Accès contrôlé aux dossiers", tr: "Denetimli klasör erişimi", tw: "受控資料夾存取", ko: "제어된 폴더 액세스", uk: "Контрольований доступ до тек", pl: "Kontrolowany dostęp do folderów").into(), cfa_on, Op::Cfa),
                Row::Item(t!("Добавить папку в исключения…", "Add folder exclusion…", ar: "إضافة استثناء لمجلد…", ja: "除外フォルダーを追加…", pt: "Adicionar pasta às exclusões…", zh: "添加文件夹排除项…", es: "Añadir carpeta a exclusiones…", de: "Ordnerausschluss hinzufügen …", fr: "Ajouter une exclusion de dossier…", tr: "Klasör dışlaması ekle…", tw: "新增資料夾排除項目…", ko: "폴더 제외 추가…", uk: "Додати теку до виключень…", pl: "Dodaj wykluczenie folderu…").into(), String::new(), Cmd::AddExclusion),
            ];
            match &def.exclusions {
                Some(list) if list.is_empty() => rows.push(Row::Info(t!("Исключений нет", "No folder exclusions", ar: "لا توجد استثناءات للمجلدات", ja: "除外フォルダーはありません", pt: "Sem exclusões de pasta", zh: "无文件夹排除项", es: "Sin exclusiones de carpeta", de: "Keine Ordnerausschlüsse", fr: "Aucune exclusion de dossier", tr: "Klasör dışlaması yok", tw: "沒有資料夾排除項目", ko: "폴더 제외 항목 없음", uk: "Немає виключень", pl: "Brak wykluczeń folderów").into(), String::new())),
                Some(list) => {
                    for p in list.iter().take(12) {
                        rows.push(Row::Item(p.clone(), t!("Удалить", "Remove", ar: "إزالة", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Видалити", pl: "Usuń").into(), Cmd::RemoveExclusion(p.clone())));
                    }
                }
                None if def.available && !is_admin() => {
                    rows.push(Row::Info(t!("Список исключений", "Saved exclusions", ar: "الاستثناءات المحفوظة", ja: "保存済みの除外", pt: "Exclusões salvas", zh: "已保存的排除项", es: "Exclusiones guardadas", de: "Gespeicherte Ausschlüsse", fr: "Exclusions enregistrées", tr: "Kayıtlı dışlamalar", tw: "已儲存的排除項目", ko: "저장된 제외 항목", uk: "Список винятків", pl: "Zapisane wykluczenia").into(), t!("Нужны права администратора", "Administrator required", ar: "يلزم المسؤول", ja: "管理者権限が必要です", pt: "Requer administrador", zh: "需要管理员权限", es: "Requiere administrador", de: "Administrator erforderlich", fr: "Administrateur requis", tr: "Yönetici gerekiyor", tw: "需要系統管理員權限", ko: "관리자 권한 필요", uk: "Потрібні права адміністратора", pl: "Wymagane uprawnienia administratora").into()));
                }
                None => {}
            }
            rows.push(Row::Item(t!("Управление исключениями…", "Manage exclusions…", ar: "إدارة الاستثناءات…", ja: "除外の管理…", pt: "Gerenciar exclusões…", zh: "管理排除项…", es: "Administrar exclusiones…", de: "Ausschlüsse verwalten …", fr: "Gérer les exclusions…", tr: "Dışlamaları yönet…", tw: "管理排除項目…", ko: "제외 관리…", uk: "Керування винятками…", pl: "Zarządzaj wykluczeniami…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://exclusions/")));
            rows.push(Row::Item(t!("Защита от вымогателей…", "Ransomware protection…", ar: "الحماية من برامج الفدية…", ja: "ランサムウェアの防止…", pt: "Proteção contra ransomware…", zh: "勒索软件防护…", es: "Protección contra ransomware…", de: "Ransomware-Schutz …", fr: "Protection contre les rançongiciels…", tr: "Fidye yazılımı koruması…", tw: "勒索軟體防護…", ko: "랜섬웨어 방지…", uk: "Захист від програм-вимагачів…", pl: "Ochrona przed oprogramowaniem wymuszającym okup…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://ransomwareprotection/")));
            rows
        }
        SecView::Firewall => vec![
            Row::Header(t!("Профили сети", "Network profiles", ar: "ملفات تعريف الشبكة", ja: "ネットワーク プロファイル", pt: "Perfis de rede", zh: "网络配置文件", es: "Perfiles de red", de: "Netzwerkprofile", fr: "Profils réseau", tr: "Ağ profilleri", tw: "網路設定檔", ko: "네트워크 프로필", uk: "Профілі мережі", pl: "Profile sieciowe").into()),
            Row::Info(t!("Состояние", "Status", ar: "الحالة", ja: "状態", pt: "Status", zh: "状态", es: "Estado", de: "Status", fr: "État", tr: "Durum", tw: "狀態", ko: "상태", uk: "Стан", pl: "Stan").into(), health(1)),
            Row::Switch(t!("Сеть домена", "Domain network", ar: "شبكة المجال", ja: "ドメイン ネットワーク", pt: "Rede de domínio", zh: "域网络", es: "Red de dominio", de: "Domänennetzwerk", fr: "Réseau de domaine", tr: "Etki alanı ağı", tw: "網域網路", ko: "도메인 네트워크", uk: "Мережа домену", pl: "Sieć domenowa").into(), fw_domain, Op::FwDomain),
            Row::Switch(t!("Частная сеть", "Private network", ar: "الشبكة الخاصة", ja: "プライベート ネットワーク", pt: "Rede privada", zh: "专用网络", es: "Red privada", de: "Privates Netzwerk", fr: "Réseau privé", tr: "Özel ağ", tw: "私人網路", ko: "개인 네트워크", uk: "Приватна мережа", pl: "Sieć prywatna").into(), fw_private, Op::FwPrivate),
            Row::Switch(t!("Общедоступная сеть", "Public network", ar: "الشبكة العامة", ja: "パブリック ネットワーク", pt: "Rede pública", zh: "公用网络", es: "Red pública", de: "Öffentliches Netzwerk", fr: "Réseau public", tr: "Ortak ağ", tw: "公用網路", ko: "공용 네트워크", uk: "Загальнодоступна мережа", pl: "Sieć publiczna").into(), fw_public, Op::FwPublic),
            Row::Header(t!("Дополнительно", "More options", ar: "خيارات إضافية", ja: "詳細オプション", pt: "Mais opções", zh: "更多选项", es: "Más opciones", de: "Weitere Optionen", fr: "Plus d’options", tr: "Diğer seçenekler", tw: "更多選項", ko: "추가 옵션", uk: "Додатково", pl: "Więcej opcji").into()),
            Row::Item(t!("Параметры брандмауэра…", "Firewall settings…", ar: "إعدادات جدار الحماية…", ja: "ファイアウォール設定…", pt: "Configurações do firewall…", zh: "防火墙设置…", es: "Configuración del firewall…", de: "Firewalleinstellungen …", fr: "Paramètres du pare-feu…", tr: "Güvenlik duvarı ayarları…", tw: "防火牆設定…", ko: "방화벽 설정…", uk: "Параметри брандмауера…", pl: "Ustawienia zapory…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://network/")),
        ],
        SecView::AppBrowser => vec![
            Row::Header(t!("Репутация и защита от нежелательных программ", "Reputation-based protection", ar: "الحماية المستندة إلى السمعة", ja: "評価ベースの保護", pt: "Proteção baseada em reputação", zh: "基于声誉的保护", es: "Protección basada en reputación", de: "Reputationsbasierter Schutz", fr: "Protection basée sur la réputation", tr: "İtibar tabanlı koruma", tw: "信譽評等式防護", ko: "평판 기반 보호", uk: "Захист на основі репутації та від небажаних програм", pl: "Ochrona oparta na reputacji").into()),
            Row::Switch(t!("SmartScreen (приложения и файлы)", "SmartScreen (apps and files)", ar: "SmartScreen (التطبيقات والملفات)", ja: "SmartScreen (アプリとファイル)", pt: "SmartScreen (aplicativos e arquivos)", zh: "SmartScreen（应用和文件）", es: "SmartScreen (aplicaciones y archivos)", de: "SmartScreen (Apps & Dateien)", fr: "SmartScreen (applications et fichiers)", tr: "SmartScreen (uygulamalar ve dosyalar)", tw: "SmartScreen（應用程式與檔案）", ko: "SmartScreen(앱 및 파일)", uk: "SmartScreen (програми та файли)", pl: "SmartScreen (aplikacje i pliki)").into(), smartscreen_on, Op::SmartScreen),
            Row::Switch(t!("Блокировка нежелательных приложений (PUA)", "Block potentially unwanted apps (PUA)", ar: "حظر التطبيقات غير المرغوب فيها محتملًا (PUA)", ja: "望ましくない可能性のあるアプリ (PUA)", pt: "Bloquear apps potencialmente indesejados (PUA)", zh: "阻止潜在不需要的应用 (PUA)", es: "Bloquear apps no deseadas (PUA)", de: "Unerwünschte Apps blockieren (PUA)", fr: "Bloquer les applications indésirables (PUA)", tr: "İstenmeyebilecek uygulamaları engelle (PUA)", tw: "封鎖潛在不需要的應用程式 (PUA)", ko: "사용자 동의 없이 설치되는 앱 차단(PUA)", uk: "Блокування потенційно небажаних програм (PUA)", pl: "Blokuj potencjalnie niechciane aplikacje (PUA)").into(), pua_on, Op::Pua),
            Row::Switch("SmartScreen (Microsoft Edge)".into(), edge_smartscreen_on, Op::EdgeSmartScreen),
            Row::Switch("SmartScreen PUA (Microsoft Edge)".into(), edge_pua_on, Op::EdgePua),
            Row::Header(t!("Дополнительно", "More options", ar: "خيارات إضافية", ja: "詳細オプション", pt: "Mais opções", zh: "更多选项", es: "Más opciones", de: "Weitere Optionen", fr: "Plus d’options", tr: "Diğer seçenekler", tw: "更多選項", ko: "추가 옵션", uk: "Додатково", pl: "Więcej opcji").into()),
            Row::Item(t!("Интеллектуальное управление приложениями…", "Smart App Control…", ar: "Smart App Control…", ja: "スマート アプリ コントロール…", pt: "Controle Inteligente de Aplicativos…", zh: "智能应用控制…", es: "Control inteligente de aplicaciones…", de: "Intelligente App-Steuerung …", fr: "Contrôle intelligent des applications…", tr: "Akıllı Uygulama Denetimi…", tw: "智慧應用程式控制…", ko: "스마트 앱 제어…", uk: "Інтелектуальне керування програмами…", pl: "Inteligentna kontrola aplikacji…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://smartapp/")),
            Row::Item(t!("Защита от эксплойтов…", "Exploit protection…", ar: "الحماية من الاستغلال…", ja: "エクスプロイト保護…", pt: "Proteção contra explorações…", zh: "漏洞利用防护…", es: "Protección contra vulnerabilidades…", de: "Exploit-Schutz …", fr: "Protection contre les exploits…", tr: "Açık koruması…", tw: "弱點防護…", ko: "악용 방지…", uk: "Захист від експлойтів…", pl: "Ochrona przed wykorzystaniem luk…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://exploitprotection/")),
            Row::Item(t!("Репутация и браузер…", "Reputation-based protection…", ar: "الحماية المستندة إلى السمعة…", ja: "評価ベースの保護…", pt: "Proteção baseada em reputação…", zh: "基于声誉的保护…", es: "Protección basada en reputación…", de: "Reputationsbasierter Schutz …", fr: "Protection basée sur la réputation…", tr: "İtibar tabanlı koruma…", tw: "信譽評等式防護…", ko: "평판 기반 보호…", uk: "Захист на основі репутації…", pl: "Ochrona oparta na reputacji…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://smartscreenpua/")),
        ],
        SecView::Device => {
            let needs_restart = hvci_needs_restart(hvci_on(), hvci_running());
            let hvci_label = if needs_restart {
                t!("Целостность памяти (нужна перезагрузка)", "Memory integrity (restart required)", ar: "تكامل الذاكرة (يلزم إعادة التشغيل)", ja: "メモリ整合性 (要再起動)", pt: "Integridade da memória (requer reinício)", zh: "内存完整性（需要重启）", es: "Integridad de memoria (requiere reinicio)", de: "Speicherintegrität (Neustart erforderlich)", fr: "Intégrité de la mémoire (redémarrage requis)", tr: "Bellek bütünlüğü (yeniden başlatma gerekir)", tw: "記憶體完整性（需要重新啟動）", ko: "메모리 무결성(다시 시작 필요)", uk: "Цілісність пам'яті (потрібне перезавантаження)", pl: "Integralność pamięci (wymagane ponowne uruchomienie)")
            } else {
                t!("Целостность памяти", "Memory integrity", ar: "تكامل الذاكرة", ja: "メモリ整合性", pt: "Integridade da memória", zh: "内存完整性", es: "Integridad de memoria", de: "Speicherintegrität", fr: "Intégrité de la mémoire", tr: "Bellek bütünlüğü", tw: "記憶體完整性", ko: "메모리 무결성", uk: "Цілісність пам'яті", pl: "Integralność pamięci")
            };
            let lsa = sys::dword(HKEY_LOCAL_MACHINE, LSA_KEY, "RunAsPPL").is_some_and(|v| v != 0);
            let sec_boot = sys::dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled") == Some(1);
            vec![
                Row::Header(t!("Изоляция ядра", "Core isolation", ar: "عزل النواة", ja: "コア分離", pt: "Isolamento de núcleo", zh: "内核隔离", es: "Aislamiento del núcleo", de: "Kernisolierung", fr: "Isolation du noyau", tr: "Çekirdek yalıtımı", tw: "核心隔離", ko: "코어 격리", uk: "Ізоляція ядра", pl: "Izolacja rdzenia").into()),
                Row::Switch(hvci_label.into(), hvci_on, Op::MemoryIntegrity),
                Row::Info(t!("Защита LSA", "LSA protection", ar: "حماية LSA", ja: "LSA 保護", pt: "Proteção LSA", zh: "LSA 保护", es: "Protección LSA", de: "LSA-Schutz", fr: "Protection LSA", tr: "LSA koruması", tw: "LSA 保護", ko: "LSA 보호", uk: "Захист LSA", pl: "Ochrona LSA").into(), on_label(lsa)),
                Row::Header(t!("Аппаратная защита", "Hardware security", ar: "أمان الأجهزة", ja: "ハードウェア セキュリティ", pt: "Segurança de hardware", zh: "硬件安全", es: "Seguridad de hardware", de: "Hardware-Sicherheit", fr: "Sécurité matérielle", tr: "Donanım güvenliği", tw: "硬體安全性", ko: "하드웨어 보안", uk: "Апаратний захист", pl: "Zabezpieczenia sprzętowe").into()),
                Row::Info(t!("Безопасная загрузка", "Secure Boot", ar: "التمهيد الآمن", ja: "セキュア ブート", pt: "Inicialização segura", zh: "安全启动", es: "Arranque seguro", de: "Sicherer Start", fr: "Démarrage sécurisé", tr: "Güvenli Önyükleme", tw: "安全開機", ko: "보안 부팅", uk: "Безпечне завантаження", pl: "Bezpieczny rozruch").into(), on_label(sec_boot)),
                Row::Info("TPM".into(), tpm().map_or_else(|| t!("Нет", "None", ar: "لا شيء", ja: "なし", pt: "Ausente", zh: "无", es: "No hay", de: "Keins", fr: "Absent", tr: "Yok", tw: "無", ko: "없음", uk: "Немає", pl: "Brak").into(), String::from)),
                Row::Header(t!("Дополнительно", "More options", ar: "خيارات إضافية", ja: "詳細オプション", pt: "Mais opções", zh: "更多选项", es: "Más opciones", de: "Weitere Optionen", fr: "Plus d’options", tr: "Diğer seçenekler", tw: "更多選項", ko: "추가 옵션", uk: "Додатково", pl: "Więcej opcji").into()),
                Row::Item(t!("Изоляция ядра и безопасность устройства…", "Core isolation & device security…", ar: "عزل النواة وأمان الجهاز…", ja: "コア分離とデバイス セキュリティ…", pt: "Isolamento de núcleo e segurança…", zh: "内核隔离与设备安全…", es: "Aislamiento del núcleo y seguridad…", de: "Kernisolierung & Gerätesicherheit …", fr: "Isolation du noyau et sécurité…", tr: "Çekirdek yalıtımı ve cihaz güvenliği…", tw: "核心隔離與裝置安全性…", ko: "코어 격리 및 장치 보안…", uk: "Ізоляція ядра та безпека пристрою…", pl: "Izolacja rdzenia i zabezpieczenia urządzenia…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://coreisolation/")),
            ]
        }
        SecView::History => {
            let mut rows = vec![
                Row::Item(t!("Открыть полный журнал защиты…", "Open full protection history…", ar: "فتح محفوظات الحماية الكاملة…", ja: "完全な保護の履歴を開く…", pt: "Abrir histórico completo…", zh: "打开完整保护历史记录…", es: "Abrir historial completo…", de: "Vollständigen Schutzverlauf öffnen …", fr: "Ouvrir l’historique complet…", tr: "Tam koruma geçmişini aç…", tw: "開啟完整保護歷程記錄…", ko: "전체 보호 기록 열기…", uk: "Відкрити повний журнал захисту…", pl: "Otwórz pełną historię ochrony…").into(), open_win.into(), Cmd::DefenderUri("windowsdefender://history")),
                Row::Header(t!("Недавние обнаружения", "Recent detections", ar: "الاكتشافات الحديثة", ja: "最近の検出", pt: "Detecções recentes", zh: "最近的检测", es: "Detecciones recientes", de: "Aktuelle Erkennungen", fr: "Détections récentes", tr: "Son algılamalar", tw: "近期的偵測", ko: "최근 탐지", uk: "Нещодавні виявлення", pl: "Ostatnie wykrycia").into()),
            ];
            match &*THREATS.lock().unwrap() {
                Some(list) if list.is_empty() => rows.push(Row::Info(t!("Угроз не было", "No threats found", ar: "لم يُعثر على مخاطر", ja: "脅威はありません", pt: "Nenhuma ameaça", zh: "没有发现威胁", es: "Sin amenazas", de: "Keine Bedrohungen", fr: "Aucune menace", tr: "Tehdit yok", tw: "沒有發現威脅", ko: "위협 없음", uk: "Загроз не виявлено", pl: "Nie znaleziono zagrożeń").into(), String::new())),
                Some(list) => {
                    for th in list {
                        let value = format!("{}  ·  {}", th.date, th.action);
                        rows.push(if th.quarantined {
                            let file = th.path.rsplit('\\').next().unwrap_or("");
                            Row::Item(format!("{}  ·  {file}", th.name), value, Cmd::Restore(th.path.clone()))
                        } else {
                            Row::Info(th.name.clone(), value)
                        });
                        let skip = th.path.chars().count().saturating_sub(70);
                        let tail: String = th.path.chars().skip(skip).collect();
                        rows.push(Row::Info(String::new(), if skip > 0 { format!("…{tail}") } else { tail }));
                    }
                }
                None => {
                    read_threats();
                    rows.push(Row::Info(t!("Читаю журнал…", "Reading the log…", ar: "جارٍ قراءة السجل…", ja: "ログを読み込み中…", pt: "Lendo o registro…", zh: "正在读取日志…", es: "Leyendo el registro…", de: "Protokoll wird gelesen …", fr: "Lecture du journal…", tr: "Günlük okunuyor…", tw: "正在讀取記錄…", ko: "로그를 읽는 중…", uk: "Читаю журнал…", pl: "Odczytywanie dziennika…").into(), String::new()));
                }
            }
            rows
        }
    }
}
