//! Start panel GPU renderer: thread-local Headless, readback alpha-blit, and per-frame diagnostics.

use super::paint::Panel;
use super::*;
use rust_glass::headless::Headless;

thread_local! {
    static GPU: std::cell::RefCell<Option<Headless>> = const { std::cell::RefCell::new(None) };
    static ICONS: std::cell::RefCell<HashMap<String, (isize, ImageId)>> = std::cell::RefCell::new(HashMap::new());
    static FIRST_DUMP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Dumps the raw scene readback for the experiment log (lossless WebP, same encoder as the shot path).
fn write_webp_debug(file: &str, rgba: &[u8], w: u32, h: u32) {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&[p[0], p[1], p[2]]);
    }
    let f = match std::fs::File::create(file) {
        Ok(f) => f,
        Err(e) => {
            gpu_log(&format!("dump fail: {e}"));
            return;
        }
    };
    let ok = image_webp::WebPEncoder::new(std::io::BufWriter::new(f)).encode(&rgb, w, h, image_webp::ColorType::Rgb8).is_ok();
    gpu_log(&format!("dump {file}: {ok}"));
}

/// Renders the commands off screen and alpha-over blits the strip `[y0, y1)` into the frame DIB `bits`
/// (premultiplied BGRA). Returns false when there is no GPU: the caller paints with GDI.
pub(crate) unsafe fn draw(cmds: &[Cmd], bits: *mut u32, w: i32, h: i32, y0: i32, y1: i32, clip: Option<(usize, usize, [i32; 4])>) -> bool {
    if bits.is_null() || w <= 0 || h <= 0 || y1 <= y0 {
        gpu_log(&format!("refuse: bits_null={} w={w} h={h} y0={y0} y1={y1}", !bits.is_null()));
        return false;
    }
    let t_draw = std::time::Instant::now();
    GPU.with_borrow_mut(|gpu| {
        if gpu.is_none() {
            match Headless::new(w as u32, h as u32, 1.0) {
                Ok(hl) => *gpu = Some(hl),
                Err(e) => {
                    println!("gpu-panel: no adapter, staying on gdi: {e}");
                    return false;
                }
            }
        }
        let hl = gpu.as_mut().unwrap();
        hl.resize(w as u32, h as u32, 1.0);
        hl.set_full_redraw(true); // the list moves as a whole under the wheel: worst case every frame
        let mut app = Panel { cmds: cmds.to_vec(), icons: ICONS.with_borrow(|m| m.clone()), clip };
        hl.step(&mut app, 1.0 / 60.0, &[]);
        ICONS.with_borrow_mut(|m| *m = app.icons.clone()); // new icons are reused, not re-extracted, next frame
        let rgba = hl.pixels();
        if !FIRST_DUMP.get() {
            FIRST_DUMP.set(true);
            write_webp_debug("target/gpu-panel-rgba.webp", &rgba, w as u32, h as u32);
        }
        let frame = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
        for row in y0.max(0)..y1.min(h) {
            let srow = (row * w) as usize * 4;
            let drow = (row * w) as usize;
            for (i, d) in frame[drow..drow + w as usize].iter_mut().enumerate() {
                let a = rgba[srow + i * 4 + 3] as u32;
                let inv = 255 - a;
                let sr = (rgba[srow + i * 4] as u32 * a / 255) + ((*d >> 16 & 255) * inv / 255);
                let sg = (rgba[srow + i * 4 + 1] as u32 * a / 255) + ((*d >> 8 & 255) * inv / 255);
                let sb = (rgba[srow + i * 4 + 2] as u32 * a / 255) + ((*d & 255) * inv / 255);
                let sa = a + ((*d >> 24 & 255) * inv / 255);
                *d = (sa << 24) | (sr << 16) | (sg << 8) | sb;
            }
        }
        GPU_DRAW_US.fetch_add(t_draw.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
        GPU_DRAW_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        true
    })
}

/// Milliseconds since the system boot: stamps for the diagnostics log (also the frame gap measure).
fn now_ms() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}

static GPU_DRAW_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static GPU_DRAW_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Sub-phases of one GPU Start paint in microseconds: search+banner, cmds build, gpu draw, footer, letter rail.
static PS_ACC: [std::sync::atomic::AtomicU64; 6] = [
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
];

pub(crate) fn ps_note(m: [u64; 6]) {
    for (a, v) in PS_ACC.iter().zip(m) {
        a.fetch_add(v, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Times one Start-menu paint (microseconds) and summarizes every 10 frames: average/max paint duration, the
/// GPU scene's own share, its phases (base = fill/glass, content = the panel incl. the GPU scene, present =
/// the blit) and the span -> frames per second while scrolling. Summary only: a file write per frame distorted
/// the measurement. `gpu` says which renderer painted it.
pub(crate) fn paint_done(us: u64, gpu: bool, base_us: u64, content_us: u64, present_us: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    static N: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static SUM: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static MAX: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static T0: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static PH_BASE: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static PH_CONTENT: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    static PH_PRESENT: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];
    let i = usize::from(gpu);
    let now = now_ms();
    let n = N[i].fetch_add(1, Relaxed) + 1;
    if n == 1 {
        T0[i].store(now, Relaxed);
    }
    SUM[i].fetch_add(us, Relaxed);
    MAX[i].fetch_max(us, Relaxed);
    PH_BASE[i].fetch_add(base_us, Relaxed);
    PH_CONTENT[i].fetch_add(content_us, Relaxed);
    PH_PRESENT[i].fetch_add(present_us, Relaxed);
    if n < 10 {
        return;
    }
    let base = PH_BASE[i].swap(0, Relaxed) / n;
    let content = PH_CONTENT[i].swap(0, Relaxed) / n;
    let present = PH_PRESENT[i].swap(0, Relaxed) / n;
    N[i].store(0, Relaxed);
    let sum = SUM[i].swap(0, Relaxed);
    let mx = MAX[i].swap(0, Relaxed);
    let span = now.saturating_sub(T0[i].load(Relaxed)).max(1);
    let fps = (n - 1) * 1000 / span;
    let gd = if gpu { GPU_DRAW_US.swap(0, Relaxed) / GPU_DRAW_N.swap(0, Relaxed).max(1) } else { 0 };
    let ps: [u64; 6] = std::array::from_fn(|k| PS_ACC[k].swap(0, Relaxed) / n);
    gpu_log(&format!("frames gpu={} n={n} avg_us={} max_us={mx} gpu_draw_avg_us={gd} base_avg_us={base} content_avg_us={content} present_avg_us={present} span_ms={span} fps={fps} ps_ui={} ps_layout={} ps_cmds={} ps_draw={} ps_footer={} ps_rail={}", u8::from(gpu), sum / n, ps[0], ps[1], ps[2], ps[3], ps[4], ps[5]));
}

/// Diagnostics, one line per draw call: `%APPDATA%\WinRust\gpu-panel.log` (kept under a size cap), with the
/// workspace `target\gpu-panel.log` as the fallback when that directory cannot be written (a sandboxed preview).
pub(crate) fn gpu_log(line: &str) {
    use std::io::Write as _;
    let line = format!("[{}] {line}", now_ms());
    if let Some(p) = std::env::var_os("APPDATA").map(|d| std::path::PathBuf::from(d).join("WinRust").join("gpu-panel.log")) {
        if std::fs::metadata(&p).map(|m| m.len() >= 512 * 1024).unwrap_or(false) {
            return;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = writeln!(f, "{line}");
            return;
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("target/gpu-panel.log") {
        let _ = writeln!(f, "{line}");
    }
}
