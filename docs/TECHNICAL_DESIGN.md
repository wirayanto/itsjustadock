# ItsJustADock — Technical Design Document (TDD)

> **Product:** `ItsJustADock` (`v1.0` Full Scope)  
> **Target Platform:** Windows 11 (`22H2` / `24H2+`, native `x86_64-pc-windows-msvc` & `aarch64-pc-windows-msvc`)  
> **License:** Mozilla Public License 2.0 (`MPL-2.0`)  
> **Baseline Stack (Verified Dec 2026):** Rust `1.100.1+` (Edition 2024), `windows-rs 0.101.0` focused crates + `windows-bindgen`, `taffy 0.17.0`, `mlua 0.12.2` (Luau `0.740`), `toml 1.2.3` + `toml_edit 0.25.21`, `notify 9.0.1` + `notify-debouncer-full 0.7.0`, `accesskit`, `rustfft 6.2+`, `globset`, `jiff 1.1.x`, `feed-rs 3.1.x`, `icalendar 0.17.x`, `cfb 0.13.x`, Windows App Runtime `2.6.4`  
> **Upstream Documents:** [RESEARCH.md](./RESEARCH.md), [PRD.md](./PRD.md)

---

## 1. System Architecture & Process Topology

ItsJustADock follows the **Microsoft PowerToys** multi-process isolation pattern, implemented natively in Rust with **zero DLL injection into `explorer.exe`**.

```mermaid
flowchart TB
    subgraph Explorer["explorer.exe (Windows Shell — Untouched Memory)"]
        ShellExt["ijad_shell_ext.dll (Ultra-Thin IExplorerCommand COM Proxy, < 300 KB)"]
    end

    subgraph SettingsProc["itsjustadock-settings.exe (Separate Process — 0 MB When Closed)"]
        WinUI["windows-reactor 0.101 (Native WinUI 3 + Mica + Flavour Gallery)"]
    end

    subgraph CoreProc["itsjustadock.exe (Core Runner — Tray Resident)"]
        Tray["System Tray + Hotkeys + Single-Instance Mutex"]
        Orch["Module Orchestrator (Lazy Lifecycle + Fullscreen Auto-Pause)"]
        FlavourEng["Flavour Engine (5-Layer Cascade -> Arc&lt;ResolvedTheme&gt;)"]
        Gfx["Graphics Engine (DirectComposition HostBackdrop + Direct2D + DirectWrite + Taffy)"]
        DockMod["Dock Module ([[docks]] Multi-Monitor + Jump Lists)"]
        ZonesMod["Zones Module (Desktop + Portals + IFileOperation + IContextMenu3)"]
        WidgetsMod["Widgets Module (8 Built-in + 5-Layer Luau Sandbox)"]
        DataBus["Shared Data Bus (Pub-Sub MTA: CPU/RAM/GPU/NPU/SMTC/WASAPI)"]
        NetProxy["Host-Mediated HTTPS Proxy (WinHTTP + Allowlist + Cache)"]
        CfgWatch["Config Manager (toml_edit + notify + Cloud/Git Sync)"]
    end

    ShellExt -- "SDDL Named Pipe IPC (Pin / Portal)" --> Orch
    WinUI -- "SDDL Named Pipe IPC (Commands / 60Hz PreviewPatch)" --> Orch
    WinUI -. "Reads / Atomic Writes via toml_edit" .-> CfgWatch
    Orch --> FlavourEng
    Orch --> DockMod & ZonesMod & WidgetsMod
    DockMod & ZonesMod & WidgetsMod --> Gfx
    WidgetsMod --> DataBus
    WidgetsMod --> NetProxy
    FlavourEng --> Gfx
    CfgWatch --> FlavourEng
```

### Process Boundaries & Memory Guarantees
| Process / Binary | Lifecycle | Memory Policy | Responsibilities |
| :--- | :--- | :--- | :--- |
| **`itsjustadock.exe`** (Core Runner) | Persistent user-session tray process (`Local\ItsJustADock.CoreRunner.<user-sid>` mutex) | ≤ 8 MB idle (all modules OFF); lazy GPU/module init & RAII teardown | Tray, hotkeys, fullscreen/EDID/VD monitoring, IPC server, active Dock/Zones/Widgets HWNDs, Data Bus, WinHTTP proxy, Config watcher |
| **`itsjustadock-settings.exe`** (Settings UI) | Spawned on demand (`--pipe <name>`); exits immediately on close | **0 MB RAM when closed** | Native WinUI 3 (`windows-reactor`) settings pages, 4-Flavour Gallery, live 60 Hz `PreviewPatch` streaming, comment-preserving TOML commits |
| **`ijad_shell_ext.dll`** (Shell Proxy) | Loaded on demand by `explorer.exe` only during File Explorer right-click | < 300 KB `cdylib`; zero Direct2D/Luau/WinUI imports | Implements `IExplorerCommand` + `IEnumExplorerCommand`; extracts `IShellItemArray` paths and dispatches one IPC message |

---

## 2. Cargo Workspace & Dependency Graph

The repository uses a single Cargo workspace enforcing strict **Hexagonal (Trait-Based)** boundaries and **`#![forbid(unsafe_code)]`** across all pure-logic crates.

