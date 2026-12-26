//! rust-explorer: asynchronous, cached placeholder icons for the thumbnail and grouped icon views.
//! Extracting high-DPI shell icons (`SHIL_JUMBO` + GDI+ bicubic scaling) can take 5-15 ms per unique icon
//! and contends with shell locks on background workers: never run it synchronously on the UI thread.

mod cache;

use crate::*;
use cache::{Ask, FlightGuard, FlightKey, FlightTracker, ImageListSlots, PixelCache, Queue};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) const DRAIN_TIMER: usize = 18;
const WORKERS: usize = 2;
const MAX_CACHE_BYTES: usize = 16 << 20;
const MAX_PER_SLICE: usize = 32;
const SLICE_BUDGET: Duration = Duration::from_millis(8);

struct Ready {
    era: u32,
    epoch: u32,
    sys: i32,
    px: i32,
    pixels: Box<[u32]>,
    _flight: FlightGuard,
}

struct Inbox {
    items: VecDeque<Ready>,
    wake_posted: bool,
}

/// Bumped on every `clear_cache()` so pre-invalidation worker results cannot repopulate `CACHE` or image lists.
static CACHE_GEN: AtomicU32 = AtomicU32::new(0);
static IN_FLIGHT: FlightTracker = FlightTracker::new();
static WORK: Queue = Queue::new();
static INBOX: Mutex<Inbox> = Mutex::new(Inbox { items: VecDeque::new(), wake_posted: false });

fn cache_gen() -> u32 { CACHE_GEN.load(Ordering::Acquire) }

thread_local! {
    /// Current `himl` slot mappings + recycled slots for the plain thumbnail/icon view.
    static SLOTS: RefCell<ImageListSlots> = RefCell::new(ImageListSlots::default());
    /// Current `ghiml` slot mappings + recycled slots for the date/type-grouped icon view (padded by `GROUP_HEAD_PAD`).
    static SLOTS_GROUPED: RefCell<ImageListSlots> = RefCell::new(ImageListSlots::default());
    /// Scaled premultiplied icon pixels kept across folder navigations at the same thumbnail size.
    static CACHE: RefCell<PixelCache> = RefCell::new(PixelCache::new());
}

fn with_slots<R>(grouped: bool, f: impl FnOnce(&ImageListSlots) -> R) -> R {
    if grouped { SLOTS_GROUPED.with_borrow(f) } else { SLOTS.with_borrow(f) }
}

fn with_slots_mut<R>(grouped: bool, f: impl FnOnce(&mut ImageListSlots) -> R) -> R {
    if grouped { SLOTS_GROUPED.with_borrow_mut(f) } else { SLOTS.with_borrow_mut(f) }
}

fn enqueue_ready(hwnd: isize, item: Ready) {
    if hwnd == 0 { return; }
    let should_post = {
        let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
        if !wm::LISTING.is_live(item.era) || item.epoch != cache_gen() || item.px != thumb() {
            return;
        }
        g.items.push_back(item);
        if !g.wake_posted {
            g.wake_posted = true;
            true
        } else {
            false
        }
    };
    if should_post && unsafe { PostMessageW(hwnd as HWND, WM_THUMB_ICON, 0, 0) } == 0 {
        let dropped: Vec<Ready> = {
            let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
            g.wake_posted = false;
            g.items.drain(..).collect()
        };
        drop(dropped);
    }
}

/// Worker completion handoff: enqueues pixels only when `(era, gen, px)` are still live; otherwise drops
/// `ask.flight` immediately so `IN_FLIGHT` is always released (including on failed extractions).
fn finish_extract(ask: Ask, pixels: Option<Box<[u32]>>) {
    let Some(pixels) = pixels else { return; };
    let (era, epoch, px, sys) = (ask.era(), ask.epoch(), ask.px(), ask.sys());
    if wm::LISTING.is_live(era) && epoch == cache_gen() && px == thumb() {
        enqueue_ready(ask.hwnd, Ready { era, epoch, sys, px, pixels, _flight: ask.flight });
    }
}

