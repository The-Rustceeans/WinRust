use crate::{
    APP, App, BG, FULL_SCALE_MAX_PIXELS, HQ_DELAY_MS, SCALE_GEN, TIMER_HQ, WM_SCALED,
    anim::MOVING, buttons, cache, decode, view, wide,
};
use std::{
    ptr::null_mut,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

/// Source and destination rectangles for `StretchDIBits`, clipped to the visible client area.
/// `src_y` is top-down; convert with `gdi_src_y(sh)` before passing to `StretchDIBits`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct BlitRect {
    pub(crate) dst_x: i32,
    pub(crate) dst_y: i32,
    pub(crate) dst_w: i32,
    pub(crate) dst_h: i32,
    pub(crate) src_x: i32,
    pub(crate) src_y: i32,
    pub(crate) src_w: i32,
    pub(crate) src_h: i32,
}

impl BlitRect {
    /// StretchDIBits measures ySrc from the bottom of the DIB even when biHeight is negative (top-down).
    pub(crate) const fn gdi_src_y(self, sh: i32) -> i32 {
        sh - (self.src_y + self.src_h)
    }
}

/// Clips a `sw` x `sh` DIB drawn at `(x, y)` with scale `(sx, sy)` to the client area `cw` x `ch`.
/// Keeps `StretchDIBits` near the window size so GDI's `COLORONCOLOR` 32,767 px stretch limit never blanks
/// wide images or deeply zoomed views.
pub(crate) fn clip_blit(cw: i32, ch: i32, sw: i32, sh: i32, x: f64, y: f64, sx: f64, sy: f64) -> Option<BlitRect> {
    if cw <= 0 || ch <= 0 || sw <= 0 || sh <= 0 || sx <= 0.0 || sy <= 0.0 {
        return None;
    }
    let axis = |c: i32, s: i32, origin: f64, scale: f64| -> Option<(i32, i32, i32, i32)> {
        let s0 = ((-origin) / scale).floor().clamp(0.0, s as f64) as i32;
        let s1 = ((c as f64 - origin) / scale).ceil().clamp(0.0, s as f64) as i32;
        if s0 >= s1 {
            return None;
        }
        let d0 = (origin + s0 as f64 * scale + 0.5).floor();
        let d1 = (origin + s1 as f64 * scale + 0.5).floor();
        let dw = (d1 - d0) as i32;
        if dw <= 0 {
            return None;
        }
        Some((d0 as i32, dw, s0, s1 - s0))
    };
    let (dst_x, dst_w, src_x, src_w) = axis(cw, sw, x, sx)?;
    let (dst_y, dst_h, src_y, src_h) = axis(ch, sh, y, sy)?;
    Some(BlitRect { dst_x, dst_y, dst_w, dst_h, src_x, src_y, src_w, src_h })
}

pub(crate) fn wheel_zoom_factor(delta: i16) -> f64 {
    1.15_f64.powf(delta as f64 / 120.0)
}

/// The wheel stops at the fitted size (or 100 % for a small picture): below it the picture just shrank away (#1511).
pub(crate) fn zoomed(z: f64, k: f64, fit: f64) -> f64 {
    (z * k).clamp(fit.min(1.0).min(z), 32.0)
}

