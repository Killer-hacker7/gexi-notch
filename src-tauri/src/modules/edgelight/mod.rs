use crate::core::module::{Module, ModuleCtx, ModuleHandle};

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
