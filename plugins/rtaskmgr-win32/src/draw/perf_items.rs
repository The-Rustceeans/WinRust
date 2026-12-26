use crate::{data::*, model::*, ui::*};
use std::collections::{HashMap, VecDeque};
use super::{GLayout, GraphSpec, PerfItem, PerfKind, graph::round_max, mem_dimm_facts, perf_names::conn_name, perf_kinds, ru_date, series_color};

pub(super) fn gb(b: u64) -> String {
    tf!("{} ГБ", "{} GB", ar: "{} GB", ja: "{} GB", pt: "{} GB", zh: "{} GB", es: "{} GB", fr: "{} Go", tw: "{} GB", uk: "{} ГБ", pl: "{} GB", dec(b as f64 / 1_073_741_824.0, 1))
}

/// A network rate as Windows' Task Manager writes it: Kbps below 1000, then Mbps, then Gbps. "530544 Kbps" on a gigabit
/// link was hard to hold against its speed (#457).
pub(super) fn rate(kbps: f32) -> String {
    let (v, k) = if kbps >= 1e6 { (kbps / 1e6, 2) } else if kbps >= 1e3 { (kbps / 1e3, 1) } else { (kbps, 0) };
    let n = if k == 0 && v < 1.0 { "0".to_string() } else { dec(v as f64, if v < 100.0 { 1 } else { 0 }) };
    match k {
        0 => tf!("{} Кбит/с", "{} Kbps", ar: "{} Kbps", ja: "{} Kbps", pt: "{} Kbps", zh: "{} Kbps", es: "{} Kbps", de: "{} Kbit/s", tw: "{} Kbps", uk: "{} Кбіт/с", pl: "{} Kb/s", n),
        1 => tf!("{} Мбит/с", "{} Mbps", ar: "{} Mbps", ja: "{} Mbps", pt: "{} Mbps", zh: "{} Mbps", es: "{} Mbps", de: "{} Mbit/s", fr: "{} Mbit/s", tw: "{} Mbps", uk: "{} Мбіт/с", pl: "{} Mb/s", n),
        _ => tf!("{} Гбит/с", "{} Gbps", ar: "{} Gbps", ja: "{} Gbps", pt: "{} Gbps", zh: "{} Gbps", es: "{} Gbps", de: "{} Gbit/s", fr: "{} Gbit/s", tw: "{} Gbps", uk: "{} Гбіт/с", pl: "{} Gb/s", n),
    }
}

