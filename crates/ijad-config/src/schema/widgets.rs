//! Portable logical Widgets configuration schema (`widgets.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.1 & `PRD.md` `FR-WIDGETS`).

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use ijad_core::WidgetId;
use ijad_flavour::ThemeOverrides;
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{CONFIG_SCHEMA_VERSION, WIDGETS_CONFIG_FILE_NAME};

/// Visual presentation mode for the Clock & Date built-in widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockStyle {
    /// Clean multi-line digital clock with date.
    #[default]
    Digital,
    /// Minimal typographic time readout.
    Minimal,
    /// Multi-timezone world clock card.
    WorldClock,
}

/// Visual spectrum mode for the WASAPI Audio Visualizer built-in widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizerStyle {
    /// Classic vertical FFT frequency bars.
    #[default]
    Bars,
    /// Smooth waveform / polyline contour.
    Wave,
    /// Radial circular spectrum ring.
    Radial,
}

/// Type-specific configuration for the 8 built-in widgets and sandboxed Luau
/// community widgets (`FR-WIDGETS-02`, `FR-WIDGETS-03`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WidgetSpec {
    /// Offline Clock & Date widget.
    Clock {
        /// Visual style.
        #[serde(default)]
        style: ClockStyle,
        /// Use 24-hour clock format when `true`.
        #[serde(default = "default_true")]
        format_24h: bool,
        /// Render seconds digits when `true`.
        #[serde(default)]
        show_seconds: bool,
        /// Optional IANA timezone override (e.g., `"Asia/Jakarta"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timezone: Option<String>,
    },
    /// Calendar & Local Holidays widget (offline presets + local `.ics` + opt-in
    /// HTTPS `.ics` subscriptions).
    Calendar {
        /// Bundled offline regional holiday preset (e.g., `"id-ID"`, `"en-US"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holiday_region: Option<String>,
        /// Local `.ics` calendar file paths (offline).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        local_ics_paths: Vec<String>,
        /// Opt-in read-only HTTPS `.ics` subscription URLs (empty by default).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        online_ics_urls: Vec<String>,
        /// Show upcoming holiday countdown banner.
        #[serde(default = "default_true")]
        show_countdown: bool,
    },
    /// Opt-in RSS / Atom News Feed Reader widget.
    News {
        /// User-configured HTTPS RSS 2.0 / Atom / JSON Feed URLs.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        feed_urls: Vec<String>,
        /// Feed refresh interval in minutes (default `15`).
        #[serde(default = "default_news_refresh_minutes")]
        refresh_minutes: u32,
        /// Compact ticker mode when `true`, scrollable headline cards when `false`.
        #[serde(default)]
        ticker_mode: bool,
        /// Maximum headlines retained per widget.
        #[serde(default = "default_news_max_items")]
        max_items: u32,
    },
    /// Offline user-mode System Monitor widget (CPU/RAM/GPU/NPU/Disk/Net).
    SystemMonitor {
        /// Display CPU utilization.
        #[serde(default = "default_true")]
        show_cpu: bool,
        /// Display RAM utilization.
        #[serde(default = "default_true")]
        show_ram: bool,
        /// Display GPU utilization.
        #[serde(default = "default_true")]
        show_gpu: bool,
        /// Display NPU utilization on Copilot+ PCs.
        #[serde(default)]
        show_npu: bool,
        /// Display Disk I/O throughput.
        #[serde(default)]
        show_disk: bool,
        /// Display Network RX/TX throughput.
        #[serde(default)]
        show_net: bool,
        /// Poll interval in milliseconds (default `1000`).
        #[serde(default = "default_poll_interval_ms")]
        poll_interval_ms: u32,
        /// Optional read-only HWiNFO Shared Memory subscription (`false` default).
        #[serde(default)]
        hwinfo_shm_enabled: bool,
    },
    /// Offline event-driven Windows SMTC Media Controls widget.
    MediaControls {
        /// Show album art thumbnail.
        #[serde(default = "default_true")]
        show_album_art: bool,
        /// Show interactive track progress bar.
        #[serde(default = "default_true")]
        show_scrub_bar: bool,
    },
    /// Offline WASAPI Loopback + `rustfft` Audio Visualizer widget.
    AudioVisualizer {
        /// Visual rendering style (`bars`, `wave`, `radial`).
        #[serde(default)]
        style: VisualizerStyle,
        /// Number of spectrum frequency bins (default `32`).
        #[serde(default = "default_bar_count")]
        bar_count: u32,
        /// Silence sleep threshold in dBFS (default `-70.0`).
        #[serde(default = "default_silence_threshold_dbfs")]
        silence_threshold_dbfs: f32,
    },
    /// Opt-in Open-Meteo Weather widget (manual city/coordinates, zero GPS).
    Weather {
        /// Human-readable city/location display label.
        #[serde(default)]
        location_name: String,
        /// Manual latitude in degrees (`-90.0..=90.0`).
        #[serde(default)]
        latitude: f64,
        /// Manual longitude in degrees (`-180.0..=180.0`).
        #[serde(default)]
        longitude: f64,
        /// Use Celsius/km/h when `true`, Fahrenheit/mph when `false`.
        #[serde(default = "default_true")]
        metric_units: bool,
        /// Forecast refresh interval in minutes (default `30`).
        #[serde(default = "default_weather_refresh_minutes")]
        refresh_minutes: u32,
    },
    /// Offline Quick Notes Markdown sticky note widget.
    QuickNotes {
        /// Persisted Markdown note text.
        #[serde(default)]
        markdown: String,
    },
    /// Sandboxed community Luau `.ijadwidget` instance.
    Luau {
        /// Installed widget package directory slug under `<sync_root>/widgets/`.
        package_id: String,
        /// Explicitly user-approved `net.http` allowlist domains.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        approved_domains: Vec<String>,
        /// Freeform string key-value user options passed into the Luau widget.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        options: BTreeMap<String, String>,
    },
}

