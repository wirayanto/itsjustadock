//! Physical monitor EDID topology resolver (`QueryDisplayConfig` +
//! `EnumDisplayMonitors` + `GetDpiForMonitor`, `docs/TECHNICAL_DESIGN.md` §5.3).
//!
//! Correlates volatile GDI display device names (`\\.\DISPLAY1`) against stable
//! EDID-backed `DISPLAYCONFIG_TARGET_DEVICE_NAME.monitorDevicePath` identifiers
//! so multi-monitor Dock/Zone/Widget layouts survive docking, undocking, and
//! sleep/wake cycles.

use ijad_core::{DpiScale, MonitorInfo, MonitorKey, RectPx, TopologyFingerprint};

/// Raw GDI monitor record captured from `EnumDisplayMonitors` + `GetMonitorInfoW`
/// + `GetDpiForMonitor` prior to EDID correlation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GdiMonitorRecord {
    /// Volatile GDI device name (e.g., `\\.\DISPLAY1`).
    pub gdi_device_name: String,
    /// Whether `MONITORINFOF_PRIMARY` is set.
    pub is_primary: bool,
    /// Full physical monitor rectangle in virtual-screen pixels.
    pub bounds_px: RectPx,
    /// Work-area rectangle excluding Taskbar and AppBars, in physical pixels.
    pub work_area_px: RectPx,
    /// Effective `PerMonitorV2` DPI scale.
    pub dpi: DpiScale,
}

/// Hardware EDID metadata record resolved from `QueryDisplayConfig`
/// (`DISPLAYCONFIG_SOURCE_DEVICE_NAME` joined with `DISPLAYCONFIG_TARGET_DEVICE_NAME`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdidTargetRecord {
    /// GDI source device name matching `MONITORINFOEXW.szDevice` (e.g., `\\.\DISPLAY1`).
    pub view_gdi_device_name: String,
    /// Stable hardware device interface path (`monitorDevicePath`).
    pub monitor_device_path: String,
    /// Human-readable EDID monitor model name (`monitorFriendlyDeviceName`).
    pub friendly_name: String,
}

/// Complete physical monitor inventory and its deterministic BLAKE3 topology
/// fingerprint (`topo_<16-hex>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTopologySnapshot {
    /// Active physical monitors sorted deterministically (primary first).
    pub monitors: Vec<MonitorInfo>,
    /// Order-independent BLAKE3 topology fingerprint for `machines/<id>.toml`.
    pub fingerprint: TopologyFingerprint,
}

impl DisplayTopologySnapshot {
    /// Constructs a snapshot and computes its deterministic [`TopologyFingerprint`].
    #[must_use]
    pub fn from_monitors(monitors: Vec<MonitorInfo>) -> Self {
        let fingerprint = TopologyFingerprint::from_monitors(&monitors);
        Self {
            monitors,
            fingerprint,
        }
    }
}

/// Correlates GDI monitor rectangles/DPI with `QueryDisplayConfig` EDID hardware
/// paths into deterministic [`MonitorInfo`] records.
///
/// Behavior:
/// - Matches `GdiMonitorRecord::gdi_device_name` case-insensitively against
///   `EdidTargetRecord::view_gdi_device_name`.
/// - Prefers the non-empty EDID `monitor_device_path` as [`MonitorKey`].
/// - Falls back deterministically to `GDI:<device_name>` (or `VIRTUAL:<index>`)
///   when running on virtual/headless display adapters (such as Windows CI VM
///   runners) that do not expose physical EDID paths.
/// - Sorts output deterministically: primary monitor first, then left-to-right,
///   top-to-bottom, and finally by [`MonitorKey`].
#[must_use]
pub fn merge_monitor_snapshots(
    gdi_monitors: &[GdiMonitorRecord],
    edid_targets: &[EdidTargetRecord],
) -> Vec<MonitorInfo> {
    let mut resolved = Vec::with_capacity(gdi_monitors.len());

    for (index, gdi) in gdi_monitors.iter().enumerate() {
        let matched = edid_targets.iter().find(|target| {
            !gdi.gdi_device_name.is_empty()
                && target
                    .view_gdi_device_name
                    .eq_ignore_ascii_case(gdi.gdi_device_name.trim())
        });

        let raw_key = matched
            .map(|t| t.monitor_device_path.trim())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| fallback_monitor_key(&gdi.gdi_device_name, index));

        let Ok(key) =
            MonitorKey::new(&raw_key).or_else(|_| MonitorKey::new(format!("VIRTUAL:{index}")))
        else {
            continue;
        };

        let friendly_name = matched
            .map(|t| t.friendly_name.trim())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| fallback_friendly_name(&gdi.gdi_device_name, index));

        resolved.push(MonitorInfo {
            key,
            friendly_name,
            is_primary: gdi.is_primary,
            bounds_px: gdi.bounds_px,
            work_area_px: gdi.work_area_px,
            dpi: gdi.dpi,
        });
    }

    resolved.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.bounds_px.left.cmp(&b.bounds_px.left))
            .then_with(|| a.bounds_px.top.cmp(&b.bounds_px.top))
            .then_with(|| a.key.cmp(&b.key))
    });

    resolved
}

