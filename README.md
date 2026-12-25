# ItsJustADock

**Native Rust Windows 11 desktop utility combining a multi-monitor Dock, out-of-process Desktop Zones, sandboxed Luau Widgets, and 4 Multi-HIG Flavours — zero DLL injection, zero telemetry.**

[![CI](https://github.com/wirayanto/itsjustadock/actions/workflows/ci.yml/badge.svg)](https://github.com/wirayanto/itsjustadock/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20(x64%20%7C%20ARM64)-0078D4)](docs/PRD.md)
[![Rust](https://img.shields.io/badge/rust-1.100.1%2B%20(Edition%202024)-DEA584)](Cargo.toml)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](LICENSE)
[![Status](https://img.shields.io/badge/status-Phase%200%20%C2%B7%20Pre--Alpha-orange)](docs/PROGRESS.md)

[Why ItsJustADock?](#why-itsjustadock-exists) ·
[Core Modules](#core-modules-v10-scope) ·
[Desktop Flavours](#4-multi-hig-desktop-flavours) ·
[Performance & Safety](#performance-budget--safety-guarantees) ·
[Roadmap](#development-status--roadmap) ·
[Architecture](#architecture--tech-stack) ·
[Building](#building--testing) ·
[Documentation](#documentation-index) ·
[Feedback & Support](#bug-reports-feature-requests--diagnostics)

> [!NOTE]
> **Active Pre-Alpha Development:** ItsJustADock is currently in **Phase 0 (`6 / 9` tickets complete; `6 / 54` toward `v1.0.0`)**. Core pure-logic and Win32 foundation crates are implemented and verified under dual-arch (`x64` & `ARM64`) Windows CI, while the full runnable Dock, Zones, Widgets, and WinUI 3 Settings releases are being built sequentially. Track live progress in [`docs/PROGRESS.md`](docs/PROGRESS.md).

---

## Why ItsJustADock Exists

Customizing the Windows 11 desktop today forces painful compromises. If you want a responsive dock, organized desktop file groups, and useful desktop widgets, you usually have to stitch together three or four unrelated tools — each bringing its own trade-offs in system stability, memory usage, anti-cheat safety, or privacy.

**ItsJustADock** was created to solve those root engineering problems in one cohesive, open-source native Windows 11 utility inspired by the modular discipline of **Microsoft PowerToys**:

| The Problem Today | How ItsJustADock Solves It |
| :--- | :--- |
| **Fragile shell injection & anti-cheat conflicts.** Many Windows customization tools inject DLLs into `explorer.exe`, install global `WH_MOUSE_LL` / `WH_KEYBOARD_LL` hooks, rely on `WorkerW` `SetParent` hacks broken by Windows 11 `24H2+`, or ship Ring-0 kernel drivers (`WinRing0`) that trigger Vanguard, EAC, or BattlEye. | **100% out-of-process using public Windows 11 APIs.** Zero DLL injection, zero low-level global hooks, zero Ring-0 kernel drivers, `Win + D` resilience, and **< 200 ms per-monitor fullscreen auto-pause** when games or fullscreen videos launch. |
| **Browser-runtime bloat & fragmented UX.** Stacking Electron/WebView2 docks, legacy desktop-icon organizers, and widget engines eats gigabytes of RAM, hurts frame pacing, and leaves mismatched visual styles across your desktop. | **One native Rust + DirectComposition + Direct2D + DirectWrite + Taffy core.** Disabled modules allocate **~0 MB RAM**, zero threads, and zero GPU surfaces; the native WinUI 3 Settings window runs in an isolated process and drops to **0 MB RAM** on close. |
| **Multi-monitor, mixed-DPI & OneDrive headaches.** Mixed-DPI monitors (e.g., 4K + 1080p) blur legacy tools, undocking a laptop scrambles layouts, Virtual Desktops are ignored, and desktop organizers accidentally trigger gigabytes of OneDrive cloud downloads for thumbnails. | **Hardware-aware by design.** Independent per-monitor Docks (`[[docks]]`) anchored to stable physical monitor **EDIDs**, crisp `PerMonitorV2` icons up to `256×256`, **Per-Virtual-Desktop pinning**, reversible Explorer icon hiding, and strict **0-byte OneDrive cloud anti-hydration**. |
| **Opaque configs, unsafe scripts & privacy erosion.** Proprietary binary settings break Git/dotfiles workflows, legacy `.ini` widget scripting is fragile and unsandboxed, and many "free" utilities bundle ads, accounts, telemetry, or forced news feeds. | **Transparent, sandboxed, and zero-telemetry.** Comment-preserving **TOML** configs (`toml_edit`) with Cloud/Git sync, a **5-layer sandboxed Luau** scripting runtime with `.d.luau` typings, opt-in domain-allowlisted **Host-Mediated HTTPS**, and **0 outbound packets** when offline modules are used. |
| **Theme inconsistency & proprietary lock-in.** Achieving cohesive modern acrylic, refined translucent glass, calm matte cards, or floating high-density panels usually requires risky OS patchers or paid subscriptions. | **4 trademark-safe Multi-HIG Desktop Flavours** (`Fluent`, `Glass`, `Adwaita`, `Breeze`) that harmonize Docks, Zones, and Widgets live in **< 100 ms**, with Mix & Match overrides, WCAG AA (`≥ 4.5:1`) contrast checks, and declarative `.ijadflavour` packs. |

### Who It Is Built For

- **PC Gamers & Anti-Cheat Users:** A clean desktop launcher and system widgets that auto-pause in **< 200 ms** on borderless/exclusive fullscreen with zero kernel drivers or global hook footprint.
- **Multi-Monitor Creators & Knowledge Workers:** Independent Docks per display, **Folder Portals** and **Per-Virtual-Desktop Zones** for active projects, and layouts that survive laptop docking/undocking.
- **Developers & Power Users:** Human-readable, comment-preserving **TOML** configs with hot-reload, **Git / Cloud Folder** profile sync, typed **Luau** custom widgets, and clean **Winget** / portable installs.
- **Minimalist Desktop Enthusiasts:** One-click polished presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`) with Dark, Light, and High-Contrast support out of the box — no code or subscriptions required.

### Explicit Non-Goals

ItsJustADock deliberately will **not**:
1. Inject DLLs into `explorer.exe` or patch Windows Taskbar / Start Menu binaries.
2. Install Ring-0 kernel hardware drivers for sensor polling.
3. Embed Chromium, Electron, or WebView2 runtimes for desktop surfaces.
4. Collect telemetry, analytics, crash auto-uploads, or require user accounts.
5. Bundle third-party OS trademarks or copyrighted fonts/icon sets.

---

## Core Modules (`v1.0` Scope)

Every module runs inside the shared tray-resident Core Runner with an independent lazy lifecycle — turn off any module without restarting and reclaim its RAM, threads, and GPU surfaces immediately.

### 1. Multi-Monitor Independent Docks (`[[docks]]`)
- Run multiple independent Docks across any combination of monitors (bound by physical monitor **EDID**, `"primary"`, or `"follow_cursor"`), live-mirrored or customized per screen on any of the 4 edges (`Top`, `Bottom`, `Left`, `Right`).
- **60–144 FPS** parabolic/cosine magnification and spring physics inside a pre-padded headroom HWND (`HTTRANSPARENT` pass-through outside active visuals), dropping to `0%` CPU/GPU when settled.
- Universal Windows 11 app support: `.exe`, `.lnk`, folders, documents, and **Microsoft Store / MSIX** apps (`FOLDERID_AppsFolder` + `IApplicationActivationManager` with `unplated` icons up to `256×256`).
- Event-driven 3-tier **Running Indicators** (cloaked Virtual Desktop aware), **2 px Edge Trigger HWND** Intellihide/AppBar modes (zero `WH_MOUSE_LL`), **Drop-to-Open**, **Folder Stacks** popups, Broken-Link recovery, and pure-Rust (`#![forbid(unsafe_code)]`) **Jump Lists** (`cfb`).

### 2. Out-of-Process Desktop Zones & Folder Portals
- Safe, **reversible Explorer desktop icon hiding** (or **Folder Portals Only** mode), automatically restored on disable, graceful exit, unhandled panic, or uninstall — without restarting `explorer.exe`.
- Unified Desktop + Public Desktop (OneDrive Known Folder Move aware) plus unlimited **Folder Portals** mirroring any directory with viewport virtualization.
- **Zero OneDrive cloud hydration:** inspects `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `RECALL_ON_OPEN`, and `OFFLINE` before thumbnail requests and forces `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` on online-only files.
- **Roll-Up** title-bar folding, **Magnetic Snap** alignment, **Quick-Hide**, `Win + D` immunity on Windows 11 `24H2+`, **Per-Virtual-Desktop pinning** (`IVirtualDesktopManager`), `globset` **Auto-Routing Rules** with Manual Override + Catch-All Zone, and full native Shell interactivity (`IFileOperation` with Recycle Bin & `Ctrl+Z` undo, `IContextMenu3`, OLE Drag-and-Drop, `F2` rename, Shell clipboard).

### 3. Widgets Engine, Shared Data Bus & Sandboxed Luau
- Centralized reference-counted **Shared Data Bus** publishing user-mode CPU, RAM, Disk, Network, GPU, NPU, Windows SMTC media state, WASAPI Loopback + `rustfft` audio spectrum (`-70 dBFS` automatic silence sleep), and optional read-only HWiNFO Shared Memory.
- **8 Built-in Widgets** (all adapting live to the active Flavour and supporting Per-Virtual-Desktop pinning & click-through lock):
  1. **Clock & Date** — digital, minimal, and world clock styles with tabular numerals (`tnum`).
  2. **Calendar & Local Holidays** — bundled offline regional holiday presets (including Indonesia *Hari Libur Nasional & Cuti Bersama* and global regions), local `.ics` import, and optional online `.ics` URL subscriptions.
  3. **News Feed (RSS / Atom)** — clean, ad-free, opt-in reader with curated regional/tech starter presets and arbitrary custom RSS 2.0 / Atom URLs.
  4. **System Monitor** — CPU, RAM, GPU, NPU, Disk I/O, and Network meters/sparklines.
  5. **Media Controls** — event-driven Windows SMTC card (Spotify, browsers, VLC, and any SMTC player) with album art and scrub bar.
  6. **Audio Visualizer** — real-time WASAPI + `rustfft` bar/wave/radial spectrum with zero-CPU silence sleep.
  7. **Weather (Opt-In)** — privacy-friendly Open-Meteo forecast using manual city/coordinates (no silent GPS tracking).
  8. **Quick Notes** — offline Markdown sticky note with atomic local saves.
- **5-Layer Sandboxed Luau Scripting (`mlua`):** Safe stdlib, `sandbox(true)`, 4–8 MB memory cap, 5 ms `set_interrupt` watchdog, Hybrid Declarative Taffy + Safe Direct2D Canvas API, `.d.luau` typings, per-widget error boundary cards, and opt-in domain-allowlisted **Host-Mediated HTTPS** (`WinHTTP`).

### 4. Isolated Settings UI & Native Explorer Integration
- **Isolated Native WinUI 3 Settings (`itsjustadock-settings.exe`):** Built with `windows-reactor` + native Windows 11 Mica, 4-Flavour Gallery, and 60 Hz live `PreviewPatch` IPC — exits cleanly to **0 MB RAM** when closed.
- **Windows 11 Context Menu (`ijad_shell_ext.dll`):** Ultra-thin pure-Rust `IExplorerCommand` COM proxy (`< 300 KB`, zero Direct2D/Luau/WinUI imports) adding *"Pin to Dock"* and *"Create Folder Portal"* directly to File Explorer's modern top-level menu over SDDL-locked Named Pipe IPC.
- **Cloud Folder & Git Dotfiles Sync:** Portable TOML configs separated from machine-specific monitor EDIDs (`machines/<id>.toml`), `.ijadprofile` export/import, and Portable Mode (`portable.flag`).

---

## 4 Multi-HIG Desktop Flavours

Switch the entire ecosystem — Docks, Zones, built-in Widgets, and Luau widgets — live in **< 100 ms** with zero restarts, mix-and-match individual traits, or import declarative community `.ijadflavour` packs (TOML + SIL OFL fonts + Direct2D SVGs, zero executable code):

| Flavour | Visual Character | Surface & Corners | Typography & Icons | Signature Trait |
| :--- | :--- | :--- | :--- | :--- |
| **`Fluent`** *(Default)* | Windows 11 Fluent 2 clarity | `30 DIP` Acrylic blur + luminosity + top-lit stroke; `4 / 8 / 12 DIP` corners | `Segoe UI Variable` · Fluent System Icons (MIT) | Elongated accent pill indicators & exponential decelerate motion |
| **`Glass`** | Layered translucent glass | `28 DIP` blur + `1.35×` saturation + diagonal specular rim; **G2 Squircle** corners | `Inter Variable` (OFL) · Lucide Icons (ISC) | Parabolic magnification + spring bounce & floating pill tooltips |
| **`Adwaita`** | Calm high-legibility matte cards | High-contrast matte/frosted (`0 DIP` blur default); `6 / 12 / 18 DIP` corners | `Inter Variable` (OFL) · Lucide Icons (ISC) | Critically damped spring motion & serene minimal chrome |
| **`Breeze`** | High-density precision panels | `14 DIP` frosted blur + crisp `1 px` outline; `5 / 8 / 10 DIP` corners | `Noto Sans Variable` (OFL) · Lucide Icons (ISC) | **Floating Panel + Auto De-Float** flush to screen edge on maximized windows |

Every built-in Flavour supports **Dark**, **Light**, and automatic OS **High-Contrast** modes, respects OS **Reduced Motion**, **Transparency OFF**, and **Battery Saver**, and is verified in CI against **WCAG AA (`≥ 4.5:1`)** contrast thresholds.

---

## Performance Budget & Safety Guarantees

### Target Performance Budget

| Scenario | Private Working Set RAM | CPU Usage | Latency / Responsiveness |
| :--- | :--- | :--- | :--- |
| **Core Runner only** (all modules OFF) | **≤ 8 MB** | **0.0% idle** | Cold start `< 150 ms` |
| **Disabled module delta** | **~0 MB** | **0.0%** | `0` threads, `0` GPU surfaces |
| **Single Dock active** (15–20 icons) | **≤ 20 MB** (`+≤ 8 MB` / extra Dock) | **0.0% idle** / `< 2%` @ 144 Hz | Input-to-frame `< 8 ms` |
| **Desktop Zones active** (4 zones, 100 files) | **≤ 30 MB** | **0.0% idle** | File-change reflect `< 100 ms` |
| **Widgets active** (built-in suite + 2 Luau) | **≤ 40 MB** | **`< 1.5%` avg** | Fullscreen auto-pause **`< 200 ms`** |
| **Settings UI** (separate process) | **0 MB when closed** | **0.0% when closed** | Launch `< 300 ms`; Flavour swap `< 100 ms` |

### Non-Negotiable Engineering Invariants

- **Memory Safety by Layer:** All domain, theme, config, IPC, network-policy, Dock, Zones, and Widgets crates enforce `#![forbid(unsafe_code)]`; Win32/COM/Direct2D `unsafe` is strictly isolated in Layer 4 adapters with RAII `Drop`/`DropGuard` wrappers and mandatory `// SAFETY:` contracts.
- **Process & IPC Isolation:** Named Pipes are locked to the active user's SID via SDDL (`\\.\pipe\itsjustadock-<sid>-v1`); external window inspection uses minimal `PROCESS_QUERY_LIMITED_INFORMATION`.
- **Zero-Telemetry Boundary:** No analytics SDKs, no crash auto-uploads, no accounts. Store builds (`--features store-build`) compile out update checks completely.
- **Accessibility & Localization:** `accesskit` UI Automation trees on Direct2D surfaces and native Project Fluent (`.ftl`) localization shipping **`en-US`** and **`id-ID`** at `v1.0` with zero hardcoded strings.

---

## Development Status & Roadmap

ItsJustADock is built in **6 vertical slices** with incremental public pre-releases, tracked live in [`docs/PROGRESS.md`](docs/PROGRESS.md) and [GitHub Milestones](https://github.com/wirayanto/itsjustadock/milestones):

| Phase | Milestone | Target Tag | Progress | Focus |
| :--- | :--- | :---: | :---: | :--- |
| **Phase 0** | [Milestone #1](https://github.com/wirayanto/itsjustadock/milestone/1) | `v0.1.0-alpha` | **6 / 9** (`IN_PROGRESS`) | Workspace, dual-arch Windows CI, `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-win32`, `ijad-gfx` (WARP), Core Runner |
| **Phase 1** | [Milestone #2](https://github.com/wirayanto/itsjustadock/milestone/2) | `v0.2.0-alpha` | `0 / 10` | Multi-Monitor Independent Dock MVP, Store/MSIX apps, Folder Stacks, pure-Rust Jump Lists |
| **Phase 2** | [Milestone #3](https://github.com/wirayanto/itsjustadock/milestone/3) | `v0.3.0-alpha` | `0 / 9` | Out-of-Process Desktop Zones, Folder Portals, OneDrive anti-hydration, `Win + D` immunity, `IFileOperation` |
| **Phase 3** | [Milestone #4](https://github.com/wirayanto/itsjustadock/milestone/4) | `v0.4.0-beta` | `0 / 10` | Shared Data Bus, Host-Mediated HTTPS, 8 Built-in Widgets, 5-layer Sandboxed Luau Engine |
| **Phase 4** | [Milestone #5](https://github.com/wirayanto/itsjustadock/milestone/5) | `v0.9.0-rc` | `0 / 9` | 4 Multi-HIG Flavours full polish, `.ijadflavour` packs, WinUI 3 Settings UI, Cloud/Git Sync, Onboarding |
| **Phase 5** | [Milestone #6](https://github.com/wirayanto/itsjustadock/milestone/6) | `v1.0.0 GA` | `0 / 7` | `IExplorerCommand` Shell Extension, MSIX (Microsoft Store) + Win32/Winget/Portable packaging, QA & Launch |

---

## Architecture & Tech Stack

The Cargo workspace enforces a strict **5-Layer Clean & Hexagonal Architecture** (12 crates + 2 binaries) where dependencies point strictly inward and are automatically audited by [`scripts/check-architecture.py`](scripts/check-architecture.py):

```text
Layer 5 · Composition Roots      apps/itsjustadock  ·  apps/itsjustadock-settings (isolated WinUI 3)
Layer 4 · OS & GFX Adapters      ijad-win32  ·  ijad-gfx  ·  ijad-databus  ·  ijad-shell-ext (Audited unsafe + RAII)
Layer 3 · Feature Use-Cases      ijad-dock   ·  ijad-zones ·  ijad-widgets          (#![forbid(unsafe_code)])
Layer 2 · Application Services   ijad-flavour · ijad-config · ijad-ipc · ijad-net   (#![forbid(unsafe_code)])
Layer 1 · Domain & Ports         ijad-core                                          (#![forbid(unsafe_code)])
```

**Core Technology Baseline:**
- **Language & Build:** Rust `1.100.1+` (Edition 2024), dual-arch `x86_64-pc-windows-msvc` & `aarch64-pc-windows-msvc`, Cargo `min-publish-age` cooldown, `cargo-deny` (`MPL-2.0` compliance).
- **Windows & Graphics:** Focused `windows-rs 0.101` crates + `windows-bindgen`, DirectComposition (`DWMWA_USE_HOSTBACKDROPBRUSH` + `HostBackdropBrush`), Direct2D + DirectWrite (`GRAYSCALE` AA), `taffy` flexbox/grid layout, `accesskit_windows`, `windows-reactor` (Settings UI only), native `WinHTTP`.
- **Config, Scripting & Data:** `toml` + `toml_edit`, `notify`, `mlua` (Luau), `globset`, `rustfft`, `cfb`, `feed-rs`, `icalendar`, `jiff`, `blake3`, `tracing`, Project Fluent (`.ftl`).

See [`ARCHITECTURE.md`](ARCHITECTURE.md) and [`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md) for the full dependency graph, STA/MTA concurrency model, and IPC protocol specification.

---

## Building & Testing

### Prerequisites (Windows 11)
- **OS:** Windows 11 (`22H2` / `24H2+`, `x64` or `ARM64`)
- **Toolchain:** Rust `1.100.1+` (`x86_64-pc-windows-msvc` or `aarch64-pc-windows-msvc`) with `rustfmt` and `clippy`
- **Audit tools:** [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and Python 3 (for architecture boundary validation)

### Verification Gates

All pull requests are gated natively on both **`windows-latest` (`x64`)** and **`windows-11-arm` (`ARM64`)**:

```powershell
# 1. Architecture boundaries & locale parity check
python scripts/check-architecture.py

# 2. Formatting (Rust Edition 2024)
cargo fmt --all -- --check

# 3. Strict linting (zero warnings, no runtime unwrap/expect)
cargo clippy --workspace --all-targets --locked -- -D warnings

# 4. Full workspace test suite
cargo test --workspace --locked

# 5. License (MPL-2.0) & RustSec advisory audit
cargo deny check
```

> [!TIP]
> **Developing on Linux?** Pure-logic crates (`ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`) compile and pass deterministic unit tests natively on non-Windows hosts via `cargo test -p <crate>`. Windows-native adapters, Direct2D WARP golden tests, Named Pipe IPC, and WinUI 3 UI are verified on native Windows 11 and GitHub Actions (`x64` & `ARM64`).

---

## Documentation Index

| Document | Purpose |
| :--- | :--- |
| [`docs/PRD.md`](docs/PRD.md) | Full `v1.0` product requirements, personas, acceptance criteria, and performance budgets |
| [`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md) | System topology, crate graph, STA/MTA threading, TOML schemas, IPC v1, and security boundaries |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | 5-layer Clean & Hexagonal Architecture boundaries, folder conventions, and validation workflow |
| [`docs/BUILD_PLAN.md`](docs/BUILD_PLAN.md) | Phased vertical-slice milestones (`Phase 0` → `Phase 5`) and Definitions of Done |
| [`docs/PROGRESS.md`](docs/PROGRESS.md) | Live ticket tracker synchronized with GitHub Milestones and Issues |
| [`docs/RESEARCH.md`](docs/RESEARCH.md) | 120 verified technical decisions and disqualified Windows anti-patterns |
| [`docs/adr/README.md`](docs/adr/README.md) | Architecture Decision Records (ADRs) |
| [`AGENTS.md`](AGENTS.md) | Engineering guardrails, locked stack contract, and CI Definition of Done for contributors & agents |

---

## Bug Reports, Feature Requests & Diagnostics

Because ItsJustADock enforces **zero background telemetry** and never auto-uploads crash dumps, all feedback and troubleshooting stay **100% user-initiated**:

- **Report a Bug:** Open a structured [Bug Report](https://github.com/wirayanto/itsjustadock/issues/new?template=bug_report.yml) with your Windows 11 build, architecture (`x64`/`ARM64`), affected module, and reproduction steps.
- **Request a Feature:** Check [`docs/PROGRESS.md`](docs/PROGRESS.md) first to see if it is already planned for `v1.0.0`, then submit a [Feature Request](https://github.com/wirayanto/itsjustadock/issues/new?template=feature_request.yml).
- **Questions, Ideas & Community Showcase:** Start a thread in [GitHub Discussions](https://github.com/wirayanto/itsjustadock/discussions) to brainstorm workflows, ask setup questions, or share custom Luau widgets and `.ijadflavour` packs.
- **Local Diagnostics Without Tracking:** Core Runner writes local rolling logs (`tracing` + `tracing-appender`), supports a `--debug-overlay` HUD, and exposes user-controlled diagnostics under **Settings → About & Diagnostics** (so you can inspect, redact, and attach local logs to an issue only when you choose to).

---

## Contributing

Contributions are welcome! Before opening a pull request, please read [`AGENTS.md`](AGENTS.md) and [`ARCHITECTURE.md`](ARCHITECTURE.md) to align with crate safety boundaries, `MPL-2.0`-compatible dependency rules, and localization parity (`en-US` & `id-ID`).

---

## License & Notices

ItsJustADock is licensed under the **Mozilla Public License 2.0 (`MPL-2.0`)** — see [`LICENSE`](LICENSE) and [`NOTICE.txt`](NOTICE.txt).

> **Trademark Notice:** ItsJustADock is an independent open-source project and is not affiliated with, endorsed by, or sponsored by Microsoft Corporation or any other operating system vendor. Windows and Windows 11 are registered trademarks of Microsoft Corporation.
