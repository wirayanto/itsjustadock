# ItsJustADock — Phased Build Plan (`v1.0.0` Full Scope)

> **Product:** `ItsJustADock`  
> **Target Release:** `v1.0.0` GA (Full Scope, Native Windows 11 `x64` & `ARM64`)  
> **Strategy:** 6 Vertical Slices (`Phase 0` → `Phase 5`) with Incremental Public Pre-Releases  
> **Authoritative Specs:** [PRD.md](./PRD.md) | [TECHNICAL_DESIGN.md](./TECHNICAL_DESIGN.md) | [RESEARCH.md](./RESEARCH.md) | [AGENTS.md](../AGENTS.md)

---

## 1. Roadmap Overview & Release Milestones

Every phase delivers a runnable, CI-verified vertical slice building cleanly toward `v1.0.0` GA without architectural rewrites:

```mermaid
flowchart LR
    P0["Phase 0: Foundation & Dual-Arch CI (v0.1.0-alpha)"]
    P1["Phase 1: Multi-Monitor Dock MVP (v0.2.0-alpha)"]
    P2["Phase 2: Out-of-Process Desktop Zones (v0.3.0-alpha)"]
    P3["Phase 3: 8 Widgets, DataBus, Net & Luau (v0.4.0-beta)"]
    P4["Phase 4: 4 Multi-HIG Flavours, Settings UI & Sync (v0.9.0-rc)"]
    P5["Phase 5: Shell Ext, Dual Packaging & Hardening (v1.0.0 GA)"]

    P0 --> P1 --> P2 --> P3 --> P4 --> P5
```

### Universal Milestone Definition of Done (DoD)
No phase may be closed or tagged until **all 6 gates** pass:
1. **Dual-Arch Windows CI Green:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo deny check` pass natively on **both `windows-latest` (`x64`) and `windows-11-arm` (`ARM64`)**.
2. **Zero Invariant Violations:** All `#![forbid(unsafe_code)]` crates remain `unsafe`-free; all OS/GFX `unsafe` blocks have RAII cleanup and `// SAFETY:` documentation; zero items from the `AGENTS.md` Hard Never-Do List exist.
3. **Zero Handle & Memory Leaks:** Automated CI leak regression test passes with flat `GetProcessHandleCount` and memory within the pragmatic PRD budget.
4. **Localization & Accessibility:** All user-facing UI strings exist in both `locales/en-US/` and `locales/id-ID/` `.ftl` files; all interactive Direct2D elements expose `accesskit` nodes and pass WCAG AA (≥ 4.5:1) contrast checks.
5. **Visual Snapshots Verified:** Headless Direct2D WARP golden PNG snapshots match on `x64` and `ARM64` with intentional review on any diff.
6. **Physical Windows 11 Smoke Check:** Applicable items from Section 8 (Tier 3 QA Checklist) verified on physical Windows 11 24H2+ hardware.

---

## 2. Phase 0 — Foundation, Workspace & Dual-Arch Windows CI (`v0.1.0-alpha`)

**Goal:** Establish the Cargo workspace, dual-arch Windows CI, pure-logic foundation, core Win32/Direct2D/Composition infrastructure, and tray-resident Core Runner running at **≤ 8 MB idle RAM**.