```mermaid
flowchart BT
    Core["ijad-core (#![forbid(unsafe_code)])"]
    Flavour["ijad-flavour (#![forbid(unsafe_code)])"]
    Ipc["ijad-ipc (#![forbid(unsafe_code)] protocol)"]
    Config["ijad-config (#![forbid(unsafe_code)])"]
    Net["ijad-net (#![forbid(unsafe_code)])"]
    Win32["ijad-win32 (Audited unsafe + windows-bindgen + WinHTTP)"]
    Gfx["ijad-gfx (Audited unsafe: D2D/DComp/DWrite + Taffy)"]
    DataBus["ijad-databus (Audited unsafe: PDH/SMTC/WASAPI + rustfft)"]
    Dock["ijad-dock (#![forbid(unsafe_code)])"]
    Zones["ijad-zones (#![forbid(unsafe_code)])"]
    Widgets["ijad-widgets (#![forbid(unsafe_code)])"]
    ShellExt["ijad-shell-ext (cdylib, Audited COM unsafe)"]
    AppCore["apps/itsjustadock"]
    AppSettings["apps/itsjustadock-settings"]

    Flavour --> Core
    Config --> Core & Flavour
    Ipc --> Core
    Net --> Core
    Win32 --> Core & Ipc
    Gfx --> Core & Flavour & Win32
    DataBus --> Core & Win32
    Dock --> Core & Flavour & Config & Gfx
    Zones --> Core & Flavour & Config & Gfx
    Widgets --> Core & Flavour & Config & Gfx & DataBus & Net
    ShellExt --> Ipc & Win32
    AppCore --> Core & Flavour & Config & Ipc & Win32 & Gfx & DataBus & Net & Dock & Zones & Widgets
    AppSettings --> Core & Flavour & Config & Ipc
```

### Crate Inventory & Safety Boundaries

| Crate | `unsafe` Policy | Key Dependencies | Ownership |
| :--- | :--- | :--- | :--- |
| `crates/ijad-core` | `#![forbid(unsafe_code)]` | `thiserror`, `serde`, `jiff` | Domain types, traits (`WindowHost`, `FileOps`, `IconProvider`, `SensorSource`, `HttpTransport`, `Clock`), spring physics, magnification math, magnetic snap solver, monitor topology keys, WCAG math |
| `crates/ijad-flavour` | `#![forbid(unsafe_code)]` | `ijad-core`, `toml`, `zip` | 5-layer `ResolvedTheme` cascade, G2 Squircle Bezier solver, 4 built-in presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`), `.ijadflavour` hardened validator, WCAG AA verifier |
| `crates/ijad-config` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `toml`, `toml_edit`, `notify`, `notify-debouncer-full`, `blake3` | Portable vs machine-local TOML schemas, `bootstrap.toml` (`sync_root`), comment-preserving atomic writes, schema migrations (`v1 → vN`), hash-based anti-reload-loop, `.ijadprofile` packager |
| `crates/ijad-ipc` | `#![forbid(unsafe_code)]` | `ijad-core`, `serde`, `serde_json` | `protocol_version = 1` message enum, 4-byte framing codec, client/server trait definitions |
| `crates/ijad-net` | `#![forbid(unsafe_code)]` | `ijad-core`, `feed-rs 3.1`, `icalendar 0.17`, `jiff 1.1` | Host-Mediated HTTPS policy engine (domain allowlist, rate limiter, disk/memory ETag cache, fullscreen pause), RSS/Atom parser, `.ics` calendar/holiday parser, Open-Meteo adapter |
| `crates/ijad-win32` | **Audited `unsafe` + RAII** | `windows-core`, `windows-window`, `windows-registry`, `windows-threading`, `windows-result`, `windows-bindgen` | Safe RAII wrappers (`Drop`/`DropGuard`) for Win32/COM/Shell/WinHTTP: SDDL Named Pipes, `QueryDisplayConfig`, `SetWinEventHook`, `IVirtualDesktopManager`, `IFileOperation`, `IContextMenu3`, `IShellItemImageFactory`, `IApplicationActivationManager`, `SHAppBarMessage`, `WinHttpClient` |
| `crates/ijad-gfx` | **Audited `unsafe` + RAII** | `windows-canvas 0.101`, `windows-composition 0.101`, `windows-text 0.101`, `taffy 0.17`, `accesskit_windows` | Dual-layer `HostBackdropBrush` + Direct2D renderer, `CompositionPathGeometry` Squircle clip, `ID2D1DeviceContext5` SVG renderer, `IDWriteFactory5` private WOFF2 loader, `GenerationId` device-loss recovery, WARP off-screen test backend, 2-tier LRU bitmap cache |
| `crates/ijad-databus` | **Audited `unsafe` + RAII** | `ijad-win32`, `rustfft 6.2+` | Reference-counted Pub-Sub bus; CPU/RAM/Disk/Net/GPU/NPU user-mode collectors; WinRT SMTC event listener; WASAPI Loopback + SIMD FFT + `-70 dBFS` silence sleep; optional read-only HWiNFO `Global\HWiNFO_SENS_SM2` |
| `crates/ijad-dock` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-gfx`, `cfb 0.13` | Multi-Dock `[[docks]]` controller, 3-tier running state machine, Drag-and-Drop & Drop-to-Open logic, Folder Stacks, Breeze Auto De-Float logic, zero-`unsafe` pure-Rust Jump List (`cfb` + MS-SHLLINK) parser |
| `crates/ijad-zones` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-gfx`, `globset` | Desktop/Public/Portal virtual model, OneDrive anti-hydration policy, `globset` auto-routing engine + Manual Override + Catch-All, Roll-Up/Quick-Hide/Marquee/Clipboard state machines, Per-Virtual-Desktop filter |
| `crates/ijad-widgets` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-gfx`, `ijad-databus`, `ijad-net`, `mlua 0.12.2` | 8 built-in widgets, 5-layer Luau sandbox manager, Hybrid Declarative Taffy + Canvas primitive bridge, frozen `flavour.*` injection, `.d.luau` generator, error boundary cards |
| `crates/ijad-shell-ext` | **Audited COM `unsafe`** | `ijad-ipc`, `ijad-win32` | Ultra-thin `cdylib` (`ijad_shell_ext.dll`) implementing `IExplorerCommand` & `IEnumExplorerCommand` |
| `apps/itsjustadock` | Minimal glue | All core/module crates, `tracing`, `tracing-appender`, `i18n-embed` | Core Runner entrypoint, panic hook + emergency Explorer icon recovery, localization (`en-US`, `id-ID`), `--debug-overlay` |
| `apps/itsjustadock-settings` | Minimal glue | `windows-reactor 0.101`, `ijad-config`, `ijad-ipc`, `ijad-flavour` | Isolated WinUI 3 Settings application (framework-dependent on Windows App Runtime `2.6.x`) |

> **Design Note:** Isolating `WinHttpClient` inside `ijad-win32` behind `ijad_core::HttpTransport` keeps `ijad-net` 100% `#![forbid(unsafe_code)]` and enables deterministic unit tests for RSS, `.ics`, Open-Meteo, rate limits, and domain allowlists without touching live external servers in CI.

