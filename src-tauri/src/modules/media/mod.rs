use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform::{self, MediaTrackInfo};

pub struct MediaModule;

impl Module for MediaModule {
    fn id(&self) -> &'static str {
        "media"
    }

    fn name(&self) -> &'static str {
        "Now Playing"
    }

    fn description(&self) -> &'static str {
        "Windows media session playback controls"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let last: Arc<Mutex<MediaTrackInfo>> = Arc::new(Mutex::new(MediaTrackInfo::default()));
        let bus = ctx.bus.clone();
        let rx = Mutex::new(ctx.bus.subscribe());
        let panel_open = AtomicBool::new(false);
        let fs_hidden = AtomicBool::new(false);
        let last_poll = Mutex::new(Instant::now() - Duration::from_secs(30));

        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(2), move || {
                let mut just_shown = false;
                if let Ok(mut rx_guard) = rx.lock() {
                    while let Ok(ev) = rx_guard.try_recv() {
                        match ev {
                            AppEvent::PanelShown => {
                                panel_open.store(true, Ordering::Relaxed);
                                just_shown = true;
                            }
                            AppEvent::PanelHidden => {
                                panel_open.store(false, Ordering::Relaxed);
                            }
                            AppEvent::FullscreenChanged { fullscreen } => {
                                fs_hidden.store(fullscreen, Ordering::Relaxed);
                            }
                            _ => {}
                        }
                    }
                }

                if fs_hidden.load(Ordering::Relaxed) {
                    return;
                }

                let open = panel_open.load(Ordering::Relaxed);
                if !open && !just_shown {
                    if let Ok(lp) = last_poll.lock() {
                        // Slow down to 10s when collapsed so Edge Light music state stays fresh with minimal CPU.
                        if lp.elapsed() < Duration::from_secs(10) {
                            return;
                        }
                    }
                }
                if let Ok(mut lp) = last_poll.lock() {
                    *lp = Instant::now();
                }

                let current = platform::read_media_session();
                let mut guard = match last.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                if *guard != current {
                    *guard = current.clone();
                    bus.publish(AppEvent::MediaChanged(current));
                }
            });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}