fn spawn_workers() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| (0..WORKERS).filter(|_| std::thread::Builder::new().spawn(|| unsafe {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        loop {
            let ask = WORK.next(|| wm::LISTING.current(), cache_gen, thumb);
            let pixels = desk_icons::icon_pixels(ask.sys(), ask.px());
            finish_extract(ask, pixels);
        }
    }).is_ok()).count() > 0)
}

fn queue_extract(h: HWND, sys: i32, px: i32) {
    if h.is_null() || sys < 0 || px <= 0 { return; }
    let key = FlightKey { era: wm::LISTING.current(), epoch: cache_gen(), px, sys };
    let Some(flight) = IN_FLIGHT.claim(key) else { return; };
    if spawn_workers() {
        WORK.push(Ask { hwnd: h as isize, flight });
    }
    // else: `flight` drops and releases `key` immediately
}

fn add_to_imagelist(himl: isize, grouped: bool, sys: i32, px: i32, pixels: &[u32]) -> Option<i32> {
    if himl == 0 || sys < 0 || px <= 0 { return None; }
    let slot = unsafe {
        let bmp = desk_icons::pixels_to_hbitmap(pixels, px);
        if bmp.is_null() { return None; }
        let img = if grouped {
            let padded = sh::pad_group(bmp as _);
            windows_sys::Win32::Graphics::Gdi::DeleteObject(bmp as _);
            if padded.is_null() { return None; }
            padded
        } else {
            bmp as _
        };
        let count = ImageList_GetImageCount(himl as _);
        let reuse = with_slots_mut(grouped, |s| s.take_reusable(sys, count));
        let idx = match reuse {
            Some(slot) if ImageList_Replace(himl as _, slot, img as _, ptr::null_mut()) != 0 => slot,
            _ => ImageList_Add(himl as _, img as _, ptr::null_mut()),
        };
        windows_sys::Win32::Graphics::Gdi::DeleteObject(img as _);
        idx
    };
    (slot >= 0).then(|| {
        with_slots_mut(grouped, |s| s.insert(sys, slot));
        slot
    })
}

fn cached_slot(himl: isize, grouped: bool, sys: i32, px: i32) -> Option<i32> {
    if sys < 0 || himl == 0 { return None; }
    if let Some(slot) = with_slots(grouped, |s| s.get(sys)) { return Some(slot); }
    CACHE.with_borrow(|c| c.get(sys, px).and_then(|p| add_to_imagelist(himl, grouped, sys, px, p)))
}

/// Non-blocking placeholder icon for system icon `sys` in `himl` (unpadded) or `ghiml` (`grouped == true`).
/// Hits the image list or scaled pixel cache immediately; misses enqueue background extraction and return
/// a cached generic folder/file placeholder (or `None`) so `LVN_GETDISPINFOW` never blocks the UI thread.
pub(crate) fn thumb_icon(h: HWND, himl: isize, grouped: bool, sys: i32, is_dir: bool) -> Option<i32> {
    if sys < 0 || himl == 0 { return None; }
    let px = thumb();
    if let Some(slot) = cached_slot(himl, grouped, sys, px) { return Some(slot); }
    queue_extract(h, sys, px);
    if let Some(base) = rowicons::cached_base_icon(is_dir).filter(|&b| b >= 0 && b != sys) {
        if let Some(slot) = cached_slot(himl, grouped, base, px) { return Some(slot); }
        queue_extract(h, base, px);
    }
    None
}

/// Listing rows were renumbered (`wm::LISTING` bumped while keeping `himl`/`ghiml`):
/// release stale-era in-flight entries so the new era can queue icons without waiting or wedging.
pub(crate) fn on_renumber() {
    let (era, epoch, px) = (wm::LISTING.current(), cache_gen(), thumb());
    IN_FLIGHT.retain_live(era, epoch, px);
    let dropped: Vec<Ready> = {
        let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
        let mut keep = VecDeque::with_capacity(g.items.len());
        let mut out = Vec::new();
        while let Some(r) = g.items.pop_front() {
            if r.era == era && r.epoch == epoch && r.px == px { keep.push_back(r); } else { out.push(r); }
        }
        g.items = keep;
        out
    };
    drop(dropped);
}

