use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

struct ScheduledJob {
    next_run: Instant,
    interval: Option<Duration>,
    cancelled: Arc<AtomicBool>,
    task: Arc<dyn Fn() + Send + Sync>,
}

/// Dropping `JobHandle` cancels the scheduled job so no work runs after drop.
pub struct JobHandle {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_one();
    }
}

/// Shared single-task scheduler that sleeps until the next due job.
#[derive(Clone)]
pub struct Scheduler {
    jobs: Arc<Mutex<Vec<ScheduledJob>>>,
    notify: Arc<Notify>,
}

impl Scheduler {
    /// Creates a scheduler and its single background driver future.
    /// Callers must spawn `driver` onto the async runtime once.
    pub fn new() -> (Self, impl std::future::Future<Output = ()> + Send + 'static) {
        let jobs: Arc<Mutex<Vec<ScheduledJob>>> = Arc::new(Mutex::new(Vec::new()));
        let notify = Arc::new(Notify::new());
        let scheduler = Self {
            jobs: Arc::clone(&jobs),
            notify: Arc::clone(&notify),
        };

        (scheduler, Self::run_loop(jobs, notify))
    }

    #[cfg(test)]
    pub fn start() -> Self {
        let (scheduler, driver) = Self::new();
        tokio::spawn(driver);
        scheduler
    }

    /// Schedules a repeating job. The returned `JobHandle` cancels the job on drop.
    pub fn schedule_interval<F>(&self, interval: Duration, task: F) -> JobHandle
    where
        F: Fn() + Send + Sync + 'static,
    {
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = ScheduledJob {
            next_run: Instant::now() + interval,
            interval: Some(interval),
            cancelled: Arc::clone(&cancelled),
            task: Arc::new(task),
        };

        if let Ok(mut guard) = self.jobs.lock() {
            guard.push(job);
        }
        self.notify.notify_one();

        JobHandle {
            cancelled,
            notify: Arc::clone(&self.notify),
        }
    }

    async fn run_loop(jobs: Arc<Mutex<Vec<ScheduledJob>>>, notify: Arc<Notify>) {
        loop {
            let next_deadline = {
                let mut guard = match jobs.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.retain(|j| !j.cancelled.load(Ordering::SeqCst));
                guard.iter().map(|j| j.next_run).min()
            };

            match next_deadline {
                None => {
                    notify.notified().await;
                }
                Some(deadline) => {
                    tokio::select! {
                        _ = tokio::time::sleep_until(deadline) => {
                            Self::fire_due_jobs(&jobs);
                        }
                        _ = notify.notified() => {
                            // Job list changed; recompute earliest deadline.
                        }
                    }
                }
            }
        }
    }

    fn fire_due_jobs(jobs: &Arc<Mutex<Vec<ScheduledJob>>>) {
        let now = Instant::now();
        let mut to_run = Vec::new();

        if let Ok(mut guard) = jobs.lock() {
            guard.retain(|j| !j.cancelled.load(Ordering::SeqCst));
            let mut remaining = Vec::with_capacity(guard.len());

            for mut job in guard.drain(..) {
                if job.next_run <= now {
                    to_run.push((Arc::clone(&job.cancelled), Arc::clone(&job.task)));
                    if let Some(interval) = job.interval {
                        job.next_run = now + interval;
                        remaining.push(job);
                    }
                } else {
                    remaining.push(job);
                }
            }

            *guard = remaining;
        }

        for (cancelled, task) in to_run {
            if !cancelled.load(Ordering::SeqCst) {
                task();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[tokio::test]
    async fn job_stops_running_when_handle_dropped() {
        let scheduler = Scheduler::start();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        let handle = scheduler.schedule_interval(Duration::from_millis(20), move || {
            hits_clone.fetch_add(1, Ordering::SeqCst);
        });

        tokio::time::sleep(Duration::from_millis(75)).await;
        let count_before_drop = hits.load(Ordering::SeqCst);
        assert!(count_before_drop >= 2, "expected at least 2 ticks");

        drop(handle);
        tokio::time::sleep(Duration::from_millis(60)).await;
        let count_after_drop = hits.load(Ordering::SeqCst);
        assert_eq!(
            count_before_drop, count_after_drop,
            "job must not fire after JobHandle is dropped"
        );
    }
}