---

## 3. Threading, Concurrency & Event Loop Model

```mermaid
flowchart LR
    subgraph UI["UI / Shell Thread (COM STA — OleInitialize)"]
        Loop["windows-window 0.101 Event-Driven + On-Demand VSync Loop"]
        Render["Direct2D / DirectComposition Present & Hit-Test"]
        ShellUI["Tray + OLE DnD + IContextMenu3 + IFileOperation"]
    end

    subgraph IO["File & Icon Worker Pool (MTA)"]
        Icons["IShellItemImageFactory + WIC Decode (Anti-Hydration Guard)"]
        FSWatch["ReadDirectoryChangesW (150ms Debounce) + notify Config Watcher"]
        Jump["Read-Only Jump List (cfb) Parser"]
    end

    subgraph Bus["Data Bus & Sensor Workers (MTA)"]
        Sys["CPU/RAM/GPU/NPU/Disk/Net Timers (Paused on Fullscreen)"]
        SMTC["WinRT SMTC Event Subscriptions"]
        WASAPI["WASAPI Loopback + rustfft SIMD (-70 dBFS Sleep)"]
    end

    subgraph Net["Host-Mediated Net Worker (MTA)"]
        WinHTTP["WinHTTP HTTPS GET + Allowlist + Rate Limit + Cache"]
    end

    subgraph IPCThread["Named Pipe IPC Server (MTA)"]
        Pipe["SDDL Pipe Listener (Settings + ShellExt + 2nd Instance)"]
    end

    IO -- "mpsc Channel + PostMessageW(WM_APP_WAKE)" --> Loop
    Bus -- "Arc&lt;SensorSnapshot&gt; + PostMessageW" --> Loop
    Net -- "Cached Feed/ICS/Weather/Luau Response + PostMessageW" --> Loop
    IPCThread -- "IpcCommand / PreviewPatch + PostMessageW" --> Loop
```

### Concurrency Invariants
1. **Zero Tokio on the UI Thread:** The UI thread runs pure Win32 `STA` (`windows_core::init_sta` / `OleInitialize`). No blocking disk I/O, no network calls, and no synchronous `Sleep` calls ever execute on the UI thread.
2. **Wake-on-Demand Event Loop:** In steady state, `windows-window` sleeps at **0.0% CPU**. Background threads push typed events into a lock-free/bounded `mpsc` queue and call `PostMessageW(hControlWnd, WM_APP_WAKE, 0, 0)`. Only active springs/animations return `Ok(true)` for VSync (`DwmFlush`) pacing; once velocity & delta drop below `0.05 DIP`, the loop returns to sleep.
3. **Panic Isolation Across FFI:** Every Win32 callback (`WndProc`, `WinEventProc`, `EnumChildWindows`, COM vtable entry) catches panics (`catch_unwind` in debug/test; `panic = "abort"` in release) and triggers the registered emergency cleanup hook.

---

## 4. Graphics, Composition, Taffy & Multi-HIG Flavour Pipeline

### 4.1 Five-Layer Token Inheritance Cascade (`crates/ijad-flavour`)
Every visual change resolves through 5 deterministic layers into an immutable **`Arc<ResolvedTheme>`** swapped atomically across active modules:

1. **Layer 0 — Compiled Engine Defaults:** Guaranteed non-failing fallback values.
2. **Layer 1 — Active Flavour (`flavour.toml`):** Built-in (`fluent`, `glass`, `adwaita`, `breeze`) or validated `.ijadflavour` pack.
3. **Layer 2 — Reactive OS State:** Dark/Light (`UISettings`), Windows Accent Color, High Contrast (`SPI_GETHIGHCONTRAST`), Reduced Motion (`UISettings::AnimationsEnabled`), Transparency (`EnableTransparency`), Battery Saver (`GUID_POWER_SAVING_STATUS`).
4. **Layer 3 — Global User Overrides (`theme.toml`):** Mix-and-match overrides (e.g., `Glass` flavour with `auto_defloat = true` or `Segoe UI Variable`).
5. **Layer 4 — Per-Module / Per-Dock Overrides:** Fine-grained overrides per `[[docks]]`, Zone, or Widget.

**Mandatory OS Overrides (Layer 2 Enforcement):**
- **High Contrast ON:** Forces `blur_radius = 0.0`, `specular_rim = false`, opaque OS `GetSysColor` palette, and `2.0 DIP` borders across all 4 flavours.
- **Transparency OFF / Eco Downgrade:** Forces `blur_radius = 0.0` and elevates surface tint opacity to semi-solid frosted cards while preserving corner geometry (`Squircle` / `RoundedRect`).
- **Reduced Motion ON:** Replaces spring bounce/magnification oscillation with `0–80 ms` instant/crossfade transitions.

