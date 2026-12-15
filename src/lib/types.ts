import { invoke } from "@tauri-apps/api/core";

export type NotchStyle = "notch" | "island" | "line" | "minimal";
export type SurfaceStyle = "glass" | "liquid" | "solid";
export type ThemeMode = "auto" | "dark" | "light";
export type EyesStyle = "pill" | "cartoon" | "iris" | "cat";
export type EdgeLightStyle = "glow" | "pulse" | "wave" | "spectrum";

export interface AiSourcesConfig {
  claude_enabled: boolean;
  claude_path: string | null;
  codex_enabled: boolean;
  codex_path: string | null;
  antigravity_enabled: boolean;
  antigravity_path: string | null;
}

export interface Settings {
  hotkey: string;
  style: NotchStyle;
  surface_style: SurfaceStyle;
  theme_mode: ThemeMode;
  eyes_style: EyesStyle;
  edgelight_style: EdgeLightStyle;
  accent_color: string;
  opacity: number;
  monitor_id: string | null;
  weather_city: string | null;
  online_tools: boolean;
  ai_sources: AiSourcesConfig;
  modules: Record<string, boolean>;
}

export interface MonitorInfo {
  id: string;
  name: string;
  is_primary: boolean;
  left: number;
  top: number;
  width: number;
  height: number;
  scale: number;
}

export interface ModuleStatus {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  running: boolean;
}

export function notchSetExpanded(expanded: boolean, focus: boolean): Promise<void> {
  return invoke("notch_set_expanded", { expanded, focus });
}

export function notchRequestFocus(): Promise<void> {
  return invoke("notch_request_focus");
}

export function settingsGet(): Promise<Settings> {
  return invoke("settings_get");
}

export function settingsListModules(): Promise<ModuleStatus[]> {
  return invoke("settings_list_modules");
}

export function settingsToggleModule(id: string, enabled: boolean): Promise<ModuleStatus[]> {
  return invoke("settings_toggle_module", { id, enabled });
}

export function settingsUpdateOpacity(opacity: number): Promise<Settings> {
  return invoke("settings_update_opacity", { opacity });
}

export function settingsUpdateStyle(style: NotchStyle): Promise<Settings> {
  return invoke("settings_update_style", { style });
}

export function settingsListMonitors(): Promise<MonitorInfo[]> {
  return invoke("settings_list_monitors");
}

export function settingsUpdateMonitor(monitorId: string | null): Promise<Settings> {
  return invoke("settings_update_monitor", { monitorId });
}

export function settingsUpdateOnlineTools(onlineTools: boolean): Promise<Settings> {
  return invoke("settings_update_online_tools", { onlineTools });
}

export function settingsUpdateEyesStyle(eyesStyle: EyesStyle): Promise<Settings> {
  return invoke("settings_update_eyes_style", { eyesStyle });
}

export function settingsUpdateSurfaceStyle(surfaceStyle: SurfaceStyle): Promise<Settings> {
  return invoke("settings_update_surface_style", { surfaceStyle });
}

export function settingsUpdateThemeMode(themeMode: ThemeMode): Promise<Settings> {
  return invoke("settings_update_theme_mode", { themeMode });
}

export function settingsUpdateEdgelightStyle(edgelightStyle: EdgeLightStyle): Promise<Settings> {
  return invoke("settings_update_edgelight_style", { edgelightStyle });
}

export function settingsUpdateAccentColor(accentColor: string): Promise<Settings> {
  return invoke("settings_update_accent_color", { accentColor });
}

export function themeDetectBackdrop(): Promise<boolean> {
  return invoke("theme_detect_backdrop");
}

export function hardwareBattery(): Promise<HardwareStatus> {
  return invoke("hardware_battery");
}

export interface ClipItem {
  id: number;
  kind: string;
  content: string | null;
  file_path: string | null;
  source_app: string;
  created_at: number;
  pinned: boolean;
}

export function clipboardList(query: string, kind: string | null): Promise<ClipItem[]> {
  return invoke("clipboard_list", { query, kind });
}

export function clipboardCopy(id: number): Promise<void> {
  return invoke("clipboard_copy", { id });
}

export function clipboardTogglePin(id: number): Promise<void> {
  return invoke("clipboard_toggle_pin", { id });
}

export function clipboardDelete(id: number): Promise<void> {
  return invoke("clipboard_delete", { id });
}

export function clipboardClear(): Promise<void> {
  return invoke("clipboard_clear");
}

export interface ChecklistItem {
  id: number;
  note_id: number;
  text: string;
  done: boolean;
  position: number;
}

export interface NoteItem {
  id: number;
  title: string;
  body: string;
  updated_at: number;
  items: ChecklistItem[];
}

export function notesList(): Promise<NoteItem[]> {
  return invoke("notes_list");
}

export function notesCreate(title: string): Promise<number> {
  return invoke("notes_create", { title });
}

export function notesSave(id: number, title: string, body: string): Promise<void> {
  return invoke("notes_save", { id, title, body });
}

export function notesDelete(id: number): Promise<void> {
  return invoke("notes_delete", { id });
}

