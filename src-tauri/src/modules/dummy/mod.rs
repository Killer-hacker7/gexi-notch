use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

/// Phase 1 dummy module to verify per-module on/off switches (SH-04) and
/// zero-resource-leak teardown via `ModuleHandle`.
pub struct DummyModule;

impl Module for DummyModule {
    fn id(&self) -> &'static str {
        "dummy"
    }

    fn name(&self) -> &'static str {
        "Dummy Pulse"
    }

    fn description(&self) -> &'static str {
        "Sample module that emits a 1s pulse while enabled"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let count = Arc::new(AtomicU64::new(0));
        let bus = ctx.bus.clone();
        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(1), move || {
                let next = count.fetch_add(1, Ordering::Relaxed) + 1;
                bus.publish(AppEvent::DummyTick { count: next });
            });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}