/// One item per `perf_kinds`. `Some(kind)` builds stats, facts and composition for that item only: the list on the left draws the rest.
pub fn perf_items_for<'a>(d: &'a Data, only: Option<PerfKind>) -> Vec<PerfItem<'a>> {
    let dark = crate::ui::current_theme(d.cfg.theme != 0 && (d.cfg.theme == 1 || crate::sys::system_dark())).dark;
    let col = |i| series_color(i, dark);
    let s = &d.series;
    let last = |q: &VecDeque<f32>| q.back().copied().unwrap_or(0.0);
    let total = d.mem_total;
    let used = d.mem_used;
    let m = &d.meminfo;
    let gspec = |label: &str, right: &str, q, color, ymax| GraphSpec { label: label.into(), right: right.into(), series: vec![(q, color)], shade: None, ymax, tag: None };
    let kinds = perf_kinds(d);
    let only = only.map(|k| if kinds.contains(&k) { k } else { PerfKind::Cpu }); // a kind that is gone shows the CPU, as the painter does
    let mut v = vec![];

    // для одинаковых названий подключений добавляем номер: «Wi-Fi», «Wi-Fi 2»
    let nic_titles: Vec<String> = {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        d.nics
            .iter()
            .map(|n| {
                let c = conn_name(&n.name);
                let k = seen.entry(c).or_insert(0);
                *k += 1;
                if *k > 1 { format!("{c} {k}") } else { c.to_string() }
            })
            .collect()
    };

    for kind in kinds {
        let full = only.is_none_or(|k| k == kind);
        match kind {
            PerfKind::Cpu => v.push(super::perf_cpu::item(d, dark, full)),

            PerfKind::Mem => {
                let avail = total.saturating_sub(used);
                let mh = &d.hw_mem;
                let kind_txt = mh.kind();
                let reserved = (mh.installed_mb() * 1_048_576).saturating_sub(total);
                let compressed = if !full { 0 } else { d.procs.iter().find(|p| p.name.eq_ignore_ascii_case("Memory Compression")).map_or(0, |p| p.mem) };
                let cached = if d.sample.mem_modified + d.sample.mem_standby > 0 { d.sample.mem_modified + d.sample.mem_standby } else { m.cache };
                let mut facts: Vec<(String, String)> = vec![];
                if let Some((kind_txt, mfr)) = mem_dimm_facts(mh).filter(|_| full) {
                    facts.push((t!("Скорость:", "Speed:", ar: "السرعة:", ja: "速度:", pt: "Velocidade:", zh: "速度：", es: "Velocidad:", de: "Geschwindigkeit:", fr: "Vitesse :", tr: "Hız:", tw: "速度：", uk: "Швидкість:", pl: "Szybkość:").into(), tf!("{} МТ/с", "{} MT/s", ar: "{} MT/s", ja: "{} MT/秒", pt: "{} MT/s", zh: "{} MT/s", es: "{} MT/s", tr: "{} MT/sn", tw: "{} MT/s", uk: "{} МТ/с", pl: "{} MT/s", mh.speed())));
                    facts.push((t!("Использовано слотов:", "Slots used:", ar: "الفتحات المستخدمة:", ja: "使用中のスロット:", pt: "Slots usados:", zh: "已用插槽：", es: "Ranuras usadas:", de: "Verwendete Steckplätze:", fr: "Emplacements utilisés :", tr: "Kullanılan yuvalar:", tw: "已使用插槽：", uk: "Використано слотів:", pl: "Użyte gniazda:").into(), tf!("{} из {}", "{} of {}", ar: "{} من {}", ja: "{} / {}", pt: "{} de {}", zh: "{} / {}", es: "{} de {}", de: "{} von {}", fr: "{} sur {}", tr: "{} / {}", tw: "{} / {}", uk: "{} із {}", pl: "{} z {}", mh.dimms.len(), mh.slots.max(mh.dimms.len() as u32))));
                    facts.push((t!("Форм-фактор:", "Form factor:", ar: "عامل الشكل:", ja: "フォーム ファクター:", pt: "Formato:", zh: "外形规格：", es: "Factor de forma:", de: "Formfaktor:", fr: "Format :", tr: "Biçim faktörü:", tw: "外型規格：", uk: "Формфактор:", pl: "Format:").into(), mh.form().into()));
                    facts.push((t!("Зарезервировано аппаратурой:", "Hardware reserved:", ar: "محجوز للأجهزة:", ja: "ハードウェア予約済み:", pt: "Reservada para hardware:", zh: "硬件保留：", es: "Reservada para hardware:", de: "Von Hardware reserviert:", fr: "Réservée au matériel :", tr: "Donanıma ayrılmış:", tw: "硬體保留：", uk: "Зарезервовано апаратно:", pl: "Zarezerwowane sprzętowo:").into(), tf!("{} МБ", "{} MB", ar: "{} MB", ja: "{} MB", pt: "{} MB", zh: "{} MB", es: "{} MB", fr: "{} Mo", tw: "{} MB", uk: "{} МБ", pl: "{} MB", dec(reserved as f64 / 1_048_576.0, 0))));
                    if !kind_txt.is_empty() {
                        facts.push((t!("Тип:", "Type:", ar: "النوع:", ja: "種類:", pt: "Tipo:", zh: "类型：", es: "Tipo:", de: "Typ:", fr: "Type :", tr: "Tür:", tw: "類型：", uk: "Тип:", pl: "Typ:").into(), kind_txt.into()));
                    }
                    if let Some(mfr) = mfr {
                        facts.push((t!("Производитель:", "Manufacturer:", ar: "الشركة المصنّعة:", ja: "製造元:", pt: "Fabricante:", zh: "制造商：", es: "Fabricante:", de: "Hersteller:", fr: "Fabricant :", tr: "Üretici:", tw: "製造商：", uk: "Виробник:", pl: "Producent:").into(), mfr.into()));
                    }
                }
                let t = total.max(1) as f32;
                let (mut seg, mut parts): (Vec<(f32, Rgb)>, Vec<String>) = (vec![], vec![]);
                seg.push((used as f32 / t, col(1)));
                if full { parts.push(tf!("Используется {}", "In use {}", ar: "قيد الاستخدام {}", ja: "使用中 {}", pt: "Em uso {}", zh: "使用中 {}", es: "En uso {}", de: "In Verwendung {}", fr: "Utilisée {}", tr: "Kullanımda {}", tw: "使用中 {}", uk: "Використовується {}", pl: "W użyciu {}", gb(used))) }
                if full && d.sample.mem_modified > 0 {
                    seg.push((d.sample.mem_modified as f32 / t, col(1).lerp(Rgb(255, 255, 255), 0.25)));
                    parts.push(tf!("Изменено {}", "Modified {}", ar: "معدّل {}", ja: "変更済み {}", pt: "Modificada {}", zh: "已修改 {}", es: "Modificada {}", de: "Geändert {}", fr: "Modifiée {}", tr: "Değiştirildi {}", tw: "已修改 {}", uk: "Змінено {}", pl: "Zmodyfikowana {}", gb(d.sample.mem_modified)));
                }
                if full && d.sample.mem_standby > 0 {
                    seg.push(((d.sample.mem_standby.min(avail)) as f32 / t, col(1).lerp(Rgb(128, 128, 128), 0.6)));
                    parts.push(tf!("В режиме ожидания {}", "Standby {}", ar: "الاستعداد {}", ja: "スタンバイ {}", pt: "Em espera {}", zh: "备用 {}", es: "En espera {}", fr: "En attente {}", tr: "Beklemede {}", tw: "待命 {}", uk: "В очікуванні {}", pl: "Wstrzymana {}", gb(d.sample.mem_standby)));
                }
                if full && d.sample.mem_free > 0 {
                    parts.push(tf!("Свободно {}", "Free {}", ar: "الحر {}", ja: "空き {}", pt: "Livre {}", zh: "可用 {}", es: "Libre {}", de: "Frei {}", fr: "Libre {}", tr: "Boş {}", tw: "可用 {}", uk: "Вільно {}", pl: "Wolna {}", gb(d.sample.mem_free)));
                }
                v.push(PerfItem {
                    kind,
                    title: t!("Память", "Memory", ar: "الذاكرة", ja: "メモリ", pt: "Memória", zh: "内存", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", uk: "Пам'ять", pl: "Pamięć").into(),
                    line1: format!("{}/{} ({:.0}%)", dec(used as f64 / 1_073_741_824.0, 1), gb(total), d.mem_pct),
                    line2: String::new(),
                    graphs: vec![gspec(t!("Использование памяти", "Memory usage", ar: "استخدام الذاكرة", ja: "メモリ使用量", pt: "Uso de memória", zh: "内存使用量", es: "Uso de memoria", de: "Arbeitsspeicherauslastung", fr: "Utilisation de la mémoire", tr: "Bellek kullanımı", tw: "記憶體使用量", uk: "Використання пам'яті", pl: "Użycie pamięci"), &gb(total), &s.mem, col(1), 100.0)],
                    layout: GLayout::Single,
                    big_title: t!("Память", "Memory", ar: "الذاكرة", ja: "メモリ", pt: "Memória", zh: "内存", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", uk: "Пам'ять", pl: "Pamięć").into(),
                    device: if kind_txt.is_empty() { gb(total) } else { format!("{} {}", gb(total), kind_txt) },
                    stats: if !full { vec![] } else { vec![
                        (if compressed > 0 { t!("Используется (сжато)", "In use (compressed)", ar: "قيد الاستخدام (مضغوط)", ja: "使用中 (圧縮)", pt: "Em uso (comprimida)", zh: "使用中（已压缩）", es: "En uso (comprimida)", de: "In Verwendung (komprimiert)", fr: "Utilisée (compressée)", tr: "Kullanımda (sıkıştırılmış)", tw: "使用中（已壓縮）", uk: "Використовується (стиснуто)", pl: "W użyciu (skompresowana)") } else { t!("Используется", "In use", ar: "قيد الاستخدام", ja: "使用中", pt: "Em uso", zh: "使用中", es: "En uso", de: "In Verwendung", fr: "Utilisée", tr: "Kullanımda", tw: "使用中", uk: "Використовується", pl: "W użyciu") }.into(), if compressed > 0 { format!("{} ({})", gb(used), gb(compressed)) } else { gb(used) }),
                        (t!("Доступно", "Available", ar: "متوفر", ja: "利用可能", pt: "Disponível", zh: "可用", es: "Disponible", de: "Verfügbar", fr: "Disponible", tr: "Kullanılabilir", tw: "可用", uk: "Доступно", pl: "Dostępna").into(), gb(avail)),
                        (t!("Выделено", "Committed", ar: "مُثبّت", ja: "コミット済み", pt: "Confirmada", zh: "已提交", es: "Confirmada", de: "Zugesichert", fr: "Validée", tr: "Taahhüt edilen", tw: "已認可", uk: "Виділено", pl: "Zadeklarowana").into(), format!("{}/{}", dec(m.commit_total as f64 / 1_073_741_824.0, 1), gb(m.commit_limit))),
                        (t!("Кэшировано", "Cached", ar: "مخزّن مؤقتًا", ja: "キャッシュ済み", pt: "Em cache", zh: "已缓存", es: "En caché", de: "Zwischengespeichert", fr: "En cache", tr: "Önbelleğe alınmış", tw: "已快取", uk: "Кешовано", pl: "W pamięci podręcznej").into(), gb(cached)),
                        (t!("Выгружаемый пул", "Paged pool", ar: "تجمع مقسّم إلى صفحات", ja: "ページ プール", pt: "Pool paginado", zh: "分页池", es: "Grupo paginado", de: "Ausgelagerter Pool", fr: "Pool paginé", tr: "Sayfalanabilir havuz", tw: "分頁集區", uk: "Вивантажуваний пул", pl: "Pula stronicowana").into(), tf!("{} МБ", "{} MB", ar: "{} MB", ja: "{} MB", pt: "{} MB", zh: "{} MB", es: "{} MB", fr: "{} Mo", tw: "{} MB", uk: "{} МБ", pl: "{} MB", dec(m.paged as f64 / 1_048_576.0, 0))),
                        (t!("Невыгружаемый пул", "Non-paged pool", ar: "تجمع غير مقسّم إلى صفحات", ja: "非ページ プール", pt: "Pool não paginado", zh: "非分页池", es: "Grupo no paginado", de: "Nicht ausgelagerter Pool", fr: "Pool non paginé", tr: "Sayfalanamayan havuz", tw: "非分頁集區", uk: "Невивантажуваний пул", pl: "Pula niestronicowana").into(), tf!("{} МБ", "{} MB", ar: "{} MB", ja: "{} MB", pt: "{} MB", zh: "{} MB", es: "{} MB", fr: "{} Mo", tw: "{} MB", uk: "{} МБ", pl: "{} MB", dec(m.nonpaged as f64 / 1_048_576.0, 0))),
                    ] },
                    stat_cols: 2,
                    facts,
                    thumb: None,
                    composition: full.then(|| (tf!("Состав памяти: {}", "Memory composition: {}", ar: "تكوين الذاكرة: {}", ja: "メモリの構成: {}", pt: "Composição da memória: {}", zh: "内存构成：{}", es: "Composición de la memoria: {}", de: "Speicherzusammensetzung: {}", fr: "Composition de la mémoire : {}", tr: "Bellek bileşimi: {}", tw: "記憶體組成：{}", uk: "Склад пам'яті: {}", pl: "Skład pamięci: {}", parts.join(" · ")), seg)),
                    legend: vec![],
                    indent: 0,
                });
            }

            PerfKind::Disk(i) => v.push(super::perf_disk::disk_item(d, i, None, col(2), full)),
            PerfKind::Pool(p) => v.push(super::perf_disk::pool_item(d, p, col(2), full)),
            PerfKind::PoolMember(p, i) => v.push(super::perf_disk::disk_item(d, i, Some(p), col(2), full)),

            PerfKind::Nic(i) => {
                let n = &d.nics[i];
                let title = nic_titles[i].clone();
                let (rx, tx) = (last(&n.s_rx), last(&n.s_tx));
                let ymax = round_max(n.s_rx.iter().chain(n.s_tx.iter()).cloned().fold(0.0f32, f32::max), 1000.0);
                let conn = conn_name(&n.name);
                v.push(PerfItem {
                    kind,
                    title: title.clone(),
                    line1: conn.into(),
                    line2: tf!("О: {} П: {}", "S: {} R: {}", ar: "S: {} R: {}", ja: "送: {} 受: {}", pt: "E: {} R: {}", zh: "发送：{} 接收：{}", es: "Env.: {} Rec.: {}", fr: "E : {} R : {}", tw: "傳送：{} 接收：{}", uk: "В: {} О: {}", pl: "W: {} O: {}", rate(tx), rate(rx)),
                    graphs: vec![GraphSpec { label: t!("Пропускная способность", "Throughput", ar: "الإنتاجية", ja: "スループット", pt: "Taxa de transferência", zh: "吞吐量", es: "Rendimiento", de: "Durchsatz", fr: "Débit", tr: "Verim", tw: "輸送量", uk: "Пропускна здатність", pl: "Przepustowość").into(), right: rate(ymax), series: vec![(&n.s_rx, col(3)), (&n.s_tx, col(3).lerp(Rgb(255, 255, 255), 0.4))], shade: None, ymax, tag: None }],
                    layout: GLayout::Single,
                    big_title: title,
                    device: n.name.clone(),
                    stats: if !full { vec![] } else { vec![(t!("Отправка", "Send", ar: "إرسال", ja: "送信", pt: "Enviar", zh: "发送", es: "Enviar", de: "Senden", fr: "Envoyés", tr: "Gönder", tw: "傳送", uk: "Надсилання", pl: "Wysyłanie").into(), rate(tx)), (t!("Получение", "Receive", ar: "تلقّي", ja: "受信", pt: "Receber", zh: "接收", es: "Recibir", de: "Empfangen", fr: "Reçus", tr: "Al", tw: "接收", uk: "Отримання", pl: "Odbieranie").into(), rate(rx))] },
                    stat_cols: 2,
                    facts: if !full { vec![] } else { vec![(t!("Имя адаптера:", "Adapter name:", ar: "اسم المحوّل:", ja: "アダプター名:", pt: "Nome do adaptador:", zh: "适配器名称：", es: "Nombre del adaptador:", de: "Adaptername:", fr: "Nom de l’adaptateur :", tr: "Bağdaştırıcı adı:", tw: "介面卡名稱：", uk: "Назва адаптера:", pl: "Nazwa karty:").into(), n.name.clone()), (t!("Тип подключения:", "Connection type:", ar: "نوع الاتصال:", ja: "接続の種類:", pt: "Tipo de conexão:", zh: "连接类型：", es: "Tipo de conexión:", de: "Verbindungstyp:", fr: "Type de connexion :", tr: "Bağlantı türü:", tw: "連線類型：", uk: "Тип підключення:", pl: "Typ połączenia:").into(), conn.into()), (t!("Скорость канала:", "Link speed:", ar: "سرعة الارتباط:", ja: "リンク速度:", pt: "Velocidade do link:", zh: "链接速度：", es: "Velocidad de vínculo:", de: "Verbindungsgeschwindigkeit:", fr: "Vitesse de liaison :", tr: "Bağlantı hızı:", tw: "連結速度：", uk: "Швидкість каналу:", pl: "Szybkość łącza:").into(), tf!("{:.0} Мбит/с", "{:.0} Mbps", ar: "{:.0} Mbps", ja: "{:.0} Mbps", pt: "{:.0} Mbps", zh: "{:.0} Mbps", es: "{:.0} Mbps", de: "{:.0} Mbit/s", fr: "{ :.0} Mbps", tw: "{:.0} Mbps", uk: "{:.0} Мбіт/с", pl: "{:.0} Mb/s", n.bw / 1e6))] },
                    thumb: None,
                    composition: None,
                    legend: vec![],
                    indent: 0,
                });
            }
            PerfKind::Gpu(i) if d.gpus[i].adapter.npu => v.push(super::perf_npu::item(d, i, col(4), full)),
            PerfKind::Gpu(i) => {
                let g = &d.gpus[i];
                let a = &g.adapter;
                let vram = a.dedicated.max(g.reg.vram);
                let shared_total = a.shared;
                let temp = g.temp.map(|t| format!("{} °C", dec(t as f64, 0)));
                let name = a.name.clone();
                let title = format!("GPU {i}");
                let vram_mb = (vram >> 20).max(1) as f32;
                v.push(PerfItem {
                    kind,
                    title: title.clone(),
                    line1: name.clone(),
                    line2: match &temp {
                        Some(t) => format!("{:.0}% ({t})", g.util),
                        None => format!("{:.0}%", g.util),
                    },
                    graphs: vec![
                        gspec("3D", "100%", &g.series.g3d, col(4), 100.0),
                        gspec(t!("Копирование", "Copy", ar: "نسخ", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copia", de: "Kopieren", fr: "Copie", tr: "Kopyala", tw: "複製", uk: "Копіювання", pl: "Kopiuj"), "100%", &g.series.gcopy, col(4), 100.0),
                        gspec(t!("Видеокодирование", "Video encode", ar: "ترميز الفيديو", ja: "ビデオ エンコード", pt: "Codificação de vídeo", zh: "视频编码", es: "Codificación de video", de: "Videocodierung", fr: "Encodage vidéo", tr: "Video kodlama", tw: "視訊編碼", uk: "Кодування відео", pl: "Kodowanie wideo"), "100%", &g.series.genc, col(4), 100.0),
                        gspec(t!("Видеодекодирование", "Video decode", ar: "فك ترميز الفيديو", ja: "ビデオ デコード", pt: "Decodificação de vídeo", zh: "视频解码", es: "Decodificación de video", de: "Videodecodierung", fr: "Décodage vidéo", tr: "Video çözme", tw: "視訊解碼", uk: "Декодування відео", pl: "Dekodowanie wideo"), "100%", &g.series.gdec, col(4), 100.0),
                        gspec(t!("Использование выделенной памяти GPU", "Dedicated GPU memory usage", ar: "استخدام ذاكرة GPU المخصصة", ja: "専用 GPU メモリ使用量", pt: "Uso de memória dedicada da GPU", zh: "专用 GPU 内存使用量", es: "Uso de memoria de GPU dedicada", de: "Auslastung des dedizierten GPU-Speichers", fr: "Utilisation de la mémoire dédiée du GPU", tr: "Ayrılmış GPU belleği kullanımı", tw: "專用 GPU 記憶體使用量", uk: "Використання виділеної пам'яті GPU", pl: "Użycie dedykowanej pamięci GPU"), &gb(vram), &g.series.ded, col(4), vram_mb),
                        gspec(t!("Использование общей памяти GPU", "Shared GPU memory usage", ar: "استخدام ذاكرة GPU المشتركة", ja: "共有 GPU メモリ使用量", pt: "Uso de memória compartilhada da GPU", zh: "共享 GPU 内存使用量", es: "Uso de memoria de GPU compartida", de: "Auslastung des gemeinsam genutzten GPU-Speichers", fr: "Utilisation de la mémoire partagée du GPU", tr: "Paylaşılan GPU belleği kullanımı", tw: "共用 GPU 記憶體使用量", uk: "Використання спільної пам'яті GPU", pl: "Użycie współdzielonej pamięci GPU"), &gb(shared_total), &g.series.shr, col(4), (shared_total >> 20).max(1) as f32),
                    ],
                    layout: GLayout::Grid,
                    big_title: title,
                    device: name.clone(),
                    stats: if !full { vec![] } else { vec![
                        (t!("Использование", "Utilization", ar: "الاستخدام", ja: "使用率", pt: "Utilização", zh: "利用率", es: "Uso", de: "Auslastung", fr: "Utilisation", tr: "Kullanım", tw: "使用率", uk: "Використання", pl: "Wykorzystanie").into(), format!("{:.0}%", g.util)),
                        (t!("Общая память GPU", "Shared GPU memory", ar: "ذاكرة GPU المشتركة", ja: "共有 GPU メモリ", pt: "Memória compartilhada da GPU", zh: "共享 GPU 内存", es: "Memoria de GPU compartida", de: "Gemeinsam genutzter GPU-Speicher", fr: "Mémoire partagée du GPU", tr: "Paylaşılan GPU belleği", tw: "共用 GPU 記憶體", uk: "Спільна пам'ять GPU", pl: "Współdzielona pamięć GPU").into(), format!("{}/{}", dec(g.shr_used as f64 / 1_073_741_824.0, 1), gb(shared_total))),
                        (t!("Память GPU", "GPU memory", ar: "ذاكرة GPU", ja: "GPU メモリ", pt: "Memória da GPU", zh: "GPU 内存", es: "Memoria de GPU", de: "GPU-Speicher", fr: "Mémoire du GPU", tr: "GPU belleği", tw: "GPU 記憶體", uk: "Пам'ять GPU", pl: "Pamięć GPU").into(), format!("{}/{}", dec((g.ded_used + g.shr_used) as f64 / 1_073_741_824.0, 1), gb(vram + shared_total))),
                        (t!("Температура GPU", "GPU temperature", ar: "درجة حرارة GPU", ja: "GPU 温度", pt: "Temperatura da GPU", zh: "GPU 温度", es: "Temperatura de la GPU", de: "GPU-Temperatur", fr: "Température du GPU", tr: "GPU sıcaklığı", tw: "GPU 溫度", uk: "Температура GPU", pl: "Temperatura GPU").into(), temp.clone().unwrap_or_else(|| "—".into())),
                    ] },
                    stat_cols: 2,
                    facts: if !full { vec![] } else {
                        let dash = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
                        vec![
                            (t!("Выделенная память GPU:", "Dedicated GPU memory:", ar: "ذاكرة GPU المخصصة:", ja: "専用 GPU メモリ:", pt: "Memória dedicada da GPU:", zh: "专用 GPU 内存：", es: "Memoria de GPU dedicada:", de: "Dedizierter GPU-Speicher:", fr: "Mémoire dédiée du GPU :", tr: "Ayrılmış GPU belleği:", tw: "專用 GPU 記憶體：", uk: "Виділена пам'ять GPU:", pl: "Dedykowana pamięć GPU:").into(), format!("{}/{}", dec(g.ded_used as f64 / 1_073_741_824.0, 1), gb(vram))),
                            (t!("Версия драйвера:", "Driver version:", ar: "إصدار برنامج التشغيل:", ja: "ドライバーのバージョン:", pt: "Versão do driver:", zh: "驱动程序版本：", es: "Versión del controlador:", de: "Treiberversion:", fr: "Version du pilote :", tr: "Sürücü sürümü:", tw: "驅動程式版本：", uk: "Версія драйвера:", pl: "Wersja sterownika:").into(), dash(&g.reg.driver_version)),
                            (t!("Дата разработки:", "Driver date:", ar: "تاريخ برنامج التشغيل:", ja: "ドライバーの日付:", pt: "Data do driver:", zh: "驱动程序日期：", es: "Fecha del controlador:", de: "Treiberdatum:", fr: "Date du pilote :", tr: "Sürücü tarihi:", tw: "驅動程式日期：", uk: "Дата драйвера:", pl: "Data sterownika:").into(), if g.reg.driver_date.is_empty() { "—".into() } else { ru_date(&g.reg.driver_date) }),
                            (t!("Версия DirectX:", "DirectX version:", ar: "إصدار DirectX:", ja: "DirectX のバージョン:", pt: "Versão do DirectX:", zh: "DirectX 版本：", es: "Versión de DirectX:", de: "DirectX-Version:", fr: "Version de DirectX :", tr: "DirectX sürümü:", tw: "DirectX 版本：", uk: "Версія DirectX:", pl: "Wersja DirectX:").into(), dash(&a.dx)),
                            (t!("Физическое расположение:", "Physical location:", ar: "الموقع الفعلي:", ja: "物理的な場所:", pt: "Local físico:", zh: "物理位置：", es: "Ubicación física:", de: "Physischer Standort:", fr: "Emplacement physique :", tr: "Fiziksel konum:", tw: "實體位置：", uk: "Фізичне розташування:", pl: "Lokalizacja fizyczna:").into(), dash(&a.location)),
                        ]
                    },
                    thumb: None,
                    composition: None,
                    legend: vec![],
                    indent: 0,
                });
            }
        }
    }
    v
}

