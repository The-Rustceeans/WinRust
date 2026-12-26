//! GPU content-path experiments for the Start panel. Two entry points, neither shown nor installed by default:
//!
//! - `topbar --gpu-preview [file.bmp]` renders a Start-panel-shaped scene through rust-glass headless and writes it
//!   as a BMP with its per-piece frame cost (phase 1 of the panel scene experiment: a look at the picture).
//! - `cargo test -p topbar --bin topbar gpu_probe -- --ignored --nocapture` times 45 plain text rows (the budget
//!   measurement the architecture decision was made from).

use rust_glass::headless::Headless;
use rust_glass::prelude::*;

/// Windows-style Start at 150 % DPI: 560x640 logical points.
const W: u32 = 840;
const H: u32 = 960;
const PPP: f32 = 1.5;

const TILE_NAMES: [&str; 18] = [
    "Edge 浏览器", "文件资源管理器", "设置", "VS Code", "Chrome", "微信",
    "记事本", "计算器", "画图", "QQ音乐", "网易云音乐", "Steam",
    "PotPlayer", "WPS Office", "钉钉", "飞书", "7-Zip", "Everything",
];
const REC_NAMES: [&str; 4] = ["周报.docx", "旅行照片", "会议纪要.txt", "季度预算.xlsx"];
const APP_NAMES: [&str; 12] = [
    "Adobe Photoshop 2024", "AutoCAD", "Blender", "Discord", "Epic Games", "Firefox",
    "GIMP", "Hexo", "IntelliJ IDEA", "JetBrains Toolbox", "Kubernetes", "LibreOffice",
];

/// One tile colour as RGBA pixels: a flat square; the corner rounding happens at draw time.
fn icon_px(c: [u8; 3]) -> Vec<u8> {
    let mut px = vec![0u8; 40 * 40 * 4];
    for p in px.chunks_exact_mut(4) {
        p.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    px
}

struct Panel {
    icons: Vec<ImageId>,
}

impl App for Panel {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        if self.icons.is_empty() {
            let colours = [[66, 133, 244], [52, 168, 83], [251, 188, 5], [234, 67, 53], [128, 96, 220], [0, 150, 180]];
            self.icons = colours.iter().map(|c| ctx.add_image(40, 40, icon_px(*c))).collect();
        }
        // the scene, in logical points of a 560x640 panel
        region(ctx, "search", rect(10.0, 10.0, 540.0, 32.0), |ui| {
            ui.label("搜索应用、文件和设置");
        });
        region(ctx, "pins-head", rect(16.0, 52.0, 300.0, 24.0), |ui| {
            ui.label("已固定");
        });
        for (i, name) in TILE_NAMES.iter().enumerate() {
            let (col, row) = ((i % 6) as f32, (i / 6) as f32);
            let (x, y) = (14.0 + col * 90.0, 80.0 + row * 96.0);
            let icon = self.icons[i % self.icons.len()];
            region(ctx, ("tile", i), rect(x, y, 86.0, 92.0), |ui| {
                ui.vertical(86.0, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.image(icon, vec2(40.0, 40.0), 8.0);
                    });
                    ui.horizontal_centered(|ui| {
                        ui.label(name);
                    });
                });
            });
        }
        region(ctx, "rec-head", rect(16.0, 372.0, 300.0, 24.0), |ui| {
            ui.label("推荐的项目");
        });
        for (i, name) in REC_NAMES.iter().enumerate() {
            let icon = self.icons[(i + 2) % self.icons.len()];
            let y = 400.0 + i as f32 * 44.0;
            region(ctx, ("rec", i), rect(14.0, y, 530.0, 42.0), |ui| {
                ui.horizontal(|ui| {
                    ui.image(icon, vec2(28.0, 28.0), 6.0);
                    ui.label(name);
                });
            });
        }
        region(ctx, "apps-head", rect(16.0, 588.0, 300.0, 24.0), |ui| {
            ui.label("所有应用");
        });
        for (i, name) in APP_NAMES.iter().enumerate() {
            let icon = self.icons[i % self.icons.len()];
            let y = 616.0 + i as f32 * 30.0;
            region(ctx, ("app-icon", i), rect(12.0, y + 4.0, 22.0, 22.0), |ui| {
                ui.image(icon, vec2(20.0, 20.0), 4.0);
            });
            region(ctx, ("app-label", i), rect(40.0, y + 3.0, 490.0, 24.0), |ui| {
                ui.label(name);
            });
        }
        for (i, l) in ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"].iter().enumerate() {
            region(ctx, ("rail", i), rect(540.0, 616.0 + i as f32 * 26.0, 14.0, 24.0), |ui| {
                ui.label(l);
            });
        }
    }
}

