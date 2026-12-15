use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Visual style of the collapsed notch surface (SH-02).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum NotchStyle {
    #[default]
    Notch,
    Island,
    Line,
    Minimal,
}

impl NotchStyle {
    /// Returns `(width, height, top_offset)` in logical pixels for the collapsed state.
    pub fn collapsed_geometry(self) -> (f64, f64, f64) {
        match self {
            Self::Notch => (200.0, 32.0, 0.0),
            Self::Island => (180.0, 34.0, 8.0),
            Self::Line => (160.0, 4.0, 0.0),
            Self::Minimal => (96.0, 24.0, 0.0),
        }
    }
}

/// Visual style of Notch Eyes (SH-07).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum EyesStyle {
    #[default]
    Pill,
    Cartoon,
    Iris,
    Cat,
}

/// Surface finish of the notch shell.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceStyle {
    Glass,
    #[default]
    Liquid,
    Solid,
}

/// Theme mode: automatic (adapts to background/active app), dark, or light.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

/// Visual style of Edge Light around the notch/island (SH-06).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum EdgeLightStyle {
    #[default]
    Glow,
    Pulse,
    Wave,
    Spectrum,
}

/// Per-tool configuration for local AI usage log connections.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AiSourcesConfig {
    pub claude_enabled: bool,
    pub claude_path: Option<String>,
    pub codex_enabled: bool,
    pub codex_path: Option<String>,
    pub antigravity_enabled: bool,
    pub antigravity_path: Option<String>,
    pub custom_enabled: bool,
    pub custom_path: Option<String>,
}

impl Default for AiSourcesConfig {
    fn default() -> Self {
        Self {
            claude_enabled: true,
            claude_path: None,
            codex_enabled: true,
            codex_path: None,
            antigravity_enabled: true,
            antigravity_path: None,
            custom_enabled: false,
            custom_path: None,
        }
    }
}

/// Persisted user settings stored in `%LOCALAPPDATA%\Gexi\settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub hotkey: String,
    pub style: NotchStyle,
    pub surface_style: SurfaceStyle,
    pub theme_mode: ThemeMode,
    pub eyes_style: EyesStyle,
    pub edgelight_style: EdgeLightStyle,
    pub accent_color: String,
    pub opacity: u8,
    pub monitor_id: Option<String>,
    pub weather_city: Option<String>,
    pub online_tools: bool,
    pub ai_sources: AiSourcesConfig,
    pub modules: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        let mut modules = BTreeMap::new();
        #[cfg(debug_assertions)]
        modules.insert("dummy".to_string(), false);
        Self {
            hotkey: "Ctrl+Shift+Space".to_string(),
            style: NotchStyle::Notch,
            surface_style: SurfaceStyle::Liquid,
            theme_mode: ThemeMode::Auto,
            eyes_style: EyesStyle::Cartoon,
            edgelight_style: EdgeLightStyle::Glow,
            accent_color: "#FF6B4A".to_string(),
            opacity: 95,
            monitor_id: None,
            weather_city: None,
            online_tools: true,
            ai_sources: AiSourcesConfig::default(),
            modules,
        }
    }
}

fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

impl Settings {
    pub fn is_module_enabled(&self, id: &str) -> bool {
        self.modules.get(id).copied().unwrap_or(false)
    }

    pub fn sanitized(mut self) -> Self {
        self.opacity = self.opacity.clamp(40, 100);
        if self.hotkey.trim().is_empty() || self.hotkey == "Alt+Space" {
            self.hotkey = "Ctrl+Shift+Space".to_string();
        }
        if !is_valid_hex_color(&self.accent_color) {
            self.accent_color = "#FF6B4A".to_string();
        }
        self.weather_city = self
            .weather_city
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        self
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    /// Opens or initializes the settings store at `%LOCALAPPDATA%\Gexi\settings.json`.
    pub fn open_default() -> anyhow::Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA environment variable is not set"))?;
        Self::open_at(base.join("Gexi").join("settings.json"))
    }

    pub fn open_at(path: PathBuf) -> anyhow::Result<Self> {
        let settings = if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str::<Settings>(&raw)
                    .map(Settings::sanitized)
                    .unwrap_or_default(),
                Err(_) => Settings::default(),
            }
        } else {
            let defaults = Settings::default();
            Self::write_atomic(&path, &defaults)?;
            defaults
        };

        Ok(Self {
            path,
            current: Mutex::new(settings),
        })
    }

    pub fn get(&self) -> Settings {
        match self.current.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn update<F>(&self, f: F) -> anyhow::Result<Settings>
    where
        F: FnOnce(&mut Settings),
    {
        let next = {
            let mut guard = match self.current.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let mut draft = guard.clone();
            f(&mut draft);
            let sanitized = draft.sanitized();
            Self::write_atomic(&self.path, &sanitized)?;
            *guard = sanitized.clone();
            sanitized
        };
        Ok(next)
    }

    fn write_atomic(path: &Path, settings: &Settings) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = path.with_extension("json.tmp");
        let serialized = serde_json::to_string_pretty(settings)?;
        fs::write(&tmp_path, serialized)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_sanitization() {
        let dir = std::env::temp_dir().join(format!("gexi_settings_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let store = SettingsStore::open_at(path.clone()).expect("open_at should succeed");
        assert!(!store.get().is_module_enabled("dummy"));

        let updated = store
            .update(|s| {
                s.opacity = 10;
                s.style = NotchStyle::Island;
                s.modules.insert("dummy".to_string(), true);
            })
            .expect("update should succeed");

        assert_eq!(updated.opacity, 40);
        assert_eq!(updated.style, NotchStyle::Island);
        assert_eq!(NotchStyle::Island.collapsed_geometry(), (180.0, 34.0, 8.0));
        assert!(updated.is_module_enabled("dummy"));

        let reloaded = SettingsStore::open_at(path).expect("reload should succeed");
        assert_eq!(reloaded.get(), updated);

        let _ = fs::remove_dir_all(&dir);
    }
}