fn fallback_monitor_key(gdi_device_name: &str, index: usize) -> String {
    let trimmed = gdi_device_name.trim();
    if trimmed.is_empty() {
        format!("VIRTUAL:{index}")
    } else {
        format!("GDI:{trimmed}")
    }
}

fn fallback_friendly_name(gdi_device_name: &str, index: usize) -> String {
    let trimmed = gdi_device_name.trim();
    if let Some(num) = trimmed
        .strip_prefix(r"\\.\DISPLAY")
        .or_else(|| trimmed.strip_prefix(r"\\.\display"))
        .filter(|s| !s.is_empty())
    {
        format!("Display {num}")
    } else if !trimmed.is_empty() {
        trimmed.to_owned()
    } else {
        format!("Display {}", index + 1)
    }
}

#[cfg(windows)]
mod win {
    use core::mem::size_of;
    use core::ptr::{null, null_mut};

    use ijad_core::{DpiScale, MonitorInfo, RectPx};

    use crate::bindings::{
        BOOL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
        DisplayConfigGetDeviceInfo, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, EnumDisplayMonitors,
        GetDisplayConfigBufferSizes, GetMonitorInfoW, HDC, HMONITOR, LPARAM, LPRECT,
        MONITORINFOEXW, MONITORINFOF_PRIMARY, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use crate::display::dpi::{dpi_for_monitor, dpi_for_system};
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::catch_ffi_panic;
    use crate::wide::from_wide_null_terminated;

    use super::{
        DisplayTopologySnapshot, EdidTargetRecord, GdiMonitorRecord, merge_monitor_snapshots,
    };

    /// Maximum retry attempts when display configuration changes between
    /// `GetDisplayConfigBufferSizes` and `QueryDisplayConfig`.
    const MAX_DISPLAY_CONFIG_RETRIES: usize = 4;

    /// Queries all active physical monitors using `QueryDisplayConfig` (EDID) +
    /// `EnumDisplayMonitors` + `GetMonitorInfoW` + `GetDpiForMonitor`.
    pub fn enumerate_monitors() -> Win32Result<Vec<MonitorInfo>> {
        let gdi_monitors = enumerate_gdi_monitors()?;
        // Virtual/headless displays (e.g., Hyper-V/RDP CI runners) may fail
        // `QueryDisplayConfig` or return zero EDID paths; fall back gracefully
        // to deterministic GDI keys rather than failing enumeration.
        let edid_targets = query_edid_targets().unwrap_or_default();
        Ok(merge_monitor_snapshots(&gdi_monitors, &edid_targets))
    }

    /// Queries active physical monitors and computes their deterministic BLAKE3
    /// [`DisplayTopologySnapshot`].
    pub fn current_topology_snapshot() -> Win32Result<DisplayTopologySnapshot> {
        let monitors = enumerate_monitors()?;
        Ok(DisplayTopologySnapshot::from_monitors(monitors))
    }

    /// Queries active `QueryDisplayConfig` paths and extracts each source GDI
    /// device name along with its EDID `monitorDevicePath` and friendly name.
    pub fn query_edid_targets() -> Win32Result<Vec<EdidTargetRecord>> {
        let flags = QDC_ONLY_ACTIVE_PATHS as u32;
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();

        for _ in 0..MAX_DISPLAY_CONFIG_RETRIES {
            let mut path_count: u32 = 0;
            let mut mode_count: u32 = 0;

            // SAFETY: `path_count` and `mode_count` are valid writable pointers.
            let size_rc =
                unsafe { GetDisplayConfigBufferSizes(flags, &mut path_count, &mut mode_count) };
            if size_rc != ERROR_SUCCESS {
                return Err(Win32Error::from_win32_code(
                    "GetDisplayConfigBufferSizes",
                    size_rc as u32,
                ));
            }
            if path_count == 0 {
                return Ok(Vec::new());
            }

            paths.resize(path_count as usize, DISPLAYCONFIG_PATH_INFO::default());
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];

            // SAFETY: `paths` and `modes` match `path_count` and `mode_count`;
            // `currenttopologyid` is null as required for `QDC_ONLY_ACTIVE_PATHS`.
            let query_rc = unsafe {
                QueryDisplayConfig(
                    flags,
                    &mut path_count,
                    paths.as_mut_ptr(),
                    &mut mode_count,
                    modes.as_mut_ptr(),
                    null_mut(),
                )
            };

            if query_rc == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            if query_rc != ERROR_SUCCESS {
                return Err(Win32Error::from_win32_code(
                    "QueryDisplayConfig",
                    query_rc as u32,
                ));
            }

            paths.truncate(path_count as usize);
            break;
        }

        let mut records = Vec::with_capacity(paths.len());
        for path in &paths {
            let mut source_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..DISPLAYCONFIG_SOURCE_DEVICE_NAME::default()
            };

            // SAFETY: `source_name` starts with `DISPLAYCONFIG_DEVICE_INFO_HEADER`
            // initialized with exact struct size and type.
            let src_rc = unsafe { DisplayConfigGetDeviceInfo(&mut source_name.header) };
            if src_rc != ERROR_SUCCESS {
                continue;
            }

            let mut target_name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                ..DISPLAYCONFIG_TARGET_DEVICE_NAME::default()
            };

