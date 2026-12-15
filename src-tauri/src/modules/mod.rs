pub mod aitracker;
pub mod analytics;
pub mod banner;
pub mod calendar;
pub mod clipboard;
pub mod convert_units;
#[cfg(debug_assertions)]
pub mod dummy;
pub mod edgelight;
pub mod eyes;
pub mod links;
pub mod media;
pub mod notes;
pub mod pet;
pub mod screentime;
pub mod shelf;
pub mod sysmon;
pub mod timers;
pub mod transfer;
pub mod weather;

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;

use crate::core::module::Module;
use crate::modules::aitracker::AitrackerModule;
use crate::modules::analytics::AnalyticsModule;
use crate::modules::banner::BannerModule;
use crate::modules::calendar::CalendarModule;
use crate::modules::clipboard::ClipboardModule;
use crate::modules::convert_units::ConvertUnitsModule;
#[cfg(debug_assertions)]
use crate::modules::dummy::DummyModule;
use crate::modules::edgelight::EdgelightModule;
use crate::modules::eyes::EyesModule;
use crate::modules::links::LinksModule;
use crate::modules::media::MediaModule;
use crate::modules::notes::NotesModule;
use crate::modules::pet::PetModule;
use crate::modules::screentime::ScreentimeModule;
use crate::modules::shelf::ShelfModule;
use crate::modules::sysmon::{SysmonEngine, SysmonModule};
use crate::modules::timers::{TimerEngine, TimersModule};
use crate::modules::transfer::{TransferEngine, TransferModule};
use crate::modules::weather::WeatherModule;

/// Returns all built-in modules registered in Gexi.
pub fn all_modules(
    timer_engine: TimerEngine,
    sysmon_engine: SysmonEngine,
    transfer_engine: TransferEngine,
    ai_skipped: Arc<AtomicU64>,
    fullscreen_hidden: Arc<AtomicBool>,
) -> Vec<Arc<dyn Module>> {
    let mut list: Vec<Arc<dyn Module>> = vec![
        Arc::new(ClipboardModule),
        Arc::new(NotesModule),
        Arc::new(LinksModule),
        Arc::new(ConvertUnitsModule),
        Arc::new(WeatherModule),
        Arc::new(SysmonModule {
            engine: sysmon_engine,
        }),
        Arc::new(ScreentimeModule),
        Arc::new(CalendarModule),
        Arc::new(BannerModule),
        Arc::new(ShelfModule),
        Arc::new(TransferModule {
            engine: transfer_engine,
        }),
        Arc::new(MediaModule),
        Arc::new(AitrackerModule {
            skipped_counter: ai_skipped,
        }),
        Arc::new(AnalyticsModule),
        Arc::new(TimersModule {
            engine: timer_engine,
        }),
        Arc::new(EdgelightModule),
        Arc::new(EyesModule { fullscreen_hidden }),
        Arc::new(PetModule),
    ];
    #[cfg(debug_assertions)]
    list.push(Arc::new(DummyModule));
    list
}