/// The image lists (`himl`/`ghiml`) were emptied or replaced: drop all slot mappings and recycled slot indices.
/// Same-size scaled pixels remain cached across folder navigations.
pub(crate) fn forget_slots() {
    SLOTS.with_borrow_mut(ImageListSlots::clear_all);
    SLOTS_GROUPED.with_borrow_mut(ImageListSlots::clear_all);
    IN_FLIGHT.clear();
    let (era, epoch, px) = (wm::LISTING.current(), cache_gen(), thumb());
    CACHE.with_borrow_mut(|c| c.sync_px(px));
    let dropped: Vec<Ready> = {
        let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
        let mut keep = VecDeque::with_capacity(g.items.len());
        let mut out = Vec::new();
        while let Some(r) = g.items.pop_front() {
            if r.era == era && r.epoch == epoch && r.px == px { keep.push_back(r); } else { out.push(r); }
        }
        g.items = keep;
        out
    };
    drop(dropped);
}

/// Invalidates the scaled pixel cache and bumps `CACHE_GEN` (explicit refresh, theme/setting change, or window
/// destroy). Active image-list slots are recycled for `ImageList_Replace` rather than leaked on same-folder refreshes.
pub(crate) fn clear_cache() {
    CACHE_GEN.fetch_add(1, Ordering::AcqRel);
    SLOTS.with_borrow_mut(ImageListSlots::recycle_all);
    SLOTS_GROUPED.with_borrow_mut(ImageListSlots::recycle_all);
    IN_FLIGHT.clear();
    CACHE.with_borrow_mut(PixelCache::clear);
    let dropped: Vec<Ready> = {
        let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
        g.wake_posted = false;
        g.items.drain(..).collect()
    };
    drop(dropped);
}

