use std::any::Any;
use std::sync::Arc;
use tokio::task::JoinHandle;

use crate::core::bus::EventBus;
use crate::core::db::Db;
use crate::core::scheduler::{JobHandle, Scheduler};
use crate::core::settings::SettingsStore;

/// Shared context passed to modules on start.
#[derive(Clone)]
pub struct ModuleCtx {
    pub bus: EventBus,
    pub scheduler: Scheduler,
    pub db: Db,
    #[allow(dead_code)]
    pub settings: Arc<SettingsStore>,
}

/// Owns every task, scheduled job, hook, window, and socket a module creates.
/// Dropping `ModuleHandle` releases all of them.
#[derive(Default)]
pub struct ModuleHandle {
    tasks: Vec<JoinHandle<()>>,
    jobs: Vec<JobHandle>,
    resources: Vec<Box<dyn Any + Send + Sync>>,
}

impl ModuleHandle {
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(dead_code)]
    pub fn push_task(&mut self, handle: JoinHandle<()>) {
        self.tasks.push(handle);
    }

    pub fn push_job(&mut self, job: JobHandle) {
        self.jobs.push(job);
    }

    #[allow(dead_code)]
    pub fn push_resource<R: Any + Send + Sync>(&mut self, resource: R) {
        self.resources.push(Box::new(resource));
    }
}

impl Drop for ModuleHandle {
    fn drop(&mut self) {
        for task in self.tasks.drain(..) {
            task.abort();
        }
        self.jobs.clear();
        self.resources.clear();
    }
}

/// Contract implemented by every Gexi feature module.
pub trait Module: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle>;
}