| Ticket | Crate(s) | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P0-01`** | Workspace root, `.github/` | — | Initialize 12-crate + 2-binary Cargo workspace (Edition 2024, Rust `1.100.1+`), release profile (`lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`), `.cargo/config.toml` (`min-publish-age = "7d"`), `deny.toml` (`MPL-2.0` policy), `LICENSE`, `NOTICE.txt`, and `.github/workflows/ci.yml` (`windows-latest` + `windows-11-arm`) | Both CI runners green on empty workspace; `cargo deny check` passes |
| **`P0-02`** | `ijad-core` | `P0-01` | Core domain models, hexagonal traits (`WindowHost`, `FileOps`, `IconProvider`, `SensorSource`, `HttpTransport`, `Clock`), spring physics solver, parabolic magnification math, magnetic snap solver, EDID topology fingerprint helpers, WCAG 2.1 luminance/contrast math | `#![forbid(unsafe_code)]`; deterministic unit tests pass on Linux & Windows |
| **`P0-03`** | `ijad-flavour` | `P0-02` | 5-layer `ResolvedTheme` cascade (`Arc<ResolvedTheme>`), G2 continuous-curvature Squircle Bezier math, built-in `Fluent` preset (Dark/Light/High-Contrast) + baseline token definitions for `Glass`, `Adwaita`, `Breeze`, and automated WCAG AA ≥ 4.5:1 validator | Unit tests verify token cascade, Squircle closure/symmetry, and WCAG contrast |
| **`P0-04`** | `ijad-config` | `P0-03` | `bootstrap.toml` (`machine_id`, optional `sync_root`, Portable `portable.flag` detection), modular TOML schemas (`app.toml`, `theme.toml`, `docks.toml`, `zones-rules.toml`, `widgets.toml`, `machines/<id>.toml`), `toml_edit` comment-preserving atomic write, BLAKE3 anti-reload-loop hash map, `notify 9.0` debounced watcher, migration framework (`v1`) | Unit + integration tests verify preserved `# comments`, crash-safe atomic write, zero reload loop, and syntax error span reporting |
| **`P0-05`** | `ijad-ipc` | `P0-02` | `protocol_version = 1` JSON schema (`command`, `preview_patch`, `state_snapshot`, `event`) and 4-byte little-endian length-prefixed framing codec (1 MiB max frame cap) | Unit tests for round-trip, oversized frame rejection, and malformed JSON handling |
| **`P0-06`** | `ijad-win32` | `P0-05` | `windows-bindgen` bindings + RAII wrappers (`Drop`/`DropGuard`): SDDL-locked Named Pipe server/client (`\\.\pipe\itsjustadock-<sid>-v1`), `PerMonitorV2` DPI bootstrap, `QueryDisplayConfig` EDID resolver, single-instance Named Mutex, System Tray (`Shell_NotifyIconW` v4 + `TaskbarCreated`), `RegisterHotKey` with conflict detection, packaging-aware Auto-Start | Windows CI integration tests for SDDL Named Pipe round-trip, mutex lock, and handle count stability |
| **`P0-07`** | `ijad-win32` | `P0-06` | Shared event-driven window observer (`SetWinEventHook`) implementing **Hybrid Per-Monitor Fullscreen Auto-Pause** (`SHQueryUserNotificationState` + `DWMWA_EXTENDED_FRAME_BOUNDS`), reactive OS appearance listener (`UISettings.ColorValuesChanged`, `SPI_GETHIGHCONTRAST`, `AnimationsEnabled`, `EnableTransparency`, Battery Saver) | Unit tests for fullscreen/cloak filtering logic; Windows CI event-hook attach/detach leak test |
| **`P0-08`** | `ijad-gfx` | `P0-03`, `P0-06` | Dual-layer `WS_EX_NOREDIRECTIONBITMAP` HWND shell: `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) + `Compositor::CreateHostBackdropBrush()` + `windows-canvas 0.101` + `windows-text 0.101` (`GRAYSCALE` text AA) + Taffy `0.17` layout bridge + `GenerationId` GPU device-loss recovery + 2-tier LRU bitmap cache + `accesskit_windows` base adapter | Headless Direct2D **WARP** golden render test + simulated device-loss recovery test pass on `x64` & `ARM64` |
| **`P0-09`** | `apps/itsjustadock` | `P0-04`, `P0-07`, `P0-08` | Core Runner entrypoint (`Win32 STA` loop, zero Tokio on UI thread), lazy `ModuleRuntime` orchestrator, `tracing` + `tracing-appender` rolling logs, panic hook with emergency cleanup registry, Project Fluent `.ftl` (`en-US` & `id-ID`), `--debug-overlay` HUD | Launches cleanly on Windows 11, ≤ 8 MB Private Working Set idle, 0.0% idle CPU, tray menu works in `en-US` and `id-ID` |

**Phase 0 Exit Gate (`v0.1.0-alpha`):** Dual-arch CI green; Core Runner tray app boots in < 150 ms at ≤ 8 MB idle RAM with verified Named Pipe IPC, EDID resolution, Fullscreen Auto-Pause, and WARP rendering.

---

## 3. Phase 1 — Multi-Monitor Independent Dock MVP (`v0.2.0-alpha`)

**Goal:** Deliver a polished, daily-driver **Multi-Monitor Independent Dock** with native Windows 11 glass, 60–144 FPS magnification, full Store/MSIX app support, Folder Stacks, and safe Jump Lists.

| Ticket | Crate(s) | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P1-01`** | `ijad-win32` | `P0-06` | High-DPI icon extraction (`IShellLinkW` clean target resolution + `IShellItemImageFactory::GetImage` up to 256×256 + `SHIL_JUMBO` fallback) and Microsoft Store/MSIX support (`FOLDERID_AppsFolder` enumeration, `unplated` asset priority, `IApplicationActivationManager::ActivateApplication`) | Windows integration test resolves Explorer, `.lnk`, and Store AUMID icons without shortcut arrows |
| **`P1-02`** | `ijad-win32`, `ijad-dock` | `P1-01` | 3-Tier event-driven Running Indicator matcher (`GetApplicationUserModelId`, `ApplicationFrameHost.exe` `CoreWindow` child unwrapping, `SHGetPropertyStoreForWindow` + `QueryFullProcessImageNameW` with `PROCESS_QUERY_LIMITED_INFORMATION`), ignoring `DWMWA_CLOAKED != 0` windows | Unit tests for matching matrix; zero polling verified |
| **`P1-03`** | `ijad-dock`, `ijad-gfx` | `P0-08`, `P1-01` | Multi-Dock controller (`[[docks]]`): spawn independent `DockInstance` per enabled monitor EDID, `"primary"`, or `"follow_cursor"`, plus live item mirroring (`mirror_from`); symmetric 4-edge Taffy layout (`Top`, `Bottom`, `Left`, `Right`) | Unit tests for multi-dock topology mapping, mirror propagation, and 4-edge layout bounds |
| **`P1-04`** | `ijad-dock`, `ijad-gfx` | `P1-03` | Pre-padded zoom headroom HWND (`WM_NCHITTEST` → `HTTRANSPARENT` on empty headroom), 60–144 FPS cosine/parabolic magnification + spring physics (`DwmFlush` on-demand loop returning to 0% CPU when settled), Reduced Motion fallback | `criterion` spring/magnification benchmark (< 0.05 ms/tick); WARP visual snapshot of Dock strip |
| **`P1-05`** | `ijad-win32`, `ijad-dock` | `P1-03` | Layering & auto-hide modes: 2 px **Edge Trigger HWND** (zero `WH_MOUSE_LL`) with configurable hover dwell delay & shared-monitor-border protection, **Intellihide** overlap detection, reserved **`AppBar`** (`SHAppBarMessage`), Desktop-Only mode, and Taskbar coexistence (`ABM_GETTASKBARPOS`/`ABM_GETSTATE`) | Unit tests for shared-border dwell logic & taskbar offset math; manual check on physical multi-monitor setup |
| **`P1-06`** | `ijad-dock`, `ijad-win32` | `P1-02`, `P1-04` | Smart click & window switching (launch bounce, restore/minimize toggle, multi-window frosted switcher popup, `Shift+Click`/Middle-Click new instance, `Ctrl+Shift+Click` elevated `runas`) + Broken-Link badge with *Locate Target* | Unit tests for click state transitions & broken-link persistence |
| **`P1-07`** | `ijad-win32`, `ijad-dock` | `P1-04` | COM `IDropTarget` (`CF_HDROP` + `CFSTR_SHELLIDLIST`): animated spring insertion gap for pinning, **Drop-to-Open** (> 250 ms hover over app icon), drag reorder, and drag-out unpin (> 60 DIP, never deletes disk file) | Unit tests for hit-zone / reorder / drop-to-open state machine; manual drag test from Explorer & Start Menu |
| **`P1-08`** | `ijad-dock`, `ijad-gfx` | `P1-03` | Separators and clickable **Folder Stacks** frosted Direct2D/Taffy grid/list popup (honoring OneDrive anti-hydration attributes) | WARP snapshot of Folder Stack popup; unit tests for stack sorting |
| **`P1-09`** | `ijad-dock` | `P1-06` | Dock right-click context menu + zero-`unsafe` pure-Rust **Jump Lists parser (`cfb 0.13` + MS-SHLLINK)** reading `AutomaticDestinations` / `CustomDestinations` asynchronously with 2 MB cap, strict bounds checks, and graceful silent fallback | Fuzz/corrupt-binary unit test suite passes with zero panics; verified on real `.automaticDestinations-ms` fixtures |
| **`P1-10`** | `ijad-dock`, `apps/itsjustadock` | `P1-09` | Wire `accesskit` UI Automation nodes for Dock items & popups, finalize `.ftl` strings (`en-US`, `id-ID`), and publish `v0.2.0-alpha` pre-release | Dual-arch CI green; Dock ≤ 20 MB RAM (+≤ 8 MB per extra Dock); handle-leak test green |

