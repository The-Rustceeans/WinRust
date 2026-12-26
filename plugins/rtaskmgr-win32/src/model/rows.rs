use crate::{data::*, suspect};
use std::collections::HashMap;
use super::{Row, dec, fmt_cpu, fmt_disk_ru, fmt_mem_ru, fmt_net_ru};

/// Описание/имя для отображения: описание файла, если известно, иначе имя без «.exe».
pub(super) fn friendly(d: &Data, p: &Proc) -> String {
    if let Some(r) = p.exe.as_deref().and_then(|e| d.res.get(e)) {
        if !r.desc.is_empty() {
            return r.desc;
        }
    }
    plain_name(p).to_string()
}

pub(super) fn plain_name(p: &Proc) -> &str {
    p.name.strip_suffix(".exe").or_else(|| p.name.strip_suffix(".EXE")).unwrap_or(&p.name)
}

/// The name of the svchost.exe group.
pub(super) fn service_host() -> &'static str {
    t!("Узел службы", "Service host", ar: "مضيف الخدمة", ja: "サービス ホスト", pt: "Host de serviço", zh: "服务主机", es: "Host de servicio", de: "Dienst-Host", fr: "Hôte de service", tr: "Hizmet ana bilgisayarı", tw: "服務主機", uk: "Вузол служби", pl: "Host usługi")
}

pub(super) fn svc_display(d: &Data, pid: u32) -> Option<String> {
    let name = d.svc_pids.get(&pid)?.first()?.clone();
    Some(d.svcs.iter().find(|s| s.name == name).map_or(name, |s| s.display.clone()))
}

pub(super) fn child_name(d: &Data, p: &Proc) -> String {
    if p.name.eq_ignore_ascii_case("svchost.exe") {
        if let Some(s) = svc_display(d, p.pid) {
            return tf!("Узел службы: {s}", "Service host: {s}", ar: "مضيف الخدمة: {s}", ja: "サービス ホスト: {s}", pt: "Host de serviço: {s}", zh: "服务主机：{s}", es: "Host de servicio: {s}", de: "Dienst-Host: {s}", fr: "Hôte de service : {s}", tr: "Hizmet ana bilgisayarı: {s}", tw: "服務主機：{s}", uk: "Вузол служби: {s}", pl: "Host usługi: {s}");
        }
    }
    if let Some(t) = &p.title {
        return t.clone();
    }
    friendly(d, p)
}

pub(super) fn tip_for(procs: &[&Proc], group: bool) -> String {
    let mut by_text: Vec<(u8, String, Vec<u32>)> = vec![];
    for p in procs {
        for r in &p.reasons {
            match by_text.iter_mut().find(|e| e.1 == r.text) {
                Some(e) => e.2.push(p.pid),
                None => by_text.push((r.sev, r.text.clone(), vec![p.pid])),
            }
        }
    }
    if by_text.is_empty() {
        return String::new();
    }
    by_text.sort_by_key(|e| std::cmp::Reverse(e.0));
    let total = by_text.len();
    let mut s = String::from(t!("Почему помечено:", "Why flagged:", ar: "سبب وضع العلامة:", ja: "フラグが付いた理由:", pt: "Por que foi sinalizado:", zh: "标记原因：", es: "Por qué se marcó:", de: "Grund der Markierung:", fr: "Pourquoi signalé :", tr: "İşaretlenme nedeni:", tw: "標記原因：", uk: "Чому позначено:", pl: "Powód oznaczenia:"));
    for (sev, t, pids) in by_text.into_iter().take(6) {
        let who = if pids.len() > 1 { tf!(" (процессов: {})", " (processes: {})", ar: " (العمليات: {})", ja: " (プロセス: {})", pt: " (processos: {})", zh: " （进程数：{}）", es: " (procesos: {})", de: " (Prozesse: {})", fr: " (processus : {})", tr: " (işlemler: {})", tw: " （處理程序數：{}）", uk: " (процесів: {})", pl: " (procesy: {})", pids.len()) } else if group && procs.len() > 1 { format!(" [PID {}]", pids[0]) } else { String::new() };
        s += &format!("\n{} — {t}{who}", suspect::sev_word(sev));
    }
    if total > 6 {
        s += &tf!("\n… и ещё причин: {}", "\n… and {} more reasons", ar: "\n… و{} من الأسباب الأخرى", ja: "\n… ほか {} 件の理由", pt: "\n… e mais {} motivos", zh: "\n…以及另外 {} 个原因", es: "\n… y {} motivos más", de: "\n… und {} weitere Gründe", fr: "\n… et {} autres raisons", tr: "\n· ve {} neden daha", tw: "\n…以及另外 {} 個原因", uk: "\n… і ще причин: {}", pl: "\n… i jeszcze {} powodów", total - 6);
    }
    s
}