/// Logical Widget instance definition (`[[widgets]]` in `widgets.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetDefinition {
    /// Stable logical Widget identifier (e.g., `"clock-main"`).
    pub id: WidgetId,
    /// Whether this widget instance is active.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Full Click-Through Lock (`WS_EX_TRANSPARENT`) when `true`.
    #[serde(default)]
    pub click_through: bool,
    /// Optional Layer-4 per-Widget Flavour overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_overrides: Option<ThemeOverrides>,
    /// Type-specific widget payload (`kind = "..."`).
    #[serde(flatten)]
    pub spec: WidgetSpec,
}

/// Portable Widgets configuration (`<sync_root>/widgets.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetsConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Logical Widget definitions (`[[widgets]]`).
    #[serde(default)]
    pub widgets: Vec<WidgetDefinition>,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            widgets: vec![WidgetDefinition {
                id: WidgetId("clock-main".to_owned()),
                enabled: true,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::Clock {
                    style: ClockStyle::Digital,
                    format_24h: true,
                    show_seconds: false,
                    timezone: None,
                },
            }],
        }
    }
}

impl WidgetsConfig {
    /// Validates `schema_version`, unique non-empty `WidgetId`s, HTTPS-only
    /// online URLs, and Luau package identifiers.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(WIDGETS_CONFIG_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }

        let mut ids: HashSet<&str> = HashSet::with_capacity(self.widgets.len());
        for widget in &self.widgets {
            let id = widget.id.0.trim();
            if id.is_empty() {
                return Err(ConfigError::Validation {
                    field: "widgets.id",
                    reason: "widget id must not be empty".to_owned(),
                });
            }
            if !ids.insert(id) {
                return Err(ConfigError::Validation {
                    field: "widgets.id",
                    reason: format!("duplicate widget id `{id}`"),
                });
            }

            match &widget.spec {
                WidgetSpec::Calendar {
                    online_ics_urls, ..
                } => {
                    validate_https_urls("widgets.online_ics_urls", online_ics_urls)?;
                }
                WidgetSpec::News { feed_urls, .. } => {
                    validate_https_urls("widgets.feed_urls", feed_urls)?;
                }
                WidgetSpec::Weather {
                    latitude,
                    longitude,
                    ..
                } => {
                    if !latitude.is_finite() || !(-90.0..=90.0).contains(latitude) {
                        return Err(ConfigError::Validation {
                            field: "widgets.latitude",
                            reason: format!("latitude {latitude} outside [-90, 90]"),
                        });
                    }
                    if !longitude.is_finite() || !(-180.0..=180.0).contains(longitude) {
                        return Err(ConfigError::Validation {
                            field: "widgets.longitude",
                            reason: format!("longitude {longitude} outside [-180, 180]"),
                        });
                    }
                }
                WidgetSpec::Luau { package_id, .. } => {
                    let pkg = package_id.trim();
                    if pkg.is_empty()
                        || pkg.contains('/')
                        || pkg.contains('\\')
                        || pkg.contains("..")
                    {
                        return Err(ConfigError::Validation {
                            field: "widgets.package_id",
                            reason: format!("invalid Luau widget package_id `{package_id}`"),
                        });
                    }
                }
                WidgetSpec::Clock { .. }
                | WidgetSpec::SystemMonitor { .. }
                | WidgetSpec::MediaControls { .. }
                | WidgetSpec::AudioVisualizer { .. }
                | WidgetSpec::QuickNotes { .. } => {}
            }
        }

        Ok(())
    }
}

fn validate_https_urls(field: &'static str, urls: &[String]) -> ConfigResult<()> {
    for url in urls {
        let trimmed = url.trim();
        if !trimmed.starts_with("https://") || trimmed.len() <= "https://".len() {
            return Err(ConfigError::Validation {
                field,
                reason: format!("URL `{url}` must use strict HTTPS (https://...)"),
            });
        }
    }
    Ok(())
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

const fn default_true() -> bool {
    true
}

const fn default_news_refresh_minutes() -> u32 {
    15
}

const fn default_news_max_items() -> u32 {
    20
}

const fn default_poll_interval_ms() -> u32 {
    1000
}

const fn default_bar_count() -> u32 {
    32
}

const fn default_silence_threshold_dbfs() -> f32 {
    -70.0
}

const fn default_weather_refresh_minutes() -> u32 {
    30
}
