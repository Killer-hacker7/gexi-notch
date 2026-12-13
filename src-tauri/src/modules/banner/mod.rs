use std::sync::{Arc, Mutex};

use crate::core::module::{Module, ModuleCtx, ModuleHandle};

#[derive(Clone, Default)]
pub struct BannerState {
    text: Arc<Mutex<String>>,
}

impl BannerState {
    pub fn set_text(&self, next: String) {
        let mut guard = match self.text.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = next;
    }

    pub fn get_text(&self) -> String {
        match self.text.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }
}

pub struct BannerModule;

impl Module for BannerModule {
    fn id(&self) -> &'static str {
        "banner"
    }

    fn name(&self) -> &'static str {
        "Banner"
    }

    fn description(&self) -> &'static str {
        "On-screen status banner for screen sharing"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}