export function notesAddItem(noteId: number, text: string): Promise<void> {
  return invoke("notes_add_item", { noteId, text });
}

export function notesToggleItem(itemId: number): Promise<void> {
  return invoke("notes_toggle_item", { itemId });
}

export function notesDeleteItem(itemId: number): Promise<void> {
  return invoke("notes_delete_item", { itemId });
}

export interface LinkItem {
  id: number;
  title: string;
  url: string;
  tags: string;
}

export function linksList(): Promise<LinkItem[]> {
  return invoke("links_list");
}

export function linksAdd(title: string, url: string, tags: string): Promise<void> {
  return invoke("links_add", { title, url, tags });
}

export function linksDelete(id: number): Promise<void> {
  return invoke("links_delete", { id });
}

export function linksOpen(url: string): Promise<void> {
  return invoke("links_open", { url });
}

export function linksSearch(engine: string, query: string): Promise<void> {
  return invoke("links_search", { engine, query });
}

export type TimerKind = "idle" | "pomodoro" | "countdown" | "stopwatch";

export interface TimerSnapshot {
  kind: TimerKind;
  running: boolean;
  seconds: number;
  finished: boolean;
  hydration_enabled: boolean;
  hydration_interval_mins: number;
  hydration_due_in_secs: number | null;
  hydration_due_now: boolean;
}

export function timersState(): Promise<TimerSnapshot> {
  return invoke("timers_state");
}

export function timersStartPomodoro(minutes: number): Promise<TimerSnapshot> {
  return invoke("timers_start_pomodoro", { minutes });
}

export function timersStartCountdown(minutes: number): Promise<TimerSnapshot> {
  return invoke("timers_start_countdown", { minutes });
}

export function timersStartStopwatch(): Promise<TimerSnapshot> {
  return invoke("timers_start_stopwatch");
}

export function timersPauseResume(): Promise<TimerSnapshot> {
  return invoke("timers_pause_resume");
}

export function timersReset(): Promise<TimerSnapshot> {
  return invoke("timers_reset");
}

export function timersSetHydration(
  enabled: boolean,
  intervalMins: number
): Promise<TimerSnapshot> {
  return invoke("timers_set_hydration", { enabled, intervalMins });
}

export function timersDrinkHydration(): Promise<TimerSnapshot> {
  return invoke("timers_drink_hydration");
}

export function timersSnoozeHydration(snoozeMins: number): Promise<TimerSnapshot> {
  return invoke("timers_snooze_hydration", { snoozeMins });
}

export interface CurrencyRates {
  base: string;
  date: string;
  rates: Record<string, number>;
  fetched_at: number;
  from_cache: boolean;
}

export function convertUnitsCalc(
  category: string,
  value: number,
  from: string,
  to: string
): Promise<number> {
  return invoke("convert_units_calc", { category, value, from, to });
}

export function convertUnitsCurrency(forceRefresh: boolean): Promise<CurrencyRates> {
  return invoke("convert_units_currency", { forceRefresh });
}

export interface HourlyPoint {
  time: string;
  temp_c: number;
  code: number;
}

export interface DailyPoint {
  date: string;
  min_c: number;
  max_c: number;
  code: number;
}

export interface WeatherForecast {
  city: string;
  current_temp_c: number;
  wind_kmh: number;
  weather_code: number;
  hourly: HourlyPoint[];
  daily: DailyPoint[];
  fetched_at: number;
  from_cache: boolean;
  attribution: string;
}

export function weatherGet(city: string | null, forceRefresh: boolean): Promise<WeatherForecast> {
  return invoke("weather_get", { city, forceRefresh });
}

export function weatherAutoDetect(): Promise<WeatherForecast> {
  return invoke("weather_auto_detect");
}

export interface SysSample {
  cpu_percent: number;
  ram_used_gb: number;
  ram_total_gb: number;
  disk_used_percent: number;
}

export interface HardwareStatus {
  battery_percent: number | null;
  charging: boolean;
  wifi_connected: boolean;
  volume_percent: number | null;
  muted: boolean;
}

export interface SysmonSnapshot {
  samples: SysSample[];
  hardware: HardwareStatus;
}

export function sysmonSetPanelOpen(open: boolean): Promise<SysmonSnapshot> {
  return invoke("sysmon_set_panel_open", { open });
}

export interface AppUsage {
  app: string;
  seconds: number;
  limit_seconds: number | null;
  over_limit: boolean;
}

export function screentimeList(): Promise<AppUsage[]> {
  return invoke("screentime_list");
}

export function screentimeSetLimit(app: string, dailyMinutes: number): Promise<void> {
  return invoke("screentime_set_limit", { app, dailyMinutes });
}

export function screentimeDeleteLimit(app: string): Promise<void> {
  return invoke("screentime_delete_limit", { app });
}

export interface CalendarEvent {
  id: number;
  title: string;
  starts_at: string;
  source: string;
}

export interface PublicHoliday {
  date: string;
  localName: string;
  name: string;
}

export function calendarListEvents(): Promise<CalendarEvent[]> {
  return invoke("calendar_list_events");
}

