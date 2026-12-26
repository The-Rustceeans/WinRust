//! Performance page items for physical disks, StableBit DrivePool pools, and nested member disks.
use std::collections::VecDeque;
use crate::{data::*, model::*, ui::*};
use super::{GLayout, GraphSpec, PerfItem, PerfKind, graph::round_max, perf_items::gb, perf_names::{disk_title, pool_title}};

fn mb_s(x: f64) -> String {
    tf!("{} МБ/с", "{} MB/s", ja: "{} MB/秒", pt: "{} MB/s", zh: "{} MB/s", es: "{} MB/s", fr: "{} Mo/s", tr: "{} MB/sn", tw: "{} MB/s", uk: "{} МБ/с", it: "{} MB/s", dec(x / 1_048_576.0, 1))
}

fn disk_graphs<'a>(s_active: &'a VecDeque<f32>, s_rd: &'a VecDeque<f32>, s_wr: &'a VecDeque<f32>, color: Rgb) -> Vec<GraphSpec<'a>> {
    let xfer_max = round_max(s_rd.iter().chain(s_wr.iter()).cloned().fold(0.0f32, f32::max), 1.0);
    vec![
        GraphSpec {
            label: t!("Время активности", "Active time", ja: "アクティブな時間", pt: "Tempo ativo", zh: "活动时间", es: "Tiempo activo", de: "Aktive Zeit", fr: "Temps d’activité", tr: "Etkin süre", tw: "作用時間", uk: "Час активності", it: "Tempo di attività").into(),
            right: "100%".into(),
            series: vec![(s_active, color)],
            shade: None,
            ymax: 100.0,
            tag: None,
        },
        GraphSpec {
            label: t!("Скорость передачи данных", "Transfer rate", ja: "転送速度", pt: "Taxa de transferência", zh: "传输速率", es: "Velocidad de transferencia", de: "Übertragungsrate", fr: "Débit de transfert", tr: "Aktarım hızı", tw: "傳輸速率", uk: "Швидкість передавання даних", it: "Velocità di trasferimento").into(),
            right: tf!("{} МБ/с", "{} MB/s", ja: "{} MB/秒", pt: "{} MB/s", zh: "{} MB/s", es: "{} MB/s", fr: "{} Mo/s", tr: "{} MB/sn", tw: "{} MB/s", uk: "{} МБ/с", it: "{} MB/s", dec(xfer_max as f64, 0)),
            series: vec![(s_rd, color), (s_wr, color.lerp(Rgb(255, 255, 255), 0.45))],
            shade: None,
            ymax: xfer_max,
            tag: None,
        },
    ]
}

fn disk_stats(active: f32, ms: f32, rd: f64, wr: f64) -> Vec<(String, String)> {
    vec![
        (t!("Время активности", "Active time", ja: "アクティブな時間", pt: "Tempo ativo", zh: "活动时间", es: "Tiempo activo", de: "Aktive Zeit", fr: "Temps d’activité", tr: "Etkin süre", tw: "作用時間", uk: "Час активності", it: "Tempo di attività").into(), format!("{:.0}%", active)),
        (t!("Средний отклик", "Average response time", ja: "平均応答時間", pt: "Tempo médio de resposta", zh: "平均响应时间", es: "Tiempo medio de respuesta", de: "Durchschnittliche Antwortzeit", fr: "Temps de réponse moyen", tr: "Ortalama yanıt süresi", tw: "平均回應時間", uk: "Середній час відгуку", it: "Tempo medio di risposta").into(), tf!("{} мс", "{} ms", ja: "{} ms", pt: "{} ms", zh: "{} ms", es: "{} ms", tw: "{} 毫秒", uk: "{} мс", it: "{} ms", dec(ms as f64, 1))),
        (t!("Скорость чтения", "Read speed", ja: "読み取り速度", pt: "Velocidade de leitura", zh: "读取速度", es: "Velocidad de lectura", de: "Lesegeschwindigkeit", fr: "Vitesse de lecture", tr: "Okuma hızı", tw: "讀取速度", uk: "Швидкість читання", it: "Velocità di lettura").into(), mb_s(rd)),
        (t!("Скорость записи", "Write speed", ja: "書き込み速度", pt: "Velocidade de gravação", zh: "写入速度", es: "Velocidad de escritura", de: "Schreibgeschwindigkeit", fr: "Vitesse d’écriture", tr: "Yazma hızı", tw: "寫入速度", uk: "Швидкість запису", it: "Velocità di scrittura").into(), mb_s(wr)),
    ]
}

pub(super) fn pool_member_count(d: &Data, p: usize) -> usize {
    d.pools.get(p).map_or(0, |pool| pool.members.iter().filter(|&&num| d.disks.iter().any(|dk| dk.number == num)).count())
}

