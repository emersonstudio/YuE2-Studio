//! Host hardware probe for local AI model sizing and backend selection.
//!
//! Reports measured CPU cores, system RAM, and GPU/VRAM (when detectable).
//! Metrics that cannot be queried on the current machine are returned as `None`
//! rather than fabricated.

use std::process::Command;

use serde::{Deserialize, Serialize};
use sysinfo::System;

const GIB: f64 = (1u64 << 30) as f64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub total_ram_gb: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vram_gb: Option<f64>,
    pub recommended_backend: String,
    pub recommended_tier: String,
}

pub fn detect() -> HardwareProfile {
    let mut system = System::new();
    system.refresh_memory();
    system.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());

    let cpu_cores = system.cpus().len().max(1);
    let total_ram_gb = ((system.total_memory() as f64 / GIB) * 10.0).round() / 10.0;
    let nvidia = probe_nvidia_smi();

    let (gpu_name, vram_gb, recommended_backend) = if let Some((name, vram)) = nvidia {
        (Some(name), Some(vram), "cuda".to_string())
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        // Apple Silicon shares unified system memory with Metal.
        (
            Some("Apple Silicon (Metal)".into()),
            Some((total_ram_gb * 0.7).round()),
            "metal".to_string(),
        )
    } else {
        (None, None, "cpu".to_string())
    };

    let effective_mem = vram_gb.unwrap_or(total_ram_gb * 0.5);
    let recommended_tier = if effective_mem >= 12.0 {
        "quality"
    } else if effective_mem >= 8.0 {
        "balanced"
    } else {
        "light"
    };

    HardwareProfile {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        cpu_cores,
        total_ram_gb,
        gpu_name,
        vram_gb,
        recommended_backend,
        recommended_tier: recommended_tier.into(),
    }
}

fn probe_nvidia_smi() -> Option<(String, f64)> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8(output.stdout).ok()?.lines().next()?.trim().to_owned();
    let (name, mib_str) = line.split_once(',')?;
    let mib: f64 = mib_str.trim().parse().ok()?;
    let gib = ((mib / 1024.0) * 10.0).round() / 10.0;
    Some((name.trim().to_string(), gib))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_detection_returns_positive_ram_and_valid_tier() {
        let profile = detect();
        assert!(profile.cpu_cores >= 1);
        assert!(profile.total_ram_gb > 0.0);
        assert!(matches!(
            profile.recommended_tier.as_str(),
            "light" | "balanced" | "quality"
        ));
    }
}