**Phase 1 Exit Gate (`v0.2.0-alpha`):** Daily-driver Multi-Monitor Dock works smoothly across 4 edges, mixed-DPI monitors, Store/Win32 apps, Folder Stacks, and Jump Lists.

---

## 4. Phase 2 — Out-of-Process Desktop Zones (`v0.3.0-alpha`)

**Goal:** Deliver Stardock Fences-class desktop organization and Folder Portals completely **out-of-process** with `Win + D` immunity, OneDrive anti-hydration, Per-Virtual-Desktop Pinning, and native Explorer file operations.

| Ticket | Crate(s) | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P2-01`** | `ijad-win32`, `ijad-zones` | `P0-07` | Reversible Explorer desktop icon toggle (`IsWindowVisible(SysListView32)` + `WM_COMMAND 0x7402`), persisted state (`runtime_state.toml`), wired into module disable, graceful exit, and core panic hook | Integration test verifies state persistence & emergency recovery callback invocation |
| **`P2-02`** | `ijad-win32`, `ijad-zones` | `P0-07` | **`Win + D` Immunity Z-Order Controller** (`HWND_BOTTOM` + `WM_WINDOWPOSCHANGING` + `EVENT_SYSTEM_FOREGROUND` over `Progman`/`WorkerW` + `TaskbarCreated` rebind) and **Per-Virtual-Desktop Pinning** via public `IVirtualDesktopManager` (`All` vs `Pinned(Vec<Guid>)`) | State-machine unit tests for Z-order & Virtual Desktop visibility; physical Win11 24H2+ `Win + D` & VD switch verification |
| **`P2-03`** | `ijad-win32`, `ijad-zones` | `P0-06` | Merged `SHGetKnownFolderPath(FOLDERID_Desktop)` (OneDrive KFM-aware) + `FOLDERID_PublicDesktop` + unlimited **Folder Portals**, overlapped `ReadDirectoryChangesW` worker (150 ms debounce, `ERROR_NOTIFY_ENUM_DIR` rescan, disconnected drive banner) | Integration test with temp folder burst-creating 300 files coalesces into ≤ 2 UI updates |
| **`P2-04`** | `ijad-win32`, `ijad-zones` | `P2-03` | **OneDrive Files On-Demand Anti-Hydration Guard:** Check `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | RECALL_ON_OPEN | OFFLINE` before image extraction; force `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` + cloud status badge | Unit tests asserting cloud-attributed entries never invoke uncached thumbnail paths |
| **`P2-05`** | `ijad-zones` | `P2-03` | Pure-Rust **`globset` Auto-Routing Rules Engine** (extensions, globs, item kinds, first-match-wins), **Manual Override** drag pinning, and mandatory **Catch-All Zone** | Unit tests + `criterion` benchmark (1,000 files routed in < 1 ms) |
| **`P2-06`** | `ijad-zones`, `ijad-gfx` | `P2-02`, `P2-05` | Zone card renderer with **Viewport Virtualization** + 1 overscan row, inertial scrolling, sorting (Name/Modified/Type/Size), **Roll-Up** spring fold (~32 DIP + optional hover-to-unroll), and **Magnetic Snap Alignment** (8 DIP + accent guide lines) | WARP snapshot of expanded & rolled-up Zones; 500-file scroll test stays within RAM budget |
| **`P2-07`** | `ijad-win32`, `ijad-zones` | `P2-06` | **Quick-Hide** via `RegisterHotKey` (`Win+Alt+Z`), System Tray, empty Zone double-click, and opt-in mouse-button-only **`Raw Input`** (`WM_INPUT` + `RIDEV_INPUTSINK`, verifying cursor over `SHELLDLL_DefView`/`Progman`, zero `WH_MOUSE_LL`) | Unit tests for double-click timing & desktop-surface hit filtering |
| **`P2-08`** | `ijad-win32`, `ijad-zones` | `P2-06` | Native Shell interactivity: COM **`IFileOperation`** (`FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE`), **`IContextMenu3`** right-click menu, bidirectional OLE Drag-and-Drop (`DoDragDrop` + `IDropTarget`), Marquee/Lasso selection, `F2` IME-safe inline rename, Shell Clipboard (`CF_HDROP` + `CFSTR_PREFERREDDROPEFFECT` cut dimming) | Windows integration tests for virtual same-folder move vs `IFileOperation` cross-folder move & Recycle Bin |
| **`P2-09`** | `ijad-zones`, `apps/itsjustadock` | `P2-08` | Wire `accesskit` nodes for Zone containers & file items, localize `.ftl` (`en-US`, `id-ID`), and tag `v0.3.0-alpha` | Dual-arch CI green; Zones ≤ 30 MB RAM (4 zones, 100 files); zero handle leaks |

**Phase 2 Exit Gate (`v0.3.0-alpha`):** Stable, zero-DLL-injection Desktop Zones resilient to `Win + D`, Virtual Desktop switches, and OneDrive cloud-only files.

---

## 5. Phase 3 — Widgets, Shared Data Bus, Host-Mediated HTTPS & Luau (`v0.4.0-beta`)

**Goal:** Ship the centralized **Shared Data Bus**, **Host-Mediated HTTPS proxy (`WinHTTP`)**, all **8 Built-in Widgets** (including Calendar with Local Holidays & RSS/Atom News), and the **5-layer Sandboxed Luau** scripting runtime.

| Ticket | Crate(s) | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P3-01`** | `ijad-databus`, `ijad-win32` | `P0-07` | Reference-counted Pub-Sub `SharedDataBus` + pure user-mode collectors: CPU (`NtQuerySystemInformation`), RAM (`GlobalMemoryStatusEx`), Net (`GetIfTable2`), Disk/GPU/NPU (`PDH` + `IDXGIAdapter3` + `D3DKMTEnumAdapters3`), optional read-only HWiNFO Shared Memory (`Global\HWiNFO_SENS_SM2`), wired to Fullscreen Auto-Pause | Unit tests verify refcount `0→1→0` lifecycle & fullscreen pause; zero Ring-0 code |
| **`P3-02`** | `ijad-databus` | `P3-01` | Event-driven WinRT **SMTC** media listener (track metadata, WIC album art cache, transport controls) and **WASAPI Loopback + `rustfft 6.2+`** SIMD spectrum analyzer with **`-70 dBFS` > 1.5 s silence auto-sleep** | Unit tests for FFT binning & silence sleep transition to 0% CPU |
| **`P3-03`** | `ijad-win32`, `ijad-net` | `P0-02`, `P0-07` | `ijad-win32::WinHttpClient` (native Windows Schannel TLS 1.3 + proxy aware) behind `ijad_core::HttpTransport`, plus `#![forbid(unsafe_code)]` `ijad-net` policy engine: `HTTPS GET` only, strict `allowed_domains` (redirect re-validation), 2 MB cap, per-domain rate limiter, ETag disk cache, fullscreen pause | Mock `HttpTransport` tests verify allowlist bypass blocking, redirect rejection, rate limits, and cache hits |
| **`P3-04`** | `ijad-net` | `P3-03` | First-party feed & calendar parsers: **`feed-rs 3.1`** (RSS/Atom/JSON Feed + HTML sanitization), **`icalendar 0.17` + `jiff 1.1`** (RFC 5545 recurrence & local timezone handling), Open-Meteo JSON adapter, and bundled offline regional holiday `.ics` packs (including **`id-ID.ics`** Indonesia National Holidays & *Cuti Bersama* + `en-US.ics` + major global presets) | Unit tests parse real RSS/Atom/ICS fixtures cleanly on Linux & Windows; offline calendar emits 0 network calls |
| **`P3-05`** | `ijad-widgets`, `ijad-gfx` | `P2-02`, `P3-01`, `P3-02` | Widget window host (`HWND_BOTTOM`, `Win + D` immunity, **Per-Virtual-Desktop Pinning**, **Full Click-Through Lock `WS_EX_TRANSPARENT`**, drag-to-reposition in Edit Mode) + **4 Offline Built-in Widgets**: **Clock & Date**, **System Monitor**, **Media Controls**, **Audio Visualizer** | WARP visual snapshots of all 4 offline widgets; zero network packets emitted |
| **`P3-06`** | `ijad-widgets`, `ijad-net` | `P3-04`, `P3-05` | **4 Productivity & Opt-In Online Built-in Widgets**: **Calendar & Local Holidays** (offline regional presets + local `.ics` import + opt-in `.ics` URL), **News Feed (RSS/Atom Reader)** (opt-in regional/topic presets + custom feed URLs), **Weather** (opt-in Open-Meteo), and **Quick Notes** (offline atomic Markdown) | Mock-transport tests for Calendar/News/Weather; atomic persistence test for Quick Notes; 0 packets when opt-in widgets disabled |
| **`P3-07`** | `ijad-widgets` | `P3-01`, `P3-03` | **5-Layer `mlua 0.12.2` (Luau `0.740`) Sandbox**: `Lua::new_with` safe stdlib, `sandbox(true)`, `set_memory_limit` (4–8 MB), `set_interrupt` (5 ms watchdog terminating infinite loops even inside `pcall`/coroutines), directory-jailed `Require`, `manifest.toml` least-privilege `permissions` enforcement | **Hostile-script CI suite** proves `pcall` infinite loops, coroutine loops, OOM bombs, `../../` traversal, and undeclared `net.http` calls are blocked safely |
| **`P3-08`** | `ijad-widgets`, `ijad-gfx` | `P3-07` | Hybrid **Declarative Taffy + Safe Direct2D Canvas** Luau bridge (`fill_rect`, `rounded_rect`, `circle`, `arc`, `polyline`, `bar_spectrum`), frozen (`table.freeze`) **`flavour.*`** token injection + `on_theme_changed`, per-widget error boundary card, and < 50 ms `main.luau` hot-reload | Integration test verifies faulty script shows diagnostic card without crashing healthy widgets; benchmark < 0.5 ms/tick |
| **`P3-09`** | `docs/`, `examples/` | `P3-08` | Generate **`.d.luau`** VS Code typings (`mlua-extras`) + 3 starter community widget examples (*Hello Clock, Custom Counter, System Meter*) | Starter examples load cleanly and pass Luau sandbox CI check |
| **`P3-10`** | `ijad-widgets`, `apps/itsjustadock` | `P3-09` | Wire `accesskit` nodes for built-in & declarative Luau widgets, localize `.ftl` (`en-US`, `id-ID`), and tag `v0.4.0-beta` | Dual-arch CI green (including native `windows-11-arm` Luau execution); Widgets ≤ 40 MB RAM; Fullscreen auto-pause < 200 ms |

