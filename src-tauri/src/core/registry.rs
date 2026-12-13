use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::core::bus::AppEvent;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::core::settings::Settings;

#[derive(Debug, Clone, Serialize)]
pub struct ModuleStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub enabled: bool,
    pub running: bool,
}

/// Manages registered modules and their live `ModuleHandle`s.
/// Disabled modules have no handle and therefore no tasks, timers, hooks, or sockets.
pub struct ModuleRegistry {
    modules: Vec<Arc<dyn Module>>,
    active: Mutex<HashMap<&'static str, ModuleHandle>>,
}

impl ModuleRegistry {
    pub fn new(modules: Vec<Arc<dyn Module>>) -> Self {
        Self {
            modules,
            active: Mutex::new(HashMap::new()),
        }
    }

    /// Starts enabled modules and drops handles of disabled modules.
    /// One module failing to start does not stop the others.
    pub fn sync_with_settings(
        &self,
        settings: &Settings,
        ctx: &ModuleCtx,
    ) -> Vec<(String, String)> {
        let mut errors = Vec::new();
        for module in &self.modules {
            let id = module.id();
            let want_enabled = settings.is_module_enabled(id);
            if let Err(err) = self.set_module_enabled(id, want_enabled, ctx) {
                errors.push((id.to_string(), err.to_string()));
            }
        }
        errors
    }

    pub fn set_module_enabled(
        &self,
        id: &str,
        enabled: bool,
        ctx: &ModuleCtx,
    ) -> anyhow::Result<bool> {
        let module = self
            .modules
            .iter()
            .find(|m| m.id() == id)
            .ok_or_else(|| anyhow::anyhow!("unknown module: {id}"))?;

        let mut active = match self.active.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        if enabled {
            if !active.contains_key(module.id()) {
                let handle = module.start(ctx.clone())?;
                active.insert(module.id(), handle);
                ctx.bus.publish(AppEvent::ModuleToggled {
                    id: module.id().to_string(),
                    enabled: true,
                });
            }
            Ok(true)
        } else {
            let removed = active.remove(module.id());
            drop(removed);
            ctx.bus.publish(AppEvent::ModuleToggled {
                id: module.id().to_string(),
                enabled: false,
            });
            Ok(false)
        }
    }

    #[cfg(test)]
    pub fn is_running(&self, id: &str) -> bool {
        match self.active.lock() {
            Ok(g) => g.contains_key(id),
            Err(poisoned) => poisoned.into_inner().contains_key(id),
        }
    }

    pub fn list_statuses(&self, settings: &Settings) -> Vec<ModuleStatus> {
        let active = match self.active.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        self.modules
            .iter()
            .map(|m| ModuleStatus {
                id: m.id(),
                name: m.name(),
                description: m.description(),
                enabled: settings.is_module_enabled(m.id()),
                running: active.contains_key(m.id()),
            })
            .collect()
    }

    pub fn stop_all(&self) {
        if let Ok(mut active) = self.active.lock() {
            active.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::bus::EventBus;
    use crate::core::scheduler::Scheduler;
    use crate::core::settings::SettingsStore;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingModule {
        id: &'static str,
        should_fail: bool,
        live_count: Arc<AtomicUsize>,
    }

    struct DropGuard(Arc<AtomicUsize>);
    impl Drop for DropGuard {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl Module for CountingModule {
        fn id(&self) -> &'static str {
            self.id
        }
        fn name(&self) -> &'static str {
            self.id
        }
        fn description(&self) -> &'static str {
            "test module"
        }
        fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
            if self.should_fail {
                anyhow::bail!("intentional failure");
            }
            self.live_count.fetch_add(1, Ordering::SeqCst);
            let mut handle = ModuleHandle::new();
            handle.push_resource(DropGuard(Arc::clone(&self.live_count)));
            Ok(handle)
        }
    }

    fn test_ctx(name: &str) -> (ModuleCtx, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("gexi_reg_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = Arc::new(
            SettingsStore::open_at(dir.join("settings.json")).expect("settings should open"),
        );
        let db = crate::core::db::Db::open_at(dir.join("gexi.db")).expect("db should open");
        let ctx = ModuleCtx {
            bus: EventBus::new(16),
            scheduler: Scheduler::start(),
            db,
            settings,
        };
        (ctx, dir)
    }

    #[tokio::test]
    async fn toggle_20_times_releases_all_resources_and_isolates_failures() {
        let (ctx, dir) = test_ctx("toggle20");
        let live_a = Arc::new(AtomicUsize::new(0));
        let live_fail = Arc::new(AtomicUsize::new(0));

        let registry = ModuleRegistry::new(vec![
            Arc::new(CountingModule {
                id: "alpha",
                should_fail: false,
                live_count: Arc::clone(&live_a),
            }),
            Arc::new(CountingModule {
                id: "broken",
                should_fail: true,
                live_count: Arc::clone(&live_fail),
            }),
        ]);

        let mut settings = Settings::default();
        settings.modules.insert("alpha".to_string(), true);
        settings.modules.insert("broken".to_string(), true);

        let errors = registry.sync_with_settings(&settings, &ctx);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "broken");
        assert!(registry.is_running("alpha"));
        assert!(!registry.is_running("broken"));
        assert_eq!(live_a.load(Ordering::SeqCst), 1);

        for _ in 0..20 {
            registry
                .set_module_enabled("alpha", false, &ctx)
                .expect("disable alpha");
            assert_eq!(live_a.load(Ordering::SeqCst), 0);
            assert!(!registry.is_running("alpha"));

            registry
                .set_module_enabled("alpha", true, &ctx)
                .expect("enable alpha");
            assert_eq!(live_a.load(Ordering::SeqCst), 1);
            assert!(registry.is_running("alpha"));
        }

        registry.stop_all();
        assert_eq!(live_a.load(Ordering::SeqCst), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
