#![forbid(unsafe_code)]
//! `ItsJustADock` Core Runner — Layer 5 Composition Root (`P0-09`).
//!
//! Strictly `#![forbid(unsafe_code)]`: all audited Win32/COM/Direct2D `unsafe`
//! is isolated in Layer 4 (`ijad-win32`, `ijad-gfx`), keeping the Core Runner
//! orchestrator, Project Fluent `.ftl` (`en-US` & `id-ID`), tray menu model,
//! panic recovery registry, rolling logging, and `--debug-overlay` HUD builder
//! cleanly testable across Linux and Windows (`x64` & `ARM64`).
//!
//! ## Clean Architecture Modules
//!
//! - [`bootstrap`] — CLI parser, Portable/Standard directory resolution,
//!   `tracing` + `tracing-appender` rolling logs (5 files), and LIFO panic
//!   cleanup registry.
//! - [`i18n`] — Project Fluent `.ftl` loader (`en-US` & `id-ID` strict parity).
//! - [`tray`] — Localized System Tray menu builder and `TrayAction` routing.
//! - [`overlay`] — `--debug-overlay` Taffy wireframe + telemetry HUD scene &
//!   AccessKit tree (plus lazy Windows `ComposedOverlayWindow` host).
//! - [`runtime`] — Lazy `Option<Box<dyn ModuleRuntime>>` orchestrator, 60 Hz
//!   ephemeral `PreviewPatch`, and SDDL Named Pipe MTA -> STA wake bridge.
//! - [`runner`] — Windows 11 STA `GetMessageW` composition entrypoint (`0.0%` idle CPU).

pub mod bootstrap;
pub mod i18n;
pub mod overlay;
pub mod runner;
pub mod runtime;
pub mod tray;

/// Semantic version of the `ItsJustADock` Core Runner binary.
pub const CORE_RUNNER_VERSION: &str = env!("CARGO_PKG_VERSION");