pub(super) fn disk_item<'a>(d: &'a Data, i: usize, pool_idx: Option<usize>, color: Rgb, full: bool) -> PerfItem<'a> {
    let dk = &d.disks[i];
    let info = &dk.info;
    let model = info.model.replace('_', " ");
    let kind_txt = match (info.kind.as_str(), info.bus.as_str()) {
        ("", "") => "—".to_string(),
        (k, "") => k.to_string(),
        ("", b) => b.to_string(),
        (k, b) => format!("{k} ({b})"),
    };
    let title = disk_title(dk.number, dk.letters.trim());
    let system = dk.letters.to_uppercase().contains("C:");
    let mut facts = if !full {
        vec![]
    } else {
        vec![
            (t!("Ёмкость:", "Capacity:", ja: "容量:", pt: "Capacidade:", zh: "容量：", es: "Capacidad:", de: "Kapazität:", fr: "Capacité\u{00A0}:", tr: "Kapasite:", tw: "容量：", uk: "Ємність:", it: "Capacità:").into(), gb(info.capacity.max(dk.formatted))),
            (t!("Форматированный объём:", "Formatted:", ja: "フォーマット済み:", pt: "Formatada:", zh: "已格式化：", es: "Formateado:", de: "Formatiert:", fr: "Formaté\u{00A0}:", tr: "Biçimlendirilmiş:", tw: "已格式化：", uk: "Відформатований обсяг:", it: "Formattato:").into(), gb(dk.formatted)),
            (t!("Системный диск:", "System disk:", ja: "システム ディスク:", pt: "Disco do sistema:", zh: "系统盘：", es: "Disco del sistema:", de: "Systemdatenträger:", fr: "Disque système\u{00A0}:", tr: "Sistem diski:", tw: "系統磁碟：", uk: "Системний диск:", it: "Disco di sistema:").into(), if system { t!("Да", "Yes", ja: "はい", pt: "Sim", zh: "是", es: "Sí", de: "Ja", fr: "Oui", tr: "Evet", tw: "是", uk: "Так", it: "Sì") } else { t!("Нет", "No", ja: "いいえ", pt: "Não", zh: "否", es: "No", de: "Nein", fr: "Non", tr: "Hayır", tw: "否", uk: "Ні", it: "No") }.into()),
            (t!("Файл подкачки:", "Page file:", ja: "ページ ファイル:", pt: "Arquivo de paginação:", zh: "页面文件：", es: "Archivo de paginación:", de: "Auslagerungsdatei:", fr: "Fichier d’échange\u{00A0}:", tr: "Sayfalama dosyası:", tw: "分頁檔：", uk: "Файл підкачки:", it: "File di paging:").into(), if crate::hw::has_page_file(&dk.letters) { t!("Да", "Yes", ja: "はい", pt: "Sim", zh: "是", es: "Sí", de: "Ja", fr: "Oui", tr: "Evet", tw: "是", uk: "Так", it: "Sì") } else { t!("Нет", "No", ja: "いいえ", pt: "Não", zh: "否", es: "No", de: "Nein", fr: "Non", tr: "Hayır", tw: "否", uk: "Ні", it: "No") }.into()),
            (t!("Тип:", "Type:", ja: "種類:", pt: "Tipo:", zh: "类型：", es: "Tipo:", de: "Typ:", fr: "Type\u{00A0}:", tr: "Tür:", tw: "類型：", uk: "Тип:", it: "Tipo:").into(), kind_txt.clone()),
        ]
    };
    if full {
        if let Some(p) = pool_idx {
            let pt = d.pools.get(p).map_or_else(|| pool_title(""), |pool| pool_title(pool.letters.trim()));
            facts.push((t!("Пул:", "Pool:", ja: "プール:", pt: "Pool:", zh: "存储池：", cs: "Fond:", es: "Grupo:", de: "Pool:", fr: "Pool\u{00A0}:", tr: "Havuz:", tw: "集區：", ko: "풀:", uk: "Пул:", it: "Pool:").into(), pt));
        }
    }
    PerfItem {
        kind: pool_idx.map_or(PerfKind::Disk(i), |p| PerfKind::PoolMember(p, i)),
        title: title.clone(),
        line1: if info.kind.is_empty() { t!("Локальный диск", "Local disk", ja: "ローカル ディスク", pt: "Disco local", zh: "本地磁盘", es: "Disco local", de: "Lokaler Datenträger", fr: "Disque local", tr: "Yerel disk", tw: "本機磁碟", uk: "Локальний диск", it: "Disco locale").into() } else { kind_txt },
        line2: format!("{:.0}%", dk.active),
        graphs: disk_graphs(&dk.s_active, &dk.s_rd, &dk.s_wr, color),
        layout: GLayout::Stack,
        big_title: title,
        device: model,
        stats: if !full { vec![] } else { disk_stats(dk.active, dk.ms, dk.rd, dk.wr) },
        stat_cols: 2,
        facts,
        thumb: None,
        composition: None,
        legend: vec![],
        indent: u8::from(pool_idx.is_some()),
    }
}