**Phase 3 Exit Gate (`v0.4.0-beta`):** All 8 built-in widgets, Shared Data Bus, Host-Mediated HTTPS, and 5-layer Luau sandbox verified on both `x64` and `ARM64`.

---

## 6. Phase 4 — Multi-HIG Flavours Full Polish, Native Settings UI & Sync (`v0.9.0-rc`)

**Goal:** Complete all **4 Official Multi-HIG Flavours**, declarative `.ijadflavour` packs, the isolated native WinUI 3 **Settings UI (`windows-reactor`)**, 3-step First-Run Onboarding, and **Cloud Folder / Git Sync**.

| Ticket | Crate(s) | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P4-01`** | `ijad-gfx` | `P0-08` | Lazy **Private In-Memory WOFF2 Font Loader** (`IDWriteFactory5::UnpackFontFile` + `IDWriteInMemoryFontFileLoader` + `IDWriteFontSetBuilder1`) bundling SIL OFL 1.1 `Inter Variable`, `Noto Sans Variable`, and `JetBrains Mono Variable` (< 1.2 MB total; 0 MB loaded when `Fluent` active) + **Direct2D SVG Glyph Renderer** (`ID2D1DeviceContext5::CreateSvgDocument`) for MIT Fluent System Icons & ISC Lucide Icons | WARP CI test renders all 3 WOFF2 fonts & recolored SVGs without OS font installation |
| **`P4-02`** | `ijad-flavour`, `ijad-gfx`, `ijad-dock` | `P4-01` | Complete visual & behavioral polish for all **4 Official Flavours**: **`Fluent`** (Acrylic 30 DIP + 2% noise + accent pill), **`Glass`** (28 DIP blur + 1.35× saturation + **G2 Squircle `CompositionPathGeometry` clip** + diagonal specular rim + magnification spring + pill tooltips), **`Adwaita`** (calm `#222226`/`#FAFAFA` matte 0-blur + `Inter` + critically damped spring), and **`Breeze`** (`#232629`/`#EFF0F1` 14 DIP frost + 1px outline + `Noto Sans` + **Floating Panel Auto De-Float** on maximized windows) | All 4 flavours pass WCAG AA ≥ 4.5:1 (Dark & Light), High-Contrast override, Transparency OFF eco fallback, and Reduced Motion checks |
| **`P4-03`** | `ijad-flavour`, `ijad-gfx` | `P4-02` | Hardened **`.ijadflavour` declarative ZIP importer** (strict allowlist, zip-slip/symlink rejection, ≤ 10 MB / ≤ 100 files cap, numeric range clamping) + **9-Variant Headless WARP Golden Visual Matrix** (`4 Flavours × Dark/Light + High-Contrast` at 100% & 150% DPI) + zero-restart **Live Hot-Swap (< 100 ms)** | Security unit tests for malicious `.ijadflavour` archives; 9/9 WARP snapshots green on `x64` & `ARM64` |
| **`P4-04`** | `apps/itsjustadock-settings` | `P0-05`, `P4-02` | Bootstrap isolated `itsjustadock-settings.exe` using **`windows-reactor 0.101`** (WinUI 3 native Mica + `NavigationView`, framework-dependent on Windows App Runtime `2.6.x`), SDDL Named Pipe client, `StateSnapshot` sync, and **60 Hz throttled `PreviewPatch` streaming** + 300 ms debounced `toml_edit` commit + clean `exit(0)` to 0 MB RAM | Integration test launches Settings, streams `PreviewPatch`, verifies TOML comments preserved, and confirms process terminates cleanly |
| **`P4-05`** | `apps/itsjustadock-settings` | `P4-04` | Settings Pages — Part 1: **Home / Module Toggles**, **Multi-Dock Manager** (`[[docks]]`, EDID monitor picker, edge/layer/mirror/auto-defloat), **Desktop Zones & Auto-Routing Rules Editor** (including Per-Virtual-Desktop & Quick-Hide toggles) | Manual & UI Automation check on Windows 11; full keyboard & screen-reader navigation |
| **`P4-06`** | `apps/itsjustadock-settings` | `P4-04`, `P3-06` | Settings Pages — Part 2: **Widgets Manager** (8 built-in configs: Calendar regional holiday preset + `.ics` picker/URL, News RSS presets + custom feed manager, Weather city, Quick Notes; Luau widget permissions consent & error diagnostics) and **Appearance → 4-Flavour Gallery & Mix-and-Match Overrides** + `.ijadflavour` import button | Live Flavour click updates Dock/Zones/Widgets behind Settings in < 100 ms; Mix & Match toggles persist cleanly |
| **`P4-07`** | `apps/itsjustadock-settings`, `ijad-config` | `P4-04` | Settings Pages — Part 3: **Profiles & Cloud/Git Sync** (`sync_root` picker for OneDrive/Google Drive/Dropbox/Syncthing/Git dotfiles repo, machine ID display, `.ijadprofile` export/import with cross-PC path remapping), **Global Hotkeys** (with conflict warning badges), and **About & Diagnostics** (Open Config/Logs Folder, `--debug-overlay` toggle, conditional Win32 manual update check compiled out on `--features store-build`) | Integration test verifies switching `sync_root` & importing `.ijadprofile` with path remapping without overwriting `machines/<id>.toml` |
| **`P4-08`** | `apps/itsjustadock-settings`, `apps/itsjustadock` | `P4-06` | **3-Step First-Run Onboarding (< 20 s):** Visual 4-Flavour picker → Module selection (explicit consent before Explorer icon hiding) → Taskbar-aware Dock placement + discovery of 5–6 real installed apps | Fresh-profile test completes in < 20 s without hiding desktop icons prematurely |
| **`P4-09`** | Workspace | `P4-08` | Complete `en-US` and `id-ID` `.ftl` translation audit (zero hardcoded strings), trademark/IP compliance audit (zero Apple/macOS terms or non-MIT/ISC/OFL assets), and tag **`v0.9.0-rc`** | Dual-arch CI green; 9/9 WARP snapshots green; zero missing `.ftl` keys |

