use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TimerKind {
    Idle,
    Pomodoro,
    Countdown,
    Stopwatch,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimerSnapshot {
    pub kind: TimerKind,
    pub running: bool,
    pub seconds: i64,
    pub finished: bool,
    pub hydration_enabled: bool,
    pub hydration_interval_mins: u32,
    pub hydration_due_in_secs: Option<i64>,
    pub hydration_due_now: bool,
}

#[derive(Debug, Clone)]
struct TimerInternal {
    kind: TimerKind,
    running: bool,
    target_unix: Option<i64>,
    started_unix: Option<i64>,
    stored_secs: i64,
    finished: bool,
    hydration_enabled: bool,
    hydration_interval_mins: u32,
    hydration_due_unix: Option<i64>,
    hydration_due_now: bool,
}

impl Default for TimerInternal {
    fn default() -> Self {
        Self {
            kind: TimerKind::Idle,
            running: false,
            target_unix: None,
            started_unix: None,
            stored_secs: 0,
            finished: false,
            hydration_enabled: false,
            hydration_interval_mins: 45,
            hydration_due_unix: None,
            hydration_due_now: false,
        }
    }
}

impl TimerInternal {
    fn snapshot_at(&mut self, now: i64) -> TimerSnapshot {
        let seconds = match self.kind {
            TimerKind::Idle => 0,
            TimerKind::Pomodoro | TimerKind::Countdown => {
                if self.running {
                    let rem = self.target_unix.map(|t| t - now).unwrap_or(0);
                    if rem <= 0 {
                        self.running = false;
                        self.finished = true;
                        self.stored_secs = 0;
                        0
                    } else {
                        rem
                    }
                } else {
                    self.stored_secs
                }
            }
            TimerKind::Stopwatch => {
                if self.running {
                    self.started_unix
                        .map(|s| self.stored_secs + (now - s).max(0))
                        .unwrap_or(self.stored_secs)
                } else {
                    self.stored_secs
                }
            }
        };

        let hydration_due_in_secs = if self.hydration_enabled {
            let rem = self.hydration_due_unix.map(|d| d - now).unwrap_or(0);
            if rem <= 0 {
                self.hydration_due_now = true;
                Some(0)
            } else {
                Some(rem)
            }
        } else {
            None
        };

        TimerSnapshot {
            kind: self.kind.clone(),
            running: self.running,
            seconds,
            finished: self.finished,
            hydration_enabled: self.hydration_enabled,
            hydration_interval_mins: self.hydration_interval_mins,
            hydration_due_in_secs,
            hydration_due_now: self.hydration_due_now,
        }
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Default)]
pub struct TimerEngine {
    inner: Arc<Mutex<TimerInternal>>,
}

impl TimerEngine {
    pub fn snapshot(&self) -> TimerSnapshot {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.snapshot_at(now_unix())
    }

    pub fn start_countdown(&self, kind: TimerKind, minutes: u32) -> TimerSnapshot {
        let now = now_unix();
        let secs = i64::from(minutes.max(1)) * 60;
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.kind = kind;
        guard.running = true;
        guard.target_unix = Some(now + secs);
        guard.started_unix = None;
        guard.stored_secs = secs;
        guard.finished = false;
        guard.snapshot_at(now)
    }

    pub fn start_stopwatch(&self) -> TimerSnapshot {
        let now = now_unix();
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.kind = TimerKind::Stopwatch;
        guard.running = true;
        guard.target_unix = None;
        guard.started_unix = Some(now);
        guard.stored_secs = 0;
        guard.finished = false;
        guard.snapshot_at(now)
    }

    pub fn toggle_pause(&self) -> TimerSnapshot {
        let now = now_unix();
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        match guard.kind {
            TimerKind::Idle => {}
            TimerKind::Pomodoro | TimerKind::Countdown => {
                if guard.running {
                    let rem = guard.target_unix.map(|t| (t - now).max(0)).unwrap_or(0);
                    guard.stored_secs = rem;
                    guard.running = false;
                } else if !guard.finished && guard.stored_secs > 0 {
                    guard.target_unix = Some(now + guard.stored_secs);
                    guard.running = true;
                }
            }
            TimerKind::Stopwatch => {
                if guard.running {
                    let elapsed = guard
                        .started_unix
                        .map(|s| guard.stored_secs + (now - s).max(0))
                        .unwrap_or(guard.stored_secs);
                    guard.stored_secs = elapsed;
                    guard.running = false;
                } else {
                    guard.started_unix = Some(now);
                    guard.running = true;
                }
            }
        }
        guard.snapshot_at(now)
    }

    pub fn reset(&self) -> TimerSnapshot {
        let now = now_unix();
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.kind = TimerKind::Idle;
        guard.running = false;
        guard.target_unix = None;
        guard.started_unix = None;
        guard.stored_secs = 0;
        guard.finished = false;
        guard.snapshot_at(now)
    }

    pub fn set_hydration(&self, enabled: bool, interval_mins: u32) -> TimerSnapshot {
        let now = now_unix();
        let mins = interval_mins.clamp(5, 240);
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.hydration_enabled = enabled;
        guard.hydration_interval_mins = mins;
        guard.hydration_due_now = false;
        guard.hydration_due_unix = if enabled {
            Some(now + i64::from(mins) * 60)
        } else {
            None
        };
        guard.snapshot_at(now)
    }

    pub fn drink_hydration(&self) -> TimerSnapshot {
        let now = now_unix();
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.hydration_due_now = false;
        if guard.hydration_enabled {
            guard.hydration_due_unix = Some(now + i64::from(guard.hydration_interval_mins) * 60);
        }
        guard.snapshot_at(now)
    }

    pub fn snooze_hydration(&self, snooze_mins: u32) -> TimerSnapshot {
        let now = now_unix();
        let mins = snooze_mins.clamp(1, 60);
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.hydration_due_now = false;
        if guard.hydration_enabled {
            guard.hydration_due_unix = Some(now + i64::from(mins) * 60);
        }
        guard.snapshot_at(now)
    }
}

pub struct TimersModule {
    pub engine: TimerEngine,
}

impl Module for TimersModule {
    fn id(&self) -> &'static str {
        "timers"
    }

    fn name(&self) -> &'static str {
        "Timers"
    }

    fn description(&self) -> &'static str {
        "Pomodoro, countdown, stopwatch, and hydration reminders"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let engine = self.engine.clone();
        let bus = ctx.bus.clone();
        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(1), move || {
                let snap = engine.snapshot();
                if snap.running || snap.hydration_enabled || snap.finished {
                    bus.publish(AppEvent::TimerTick(snap));
                }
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
    fn countdown_survives_sleep_via_wall_clock() {
        let mut state = TimerInternal {
            kind: TimerKind::Pomodoro,
            running: true,
            target_unix: Some(1000 + 120),
            ..Default::default()
        };

        let before_sleep = state.snapshot_at(1000);
        assert_eq!(before_sleep.seconds, 120);
        assert!(before_sleep.running);

        // Simulate 125 seconds passing while PC was asleep.
        let after_sleep = state.snapshot_at(1125);
        assert_eq!(after_sleep.seconds, 0);
        assert!(!after_sleep.running);
        assert!(after_sleep.finished);
    }

    #[test]
    fn hydration_snooze_advances_deadline() {
        let engine = TimerEngine::default();
        let snap = engine.set_hydration(true, 45);
        assert!(snap.hydration_enabled);
        assert!(!snap.hydration_due_now);

        let snoozed = engine.snooze_hydration(10);
        assert!(!snoozed.hydration_due_now);
        let due_in = snoozed.hydration_due_in_secs.expect("due_in");
        assert!((595..=600).contains(&due_in));
    }
}
