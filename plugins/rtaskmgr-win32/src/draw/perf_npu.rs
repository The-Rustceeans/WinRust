//! The page of an NPU (#1013): how busy it is and the memory it shares with the system. It has no memory, video engines or
//! DirectX level of its own, so the page of a video card would be mostly empty.
use super::{GLayout, GraphSpec, PerfItem, PerfKind, perf_items::gb, ru_date};
use crate::{data::*, model::*, ui::*};

pub(super) fn item(d: &Data, i: usize, color: Rgb, full: bool) -> PerfItem<'_> {
    let g = &d.gpus[i];
    let a = &g.adapter;
    let title = format!("NPU {}", d.gpus[..i].iter().filter(|g| g.adapter.npu).count());
    let usage = t!("Использование", "Utilization", ar: "الاستخدام", ja: "使用率", pt: "Utilização", zh: "利用率", es: "Uso", de: "Auslastung", fr: "Utilisation", tr: "Kullanım", tw: "使用率", ko: "사용률", uk: "Використання", pl: "Wykorzystanie");
    let memory = t!("Общая память", "Shared memory", ar: "الذاكرة المشتركة", ja: "共有メモリ", pt: "Memória compartilhada", zh: "共享内存", es: "Memoria compartida", de: "Gemeinsam genutzter Speicher", fr: "Mémoire partagée", tr: "Paylaşılan bellek", tw: "共用記憶體", ko: "공유 메모리", uk: "Спільна пам'ять", pl: "Pamięć współdzielona");
    let graph = |label: &str, right: String, q, ymax| GraphSpec { label: label.into(), right, series: vec![(q, color)], shade: None, ymax, tag: None };
    let dash = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
    PerfItem {
        kind: PerfKind::Gpu(i),
        title: title.clone(),
        line1: a.name.clone(),
        line2: format!("{:.0}%", g.util),
        graphs: vec![graph(usage, "100%".into(), &g.series.total, 100.0), graph(memory, gb(a.shared), &g.series.shr, (a.shared >> 20).max(1) as f32)],
        layout: GLayout::Stack,
        big_title: title,
        device: a.name.clone(),
        stats: if !full { vec![] } else { vec![(usage.into(), format!("{:.0}%", g.util)), (memory.into(), format!("{}/{}", dec(g.shr_used as f64 / 1_073_741_824.0, 1), gb(a.shared)))] },
        stat_cols: 2,
        facts: if !full { vec![] } else { vec![
            (t!("Версия драйвера:", "Driver version:", ar: "إصدار برنامج التشغيل:", ja: "ドライバーのバージョン:", pt: "Versão do driver:", zh: "驱动程序版本：", es: "Versión del controlador:", de: "Treiberversion:", fr: "Version du pilote :", tr: "Sürücü sürümü:", tw: "驅動程式版本：", ko: "드라이버 버전:", uk: "Версія драйвера:", pl: "Wersja sterownika:").into(), dash(&g.reg.driver_version)),
            (t!("Дата разработки:", "Driver date:", ar: "تاريخ برنامج التشغيل:", ja: "ドライバーの日付:", pt: "Data do driver:", zh: "驱动程序日期：", es: "Fecha del controlador:", de: "Treiberdatum:", fr: "Date du pilote :", tr: "Sürücü tarihi:", tw: "驅動程式日期：", ko: "드라이버 날짜:", uk: "Дата драйвера:", pl: "Data sterownika:").into(), if g.reg.driver_date.is_empty() { "—".into() } else { ru_date(&g.reg.driver_date) }),
            (t!("Физическое расположение:", "Physical location:", ar: "الموقع الفعلي:", ja: "物理的な場所:", pt: "Local físico:", zh: "物理位置：", es: "Ubicación física:", de: "Physischer Standort:", fr: "Emplacement physique :", tr: "Fiziksel konum:", tw: "實體位置：", ko: "실제 위치:", uk: "Фізичне розташування:", pl: "Lokalizacja fizyczna:").into(), dash(&a.location)),
        ] },
        thumb: None,
        composition: None,
        legend: vec![],
        indent: 0,
    }
}
