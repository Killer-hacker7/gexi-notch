use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform;

pub struct EyesModule {
    pub fullscreen_hidden: Arc<AtomicBool>,
}

impl Module for EyesModule {
    fn id(&self) -> &'static str {
        "eyes"
    }

    fn name(&self) -> &'static str {
        "Notch Eyes"
    }

    fn description(&self) -> &'static str {
        "Subtle eyes in the notch that follow the cursor while moving"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let last_pos: Arc<Mutex<Option<(i32, i32)>>> = Arc::new(Mutex::new(None));
        let fs_hidden = Arc::clone(&self.fullscreen_hidden);
        let bus = ctx.bus.clone();
        let settings = Arc::clone(&ctx.settings);

        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_millis(33), move || {
                if fs_hidden.load(Ordering::Relaxed) {
                    return;
                }
                let Some((x, y)) = platform::cursor_pos() else {
                    return;
                };
                let mut guard = match last_pos.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                if *guard == Some((x, y)) {
                    return;
                }
                *guard = Some((x, y));

                let mon = platform::resolve_monitor(settings.get().monitor_id.as_deref());
                let cx = mon.left + mon.width / 2;
                let cy = mon.top + 16;
                let dx = ((x - cx) as f64 / (mon.width.max(1) as f64 / 2.0)).clamp(-1.0, 1.0);
                let dy = ((y - cy) as f64 / (mon.height.max(1) as f64 / 2.0)).clamp(-1.0, 1.0);
                let near = (dx * dx + dy * dy).sqrt() < 0.28;
                bus.publish(AppEvent::EyesMoved { dx, dy, near });
            });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}
