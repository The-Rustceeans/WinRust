use std::collections::VecDeque;
use crate::{data::*, ui::*};
use super::{GLayout, GraphSpec};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PerfMetrics {
    pub layout: GLayout,
    pub has_composition: bool,
    pub stats_count: usize,
    pub stat_cols: usize,
    pub facts_count: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub struct PerfLayout {
    pub graph: R,
    pub comp_y: i32,
    pub stats_y: i32,
    pub stats_r: i32,
    pub stat_cols: usize,
    pub col_w: i32,
    pub col_gap: i32,
    pub facts_x: i32,
    pub facts_y: i32,
    pub key_w: i32,
    pub side_by_side: bool,
    pub last_bottom: i32,
    pub content_h: i32,
    pub max_scroll: i32,
}

/// Pure geometry for the Performance right pane so drawing, scrolling, and DPI layout share one source of truth.
pub fn perf_layout(vp: R, scale: f64, m: PerfMetrics) -> PerfLayout {
    let px = |v: f64| (v * scale).round() as i32;
    let frac = match m.layout {
        GLayout::Single | GLayout::Stack => 0.50,
        GLayout::Grid | GLayout::Tiles => 0.56,
    };
    let min_graph_h = match m.layout {
        GLayout::Single => px(160.0),
        GLayout::Stack => px(180.0),
        GLayout::Grid | GLayout::Tiles => px(210.0),
    };
    let block_h = ((vp.h() as f64 * frac).round() as i32).max(min_graph_h);
    let graph = R::new(vp.l, vp.t + px(56.0), vp.r, vp.t + px(56.0) + block_h);
    let comp_y = graph.b + px(30.0);
    let stats_y = if m.has_composition { comp_y + px(22.0) + px(28.0) + px(18.0) } else { comp_y };
    let stat_cols = m.stat_cols.max(1);
    let col_gap = px(20.0);
    let col_w = px(200.0).min(((vp.w() - (stat_cols as i32 - 1) * col_gap) / stat_cols as i32).max(px(110.0)));
    let stat_rows = m.stats_count.div_ceil(stat_cols) as i32;
    let stats_bottom = if stat_rows == 0 { stats_y } else { stats_y + (stat_rows - 1) * px(66.0) + px(48.0) };
    // the facts go right of the stats when there is room, otherwise below them: in a narrow window the value
    // column used to start past the right edge and showed nothing (#170)
    let min_facts_x = vp.l + stat_cols as i32 * (col_w + col_gap) + px(40.0);
    let side_by_side = vp.r - min_facts_x >= px(380.0);
    let (facts_x, facts_y) = if side_by_side {
        (min_facts_x.max(vp.r - px(520.0)), stats_y)
    } else {
        (vp.l, if stat_rows == 0 { stats_y } else { stats_bottom + px(18.0) })
    };
    let stats_r = if side_by_side { (facts_x - px(12.0)).max(vp.l) } else { vp.r };
    let key_w = px(230.0).min(((vp.r - facts_x) * 3 / 5).max(px(80.0)));
    let facts_bottom = facts_y + m.facts_count as i32 * px(22.0);
    let last_bottom = stats_bottom.max(facts_bottom);
    let content_h = (last_bottom - vp.t + px(12.0)).max(0);
    let max_scroll = (content_h - vp.h()).max(0);
    PerfLayout { graph, comp_y, stats_y, stats_r, stat_cols, col_w, col_gap, facts_x, facts_y, key_w, side_by_side, last_bottom, content_h, max_scroll }
}

/// The lines of a device in the list on the left, as (top, height) from the item's top: the title and then as many of its
/// `details` as fit. With many devices the items are lower than 76 px, and fixed lines ran over the next device.
pub(super) fn item_lines(h: i32, scale: f64, details: usize) -> Vec<(i32, i32)> {
    let px = |v: f64| (v * scale).round() as i32;
    if h >= px(66.0) {
        return [(10.0, 20.0), (30.0, 18.0), (46.0, 18.0)].into_iter().take(1 + details).map(|(t, h)| (px(t), px(h))).collect();
    }
    let (title_h, line_h) = (px(20.0), px(17.0));
    let n = ((h - title_h) / line_h).clamp(0, details as i32);
    let top = ((h - title_h - n * line_h) / 2).max(0);
    std::iter::once((top, title_h.min(h))).chain((0..n).map(|i| (top + title_h + i * line_h, line_h))).collect()
}

pub(super) fn mem_dimm_facts(mh: &crate::hw::MemHw) -> Option<(&'static str, Option<&str>)> {
    if mh.dimms.is_empty() {
        return None;
    }
    let mfr = mh.dimms.first().map(|x| x.mfr.as_str()).filter(|s| !s.is_empty());
    Some((mh.kind(), mfr))
}

pub fn perf_metrics(d: &Data, kind: PerfKind) -> PerfMetrics {
    let kinds = perf_kinds(d);
    let active = if kinds.contains(&kind) { kind } else { PerfKind::Cpu };
    match active {
        PerfKind::Cpu => {
            let layout = if d.cfg.cpu_graph == 1 && !d.series.cores.is_empty() { GLayout::Tiles } else { GLayout::Single };
            PerfMetrics { layout, has_composition: false, stats_count: 6, stat_cols: 2, facts_count: 8 }
        }
        PerfKind::Mem => {
            let facts_count = mem_dimm_facts(&d.hw_mem).map_or(0, |(kind_txt, mfr)| {
                4 + usize::from(!kind_txt.is_empty()) + usize::from(mfr.is_some())
            });
            PerfMetrics { layout: GLayout::Single, has_composition: true, stats_count: 6, stat_cols: 2, facts_count }
        }
        PerfKind::Disk(_) => PerfMetrics { layout: GLayout::Stack, has_composition: false, stats_count: 4, stat_cols: 2, facts_count: 5 },
        PerfKind::Pool(p) => PerfMetrics { layout: GLayout::Stack, has_composition: false, stats_count: 4, stat_cols: 2, facts_count: 5 + super::perf_disk::pool_member_count(d, p) },
        PerfKind::PoolMember(_, _) => PerfMetrics { layout: GLayout::Stack, has_composition: false, stats_count: 4, stat_cols: 2, facts_count: 6 },
        PerfKind::Nic(_) => PerfMetrics { layout: GLayout::Single, has_composition: false, stats_count: 2, stat_cols: 2, facts_count: 3 },
        PerfKind::Gpu(i) if d.gpus[i].adapter.npu => PerfMetrics { layout: GLayout::Stack, has_composition: false, stats_count: 2, stat_cols: 2, facts_count: 3 },
        PerfKind::Gpu(_) => PerfMetrics { layout: GLayout::Grid, has_composition: false, stats_count: 4, stat_cols: 2, facts_count: 5 },
    }
}

/// Подпись отрезка времени под графиком: CAP точек по такту `tick_ms` (60 с при обычной частоте, 30 с при высокой,
/// 4 мин при низкой).
pub fn graph_span(tick_ms: u32) -> String {
    let secs = (CAP as u64 * tick_ms as u64 / 1000) as u32;
    if secs >= 120 && secs.is_multiple_of(60) {
        tf!("{} минуты", "{} minutes", ar: "{} دقيقة", ja: "{} 分", pt: "{} minutos", zh: "{} 分钟", es: "{} minutos", de: "{} Minuten", fr: "{} minutes", tr: "{} dakika", tw: "{} 分鐘", uk: "{} хвилин", secs / 60)
    } else {
        tf!("{} секунд", "{} seconds", ar: "{} ثانية", ja: "{} 秒", pt: "{} segundos", zh: "{} 秒", es: "{} segundos", de: "{} Sekunden", fr: "{} secondes", tr: "{} saniye", tw: "{} 秒", uk: "{} секунд", secs)
    }
}

/// Сколько колонок у сетки из `n` плиток в области `w`×`h`: берём ту, при которой плитка ближе всего к квадрату.
/// Для 8 процессоров в широкой области это 4×2, как в диспетчере задач Windows.
pub fn tile_cols(n: i32, w: i32, h: i32) -> i32 {
    if n <= 1 || w <= 0 || h <= 0 {
        return 1;
    }
    // счёт = «насколько плитка далека от квадрата» плюс штраф за пустые клетки: без штрафа четыре процессора
    // в широкой области встали бы как 3+1, а не 2×2
    let score = |c: i32| {
        let rows = (n + c - 1) / c;
        let (tw, th) = (w as f64 / c as f64, h as f64 / rows as f64);
        (tw / th).max(th / tw) + 0.35 * (c * rows - n) as f64
    };
    (1..=n).min_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(1)
}

/// Какой ресурс показывает пункт списка слева.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PerfKind {
    Cpu,
    Mem,
    Disk(usize),
    Pool(usize),
    PoolMember(usize, usize),
    Nic(usize),
    Gpu(usize),
}

