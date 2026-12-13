use crate::core::module::{Module, ModuleCtx, ModuleHandle};

pub struct PetModule;

impl Module for PetModule {
    fn id(&self) -> &'static str {
        "pet"
    }

    fn name(&self) -> &'static str {
        "Notch Pet"
    }

    fn description(&self) -> &'static str {
        "Small companion in the notch (respects reduced motion)"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}