/// Lossless WebP, the shot path's encoder: drop the alpha (the panel scene is opaque) and hand over RGB.
fn write_webp(file: &str, rgba: &[u8], w: u32, h: u32) {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&[p[0], p[1], p[2]]);
    }
    let f = match std::fs::File::create(file) {
        Ok(f) => f,
        Err(e) => {
            println!("gpu-preview: cannot write {file}: {e}");
            return;
        }
    };
    let ok = image_webp::WebPEncoder::new(std::io::BufWriter::new(f)).encode(&rgb, w, h, image_webp::ColorType::Rgb8).is_ok();
    println!("gpu-preview: {file} written: {ok}");
}

/// Handles `topbar --gpu-preview [file]` before the normal startup; true when the preview was rendered.
pub(crate) fn preview_from_args() -> bool {
    if !winrust_common::launch::args().any(|a| a == "--gpu-preview") {
        return false;
    }
    let file = winrust_common::launch::args().skip_while(|a| a != "--gpu-preview").nth(1).unwrap_or_else(|| "start-gpu-preview.bmp".to_string());
    run(&file);
    true
}

/// `--gpu-preview [file.bmp]`: one Start-panel scene, a BMP, and the per-piece frame cost on this machine.
pub fn run(file: &str) {
    let mut hl = match Headless::new(W, H, PPP) {
        Ok(h) => h,
        Err(e) => {
            println!("gpu-preview: no gpu adapter: {e}");
            return;
        }
    };
    hl.set_full_redraw(true); // a scroll dirties the whole viewport: worst case is the honest number
    let mut app = Panel { icons: Vec::new() };
    hl.step(&mut app, 1.0 / 60.0, &[]); // warm: shaders, pipelines and the text atlas are built here
    let _ = hl.pixels();
    let n = 20;
    let (mut ui, mut enc, mut px, mut wall) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut last = Vec::new();
    for _ in 0..n {
        let t = std::time::Instant::now();
        hl.step(&mut app, 1.0 / 60.0, &[]);
        ui += hl.info.last.ui_ms;
        enc += hl.info.last.encode_ms;
        let t1 = std::time::Instant::now();
        last = hl.pixels();
        px += t1.elapsed().as_secs_f32() * 1000.0;
        wall += t.elapsed().as_secs_f32() * 1000.0;
    }
    write_webp(file, &last, W, H);
    println!(
        "gpu-preview: {file} ({}x{}), per frame over {n}: ui {:.2} ms, encode+render {:.2} ms, readback {:.2} ms, wall {:.2} ms",
        W, H,
        ui / n as f32,
        enc / n as f32,
        px / n as f32,
        wall / n as f32
    );
}

#[cfg(test)]
mod timing {
    use super::*;

    #[test]
    #[ignore]
    fn gpu_frame_cost_at_panel_size() {
        let rows: Vec<String> = (0..45).map(|i| format!("App number {i} — некоторая программа")).collect();
        let mut hl = Headless::new(1200, 1050, 1.5).expect("no gpu adapter");
        hl.set_full_redraw(true);
        let mut app = Rows { rows };
        hl.step(&mut app, 1.0 / 60.0, &[]);
        let _ = hl.pixels();
        let n = 30;
        let (mut ui, mut enc, mut gpu, mut px, mut wall) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for _ in 0..n {
            let t = std::time::Instant::now();
            hl.step(&mut app, 1.0 / 60.0, &[]);
            let f = &hl.info.last;
            ui += f.ui_ms;
            enc += f.encode_ms;
            gpu += f.gpu_ms.unwrap_or(0.0);
            let t1 = std::time::Instant::now();
            let _ = hl.pixels();
            px += t1.elapsed().as_secs_f32() * 1000.0;
            wall += t.elapsed().as_secs_f32() * 1000.0;
        }
        println!(
            "gpu_probe over {n} frames: ui {:.2} ms, encode+render {:.2} ms, gpu busy {:.2} ms, readback {:.2} ms, wall {:.2} ms",
            ui / n as f32,
            enc / n as f32,
            gpu / n as f32,
            px / n as f32,
            wall / n as f32
        );
    }

    struct Rows {
        rows: Vec<String>,
    }

    impl App for Rows {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            region(ctx, "list", rect(0.0, 0.0, 1200.0, 1050.0), |ui| {
                for r in &self.rows {
                    ui.button(r.as_str());
                }
            });
        }
    }
}