/// Fast nearest-neighbour sampler into `out` (top-down BGRA) used as an instant preview when the source
/// rectangle exceeds GDI's 32,767 px `COLORONCOLOR` limit before the background WIC copy arrives.
pub(crate) fn nearest_sample(src: &[u8], sw: i32, rx: i32, ry: i32, rw: i32, rh: i32, dw: i32, dh: i32, out: &mut Vec<u8>) {
    if rw <= 0 || rh <= 0 || dw <= 0 || dh <= 0 {
        out.clear();
        return;
    }
    let total = dw as usize * dh as usize * 4;
    out.resize(total, 0);
    let src_stride = sw as usize;
    let dst_w = dw as usize;
    for dy in 0..dh as usize {
        let sy = ry as usize + ((dy as u64 * rh as u64) / dh as u64) as usize;
        let srow = sy * src_stride + rx as usize;
        let drow = dy * dst_w;
        for dx in 0..dst_w {
            let sx = srow + ((dx as u64 * rw as u64) / dw as u64) as usize;
            let s = sx * 4;
            let d = (drow + dx) * 4;
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
}

struct ScaleJob {
    hwnd: isize,
    scale_gen: u32,
    img: Arc<decode::Img>,
    key: cache::ScaleKey,
}

/// Single-flight coalescing queue: at most one WIC scaler worker runs at a time, and any burst of
/// new requests replaces `pending` so superseded full-res bitmaps are dropped immediately.
pub(crate) struct ScaleQueue<T> {
    active: bool,
    pending: Option<T>,
}

impl<T> ScaleQueue<T> {
    pub(crate) const fn new() -> Self {
        Self { active: false, pending: None }
    }

    /// Queues `job`, returning `(spawn_worker, replaced_job)` so callers drop superseded jobs outside the lock.
    pub(crate) fn enqueue(&mut self, job: T) -> (bool, Option<T>) {
        let replaced = self.pending.replace(job);
        let spawn = !self.active;
        self.active = true;
        (spawn, replaced)
    }

    /// Takes the newest pending job for the active worker, or marks the worker idle when drained.
    pub(crate) fn take_next(&mut self) -> Option<T> {
        let next = self.pending.take();
        if next.is_none() {
            self.active = false;
        }
        next
    }

    /// Drops any queued job that has not started yet.
    pub(crate) fn clear_pending(&mut self) -> Option<T> {
        self.pending.take()
    }
}

static SCALE_QUEUE: Mutex<ScaleQueue<ScaleJob>> = Mutex::new(ScaleQueue::new());

fn scale_worker() {
    let _com = decode::com_guard();
    loop {
        let Some(job) = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).take_next() else {
            return;
        };
        if job.scale_gen != SCALE_GEN.load(Relaxed) {
            continue;
        }
        let Some(px) = decode::scaled_rect(&job.img, job.key.src_x, job.key.src_y, job.key.src_w, job.key.src_h, job.key.dst_w, job.key.dst_h) else {
            continue;
        };
        drop(job.img);
        if job.scale_gen != SCALE_GEN.load(Relaxed) {
            continue;
        }
        let ptr = Box::into_raw(Box::new((job.scale_gen, job.key, px)));
        if unsafe { PostMessageW(job.hwnd as HWND, WM_SCALED, 0, ptr as isize) } == 0 {
            drop(unsafe { Box::from_raw(ptr) });
        }
    }
}

pub(crate) fn cancel_hq(hwnd: HWND) {
    SCALE_GEN.fetch_add(1, Relaxed);
    let dropped = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).clear_pending();
    drop(dropped);
    APP.with_borrow_mut(|a| a.pending_scale = None);
    unsafe { KillTimer(hwnd, TIMER_HQ) };
}

pub(crate) fn spawn_hq_scale(hwnd: HWND, img: Arc<decode::Img>, key: cache::ScaleKey) {
    let scale_gen = SCALE_GEN.fetch_add(1, Relaxed) + 1;
    let job = ScaleJob { hwnd: hwnd as isize, scale_gen, img, key };
    let (spawn, dropped) = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).enqueue(job);
    drop(dropped);
    if spawn && std::thread::Builder::new().spawn(scale_worker).is_err() {
        let dropped = {
            let mut q = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            q.active = false;
            q.pending.take()
        };
        drop(dropped);
    }
}