pub(super) fn proc_row(d: &Data, key: String, depth: u8, name: String, members: &[&Proc], expandable: bool, expanded: bool) -> Row {
    let cpu: f32 = members.iter().map(|p| p.cpu).sum();
    let mem: u64 = members.iter().map(|p| p.mem).sum();
    let disk: f64 = members.iter().map(|p| p.disk).sum();
    let net: f64 = members.iter().map(|p| p.net).sum();
    let gpu: f32 = members.iter().map(|p| p.gpu).fold(0.0, f32::max);
    let sev = members.iter().flat_map(|p| p.reasons.iter()).map(|r| r.sev).max().unwrap_or(0);
    let status = if members.iter().all(|p| d.suspended.contains(&p.pid)) {
        t!("Приостановлен", "Suspended", ar: "معلّق", ja: "中断中", pt: "Suspenso", zh: "已挂起", es: "Suspendido", de: "Angehalten", fr: "Suspendu", tr: "Askıya alınmış", tw: "已暫停", uk: "Призупинено", pl: "Wstrzymany")
    } else if members.iter().all(|p| d.efficiency.contains(&p.pid)) {
        t!("Эффективность", "Efficiency", ar: "الكفاءة", ja: "効率", pt: "Eficiência", zh: "能效", es: "Eficiencia", de: "Effizienz", fr: "Efficacité", tr: "Verimlilik", tw: "效率", uk: "Ефективність", pl: "Wydajność energetyczna")
    } else {
        ""
    };
    let etw = d.etw.is_some();
    Row {
        key,
        depth,
        expandable,
        expanded,
        icon_path: members.iter().find_map(|p| p.exe.clone()),
        cells: vec![name, status.into(), fmt_cpu(cpu), fmt_mem_ru(mem), fmt_disk_ru(disk), fmt_net_ru(net, etw), if gpu >= 0.05 { format!("{}%", dec(gpu as f64, 0)) } else { "0%".into() }, suspect::label(sev).to_string()],
        heat: vec![None, None, Some((cpu as f64, 40.0)), Some((mem as f64, 1.5e9)), Some((disk, 5e6)), Some((net, 5e6)), Some((gpu as f64, 40.0)), None],
        sortv: vec![f64::NAN, f64::NAN, tenths(cpu as f64), shown_mem(mem), tenths(disk / 1_048_576.0), tenths(net * 8.0 / 1e6), (gpu as f64).round(), sev as f64],
        sev,
        tip: tip_for(members, members.len() > 1),
        pids: members.iter().map(|p| p.pid).collect(),
        header: false,
        aux: String::new(),
    }
}


pub(super) fn is_webview(p: &Proc) -> bool {
    p.name.eq_ignore_ascii_case("msedgewebview2.exe")
}

/// WebView2 processes are counted with the app that embeds them, not in one "msedgewebview2" pile: the parent chain
/// up to the first other program. Without a living parent the process stays on its own.
pub(super) fn host_of<'a>(by_pid: &HashMap<u32, &'a Proc>, mut p: &'a Proc) -> &'a Proc {
    // shortcut: a reused parent PID is believed; compare start times if a wrong group is ever seen
    for _ in 0..8 {
        match by_pid.get(&p.ppid) {
            Some(&parent) if is_webview(p) => p = parent,
            _ => break,
        }
    }
    p
}


/// A section of the Processes page: its heading (with the number of processes) and then its rows; nothing when the section is empty.
pub(super) fn section(title: &str, key: &str, n: usize, rows: Vec<Row>) -> Vec<Row> {
    if rows.is_empty() {
        return vec![];
    }
    let head = Row { key: key.into(), header: true, cells: vec![format!("{title} ({n})")], ..Default::default() };
    std::iter::once(head).chain(rows).collect()
}

/// The row to land on when the keys point at `t`: `t` itself, or the nearest one that is not a heading (in the direction
/// of travel, else the other way). `t` stays when every row is a heading.
pub fn skip_header(rows: &[Row], t: usize, down: bool) -> usize {
    let ahead = if down { (t..rows.len()).find(|&i| !rows[i].header) } else { (0..=t.min(rows.len().saturating_sub(1))).rev().find(|&i| !rows[i].header) };
    ahead.or_else(|| if down { (0..t).rev().find(|&i| !rows[i].header) } else { (t + 1..rows.len()).find(|&i| !rows[i].header) }).unwrap_or(t)
}