/// Pure grouping order for physical disks and DrivePool pools in the Performance sidebar:
/// letterless pool members appear only nested under their pool, while members that also carry
/// a drive letter keep their standalone top-level entry too.
pub fn disk_perf_kinds(disks: &[DiskState], pools: &[PoolState]) -> Vec<PerfKind> {
    if pools.is_empty() {
        return (0..disks.len()).map(PerfKind::Disk).collect();
    }
    let mut out = Vec::new();
    for (i, dk) in disks.iter().enumerate() {
        if pools.iter().any(|p| p.disk_number == Some(dk.number)) {
            continue;
        }
        let is_member = pools.iter().any(|p| p.members.contains(&dk.number));
        if !is_member || !dk.letters.trim().is_empty() {
            out.push(PerfKind::Disk(i));
        }
    }
    for (p_idx, pool) in pools.iter().enumerate() {
        out.push(PerfKind::Pool(p_idx));
        for &num in &pool.members {
            if let Some(d_idx) = disks.iter().position(|dk| dk.number == num) {
                out.push(PerfKind::PoolMember(p_idx, d_idx));
            }
        }
    }
    out
}

/// Пункты списка: ЦП, память, физические диски и пулы, каждый сетевой адаптер, каждая видеокарта.
pub fn perf_kinds(d: &Data) -> Vec<PerfKind> {
    let mut v = vec![PerfKind::Cpu, PerfKind::Mem];
    v.extend(disk_perf_kinds(&d.disks, &d.pools));
    v.extend((0..d.nics.len()).map(PerfKind::Nic));
    v.extend(crate::gpu::filter::visible_gpu_indices(&d.gpus, &d.cfg).into_iter().map(PerfKind::Gpu));
    v
}

