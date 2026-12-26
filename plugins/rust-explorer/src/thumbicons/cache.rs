//! Pure data structures for `thumbicons`: scaled pixel LRU cache, epoch- and token-scoped in-flight
//! tracker, LIFO worker queue, and image-list slot recycler.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Condvar, Mutex};

/// Identifies a thumbnail placeholder extraction request for a specific listing era, cache generation,
/// thumbnail pixel edge, and system image-list index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct FlightKey {
    pub era: u32,
    pub epoch: u32,
    pub px: i32,
    pub sys: i32,
}

struct FlightState {
    next_token: u64,
    active: BTreeMap<FlightKey, u64>,
}

/// Thread-safe tracker of in-flight icon extractions. Entries are scoped by `(era, gen, px, sys)` and
/// guarded by a unique request token so stale workers or dropped requests never clear a newer request
/// and never permanently wedge an icon index.
pub(super) struct FlightTracker {
    inner: Mutex<FlightState>,
}

impl FlightTracker {
    pub(super) const fn new() -> Self {
        Self { inner: Mutex::new(FlightState { next_token: 1, active: BTreeMap::new() }) }
    }

    /// Prunes entries from older epochs/sizes, then claims `key` if not already in flight.
    pub(super) fn claim(&'static self, key: FlightKey) -> Option<FlightGuard> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.active.retain(|k, _| k.era == key.era && k.epoch == key.epoch && k.px == key.px);
        if g.active.contains_key(&key) { return None; }
        let token = g.next_token;
        g.next_token = g.next_token.wrapping_add(1).max(1);
        g.active.insert(key, token);
        Some(FlightGuard { tracker: self, key, token })
    }

    /// Releases `key` only if the currently active token matches `token`.
    pub(super) fn release(&self, key: FlightKey, token: u64) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.active.get(&key) == Some(&token) {
            g.active.remove(&key);
        }
    }

    /// Drops every active entry whose `(era, epoch, px)` is no longer current.
    pub(super) fn retain_live(&self, era: u32, epoch: u32, px: i32) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.active.retain(|k, _| k.era == era && k.epoch == epoch && k.px == px);
    }

    /// Clears all active entries (cache invalidation or image-list reset).
    pub(super) fn clear(&self) {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).active.clear();
    }

    #[cfg(test)]
    pub(super) fn is_active(&self, key: FlightKey) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).active.contains_key(&key)
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).active.len()
    }
}

/// RAII token that automatically releases its `(FlightKey, token)` from `FlightTracker` on every exit path
/// (dropped ask, failed extraction, stale worker result, failed `PostMessageW`, or UI drain).
pub(super) struct FlightGuard {
    tracker: &'static FlightTracker,
    pub key: FlightKey,
    pub token: u64,
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        self.tracker.release(self.key, self.token);
    }
}

pub(super) struct Ask {
    pub hwnd: isize,
    pub flight: FlightGuard,
}

impl Ask {
    pub(super) fn era(&self) -> u32 { self.flight.key.era }
    pub(super) fn epoch(&self) -> u32 { self.flight.key.epoch }
    pub(super) fn px(&self) -> i32 { self.flight.key.px }
    pub(super) fn sys(&self) -> i32 { self.flight.key.sys }
}

pub(super) struct Queue {
    pub(super) asks: Mutex<Vec<Ask>>,
    more: Condvar,
}

impl Queue {
    pub(super) const fn new() -> Self {
        Self { asks: Mutex::new(Vec::new()), more: Condvar::new() }
    }

    pub(super) fn push(&self, a: Ask) {
        self.asks.lock().unwrap_or_else(|e| e.into_inner()).push(a);
        self.more.notify_one();
    }

