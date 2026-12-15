#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod modules;
mod platform;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, Size, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::core::bus::{AppEvent, EventBus};
use crate::core::db::Db;
use crate::core::module::ModuleCtx;
use crate::core::registry::{ModuleRegistry, ModuleStatus};
use crate::core::scheduler::Scheduler;
use crate::core::settings::{
    EdgeLightStyle, EyesStyle, NotchStyle, Settings, SettingsStore, SurfaceStyle, ThemeMode,
};

const EXPANDED_WIDTH: f64 = 640.0;
const EXPANDED_HEIGHT: f64 = 320.0;

struct AppState {
    settings: Arc<SettingsStore>,
    db: Db,
    bus: EventBus,
    registry: ModuleRegistry,
    ctx: ModuleCtx,
    timer_engine: modules::timers::TimerEngine,
    sysmon_engine: modules::sysmon::SysmonEngine,
    banner_state: modules::banner::BannerState,
    transfer_engine: modules::transfer::TransferEngine,
    ai_skipped: Arc<AtomicU64>,
    notch_expanded: AtomicBool,
    fullscreen_hidden: Arc<AtomicBool>,
    media_playing: AtomicBool,
    last_backdrop_light: AtomicBool,
    _display_watcher: platform::DisplayEventWatcher,
}

