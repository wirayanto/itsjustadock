//! Hexagonal boundary traits isolating pure domain logic from Windows 11 OS,
//! COM, Shell, sensor, HTTP, and clock adapters.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::domain::{FileAttributes, OsAppearanceState, VirtualDesktopGuid, WindowId};
use crate::error::CoreResult;
use crate::geometry::RectPx;
use crate::monitor::MonitorInfo;

// ---------------------------------------------------------------------------
// 1. WindowHost
// ---------------------------------------------------------------------------

/// High-level overlay window role requested by Dock, Zones, or Widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    /// Layered / `WS_EX_NOREDIRECTIONBITMAP` Dock, Zone, or Widget overlay.
    Overlay,
    /// Invisible 2 px Edge Trigger HWND for zero-hook auto-hide reveal.
    EdgeTrigger,
    /// Floating popup surface (Folder Stack, window switcher, tooltip).
    Popup,
}

/// Desired Z-order placement relative to normal Windows applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowZOrder {
    /// Floating above normal windows (`HWND_TOPMOST`).
    Topmost,
    /// Anchored beneath normal windows (`HWND_BOTTOM`) for Zones/Widgets.
    Bottom,
    /// Placed immediately above a specific window (e.g., `Progman`/`WorkerW` on `Win + D`).
    Above(WindowId),
}

/// Creation descriptor passed to [`WindowHost::create_window`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSpec {
    /// Debug / accessibility title.
    pub title: String,
    /// Overlay window role.
    pub role: WindowRole,
    /// Initial physical pixel bounds.
    pub bounds_px: RectPx,
    /// Initial Z-order placement.
    pub z_order: WindowZOrder,
    /// Whether the window starts hidden from mouse hit-testing (`WS_EX_TRANSPARENT`).
    pub click_through: bool,
    /// Whether the window should be shown immediately without stealing focus.
    pub visible: bool,
}

/// Hexagonal port abstracting native Win32 windowing, display topology,
/// virtual desktop status, and OS appearance queries.
pub trait WindowHost: Send {
    /// Creates a new top-level overlay window.
    fn create_window(&mut self, spec: &WindowSpec) -> CoreResult<WindowId>;

    /// Destroys an existing overlay window and releases its OS resources.
    fn destroy_window(&mut self, id: WindowId) -> CoreResult<()>;

    /// Updates physical pixel bounds for an overlay window.
    fn set_bounds(&mut self, id: WindowId, bounds: RectPx) -> CoreResult<()>;

    /// Shows or hides an overlay window without activating it (`SW_SHOWNOACTIVATE`).
    fn set_visible(&mut self, id: WindowId, visible: bool) -> CoreResult<()>;

    /// Updates window Z-order (e.g., `HWND_BOTTOM`, `HWND_TOPMOST`, or `Win + D` re-anchor).
    fn set_z_order(&mut self, id: WindowId, z_order: WindowZOrder) -> CoreResult<()>;

    /// Toggles full click-through (`WS_EX_TRANSPARENT`).
    fn set_click_through(&mut self, id: WindowId, enabled: bool) -> CoreResult<()>;

    /// Queries currently active physical monitors with EDID-backed hardware keys.
    fn monitors(&self) -> CoreResult<Vec<MonitorInfo>>;

    /// Queries the active Windows 11 Virtual Desktop GUID, if available.
    fn current_virtual_desktop(&self) -> CoreResult<Option<VirtualDesktopGuid>>;

    /// Queries reactive OS dark/light, accent, high-contrast, motion, and power state.
    fn os_appearance(&self) -> CoreResult<OsAppearanceState>;
}

// ---------------------------------------------------------------------------
// 2. FileOps
// ---------------------------------------------------------------------------

/// Metadata for a desktop or Folder Portal filesystem entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Full filesystem path.
    pub path: PathBuf,
    /// Display filename.
    pub name: String,
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
    /// Last modification timestamp in UTC seconds since Unix epoch, if known.
    pub modified_epoch_secs: Option<i64>,
    /// Win32 attributes (including OneDrive cloud-only flags).
    pub attributes: FileAttributes,
    /// Whether the item originates from `FOLDERID_PublicDesktop`.
    pub is_public_desktop: bool,
}

/// Deletion mode routed through COM `IFileOperation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteMode {
    /// Move to Recycle Bin with Explorer `Ctrl+Z` undo support (`FOFX_RECYCLEONDELETE`).
    RecycleBin,
    /// Permanently delete (`Shift+Del`).
    Permanent,
}

