//! `PerMonitorV2` DPI awareness and `QueryDisplayConfig` physical monitor EDID
//! topology resolution.

pub mod dpi;
pub mod edid;

pub use dpi::DpiBootstrapStatus;
#[cfg(windows)]
pub use dpi::{dpi_for_monitor, dpi_for_system, dpi_for_window, enable_per_monitor_v2_dpi};
pub use edid::{
    DisplayTopologySnapshot, EdidTargetRecord, GdiMonitorRecord, merge_monitor_snapshots,
};
#[cfg(windows)]
pub use edid::{current_topology_snapshot, enumerate_monitors, query_edid_targets};
