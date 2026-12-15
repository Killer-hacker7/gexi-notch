use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform::{self, HardwareStatus};

const MAX_SAMPLES: usize = 60;

#[derive(Debug, Clone, Serialize)]
pub struct SysSample {
    pub cpu_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub disk_used_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SysmonSnapshot {
    pub samples: Vec<SysSample>,
    pub hardware: HardwareStatus,
}

#[derive(Clone, Default)]
pub struct SysmonEngine {
    panel_open: Arc<AtomicBool>,
    samples: Arc<Mutex<VecDeque<SysSample>>>,
}

impl SysmonEngine {
    pub fn set_panel_open(&self, open: bool) {
        self.panel_open.store(open, Ordering::SeqCst);
        if open && self.snapshot().samples.is_empty() {
            let mut sys = System::new_with_specifics(
                RefreshKind::nothing()
                    .with_cpu(CpuRefreshKind::everything())
                    .with_memory(MemoryRefreshKind::everything()),
            );
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let used = sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            let total = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            let disks = Disks::new_with_refreshed_list();
            let (total_space, avail_space) = disks.iter().fold((0u64, 0u64), |acc, d| {
                (acc.0 + d.total_space(), acc.1 + d.available_space())
            });
            let disk_used_percent = if total_space > 0 {
                ((total_space - avail_space) as f64 / total_space as f64) * 100.0
            } else {
                0.0
            };
            self.push_sample(SysSample {
                cpu_percent: sys.global_cpu_usage(),
                ram_used_gb: used,
                ram_total_gb: total,
                disk_used_percent,
            });
        }
    }

    pub fn is_sampling(&self) -> bool {
        self.panel_open.load(Ordering::SeqCst)
    }

    pub fn push_sample(&self, sample: SysSample) -> SysmonSnapshot {
        let mut guard = match self.samples.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.len() >= MAX_SAMPLES {
            guard.pop_front();
        }
        guard.push_back(sample);
        SysmonSnapshot {
            samples: guard.iter().cloned().collect(),
            hardware: platform::read_hardware_status(),
        }
    }

    pub fn snapshot(&self) -> SysmonSnapshot {
        let guard = match self.samples.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        SysmonSnapshot {
            samples: guard.iter().cloned().collect(),
            hardware: platform::read_hardware_status(),
        }
    }
}

pub struct SysmonModule {
    pub engine: SysmonEngine,
}

impl Module for SysmonModule {
    fn id(&self) -> &'static str {
        "sysmon"
    }

    fn name(&self) -> &'static str {
        "System"
    }

    fn description(&self) -> &'static str {
        "60s CPU/RAM/disk graphs (paused when closed) and battery/Wi-Fi/volume"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let rx = Mutex::new(ctx.bus.subscribe());
        let sys = Arc::new(Mutex::new(System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        )));
        let disks = Arc::new(Mutex::new(Disks::new_with_refreshed_list()));
        let engine = self.engine.clone();
        let bus = ctx.bus.clone();

        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(1), move || {
                if let Ok(mut rx_guard) = rx.lock() {
                    while let Ok(ev) = rx_guard.try_recv() {
                        if matches!(ev, AppEvent::PanelHidden) {
                            engine.set_panel_open(false);
                        }
                    }
                }
                if !engine.is_sampling() {
                    return;
                }

                let (cpu_percent, ram_used_gb, ram_total_gb) = {
                    let mut s = match sys.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    s.refresh_cpu_usage();
                    s.refresh_memory();
                    let cpu = s.global_cpu_usage();
                    let used = s.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
                    let total = s.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
                    (cpu, used, total)
                };

                let disk_used_percent = {
                    let mut d = match disks.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    d.refresh(true);
                    let (total_space, avail_space) = d.iter().fold((0u64, 0u64), |acc, disk| {
                        (acc.0 + disk.total_space(), acc.1 + disk.available_space())
                    });
                    if total_space > 0 {
                        ((total_space - avail_space) as f64 / total_space as f64) * 100.0
                    } else {
                        0.0
                    }
                };

                let snap = engine.push_sample(SysSample {
                    cpu_percent,
                    ram_used_gb,
                    ram_total_gb,
                    disk_used_percent,
                });
                bus.publish(AppEvent::SysmonUpdated(snap));
            });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_stops_when_panel_closes() {
        let engine = SysmonEngine::default();
        assert!(!engine.is_sampling());

        engine.set_panel_open(true);
        assert!(engine.is_sampling());

        engine.set_panel_open(false);
        assert!(!engine.is_sampling());
    }
}