/// Target application or document launched from the Dock or Desktop Zones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchTarget {
    /// Classic Win32 executable, `.lnk`, folder, or document path.
    Path {
        /// Filesystem path to open or execute.
        path: PathBuf,
        /// Optional command-line arguments (e.g., Drop-to-Open document paths).
        args: Vec<String>,
    },
    /// Microsoft Store / MSIX Application User Model ID (`IApplicationActivationManager`).
    Aumid {
        /// Full AUMID (e.g., `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`).
        aumid: String,
        /// Optional activation argument string.
        arguments: Option<String>,
    },
}

/// Request to launch an application or open a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRequest {
    /// Target executable, document, or MSIX AUMID.
    pub target: LaunchTarget,
    /// Request UAC elevation (`runas` verb for Win32 targets).
    pub elevated: bool,
    /// Optional working directory override.
    pub working_dir: Option<PathBuf>,
}

/// Hexagonal port abstracting Shell file mutations (`IFileOperation`),
/// non-hydrating directory enumeration, and application activation.
pub trait FileOps: Send + Sync {
    /// Lists entries inside `dir` without opening file contents or hydrating
    /// OneDrive cloud-only placeholders.
    fn list_directory(&self, dir: &Path) -> CoreResult<Vec<FileEntry>>;

    /// Moves one or more items into `destination_dir` via COM `IFileOperation`.
    fn move_items(&self, sources: &[PathBuf], destination_dir: &Path) -> CoreResult<()>;

    /// Copies one or more items into `destination_dir` via COM `IFileOperation`.
    fn copy_items(&self, sources: &[PathBuf], destination_dir: &Path) -> CoreResult<()>;

    /// Renames `source` to `new_name` via COM `IFileOperation` and returns the new path.
    fn rename_item(&self, source: &Path, new_name: &str) -> CoreResult<PathBuf>;

    /// Deletes one or more items via COM `IFileOperation` (Recycle Bin or permanent).
    fn delete_items(&self, targets: &[PathBuf], mode: DeleteMode) -> CoreResult<()>;

    /// Launches a Win32 path or activates a Microsoft Store / MSIX AUMID.
    fn launch(&self, request: &LaunchRequest) -> CoreResult<()>;
}

// ---------------------------------------------------------------------------
// 3. IconProvider
// ---------------------------------------------------------------------------

/// Source identifier for an icon or thumbnail extraction query.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum IconTarget {
    /// Filesystem path (`.exe`, `.lnk`, folder, or document).
    FilePath(PathBuf),
    /// Microsoft Store / MSIX AUMID (`FOLDERID_AppsFolder`).
    Aumid(String),
}

/// Icon extraction parameters enforcing OneDrive anti-hydration rules.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IconQuery {
    /// Target file path or MSIX AUMID.
    pub target: IconTarget,
    /// Desired square edge length in physical pixels (typically `32..=256`).
    pub size_px: u32,
    /// Prefer unplated Store assets (`unplated` / `lightunplated`) for glass docks.
    pub prefer_unplated: bool,
    /// When `true`, restrict strictly to cached thumbnails or shell icons
    /// (`SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY`) — mandatory for cloud-only files.
    pub cache_only: bool,
}

impl IconQuery {
    /// Builds a query for a filesystem entry, automatically enforcing
    /// `cache_only = true` whenever OneDrive/offline attributes are present.
    #[must_use]
    pub fn for_file(path: PathBuf, size_px: u32, attributes: FileAttributes) -> Self {
        Self {
            target: IconTarget::FilePath(path),
            size_px,
            prefer_unplated: false,
            cache_only: attributes.is_cloud_only(),
        }
    }

    /// Builds a query for a Microsoft Store / MSIX AUMID prioritizing unplated assets.
    #[must_use]
    pub fn for_aumid(aumid: String, size_px: u32) -> Self {
        Self {
            target: IconTarget::Aumid(aumid),
            size_px,
            prefer_unplated: true,
            cache_only: false,
        }
    }
}

/// Decoded premultiplied BGRA8 icon bitmap returned by [`IconProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconBitmap {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Premultiplied `BGRA8` pixel buffer (`width * height * 4` bytes).
    pub bgra8_premultiplied: Vec<u8>,
    /// Indicates whether the bitmap was satisfied strictly from cache / icon-only.
    pub from_cache_only: bool,
}