**Phase 4 Exit Gate (`v0.9.0-rc`):** Feature-complete Release Candidate with all 4 Multi-HIG Flavours, isolated WinUI 3 Settings UI (0 MB closed), Onboarding, and Cloud/Git Sync.

---

## 7. Phase 5 — Shell Integration, Dual Packaging, Hardening & `v1.0.0` GA Launch

**Goal:** Deliver Windows 11 File Explorer integration (`IExplorerCommand`), automated Dual Packaging (Microsoft Store MSIX + Win32 Inno Setup/Sparse Package + Winget + Portable), OSS code signing, 24-hour soak verification, and **`v1.0.0` GA**.

| Ticket | Crate(s) / Infra | Depends On | Deliverable | Verification Gate |
| :--- | :--- | :--- | :--- | :--- |
| **`P5-01`** | `crates/ijad-shell-ext` | `P0-05`, `P1-03`, `P2-03` | Ultra-thin pure-Rust `cdylib` (`ijad_shell_ext.dll`, < 300 KB) implementing `IExplorerCommand` + `IEnumExplorerCommand` (*ItsJustADock* submenu: *"Pin to Dock"* [with multi-Dock target picker] & *"Create Folder Portal"*); dispatches exclusively via SDDL Named Pipe (launches Core Runner if stopped) | Binary size < 300 KB; `dumpbin /imports` proves zero Direct2D, Luau, or WinUI 3 imports |
| **`P5-02`** | `packaging/msix/` | `P4-09`, `P5-01` | **Track A — Microsoft Store MSIX Bundle (`x64` + `ARM64`):** Built with Microsoft **`winapp pack`** (`--features store-build`), `runFullTrust` + standard `internetClient` capabilities, `StartupTask`, `desktop4:ExplorerCommandHandler`, framework-dependent on Windows App Runtime `2.6.x`, bundling `LICENSE`, `NOTICE.txt`, `THIRD_PARTY_NOTICES.txt` | `MakeAppx` / `winapp` bundle validates cleanly; WACK (Windows App Certification Kit) passes on Windows 11 |
| **`P5-03`** | `packaging/inno/`, `packaging/sparse/` | `P4-09`, `P5-01` | **Track B — Win32 Installer + Sparse Package + Portable `.zip`:** Per-user **Inno Setup** script (`x64` & `ARM64`, `/VERYSILENT /SUPPRESSMSGBOXES`), optional Sparse Package (`winapp init --exe ... --sparse`) for Windows 11 context menu, Clean Uninstall hook (IPC `Shutdown`, mandatory Explorer desktop icon restoration, Sparse Package & auto-start cleanup, unchecked *"Remove config"* checkbox), and Portable `.zip` (`portable.flag`) | Clean install → use → uninstall test restores desktop icons and leaves zero orphan registry/AppX entries |
| **`P5-04`** | `.github/workflows/release.yml` | `P5-02`, `P5-03` | Automated tag-triggered release pipeline (`vX.Y.Z`): parallel native `x64` & `ARM64` release builds → separate `.pdb` archive → MSIX Bundle + Inno Setup + Portable `.zip` → `SHA256SUMS.txt` → **SignPath Foundation** OSS Authenticode signing step (Win32/Sparse binaries) → GitHub Release → **`wingetcreate update`** PR to `microsoft/winget-pkgs` (declaring `Microsoft.WindowsAppRuntime.2.6` dependency + `winget validate --manifest`) | Dry-run tag build generates signed packages, valid checksums, and passing `winget validate` |
| **`P5-05`** | `docs/`, Partner Center | `P5-02` | Microsoft Store submission package: ≤ 500-char `runFullTrust` justification, proactive AV *Additional Testing Information*, MPL-2.0 source link in *Additional Terms*, Store screenshots (zero Apple/macOS trademarks or copyrighted icons), and VirusTotal pre-release scan across all binaries | 0/70+ AV detections on VirusTotal; Store submission passes certification review |
| **`P5-06`** | Physical QA | `P5-02`, `P5-03` | Execute complete **Tier 3 Physical Windows 11 QA Checklist** (Section 8) including **24-hour continuous soak test** on `x64` & `ARM64` and popular anti-cheat titles | All Tier 3 checks signed off; flat 24h RAM & handle curve; zero `explorer.exe` crashes |
| **`P5-07`** | `docs/`, Repo | `P5-04`, `P5-05`, `P5-06` | Finalize `README.md`, `CHANGELOG.md` (`git-cliff`), Luau Widget SDK & `.ijadflavour` authoring guides, Windows 11 GitHub Issue templates, and publish **`v1.0.0` GA** on GitHub Releases, Microsoft Store, and Winget | Public `v1.0.0` live on Store + `winget install ItsJustADock.ItsJustADock` verified on clean VM |