            // SAFETY: `target_name` starts with `DISPLAYCONFIG_DEVICE_INFO_HEADER`
            // initialized with exact struct size and type.
            let tgt_rc = unsafe { DisplayConfigGetDeviceInfo(&mut target_name.header) };
            if tgt_rc != ERROR_SUCCESS {
                continue;
            }

            records.push(EdidTargetRecord {
                view_gdi_device_name: from_wide_null_terminated(&source_name.viewGdiDeviceName),
                monitor_device_path: from_wide_null_terminated(&target_name.monitorDevicePath),
                friendly_name: from_wide_null_terminated(&target_name.monitorFriendlyDeviceName),
            });
        }

        Ok(records)
    }

    fn enumerate_gdi_monitors() -> Win32Result<Vec<GdiMonitorRecord>> {
        let mut collected: Vec<GdiMonitorRecord> = Vec::new();
        let lparam = core::ptr::from_mut(&mut collected) as LPARAM;

        // SAFETY: `monitor_enum_proc` receives `lparam` pointing to `collected`,
        // which outlives the synchronous `EnumDisplayMonitors` call, and catches
        // all panics inside the callback boundary.
        let ok =
            unsafe { EnumDisplayMonitors(null_mut(), null(), Some(monitor_enum_proc), lparam) };
        if ok == 0 {
            return Err(Win32Error::last_os_error("EnumDisplayMonitors"));
        }

        Ok(collected)
    }

    unsafe extern "system" fn monitor_enum_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _clip: LPRECT,
        lparam: LPARAM,
    ) -> BOOL {
        catch_ffi_panic(0, || {
            let out_ptr = lparam as *mut Vec<GdiMonitorRecord>;
            if out_ptr.is_null() {
                return 0;
            }

            let mut info = MONITORINFOEXW::default();
            info.base.cbSize = size_of::<MONITORINFOEXW>() as u32;

            // SAFETY: `MONITORINFOEXW` is `#[repr(C)]` with `base: MONITORINFO`
            // as its first field and `cbSize = size_of::<MONITORINFOEXW>()`,
            // matching Win32's `GetMonitorInfoW` polymorphism contract.
            let got = unsafe { GetMonitorInfoW(hmonitor, &mut info.base) };
            if got == 0 {
                return 1;
            }

            // SAFETY: `hmonitor` was provided by an active `EnumDisplayMonitors` callback.
            let dpi: DpiScale =
                unsafe { dpi_for_monitor(hmonitor) }.unwrap_or_else(|_| dpi_for_system());

            let record = GdiMonitorRecord {
                gdi_device_name: from_wide_null_terminated(&info.szDevice),
                is_primary: (info.base.dwFlags & (MONITORINFOF_PRIMARY as u32)) != 0,
                bounds_px: RectPx::new(
                    info.base.rcMonitor.left,
                    info.base.rcMonitor.top,
                    info.base.rcMonitor.right,
                    info.base.rcMonitor.bottom,
                ),
                work_area_px: RectPx::new(
                    info.base.rcWork.left,
                    info.base.rcWork.top,
                    info.base.rcWork.right,
                    info.base.rcWork.bottom,
                ),
                dpi,
            };

            // SAFETY: `out_ptr` points to the stack-local `Vec<GdiMonitorRecord>`
            // in `enumerate_gdi_monitors` for the synchronous duration of this callback.
            unsafe {
                (*out_ptr).push(record);
            }
            1
        })
    }
}

#[cfg(windows)]
pub use win::{current_topology_snapshot, enumerate_monitors, query_edid_targets};
