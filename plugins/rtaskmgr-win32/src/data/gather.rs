//! Медленная часть такта: опрос процессов, сети и счётчиков PDH, 15–45 мс (замер на этом ПК). В окне она идёт в своём
//! потоке, иначе прокрутка и наведение замирали бы на каждом такте; `Data::apply` забирает готовое.
use super::{Data, cpu::{CpuReader, CpuSample}, slow::{Slow, SlowSample}, warm};
use crate::{perf, sys};
use std::{collections::HashMap, sync::{Arc, Mutex, MutexGuard}, time::Instant};
use sysinfo::{Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Опрашиваемые источники. Замок занят, пока идёт опрос.
pub struct Sources {
    /// Which processes there are, and what does not change about them: name, file, command line.
    pub sys: System,
    /// What they use, by PID.
    pub(super) usage: HashMap<u32, sys::Usage>,
    /// Bytes each of them read and wrote since the last reading.
    pub(super) moved: HashMap<u32, u64>,
    /// The processes that started before the last reading.
    pub(super) young: Vec<Pid>,
    pub(super) nets: Networks,
    /// Were `nets` read the last time?
    pub(super) nets_read: bool,
    pub(super) perf: Option<perf::Perf>,
    pub(super) prev: Instant,
    pub(super) cpu: CpuReader,
    pub(super) slow: Slow,
}

/// Что дал опрос, кроме того, что осталось в `Sources`.
pub struct Gathered {
    pub(super) dt: f64,
    /// Сколько прошло на самом деле: байты накоплены за всё это время (пауза, сон).
    pub(super) real: f64,
    pub(super) cpu: CpuSample,
    pub(super) sample: perf::Sample,
    pub(super) slow: SlowSample,
}

pub(super) fn lock(src: &Mutex<Sources>) -> MutexGuard<'_, Sources> {
    src.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn gather(src: &Mutex<Sources>) -> Gathered {
    let s = &mut *lock(src);
    let real = s.prev.elapsed().as_secs_f64().max(0.3);
    let dt = real.min(5.0);
    s.prev = Instant::now();
    s.sys.refresh_memory();
    let mut usage = sys::process_usage();
    if usage.is_empty() {
        usage.clone_from(&s.usage); // no answer: nothing has changed
    }
    // Use kernel processor counters instead of sysinfo's per-process GetSystemTimes (#2298). Right after the times of the
    // processes: what sysinfo does for new ones takes a while.
    let cpu = s.cpu.read(&usage);
    s.read_processes(usage);
    let sample = s.perf.as_mut().map(|p| p.sample()).unwrap_or_default();
    s.read_nets(sample.net.is_none());
    let slow = s.slow.read(dt, &s.sys, &sample.disks);
    Gathered { dt, real, cpu, sample, slow }
}

impl Sources {
    /// sysinfo opens every process it is asked about, so it is only asked about those that have started or ended, and once
    /// more about the new ones: the command line of a process that has just started may not be there yet.
    fn read_processes(&mut self, now: HashMap<u32, sys::Usage>) {
        let young = sys::started(&self.usage, &now).into_iter().map(Pid::from_u32).collect();
        let ended = self.sys.processes().keys().copied().filter(|p| !now.contains_key(&p.as_u32()));
        let mut ask: Vec<Pid> = ended.chain(std::mem::replace(&mut self.young, young)).collect();
        ask.extend(&self.young);
        if !ask.is_empty() {
            let kind = ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet).with_cmd(UpdateKind::OnlyIfNotSet);
            self.sys.refresh_processes_specifics(ProcessesToUpdate::Some(&ask), true, kind);
        }
        self.moved.clear();
        self.moved.extend(now.iter().filter_map(|(&pid, u)| {
            let was = self.usage.get(&pid).filter(|w| w.born == u.born).map_or(0, |w| w.io);
            Some((pid, u.io.saturating_sub(was))).filter(|m| m.1 > 0)
        }));
        self.usage = now;
    }

    /// Only for when the performance counters say nothing about the network.
    fn read_nets(&mut self, needed: bool) {
        if needed && !self.nets_read {
            self.nets.refresh(true); // everything since the last time, which may be long ago
        }
        if needed {
            self.nets.refresh(true);
        }
        self.nets_read = needed;
    }
}

impl Data {
    /// Источники для опроса в другом потоке.
    pub fn sources(&mut self) -> Arc<Mutex<Sources>> {
        self.take_warm();
        let temps = self.want_gpu_temp || self.cfg.gpu_temp_always;
        let of = self.gpus.iter().filter(|g| temps && !crate::gpu::filter::is_hidden(g, &self.cfg)).map(|g| (g.adapter.luid, g.adapter.vendor)).collect();
        self.src().slow.temps_of = of;
        self.src.clone()
    }

    /// Процессы и память из последнего опроса; ждёт, если опрос как раз идёт.
    pub fn src(&self) -> MutexGuard<'_, Sources> {
        lock(&self.src)
    }

    /// Один такт целиком в этом потоке: только для тестов.
    #[cfg(test)]
    pub fn refresh(&mut self) -> Vec<String> {
        let g = gather(&self.sources());
        self.apply(g)
    }

    /// Забирает готовое из фоновой подготовки запуска (#1790): адаптеры и счётчики PDH. Не блокирует:
    /// пока поток не кончил, `gpus` пуст и `perf` нет — первый такт это переживает.
    fn take_warm(&mut self) {
        let Some(rx) = self.warm.take() else { return };
        match warm::poll(&rx) {
            warm::Ready::Pending => self.warm = Some(rx),
            warm::Ready::Done((g, p)) => {
                self.gpus = g;
                self.src().perf = p;
            }
            warm::Ready::Failed => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_and_second_ticks_run_on_worker_thread_without_sync_refresh() {
        let mut d = Data::new(crate::store::Settings::default());
        assert_eq!(d.ticks, 0);

        let src = d.sources();
        let g1 = std::thread::spawn(move || gather(&src)).join().unwrap();
        d.apply(g1);
        assert_eq!(d.ticks, 1);
        assert!(d.procs.len() > 20);
        assert!(d.procs.iter().any(|p| p.pid == std::process::id()));
        assert!(d.mem_total > 0);
        assert!(d.series.cpu.is_empty());

        let src = d.sources();
        let g2 = std::thread::spawn(move || gather(&src)).join().unwrap();
        d.apply(g2);
        assert_eq!(d.ticks, 2);
        assert_eq!(d.series.cpu.len(), 1);
        assert!(d.meminfo.processes > 0);
        assert!(!d.hints().is_empty());
    }
}