/// Sort values are rounded as the cell is: a process at 0.01% and one at 0.02% both read "0%", and sorting by the digits
/// nobody sees would swap them on every tick.
pub(super) fn tenths(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The same for memory, see `fmt_mem_ru`.
pub(super) fn shown_mem(bytes: u64) -> f64 {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 100.0 { mb.round() } else { tenths(mb) }
}

/// Sorts by a column. Processes and services that are equal there go by name and PID: they come out of hash maps, so without
/// it the many rows at 0% would change places on every tick. An unknown number (NaN among numbers) is last in both directions.
pub(super) fn sort_rows<T>(rows: &mut [T], (ci, desc): (usize, bool), row: impl Fn(&T) -> &Row) {
    if rows.len() < 2 {
        return;
    }
    let number = |item: &T| row(item).sortv.get(ci).copied().unwrap_or(f64::NAN);
    let text = |item: &T| row(item).cells.get(ci).map(|s| s.to_lowercase());
    if rows.iter().any(|item| !row(item).pids.is_empty()) {
        rows.sort_by_cached_key(|item| (row(item).cells.first().map(|s| s.to_lowercase()), row(item).pids.iter().min().copied()));
    }
    // Cache Unicode lowercase keys once per row only for entirely textual columns.
    if rows.iter().all(|item| number(item).is_nan()) {
        if desc {
            rows.sort_by_cached_key(|item| std::cmp::Reverse(text(item)));
        } else {
            rows.sort_by_cached_key(text);
        }
        return;
    }
    rows.sort_by(|a, b| {
        let (x, y) = (number(a), number(b));
        let o = if desc { y.total_cmp(&x) } else { x.total_cmp(&y) };
        x.is_nan().cmp(&y.is_nan()).then(o)
    });
}

pub(super) fn sort_pairs(v: &mut [(Row, Vec<Row>)], sort: (usize, bool)) {
    sort_rows(v, sort, |pair| &pair.0);
    for (_, kids) in v {
        sort_rows(kids, sort, |r| r);
    }
}

/// Keeps the rows in the order the user is looking at (and pointing at / selecting) while the numbers keep
/// refreshing, so the list does not jump under the cursor every tick. Rows that appeared meanwhile go right
/// after their group head (keys are `group#pid`) or, for brand-new groups, at the end of their section: every row
/// stays under the heading it was built under, also when its process has just opened its first window.
pub fn keep_order(rows: Vec<Row>, order: &[String]) -> Vec<Row> {
    let pos: HashMap<&str, usize> = order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    let mut section = 0;
    let mut ranked: Vec<((usize, usize), Row)> = rows
        .into_iter()
        .map(|r| {
            section += usize::from(r.header);
            let rank = if r.header {
                0
            } else if let Some(&p) = pos.get(r.key.as_str()) {
                p * 2 + 1
            } else if let Some(&p) = r.key.rsplit_once('#').filter(|_| r.depth > 0).and_then(|(parent, _)| pos.get(parent)) {
                p * 2 + 2
            } else {
                usize::MAX
            };
            ((section, rank), r)
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank); // stable: new rows keep the order they were built in
    ranked.into_iter().map(|(_, r)| r).collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_sort_preserves_ties_and_keeps_children_with_their_group() {
        let named = |name: &str| Row { cells: vec![name.into()], sortv: vec![f64::NAN], ..Default::default() };
        let mut groups = [
            (named("????"), vec![named("a"), named("B"), named("b")]),
            (Row::default(), vec![]),
            (named("?????"), vec![]),
            (named("????"), vec![]),
        ];
        sort_pairs(&mut groups, (0, true));
        assert_eq!(groups.each_ref().map(|g| g.0.cells.first().map(String::as_str)),
                   [Some("?????"), Some("????"), Some("????"), None]);
        let names = |kids: &[Row]| kids.iter().map(|r| r.cells[0].clone()).collect::<Vec<_>>();
        assert_eq!(names(&groups[1].1), ["B", "b", "a"]);
        sort_pairs(&mut groups, (0, false));
        assert!(groups[0].0.cells.is_empty());
        assert_eq!(names(&groups[1].1), ["a", "B", "b"]);
    }

    #[test]
    fn unknown_numbers_are_last_in_both_directions() {
        let num = |name: &str, v: f64| Row { key: name.into(), cells: vec![name.into(), String::new()], sortv: vec![f64::NAN, v], ..Default::default() };
        for (desc, want) in [(false, ["low", "high", "none", "none2"]), (true, ["high", "low", "none", "none2"])] {
            let mut rows = vec![num("none", f64::NAN), num("high", 9.0), num("none2", f64::NAN), num("low", 1.0)];
            sort_rows(&mut rows, (1, desc), |r| r);
            assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), want);
        }
    }

    #[test]
    fn what_reads_the_same_sorts_the_same() {
        assert_eq!(tenths(0.01), tenths(0.049));
        assert!(tenths(0.06) > tenths(0.01));
        assert_eq!(shown_mem(200 << 20), shown_mem((200 << 20) + 9000));
        assert!(shown_mem(99 << 20) < shown_mem(100 << 20) && shown_mem(73 << 20) < shown_mem((73 << 20) + 200_000));
    }

    #[test]
    fn a_held_list_keeps_every_row_under_its_heading() {
        let head = |k: &str| Row { key: k.into(), header: true, ..Default::default() };
        let row = |k: &str, depth| Row { key: k.into(), depth, ..Default::default() };
        let order: Vec<String> = ["bg", "b", "a", "a#1", "tool"].map(String::from).to_vec();
        // meanwhile the first window opened: "win" is new, "tool" got a window, "a" has one more process
        let rows = vec![head("windows"), row("tool", 0), row("win", 0), head("bg"), row("a", 0), row("a#1", 1), row("a#2", 1), row("b", 0), row("new", 0)];
        let got: Vec<String> = keep_order(rows, &order).into_iter().map(|r| r.key).collect();
        assert_eq!(got, ["windows", "tool", "win", "bg", "b", "a", "a#2", "a#1", "new"]);
    }
}