---

## 8. Tier 3 — Pre-Release Physical Windows 11 QA Checklist

Must be signed off on physical Windows 11 hardware (`24H2+`) before cutting `v0.9.0-rc` and `v1.0.0` GA:

### Core, Multi-Monitor & OS Integration
- [ ] Cold start < 150 ms; Core Runner idle ≤ 8 MB RAM, 0.0% CPU (all modules OFF).
- [ ] Disabling each module tears down HWNDs/threads/GPU resources cleanly; closing Settings returns `itsjustadock-settings.exe` to 0 MB RAM.
- [ ] Mixed-DPI multi-monitor setup (e.g., 4K 150%/200% + 1080p 100%): crisp icons, grayscale DirectWrite text, zero blur on `WM_DPICHANGED`.
- [ ] Physical HDMI/USB-C monitor disconnect & reconnect + Sleep/Wake: EDID topology profiles restore Dock/Zones/Widgets accurately; GPU Device Loss recovers in < 100 ms.
- [ ] Restarting `explorer.exe` via Task Manager: tray icon restores automatically via `TaskbarCreated`; `explorer.exe` never crashes.

### Multi-Monitor Dock & Jump Lists
- [ ] Independent `[[docks]]` on 2 monitors (different edges, different items, and `mirror_from` mode) + 60–144 FPS magnification with zero HWND resize jitter.
- [ ] Microsoft Store/MSIX apps (e.g., Windows Terminal, Calculator, WhatsApp) display unplated icons, launch cleanly, and show accurate Running Indicators (`ApplicationFrameHost.exe` unwrapped).
- [ ] Drag-and-drop: Pin with spring gap, Drop-to-Open (> 250 ms hover), reorder, drag-out unpin (original file untouched), Folder Stacks popup, and Jump Lists Recent/Pinned items.
- [ ] Edge Trigger HWND auto-hide works smoothly without misfiring on shared monitor borders; `AppBar` reserves space cleanly; Breeze **Auto De-Float** snaps flush when a window maximizes.