/// Computes the desired WIC cache key when zoomed out (`z < 1.0`), along with the full-image clipped blit rect
/// and whether the key covers the whole picture (allowing instant panning without re-scaling).
pub(crate) fn wanted_scale(a: &App, cw: i32, ch: i32) -> Option<(cache::ScaleKey, BlitRect, bool)> {
    let (z, x, y) = view(a, cw as f64, ch as f64)?;
    if z >= 1.0 {
        return None;
    }
    let i = a.img.as_ref()?;
    let (dw, dh) = ((i.w as f64 * z).round() as i32, (i.h as f64 * z).round() as i32);
    let r = clip_blit(cw, ch, i.w, i.h, x, y, z, z)?;
    if dw > 0 && dh > 0 && (dw as i64) * (dh as i64) <= FULL_SCALE_MAX_PIXELS {
        Some((cache::ScaleKey::full(a.img_gen, i.w, i.h, dw, dh), r, true))
    } else {
        let key = cache::ScaleKey { shot: a.img_gen, src_x: r.src_x, src_y: r.src_y, src_w: r.src_w, src_h: r.src_h, dst_w: r.dst_w, dst_h: r.dst_h };
        Some((key, r, false))
    }
}

pub(crate) unsafe fn blit_dib(mem: HDC, sw: i32, sh: i32, px: &[u8], dst_x: i32, dst_y: i32, dst_w: i32, dst_h: i32, src_x: i32, src_y_gdi: i32, src_w: i32, src_h: i32) {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        // an animation has no smooth copy that comes a moment later
        SetStretchBltMode(mem, if MOVING.load(Relaxed) && dst_w < src_w { HALFTONE } else { COLORONCOLOR } as _);
        SetBrushOrgEx(mem, 0, 0, null_mut());
        StretchDIBits(mem, dst_x, dst_y, dst_w, dst_h, src_x, src_y_gdi, src_w, src_h, px.as_ptr() as _, &bi, DIB_RGB_COLORS, SRCCOPY);
    }
}