fn position_notch_top_center(
    window: &WebviewWindow,
    settings: &Settings,
    logical_w: f64,
    logical_h: f64,
    top_offset: f64,
) -> Result<(), String> {
    let monitor = platform::resolve_monitor(settings.monitor_id.as_deref());
    let phys_w = (logical_w * monitor.scale).round().max(1.0) as u32;
    let phys_h = (logical_h * monitor.scale).round().max(1.0) as u32;
    let x_phys = monitor.left + (monitor.width - phys_w as i32) / 2;
    let y_phys = monitor.top + (top_offset * monitor.scale).round() as i32;

    window
        .set_position(Position::Physical(PhysicalPosition::new(x_phys, y_phys)))
        .map_err(|e| e.to_string())?;
    window
        .set_size(Size::Physical(PhysicalSize::new(phys_w, phys_h)))
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn apply_notch_geometry(
    window: &WebviewWindow,
    settings: &Settings,
    expanded: bool,
) -> Result<(), String> {
    let (collapsed_w, collapsed_h, top_offset) = settings.style.collapsed_geometry();
    let (w, h) = if expanded {
        (EXPANDED_WIDTH, EXPANDED_HEIGHT)
    } else {
        (collapsed_w, collapsed_h)
    };
    position_notch_top_center(window, settings, w, h, top_offset)
}

#[tauri::command]
fn notch_set_expanded(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    expanded: bool,
    focus: bool,
) -> Result<(), String> {
    state.notch_expanded.store(expanded, Ordering::SeqCst);
    let current = state.settings.get();
    apply_notch_geometry(&window, &current, expanded)?;

    if let Ok(hwnd) = window.hwnd() {
        let no_activate = !(expanded && focus);
        let _ = platform::set_notch_no_activate(hwnd.0 as isize, no_activate);
        if expanded && focus {
            let _ = window.set_focus();
        }
    }

    if expanded {
        state.bus.publish(AppEvent::PanelShown);
    } else {
        state.bus.publish(AppEvent::PanelHidden);
    }

    Ok(())
}

#[tauri::command]
fn notch_request_focus(window: WebviewWindow) -> Result<(), String> {
    if let Ok(hwnd) = window.hwnd() {
        let _ = platform::set_notch_no_activate(hwnd.0 as isize, false);
    }
    window.set_focus().map_err(|e| e.to_string())
}

#[tauri::command]
fn settings_get(state: tauri::State<'_, AppState>) -> Settings {
    state.settings.get()
}

#[tauri::command]
fn settings_list_modules(state: tauri::State<'_, AppState>) -> Vec<ModuleStatus> {
    let current = state.settings.get();
    state.registry.list_statuses(&current)
}

#[tauri::command]
async fn settings_toggle_module(
    state: tauri::State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Vec<ModuleStatus>, String> {
    state
        .registry
        .set_module_enabled(&id, enabled, &state.ctx)
        .map_err(|e| e.to_string())?;
    let updated = state
        .settings
        .update(|s| {
            s.modules.insert(id, enabled);
        })
        .map_err(|e| e.to_string())?;

    Ok(state.registry.list_statuses(&updated))
}

#[tauri::command]
fn settings_update_opacity(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    opacity: u8,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.opacity = opacity;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_style(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    style: NotchStyle,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.style = style;
        })
        .map_err(|e| e.to_string())?;
    if let Some(notch) = app.get_webview_window("notch") {
        let expanded = state.notch_expanded.load(Ordering::SeqCst);
        let _ = apply_notch_geometry(&notch, &updated, expanded);
    }
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_list_monitors() -> Vec<platform::MonitorInfo> {
    platform::list_monitors()
}

#[tauri::command]
fn settings_update_monitor(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    monitor_id: Option<String>,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.monitor_id = monitor_id;
        })
        .map_err(|e| e.to_string())?;
    if let Some(notch) = app.get_webview_window("notch") {
        let expanded = state.notch_expanded.load(Ordering::SeqCst);
        let _ = apply_notch_geometry(&notch, &updated, expanded);
    }
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_online_tools(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    online_tools: bool,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.online_tools = online_tools;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_eyes_style(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    eyes_style: EyesStyle,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.eyes_style = eyes_style;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_surface_style(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    surface_style: SurfaceStyle,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.surface_style = surface_style;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_theme_mode(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    theme_mode: ThemeMode,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.theme_mode = theme_mode;
        })
        .map_err(|e| e.to_string())?;
    if theme_mode == ThemeMode::Auto {
        let mon = platform::resolve_monitor(updated.monitor_id.as_deref());
        let is_light = platform::sample_backdrop_is_light(&mon);
        state.last_backdrop_light.store(is_light, Ordering::SeqCst);
        let _ = app.emit(
            "theme://detected",
            serde_json::json!({ "is_light": is_light }),
        );
    }
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn settings_update_edgelight_style(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    edgelight_style: EdgeLightStyle,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.edgelight_style = edgelight_style;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    sync_edgelight_state(&app);
    Ok(updated)
}

#[tauri::command]
fn settings_update_accent_color(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    accent_color: String,
) -> Result<Settings, String> {
    let updated = state
        .settings
        .update(|s| {
            s.accent_color = accent_color;
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn theme_detect_backdrop(state: tauri::State<'_, AppState>) -> bool {
    let current = state.settings.get();
    let mon = platform::resolve_monitor(current.monitor_id.as_deref());
    let is_light = platform::sample_backdrop_is_light(&mon);
    state.last_backdrop_light.store(is_light, Ordering::SeqCst);
    is_light
}

#[tauri::command]
fn hardware_battery() -> platform::HardwareStatus {
    platform::read_hardware_status()
}

#[tauri::command]
fn clipboard_list(
    state: tauri::State<'_, AppState>,
    query: String,
    kind: Option<String>,
) -> Result<Vec<modules::clipboard::ClipItem>, String> {
    modules::clipboard::list_clips(&state.db, &query, kind.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn clipboard_copy(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::clipboard::copy_clip(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn clipboard_toggle_pin(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::clipboard::toggle_pin(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn clipboard_delete(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::clipboard::delete_clip(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn clipboard_clear(state: tauri::State<'_, AppState>) -> Result<(), String> {
    modules::clipboard::clear_unpinned(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_list(state: tauri::State<'_, AppState>) -> Result<Vec<modules::notes::NoteItem>, String> {
    modules::notes::list_notes(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_create(state: tauri::State<'_, AppState>, title: String) -> Result<i64, String> {
    modules::notes::create_note(&state.db, &title).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_save(
    state: tauri::State<'_, AppState>,
    id: i64,
    title: String,
    body: String,
) -> Result<(), String> {
    modules::notes::save_note(&state.db, id, &title, &body).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_delete(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::notes::delete_note(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_add_item(
    state: tauri::State<'_, AppState>,
    note_id: i64,
    text: String,
) -> Result<(), String> {
    modules::notes::add_checklist_item(&state.db, note_id, &text).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_toggle_item(state: tauri::State<'_, AppState>, item_id: i64) -> Result<(), String> {
    modules::notes::toggle_checklist_item(&state.db, item_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn notes_delete_item(state: tauri::State<'_, AppState>, item_id: i64) -> Result<(), String> {
    modules::notes::delete_checklist_item(&state.db, item_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn links_list(state: tauri::State<'_, AppState>) -> Result<Vec<modules::links::LinkItem>, String> {
    modules::links::list_links(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn links_add(
    state: tauri::State<'_, AppState>,
    title: String,
    url: String,
    tags: String,
) -> Result<(), String> {
    modules::links::add_link(&state.db, &title, &url, &tags).map_err(|e| e.to_string())
}

#[tauri::command]
fn links_delete(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::links::delete_link(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn links_open(url: String) -> Result<(), String> {
    modules::links::open_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
fn links_search(engine: String, query: String) -> Result<(), String> {
    let url = modules::links::build_search_url(&engine, &query).map_err(|e| e.to_string())?;
    modules::links::open_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
fn timers_state(state: tauri::State<'_, AppState>) -> modules::timers::TimerSnapshot {
    state.timer_engine.snapshot()
}

#[tauri::command]
fn timers_start_pomodoro(
    state: tauri::State<'_, AppState>,
    minutes: u32,
) -> modules::timers::TimerSnapshot {
    let snap = state
        .timer_engine
        .start_countdown(modules::timers::TimerKind::Pomodoro, minutes);
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_start_countdown(
    state: tauri::State<'_, AppState>,
    minutes: u32,
) -> modules::timers::TimerSnapshot {
    let snap = state
        .timer_engine
        .start_countdown(modules::timers::TimerKind::Countdown, minutes);
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_start_stopwatch(state: tauri::State<'_, AppState>) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.start_stopwatch();
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_pause_resume(state: tauri::State<'_, AppState>) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.toggle_pause();
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_reset(state: tauri::State<'_, AppState>) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.reset();
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_set_hydration(
    state: tauri::State<'_, AppState>,
    enabled: bool,
    interval_mins: u32,
) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.set_hydration(enabled, interval_mins);
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_drink_hydration(state: tauri::State<'_, AppState>) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.drink_hydration();
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn timers_snooze_hydration(
    state: tauri::State<'_, AppState>,
    snooze_mins: u32,
) -> modules::timers::TimerSnapshot {
    let snap = state.timer_engine.snooze_hydration(snooze_mins);
    state.bus.publish(AppEvent::TimerTick(snap.clone()));
    snap
}

#[tauri::command]
fn convert_units_calc(
    category: String,
    value: f64,
    from: String,
    to: String,
) -> Result<f64, String> {
    modules::convert_units::convert_unit(&category, value, &from, &to).map_err(|e| e.to_string())
}

#[tauri::command]
async fn convert_units_currency(
    state: tauri::State<'_, AppState>,
    force_refresh: bool,
) -> Result<modules::convert_units::CurrencyRates, String> {
    let online_allowed = state.settings.get().online_tools;
    modules::convert_units::get_currency_rates(&state.db, online_allowed, force_refresh)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn weather_get(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    city: Option<String>,
    force_refresh: bool,
) -> Result<modules::weather::WeatherForecast, String> {
    let current = state.settings.get();
    let online_allowed = current.online_tools;
    let saved_city = current.weather_city;
    let has_explicit_city = city.as_ref().map(|c| !c.trim().is_empty()).unwrap_or(false);
    let forecast = modules::weather::get_weather_with_default(
        &state.db,
        city,
        saved_city,
        online_allowed,
        force_refresh,
    )
    .await
    .map_err(|e| e.to_string())?;
    if has_explicit_city {
        if let Ok(updated) = state.settings.update(|s| {
            s.weather_city = Some(forecast.city.clone());
        }) {
            let _ = app.emit("settings://updated", &updated);
        }
    }
    Ok(forecast)
}

#[tauri::command]
async fn weather_auto_detect(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<modules::weather::WeatherForecast, String> {
    let online_allowed = state.settings.get().online_tools;
    if let Ok(updated) = state.settings.update(|s| {
        s.weather_city = None;
    }) {
        let _ = app.emit("settings://updated", &updated);
    }
    let forecast =
        modules::weather::get_weather_with_default(&state.db, None, None, online_allowed, true)
            .await
            .map_err(|e| e.to_string())?;
    if let Ok(updated) = state.settings.update(|s| {
        s.weather_city = Some(forecast.city.clone());
    }) {
        let _ = app.emit("settings://updated", &updated);
    }
    Ok(forecast)
}

#[tauri::command]
fn sysmon_set_panel_open(
    state: tauri::State<'_, AppState>,
    open: bool,
) -> modules::sysmon::SysmonSnapshot {
    state.sysmon_engine.set_panel_open(open);
    state.sysmon_engine.snapshot()
}

#[tauri::command]
fn screentime_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<modules::screentime::AppUsage>, String> {
    let today = platform::local_date_ymd();
    modules::screentime::list_today(&state.db, &today).map_err(|e| e.to_string())
}

#[tauri::command]
fn screentime_set_limit(
    state: tauri::State<'_, AppState>,
    app: String,
    daily_minutes: i64,
) -> Result<(), String> {
    modules::screentime::set_limit(&state.db, &app, daily_minutes).map_err(|e| e.to_string())
}

#[tauri::command]
fn screentime_delete_limit(state: tauri::State<'_, AppState>, app: String) -> Result<(), String> {
    modules::screentime::delete_limit(&state.db, &app).map_err(|e| e.to_string())
}

#[tauri::command]
fn calendar_list_events(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<modules::calendar::CalendarEvent>, String> {
    modules::calendar::list_events(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn calendar_add_event(
    state: tauri::State<'_, AppState>,
    title: String,
    starts_at: String,
) -> Result<(), String> {
    modules::calendar::add_event(&state.db, &title, &starts_at, "local").map_err(|e| e.to_string())
}

#[tauri::command]
fn calendar_delete_event(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::calendar::delete_event(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn calendar_import_ics(
    state: tauri::State<'_, AppState>,
    ics_text: String,
) -> Result<usize, String> {
    modules::calendar::import_ics(&state.db, &ics_text).map_err(|e| e.to_string())
}

#[tauri::command]
async fn calendar_holidays(
    state: tauri::State<'_, AppState>,
    country_code: String,
    year: u32,
) -> Result<Vec<modules::calendar::PublicHoliday>, String> {
    let online_allowed = state.settings.get().online_tools;
    modules::calendar::get_holidays(&state.db, &country_code, year, online_allowed)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn banner_show(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let clean = text.trim().to_string();
    if clean.is_empty() {
        return Err("Banner text cannot be empty".to_string());
    }
    state.banner_state.set_text(clean.clone());
    let _ = app.emit_to("banner", "banner://updated", &clean);

    if let Some(existing) = app.get_webview_window("banner") {
        let _ = existing.show();
        return Ok(());
    }

    let settings = state.settings.get();
    let monitor = platform::resolve_monitor(settings.monitor_id.as_deref());
    let w = (460.0 * monitor.scale).round() as i32;
    let x = monitor.left + (monitor.width - w) / 2;
    let y = monitor.top + (48.0 * monitor.scale).round() as i32;

    let win = WebviewWindowBuilder::new(&app, "banner", WebviewUrl::App("index.html".into()))
        .title("Gexi Banner")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .position(f64::from(x) / monitor.scale, f64::from(y) / monitor.scale)
        .inner_size(460.0, 40.0)
        .initialization_script("window.__GEXI_VIEW__ = 'banner';")
        .build()
        .map_err(|e| e.to_string())?;

    if let Ok(hwnd) = win.hwnd() {
        let _ = platform::configure_notch_window(hwnd.0 as isize);
    }
    Ok(())
}

#[tauri::command]
fn banner_get(state: tauri::State<'_, AppState>) -> String {
    state.banner_state.get_text()
}

#[tauri::command]
async fn banner_dismiss(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("banner") {
        win.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn shelf_list(state: tauri::State<'_, AppState>) -> Result<Vec<modules::shelf::Shelf>, String> {
    modules::shelf::list_shelves(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn shelf_create(state: tauri::State<'_, AppState>, name: String) -> Result<i64, String> {
    modules::shelf::create_shelf(&state.db, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn shelf_delete(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    modules::shelf::delete_shelf(&state.db, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn shelf_add_files(
    state: tauri::State<'_, AppState>,
    shelf_id: i64,
    paths: Vec<String>,
) -> Result<(), String> {
    modules::shelf::add_files(&state.db, shelf_id, &paths).map_err(|e| e.to_string())
}

#[tauri::command]
fn shelf_remove_item(state: tauri::State<'_, AppState>, item_id: i64) -> Result<(), String> {
    modules::shelf::remove_item(&state.db, item_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn shelf_convert_image(source_path: String, target_ext: String) -> Result<String, String> {
    modules::shelf::convert_image(&source_path, &target_ext).map_err(|e| e.to_string())
}

#[tauri::command]
async fn transfer_start(
    state: tauri::State<'_, AppState>,
    pin: Option<String>,
    share_paths: Vec<String>,
) -> Result<modules::transfer::TransferInfo, String> {
    let receive_dir = modules::transfer::default_receive_dir();
    state
        .transfer_engine
        .start_session(pin, share_paths, receive_dir)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn transfer_stop(state: tauri::State<'_, AppState>) {
    state.transfer_engine.stop();
}

#[tauri::command]
fn transfer_info(state: tauri::State<'_, AppState>) -> Option<modules::transfer::TransferInfo> {
    state.transfer_engine.info()
}

#[tauri::command]
fn transfer_select_url(
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<modules::transfer::TransferInfo, String> {
    state
        .transfer_engine
        .select_url(&url)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn transfer_open_receive_dir() -> Result<(), String> {
    let dir = modules::transfer::default_receive_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    platform::open_folder_in_explorer(&dir).map_err(|e| e.to_string())
}

#[tauri::command]
async fn transfer_test_connection(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let Some(info) = state.transfer_engine.info() else {
        return Err("No active transfer session".to_string());
    };
    let ping_url = format!("{}ping", info.url);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&ping_url)
        .send()
        .await
        .map_err(|e| format!("Local server unreachable at {}: {e}", info.url))?;
    if resp.status().is_success() {
        Ok(format!("Local server reachable at {}", info.url))
    } else {
        Err(format!("Server returned status {}", resp.status()))
    }
}

#[tauri::command]
async fn media_get() -> platform::MediaTrackInfo {
    platform::read_media_session()
}

#[tauri::command]
async fn media_control(action: String) -> Result<platform::MediaTrackInfo, String> {
    platform::control_media_session(&action).map_err(|e| e.to_string())?;
    Ok(platform::read_media_session())
}

#[tauri::command]
fn aitracker_report(
    state: tauri::State<'_, AppState>,
) -> Result<modules::aitracker::AiTrackerReport, String> {
    let ai_cfg = state.settings.get().ai_sources;
    let extra = modules::aitracker::scan_with_config(&state.db, &ai_cfg);
    let skipped = state.ai_skipped.fetch_add(extra, Ordering::Relaxed) + extra;
    modules::aitracker::get_report(&state.db, skipped).map_err(|e| e.to_string())
}

#[tauri::command]
fn aitracker_connections(
    state: tauri::State<'_, AppState>,
) -> Vec<modules::aitracker::AiToolConnection> {
    let ai_cfg = state.settings.get().ai_sources;
    modules::aitracker::list_connections(&ai_cfg)
}

#[tauri::command]
fn aitracker_set_connection(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    enabled: bool,
    path: Option<String>,
) -> Result<Vec<modules::aitracker::AiToolConnection>, String> {
    let cleaned_path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    if let Some(ref p) = cleaned_path {
        if !std::path::Path::new(p).exists() {
            return Err(format!("Folder does not exist: {p}"));
        }
    }
    let updated = state
        .settings
        .update(|s| match id.as_str() {
            "claude" => {
                s.ai_sources.claude_enabled = enabled;
                s.ai_sources.claude_path = cleaned_path;
            }
            "codex" => {
                s.ai_sources.codex_enabled = enabled;
                s.ai_sources.codex_path = cleaned_path;
            }
            "antigravity" => {
                s.ai_sources.antigravity_enabled = enabled;
                s.ai_sources.antigravity_path = cleaned_path;
            }
            "custom" => {
                s.ai_sources.custom_enabled = enabled;
                s.ai_sources.custom_path = cleaned_path;
            }
            _ => {}
        })
        .map_err(|e| e.to_string())?;
    let extra = modules::aitracker::scan_with_config(&state.db, &updated.ai_sources);
    if extra > 0 {
        state.ai_skipped.fetch_add(extra, Ordering::Relaxed);
    }
    let _ = app.emit("settings://updated", &updated);
    Ok(modules::aitracker::list_connections(&updated.ai_sources))
}

#[tauri::command]
fn analytics_get_config(
    state: tauri::State<'_, AppState>,
) -> Result<modules::analytics::AnalyticsConfig, String> {
    modules::analytics::load_config(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
fn analytics_save_config(
    state: tauri::State<'_, AppState>,
    provider: String,
    site_id: String,
    api_key: Option<String>,
) -> Result<modules::analytics::AnalyticsConfig, String> {
    modules::analytics::save_config(&state.db, &provider, &site_id, api_key.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn analytics_fetch(
    state: tauri::State<'_, AppState>,
) -> Result<modules::analytics::AnalyticsStats, String> {
    let online_allowed = state.settings.get().online_tools;
    modules::analytics::fetch_stats(&state.db, online_allowed)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn settings_get_autostart() -> bool {
    platform::is_autostart_enabled()
}

#[tauri::command]
fn settings_set_autostart(enabled: bool) -> Result<bool, String> {
    platform::set_autostart_enabled(enabled).map_err(|e| e.to_string())?;
    Ok(platform::is_autostart_enabled())
}

#[tauri::command]
fn data_export(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let settings_json = serde_json::to_string(&state.settings.get()).map_err(|e| e.to_string())?;
    let path = state
        .db
        .export_json(&settings_json)
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn data_delete(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.registry.stop_all();
    state.db.clear_all_data().map_err(|e| e.to_string())?;
    let _ = platform::delete_credential("Gexi:analytics:api_key");
    let defaults = state
        .settings
        .update(|s| {
            *s = Settings::default();
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings://updated", &defaults);
    let _ = app.emit("settings://module-toggled", ());
    Ok(())
}

fn sync_edgelight_state(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let settings = state.settings.get();
    let fs = state.fullscreen_hidden.load(Ordering::SeqCst);
    let timer = state.timer_engine.snapshot();
    let media_playing = state.media_playing.load(Ordering::SeqCst);
    let payload = modules::edgelight::compute_state(&settings, fs, &timer, media_playing);
    let _ = app.emit_to("notch", "edgelight://state", payload);
}

#[tauri::command]
async fn settings_open_window(app: AppHandle) -> Result<(), String> {
    open_or_focus_settings(&app)
}

fn open_or_focus_settings(app: &AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.unminimize();
        existing.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }

    WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("Gexi Settings")
        .inner_size(480.0, 420.0)
        .resizable(true)
        .center()
        .initialization_script("window.__GEXI_VIEW__ = 'settings';")
        .build()
        .map_err(|e| e.to_string())?;

    Ok(())
}

fn spawn_event_forwarder(app: AppHandle, bus: EventBus) {
    let mut rx = bus.subscribe();
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(AppEvent::PanelShown) => {
                    let _ = app.emit("shell://panel-shown", ());
                }
                Ok(AppEvent::PanelHidden) => {
                    let _ = app.emit("shell://panel-hidden", ());
                }
                Ok(AppEvent::FullscreenChanged { fullscreen }) => {
                    let _ = app.emit(
                        "shell://fullscreen-changed",
                        serde_json::json!({ "fullscreen": fullscreen }),
                    );
                    sync_edgelight_state(&app);
                }
                Ok(AppEvent::ModuleToggled { id, enabled }) => {
                    let _ = app.emit(
                        "settings://module-toggled",
                        serde_json::json!({ "id": id, "enabled": enabled }),
                    );
                    if id == "edgelight" {
                        sync_edgelight_state(&app);
                    }
                }
                Ok(AppEvent::ClipboardAdded) => {
                    let _ = app.emit("clipboard://added", ());
                }
                Ok(AppEvent::TimerTick(snap)) => {
                    let _ = app.emit("timers://tick", &snap);
                    sync_edgelight_state(&app);
                }
                Ok(AppEvent::SysmonUpdated(snap)) => {
                    let _ = app.emit("sysmon://updated", &snap);
                }
                Ok(AppEvent::MediaChanged(info)) => {
                    if let Some(state) = app.try_state::<AppState>() {
                        state.media_playing.store(info.playing, Ordering::SeqCst);
                    }
                    let _ = app.emit("media://changed", &info);
                    sync_edgelight_state(&app);
                }
                Ok(AppEvent::EyesMoved { dx, dy, near }) => {
                    let _ = app.emit(
                        "eyes://moved",
                        serde_json::json!({ "dx": dx, "dy": dy, "near": near }),
                    );
                }
                Ok(AppEvent::ThemeDetected { is_light }) => {
                    let _ = app.emit(
                        "theme://detected",
                        serde_json::json!({ "is_light": is_light }),
                    );
                }
                Ok(AppEvent::DummyTick { count }) => {
                    let _ = app.emit("dummy://tick", serde_json::json!({ "count": count }));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

fn setup_tray(app: &AppHandle) -> anyhow::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle", "Toggle Notch", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle_item, &settings_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Gexi")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => {
                let _ = app.emit_to("notch", "shell://toggle-notch", ());
            }
            "settings" => {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = open_or_focus_settings(&app_handle);
                });
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.registry.stop_all();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = tray
                    .app_handle()
                    .emit_to("notch", "shell://toggle-notch", ());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let Ok(settings) = SettingsStore::open_default().or_else(|err| {
        eprintln!("Failed to open default settings, using temp fallback: {err}");
        let fallback = std::env::temp_dir().join("gexi_fallback_settings.json");
        SettingsStore::open_at(fallback)
    }) else {
        eprintln!("Unable to initialize settings store");
        return;
    };
    let settings = Arc::new(settings);

    let Ok(db) = Db::open_default().or_else(|err| {
        eprintln!("Failed to open default db, using temp fallback: {err}");
        let fallback = std::env::temp_dir().join("gexi_fallback.db");
        Db::open_at(fallback)
    }) else {
        eprintln!("Unable to initialize database");
        return;
    };

    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let _ = app.emit_to("notch", "shell://toggle-notch", ());
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let bus = EventBus::new(64);
            let (scheduler, scheduler_driver) = Scheduler::new();
            tauri::async_runtime::spawn(scheduler_driver);
            let ctx = ModuleCtx {
                bus: bus.clone(),
                scheduler,
                db: db.clone(),
                settings: Arc::clone(&settings),
            };
            let timer_engine = modules::timers::TimerEngine::default();
            let sysmon_engine = modules::sysmon::SysmonEngine::default();
            let banner_state = modules::banner::BannerState::default();
            let transfer_engine = modules::transfer::TransferEngine::default();
            let app_for_transfer = app.handle().clone();
            transfer_engine.set_on_received(Arc::new(move |filename| {
                let _ = app_for_transfer.emit("transfer://received", filename);
            }));
            let app_for_transfer_lock = app.handle().clone();
            transfer_engine.set_on_locked(Arc::new(move || {
                let _ = app_for_transfer_lock.emit("transfer://locked", ());
            }));
            let ai_skipped = Arc::new(AtomicU64::new(0));
            let fullscreen_hidden = Arc::new(AtomicBool::new(false));
            let registry = ModuleRegistry::new(modules::all_modules(
                timer_engine.clone(),
                sysmon_engine.clone(),
                transfer_engine.clone(),
                Arc::clone(&ai_skipped),
                Arc::clone(&fullscreen_hidden),
            ));
            let initial_settings = settings.get();
            let errors = registry.sync_with_settings(&initial_settings, &ctx);
            for (id, err) in errors {
                eprintln!("Module {id} failed to start: {err}");
            }

            let app_for_display = app.handle().clone();
            let app_for_fg = app.handle().clone();
            let display_watcher = platform::DisplayEventWatcher::start(
                move || {
                    let handle = app_for_display.clone();
                    let _ = app_for_display.run_on_main_thread(move || {
                        if let (Some(state), Some(notch)) = (
                            handle.try_state::<AppState>(),
                            handle.get_webview_window("notch"),
                        ) {
                            let current = state.settings.get();
                            let expanded = state.notch_expanded.load(Ordering::SeqCst);
                            let _ = apply_notch_geometry(&notch, &current, expanded);
                        }
                    });
                },
                move || {
                    let handle = app_for_fg.clone();
                    let _ = app_for_fg.run_on_main_thread(move || {
                        if let (Some(state), Some(notch)) = (
                            handle.try_state::<AppState>(),
                            handle.get_webview_window("notch"),
                        ) {
                            let current = state.settings.get();
                            let monitor = platform::resolve_monitor(current.monitor_id.as_deref());
                            let hwnd_raw = notch.hwnd().map(|h| h.0 as isize).unwrap_or(0);
                            let is_fs = platform::is_foreground_fullscreen(hwnd_raw, &monitor);
                            let was_fs = state.fullscreen_hidden.swap(is_fs, Ordering::SeqCst);
                            if is_fs != was_fs {
                                if is_fs {
                                    let _ = notch.hide();
                                } else {
                                    let _ = notch.show();
                                    if hwnd_raw != 0 {
                                        let _ = platform::configure_notch_window(hwnd_raw);
                                    }
                                }
                                state
                                    .bus
                                    .publish(AppEvent::FullscreenChanged { fullscreen: is_fs });
                            }
                            if !is_fs && current.theme_mode == ThemeMode::Auto {
                                let is_light = platform::sample_backdrop_is_light(&monitor);
                                let prev =
                                    state.last_backdrop_light.swap(is_light, Ordering::SeqCst);
                                if is_light != prev {
                                    state.bus.publish(AppEvent::ThemeDetected { is_light });
                                }
                            }
                        }
                    });
                },
            );

            app.manage(AppState {
                settings: Arc::clone(&settings),
                db,
                bus: bus.clone(),
                registry,
                ctx,
                timer_engine,
                sysmon_engine,
                banner_state,
                transfer_engine,
                ai_skipped,
                notch_expanded: AtomicBool::new(false),
                fullscreen_hidden,
                media_playing: AtomicBool::new(false),
                last_backdrop_light: AtomicBool::new(false),
                _display_watcher: display_watcher,
            });

            spawn_event_forwarder(app.handle().clone(), bus);
            setup_tray(app.handle())?;

            if let Err(err) = app
                .global_shortcut()
                .register(initial_settings.hotkey.as_str())
            {
                eprintln!(
                    "Could not register global hotkey '{}': {err}",
                    initial_settings.hotkey
                );
            }

            if let Some(notch) = app.get_webview_window("notch") {
                let _ = apply_notch_geometry(&notch, &initial_settings, false);
                if let Ok(hwnd) = notch.hwnd() {
                    let _ = platform::configure_notch_window(hwnd.0 as isize);
                }
                let _ = notch.show();
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "notch" {
                if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) =
                    event
                {
                    let str_paths: Vec<String> = paths
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    let _ = window.emit("shelf://dropped", str_paths);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            notch_set_expanded,
            notch_request_focus,
            settings_get,
            settings_list_modules,
            settings_toggle_module,
            settings_update_opacity,
            settings_update_style,
            settings_list_monitors,
            settings_update_monitor,
            settings_update_online_tools,
            settings_update_eyes_style,
            settings_update_surface_style,
            settings_update_theme_mode,
            settings_update_edgelight_style,
            settings_update_accent_color,
            theme_detect_backdrop,
            hardware_battery,
            settings_open_window,
            clipboard_list,
            clipboard_copy,
            clipboard_toggle_pin,
            clipboard_delete,
            clipboard_clear,
            notes_list,
            notes_create,
            notes_save,
            notes_delete,
            notes_add_item,
            notes_toggle_item,
            notes_delete_item,
            links_list,
            links_add,
            links_delete,
            links_open,
            links_search,
            timers_state,
            timers_start_pomodoro,
            timers_start_countdown,
            timers_start_stopwatch,
            timers_pause_resume,
            timers_reset,
            timers_set_hydration,
            timers_drink_hydration,
            timers_snooze_hydration,
            convert_units_calc,
            convert_units_currency,
            weather_get,
            weather_auto_detect,
            sysmon_set_panel_open,
            screentime_list,
            screentime_set_limit,
            screentime_delete_limit,
            calendar_list_events,
            calendar_add_event,
            calendar_delete_event,
            calendar_import_ics,
            calendar_holidays,
            banner_show,
            banner_get,
            banner_dismiss,
            shelf_list,
            shelf_create,
            shelf_delete,
            shelf_add_files,
            shelf_remove_item,
            shelf_convert_image,
            transfer_start,
            transfer_stop,
            transfer_info,
            transfer_select_url,
            transfer_open_receive_dir,
            transfer_test_connection,
            media_get,
            media_control,
            aitracker_report,
            aitracker_connections,
            aitracker_set_connection,
            analytics_get_config,
            analytics_save_config,
            analytics_fetch,
            settings_get_autostart,
            settings_set_autostart,
            data_export,
            data_delete,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        eprintln!("Gexi exited with error: {err}");
    }
}