export function calendarAddEvent(title: string, startsAt: string): Promise<void> {
  return invoke("calendar_add_event", { title, startsAt });
}

export function calendarDeleteEvent(id: number): Promise<void> {
  return invoke("calendar_delete_event", { id });
}

export function calendarImportIcs(icsText: string): Promise<number> {
  return invoke("calendar_import_ics", { icsText });
}

export function calendarHolidays(countryCode: string, year: number): Promise<PublicHoliday[]> {
  return invoke("calendar_holidays", { countryCode, year });
}

export function bannerShow(text: string): Promise<void> {
  return invoke("banner_show", { text });
}

export function bannerGet(): Promise<string> {
  return invoke("banner_get");
}

export function bannerDismiss(): Promise<void> {
  return invoke("banner_dismiss");
}

export interface ShelfItem {
  id: number;
  shelf_id: number;
  path: string;
  name: string;
  position: number;
}

export interface Shelf {
  id: number;
  name: string;
  items: ShelfItem[];
}

export function shelfList(): Promise<Shelf[]> {
  return invoke("shelf_list");
}

export function shelfCreate(name: string): Promise<number> {
  return invoke("shelf_create", { name });
}

export function shelfDelete(id: number): Promise<void> {
  return invoke("shelf_delete", { id });
}

export function shelfAddFiles(shelfId: number, paths: string[]): Promise<void> {
  return invoke("shelf_add_files", { shelfId, paths });
}

export function shelfRemoveItem(itemId: number): Promise<void> {
  return invoke("shelf_remove_item", { itemId });
}

export function shelfConvertImage(sourcePath: string, targetExt: string): Promise<string> {
  return invoke("shelf_convert_image", { sourcePath, targetExt });
}

export interface TransferInfo {
  active: boolean;
  url: string;
  alternate_urls: string[];
  qr_svg: string;
  receive_dir: string;
  pin_required: boolean;
  locked: boolean;
  share_count: number;
  received_files: string[];
  warning: string;
}

export function transferStart(
  pin: string | null,
  sharePaths: string[]
): Promise<TransferInfo> {
  return invoke("transfer_start", { pin, sharePaths });
}

export function transferStop(): Promise<void> {
  return invoke("transfer_stop");
}

export function transferInfo(): Promise<TransferInfo | null> {
  return invoke("transfer_info");
}

export function transferSelectUrl(url: string): Promise<TransferInfo> {
  return invoke("transfer_select_url", { url });
}

export function transferOpenReceiveDir(): Promise<void> {
  return invoke("transfer_open_receive_dir");
}

export function transferTestConnection(): Promise<string> {
  return invoke("transfer_test_connection");
}

export interface MediaTrackInfo {
  title: string;
  artist: string;
  playing: boolean;
  has_session: boolean;
  position_secs: number | null;
  duration_secs: number | null;
  volume_percent: number | null;
}

export function mediaGet(): Promise<MediaTrackInfo> {
  return invoke("media_get");
}

export function mediaControl(action: string): Promise<MediaTrackInfo> {
  return invoke("media_control", { action });
}

export interface AiDailySummary {
  date: string;
  tool: string;
  model: string;
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  estimated_usd: number;
}

export interface AiTrackerReport {
  rows: AiDailySummary[];
  skipped_lines: number;
  total_estimated_usd: number;
}

export interface AiToolConnection {
  id: string;
  name: string;
  enabled: boolean;
  path: string;
  default_path: string;
  detected: boolean;
  file_count: number;
  supports_tokens: boolean;
  status_note: string;
  checked_paths: string[];
}

export function aitrackerReport(): Promise<AiTrackerReport> {
  return invoke("aitracker_report");
}

export function aitrackerConnections(): Promise<AiToolConnection[]> {
  return invoke("aitracker_connections");
}

export function aitrackerSetConnection(
  id: string,
  enabled: boolean,
  path: string | null
): Promise<AiToolConnection[]> {
  return invoke("aitracker_set_connection", { id, enabled, path });
}

export interface AnalyticsConfig {
  provider: string;
  site_id: string;
  has_api_key: boolean;
}

export interface AnalyticsStats {
  provider: string;
  site_id: string;
  live_visitors: number | null;
  daily_visitors: number | null;
  daily_pageviews: number | null;
}

export function analyticsGetConfig(): Promise<AnalyticsConfig> {
  return invoke("analytics_get_config");
}

export function analyticsSaveConfig(
  provider: string,
  siteId: string,
  apiKey: string | null
): Promise<AnalyticsConfig> {
  return invoke("analytics_save_config", { provider, siteId, apiKey });
}

export function analyticsFetch(): Promise<AnalyticsStats> {
  return invoke("analytics_fetch");
}

export function settingsGetAutostart(): Promise<boolean> {
  return invoke("settings_get_autostart");
}

export function settingsSetAutostart(enabled: boolean): Promise<boolean> {
  return invoke("settings_set_autostart", { enabled });
}

export function dataExport(): Promise<string> {
  return invoke("data_export");
}

export function dataDelete(): Promise<void> {
  return invoke("data_delete");
}

export function settingsOpenWindow(): Promise<void> {
  return invoke("settings_open_window");
}
