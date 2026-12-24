//! Hexagonal port implemented by each user-mode Shared Data Bus sensor collector.

use serde::{Deserialize, Serialize};

use crate::domain::error::CoreResult;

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
