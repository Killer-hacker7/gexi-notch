use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::core::settings::NotchStyle;
use crate::platform;

pub struct EyesModule {
    pub fullscreen_hidden: Arc<AtomicBool>,
}

struct CachedMonitor {
    id: Option<String>,
    at: Instant,
    cx: i32,
    cy: i32,
    half_w: f64,
    half_h: f64,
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
        let rx = Mutex::new(ctx.bus.subscribe());
        let panel_open = AtomicBool::new(false);
        let cached_monitor: Mutex<Option<CachedMonitor>> = Mutex::new(None);

        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_millis(33), move || {
                if let Ok(mut rx_guard) = rx.lock() {
                    while let Ok(ev) = rx_guard.try_recv() {
                        match ev {
                            AppEvent::PanelShown => panel_open.store(true, Ordering::Relaxed),
                            AppEvent::PanelHidden => panel_open.store(false, Ordering::Relaxed),
                            _ => {}
                        }
                    }
                }

                // Eyes are only visible when collapsed, not fullscreen-hidden, and in Notch or Island style.
                if panel_open.load(Ordering::Relaxed) || fs_hidden.load(Ordering::Relaxed) {
                    return;
                }
                let s = settings.get();
                if !matches!(s.style, NotchStyle::Notch | NotchStyle::Island) {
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

                let (cx, cy, half_w, half_h) = {
                    let mut mon_guard = match cached_monitor.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    let refresh = match &*mon_guard {
                        Some(m) => m.id != s.monitor_id || m.at.elapsed() >= Duration::from_secs(5),
                        None => true,
                    };
                    if refresh {
                        let mon = platform::resolve_monitor(s.monitor_id.as_deref());
                        let cx = mon.left + mon.width / 2;
                        let cy = mon.top + 16;
                        let hw = (mon.width.max(1) as f64) / 2.0;
                        let hh = (mon.height.max(1) as f64) / 2.0;
                        *mon_guard = Some(CachedMonitor {
                            id: s.monitor_id,
                            at: Instant::now(),
                            cx,
                            cy,
                            half_w: hw,
                            half_h: hh,
                        });
                        (cx, cy, hw, hh)
                    } else if let Some(ref m) = *mon_guard {
                        (m.cx, m.cy, m.half_w, m.half_h)
                    } else {
                        (960, 16, 960.0, 540.0)
                    }
                };

                let dx = ((x - cx) as f64 / half_w).clamp(-1.0, 1.0);
                let dy = ((y - cy) as f64 / half_h).clamp(-1.0, 1.0);
                let near = (dx * dx + dy * dy).sqrt() < 0.28;
                bus.publish(AppEvent::EyesMoved { dx, dy, near });
            });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}