/// Hexagonal port abstracting Windows Shell icon extraction
/// (`IShellItemImageFactory`, `IShellLinkW`, `FOLDERID_AppsFolder`).
pub trait IconProvider: Send + Sync {
    /// Extracts a high-DPI icon or cached thumbnail bitmap.
    fn load_icon(&self, query: &IconQuery) -> CoreResult<IconBitmap>;
}

// ---------------------------------------------------------------------------
// 4. SensorSource
// ---------------------------------------------------------------------------

/// Subscription topics published on the centralized Shared Data Bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensorTopic {
    /// Total and per-core CPU utilization (`NtQuerySystemInformation`).
    Cpu,
    /// System memory used / available (`GlobalMemoryStatusEx`).
    Ram,
    /// Physical disk throughput (`PDH`).
    Disk,
    /// Network RX/TX throughput (`GetIfTable2`).
    Net,
    /// User-mode GPU utilization and dedicated VRAM (`PDH` + `IDXGIAdapter3`).
    Gpu,
    /// Windows 11 NPU utilization (`PDH` + `D3DKMTEnumAdapters3`).
    Npu,
    /// Global media transport controls (`SMTC`).
    MediaSmtc,
    /// Loopback audio FFT spectrum (`WASAPI` + `rustfft`).
    AudioSpectrum,
    /// Optional read-only HWiNFO shared memory sensor feed.
    HwInfoOptional,
}

/// Typed measurement snapshot emitted by a [`SensorSource`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "topic", rename_all = "snake_case")]
pub enum SensorSample {
    /// CPU utilization snapshot (`0.0..=100.0` percent).
    Cpu {
        /// Aggregate CPU utilization percentage.
        total_percent: f32,
        /// Per-logical-core utilization percentages.
        per_core_percent: Vec<f32>,
    },
    /// RAM utilization snapshot in bytes.
    Ram {
        /// Used physical memory in bytes.
        used_bytes: u64,
        /// Total physical memory in bytes.
        total_bytes: u64,
    },
    /// Aggregate disk throughput in bytes per second.
    Disk {
        /// Read throughput in bytes/sec.
        read_bytes_per_sec: u64,
        /// Write throughput in bytes/sec.
        write_bytes_per_sec: u64,
    },
    /// Aggregate network throughput in bytes per second.
    Net {
        /// Download throughput in bytes/sec.
        rx_bytes_per_sec: u64,
        /// Upload throughput in bytes/sec.
        tx_bytes_per_sec: u64,
    },
    /// GPU utilization and dedicated VRAM snapshot.
    Gpu {
        /// Utilization percentage (`0.0..=100.0`).
        utilization_percent: f32,
        /// Dedicated VRAM currently in use, in bytes.
        vram_used_bytes: u64,
        /// Total dedicated VRAM budget, in bytes.
        vram_total_bytes: u64,
    },
    /// Windows 11 NPU utilization percentage (`0.0..=100.0`).
    Npu {
        /// Aggregate NPU utilization percentage.
        utilization_percent: f32,
    },
    /// Now-playing media metadata from Windows SMTC.
    MediaSmtc {
        /// Track title.
        title: String,
        /// Artist name.
        artist: String,
        /// Album name.
        album: String,
        /// Whether playback is currently active.
        is_playing: bool,
    },
    /// Normalized audio spectrum bins (`0.0..=1.0`) and silence sleep status.
    AudioSpectrum {
        /// Normalized frequency bin magnitudes (`0.0..=1.0`).
        bins: Vec<f32>,
        /// `true` when peak level stayed below `-70 dBFS` for > 1.5 s.
        sleeping: bool,
    },
    /// Optional read-only HWiNFO scalar sensor reading.
    HwInfoOptional {
        /// Sensor display label.
        label: String,
        /// Numeric reading value.
        value: f64,
        /// Measurement unit (e.g., `"C"`, `"RPM"`, `"W"`).
        unit: String,
    },
}

/// Hexagonal port implemented by each user-mode Data Bus sensor collector.
pub trait SensorSource: Send {
    /// Returns the topic published by this sensor collector.
    fn topic(&self) -> SensorTopic;

    /// Collects a fresh sample from the underlying OS or mock source.
    fn sample(&mut self) -> CoreResult<SensorSample>;

    /// Suspends or resumes background acquisition (e.g., during Fullscreen Auto-Pause).
    fn set_paused(&mut self, paused: bool);
}