### Out-of-Process Desktop Zones
- [ ] **`Win + D` (Show Desktop)** on Windows 11 24H2+: Zones & Widgets stay visible above wallpaper; clicking desktop icons never steals Z-order above normal apps.
- [ ] **Per-Virtual-Desktop Pinning (`Win+Ctrl+Left/Right`):** Pinned Zones & Widgets appear strictly on assigned Virtual Desktops; `All` items remain visible everywhere.
- [ ] **OneDrive KFM & Files On-Demand:** Opening a Zone/Portal with 50 cloud-only files triggers **0 bytes** of cloud downloads and displays cloud status badges.
- [ ] `IFileOperation` delete → Recycle Bin, rename (`F2` with IME), Explorer `Ctrl+Z` Undo, `Ctrl+X/C/V` clipboard round-trip with File Explorer, `IContextMenu3` third-party items (7-Zip/Git/VS Code), Roll-Up, Magnetic Snap, and Quick-Hide.
- [ ] Emergency Recovery: killing Core Runner via simulated panic or uninstalling restores Windows Explorer desktop icons automatically.

### Widgets, Shared Data Bus, Host-Mediated HTTPS & Luau
- [ ] All 8 built-in widgets render cleanly and adapt immediately on live Flavour switch (Clock, Calendar + Indonesia/local `.ics` holidays, News RSS/Atom, System Monitor incl. GPU/NPU, Media SMTC, Audio Visualizer, Weather, Quick Notes).
- [ ] **Zero-Network Offline Check (Wireshark / Resource Monitor):** With News, Weather, and online `.ics` disabled, Core Runner emits **0 outbound packets**.
- [ ] **Fullscreen Auto-Pause (< 200 ms):** Launching an exclusive or borderless fullscreen game pauses widget polling, WASAPI FFT, and RSS refresh timers in < 200 ms; popular anti-cheat titles run with zero warnings.
- [ ] **WASAPI Silence Sleep:** Pausing music drops Audio Visualizer CPU/GPU to 0% after 1.5 s.
- [ ] **Hostile Luau Script Test:** `pcall` infinite loop and OOM script terminate cleanly into an inline error card without affecting Dock, Zones, or other widgets.

