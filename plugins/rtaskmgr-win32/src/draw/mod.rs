//! Отрисовка страниц: боковая панель, шапка, таблицы, «Производительность», «Что тормозит», «Параметры».
use crate::{data::*, model::*, ui::*};

mod graph;
mod overlays;
mod perf_cpu;
mod perf_disk;
mod perf_items;
mod perf_names;
mod perf_layout;
mod perf_npu;
mod perf_view;
mod table;

#[cfg(test)]
pub use perf_names::conn_name;
pub use perf_items::perf_items_for;
pub use table::name_x;
pub use perf_layout::{PerfItem, PerfKind, graph_span, perf_kinds, perf_layout, perf_metrics, tile_cols};
use perf_layout::mem_dimm_facts;
pub use perf_view::{GLayout, GraphSpec};

pub const ROW_H: f64 = 28.0;
pub const NAV_W: f64 = 48.0;
pub const NAV_W_OPEN: f64 = 220.0;
pub const BAND_H: f64 = 52.0;
/// Минимальная ширина колонки при перетаскивании границы (логические px).
pub const COL_MIN: f64 = 48.0;
/// Максимальная ширина: дальше колонка просто уводит остальные за правый край.
pub const COL_MAX: f64 = 900.0;

/// Every item in full, for the clipboard copy. The painter asks `perf_items_for` for the selected item's details only.
pub fn perf_items(d: &Data) -> Vec<PerfItem<'_>> {
    perf_items_for(d, None)
}

pub fn series_color(i: usize, dark: bool) -> Rgb {
    let c = [Rgb(10, 132, 255), Rgb(94, 92, 230), Rgb(48, 209, 88), Rgb(255, 159, 10), Rgb(191, 90, 242)][i.min(4)]; // Apple system blue, indigo, green, orange, purple
    if dark { c } else { c.lerp(Rgb(0, 0, 0), 0.18) }
}

/// Ширина правой подписи в шапке «Производительности»: имя устройства берёт столько, сколько просит, но не отнимает у
/// заголовка его собственную ширину. Раньше здесь стояли фиксированные 420 px, и длинные названия процессоров обрезались
/// многоточием («… @ 2.40…»), хотя бо́льшая часть шапки пустовала.
pub(super) fn device_width(total: i32, title_w: i32, device_w: i32, gap: i32) -> i32 {
    device_w.min((total - title_w - gap).max(0))
}

pub fn agg_value(d: &Data, m: Metric) -> f64 {
    match m {
        Metric::Cpu => d.cpu_total as f64,
        Metric::Mem => d.mem_pct as f64,
        Metric::Disk => d.sample.disk_active as f64,
        Metric::Net => d.sample.net_util as f64,
        Metric::Gpu => d.sample.gpu_total as f64,
    }
}

