use serde::Serialize;
use tokio::sync::broadcast;

use crate::modules::sysmon::SysmonSnapshot;
use crate::modules::timers::TimerSnapshot;
use crate::platform::MediaTrackInfo;

/// Typed events shared across modules through the event bus.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "payload")]
pub enum AppEvent {
    PanelShown,
    PanelHidden,
    FullscreenChanged { fullscreen: bool },
    ModuleToggled { id: String, enabled: bool },
    ClipboardAdded,
    TimerTick(TimerSnapshot),
    SysmonUpdated(SysmonSnapshot),
    MediaChanged(MediaTrackInfo),
    EyesMoved { dx: f64, dy: f64, near: bool },
    ThemeDetected { is_light: bool },
    DummyTick { count: u64 },
}

/// Broadcast-based typed event bus. Modules communicate only through this bus.
#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<AppEvent>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { tx }
    }

    pub fn publish(&self, event: AppEvent) {
        // Ignore send errors when there are no active subscribers.
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_and_receive_event() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        bus.publish(AppEvent::DummyTick { count: 42 });
        let received = rx.try_recv().expect("event should be received");
        match received {
            AppEvent::DummyTick { count } => assert_eq!(count, 42),
            other => panic!("unexpected event: {other:?}"),
        }
    }
}