/// `WM_THUMB_ICON` / `DRAIN_TIMER`: installs finished placeholder icons into the active image list (`himl` or
/// `ghiml`) within a short UI-thread budget and repaints rows still showing placeholder icons.
pub(crate) unsafe fn drain(h: HWND) {
    let start = Instant::now();
    let (cur_gen, cur_px) = (cache_gen(), thumb());
    let (target_himl, grouped, active_thumbs) = ST.with_borrow(|st| {
        let target = if st.grouped_icons { st.ghiml } else { st.himl };
        (target, st.grouped_icons, st.thumbs && !viewmode::compact_icon())
    });
    let mut ready_sys: HashSet<i32> = HashSet::new();
    let mut applied = 0usize;
    let mut more_left = false;

    loop {
        let batch: Vec<Ready> = {
            let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
            if g.items.is_empty() {
                g.wake_posted = false;
                break;
            }
            let take = g.items.len().min(8);
            g.items.drain(..take).collect()
        };
        for item in batch {
            let Ready { era, epoch, sys, px, pixels, _flight } = item;
            if epoch != cur_gen || px != cur_px { continue; }
            CACHE.with_borrow_mut(|c| c.insert(sys, px, pixels, MAX_CACHE_BYTES));
            if wm::LISTING.is_live(era) && target_himl != 0 && !with_slots(grouped, |s| s.contains(sys)) {
                let added = CACHE.with_borrow(|c| c.get(sys, cur_px).and_then(|p| add_to_imagelist(target_himl, grouped, sys, cur_px, p)));
                if added.is_some() {
                    ready_sys.insert(sys);
                    applied += 1;
                }
            }
            drop(_flight);
        }
        if applied >= MAX_PER_SLICE || start.elapsed() >= SLICE_BUDGET {
            let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
            if g.items.is_empty() {
                g.wake_posted = false;
            } else {
                more_left = true;
            }
            break;
        }
    }

    if more_left {
        if unsafe { SetTimer(h, DRAIN_TIMER, 15, None) } == 0 {
            let _ = unsafe { PostMessageW(h, WM_THUMB_ICON, 0, 0) };
        }
    } else if !h.is_null() {
        unsafe { KillTimer(h, DRAIN_TIMER); }
    }

    if active_thumbs && !ready_sys.is_empty() {
        let no_thumbs = icons_only::on();
        let base_file = rowicons::cached_base_icon(false);
        let base_dir = rowicons::cached_base_icon(true);
        let (list, dirty) = ST.with_borrow(|st| {
            let dirty: Vec<usize> = st.rows.iter().enumerate().filter(|(_, r)| {
                if r.hdr || (!no_thumbs && r.thumb >= 0) { return false; }
                if r.icon >= 0 { return ready_sys.contains(&r.icon); }
                let fb = rowicons::cached_fallback(&r.name, r.dir);
                fb.is_some_and(|s| ready_sys.contains(&s))
                    || (if r.dir { base_dir } else { base_file }).is_some_and(|b| ready_sys.contains(&b))
            }).map(|(i, _)| i).collect();
            (st.list, dirty)
        });
        unsafe { listing::pictures::redraw_rows(list, &dirty); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock_state() -> std::sync::MutexGuard<'static, ()> {
        wm::LISTING_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn reset_all() {
        clear_cache();
        forget_slots();
    }

    #[test]
    fn desk_icons_icon_pixels_works_on_background_sta_thread() {
        sh::init();
        ui::gdiplus_start();
        let folder_sys = general_icon("x", true);
        assert!(folder_sys >= 0);
        let handle = std::thread::spawn(move || unsafe {
            use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            desk_icons::icon_pixels(folder_sys, 64)
        });
        let pixels = handle.join().unwrap().expect("STA worker should extract icon pixels");
        assert_eq!(pixels.len(), 64 * 64);
        assert!(pixels.iter().any(|&p| (p >> 24) > 0), "extracted folder icon should have opaque pixels");
    }

    #[test]
    fn pixel_cache_repopulates_himl_and_ghiml_across_folder_loads_without_reextracting() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        unsafe {
            let himl = ImageList_Create(32, 32, ILC_COLOR32, 4, 4) as isize;
            let ghiml = ImageList_Create(32, 32 + ui::sc(GROUP_HEAD_PAD), ILC_COLOR32, 4, 4) as isize;
            assert_ne!(himl, 0);
            assert_ne!(ghiml, 0);
            let buf = vec![0xFF11_2233u32; 32 * 32].into_boxed_slice();
            CACHE.with_borrow_mut(|c| c.insert(77, 32, buf, MAX_CACHE_BYTES));

            // Plain icon view installs into himl; grouped icon view reuses the same pixel cache for ghiml.
            assert_eq!(thumb_icon(ptr::null_mut(), himl, false, 77, false), Some(0));
            assert_eq!(thumb_icon(ptr::null_mut(), ghiml, true, 77, false), Some(0));

            // Simulates navigating to another folder: image lists emptied, slots cleared, pixel cache preserved.
            ImageList_Remove(himl as _, -1);
            ImageList_Remove(ghiml as _, -1);
            forget_slots();
            assert!(SLOTS.with_borrow(|s| s.map.is_empty() && s.free.is_empty()));
            assert!(SLOTS_GROUPED.with_borrow(|s| s.map.is_empty() && s.free.is_empty()));
            assert_eq!(thumb_icon(ptr::null_mut(), himl, false, 77, false), Some(0));
            assert_eq!(thumb_icon(ptr::null_mut(), ghiml, true, 77, false), Some(0));

            // Changing thumbnail size invalidates the old-size pixel cache.
            THUMB_PX.store(64, Relaxed);
            forget_slots();
            assert_eq!(thumb_icon(ptr::null_mut(), himl, false, 77, false), None);

            ImageList_Destroy(himl as _);
            ImageList_Destroy(ghiml as _);
        }
        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }

    #[test]
    fn repeated_clear_cache_and_reload_cycles_do_not_leak_imagelist_slots() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        unsafe {
            let himl = ImageList_Create(32, 32, ILC_COLOR32, 4, 4) as isize;
            let ghiml = ImageList_Create(32, 32 + ui::sc(GROUP_HEAD_PAD), ILC_COLOR32, 4, 4) as isize;
            assert_ne!(himl, 0);
            assert_ne!(ghiml, 0);

            // Simulate 10 consecutive F5 / theme-change refreshes on the same folder (himl/ghiml kept).
            for cycle in 0..10u32 {
                let _era = wm::LISTING.bump();
                on_renumber();
                for sys in [10, 20, 30, 40] {
                    let px = vec![0xFF00_0000 | (cycle << 8) | sys as u32; 32 * 32].into_boxed_slice();
                    CACHE.with_borrow_mut(|c| c.insert(sys, 32, px, MAX_CACHE_BYTES));
                    assert!(thumb_icon(ptr::null_mut(), himl, false, sys, false).is_some());
                    assert!(thumb_icon(ptr::null_mut(), ghiml, true, sys, false).is_some());
                }
                assert_eq!(ImageList_GetImageCount(himl as _), 4, "himl count must stay bounded at cycle {cycle}");
                assert_eq!(ImageList_GetImageCount(ghiml as _), 4, "ghiml count must stay bounded at cycle {cycle}");
                clear_cache();
            }

            ImageList_Destroy(himl as _);
            ImageList_Destroy(ghiml as _);
        }
        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }

    #[test]
    fn pre_clear_cache_worker_completion_is_discarded_and_cannot_repopulate_cache_or_slots() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        let era = wm::LISTING.bump();
        let old_gen = cache_gen();
        unsafe {
            let himl = ImageList_Create(32, 32, ILC_COLOR32, 4, 4) as isize;
            let prev = ST.with_borrow_mut(|st| (std::mem::replace(&mut st.himl, himl), std::mem::replace(&mut st.grouped_icons, false)));

            // Worker starts before clear_cache() with the same listing era (e.g. theme change in wndproc.rs).
            let key = FlightKey { era, epoch: old_gen, px: 32, sys: 55 };
            let ask_worker = Ask { hwnd: 1, flight: IN_FLIGHT.claim(key).unwrap() };
            let key_inbox = FlightKey { era, epoch: old_gen, px: 32, sys: 56 };
            let guard_inbox = IN_FLIGHT.claim(key_inbox).unwrap();

            // clear_cache() bumps CACHE_GEN without bumping wm::LISTING.
            clear_cache();
            assert_ne!(cache_gen(), old_gen);
            assert!(wm::LISTING.is_live(era), "listing era stays unchanged on theme/style change");

            // 1. Worker finishing after clear_cache() must drop its result without enqueueing.
            finish_extract(ask_worker, Some(vec![0xFFAA_BBCC; 32 * 32].into_boxed_slice()));
            assert!(INBOX.lock().unwrap().items.is_empty());

            // 2. Even a Ready item already in INBOX from old_gen must be discarded by drain().
            {
                let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
                g.items.push_back(Ready {
                    era,
                    epoch: old_gen,
                    sys: 56,
                    px: 32,
                    pixels: vec![0xFF11_2233; 32 * 32].into_boxed_slice(),
                    _flight: guard_inbox,
                });
                g.wake_posted = true;
            }
            drain(ptr::null_mut());
            assert!(CACHE.with_borrow(|c| c.get(55, 32).is_none()), "worker result from old gen must not warm CACHE");
            assert!(CACHE.with_borrow(|c| c.get(56, 32).is_none()), "drained result from old gen must not warm CACHE");
            assert!(SLOTS.with_borrow(|s| s.get(55).is_none() && s.get(56).is_none()), "old gen must not install into SLOTS");
            assert_eq!(ImageList_GetImageCount(himl as _), 0, "himl must remain untouched by stale gen");

            ST.with_borrow_mut(|st| { st.himl = prev.0; st.grouped_icons = prev.1; });
            ImageList_Destroy(himl as _);
        }
        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }

    #[test]
    fn failed_extraction_and_renumber_release_inflight_without_wedging() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        let era1 = wm::LISTING.bump();
        let epoch = cache_gen();

        // Failed icon_pixels (None) must release IN_FLIGHT immediately so the icon can be retried.
        let key1 = FlightKey { era: era1, epoch, px: 32, sys: 88 };
        let ask1 = Ask { hwnd: 1, flight: IN_FLIGHT.claim(key1).unwrap() };
        assert!(IN_FLIGHT.is_active(key1));
        finish_extract(ask1, None);
        assert!(!IN_FLIGHT.is_active(key1), "failed extraction must clear IN_FLIGHT");

        // Re-claim succeeds, then listing renumbers (pictures::renumber -> on_renumber): new era is unblocked.
        let ask_old_era = Ask { hwnd: 1, flight: IN_FLIGHT.claim(key1).unwrap() };
        let era2 = wm::LISTING.bump();
        on_renumber();
        let key2 = FlightKey { era: era2, epoch, px: 32, sys: 88 };
        let guard_new_era = IN_FLIGHT.claim(key2).expect("new era must not be blocked by old era");
        // Old-era worker finishing later must drop result and leave new era's in-flight token intact.
        finish_extract(ask_old_era, Some(vec![0xFFFF_FFFF; 32 * 32].into_boxed_slice()));
        assert!(IN_FLIGHT.is_active(key2));
        drop(guard_new_era);
        assert_eq!(IN_FLIGHT.len(), 0);

        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }

    #[test]
    fn drain_installs_live_ready_icons_and_ignores_stale_size_or_era() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        let era = wm::LISTING.bump();
        let epoch = cache_gen();
        unsafe {
            let himl = ImageList_Create(32, 32, ILC_COLOR32, 4, 4) as isize;
            let prev = ST.with_borrow_mut(|st| (std::mem::replace(&mut st.himl, himl), std::mem::replace(&mut st.grouped_icons, false)));
            let claim = |e, px, sys| IN_FLIGHT.claim(FlightKey { era: e, epoch, px, sys }).unwrap();
            let g_stale_era = claim(era.wrapping_sub(1), 32, 10);
            let g_wrong_px = claim(era, 64, 11);
            let g_live = claim(era, 32, 12);
            {
                let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
                g.items.push_back(Ready { era: era.wrapping_sub(1), epoch, sys: 10, px: 32, pixels: vec![0xFF00_FF00; 32 * 32].into_boxed_slice(), _flight: g_stale_era });
                g.items.push_back(Ready { era, epoch, sys: 11, px: 64, pixels: vec![0xFF00_00FF; 64 * 64].into_boxed_slice(), _flight: g_wrong_px });
                g.items.push_back(Ready { era, epoch, sys: 12, px: 32, pixels: vec![0xFFFF_0000; 32 * 32].into_boxed_slice(), _flight: g_live });
                g.wake_posted = true;
            }
            drain(ptr::null_mut());
            assert_eq!(SLOTS.with_borrow(|s| s.get(10)), None, "stale era not added to himl");
            assert!(CACHE.with_borrow(|c| c.get(10, 32).is_some()), "same-gen same-size pixels still warm cache");
            assert_eq!(SLOTS.with_borrow(|s| s.get(11)), None, "wrong size dropped");
            assert_eq!(SLOTS.with_borrow(|s| s.get(12)), Some(0), "live icon installed");
            assert!(!INBOX.lock().unwrap().wake_posted);
            assert_eq!(IN_FLIGHT.len(), 0);

            ST.with_borrow_mut(|st| { st.himl = prev.0; st.grouped_icons = prev.1; });
            ImageList_Destroy(himl as _);
        }
        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }

    #[test]
    fn drain_installs_padded_icons_into_ghiml_in_grouped_icon_view() {
        let _lock = lock_state();
        reset_all();
        let old_px = THUMB_PX.swap(32, Relaxed);
        let era = wm::LISTING.bump();
        let epoch = cache_gen();
        unsafe {
            let ghiml = ImageList_Create(32, 32 + ui::sc(GROUP_HEAD_PAD), ILC_COLOR32, 4, 4) as isize;
            let prev = ST.with_borrow_mut(|st| (std::mem::replace(&mut st.ghiml, ghiml), std::mem::replace(&mut st.grouped_icons, true)));
            let g_live = IN_FLIGHT.claim(FlightKey { era, epoch, px: 32, sys: 19 }).unwrap();
            {
                let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
                g.items.push_back(Ready { era, epoch, sys: 19, px: 32, pixels: vec![0xFF22_4466; 32 * 32].into_boxed_slice(), _flight: g_live });
                g.wake_posted = true;
            }
            drain(ptr::null_mut());
            assert_eq!(SLOTS_GROUPED.with_borrow(|s| s.get(19)), Some(0));
            assert_eq!(ImageList_GetImageCount(ghiml as _), 1);

            ST.with_borrow_mut(|st| { st.ghiml = prev.0; st.grouped_icons = prev.1; });
            ImageList_Destroy(ghiml as _);
        }
        reset_all();
        THUMB_PX.store(old_px, Relaxed);
    }
}