### 4.2 Dual-Layer Composition & Material Graph (`crates/ijad-gfx`)
Each overlay component owns an independent `WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` HWND with `DWMWA_USE_HOSTBACKDROPBRUSH = 17`:

- **Layer A — Backdrop `SpriteVisual`:**
  - When `blur_radius > 0.0` (`Fluent`, `Glass`, `Breeze`): `Compositor::CreateHostBackdropBrush()` → Composition Effect Graph (`GaussianBlurEffect(blur_radius)` → optional `SaturationEffect(1.35)` for `Glass` → optional `Luminosity` / `BlendEffect` + tiled `128×128` 2% noise for `Fluent` → `ColorSourceEffect(tint_color, tint_opacity)`).
  - When `blur_radius == 0.0` (`Adwaita` default, High Contrast, Transparency OFF): bypasses `HostBackdropBrush` completely using a zero-cost `CompositionColorBrush` (0 backdrop sampling overhead!).
  - **Clip Geometry:**
    - `corner_smoothing == 0.0` → `CompositionRoundedRectangleGeometry` (fast path).
    - `corner_smoothing > 0.0` (`Glass`, default `0.6`) → Pure-Rust **G2 Continuous-Curvature Squircle** cubic Bezier path converted into a size-cached `ID2D1PathGeometry` and bound to `Compositor::CreateGeometricClip` via `CompositionPathGeometry` (`IGeometrySource2DInterop`).
- **Layer B — Foreground `CompositionDrawingSurface` (`windows-canvas` + `windows-text`):**
  - Renders Direct2D specular rim (`ID2D1LinearGradientBrush` diagonal highlight for `Glass`), top-lit `1px` elevation stroke (`Fluent`), crisp `1px` frame (`Breeze`), icons (from 2-tier LRU cache), SVG UI glyphs via **`ID2D1DeviceContext5::CreateSvgDocument` & `DrawSvgDocument`** (Fluent System Icons MIT / Lucide ISC parameterized by `icon_stroke_width`), and **`D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`** typography.

### 4.3 Private In-Memory WOFF2 Font Loading
- `Fluent` uses OS-native **`Segoe UI Variable`** (0 KB bundled, 0 private fonts loaded).
- `Inter Variable` (~350 KB WOFF2, `Glass`/`Adwaita`), `Noto Sans Variable` (~320 KB WOFF2, `Breeze`), and `JetBrains Mono Variable` (~180 KB WOFF2, technical widgets with `tnum`) are bundled in package assets and **loaded lazily only when required** via:
  1. `IDWriteFactory5::UnpackFontFile` (OS-native WOFF2 Brotli unpacking — zero extra decoder crate)
  2. `IDWriteInMemoryFontFileLoader::CreateInMemoryFontFileReference`
  3. `IDWriteFontSetBuilder1::AddFontFile` → `IDWriteFontCollection1`
- Zero Administrator rights required; `C:\Windows\Fonts` is never modified; CJK/Arabic/Emoji fall back transparently to Windows system fonts.

### 4.4 GPU Device-Loss Recovery & Headless WARP Testing
- Every GPU resource (`ID3D11Device`, `ID2D1DeviceContext`, brushes, cached `ID2D1Bitmap1`, `ID2D1PathGeometry`, `ID2D1SvgDocument`) is tagged with a monotonic **`GenerationId(u64)`**.
- When `windows-canvas::present()` returns `Ok(false)` (`DXGI_ERROR_DEVICE_REMOVED` / `RESET` / `HUNG` / `D2DERR_RECREATE_TARGET`), `GfxContext` drops stale resources, rebuilds D3D11/D2D1 (falling back to WARP if hardware creation fails transiently), increments `GenerationId`, and repaints all visible HWNDs in < 100 ms.
- The identical Direct2D drawing code targets `windows-canvas`'s off-screen **WARP** surface in CI to render the **9-variant Golden Visual Matrix** (4 Flavours × Dark/Light + High Contrast).

---

## 5. Windows 11 Shell & Windowing Subsystems

### 5.1 `Win + D` Immunity State Machine (Windows 11 24H2+ Safe)
Because Windows 11 24H2+ owns `WorkerW` inside `Progman`, Zones and Widgets **never call `SetParent`**. Instead, `DesktopLayerController` runs a clean state machine driven by `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` and `WM_WINDOWPOSCHANGING`:

```mermaid
stateDiagram-v2
    [*] --> BottomAnchored
    BottomAnchored --> AboveProgman : Foreground becomes Progman / WorkerW (Win+D)
    AboveProgman --> BottomAnchored : Foreground becomes normal application HWND
    BottomAnchored --> BottomAnchored : WM_WINDOWPOSCHANGING (force SWP_NOZORDER unless drag/menu active)
    AboveProgman --> RebindProgman : WM_SETTINGCHANGE / TaskbarCreated
    RebindProgman --> BottomAnchored : Re-resolve Progman HWND dynamically
```