/// Элемент списка ресурсов слева на странице «Производительность» и данные для правой части.
pub struct PerfItem<'a> {
    pub kind: PerfKind,
    pub title: String,
    pub line1: String,
    pub line2: String,
    pub graphs: Vec<GraphSpec<'a>>,
    pub layout: GLayout,
    pub big_title: String,
    pub device: String,
    pub stats: Vec<(String, String)>,
    pub stat_cols: usize,
    pub facts: Vec<(String, String)>,
    /// Что рисовать в миниатюре слева, когда это не первый график (ЦП по логическим процессорам).
    pub thumb: Option<Vec<(&'a VecDeque<f32>, Rgb)>>,
    pub composition: Option<(String, Vec<(f32, Rgb)>)>,
    /// Компактная легенда в шапке сетки графиков (P / E / LP-E ядра гибридного ЦП).
    pub legend: Vec<(Rgb, &'static str)>,
    /// Уровень вложенности пункта в левом списке (0 — обычный, 1 — диск внутри пула).
    pub indent: u8,
}


impl PerfItem<'_> {
    pub fn metrics(&self) -> PerfMetrics {
        PerfMetrics {
            layout: self.layout,
            has_composition: self.composition.is_some(),
            stats_count: self.stats.len(),
            stat_cols: self.stat_cols,
            facts_count: self.facts.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_lines_never_leave_their_item() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let px = |v: f64| (v * scale).round() as i32;
            for h in px(20.0)..=px(76.0) {
                for details in 0..=2 {
                    let lines = item_lines(h, scale, details);
                    assert!((1..=1 + details).contains(&lines.len()));
                    assert!(lines.iter().all(|&(t, lh)| t >= 0 && t + lh <= h), "h={h} scale={scale}: {lines:?}");
                    if h < px(66.0) {
                        assert!(lines.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0), "lines overlap at h={h} scale={scale}");
                    }
                }
            }
        }
    }

    #[test]
    fn device_lines_give_way_as_the_list_fills_up() {
        let n = |h| item_lines(h, 1.0, 2).len();
        assert_eq!([76, 66, 60, 54, 50, 37, 30].map(n), [3, 3, 3, 3, 2, 2, 1]);
        assert_eq!(item_lines(76, 1.0, 2), [(10, 20), (30, 18), (46, 18)]); // room enough: as it was
        assert_eq!(item_lines(45, 1.0, 1).len(), 2);
    }
}
