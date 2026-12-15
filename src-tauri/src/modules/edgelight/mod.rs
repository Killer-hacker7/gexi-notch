use serde::Serialize;

use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::core::settings::{EdgeLightStyle, Settings};
use crate::modules::timers::{TimerKind, TimerSnapshot};

#[derive(Debug, Clone, Serialize)]
pub struct EdgeLightState {
    pub active: bool,
    pub mode: &'static str,
    pub style: EdgeLightStyle,
    pub music: bool,
}

pub fn compute_state(
    settings: &Settings,
    fullscreen_hidden: bool,
    timer: &TimerSnapshot,
    media_playing: bool,
) -> EdgeLightState {
    let enabled = settings.is_module_enabled("edgelight");
    let active = enabled && !fullscreen_hidden;
    let amber = timer.running
        && matches!(timer.kind, TimerKind::Pomodoro | TimerKind::Countdown)
        && timer.seconds <= 60;
    EdgeLightState {
        active,
        mode: if amber { "amber" } else { "accent" },
        style: settings.edgelight_style,
        music: media_playing,
    }
}

pub struct EdgelightModule;

impl Module for EdgelightModule {
    fn id(&self) -> &'static str {
        "edgelight"
    }

    fn name(&self) -> &'static str {
        "Edge Light"
    }

    fn description(&self) -> &'static str {
        "Running light ray along the notch edges"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}