### Multi-HIG Flavours, Sync & Dual Packaging
- [ ] Live hot-swap across **`Fluent`**, **`Glass`** (Squircle + specular rim), **`Adwaita`** (matte + `Inter`), and **`Breeze`** (`Noto Sans` + Auto De-Float) completes in < 100 ms with Dark/Light/High-Contrast/Transparency-OFF/Reduced-Motion fidelity.
- [ ] Importing a valid `.ijadflavour` succeeds; importing zip-slip / zip-bomb / executable-bearing `.ijadflavour` fails safely.
- [ ] Cloud Folder / Git Sync (`sync_root`) syncs portable config cleanly without overwriting `machines/<id>.toml`.
- [ ] File Explorer Windows 11 right-click submenu (*ItsJustADock → Pin to Dock / Create Folder Portal*) works on both **Store MSIX** and **Win32 + Sparse Package** installs.
- [ ] **24-Hour Soak Test** (`x64` & `ARM64`): flat RAM & handle curve, zero crashes; Clean Uninstall restores desktop icons and leaves zero orphan state.

---

## 9. Agent Execution Workflow

When assigning work to any AI coding agent or human contributor:
1. Reference the exact ticket ID(s) (e.g., *"Implement `P0-01` through `P0-04` per `docs/BUILD_PLAN.md` and `AGENTS.md`"*).
2. Complete tickets in dependency order; pure-logic tickets (`ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`, and logic modules of `ijad-dock`/`ijad-zones`/`ijad-widgets`) may be parallelized once `P0-02` lands.
3. Verify every ticket against `AGENTS.md` Section 6–8 before advancing to the next ticket or opening a pull request.
