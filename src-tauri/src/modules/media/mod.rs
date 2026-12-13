use std::sync::{Arc, Mutex};
use std::time::Duration;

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
        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(2), move || {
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