pub fn agg_text(d: &Data, m: Metric) -> String {
    // the network header shows the speed: a share of the link rounds to "0%" for most traffic
    if m == Metric::Net {
        return crate::model::fmt_net_ru(d.sample.net.as_ref().map_or(0.0, |n| n.rx + n.tx), d.sample.net.is_some());
    }
    format!("{:.0}%", agg_value(d, m))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SettingId {
    Theme,
    Tray,
    Autostart,
    Etw,
    GpuTemp,
    AskEnd,
}

pub(super) fn tray_desc(sc: winrust_common::shortcuts::Shortcut) -> String {
    if sc.is_none() {
        t!("Программа продолжит собирать историю и применять правила; вернуть окно можно через значок в трее", "The program keeps collecting history and applying rules; bring the window back from the tray icon", ar: "يواصل البرنامج جمع السجل وتطبيق القواعد؛ أعد النافذة من أيقونة علبة النظام", ja: "プログラムは履歴の収集とルールの適用を続けます。ウィンドウはトレイ アイコンから戻せます", pt: "O programa continua coletando o histórico e aplicando as regras; traga a janela de volta pelo ícone na bandeja", zh: "程序会持续收集历史记录并应用规则；可通过托盘图标将窗口调回来", es: "El programa sigue recopilando el historial y aplicando las reglas; vuelve a abrir la ventana desde el icono de la bandeja", de: "Das Programm sammelt weiter den Verlauf und wendet Regeln an; das Fenster holen Sie über das Symbol im Infobereich zurück", fr: "Le programme continue à collecter l’historique et à appliquer les règles\u{00A0}; affichez de nouveau la fenêtre depuis l’icône de la zone de notification", tr: "Program geçmiş toplamaya ve kuralları uygulamaya devam eder; tepsi simgesinden pencereyi geri getir", tw: "程式會持續收集歷程記錄並套用規則；可從系統匣圖示重新喚出視窗", uk: "Програма й далі збиратиме історію та застосовуватиме правила; повернути вікно можна через значок у треї").into()
    } else {
        tf!("Программа продолжит собирать историю и применять правила; вернуть окно можно по {}", "The program keeps collecting history and applying rules; bring the window back with {}", ar: "يواصل البرنامج جمع السجل وتطبيق القواعد؛ أعد النافذة باستخدام {}", ja: "プログラムは履歴の収集とルールの適用を続けます。ウィンドウは {} で戻せます", pt: "O programa continua coletando o histórico e aplicando as regras; traga a janela de volta com {}", zh: "程序会持续收集历史记录并应用规则；按 {} 可将窗口调回来", es: "El programa sigue recopilando el historial y aplicando las reglas; vuelve a abrir la ventana con {}", de: "Das Programm sammelt weiter den Verlauf und wendet Regeln an; das Fenster holen Sie mit {} zurück", fr: "Le programme continue à collecter l’historique et à appliquer les règles\u{00A0}; affichez de nouveau la fenêtre avec {}", tr: "Program geçmiş toplamaya ve kuralları uygulamaya devam eder; {} ile pencereyi geri getir", tw: "程式會持續收集歷程記錄並套用規則；按 {} 可重新喚出視窗", uk: "Програма й далі збиратиме історію та застосовуватиме правила; повернути вікно можна за {}", sc.format())
    }
}

pub fn setting_text(id: SettingId) -> (&'static str, String) {
    match id {
        SettingId::Theme => (t!("Тема оформления", "Theme", ar: "السمة", ja: "テーマ", pt: "Tema", zh: "主题", es: "Tema", de: "Design", fr: "Thème", tr: "Tema", tw: "佈景主題", uk: "Тема оформлення"), t!("Светлая, тёмная или как в системе", "Light, dark or follow the system", ar: "فاتح أو داكن أو اتباع النظام", ja: "ライト、ダーク、またはシステムに従う", pt: "Claro, escuro ou seguir o sistema", zh: "浅色、深色或跟随系统", es: "Claro, oscuro o según el sistema", de: "Hell, dunkel oder wie das System", fr: "Clair, sombre ou selon le système", tr: "Açık, koyu veya sistemi izle", tw: "淺色、深色或跟隨系統", uk: "Світла, темна або як у системі").into()),
        SettingId::Tray => (t!("Закрытие окна сворачивает в трей", "Closing the window minimizes to tray", ar: "إغلاق النافذة يصغّرها إلى علبة النظام", ja: "ウィンドウを閉じるとトレイに最小化", pt: "Fechar a janela minimiza para a bandeja", zh: "关闭窗口时最小化到托盘", es: "Cerrar la ventana la minimiza a la bandeja", de: "Beim Schließen des Fensters in den Infobereich minimieren", fr: "La fermeture de la fenêtre réduit l’application dans la zone de notification", tr: "Pencereyi kapatınca tepsiye küçült", tw: "關閉視窗時最小化至系統匣", uk: "Закриття вікна згортає його в трей"), tray_desc(winrust_common::shortcuts::get(winrust_common::shortcuts::Action::TaskmgrToggle))),
        SettingId::Autostart => (t!("Запускать при входе в Windows", "Start with Windows", ar: "البدء مع Windows", ja: "Windows と同時に起動", pt: "Iniciar com o Windows", zh: "随 Windows 启动", es: "Iniciar con Windows", de: "Mit Windows starten", fr: "Démarrer avec Windows", tr: "Windows ile başlat", tw: "隨 Windows 啟動", uk: "Запускати під час входу в Windows"), t!("Сразу в трей, без окна", "Straight to the tray, no window", ar: "مباشرة إلى علبة النظام، دون نافذة", ja: "ウィンドウを表示せず、直接トレイへ", pt: "Direto na bandeja, sem janela", zh: "直接进托盘，不显示窗口", es: "Directo a la bandeja, sin ventana", de: "Direkt in den Infobereich, ohne Fenster", fr: "Directement dans la zone de notification, sans fenêtre", tr: "Doğrudan tepsiye, pencere açma", tw: "直接進入系統匣，不顯示視窗", uk: "Одразу в трей, без вікна").into()),
        SettingId::Etw => (t!("Сеть по процессам", "Per-process network", ar: "الشبكة لكل عملية", ja: "プロセスごとのネットワーク", pt: "Rede por processo", zh: "按进程统计网络", es: "Red por proceso", de: "Netzwerk pro Prozess", fr: "Réseau par processus", tr: "İşlem başına ağ", tw: "個別處理程序網路流量", uk: "Мережа за процесами"), t!("Колонка «Сеть» в процессах (ETW). Требуются права администратора", "'Network' column in Processes (ETW). Needs administrator rights", ar: "عمود «الشبكة» في العمليات (ETW). يتطلب حقوق المسؤول", ja: "「プロセス」の「ネットワーク」列 (ETW)。管理者権限が必要です", pt: "Coluna 'Rede' em Processos (ETW). Exige direitos de administrador", zh: "进程中的「网络」列（ETW）。需要管理员权限", es: "Columna «Red» en Procesos (ETW). Necesita permisos de administrador", de: "Spalte „Netzwerk“ in den Prozessen (ETW). Erfordert Administratorrechte", fr: "Colonne « Réseau » dans Processus (ETW). Nécessite les droits d’administrateur", tr: "İşlemler'deki 'Ağ' sütunu (ETW). Yönetici izni gerekiyor", tw: "處理程序中的「網路」欄（ETW）。需要系統管理員權限", uk: "Стовпець «Мережа» у процесах (ETW). Потрібні права адміністратора").into()),
        SettingId::GpuTemp => (t!("Всегда читать температуру GPU", "Always read GPU temperature", ar: "قراءة درجة حرارة GPU دائمًا", ja: "GPU 温度を常に読み取る", pt: "Sempre ler a temperatura da GPU", zh: "始终读取 GPU 温度", es: "Leer siempre la temperatura de la GPU", de: "GPU-Temperatur immer lesen", fr: "Toujours lire la température du GPU", tr: "GPU sıcaklığını sürekli oku", tw: "一律讀取 GPU 溫度", uk: "Завжди читати температуру GPU"), t!("Иначе температура читается только на странице GPU. Постоянный опрос может будить дискретную видеокарту ноутбука", "Otherwise the temperature is read only on the GPU page. Constant polling can wake a laptop's discrete GPU", ar: "وإلا تُقرأ درجة الحرارة فقط في صفحة GPU. قد يؤدي الاستعلام المستمر إلى إيقاظ GPU المنفصل في الكمبيوتر المحمول", ja: "オフの場合、温度は GPU ページでのみ読み取られます。常時ポーリングするとノート PC の外部 GPU が起動することがあります", pt: "Caso contrário, a temperatura é lida só na página da GPU. A leitura constante pode acordar a GPU dedicada de um notebook", zh: "否则温度仅在 GPU 页面读取。持续轮询可能唤醒笔记本的独立显卡", es: "Si no, la temperatura solo se lee en la página de la GPU. Consultarla todo el tiempo puede despertar la GPU dedicada de un portátil", de: "Sonst wird die Temperatur nur auf der GPU-Seite gelesen. Ständiges Abfragen kann die dedizierte GPU eines Laptops aufwecken", fr: "Sinon, la température n’est lue que dans la page GPU. Les interrogations constantes peuvent réveiller le GPU dédié d’un ordinateur portable.", tr: "Aksi hâlde sıcaklık yalnızca GPU sayfasında okunur. Sürekli ölçüm dizüstünün harici GPU'sunu uyandırabilir", tw: "否則僅在 GPU 頁面讀取溫度。持續輪詢可能會喚醒筆電的獨立顯示卡", uk: "Інакше температура зчитується лише на сторінці GPU. Постійне опитування може пробуджувати дискретну відеокарту ноутбука").into()),
        SettingId::AskEnd => (t!("Спрашивать перед завершением процессов", "Ask before ending processes", ar: "السؤال قبل إنهاء العمليات", ja: "プロセスを終了する前に確認する", pt: "Perguntar antes de finalizar processos", zh: "结束进程前询问", es: "Preguntar antes de finalizar procesos", de: "Vor dem Beenden von Prozessen nachfragen", fr: "Demander avant de terminer des processus", tr: "İşlemleri sonlandırmadan önce sor", tw: "結束處理程序前先詢問", uk: "Запитувати перед завершенням процесів"), t!("Когда завершается несколько процессов сразу или дерево процессов", "When several processes end at once, or a process tree", ar: "عند إنهاء عدة عمليات دفعة واحدة، أو شجرة عمليات", ja: "複数のプロセスまたはプロセス ツリーをまとめて終了するとき", pt: "Quando vários processos são finalizados de uma vez, ou uma árvore de processos", zh: "同时结束多个进程或结束进程树时", es: "Cuando se finalizan varios procesos a la vez o un árbol de procesos", de: "Wenn mehrere Prozesse auf einmal oder eine Prozessstruktur beendet werden", fr: "Quand plusieurs processus ou une arborescence sont terminés d’un coup", tr: "Birden fazla işlem birden veya bir işlem ağacı sonlandırılırken", tw: "同時結束多個處理程序或處理程序樹狀目錄時", uk: "Коли завершується кілька процесів одразу або дерево процесів").into()),
    }
}

pub fn setting_on(id: SettingId, d: &Data) -> bool {
    match id {
        SettingId::Theme => false,
        SettingId::Tray => d.cfg.to_tray,
        SettingId::Autostart => crate::startup::self_autostart(),
        SettingId::Etw => d.etw.is_some(),
        SettingId::GpuTemp => d.cfg.gpu_temp_always,
        SettingId::AskEnd => d.cfg.ask_end,
    }
}


pub(super) fn draw_vbar(g: &G, track: R, content: f64, scroll: f64, active: bool) {
    let area = track.h() as f64;
    if content <= area || area <= 0.0 {
        return;
    }
    let thumb_h = ((area / content) * area).max(g.px(24.0) as f64).min(area);
    let max_scroll = content - area;
    let ty = track.t as f64 + (scroll / max_scroll) * (area - thumb_h);
    let w = if active { g.px(6.0) } else { g.px(3.0) };
    g.round(R::new(track.r - w - g.px(2.0), ty as i32, track.r - g.px(2.0), (ty + thumb_h) as i32), g.px(2.0), Some(g.th.dim.lerp(g.th.bg, if active { 0.0 } else { 0.35 })), None);
}

/// Splits a horizontal header line `[l, r)` between a left title and a right label without needless ellipsis.
pub(crate) fn split_header(l: i32, r: i32, left_w: i32, right_w: i32, gap: i32) -> (i32, i32) {
    let avail = (r - l).max(0);
    if avail <= gap {
        let mid = l + avail / 2;
        return (mid, mid);
    }
    let usable = avail - gap;
    let lw = left_w.max(0);
    let rw = right_w.max(0);
    let left_alloc = if lw + rw <= usable || rw <= usable / 2 {
        usable - rw
    } else if lw <= usable / 2 {
        lw
    } else {
        usable / 2
    };
    let left_r = l + left_alloc;
    (left_r, left_r + gap)
}


/// «10-19-2026» (месяц-день-год, как хранит драйвер) -> «19.10.2026».
pub fn ru_date(s: &str) -> String {
    let p: Vec<&str> = s.split(['-', '/']).collect();
    if let [m, d, y] = p[..] { format!("{d}.{m}.{y}") } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use super::*;
    use super::perf_items::rate;

    #[test]
    fn long_device_name_gets_the_header_room_it_needs() {
        // «11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz» — 452 px шрифтом Big, заголовок «CPU» — 63 px шрифтом Huge
        let (cpu, name, gap) = (63, 452, 16);
        assert_eq!(device_width(1400, cpu, name, gap), 452); // широкое окно: помещается целиком, а не 420 px
        assert_eq!(device_width(531, cpu, name, gap), 452); // ровно впритык
        assert_eq!(device_width(500, cpu, name, gap), 421); // тесно: обрезаем имя, но заголовок не трогаем
        assert_eq!(device_width(200, cpu, name, gap), 121);
        // совсем узкое окно: заголовок важнее, подпись исчезает, а не выталкивает его за край
        assert_eq!(device_width(70, cpu, name, gap), 0);
        assert_eq!(device_width(10, cpu, name, gap), 0);
        // короткая подпись никогда не растягивается
        assert_eq!(device_width(1400, 140, 90, gap), 90);
    }

    #[test]
    fn graph_span_follows_the_update_speed() {
        assert_eq!(graph_span(1000), "60 секунд"); // обычная
        assert_eq!(graph_span(500), "30 секунд"); // высокая
        assert_eq!(graph_span(4000), "4 минуты"); // низкая
    }

    #[test]
    fn logical_processor_tiles_stay_close_to_square() {
        use super::tile_cols;
        // 8 процессоров в широкой области — 4×2, как в диспетчере задач Windows
        assert_eq!(tile_cols(8, 1200, 600), 4);
        assert_eq!(tile_cols(4, 1200, 600), 2);
        assert_eq!(tile_cols(1, 1200, 600), 1);
        assert_eq!(tile_cols(2, 1200, 600), 2);
        // узкая высокая область укладывает их в колонку
        assert_eq!(tile_cols(4, 300, 1200), 1);
        // вырожденные размеры не делят на ноль
        assert_eq!(tile_cols(8, 0, 600), 1);
        assert_eq!(tile_cols(0, 1200, 600), 1);
        // плитка всегда не «уже» и не «ниже» разумного: отношение сторон не хуже 2:1 при 64 процессорах
        for n in [6, 12, 16, 24, 32, 64] {
            let c = tile_cols(n, 1200, 600);
            let rows = (n + c - 1) / c;
            let (w, h) = (1200.0 / c as f64, 600.0 / rows as f64);
            assert!((w / h).max(h / w) < 2.0, "n={n} cols={c} rows={rows}");
        }
    }

    #[test]
    fn rates_switch_units_like_windows() {
        assert_eq!(rate(0.0), "0 Кбит/с");
        assert_eq!(rate(0.4), "0 Кбит/с");
        assert_eq!(rate(8.0), "8,0 Кбит/с");
        assert_eq!(rate(999.0), "999 Кбит/с");
        assert_eq!(rate(1500.0), "1,5 Мбит/с");
        assert_eq!(rate(300_668.0), "301 Мбит/с"); // the numbers from #457, on a gigabit link
        assert_eq!(rate(530_544.0), "531 Мбит/с");
        assert_eq!(rate(2_500_000.0), "2,5 Гбит/с");
    }

    fn nic(name: &str) -> NicState {
        NicState { name: name.into(), rx: 0.0, tx: 0.0, bw: 1e9, s_rx: Default::default(), s_tx: Default::default() }
    }

    fn disk(number: u32, letters: &str) -> DiskState {
        DiskState {
            number,
            letters: letters.into(),
            info: crate::hw::DiskInfo { number, model: "TEST_DISK".into(), kind: "HDD".into(), bus: "SATA".into(), capacity: 2 << 40, formatted: 0 },
            formatted: 1 << 40,
            active: 0.0,
            rd: 0.0,
            wr: 0.0,
            ms: 0.0,
            s_active: Default::default(),
            s_rd: Default::default(),
            s_wr: Default::default(),
        }
    }

    fn gpu(name: &str, vendor: u32) -> GpuState {
        GpuState {
            adapter: crate::gpu::Adapter { name: name.into(), vendor, luid: (vendor, 0), dedicated: 4 << 30, shared: 8 << 30, dx: "DirectX 12 (FL 12_1)".into(), location: "PCI-шина 0, устройство 2, функция 0".into(), npu: false, software: false },
            reg: Default::default(),
            util: 0.0,
            ded_used: 0,
            shr_used: 0,
            temp: Some(55.0),
            series: Default::default(),
        }
    }

    #[test]
    fn several_disks_adapters_and_gpus_get_their_own_items() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![disk(0, "C:"), disk(1, "D: E:"), disk(2, "")];
        d.nics = vec![nic("Intel Wi-Fi 6 AX200"), nic("Realtek PCIe GbE Family Controller"), nic("Qualcomm Wireless 802.11ac")];
        d.gpus = vec![gpu("Intel UHD Graphics", 0x8086), gpu("AMD Radeon RX", 0x1002)];
        let items = perf_items(&d);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["ЦП", "Память", "Диск 0 (C:)", "Диск 1 (D: E:)", "Диск 2", "Wi-Fi", "Ethernet", "Wi-Fi 2", "GPU 0", "GPU 1"]);
        assert_eq!(perf_kinds(&d).len(), items.len());
        // у каждого GPU — свои сведения: DirectX, расположение и температура (в том числе не NVIDIA)
        let g1 = items.last().unwrap();
        assert!(g1.facts.iter().any(|f| f.0.contains("DirectX") && f.1.contains("12")));
        assert!(g1.facts.iter().any(|f| f.0.contains("расположение") && f.1.contains("PCI")));
        assert!(g1.line2.contains("55 °C"));
        // второй диск — не системный
        let d1 = &items[3];
        assert!(d1.facts.iter().any(|f| f.0.contains("Системный") && f.1 == "Нет"));
        assert_eq!(conn_name("Bluetooth Device (Personal Area Network)"), "Bluetooth");
        assert_eq!(conn_name("Realtek RTL8852BE WiFi 6 PCIe Adapter"), "Wi-Fi");
        for vpn in ["WireGuard Tunnel", "Wintun Userspace Tunnel", "TAP-Windows Adapter V9"] { assert_eq!(conn_name(vpn), "Виртуальный адаптер"); }
    }

    #[test]
    fn an_npu_has_a_page_of_its_own_and_leaves_the_gpus_alone() {
        let mut d = Data::new(crate::store::Settings::default());
        let mut npu = gpu("NPU Compute Accelerator Device", 0);
        (npu.adapter.npu, npu.util) = (true, 42.0);
        d.gpus = vec![gpu("AMD Radeon 880M", 0x1002), npu];
        let items = perf_items(&d);
        let (g, n) = (&items[items.len() - 2], &items[items.len() - 1]);
        assert_eq!((g.title.as_str(), g.graphs.len()), ("GPU 0", 6));
        assert_eq!((n.title.as_str(), n.line2.as_str(), n.graphs.len()), ("NPU 0", "42%", 2));
        assert_eq!(perf_metrics(&d, n.kind), n.metrics());
    }

    #[test]
    fn hidden_gpus_are_skipped_with_contiguous_numbering_and_intact_indices() {
        let mut d = Data::new(crate::store::Settings::default());
        let mut gv = gpu("GameViewer Virtual Display Adapter", 0);
        gv.adapter.dedicated = 0;
        let mut rdp = gpu("Microsoft Remote Display Adapter", 0);
        rdp.adapter.dedicated = 0;
        d.gpus = vec![
            gv,
            gpu("AMD Radeon(TM) 610M", 0x1002),
            rdp,
            gpu("NVIDIA GeForce RTX 4090 Laptop GPU", 0x10DE),
        ];

        // Hide the two virtual adapters via hide_virtual_gpu: remaining GPUs keep raw indices 1 and 3,
        // while titles are contiguously numbered GPU 0 and GPU 1.
        d.cfg.hide_virtual_gpu = true;
        let kinds = perf_kinds(&d);
        assert_eq!(kinds, [PerfKind::Cpu, PerfKind::Mem, PerfKind::Gpu(1), PerfKind::Gpu(3)]);
        let items = perf_items(&d);
        let gpu_items: Vec<(&str, &str, PerfKind)> = items
            .iter()
            .filter(|it| matches!(it.kind, PerfKind::Gpu(_)))
            .map(|it| (it.title.as_str(), it.device.as_str(), it.kind))
            .collect();
        assert_eq!(
            gpu_items,
            [
                ("GPU 0", "AMD Radeon(TM) 610M", PerfKind::Gpu(1)),
                ("GPU 1", "NVIDIA GeForce RTX 4090 Laptop GPU", PerfKind::Gpu(3)),
            ]
        );
        // Selecting a hidden GPU index safely falls back to CPU in perf_metrics and perf_items_for.
        assert_eq!(perf_metrics(&d, PerfKind::Gpu(0)), perf_metrics(&d, PerfKind::Cpu));
        let partial = perf_items_for(&d, Some(PerfKind::Gpu(0)));
        assert_eq!(partial.len(), 4);
        assert!(!partial[0].stats.is_empty());

        // Unhiding restores all 4 adapters immediately without re-enumeration.
        d.cfg.hide_virtual_gpu = false;
        assert_eq!(perf_kinds(&d).len(), 6);
        assert_eq!(d.gpus.len(), 4);
    }

    #[test]
    fn driver_date_is_converted_to_russian_order() {
        assert_eq!(ru_date("10-19-2026"), "19.10.2026");
        assert_eq!(ru_date("garbage"), "garbage");
    }

    #[test]
    fn perf_metrics_match_built_perf_items_for_every_kind() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![disk(0, "C:")];
        d.nics = vec![nic("Realtek PCIe GbE Family Controller")];
        d.gpus = vec![gpu("AMD Radeon(TM) Graphics", 0x1002)];
        let dimm = |kind: &'static str, mfr: &str| crate::hw::Dimm {
            size_mb: 8192,
            form: "DIMM",
            kind,
            speed: 3200,
            cfg_speed: 3200,
            locator: "DIMM_A1".into(),
            mfr: mfr.into(),
        };
        for cpu_graph in [0u8, 1] {
            d.cfg.cpu_graph = cpu_graph;
            d.series.cores = if cpu_graph == 1 { vec![VecDeque::new(); 4] } else { vec![] };
            for (dimms, expected_mem_facts) in [
                (vec![], 0),
                (vec![dimm("", "")], 4),
                (vec![dimm("DDR4", "")], 5),
                (vec![dimm("DDR4", "Crucial")], 6),
            ] {
                d.hw_mem = crate::hw::MemHw { dimms, slots: 2 };
                assert_eq!(perf_metrics(&d, PerfKind::Mem).facts_count, expected_mem_facts);
                for item in perf_items(&d) {
                    assert_eq!(perf_metrics(&d, item.kind), item.metrics(), "mismatch for {:?} cpu_graph={cpu_graph}", item.kind);
                }
            }
        }
    }

    #[test]
    fn perf_layout_reaches_all_rows_across_window_sizes_and_dpi() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![disk(0, "D:")];
        d.nics = vec![nic("Realtek PCIe GbE Family Controller")];
        d.gpus = vec![gpu("AMD Radeon(TM) Graphics", 0x1002)];
        let kinds = perf_kinds(&d);

        // Restored (~870x565), default (1000x740), intermediate (1280x800), and maximized (1920x1040) across 100%-200% DPI.
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let px = |v: f64| (v * scale).round() as i32;
            for (win_w, win_h, nav_open) in [(870.0, 565.0, false), (870.0, 565.0, true), (1000.0, 740.0, false), (1280.0, 800.0, false), (1920.0, 1040.0, false)] {
                let cw = px(win_w - 16.0);
                let ch = px(win_h - 39.0);
                let nav_w = px(if nav_open { NAV_W_OPEN } else { NAV_W });
                let body = R::new(nav_w, px(BAND_H), cw, ch);
                let list_w = px(268.0).min((body.w() / 3).max(px(200.0)));
                let vp = R::new(body.l + list_w + px(24.0), body.t + px(16.0), body.r - px(24.0), body.b - px(12.0));

                for &kind in &kinds {
                    let pl = perf_layout(vp, scale, perf_metrics(&d, kind));
                    assert!(pl.content_h >= 0 && pl.max_scroll >= 0);
                    // Scrolling to max_scroll must bring the bottom of the last stat/fact inside the viewport.
                    assert!(pl.last_bottom - pl.max_scroll <= vp.b, "clipped {kind:?} at {win_w}x{win_h} scale={scale}");
                    // 2-column stats must stay within the viewport horizontally even when nav is expanded,
                    // and never intrude into the facts column in side-by-side mode.
                    let right_col_l = vp.l + (pl.stat_cols as i32 - 1) * (pl.col_w + pl.col_gap);
                    assert!(right_col_l < pl.stats_r && pl.stats_r <= vp.r, "stat col off-screen for {kind:?} at {win_w}x{win_h} nav_open={nav_open}");
                    if pl.side_by_side {
                        assert!(pl.stats_r < pl.facts_x, "stats right edge overlaps facts for {kind:?} at {win_w}x{win_h} scale={scale}");
                    } else {
                        assert_eq!(pl.stats_r, vp.r);
                    }
                    // At 870x565, CPU, Disk, and GPU overflow vertically and therefore expose scroll range.
                    if win_w == 870.0 && win_h == 565.0 && !nav_open && matches!(kind, PerfKind::Cpu | PerfKind::Disk(_) | PerfKind::Gpu(_)) {
                        assert!(pl.max_scroll > 0, "expected scroll for {kind:?} at 870x565 scale={scale}");
                        assert!(!pl.side_by_side);
                    }
                    // Maximized 1920x1040 places facts beside stats and fits without needing a scrollbar.
                    if win_w == 1920.0 && win_h == 1040.0 {
                        assert!(pl.side_by_side, "expected side-by-side facts for {kind:?} when maximized");
                        assert_eq!(pl.max_scroll, 0, "maximized {kind:?} should fit without scrolling");
                    }
                }
            }
        }
    }

    #[test]
    fn painting_builds_details_for_the_selected_item_only() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![disk(0, "C:"), disk(1, "D:")];
        d.nics = vec![nic("Intel Wi-Fi 6 AX200"), nic("Realtek PCIe GbE Family Controller")];
        d.gpus = vec![gpu("Intel UHD Graphics", 0x8086), gpu("AMD Radeon RX", 0x1002)];
        let dimm = crate::hw::Dimm { size_mb: 8192, form: "DIMM", kind: "DDR4", speed: 3200, cfg_speed: 3200, locator: "DIMM_A1".into(), mfr: "Crucial".into() };
        d.hw_mem = crate::hw::MemHw { dimms: vec![dimm], slots: 2 };
        d.cfg.cpu_graph = 1;
        d.series.cores = vec![VecDeque::new(); 8];
        let pairs = |items: &[PerfItem]| items.iter().map(|i| i.stats.len() + i.facts.len()).sum::<usize>();
        let full = perf_items(&d);
        // CPU 6+8, memory 6+6, two disks 4+5, two adapters 2+3, two GPUs 4+5
        assert_eq!(pairs(&full), 72);
        assert_eq!(pairs(&perf_items_for(&d, Some(PerfKind::Disk(1)))), 9);
        for sel in perf_kinds(&d) {
            let part = perf_items_for(&d, Some(sel));
            assert_eq!(part.len(), full.len());
            for (p, f) in part.iter().zip(&full) {
                // what the list on the left draws is the same for every item
                assert_eq!((p.kind, &p.title, &p.line1, &p.line2, &p.thumb), (f.kind, &f.title, &f.line1, &f.line2, &f.thumb));
                assert_eq!((&p.graphs[0].series, p.graphs[0].ymax), (&f.graphs[0].series, f.graphs[0].ymax));
                if p.kind == sel {
                    assert_eq!((p.metrics(), p.graphs.len(), &p.big_title, &p.device), (f.metrics(), f.graphs.len(), &f.big_title, &f.device));
                    if sel != PerfKind::Cpu {
                        // the CPU's up time may tick between the two builds
                        assert_eq!((&p.stats, &p.facts, &p.composition), (&f.stats, &f.facts, &f.composition), "{sel:?}");
                    }
                } else {
                    assert!(p.stats.is_empty() && p.facts.is_empty() && p.composition.is_none(), "{:?} built for {sel:?}", p.kind);
                }
            }
        }
        // a device that is gone: the painter shows the first item, the CPU, so that one gets its details
        let gone = perf_items_for(&d, Some(PerfKind::Gpu(9)));
        assert_eq!(gone[0].metrics(), full[0].metrics());
        assert_eq!(pairs(&gone), pairs(&full[..1]));
    }

    #[test]
    fn split_header_keeps_short_titles_and_labels_untruncated() {
        // "Disk 0 (D:)" (130 px) + "WHALEKOM SSD 256GB" (210 px) in 490 px: both fit cleanly
        let (lr, rl) = split_header(0, 490, 130, 210, 12);
        assert!(lr >= 130 && 490 - rl >= 210 && rl - lr == 12);
        // "Dedicated GPU memory usage" (175 px) + "1.0 GB" (40 px) in 240 px: both fit cleanly
        let (lr, rl) = split_header(0, 240, 175, 40, 8);
        assert!(lr >= 175 && 240 - rl >= 40 && rl - lr == 8);
        // Overflow on left while right is small: right stays intact, left gets all remaining width
        let (lr, rl) = split_header(0, 240, 220, 40, 8);
        assert_eq!((lr, rl), (192, 200));
        // Overflow on both sides: splits evenly without overlap
        let (lr, rl) = split_header(0, 490, 300, 300, 12);
        assert_eq!((lr, rl), (239, 251));
    }

    #[test]
    fn tray_desc_follows_toggle_shortcut() {
        use winrust_common::shortcuts::{Action, MOD_ALT, MOD_CONTROL, NONE, Shortcut};
        assert!(tray_desc(Action::TaskmgrToggle.default()).contains("Ctrl+Alt+T"));
        assert!(tray_desc(Shortcut::new(MOD_CONTROL | MOD_ALT, b'M' as u32)).contains("Ctrl+Alt+M"));
        let off = tray_desc(NONE);
        assert!(!off.contains("Ctrl+Alt+T") && !off.contains("none"), "{off}");
    }

    #[test]
    fn cpu_perf_views_cover_all_modes_and_kernel_times() {
        let mut d = Data::new(crate::store::Settings::default());
        d.refresh();
        let g = gather(&d.sources());
        d.apply(g);
        assert!(!d.cpu_brand.is_empty() && d.cpu_count > 0);
        assert!(!d.series.cores.is_empty() && d.series.cores.len() == d.series.core_kernel.len());
        let logical = d.cpu_count.to_string();
        for cpu_graph in [0u8, 1, 2] {
            for kernel_times in [false, true] {
                for summary in [false, true] {
                    d.cfg.cpu_graph = cpu_graph;
                    d.cfg.kernel_times = kernel_times;
                    d.cfg.summary = summary;
                    for items in [perf_items(&d), perf_items_for(&d, Some(PerfKind::Cpu))] {
                        let cpu = &items[0];
                        assert_eq!(cpu.kind, PerfKind::Cpu);
                        if cpu_graph == 1 {
                            assert_eq!(cpu.layout, GLayout::Tiles);
                            assert_eq!(cpu.graphs.len(), d.series.cores.len());
                        } else {
                            assert_eq!(cpu.layout, GLayout::Single);
                            assert_eq!(cpu.graphs.len(), 1);
                        }
                        assert!(cpu.graphs.iter().all(|gr| gr.shade.is_some() == kernel_times));
                        assert!(cpu.thumb.is_some());
                        assert_eq!(cpu.device, d.cpu_brand);
                        assert!(cpu.facts.iter().any(|(_, v)| v == &logical));
                        assert_eq!(perf_metrics(&d, PerfKind::Cpu), cpu.metrics());
                    }
                }
            }
        }
    }
}