### 5.2 Hybrid Per-Monitor Fullscreen & Breeze Auto De-Float Detector
One shared event-driven window observer (`SetWinEventHook` on `EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE` filtered to foreground/maximized HWNDs, `EVENT_SYSTEM_MOVESIZEEND`) feeds **three** consumers with zero duplicate polling:
1. **Fullscreen Auto-Pause (< 200 ms):** Checks `SHQueryUserNotificationState()` + geometric `DWMWA_EXTENDED_FRAME_BOUNDS == rcMonitor` per monitor (ignoring `Progman`, `WorkerW`, `Shell_TrayWnd`, self, and `DWMWA_CLOAKED != 0`). Emits `FullscreenChanged { monitor_id, active }` to pause Data Bus timers, WASAPI FFT, WinHTTP refresh timers, and animations.
2. **Dock Intellihide:** Checks whether any non-cloaked visible window intersects a Dock's active rect on its monitor.
3. **Breeze Auto De-Float:** Checks whether any maximized (`IsZoomed`) or edge-snapped window touches the Dock edge on that monitor; transitions the Dock seamlessly between `floating` (`gap = 8 DIP`, rounded corners) and `defloated` (`gap = 0 DIP`, flush outer corners) with a 150 ms decelerate curve.

### 5.3 Physical Monitor EDID & Per-Virtual-Desktop Pinning
- **EDID Resolution:** Calls `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)` → maps `DISPLAYCONFIG_SOURCE_DEVICE_NAME.viewGdiDeviceName` to `MONITORINFOEXW.szDevice` → extracts `DISPLAYCONFIG_TARGET_DEVICE_NAME.monitorDevicePath` (stable hardware key) and `monitorFriendlyDeviceName`. Computes a sorted SHA/BLAKE3 **Topology Fingerprint** of currently attached EDIDs so docking/undocking switches layout profiles automatically.
- **Per-Virtual-Desktop Pinning (`v1.0`):** Each Zone and Widget stores `virtual_desktops: VirtualDesktopScope` (`All` [default] or `Pinned(Vec<Guid>)`). Using 100% public **`IVirtualDesktopManager`** (`GetWindowDesktopId` / `IsWindowOnCurrentVirtualDesktop`), an observer detects desktop switches (reactively on focus/foreground change + lightweight check when pinned items exist) and toggles `ShowWindow(SW_SHOWNOACTIVATE / SW_HIDE)` on pinned HWNDs while `All` items stay visible natively via `WS_EX_TOOLWINDOW`.

---

## 6. Module Internals

### 6.1 Multi-Monitor Dock Engine (`crates/ijad-dock`)
- **Multi-Instance Model (`[[docks]]`):** Core Runner instantiates one `DockInstance` (its own headroom HWND + optional 2 px Edge Trigger HWND + Taffy tree) per enabled entry in `docks.toml` bound to a currently connected monitor (or `"primary"` / `"follow_cursor"`). If `mirror_from = "<id>"` is set, items mirror the source Dock live while keeping independent edge, monitor, layering (`Floating`, `Intellihide`, `AppBar` via `SHAppBarMessage`, `DesktopOnly`), and Flavour overrides.
- **Icon & Store Pipeline:** `IShellLinkW` resolves `.lnk` target + icon location first; `IShellItemImageFactory::GetImage(256×256, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)` extracts crisp icons; Store/MSIX apps resolve via `FOLDERID_AppsFolder` (`PKEY_AppUserModel_ID`) prioritizing `unplated`/`lightunplated` assets and launch via `IApplicationActivationManager::ActivateApplication`.
- **3-Tier Running Matcher:** (1) Process token AUMID (`GetApplicationUserModelId`), (2) `ApplicationFrameHost.exe` child `CoreWindow` PID unwrapping via `EnumChildWindows`, (3) `SHGetPropertyStoreForWindow` + `QueryFullProcessImageNameW` (opened strictly with `PROCESS_QUERY_LIMITED_INFORMATION`).
- **Safe Pure-Rust Jump Lists Parser (`v1.0`):**
  - Reads `%APPDATA%\Microsoft\Windows\Recent\AutomaticDestinations\{crc64_appid}.automaticDestinations-ms` via `cfb 0.13` (zero `unsafe`) and parses embedded `MS-SHLLINK` binary streams + `DestList` header (handling Windows 10/11 v3/v4 stream structures) with strict slice bounds checks and a 2 MB file cap.
  - Runs asynchronously on the I/O worker when right-clicking a Dock item (cached by file mtime). If the AppID hash is unmatched or the stream structure is unrecognized, returns an empty Jump List silently with zero errors.

### 6.2 Out-of-Process Desktop Zones Engine (`crates/ijad-zones`)
- **Reversible Explorer Icon Toggle:** Locates `SHELLDLL_DefView` → `SysListView32`; verifies `IsWindowVisible` before sending `WM_COMMAND 0x7402`; persists `explorer_icons_hidden_by_app = true` in `%LOCALAPPDATA%\ItsJustADock\runtime_state.toml`. Unconditionally restored on disable, graceful exit (if configured), `std::panic::set_hook`, and uninstall.
- **Directory Virtualization & Anti-Hydration:** Merges `SHGetKnownFolderPath(FOLDERID_Desktop)` (OneDrive KFM-aware) + `FOLDERID_PublicDesktop` + Folder Portals; watches each root via overlapped `ReadDirectoryChangesW` (150 ms debounce). Before calling `IShellItemImageFactory`, checks `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE`—if any bit is set, restricts strictly to `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` + cloud overlay glyph.
- **Auto-Routing Engine (`globset`):** Deterministic pure-Rust rule matcher (`extensions`, `glob` patterns, `item_kind`), evaluating top-to-bottom (`first-match wins`), bypassed by explicit `manual_overrides` (file paths pinned by user drag) and backed by a mandatory `catch_all_zone_id`.
- **Shell File Operations:** All cross-folder drops, deletes, pastes, and `F2` inline renames execute through COM **`IFileOperation`** (`FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE`); right-click menus invoke **`IContextMenu3`**; drag-out builds Shell `IDataObject` via `IShellItemArray::BindToHandler(BHID_DataObject)` + `DoDragDrop`.
- **Quick-Hide:** Global `RegisterHotKey` + Tray + empty Zone double-click + optional mouse-only `Raw Input` (`WM_INPUT`, `RIDEV_INPUTSINK` on `HID_USAGE_GENERIC_MOUSE` button flags only—zero `WH_MOUSE_LL`, verifying cursor hit against `SHELLDLL_DefView`/`Progman`).