// ---------------------------------------------------------------------------
// 5. HttpTransport
// ---------------------------------------------------------------------------

/// Default hard timeout for Host-Mediated HTTPS GET requests (10 seconds).
pub const DEFAULT_HTTP_TIMEOUT_MS: u64 = 10_000;

/// Default hard response body cap for Host-Mediated HTTPS GET requests (2 MiB).
pub const DEFAULT_MAX_HTTP_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// Strictly read-only `HTTPS GET` request passed to [`HttpTransport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpRequest {
    /// Target `https://` URL (validated by `ijad-net` before transport dispatch).
    pub url: String,
    /// Optional safe request headers (e.g., `If-None-Match`, `If-Modified-Since`, `Accept`).
    pub headers: Vec<(String, String)>,
    /// Request timeout in milliseconds.
    pub timeout_ms: u64,
    /// Hard upper bound on response body bytes.
    pub max_response_bytes: usize,
}

impl HttpRequest {
    /// Constructs a GET request with standard timeout (10 s) and 2 MiB body cap.
    #[must_use]
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            headers: Vec::new(),
            timeout_ms: DEFAULT_HTTP_TIMEOUT_MS,
            max_response_bytes: DEFAULT_MAX_HTTP_RESPONSE_BYTES,
        }
    }

    /// Appends a request header and returns `self`.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// Response returned by [`HttpTransport::get`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    /// HTTP status code (e.g., `200`, `304`, `404`).
    pub status_code: u16,
    /// Final URL after any redirects (re-validated against `allowed_domains` by `ijad-net`).
    pub final_url: String,
    /// Response headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Raw response body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Looks up the first response header matching `name` (ASCII case-insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Hexagonal port abstracting native Windows WinHTTP (`ijad-win32::WinHttpClient`)
/// behind a pure-Rust interface so `ijad-net` remains `#![forbid(unsafe_code)]`.
pub trait HttpTransport: Send + Sync {
    /// Executes a read-only `HTTPS GET` request.
    fn get(&self, request: &HttpRequest) -> CoreResult<HttpResponse>;
}

// ---------------------------------------------------------------------------
// 6. Clock
// ---------------------------------------------------------------------------

/// Hexagonal port abstracting UTC wall-clock and monotonic elapsed time for
/// deterministic tests across physics, rate limiting, calendars, and debounce.
pub trait Clock: Send + Sync {
    /// Returns the current UTC timestamp (`jiff::Timestamp`).
    fn now_utc(&self) -> Timestamp;

    /// Returns monotonically increasing elapsed time since an arbitrary origin.
    fn monotonic(&self) -> Duration;
}

/// Production [`Clock`] backed by the operating system clock.
#[derive(Debug)]
pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    /// Creates a new `SystemClock` anchored at the current `Instant`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now_utc(&self) -> Timestamp {
        Timestamp::now()
    }

    fn monotonic(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Deterministic, manually controllable [`Clock`] for unit and integration tests.
#[derive(Debug)]
pub struct FakeClock {
    state: Mutex<FakeClockState>,
}

#[derive(Debug, Clone, Copy)]
struct FakeClockState {
    utc: Timestamp,
    monotonic: Duration,
}

impl FakeClock {
    /// Creates a `FakeClock` starting at `start_utc` with `monotonic = 0`.
    #[must_use]
    pub fn new(start_utc: Timestamp) -> Self {
        Self {
            state: Mutex::new(FakeClockState {
                utc: start_utc,
                monotonic: Duration::ZERO,
            }),
        }
    }

    /// Creates a `FakeClock` anchored at Unix epoch (`1970-01-01T00:00:00Z`).
    #[must_use]
    pub fn unix_epoch() -> Self {
        Self::new(Timestamp::UNIX_EPOCH)
    }

    /// Advances both UTC wall time and monotonic time by `delta`.
    pub fn advance(&self, delta: Duration) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.monotonic = guard.monotonic.saturating_add(delta);
        if let Ok(signed) = jiff::SignedDuration::try_from(delta)
            && let Ok(next_utc) = guard.utc.checked_add(signed)
        {
            guard.utc = next_utc;
        }
    }

    /// Sets the UTC wall-clock timestamp directly without changing monotonic time.
    pub fn set_utc(&self, utc: Timestamp) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.utc = utc;
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> Timestamp {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.utc
    }

    fn monotonic(&self) -> Duration {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.monotonic
    }
}