pub(crate) unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (cw, ch) = (rc.right, rc.bottom);
        thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
        let mem = FRAME.with(|f| f.get(dc, cw, ch));
        if mem.is_null() {
            EndPaint(hwnd, &ps);
            return;
        }
        let b = CreateSolidBrush(BG[2] as u32 | (BG[1] as u32) << 8 | (BG[0] as u32) << 16);
        FillRect(mem, &rc, b);
        DeleteObject(b as _);
        let mut start_hq: Option<(Arc<decode::Img>, cache::ScaleKey)> = None;
        let mut arm_timer = false;
        APP.with_borrow_mut(|a| {
            if let Some((z, x, y)) = view(a, cw as f64, ch as f64) {
                let Some(i) = a.img.clone() else { return };
                if z < 1.0 {
                    let Some((key, r, is_full)) = wanted_scale(a, cw, ch) else { return };
                    if let Some(p) = a.small.get(key) {
                        if is_full {
                            if let Some(fr) = clip_blit(cw, ch, key.dst_w, key.dst_h, x, y, 1.0, 1.0) {
                                blit_dib(mem, key.dst_w, key.dst_h, p, fr.dst_x, fr.dst_y, fr.dst_w, fr.dst_h, fr.src_x, fr.gdi_src_y(key.dst_h), fr.src_w, fr.src_h);
                            }
                        } else {
                            blit_dib(mem, key.dst_w, key.dst_h, p, r.dst_x, r.dst_y, r.dst_w, r.dst_h, 0, 0, key.dst_w, key.dst_h);
                        }
                        return;
                    }
                    // Instant preview while WIC refines off the UI thread.
                    if r.src_w >= 32768 || r.src_h >= 32768 || r.dst_w >= 32768 || r.dst_h >= 32768 {
                        nearest_sample(&i.bgra, i.w, r.src_x, r.src_y, r.src_w, r.src_h, r.dst_w, r.dst_h, &mut a.scratch);
                        blit_dib(mem, r.dst_w, r.dst_h, &a.scratch, r.dst_x, r.dst_y, r.dst_w, r.dst_h, 0, 0, r.dst_w, r.dst_h);
                    } else if i.w > r.src_w * 2 {
                        decode::crop_bgra(&i.bgra, i.w, r.src_x, r.src_y, r.src_w, r.src_h, &mut a.scratch);
                        blit_dib(mem, r.src_w, r.src_h, &a.scratch, r.dst_x, r.dst_y, r.dst_w, r.dst_h, 0, 0, r.src_w, r.src_h);
                    } else {
                        blit_dib(mem, i.w, i.h, &i.bgra, r.dst_x, r.dst_y, r.dst_w, r.dst_h, r.src_x, r.gdi_src_y(i.h), r.src_w, r.src_h);
                    }
                    if a.pending_scale != Some(key) && !MOVING.load(Relaxed) {
                        if a.immediate_hq {
                            a.immediate_hq = false;
                            a.pending_scale = Some(key);
                            start_hq = Some((i, key));
                        } else {
                            arm_timer = true;
                        }
                    }
                } else if let Some(r) = clip_blit(cw, ch, i.w, i.h, x, y, z, z) {
                    if i.w > r.src_w * 2 {
                        decode::crop_bgra(&i.bgra, i.w, r.src_x, r.src_y, r.src_w, r.src_h, &mut a.scratch);
                        blit_dib(mem, r.src_w, r.src_h, &a.scratch, r.dst_x, r.dst_y, r.dst_w, r.dst_h, 0, 0, r.src_w, r.src_h);
                    } else {
                        blit_dib(mem, i.w, i.h, &i.bgra, r.dst_x, r.dst_y, r.dst_w, r.dst_h, r.src_x, r.gdi_src_y(i.h), r.src_w, r.src_h);
                    }
                }
            } else {
                let old = SelectObject(mem, a.font as _);
                SetBkMode(mem, TRANSPARENT as _);
                SetTextColor(mem, 0x93_8e_8e);
                let mut r = rc;
                let t = wide(if a.files.is_empty() { winrust_common::t!("Откройте фото этой программой или перетащите его сюда", "Open a picture with this program, or drop one here", ar: "افتح صورة بهذا البرنامج، أو أفلت واحدة هنا", ja: "このプログラムで画像を開くか、ここにドロップしてください", pt: "Abra uma imagem com este programa ou solte uma aqui", zh: "用它打开一张图片，或把图片拖到这里", es: "Abre una imagen con este programa o suéltala aquí", de: "Öffnen Sie ein Bild mit diesem Programm oder ziehen Sie eines hierher", fr: "Ouvrez une image avec ce programme ou déposez-la ici", tr: "Bu programla bir resim aç veya buraya sürükle", tw: "使用此程式開啟圖片，或將圖片拖曳至此", uk: "Відкрийте фото цією програмою або перетягніть його сюди", it: "Apri un'immagine con questo programma, oppure trascinane una qui") } else { &a.note });
                DrawTextW(mem, t.as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(mem, old); // the DC is kept, the font changes with the DPI
            }
        });
        if let Some((img, key)) = start_hq {
            spawn_hq_scale(hwnd, img, key);
        } else if arm_timer {
            SetTimer(hwnd, TIMER_HQ, HQ_DELAY_MS, None);
        }
        buttons::draw(mem, cw, ch);
        FRAME.with(|f| f.show(dc, &rc));
        EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
mod tests {
    use super::ScaleQueue;
    use std::sync::{Arc, Mutex, mpsc};

    #[test]
    fn scale_queue_coalesces_bursts_and_drops_superseded_arcs_immediately() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);
        let a3 = Arc::new(3u32);
        let a4 = Arc::new(4u32);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a1));
        assert!(spawn && dropped.is_none() && q.active);

        let running = q.take_next().expect("first job");
        assert_eq!(*running, 1);
        assert!(q.active);

        // Rapid burst while job 1 is in flight: only the newest pending job survives.
        let (spawn, dropped) = q.enqueue(Arc::clone(&a2));
        assert!(!spawn && dropped.is_none() && Arc::strong_count(&a2) == 2);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a3));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a2), 1, "superseded job 2 must be dropped immediately");
        assert_eq!(Arc::strong_count(&a3), 2);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a4));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a3), 1, "superseded job 3 must be dropped immediately");
        assert_eq!(Arc::strong_count(&a4), 2);

        // Worker finishes job 1, drains job 4, then resets active = false.
        drop(running);
        assert_eq!(Arc::strong_count(&a1), 1);

        let next = q.take_next().expect("latest queued job");
        assert_eq!(*next, 4);
        assert!(q.active);
        drop(next);
        assert_eq!(Arc::strong_count(&a4), 1);

        assert!(q.take_next().is_none());
        assert!(!q.active);

        // Next submission spawns a fresh worker.
        let a5 = Arc::new(5u32);
        let (spawn, dropped) = q.enqueue(Arc::clone(&a5));
        assert!(spawn && dropped.is_none() && q.active);
    }

    #[test]
    fn scale_queue_coalesces_before_worker_starts() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a1));
        assert!(spawn && dropped.is_none());
        let (spawn, dropped) = q.enqueue(Arc::clone(&a2));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a1), 1, "replaced before worker even took it");

        let job = q.take_next().expect("newest job");
        assert_eq!(*job, 2);
        drop(job);
        assert!(q.take_next().is_none());
        assert!(!q.active);
    }

    #[test]
    fn scale_queue_cancel_drops_pending_and_resets_when_worker_finishes() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);

        assert!(q.enqueue(Arc::clone(&a1)).0);
        let running = q.take_next().expect("active job");
        assert!(!q.enqueue(Arc::clone(&a2)).0);
        assert_eq!(Arc::strong_count(&a2), 2);

        let cleared = q.clear_pending();
        assert!(cleared.is_some());
        drop(cleared);
        assert_eq!(Arc::strong_count(&a2), 1, "cancel must drop queued Arc immediately");
        assert!(q.active, "in-flight worker is still active until it drains");

        drop(running);
        assert!(q.take_next().is_none());
        assert!(!q.active);
    }

    #[test]
    fn scale_queue_runs_single_worker_across_concurrent_burst() {
        let q = Arc::new(Mutex::new(ScaleQueue::<Arc<u32>>::new()));
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let release_rx = Arc::new(Mutex::new(release_rx));

        let mut handles = Vec::new();
        let mut submit = |val: Arc<u32>| {
            let (spawn, dropped) = q.lock().unwrap().enqueue(val);
            drop(dropped);
            if spawn {
                let q = Arc::clone(&q);
                let started_tx = started_tx.clone();
                let release_rx = Arc::clone(&release_rx);
                let done_tx = done_tx.clone();
                handles.push(std::thread::spawn(move || {
                    loop {
                        let Some(job) = q.lock().unwrap().take_next() else {
                            return;
                        };
                        let id = *job;
                        if id == 0 {
                            let _ = started_tx.send(());
                            let _ = release_rx.lock().unwrap().recv();
                        }
                        drop(job);
                        let _ = done_tx.send(id);
                    }
                }));
            }
        };

        let first = Arc::new(0u32);
        submit(Arc::clone(&first));
        started_rx.recv().unwrap();

        let burst: Vec<_> = (1..=16u32).map(Arc::new).collect();
        for item in &burst {
            submit(Arc::clone(item));
        }
        assert_eq!(handles.len(), 1, "burst must never spawn a second worker");
        for item in &burst[..burst.len() - 1] {
            assert_eq!(Arc::strong_count(item), 1, "superseded job {} must already be dropped", *item);
        }
        assert_eq!(Arc::strong_count(burst.last().unwrap()), 2);

        release_tx.send(()).unwrap();
        assert_eq!(done_rx.recv().unwrap(), 0);
        assert_eq!(done_rx.recv().unwrap(), 16);
        assert!(done_rx.try_recv().is_err());

        for h in handles {
            h.join().unwrap();
        }
        assert!(!q.lock().unwrap().active);
        assert_eq!(Arc::strong_count(&first), 1);
        assert_eq!(Arc::strong_count(burst.last().unwrap()), 1);
    }
}