    /// Returns the most recently queued live `Ask`, dropping any with stale `era`, `gen`, or `px`
    /// (whose `FlightGuard`s automatically release their in-flight entries).
    pub(super) fn next(&self, now: impl Fn() -> u32, cur_epoch: impl Fn() -> u32, cur_px: impl Fn() -> i32) -> Ask {
        let mut asks = self.asks.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let (era, epoch, px) = (now(), cur_epoch(), cur_px());
            let mut keep = Vec::with_capacity(asks.len());
            let mut dropped = Vec::new();
            for a in asks.drain(..) {
                if a.era() == era && a.epoch() == epoch && a.px() == px {
                    keep.push(a);
                } else {
                    dropped.push(a);
                }
            }
            *asks = keep;
            let picked = asks.pop();
            if !dropped.is_empty() {
                drop(asks);
                drop(dropped); // release FlightGuards outside the queue lock
                if let Some(a) = picked { return a; }
                asks = self.asks.lock().unwrap_or_else(|e| e.into_inner());
                continue;
            }
            if let Some(a) = picked { return a; }
            asks = self.more.wait(asks).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Bounded FIFO/byte-budget cache of scaled premultiplied `px x px` icon pixels.
pub(super) struct PixelCache {
    px: i32,
    map: HashMap<i32, Box<[u32]>>,
    order: VecDeque<i32>,
    bytes: usize,
}

impl PixelCache {
    pub(super) fn new() -> Self {
        Self { px: 0, map: HashMap::new(), order: VecDeque::new(), bytes: 0 }
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.bytes = 0;
    }

    pub(super) fn sync_px(&mut self, px: i32) {
        if self.px != px {
            self.clear();
            self.px = px;
        }
    }

    pub(super) fn get(&self, sys: i32, px: i32) -> Option<&[u32]> {
        (self.px == px).then(|| self.map.get(&sys).map(Box::as_ref)).flatten()
    }

    pub(super) fn insert(&mut self, sys: i32, px: i32, buf: Box<[u32]>, cap: usize) {
        self.sync_px(px);
        let add = buf.len().saturating_mul(4);
        if add == 0 || add > cap { return; }
        if let Some(old) = self.map.remove(&sys) {
            self.bytes = self.bytes.saturating_sub(old.len().saturating_mul(4));
            if let Some(pos) = self.order.iter().position(|&k| k == sys) { self.order.remove(pos); }
        }
        while self.bytes + add > cap {
            let Some(evict) = self.order.pop_front() else { break };
            if let Some(old) = self.map.remove(&evict) {
                self.bytes = self.bytes.saturating_sub(old.len().saturating_mul(4));
            }
        }
        self.bytes += add;
        self.map.insert(sys, buf);
        self.order.push_back(sys);
    }
}

/// Tracks placeholder slots allocated in a single `HIMAGELIST` (`himl` or `ghiml`).
/// On cache invalidation (`recycle_all`), existing slot indices are kept in `free` so subsequent
/// refreshes overwrite them with `ImageList_Replace` instead of leaking orphaned entries.
/// On image-list wipe/replacement (`clear_all`), both `map` and `free` are cleared.
#[derive(Default)]
pub(super) struct ImageListSlots {
    pub map: HashMap<i32, i32>,
    pub free: Vec<i32>,
}

impl ImageListSlots {
    pub(super) fn get(&self, sys: i32) -> Option<i32> { self.map.get(&sys).copied() }
    pub(super) fn contains(&self, sys: i32) -> bool { self.map.contains_key(&sys) }
    pub(super) fn insert(&mut self, sys: i32, slot: i32) { self.map.insert(sys, slot); }

    pub(super) fn recycle_all(&mut self) {
        self.free.extend(self.map.drain().map(|(_, slot)| slot));
    }

    pub(super) fn take_reusable(&mut self, sys: i32, count: i32) -> Option<i32> {
        if let Some(&existing) = self.map.get(&sys) && existing >= 0 && existing < count {
            return Some(existing);
        }
        while let Some(slot) = self.free.pop() {
            if slot >= 0 && slot < count { return Some(slot); }
        }
        None
    }

    pub(super) fn clear_all(&mut self) {
        self.map.clear();
        self.free.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_cache_evicts_oldest_within_byte_budget_and_resets_on_size_change() {
        let mut c = PixelCache::new();
        let make = |v: u32| vec![v; 16].into_boxed_slice(); // 64 bytes each
        c.insert(1, 4, make(1), 128);
        c.insert(2, 4, make(2), 128);
        assert_eq!(c.get(1, 4).unwrap()[0], 1);
        assert_eq!(c.get(2, 4).unwrap()[0], 2);
        c.insert(3, 4, make(3), 128);
        assert!(c.get(1, 4).is_none(), "oldest entry should be evicted");
        assert_eq!(c.get(2, 4).unwrap()[0], 2);
        assert_eq!(c.get(3, 4).unwrap()[0], 3);
        c.insert(4, 8, make(4), 128);
        assert!(c.get(2, 4).is_none() && c.get(3, 4).is_none(), "size change drops old size");
        assert_eq!(c.get(4, 8).unwrap()[0], 4);
    }

    #[test]
    fn worker_queue_is_lifo_drops_stale_era_gen_or_size_and_releases_inflight() {
        static TRACKER: FlightTracker = FlightTracker::new();
        TRACKER.clear();
        let q = Queue::new();
        let mk = |era, epoch, px, sys| {
            let key = FlightKey { era, epoch, px, sys };
            // push old-epoch asks independently by clearing tracker between disparate epochs
            Ask { hwnd: 1, flight: TRACKER.claim(key).unwrap() }
        };
        let stale_era = mk(1, 5, 96, 10);
        let stale_gen = mk(2, 4, 96, 15);
        let stale_px = mk(2, 5, 64, 20);
        let live_a = mk(2, 5, 96, 30);
        let live_b = mk(2, 5, 96, 40);
        for a in [stale_era, stale_gen, stale_px, live_a, live_b] { q.push(a); }

        let first = q.next(|| 2, || 5, || 96);
        assert_eq!(first.sys(), 40);
        assert!(!TRACKER.is_active(FlightKey { era: 1, epoch: 5, px: 96, sys: 10 }));
        assert!(!TRACKER.is_active(FlightKey { era: 2, epoch: 4, px: 96, sys: 15 }));
        assert!(!TRACKER.is_active(FlightKey { era: 2, epoch: 5, px: 64, sys: 20 }));
        let second = q.next(|| 2, || 5, || 96);
        assert_eq!(second.sys(), 30);
        assert!(q.asks.lock().unwrap().is_empty());
        drop(first);
        drop(second);
        assert_eq!(TRACKER.len(), 0);
    }

    #[test]
    fn stale_worker_token_cannot_clear_newer_inflight_request() {
        static TRACKER: FlightTracker = FlightTracker::new();
        TRACKER.clear();
        let key = FlightKey { era: 7, epoch: 3, px: 64, sys: 42 };
        let old_guard = TRACKER.claim(key).expect("first claim succeeds");
        assert!(TRACKER.claim(key).is_none(), "duplicate claim for same live epoch is deduplicated");

        // Simulates forget_slots/clear while old worker is still running `icon_pixels`.
        TRACKER.clear();
        let new_guard = TRACKER.claim(key).expect("new claim after clear succeeds");
        assert_ne!(old_guard.token, new_guard.token);

        // Old worker finishes and drops its guard: must NOT clear the newer request.
        drop(old_guard);
        assert!(TRACKER.is_active(key), "newer request must stay active after stale guard drops");
        assert!(TRACKER.claim(key).is_none(), "newer request still deduplicates");

        // New worker finishes and drops its guard: now cleanly released.
        drop(new_guard);
        assert!(!TRACKER.is_active(key));
        assert!(TRACKER.claim(key).is_some(), "can re-claim after newer request finishes");
    }

    #[test]
    fn renumber_prunes_old_era_and_allows_immediate_requeue() {
        static TRACKER: FlightTracker = FlightTracker::new();
        TRACKER.clear();
        let old_key = FlightKey { era: 1, epoch: 0, px: 64, sys: 9 };
        let new_key = FlightKey { era: 2, epoch: 0, px: 64, sys: 9 };
        let g1 = TRACKER.claim(old_key).expect("era 1 claimed");
        TRACKER.retain_live(2, 0, 64);
        assert!(!TRACKER.is_active(old_key));
        let g2 = TRACKER.claim(new_key).expect("era 2 can claim same sys immediately");
        drop(g1);
        assert!(TRACKER.is_active(new_key), "dropping era 1 guard must not clear era 2");
        drop(g2);
        assert_eq!(TRACKER.len(), 0);
    }
}