pub(super) fn pool_item<'a>(d: &'a Data, p: usize, color: Rgb, full: bool) -> PerfItem<'a> {
    let pool = &d.pools[p];
    let title = pool_title(pool.letters.trim());
    let model = if pool.model.is_empty() { "StableBit DrivePool".to_string() } else { pool.model.clone() };
    let facts = if !full {
        vec![]
    } else {
        let members: Vec<&DiskState> = pool.members.iter().filter_map(|&num| d.disks.iter().find(|dk| dk.number == num)).collect();
        let summary = if members.is_empty() {
            "—".to_string()
        } else {
            members.iter().map(|dk| disk_title(dk.number, dk.letters.trim())).collect::<Vec<_>>().join(", ")
        };
        let mut f = vec![
            (t!("Ёмкость:", "Capacity:", ja: "容量:", pt: "Capacidade:", zh: "容量：", es: "Capacidad:", de: "Kapazität:", fr: "Capacité\u{00A0}:", tr: "Kapasite:", tw: "容量：", uk: "Ємність:", it: "Capacità:").into(), gb(pool.capacity)),
            (t!("Форматированный объём:", "Formatted:", ja: "フォーマット済み:", pt: "Formatada:", zh: "已格式化：", es: "Formateado:", de: "Formatiert:", fr: "Formaté\u{00A0}:", tr: "Biçimlendirilmiş:", tw: "已格式化：", uk: "Відформатований обсяг:", it: "Formattato:").into(), gb(pool.capacity)),
            (t!("Свободно:", "Free space:", ja: "空き領域:", pt: "Espaço livre:", zh: "可用空间：", cs: "Volné místo:", es: "Espacio libre:", de: "Freier Speicher:", fr: "Espace libre\u{00A0}:", tr: "Boş alan:", tw: "可用空間：", ko: "사용 가능한 공간:", uk: "Вільно:", it: "Spazio libero:").into(), gb(pool.free)),
            (t!("Тип:", "Type:", ja: "種類:", pt: "Tipo:", zh: "类型：", es: "Tipo:", de: "Typ:", fr: "Type\u{00A0}:", tr: "Tür:", tw: "類型：", uk: "Тип:", it: "Tipo:").into(), model.clone()),
            (t!("Диски в пуле:", "Member disks:", ja: "メンバー ディスク:", pt: "Discos membros:", zh: "成员磁盘：", cs: "Členské disky:", es: "Discos miembros:", de: "Mitgliedsdatenträger:", fr: "Disques membres\u{00A0}:", tr: "Üye diskler:", tw: "成員磁碟：", ko: "구성원 디스크:", uk: "Диски в пулі:", it: "Dischi membri:").into(), summary),
        ];
        for dk in members {
            let cap = dk.info.capacity.max(dk.formatted);
            let m = dk.info.model.replace('_', " ");
            let m = m.trim();
            let desc = if m.is_empty() { gb(cap) } else { format!("{m} ({})", gb(cap)) };
            f.push((format!("{}:", disk_title(dk.number, dk.letters.trim())), desc));
        }
        f
    };
    PerfItem {
        kind: PerfKind::Pool(p),
        title: title.clone(),
        line1: model.clone(),
        line2: format!("{:.0}%", pool.active),
        graphs: disk_graphs(&pool.s_active, &pool.s_rd, &pool.s_wr, color),
        layout: GLayout::Stack,
        big_title: title,
        device: model,
        stats: if !full { vec![] } else { disk_stats(pool.active, pool.ms, pool.rd, pool.wr) },
        stat_cols: 2,
        facts,
        thumb: None,
        composition: None,
        legend: vec![],
        indent: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{VecDeque, pool_title};
    use super::super::*;

    fn mk_disk(number: u32, letters: &str, model: &str, cap_gb: u64, active: f32) -> DiskState {
        DiskState {
            number,
            letters: letters.into(),
            info: crate::hw::DiskInfo { number, model: model.into(), kind: "HDD".into(), bus: "SATA".into(), capacity: cap_gb << 30, formatted: cap_gb << 30 },
            formatted: cap_gb << 30,
            active,
            rd: 0.0,
            wr: 0.0,
            ms: 0.0,
            s_active: VecDeque::from([active]),
            s_rd: VecDeque::from([0.0]),
            s_wr: VecDeque::from([0.0]),
        }
    }

    #[test]
    fn drivepool_sidebar_groups_letterless_members_and_keeps_lettered_member_standalone() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![
            mk_disk(0, "", "WDC_WD40EFAX", 4000, 35.0),
            mk_disk(1, "", "ST4000VN008", 4000, 70.0),
            mk_disk(2, "C:", "Samsung_SSD_980", 1000, 5.0),
            mk_disk(3, "D:", "Toshiba_HDWD120", 2000, 12.0),
            mk_disk(4, "H:", "COVECUBE CoveFsDisk_____", 8000, 0.0), // virtual disk if PDH exposes it
        ];
        d.pools = vec![PoolState {
            disk_number: Some(4),
            model: "StableBit DrivePool".into(),
            letters: "H:".into(),
            capacity: 10_000 << 30,
            free: 4_200 << 30,
            members: vec![0, 1, 3],
            active: 70.0,
            rd: 100.0 * 1_048_576.0,
            wr: 25.0 * 1_048_576.0,
            ms: 6.5,
            s_active: VecDeque::from([70.0]),
            s_rd: VecDeque::from([100.0]),
            s_wr: VecDeque::from([25.0]),
        }];

        let kinds = perf_kinds(&d);
        assert_eq!(
            kinds,
            vec![
                PerfKind::Cpu,
                PerfKind::Mem,
                PerfKind::Disk(2),          // standalone C:
                PerfKind::Disk(3),          // member with its own letter D: keeps standalone entry
                PerfKind::Pool(0),          // Pool (H:); virtual disk 4 is NOT duplicated
                PerfKind::PoolMember(0, 0), // letterless Disk 0 nested only
                PerfKind::PoolMember(0, 1), // letterless Disk 1 nested only
                PerfKind::PoolMember(0, 3), // Disk 3 (D:) also nested under Pool (H:)
            ]
        );

        let items = perf_items(&d);
        let summary: Vec<(&str, u8)> = items.iter().map(|i| (i.title.as_str(), i.indent)).collect();
        assert_eq!(
            summary,
            vec![
                ("ЦП", 0),
                ("Память", 0),
                ("Диск 2 (C:)", 0),
                ("Диск 3 (D:)", 0),
                ("Пул (H:)", 0),
                ("Диск 0", 1),
                ("Диск 1", 1),
                ("Диск 3 (D:)", 1),
            ]
        );

        // Pool detail pane shows StableBit DrivePool, pool capacity/free, and member disks + models
        let pool_it = &items[4];
        assert_eq!(pool_it.device, "StableBit DrivePool");
        assert!(pool_it.facts.iter().any(|(k, v)| k.contains("Ёмкость") && v.contains("10000")));
        assert!(pool_it.facts.iter().any(|(k, v)| k.contains("Свободно") && v.contains("4200")));
        assert!(pool_it.facts.iter().any(|(k, v)| k.contains("Диски в пуле") && v == "Диск 0, Диск 1, Диск 3 (D:)"));
        assert!(pool_it.facts.iter().any(|(k, v)| k == "Диск 0:" && v.contains("WDC WD40EFAX")));

        // Nested member detail pane includes its pool fact and matches perf_metrics
        let m0 = &items[5];
        assert!(m0.facts.iter().any(|(k, v)| k == "Пул:" && v == "Пул (H:)"));
        for it in &items {
            assert_eq!(perf_metrics(&d, it.kind), it.metrics(), "metrics mismatch for {:?}", it.kind);
        }
        // Selected-only build populates only the chosen Pool or PoolMember
        let only_pool = perf_items_for(&d, Some(PerfKind::Pool(0)));
        assert!(!only_pool[4].facts.is_empty());
        assert!(only_pool[5].facts.is_empty());
    }

    #[test]
    fn non_drivepool_systems_keep_unchanged_disk_order_and_zero_indent() {
        let mut d = Data::new(crate::store::Settings::default());
        d.disks = vec![mk_disk(0, "C:", "SSD", 500, 10.0), mk_disk(1, "", "HDD", 1000, 0.0)];
        assert_eq!(perf_kinds(&d), vec![PerfKind::Cpu, PerfKind::Mem, PerfKind::Disk(0), PerfKind::Disk(1)]);
        assert!(perf_items(&d).iter().all(|i| i.indent == 0));
    }

    #[test]
    fn pool_title_handles_lettered_and_letterless_pools() {
        assert_eq!(pool_title("H:"), "Пул (H:)");
        assert_eq!(pool_title(""), "Пул");
    }
}
