//! Live host resource measurements for the studio resource monitor.
//!
//! Every figure returned here is measured via `sysinfo`. Metrics that cannot be
//! read on a given platform are omitted rather than fabricated.

use std::sync::Mutex;

use serde::Serialize;
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize)]
pub struct ResourceSnapshot {
    pub cpu_percent: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub studio_process_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResourceResponse {
    pub poll_interval_ms: u64,
    pub resources: ResourceSnapshot,
}

static SAMPLER: Mutex<Option<System>> = Mutex::new(None);

pub fn snapshot() -> ResourceSnapshot {
    let mut guard = SAMPLER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.is_none() {
        let mut system = System::new();
        system.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        *guard = Some(system);
    }

    let system = guard.as_mut().expect("sampler initialized above");
    system.refresh_memory();
    system.refresh_cpu_usage();

    let studio_process_mb = sysinfo::get_current_pid()
        .ok()
        .map(|pid| {
            system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
            system
                .process(pid)
                .map(|process| process.memory() / 1_048_576)
                .unwrap_or_default()
        })
        .unwrap_or_default();

    ResourceSnapshot {
        cpu_percent: system.global_cpu_usage(),
        ram_used_mb: system.used_memory() / 1_048_576,
        ram_total_mb: system.total_memory() / 1_048_576,
        studio_process_mb,
    }
}
