//! Pure GPU visibility rules: hide specific adapters by name or known virtual/indirect display adapters
//! without disabling them in Windows (#3291).
use crate::{data::GpuState, draw::PerfKind, gpu::Adapter, store::Settings};

/// Substrings that unmistakably identify virtual/indirect display drivers across vendors.
const VIRTUAL_NAMES: &[&str] = &[
    "microsoft remote display",
    "microsoft basic render",
    "microsoft basic display",
    "virtual display",
    "indirect display",
    "iddsampledriver",
    "parsec virtual",
    "gameviewer virtual",
    "luminoncore",
    "spacedesk",
    "citrix indirect",
    "meta virtual monitor",
    "virtual desktop monitor",
    "usbmmidd",
];

/// Whether an adapter looks like a virtual/indirect display adapter rather than real GPU hardware.
pub fn is_virtual_gpu(name: &str, dedicated_vram: u64, software_flag: bool) -> bool {
    if software_flag {
        return true;
    }
    let lower = name.trim().to_ascii_lowercase();
    if VIRTUAL_NAMES.iter().any(|pat| lower.contains(pat)) {
        return true;
    }
    lower.contains("vmware svga") && dedicated_vram == 0
}

/// Splits a `hide_gpu=` setting value into trimmed non-empty adapter names.
/// Supports both one name per line and hand-edited `|`- or `;`-separated lists.
pub fn parse_hide_gpu_value(value: &str) -> Vec<String> {
    value
        .split(['|', ';'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// Exact case-insensitive trimmed match against the hidden adapter list.
pub fn name_hidden(list: &[String], name: &str) -> bool {
    let target = name.trim().to_lowercase();
    !target.is_empty() && list.iter().any(|entry| entry.trim().to_lowercase() == target)
}

/// Adds `name` to `list` (trimmed, deduplicated case-insensitively). Returns `true` if inserted.
pub fn add_hidden_name(list: &mut Vec<String>, name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || name_hidden(list, trimmed) {
        return false;
    }
    list.push(trimmed.to_string());
    true
}

/// Removes every case-insensitive match of `name` from `list`. Returns `true` if any entry was removed.
#[cfg_attr(not(test), allow(dead_code))]
pub fn remove_hidden_name(list: &mut Vec<String>, name: &str) -> bool {
    let target = name.trim().to_lowercase();
    if target.is_empty() {
        return false;
    }
    let before = list.len();
    list.retain(|entry| entry.trim().to_lowercase() != target);
    list.len() != before
}

/// Whether `adapter` should be skipped in the Performance sidebar according to user settings.
pub fn adapter_hidden(adapter: &Adapter, reg_vram: u64, hide_gpu: &[String], hide_virtual_gpu: bool) -> bool {
    if name_hidden(hide_gpu, &adapter.name) {
        return true;
    }
    if hide_virtual_gpu && !adapter.npu {
        let vram = adapter.dedicated.max(reg_vram);
        return is_virtual_gpu(&adapter.name, vram, adapter.software);
    }
    false
}

pub fn is_hidden(g: &GpuState, cfg: &Settings) -> bool {
    adapter_hidden(&g.adapter, g.reg.vram, &cfg.hide_gpu, cfg.hide_virtual_gpu)
}

/// Raw `Data::gpus` indices that remain visible in the Performance sidebar, preserving DXGI order.
pub fn visible_gpu_indices(gpus: &[GpuState], cfg: &Settings) -> Vec<usize> {
    (0..gpus.len()).filter(|&i| !is_hidden(&gpus[i], cfg)).collect()
}

/// Keeps `current` if still visible; if a GPU tile was hidden, selects the next (or previous) visible GPU,
/// falling back to `PerfKind::Cpu` when no GPU remains visible.
pub fn fallback_perf_sel(current: PerfKind, visible_kinds: &[PerfKind]) -> PerfKind {
    if visible_kinds.contains(&current) {
        return current;
    }
    if let PerfKind::Gpu(old) = current {
        if let Some(&next) = visible_kinds.iter().find(|&&k| matches!(k, PerfKind::Gpu(i) if i > old)) {
            return next;
        }
        if let Some(&prev) = visible_kinds.iter().rev().find(|&&k| matches!(k, PerfKind::Gpu(_))) {
            return prev;
        }
    }
    PerfKind::Cpu
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_gpu(name: &str, dedicated: u64, software: bool, npu: bool) -> GpuState {
        GpuState {
            adapter: Adapter { name: name.into(), dedicated, software, npu, ..Default::default() },
            reg: Default::default(),
            util: 0.0,
            ded_used: 0,
            shr_used: 0,
            temp: None,
            series: Default::default(),
        }
    }

    #[test]
    fn virtual_gpu_detection_matches_virtual_and_preserves_real_hardware() {
        for name in [
            "GameViewer Virtual Display Adapter",
            "Microsoft Remote Display Adapter",
            "Parsec Virtual Display Adapter",
            "IddSampleDriver Device HDR",
            "Citrix Indirect Display Adapter",
            "LuminonCore IDDCX Adapter",
            "spacedesk Graphics Adapter",
        ] {
            assert!(is_virtual_gpu(name, 0, false), "expected virtual: {name}");
        }
        assert!(is_virtual_gpu("VMware SVGA 3D", 0, false));
        assert!(!is_virtual_gpu("VMware SVGA 3D", 128 << 20, false));
        assert!(is_virtual_gpu("Custom Software Adapter", 0, true));

        for (name, vram) in [
            ("AMD Radeon(TM) 610M", 512 << 20),
            ("AMD Radeon(TM) 610M", 0),
            ("NVIDIA GeForce RTX 4090 Laptop GPU", 16 << 30),
            ("Intel(R) Iris(R) Xe Graphics", 128 << 20),
            ("Qualcomm(R) Adreno(TM) X1-85 GPU", 0),
            ("Intel(R) Arc(TM) B580 Graphics", 12 << 30),
        ] {
            assert!(!is_virtual_gpu(name, vram, false), "false positive for real GPU: {name}");
        }
    }

    #[test]
    fn hide_gpu_list_matches_case_insensitively_and_deduplicates() {
        let mut list = vec![];
        assert!(add_hidden_name(&mut list, "  GameViewer Virtual Display Adapter  "));
        assert!(!add_hidden_name(&mut list, "gameviewer virtual display adapter"));
        assert!(!add_hidden_name(&mut list, "   "));
        assert!(add_hidden_name(&mut list, "Microsoft Remote Display Adapter"));
        assert_eq!(list, ["GameViewer Virtual Display Adapter", "Microsoft Remote Display Adapter"]);

        assert!(name_hidden(&list, "GAMEVIEWER VIRTUAL DISPLAY ADAPTER"));
        assert!(name_hidden(&list, "  microsoft remote display adapter "));
        assert!(!name_hidden(&list, "GameViewer Virtual Display")); // exact match only
        assert!(!name_hidden(&list, "NVIDIA GeForce RTX 4090 Laptop GPU"));

        assert!(remove_hidden_name(&mut list, "gameviewer virtual display adapter"));
        assert!(!remove_hidden_name(&mut list, "nonexistent"));
        assert_eq!(list, ["Microsoft Remote Display Adapter"]);

        assert_eq!(
            parse_hide_gpu_value(" Adapter A | Adapter B ; ; Adapter C "),
            ["Adapter A", "Adapter B", "Adapter C"]
        );
    }

    #[test]
    fn visible_gpu_indices_and_selection_fallback_handle_hidden_adapters() {
        let gpus = vec![
            mk_gpu("AMD Radeon(TM) 610M", 512 << 20, false, false),
            mk_gpu("NVIDIA GeForce RTX 4090 Laptop GPU", 16 << 30, false, false),
            mk_gpu("GameViewer Virtual Display Adapter", 0, false, false),
            mk_gpu("Microsoft Remote Display Adapter", 0, false, false),
            mk_gpu("NPU Compute Accelerator Device", 0, false, true),
        ];

        // Hide virtual GPUs leaves both real GPUs and the NPU visible.
        let mut cfg = Settings::default();
        cfg.hide_virtual_gpu = true;
        assert_eq!(visible_gpu_indices(&gpus, &cfg), vec![0, 1, 4]);

        // Hide by explicit name works independently of hide_virtual_gpu.
        cfg.hide_virtual_gpu = false;
        cfg.hide_gpu = vec!["gameviewer virtual display adapter".into(), "amd radeon(tm) 610m".into()];
        assert_eq!(visible_gpu_indices(&gpus, &cfg), vec![1, 3, 4]);

        // Selection fallback: next visible GPU -> previous visible GPU -> CPU.
        let kinds = vec![PerfKind::Cpu, PerfKind::Mem, PerfKind::Gpu(0), PerfKind::Gpu(2)];
        assert_eq!(fallback_perf_sel(PerfKind::Gpu(0), &kinds), PerfKind::Gpu(0));
        assert_eq!(fallback_perf_sel(PerfKind::Gpu(1), &kinds), PerfKind::Gpu(2));
        assert_eq!(fallback_perf_sel(PerfKind::Gpu(3), &kinds), PerfKind::Gpu(2));

        let no_gpus = vec![PerfKind::Cpu, PerfKind::Mem];
        assert_eq!(fallback_perf_sel(PerfKind::Gpu(0), &no_gpus), PerfKind::Cpu);
    }
}