### 6.3 Widgets, Shared Data Bus, Host-Mediated HTTPS & Luau (`crates/ijad-widgets`, `ijad-databus`, `ijad-net`)
- **Shared Data Bus (`ijad-databus`):** Reference-counted `TopicId` registry (`Cpu`, `Ram`, `Disk`, `Net`, `Gpu`, `Npu`, `MediaSmtc`, `AudioSpectrum`, `HwInfoOptional`). Refcount `0 → 1` starts the collector; `1 → 0` stops it immediately. Publishes `Arc<SensorSnapshot>` to subscribed native and Luau widgets.
- **Host-Mediated HTTPS Proxy (`ijad-net` + `ijad-win32::WinHttpClient`):**
  - Strictly `HTTPS GET` (redirects validated against the same domain allowlist; TLS verification mandatory; no cookies/tracking headers; hard response body cap 2 MB; timeout 10 s).
  - Enforces per-domain token-bucket rate limits (default max 1 req/min per feed/widget), conditional ETag/`If-Modified-Since` local disk cache (`%LOCALAPPDATA%\ItsJustADock\cache\net\`), and automatic suspension during Fullscreen Auto-Pause.
  - Feeds three first-party consumers and permissioned Luau widgets:
    1. **News Feed Widget (`feed-rs 3.1`):** Parses RSS 0.x/1.0/2.0, Atom, JSON Feed; strips HTML tags safely into plain title/excerpt text; opens sanitized `https://` links via `ShellExecuteExW`.
    2. **Calendar & Local Holidays Widget (`jiff 1.1` + `icalendar 0.17`):** Loads bundled offline regional `.ics` assets (e.g., `assets/calendars/id-ID.ics` for Indonesia National Holidays & *Cuti Bersama*, `en-US.ics`, etc.) + local user `.ics` files + optional user-approved `.ics` URLs via `ijad-net`, resolving recurrences and local timezone accurately via `jiff`.
    3. **Weather Widget:** Optional Open-Meteo JSON endpoint using user-entered coordinates/city (zero OS GPS polling).
- **8 Built-in Widgets:** Clock & Date (`jiff`), Calendar & Local Holidays (`jiff` + `icalendar`), News Feed (`feed-rs`), System Monitor (`DataBus`), Media Controls (`SMTC`), Audio Visualizer (`WASAPI` + `rustfft` + `-70 dBFS` sleep), Weather (opt-in `ijad-net`), Quick Notes (local atomic Markdown/TOML).
- **5-Layer Sandboxed Luau Engine (`mlua 0.12.2` / Luau `0.740`):**
  - `Lua::new_with(StdLib::ALL_SAFE, ...)` → `lua.sandbox(true)` → `set_memory_limit(4..8 MB)` → `set_interrupt` (5 ms wall-clock watchdog terminating infinite loops even inside `pcall`/coroutines) → directory-jailed `Require`.
  - Injects frozen (`table.freeze`) `flavour` tokens (`flavour.id`, `mode`, `colors`, `radii`, `fonts`, `spacing`) and capability-gated APIs declared in `manifest.toml` (`data.*`, `media.*`, `net.get(url)`).
  - Evaluates `view(state, flavour)` → declarative Taffy node tree + safe Direct2D `canvas` command list (`fill_rect`, `rounded_rect`, `circle`, `arc`, `polyline`, `bar_spectrum`), wrapped in a per-widget error boundary card and hot-reloaded in < 50 ms on `main.luau` save.

---

## 7. Configuration, TOML Schemas & Cloud/Git Sync Architecture

### 7.1 Directory Layout (Portable Sync vs Machine-Local Split)
To enable conflict-free **Cloud Folder Sync** (OneDrive, Google Drive, Dropbox, Syncthing) and **Git Dotfiles Sync** across PCs with different monitor setups:

1. **Local Bootstrap (`%LOCALAPPDATA%\ItsJustADock\bootstrap.toml`, never synced):**
   ```toml
   schema_version = 1
   machine_id = "pc-workstation-a7f3"   # Editable friendly machine slug
   sync_root = "C:\\Users\\Alice\\OneDrive\\Apps\\ItsJustADock" # Optional; defaults to %APPDATA%\ItsJustADock\config
   ```
   *(In Portable Mode, `portable.flag` beside `itsjustadock.exe` forces both bootstrap and config under `./data/`.)*

2. **Portable Sync Root (`<sync_root>/` — safe to sync via OneDrive/Git):**
   - `app.toml` — `schema_version`, `locale`, enabled modules, `active_flavour`, `accent_source`, fullscreen whitelist, global hotkeys.
   - `theme.toml` — user Layer-3 global Flavour overrides (mix-and-match toggles: blur, smoothing, auto-defloat, font, custom accent).
   - `docks.toml` — logical Dock definitions (`id`, `label`, `mirror_from`, `items = [...]`, per-dock style overrides). Missing local executables on another synced PC are flagged cleanly as unavailable without being deleted from the shared file.
   - `zones-rules.toml` — reusable Zone definitions (`id`, `title`, `kind = "desktop" | "portal"`, `auto_rules`, `manual_overrides`, `catch_all`).
   - `widgets.toml` — logical Widget definitions (Calendar region/ICS list, News RSS feed URLs, Weather location, Luau widget configs & approved `allowed_domains`, Quick Notes content).
   - `flavours/` — user-imported declarative `.ijadflavour` directories.
   - `widgets/` — user-installed Luau `.ijadwidget` directories.

3. **Machine-Local Layout (`<sync_root>/machines/<machine_id>.toml`):**
   - Stores hardware-specific monitor EDID topology profiles (`[topologies.<fingerprint>]`), binding each `dock_id`, `zone_id`, and `widget_id` to its physical `monitor_device_path`, relative DIP coordinates, edge, layering mode, roll-up state, and `virtual_desktops` GUID pin list.

### 7.2 Key Concrete TOML Schema Excerpts

```toml
# app.toml (Portable)
schema_version = 1
locale = "auto"                # "auto" | "en-US" | "id-ID"
active_flavour = "fluent"      # "fluent" | "glass" | "adwaita" | "breeze" | custom id
color_mode = "auto"            # "auto" | "dark" | "light"

[modules]
dock = true
zones = false
widgets = true

[fullscreen_pause]
enabled = true
scope = "per_monitor"          # "per_monitor" | "all_monitors"
whitelist_exes = ["obs64.exe"]

[hotkeys]
toggle_dock = "Win+Alt+D"
quick_hide_zones = "Win+Alt+Z"
open_settings = "Win+Alt+Comma"
```

```toml
# docks.toml (Portable — Independent Multi-Monitor Docks)
schema_version = 1

[[docks]]
id = "main-dock"
label = "Primary Dock"
# Optional: mirror_from = "main-dock"

[[docks.items]]
kind = "aumid"
aumid = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"

[[docks.items]]
kind = "separator"

[[docks.items]]
kind = "folder_stack"
path = "known:Downloads"
view = "grid"
```

```toml
# machines/pc-workstation-a7f3.toml (Machine-Local EDID Bindings)
schema_version = 1

[topologies."edid_hash_dual_27_14".docks."main-dock"]
monitor_target = "edid:\\\\?\\DISPLAY#GSM5B9F#..."  # or "primary" | "follow_cursor"
edge = "bottom"
layer = "intellihide"          # "intellihide" | "appbar" | "desktop"
auto_defloat = true            # Breeze behavior mix-and-match override
```

```toml
# flavour.toml (Inside built-in preset or .ijadflavour pack)
schema_version = 1
id = "glass"
name = "Glass"
author = "ItsJustADock Contributors"
license = "MPL-2.0"

[geometry]
corner_radius_sm = 8.0
corner_radius_md = 14.0
corner_radius_lg = 20.0
corner_smoothing = 0.6         # 0.0 = RoundedRect, 0.6 = G2 Squircle
dock_floating_gap = 10.0

[material]
blur_radius = 28.0
saturation = 1.35
specular_rim = true
noise_opacity = 0.0
auto_defloat_default = false

[typography]
ui_font = "Inter Variable"
mono_font = "JetBrains Mono Variable"
icon_set = "lucide"
icon_stroke_width = 1.5

[motion]
kind = "spring"                # "spring" | "bezier"
stiffness = 380.0
damping = 28.0
magnification_default = true
magnification_scale = 1.55

[palette.dark]
surface_tint = "#1A1C222E"     # RRGGBBAA
text_primary = "#FFFFFF"
text_secondary = "#C8CCD4"
accent = "#4DA3FF"
border = "#FFFFFF38"

[palette.light]
surface_tint = "#F6F8FC38"
text_primary = "#14161A"
text_secondary = "#454A54"
accent = "#0066CC"
border = "#0000001F"
```

### 7.3 Durability & Anti-Reload-Loop Mechanics
- **Reads:** Fast deserialization via `toml 1.2.3`.
- **Writes:** Mutate existing documents in-place via **`toml_edit 0.25.21`** (preserving `# comments` and formatting) → compute BLAKE3 hash and store in `last_written_hashes[path]` → write `<file>.tmp` in same directory → `sync_all()` → atomic `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`.
- **Hot-Reload:** `notify 9.0.1` + `notify-debouncer-full 0.7.0` (120 ms debounce) hashes modified file; if hash equals `last_written_hashes[path]`, skips reload (zero loop); on parse error, keeps last-known-good state and emits a tray diagnostic citing filename + `toml_edit::Span` line number.

---

## 8. IPC Protocol Specification (`protocol_version = 1`)

- **Endpoint:** `\\.\pipe\itsjustadock-<user-sid>-v1` (UTF-16 wide string).
- **Security:** Created with an explicit **SDDL Security Descriptor** (`D:(A;;GA;;;OW)(A;;GA;;;<user-sid>)` — owner/active user full access only, denying all other local users and low-integrity sandboxes).
- **Framing:** `[u32 little-endian payload_len (max 1 MiB)][UTF-8 JSON payload]`.

```json
{
  "protocol_version": 1,
  "id": 42,
  "kind": "preview_patch",
  "payload": {
    "target": "flavour",
    "active_flavour": "glass",
    "overrides": { "blur_radius": 24.0, "auto_defloat": true }
  }
}
```

### Message Categories
| Direction | Message `kind` | Behavior |
| :--- | :--- | :--- |
| Settings / ShellExt / CLI → Core | `command` | `SetModuleEnabled`, `SetActiveFlavour`, `PinToDock { dock_id, path }`, `CreateFolderPortal { path }`, `QuickHideZones`, `ReloadConfig`, `FocusSettings`, `Shutdown` |
| Settings → Core | `preview_patch` | Throttled up to **60 Hz** ephemeral in-memory `ResolvedTheme`/layout patch; reverted automatically if Settings disconnects without committing |
| Core → Settings | `state_snapshot` | Connected monitors (`monitorDevicePath`, friendly names, DPI), active module RAM/status, hotkey conflict flags, installed flavours/widgets, Luau error cards |
| Core → Settings | `event` | Live notifications (`MonitorsChanged`, `FlavourApplied`, `ConfigError { file, line, msg }`, `HotkeyConflict`) |

---

## 9. Security Boundaries, Dual Packaging & Test Architecture

### 9.1 Security Threat Boundaries
| Surface | Threat | Enforced Control |
| :--- | :--- | :--- |
| **Luau Widgets** | Infinite loop, OOM, filesystem escape, unauthorized network | 5-layer `mlua` sandbox (`StdLib::ALL_SAFE`, `sandbox(true)`, 4–8 MB cap, 5 ms `set_interrupt`, directory-jailed `Require`, explicit `manifest.toml` permissions) |
| **`.ijadflavour` Packs** | Code execution, zip-slip, zip-bomb, SVG script/SSRF, GPU DoS | 100% declarative allowlist (`flavour.toml`, fonts, `.svg`, `preview.png`), zip-slip/symlink rejection, ≤ 10 MB / ≤ 100 files, Direct2D SVG (no `<script>`/external fetch), numeric clamping (`blur 0..=48`, `smoothing 0..=1`) |
| **Host-Mediated HTTPS** | Tracking, SSRF, runaway bandwidth, fullscreen stutter | WinHTTP `HTTPS GET` only, strict `allowed_domains` (redirects re-checked), TLS validation, 2 MB cap, rate limiter, disk cache, fullscreen auto-pause, zero cookies |
| **Jump Lists (`cfb`)** | Malformed/crafted `.automaticDestinations-ms` binary | Pure Rust `#![forbid(unsafe_code)]`, 2 MB file size limit, checked slice indexing, read-only, silent fallback |
| **OneDrive Cloud Files** | Unwanted multi-GB cloud hydration | Check `RECALL_ON_DATA_ACCESS | RECALL_ON_OPEN | OFFLINE` before shell image queries; enforce `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` |
| **AV & Anti-Cheat** | False positives or game bans | Zero DLL injection, zero `WH_MOUSE_LL`/`WH_KEYBOARD_LL`, zero Ring-0, zero UPX, minimum `PROCESS_QUERY_LIMITED_INFORMATION` |

### 9.2 Dual Packaging & Signing Pipeline
Built identically for **`x86_64-pc-windows-msvc`** and **`aarch64-pc-windows-msvc`** from one CI release workflow:

1. **Track A — Microsoft Store MSIX Bundle (`--features store-build`):**
   - Packaged via Microsoft **`winapp pack`**; declares minimal capabilities (`runFullTrust` + standard `internetClient` for opt-in News/Weather/ICS widgets; zero `unvirtualizedResources`), `Windows.ApplicationModel.StartupTask`, and registers `ijad_shell_ext.dll` (`desktop4:ExplorerCommandHandler`).
   - Framework-dependent on **Windows App Runtime `2.6.x`** (~5–10 MB bundle). Internal update check compiled out. Automatically re-signed by Microsoft Store (**USD 0** registration & instant SmartScreen trust).
2. **Track B — Win32 Installer + Sparse Package (`GitHub Releases` & `winget-pkgs`):**
   - Per-user **Inno Setup** installer (`/VERYSILENT /SUPPRESSMSGBOXES`), bundling an optional **Sparse Package** (`winapp init --exe ... --sparse`) to enable Windows 11 `IExplorerCommand` on Win32 installs, signed via **SignPath Foundation** free OSS HSM Authenticode in GitHub Actions.
   - Auto-published to `microsoft/winget-pkgs` via `wingetcreate update` declaring `PackageDependencies: Microsoft.WindowsAppRuntime.2.6`, alongside a standalone **Portable `.zip`** release (`portable.flag`).

### 9.3 Three-Tier Verification Architecture (Dual-Arch Windows CI)
Every PR runs natively on **`windows-latest` (x64)** AND **`windows-11-arm` (ARM64)** with Cargo 1.100 `min-publish-age` + `cargo deny check`:
- **Tier 1 (Unit & Property Tests, < 10 s):** Spring physics, magnification, magnetic snap, Squircle closure/symmetry, WCAG AA ≥ 4.5:1 across all 4 Flavours × Dark/Light, `globset` auto-routing, `.ijadflavour` zip-slip/zip-bomb tests, Jump List fuzz corpora, `feed-rs`/`icalendar`/`jiff` mock-transport tests, `toml_edit` comment preservation & schema migrations, Luau hostile-script (`pcall` infinite loop + OOM) sandbox tests.
- **Tier 2 (Headless Windows Integration & WARP Visual Tests):**
  - Off-screen Direct2D **WARP** golden PNG regression matrix (**4 Flavours × Dark/Light + High-Contrast = 9 snapshots** at 100% & 150% DPI), verifying private WOFF2 fonts & Direct2D SVG glyphs.
  - Real SDDL Named Pipe IPC round-trips, `notify` anti-reload-loop tests, and **Win32 Handle & Memory Leak Regression** asserting stable `GetProcessHandleCount` and bounded `PrivateUsage` across 500 WARP frames + 100 Luau cycles + 50 IPC sessions.
- **Tier 3 (Physical Windows 11 Pre-Release QA):** Real hardware validation on `x64` & `ARM64` for `HostBackdropBrush`, `Win + D` on 24H2+, mixed-DPI HDMI/USB-C hot-plug, Virtual Desktop switching, OneDrive online-only files, borderless fullscreen anti-cheat games, Breeze Auto De-Float, and 24-hour soak stability.
