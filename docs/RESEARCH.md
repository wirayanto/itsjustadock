# ItsJustADock — Comprehensive Technical & Product Research

> **Status:** Approved & Locked (Baseline for PRD, Technical Design, `AGENTS.md`, and Build Plan)  
> **Target Platform:** Windows 11 (`22H2` / `24H2+`, native `x86_64` & `ARM64`)  
> **License:** Mozilla Public License 2.0 (`MPL-2.0`)  
> **Verification Baseline:** December 2026 (`Rust 1.100.1` Edition 2024, `windows-rs 0.101.0`, `taffy 0.17.0`, `mlua 0.12.2` / Luau `0.740`, `toml 1.2.3` / `toml_edit 0.25.21`, `notify 9.0.1`, Windows App Runtime `2.6.4`)  
> **Coverage:** 120 Research Topics across 12 Categories

---

## Executive Summary

**ItsJustADock** is an open-source, native Windows 11 desktop utility styled after **Microsoft PowerToys** that unifies three historically fragmented customization categories into a single lightweight, modular, anti-cheat-safe Rust engine:

1. **Dock** (RocketDock-class floating edge launcher with native Windows 11 backdrop glass, 60–144 FPS spring physics, smart auto-hide, and full Microsoft Store/MSIX support).
2. **Desktop Zones** (Stardock Fences-class desktop icon organization and Folder Portals implemented completely **out-of-process** with zero DLL injection into `explorer.exe`).
3. **Widgets** (Rainmeter-class lightweight desktop widgets backed by a centralized **Shared Data Bus**, pure user-mode sensors, and a 5-layer sandboxed **Luau** scripting runtime).
4. **Multi-HIG Desktop Flavours** (4 built-in, trademark-safe visual & behavioral desktop flavours—**`Fluent`**, **`Glass`**, **`Adwaita`**, and **`Breeze`**—plus 100% declarative community `.ijadflavour` packs, all rendered natively on Windows 11).

Existing Windows desktop customization tools fail users on at least one critical axis: legacy C++/GDI utilities break on mixed-DPI 4K monitors and modern MSIX apps; WebView2/Electron-based overlays suffer severe RAM bloat and out-of-memory spikes; and DLL-injection mods risk crashing `explorer.exe` after Windows 11 feature updates or triggering antivirus and kernel anti-cheat conflicts. ItsJustADock resolves all three failure modes by combining **Rust 1.100+**, **`windows-rs 0.101` focused crates**, **DirectComposition + Direct2D + DirectWrite**, **Taffy 0.17**, and strict **out-of-process Windows 11 public APIs**.

---

## Locked Architectural Decisions Summary

| Area | Locked Decision | Rationale |
| :--- | :--- | :--- |
| **Product Identity & License** | `ItsJustADock`, licensed under **MPL-2.0** | File-level weak copyleft; compatible with Microsoft Store MSIX and MIT/Apache-2.0/BSD/ISC/Zlib/OFL crates; GPL/AGPL banned via `cargo-deny`. |
| **Target OS & Architectures** | Windows 11 only (`22H2`/`24H2+`), native `x86_64-pc-windows-msvc` & `aarch64-pc-windows-msvc` | Enables modern Windows 11 APIs (`HostBackdropBrush`, `IExplorerCommand`, `Segoe UI Variable`) and native Copilot+ ARM64 support. |
| **Core Stack Versions** | Latest stable baseline: Rust `1.100.1+` (Edition 2024), `windows-rs 0.101.0` focused crates + `windows-bindgen`, `taffy 0.17.0`, `mlua 0.12.2` (Luau `0.740`), `toml_edit 0.25.21`, `notify 9.0.1` | Fast compile times via focused crates, native UTF-8 DirectWrite (`windows-text`), built-in WARP & device-loss detection (`windows-canvas`), Cargo `min-publish-age`. |
| **Resource Budget Philosophy** | Pragmatic UX-first efficiency: keep footprint minimal without artificial 0-MB hacks that degrade smoothness | Targets: Core Runner ≤ 8 MB, Dock ≤ 20 MB, Zones ≤ 30 MB, Widgets ≤ 35 MB, fullscreen auto-pause < 200 ms, Settings UI = 0 MB when closed. |
| **Process & Threading Model** | PowerToys pattern: Core Runner (`Win32 STA` UI loop, **zero Tokio on UI thread** + `MTA` workers) + isolated `itsjustadock-settings` process + SDDL-locked **Named Pipes** IPC | Prevents COM STA/OLE deadlocks, guarantees 0 MB RAM when Settings is closed, and prevents cross-user IPC spoofing. |
| **Backdrop & Rendering** | `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) + `Windows.UI.Composition` (`CreateHostBackdropBrush`) + `windows-canvas` / `windows-text` (`GRAYSCALE` text AA) | Only official Windows 11 API that stays blurred on unfocused (`WS_EX_NOACTIVATE`) overlays, supports animated clips, and appears in OBS/screenshots. |
| **Window Topology & `Win + D`** | Per-component `HWND` (`WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`); Zones/Widgets at `HWND_BOTTOM` + `WM_WINDOWPOSCHANGING` + `SetWinEventHook` | Immune to Windows 11 24H2+ `Progman`/`WorkerW` changes; zero `SetParent` hacks; automatic display across all Virtual Desktops; minimal VRAM. |
| **Auto-Hide & Fullscreen** | 2 px **Edge Trigger HWND** + hybrid per-monitor fullscreen detector (`SHQueryUserNotificationState` + `DWMWA_EXTENDED_FRAME_BOUNDS`) | Zero `WH_MOUSE_LL`/`WH_KEYBOARD_LL` hooks (eliminates AV/anti-cheat flags) and < 200 ms auto-pause even on borderless fullscreen games/videos. |
| **Multi-Monitor Layout** | `PerMonitorV2` DPI, DIP coordinates relative to physical monitor EDID (`QueryDisplayConfig` `monitorDevicePath`) with topology profiles | Resilient to GDI `\\.\DISPLAYx` renumbering during docking/undocking and sleep/wake cycles. |
| **Desktop Zones Safe Path** | Reversible Explorer icon toggle (`WM_COMMAND 0x7402`), `SHGetKnownFolderPath` (OneDrive KFM-aware), strict **anti-hydration** checks, `IFileOperation` + `IContextMenu3` | Zero DLL injection, never downloads OneDrive cloud-only files, integrates with Recycle Bin, `Ctrl+Z` Undo, and UAC. |
| **Widgets & Scripting** | Centralized **Shared Data Bus** (100% user-mode sensors incl. GPU & NPU, event-driven SMTC, WASAPI Loopback + `rustfft` with silence auto-sleep) + 5-layer **Luau** sandbox + Hybrid Taffy/Canvas API | Zero Ring-0 kernel drivers (100% anti-cheat safe), stops infinite loops inside `pcall`/coroutines within 5 ms, and provides `.d.luau` editor typings. |
| **Settings UI** | **`windows-reactor` (WinUI 3)** in isolated `apps/itsjustadock-settings` (framework-dependent on Windows App Runtime `2.6.x`), native Windows 11 styling | Authentic PowerToys/Win11 UX, built-in accessibility/IME, ~5–10 MB Store/Winget footprint, isolated risk built in Phase 4. |
| **Multi-HIG Desktop Flavours** | 4 built-in flavours (**`Fluent`**, **`Glass`**, **`Adwaita`**, **`Breeze`**) with Dark/Light/High-Contrast, 3 lazy-loaded private OFL WOFF2 fonts, mix-and-match modular tokens, and declarative `.ijadflavour` packs | Expressive cross-HIG aesthetics natively on Windows 11 with 100% Microsoft Store trademark/IP compliance and zero executable code in theme packs. |
| **Distribution & Signing** | Dual packaging via **`winapp` CLI**: Microsoft Store **MSIX Bundle** (`x64`+`ARM64`, free registration & free Store signing) + **Inno Setup Win32 Installer** (+ Sparse Package) via GitHub Releases & `winget-pkgs` signed via **SignPath Foundation** | Instant SmartScreen trust via Store MSIX + power-user Winget/portable support at zero certificate cost for open-source maintainers. |
| **CI & Engineering Quality** | Native dual-arch GitHub Actions (`windows-latest` x64 + `windows-11-arm` ARM64), `cargo fmt`, `clippy -D warnings`, `cargo test` (incl. WARP 9-matrix visual snapshots & handle-leak checks), `cargo deny`, Cargo `min-publish-age` | Enforces MPL-2.0, supply-chain hygiene, ARM64 runtime parity, and visual regression safety automatically on every PR. |

---

## Rejected & Disqualified Approaches (Anti-Patterns)

To prevent regression during implementation and AI-assisted development, the following approaches are permanently disqualified:

- **DLL injection into `explorer.exe` (`CreateRemoteThread`, `WriteProcessMemory`, shell hooking):** Causes Explorer crashes across Windows 11 updates and triggers AV/anti-cheat bans.
- **`SetParent` to `WorkerW`:** Broken by Windows 11 24H2+ `Progman` raised desktop architecture and destroyed on wallpaper/theme changes.
- **`DWMWA_SYSTEMBACKDROP_TYPE` on Dock/Zones/Widgets:** Degrades to an opaque flat surface whenever unfocused (`WS_EX_NOACTIVATE`). Reserved exclusively for the focused Settings window.
- **Undocumented `SetWindowCompositionAttribute`:** Ignores rounded corner regions, renders black in GDI captures, and lacks OS stability guarantees.
- **Fullscreen transparent overlay canvas:** Causes VRAM waste on 4K displays and click-swallowing regressions.
- **Global low-level hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`):** Causes system-wide input stutter under load and triggers AV/anti-cheat heuristics.
- **Ring-0 kernel sensor drivers (`WinRing0`) or binary packers (`UPX`):** Blocked by Vanguard/EAC/BattlEye and flagged by Windows Defender.
- **ClearType text antialiasing on per-pixel alpha Direct2D surfaces:** Produces severe RGB color fringing; must use `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`.
- **Tokio or blocking I/O on the Win32 UI STA thread:** Causes COM STA/OLE deadlocks and frame drops.
- **`std::fs::rename`/`remove_file` for user file operations in Zones:** Bypasses Windows Recycle Bin, Explorer `Ctrl+Z` Undo stack, conflict dialogs, and UAC.
- **Third-party OS trademarks or copyrighted assets ("macOS", "Apple", "Finder", `SF Pro`, `SF Symbols`, LGPL/CC-BY-SA icon sets):** Violates Microsoft Store Policy v7.20 Section 11.2 or MPL-2.0 compatibility.
- **In-process WinUI 3 Settings UI:** XAML runtime cannot be cleanly unloaded from Core Runner RAM once initialized.

---

## Category 1: Product Landscape, Competitors & User Research (Topics 1–10)

### 1. Windows Dock Benchmarks
- **RocketDock:** Lightweight and iconic, but abandoned (32-bit, non-DPI-aware, broken on 4K displays, incompatible with Microsoft Store/MSIX apps).
- **Winstep Nexus (v25.6):** Active with a free tier, but relies on legacy Win32/GDI aesthetics and paywalls advanced customization behind Nexus Ultimate.
- **MyDockFinder (Steam):** Smooth macOS-style animations, but paid, closed-source, and known to conflict with screen capture utilities and fullscreen detection.
- **Seelen UI (v2.4+):** Modern Microsoft Store overlay competitor, but built on **Tauri + WebView2** (Edge browser engine). Requires 4 GB minimum / 8 GB recommended RAM and experienced severe OOM freeze regressions (`#1081`) attributable to WebView2 scaling.
- **Opportunity:** Deliver the first open-source native Rust/Direct2D Dock with authentic Windows 11 glass, full Store/MSIX support, and a fraction of WebView2's memory footprint.

### 2. Desktop Organizer Benchmarks
- **Stardock Fences 6 (v6.20–6.44):** Feature benchmark (roll-up, quick-hide, folder portals, auto-rules), now priced at USD 9.99/year subscription or USD 29.99 perpetual. Because it hooks into the Windows Shell (`explorer.exe`), Windows 11 25H2 users still report multi-monitor right-click freezes, 60-second icon refresh glitches, and antivirus blocks (e.g., Bitdefender).
- **iTop Easy Desktop & DesktopOK:** iTop bundles promotional bloatware; DesktopOK only saves/restores icon positions without visual container zones.
- **Opportunity:** Provide free, open-source, ad-free Desktop Zones that can never destabilize `explorer.exe`.

### 3. Desktop Widget Engine Benchmarks
- **Rainmeter:** Flexible and popular, but uses legacy C++/GDI+, verbose `.ini` syntax, duplicated sensor polling across independent skins, and suffered `Win + D` hiding regressions on Windows 11 24H2+ (`rainmeter#377`).
- **YASB (Yet Another Status Bar):** Clean CSS styling for power users, but limited to edge status bars and also affected by Windows 11 24H2 `Win + D` behavior (`yasb#62`).
- **Windows 11 Built-in Widgets Board:** Heavy WebView2 MSN news feed largely ignored by desktop enthusiasts.
- **Windhawk:** Powerful, but relies on DLL injection into `explorer.exe`, requiring caution around game anti-cheat systems and Windows feature updates.
- **Opportunity:** Combine a centralized Shared Data Bus, Lively-grade fullscreen auto-pause, and sandboxed Luau scripting.

### 4. Microsoft PowerToys Architecture & UX Study
Microsoft PowerToys earns trust on Windows 11 through four documented patterns adopted directly by ItsJustADock:
1. Thin **Core Runner** owning system tray, single-instance mutex, global hotkeys, and modular lifecycle.
2. **Separate-process Settings UI** communicating over bidirectional **Windows Named Pipes** (`TwoWayPipeMessageIPC`) + config files.
3. **Ultra-thin COM Shell Extension** (`IExplorerCommand`) that forwards paths via IPC rather than executing heavy logic inside `explorer.exe`.
4. Native **Fluent 2** visual language.

### 5. Target User Personas
1. **PC Gamers & Anti-Cheat Users:** Require zero DLL injection (Vanguard/EAC/BattlEye safe), < 200 ms fullscreen/borderless auto-pause, and 0% CPU impact in-game.
2. **Multi-Monitor Creators & Professionals:** Require crisp mixed-DPI scaling (4K laptop + 1080p monitor), active project Folder Portals, and stable multi-monitor layouts.
3. **Developers & Power Users:** Value human-editable TOML configs (Git-friendly dotfiles), hot-reload, Winget installation, and typed Luau custom widgets.
4. **Minimalist Desktop Enthusiasts:** Want 1-click Microsoft Store installation, cohesive out-of-the-box aesthetics, and instant Desktop Flavour switching without scripting.

### 6. Pragmatic Performance Budget
Guided by a pragmatic UX-first philosophy (minimize resources aggressively without sacrificing smoothness or over-complicating code for literal 0-byte edge cases):

| State / Scenario | Private Working Set RAM | CPU Usage | Latency / Timing |
| :--- | :--- | :--- | :--- |
| **Core Runner only** (all modules OFF) | **≤ 8 MB** | **0.0% idle** | Cold start < 150 ms |
| **Disabled module** (delta) | **~0 MB** | **0.0%** | 0 worker threads & 0 GPU surfaces |
| **Dock active** (15–20 icons) | **≤ 20 MB** | **0.0% idle** / < 2% during 144 Hz zoom | Input-to-frame < 8 ms |
| **Desktop Zones active** (4 zones + 100 files) | **≤ 30 MB** | **0.0% idle** | File-change reflect < 100 ms |
| **Widgets active** (4 built-in + 2 Luau) | **≤ 35 MB** | **< 1% average** | Fullscreen auto-pause **< 200 ms** |
| **Settings UI** (separate process) | **0 MB when closed** | **0.0% when closed** | Launch time < 300 ms |

### 7. Zero DLL Injection Trade-off Analysis
- **Full parity or better without injection:** Floating Dock, 144 FPS animations, Acrylic/Liquid Glass materials, Folder Portals, auto-routing rules, roll-up, quick-hide, bidirectional OLE drag-and-drop, native `IContextMenu3`, Widgets, SMTC, WASAPI visualizer, and `IExplorerCommand` modern Windows 11 context menu.
- **Honest UX adaptation:** Cannot wrap Explorer's internal `SysListView32` icon buffer in-place. Instead, when Zones is enabled, users opt into safely hiding Explorer's built-in desktop icons while Zones renders Desktop + Public Desktop + Folder Portals natively, restoring Explorer icons automatically on disable, crash, or uninstall.

### 8. Desktop Accessibility (`a11y`)
- Direct2D/Taffy surfaces are invisible to screen readers unless explicitly exposed to Windows **UI Automation**.
- Adopt **`accesskit`** (`accesskit_windows`)—mature across Rust GUI ecosystems—to expose Dock items, Zone headers/files, and interactive Widgets to Narrator and NVDA.
- Honor Windows OS accessibility flags reactively: `SPI_GETCLIENTAREAANIMATION` / `UISettings::AnimationsEnabled` (**Reduced Motion**) and `SPI_GETHIGHCONTRAST` / `AccessibilitySettings::HighContrast` (**High Contrast Mode**).

### 9. Internationalization (`i18n`) & Localization (`l10n`)
- Use Mozilla **Project Fluent** (`.ftl` files) from Phase 0 via **`i18n-embed` + `i18n-embed-fl`** or compile-time-checked **`fluent-typed` (`0.10.x`)**.
- Ship `en-US` and `id-ID` locales from Day 1, auto-detecting the initial OS locale via `GetUserDefaultLocaleName`.

### 10. MPL-2.0 Open-Source Governance & Store Compliance
- Verified compatible with Microsoft Store MSIX distribution (following real-world MPL-2.0 Store precedents): bundle `LICENSE`, `NOTICE.txt`, and `THIRD_PARTY_NOTICES.txt` in MSIX and Win32 packages, and include source-code link + MPL-2.0 rights disclaimer in Store Additional Terms.
- Compatible with `MIT`, `Apache-2.0`, `BSD-2/3-Clause`, `ISC`, `Zlib`, `CC0-1.0`, `Unicode-3.0`, and `SIL OFL-1.1` dependencies; enforce GPL/AGPL prohibition via `cargo-deny`.
- User-authored `.luau` widgets and `.ijadflavour` packs are independent works executed/consumed at runtime and are **not** forced under MPL-2.0.

---

## Category 2: Rust 1.100 & `windows-rs` 0.101 Ecosystem Foundation (Topics 11–20)

### 11. Rust `1.100.1+` (Edition 2024) Capabilities
- Verified stable release baseline: **Rust `1.100.1`** (Nov 27, 2026; `1.101.0` Dec 24, 2026).
- High-impact stabilized capabilities: Never Type (`!`) for message loops/infallible types, **`std::mem::DropGuard`** for lightweight RAII cleanup of Win32/COM handles, Allocator API for optional zero-jitter frame arenas, Cargo **`min-publish-age`** dependency cooldown for supply-chain protection, and built-in unused dependency warnings.

### 12. `windows-rs` `0.101.0` Focused Crates Map
Microsoft aligned official focused crates at **`0.101.0`** (Nov 30, 2026):
- `windows-core` (COM/WinRT fundamentals, `init_sta`, `create_instance`)
- `windows-window` (41.3 kB `HWND` lifecycle, `quit_on_close(false)`, event-driven + on-demand animation loop)
- `windows-canvas` (safe Direct2D, D3D11, DXGI, WIC, off-screen WARP render target, built-in device-loss `present() -> Ok(false)`)
- `windows-text` (split out in `0.101.0`: DirectWrite with native UTF-8 byte offsets, font fallback, `COLR` color emoji, vertical text, hit-testing)
- `windows-composition` (safe `Windows.UI.Composition` visuals, rounded rectangles, brushes, scoped batches)
- `windows-animation`, `windows-threading`, `windows-registry`, `windows-result`
- `windows-reactor` (declarative WinUI 3 MVU framework targeting Windows App Runtime `2.6.4`; currently preview, isolated to Settings binary)

Avoid pulling the monolithic `windows` umbrella crate workspace-wide to keep compile times fast and dependencies minimal.

### 13. SDK Header Metadata & `windows-bindgen`
- Microsoft split legacy Win32Metadata from header-parsed SDK metadata (`windows-default`/`windows-clang`) in `0.100`/`0.101`.
- Generate minimal, audited Win32/COM bindings for APIs outside focused crates (`IShellFolder`, `IContextMenu3`, `IExplorerCommand`, `IFileOperation`, `SHAppBarMessage`, `PDH`, `CreateNamedPipeW`, `IDWriteFactory5`) using **`windows-bindgen`** inside a single dedicated crate (`ijad-win32`).

### 14. Win32 Event-Driven Message Loop Architecture
- Leverage `windows-window 0.101`'s dual-mode loop: sleep completely on OS events (`GetMessageW` / `MsgWaitForMultipleObjectsEx` → 0.0% idle CPU) when static, and seamlessly transition to an on-demand VSync animation loop (`Ok(true)`) only while spring physics or transitions are active, returning `Ok(false)` immediately upon settling.
- **Hard Rule:** Never run Tokio or blocking I/O on the Win32 UI STA thread. Dispatch work to background threads and wake the UI thread via channels + `PostMessageW`.

### 15. Concurrency & COM Threading Model (STA vs MTA)
1. **UI / Shell Thread (`STA` via `windows_core::init_sta` / `OleInitialize`):** Message loop, Direct2D/Composition present, OLE drag-and-drop, `IContextMenu3`, system tray. Strictly non-blocking.
2. **Icon & File I/O Worker Pool (`MTA` / dedicated worker):** `IShellItemImageFactory`, `ReadDirectoryChangesW`, WIC image decoding.
3. **Shared Data Bus & Sensor Worker (`MTA`):** CPU/RAM/GPU/NPU/SMTC/WASAPI acquisition publishing immutable `Arc<SensorSnapshot>` updates.

### 16. Modular Lazy-Loading Lifecycle
- Core Runner holds `Option<Box<dyn ModuleRuntime>>` slots for Dock, Zones, and Widgets.
- Disabled modules remain `None` (no Luau VM, no Data Bus threads, no HWNDs). Even the D3D11/Direct2D GPU device is initialized lazily only when at least one visual module is active, and dropped cleanly via RAII if all modules are toggled off.

### 17. Inter-Process Communication (IPC)
- **Selected Mechanism:** Bidirectional **Windows Named Pipes** (`\\.\pipe\itsjustadock-<user-sid>-v1`) locked exclusively to the active user's SID via an explicit **SDDL Security Descriptor** (preventing privilege/cross-user spoofing).
- **Framing:** 4-byte little-endian length prefix + compact versioned JSON (`protocol_version = 1`), chosen over `WM_COPYDATA` (UIPI/blocking limits) and raw Shared Memory (overkill for control commands).

### 18. Cargo Workspace Layout & Release Profile
- **Planned Crates:** `ijad-core`, `ijad-config`, `ijad-ipc`, `ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-dock`, `ijad-zones`, `ijad-widgets`, `ijad-shell-ext` (`cdylib`), plus binaries `apps/itsjustadock` and `apps/itsjustadock-settings`.
- **Release Profile:** `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"` (retaining separate `.pdb` artifacts in CI for post-mortem debugging), and `panic = "abort"` (prevents undefined behavior from unwinding across Win32 FFI boundaries).

### 19. Native `x64` & `ARM64` Compatibility (`aarch64-pc-windows-msvc`)
- Verified December 2026: `Rust 1.100.1`, `windows-rs 0.101.0`, `taffy 0.17.0`, `toml`, `serde`, `tracing`, `notify`, and `rustfft` (with ARM64 NEON SIMD) support native Windows ARM64 cleanly.
- `mlua 0.12.2` (Luau `0.740`) compiles C++ via `cc` and is CI-tested on Windows `x86_64` and `aarch64`; verify ARM64 MSVC C++ build tools in CI and fall back to Luau's fast bytecode interpreter if native ARM64 JIT exhibits instability.

### 20. Error Handling, Structured Logging & Local Crash Diagnostics
- Use `thiserror` for typed domain errors and `windows-result` for rich `HRESULT` propagation. **Zero `.unwrap()` / `.expect()`** on runtime Win32/UI/user-file paths.
- Local rolling logs via `tracing` + `tracing-appender` (capped at 5 rotated files in `%LOCALAPPDATA%\ItsJustADock\logs\`).
- `std::panic::set_hook` writes local backtraces and executes **emergency desktop recovery** (restoring Explorer desktop icons if hidden by Zones). Native crashes generate local-only `.dmp` minidumps via an out-of-process crash watcher—**never auto-uploaded** (100% Zero-Telemetry).

---

## Category 3: Native Graphics, Backdrop Materials & Layout Engine (Topics 21–30)

### 21. Windows 11 Backdrop API Comparison
1. **`DWMWA_SYSTEMBACKDROP_TYPE` (22H2+):** Easy 1-call Mica/Acrylic, ideal for the **focused Settings window**, but fatally flawed for overlays because Windows degrades it to an opaque flat fill whenever unfocused and restricts clipping to the rectangular window frame.
2. **`SetWindowCompositionAttribute` (Undocumented):** Ignores rounded corner regions, renders black in GDI screen capture, and breaks across OS updates. **Disqualified.**
3. **`DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) + `Windows.UI.Composition` (`CreateHostBackdropBrush`) — Selected:** 100% public Windows 11 API (verified through Build 26300); supports dynamic animated `CompositionRoundedRectangleGeometry` / `CompositionPathGeometry` clipping at 144 FPS, captures cleanly in OBS/screenshots, and remains blurred when unfocused.

### 22. Solving Unfocused Backdrop Fallback
Overlay windows (Dock, Zones, Widgets) use `WS_EX_NOACTIVATE` so clicking or hovering never steals typing focus from user apps. Pairing `DWMWA_USE_HOSTBACKDROPBRUSH` with `CreateHostBackdropBrush()` guarantees uninterrupted glass blur at all times, with configurable blur radius, saturation, and tint opacity per Desktop Flavour.

### 23. Dual-Layer Composition Pipeline (`windows-canvas` + `windows-composition`)
- Overlay HWNDs use `WS_EX_NOREDIRECTIONBITMAP` to bypass legacy GDI redirection buffers and let DWM composite per-pixel alpha directly on the GPU.
- **Backdrop Visual:** `SpriteVisual` painted with `HostBackdropBrush` + Composition effect graph (Gaussian blur, tint/luminosity, saturation) + geometric clip + ambient shadow.
- **Foreground Visual:** `CompositionDrawingSurface` rendered via `windows-canvas 0.101` (Direct2D/D3D11/DXGI/WIC) for sharp icons, vectors, borders, and typography.

### 24. High-DPI Typography via DirectWrite (`windows-text 0.101`)
- **Mandatory Rule:** Use **`D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`** on all transparent per-pixel alpha surfaces. ClearType sub-pixel AA requires an opaque background and causes severe color fringing on glass overlays.
- `windows-text 0.101` natively handles UTF-8 offsets, automatic multi-script font fallback (Latin, CJK, Arabic), `COLR` color emoji (`Segoe UI Emoji`), vertical text, and hit-testing for inline rename.

### 25. Window Topology: Per-Component `HWND` vs Fullscreen Canvas
- Fullscreen transparent overlays waste 4K VRAM and suffer click-swallowing bugs (e.g., `WebView2Feedback#5668`, Aug 2026).
- **Locked Topology:** One lightweight, independent `HWND` per Dock, per Zone, and per Widget.
- **Dock Headroom Optimization:** Pre-allocate transparent vertical/horizontal zoom headroom inside the Dock HWND so 144 FPS magnification never resizes the HWND mid-animation (eliminating resize jitter), returning `HTTRANSPARENT` from `WM_NCHITTEST` for empty headroom pixels.

### 26. Taffy `0.17` Layout Engine Integration
- Pure-Rust Flexbox and CSS Grid layout engine (< 0.3 ms for 1,000 nodes).
- Integrate a `windows-text` DirectWrite **text measurement callback** into Taffy and apply **dirty-tree invalidation** so purely visual animations (spring hover, opacity fades) bypass full layout recomputation.

### 27. 60–144 FPS Spring Physics & On-Demand Frame Pacing
- Measure `dt` via `QueryPerformanceCounter`, clamping `dt <= 33 ms` to prevent wake-from-sleep jumps.
- Combine critically damped / under-damped spring solvers (interruptible mid-flight) with `DwmFlush` pacing; enter complete sleep (0% CPU/GPU) as soon as position delta and velocity fall below `0.05 px`.
- Respect OS **Reduced Motion** by switching springs to instant/crossfade transitions.

### 28. GPU Device Loss Recovery (`DXGI_ERROR_DEVICE_REMOVED`)
- Hybrid laptops, driver updates, and monitor disconnects trigger GPU device resets.
- `windows-canvas 0.101` explicitly surfaces all device-loss HRESULTs (`DXGI_ERROR_DEVICE_REMOVED`, `RESET`, `HUNG`, `D2DERR_RECREATE_TARGET`) as `present() -> Ok(false)`.
- Tag all GPU resources (brushes, icon textures, surfaces) with a monotonic **`GenerationId`**. On `Ok(false)`, tear down old device objects, recreate D3D11/D2D1 (falling back transiently to **WARP** if needed), increment `GenerationId`, and re-render all active windows within < 100 ms without exiting.

### 29. Icon & Texture Cache Architecture (2-Tier LRU)
- **Tier 1 (CPU RAM Cache):** Decoded 32-bit BGRA icon bitmaps across DPIs (bounded LRU, e.g., 256 entries / ~16 MB).
- **Tier 2 (GPU Direct2D Bitmap Cache):** Zero-copy VRAM textures evicted via LRU or purged on `GenerationId` bump.
- Large Folder Portals use **viewport virtualization** + 1 overscan row so scrolling hundreds of files stays locked at 144 FPS with minimal VRAM.

### 30. OS Theme, Accent Color & Power Mode Synchronization
- Funnel WinRT `UISettings.ColorValuesChanged` (Dark/Light + Accent Color, marshaled back to UI STA), Win32 `WM_SETTINGCHANGE` / `WM_THEMECHANGED` / `WM_SYSCOLORCHANGE` (High Contrast, Transparency Effects, Reduced Motion), and `WM_POWERBROADCAST` (`GUID_POWER_SAVING_STATUS` Battery Saver) into a single 50 ms debounced `refresh_system_appearance()` pipeline.

---

## Category 4: Windows 11 24H2+ System Integration, Multi-Monitor & Desktop Behavior (Topics 31–40)

### 31. Windows 11 24H2+ Raised Desktop (`Progman`/`WorkerW`) Changes
- Starting with Windows 11 24H2 (Build 26100+), Microsoft moved desktop composition inside `Progman`'s child hierarchy (`Progman` → `SHELLDLL_DefView` + child `WorkerW`), and wallpaper/theme/virtual-desktop transitions recreate `WorkerW`.
- **Consequence:** Never call `SetParent` to `WorkerW`.

### 32. `Win + D` Immunity & Desktop Z-Order Management
For Desktop Zones and Widgets (without DLL injection):
1. Maintain independent top-level windows (`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) anchored at `HWND_BOTTOM`.
2. Intercept `WM_WINDOWPOSCHANGING` to prevent click-activation from raising Zones/Widgets above normal apps (except during drag or active context menus).
3. Monitor `EVENT_SYSTEM_FOREGROUND` via `SetWinEventHook`: when `Progman` or `WorkerW` becomes foreground (`Win + D` / Show Desktop), immediately position Zones & Widgets directly above `Progman`/`WorkerW` via `SetWindowPos`; restore `HWND_BOTTOM` once another app activates.
4. Re-resolve `Progman` handles dynamically upon `WM_SETTINGCHANGE` or `TaskbarCreated`.

### 33. Dock Layering Modes (`WS_EX_TOPMOST`, `AppBar`, Desktop-Only)
1. **Floating Topmost + Smart Auto-Hide / Intellihide (Default):** Stays accessible (`WS_EX_TOPMOST`) and slides away automatically when a window overlaps the Dock area or fullscreen activates.
2. **Always Visible Reserved Space (`AppBar`):** Registers screen edge reservation via official `SHAppBarMessage` (`ABM_NEW`, `ABM_SETPOS`) so maximized apps dock cleanly beside it.
3. **Desktop-Only Mode (Optional):** Anchors Dock at `HWND_BOTTOM` alongside Zones/Widgets.

### 34. Hiding from `Alt + Tab`, Taskbar & Virtual Desktop Support
- Applying **`WS_EX_TOOLWINDOW`** natively hides overlays from `Alt + Tab`, Taskbar, and Task View **and** automatically makes Windows 11 display them across **all Virtual Desktops** without touching undocumented `IVirtualDesktopManagerInternal`.
- **Per-Virtual-Desktop Pinning (Included in v1.0):** Leverages 100% public `IVirtualDesktopManager::IsWindowOnCurrentVirtualDesktop` and `GetWindowDesktopId` reactively to allow pinning individual Zones or Widgets to specific Virtual Desktops (defaulting to All Virtual Desktops).

### 35. Hybrid Per-Monitor Fullscreen Auto-Pause (< 200 ms)
- Triggered event-driven via `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND`, scoped `EVENT_OBJECT_LOCATIONCHANGE`) plus a lightweight 1 s fallback only while animations/media run.
- Evaluates both `SHQueryUserNotificationState()` (`QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_BUSY`, `QUNS_PRESENTATION_MODE`) **and** geometric borderless fullscreen (`DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` vs `GetMonitorInfoW().rcMonitor`, ignoring `Progman`/`WorkerW`/`Shell_TrayWnd`/self and `DWMWA_CLOAKED` windows).
- Tracks fullscreen **per monitor** (a fullscreen YouTube tab on Monitor 2 does not freeze the Dock on Monitor 1) while pausing heavy widget polling and animations in < 200 ms, with a user-configurable whitelist.

### 36. Multi-Monitor & Mixed-DPI (`PerMonitorV2`)
- Declare `<dpiAwareness>PerMonitorV2</dpiAwareness>` in application/MSIX manifests and call `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` at startup.
- Store all layout, TOML, Taffy, and Direct2D values in **DIPs**; convert to physical pixels only at the Win32 boundary (`SetWindowPos`, swapchain buffers, `GetDpiForWindow`).
- Handle `WM_DPICHANGED` by adopting the OS-provided `suggested_rect`, updating render scale, and fetching appropriately sized icons from cache.

### 37. Dynamic Monitor Topology (EDID, Docking/Undocking, Sleep/Wake)
- Never key layouts by GDI names (`\\.\DISPLAY1`), which renumber across hot-plug and sleep/wake cycles.
- Query **`QueryDisplayConfig`** to map `DISPLAYCONFIG_SOURCE_DEVICE_NAME` → `DISPLAYCONFIG_TARGET_DEVICE_NAME`, extracting stable hardware **`monitorDevicePath`** (EDID-derived ID) and **`monitorFriendlyDeviceName`** (for Settings UI).
- Persist relative DIP/percentage coordinates grouped by **topology fingerprint** (e.g., "Laptop Only" vs "Laptop + Dual Desk Monitors"). On `WM_DISPLAYCHANGE` / `WM_POWERBROADCAST`, restore matching profiles and safely park or clamp orphaned zones.

### 38. Edge Auto-Hide Trigger Without Global Mouse Hooks
- Replace `WH_MOUSE_LL` with a transparent **2 px Edge Trigger HWND** (`WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) listening to standard `WM_MOUSEMOVE` → 0% polling, zero global hooks, zero AV flags.
- Include configurable **hover dwell delay** (default 80–120 ms) and detect **shared monitor borders** (increasing dwell delay or scoping to the center segment so cross-monitor cursor travel does not misfire the Dock).

### 39. Precision Click-Through & Hit-Testing
- **Full Click-Through (Locked/Passive Widgets):** Toggle `WS_EX_TRANSPARENT` on the HWND; temporarily release when entering Edit Layout mode or holding a modifier key.
- **Partial Click-Through (Dock Headroom / Non-Rectangular Shapes):** Handle `WM_NCHITTEST` against Taffy bounds / rounded geometry, returning `HTTRANSPARENT` for transparent pixels outside active hit regions.

### 40. System Tray, Auto-Start & Single-Instance Lock
- **System Tray (`Shell_NotifyIconW` v4):** Monochrome DPI-aware icon adapting to Dark/Light taskbar; register `RegisterWindowMessageW("TaskbarCreated")` to auto-restore the tray icon whenever `explorer.exe` restarts.
- **Auto-Start (Packaging-Aware):** WinRT `Windows.ApplicationModel.StartupTask` on MSIX Store builds; per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on Win32 builds (no UAC).
- **Single-Instance:** Per-user Named Mutex (`Local\ItsJustADock.CoreRunner.<user-sid>`); secondary launches forward an IPC command (e.g., focus Settings) over the Named Pipe and exit cleanly.

---

## Category 5: Dock Module — RocketDock-Class Native Experience (Topics 41–50)

### 41. High-DPI Icon Extraction (`.exe`, `.lnk`, Folders, Documents)
- Use **`IShellItemImageFactory::GetImage`** (`SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK`) at up to **256×256 px** (GPU-downsampled by Direct2D), with `SHGetImageList(SHIL_JUMBO)` fallback.
- For `.lnk` shortcuts, resolve target path and custom icon location via **`IShellLinkW`** first so icons render crisp and clean without Windows shortcut arrow overlays (optional badge toggle).

### 42. Microsoft Store / MSIX / UWP App Support
- Enumerate installed modern apps from **`FOLDERID_AppsFolder`** (`shell:AppsFolder`), extracting `PKEY_AppUserModel_ID` (**AUMID**).
- Extract high-res icons via `SHCreateItemInKnownFolder(FOLDERID_AppsFolder, ...)` → `IShellItemImageFactory::GetImage`, prioritizing **`unplated` / `lightunplated`** assets so icons blend natively onto glass surfaces without solid tile boxes.
- Launch via **`IApplicationActivationManager::ActivateApplication(aumid, ...)`** (bypasses `WindowsApps` permission errors).

### 43. Event-Driven Running Indicators & 3-Tier Window Matching
Driven by `SetWinEventHook` (`CREATE`, `DESTROY`, `SHOW`, `HIDE`, `FOREGROUND`, `MINIMIZESTART`/`END`), filtering out `DWMWA_CLOAKED != 0` windows:
1. **Process Token AUMID** (`GetApplicationUserModelId`) for MSIX/Store apps.
2. **`ApplicationFrameHost.exe` Unwrapping:** Inspect child `Windows.UI.Core.CoreWindow` via `EnumChildWindows` to resolve the hosted UWP process PID/AUMID.
3. **Window Property Store + Executable Path:** `SHGetPropertyStoreForWindow` (`PKEY_AppUserModel_ID`) combined with `QueryFullProcessImageNameW` (opened with minimal `PROCESS_QUERY_LIMITED_INFORMATION`).

### 44. Smart Click & Window Switching Behavior
- **Not running:** Launch app with subtle spring bounce (disabled under Reduced Motion).
- **Running (1 window):** Restore & focus (`ShowWindow(SW_RESTORE)` + `SetForegroundWindow`), or minimize (`SW_MINIMIZE`) if already foreground.
- **Running (multiple windows):** Cycle windows or show a compact frosted glass window-switcher popup.
- **Power-user modifiers:** `Shift + Click` / Middle-Click opens a new instance; `Ctrl + Shift + Click` launches elevated (`ShellExecuteExW` `"runas"`).

### 45. Parabolic Magnification Curve & Sub-Pixel Stability
- Compute smooth cosine/parabolic bell-curve magnification around the cursor (configurable `max_scale`, e.g., `1.5×`), smoothed per frame by spring physics.
- Anchor layout math from the Dock center in floating-point **DIPs** inside the pre-padded headroom HWND so adjacent icons expand symmetrically with zero 1 px jitter.

### 46. Dock Drag-and-Drop (`IDropTarget`)
Register COM `IDropTarget` on the UI STA thread accepting **`CF_HDROP`** (files/folders/shortcuts) and **`CFSTR_SHELLIDLIST`** (Store apps dragged from Start Menu / `AppsFolder`):
1. **Pin between icons:** Spring-animated insertion gap.
2. **Drop-to-Open:** Hovering a document over an app icon (> 250 ms) highlights the icon and launches the document in that target app upon release.
3. **Reorder & Poof Unpin:** Drag within Dock to reorder; drag > 60 DIP away to unpin (never deletes original files on disk).

### 47. 4-Edge Orientation, Separators & Folder Stacks
- Taffy 0.17 flips Flexbox `Row` ↔ `Column` symmetrically for Top, Bottom, Left, and Right edges (rotating tooltips, indicator edges, magnification axis, and auto-hide slide direction automatically).
- Support custom visual **Separators** and **Folder Stacks** (clicking a pinned folder opens a frosted Direct2D/Taffy grid/list popup for quick access).

### 48. Dock Context Menus & Jump Lists Scope
- **Core Context Menu:** Clean, reliable native actions (*Open / New Window, Run as Administrator, Open File Location, Close Window(s), Item Settings, Unpin*).
- **Jump Lists (Included in v1.0 with Safe Pure-Rust Fallback):** Windows exposes no public read API for other apps' Jump Lists (`IApplicationDocumentLists` is self-only; files live in OLE Compound `.automaticDestinations-ms` / `.customDestinations-ms` caches). Include read-only Recent/Pinned destination parsing in **v1.0** using a zero-`unsafe` pure-Rust parser (`cfb` + `LNK`) with strict bounds checks and graceful silent degradation whenever an app's format is unrecognized or changes.

### 49. Windows 11 Taskbar Coexistence
- Query taskbar bounds and auto-hide state via `SHAppBarMessage(ABM_GETTASKBARPOS / ABM_GETSTATE)`.
- Never forcefully disable or patch Explorer's Taskbar. On first run with a bottom taskbar, recommend Top edge or Bottom edge with automatic safe offset above the taskbar (dropping flush to the bottom edge automatically when Windows taskbar auto-hide is enabled).

### 50. Dock Persistence & Broken Link Recovery
- Human-readable `dock.toml` storing typed entries (`AppPath`, `Aumid`, `FolderStack`, `Separator`), optional `custom_label`, and `custom_icon`.
- Missing targets (uninstalled apps or disconnected drives) are **never silently deleted**—they display a subtle broken-link badge with *Locate Target* and *Remove from Dock* actions.

---

## Category 6: Desktop Zones Module — Out-of-Process Safe Path (Topics 51–60)

### 51. Safe, Reversible Explorer Desktop Icon Toggle
- Locate `SHELLDLL_DefView` (supporting Windows 11 22H2–25H2+ `Progman`/`WorkerW` hierarchies) and its child `SysListView32` (`FolderView`).
- Check current visibility via `IsWindowVisible(hFolderView)` before toggling so user intent is never inverted.
- Toggle cleanly via Explorer's own command **`SendMessageW(hShellDefView, WM_COMMAND, 0x7402, 0)`** without restarting Explorer or scrambling user icon coordinates.
- Persist `explorer_icons_hidden_by_app = true` and guarantee automatic restoration on module disable, graceful exit (configurable), panic-hook recovery, and uninstall.

### 52. Merging User `Desktop` & `Public Desktop` (OneDrive KFM-Aware)
- Never hardcode `%USERPROFILE%\Desktop` (breaks under **OneDrive Known Folder Move**).
- Resolve dynamically via **`SHGetKnownFolderPath`**: **`FOLDERID_Desktop`** + **`FOLDERID_PublicDesktop`** (`is_public = true` items trigger native UAC elevation via `IFileOperation` on rename/delete).
- Filter `desktop.ini` and honor Windows *Show hidden files* preference.

### 53. Real-Time File Monitoring (`ReadDirectoryChangesW` + Debouncing)
- Watch `Desktop`, `Public Desktop`, and every Folder Portal using asynchronous overlapped `ReadDirectoryChangesW` on an MTA worker thread.
- Coalesce bursts with a **150 ms debounce** (e.g., extracting 300 files triggers 1 UI update). Handle `ERROR_NOTIFY_ENUM_DIR` with a fast rescan and show a non-blocking *"Folder disconnected"* banner for unplugged USB/network drives.

### 54. Cloud / OneDrive Files On-Demand Protection (Zero Accidental Hydration)
- Before requesting thumbnails or file metadata, inspect Win32 attributes: **`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`** (`0x00400000`), **`FILE_ATTRIBUTE_RECALL_ON_OPEN`** (`0x00040000`), and **`FILE_ATTRIBUTE_OFFLINE`** (`0x00001000`).
- When any cloud-only flag is present, **never open file contents**. Call `IShellItemImageFactory::GetImage` with **`SIIGBF_INCACHEONLY | SIIGBF_THUMBNAILONLY`**, falling back to **`SIIGBF_ICONONLY`** plus a small cloud status glyph—guaranteeing zero unwanted OneDrive downloads.

### 55. Native File Explorer Right-Click Menu (`IContextMenu3`)
- Bind selected items via `IShellItemArray::BindToHandler(BHID_SFUIObject, IID_IContextMenu)` → query **`IContextMenu3`** → `QueryContextMenu` → forward `WM_INITMENUPOPUP`/`WM_DRAWITEM`/`WM_MEASUREITEM`/`WM_MENUCHAR` to `HandleMenuMsg2` → `TrackPopupMenuEx` → `InvokeCommand`.
- Surfaces all third-party shell extensions (7-Zip, Git, VS Code, Open With, Properties). Keep the invocation boundary clean so an optional out-of-process `--shell-menu` helper can isolate misbehaving third-party extensions if ever needed.

### 56. Bidirectional OLE Drag-and-Drop & Official `IFileOperation`
- **Drag Out:** Build Shell `IDataObject` via `IShellItemArray::BindToHandler(BHID_DataObject)` + `DoDragDrop` (native Windows drag preview + `Ctrl`/`Shift`/`Alt` copy/move/shortcut modifiers).
- **Drop In:** Same-folder Zone-to-Zone drops update virtual membership in `zones.toml` in < 1 ms; cross-folder drops (Desktop ↔ Folder Portal ↔ Explorer) execute through COM **`IFileOperation`** (`FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE`) for Recycle Bin, Explorer `Ctrl+Z` Undo, conflict UI, and UAC.

### 57. Signature Zones UX: Roll-Up, Quick-Hide & Magnetic Snap
- **Roll-Up:** Double-clicking a Zone title bar collapses it smoothly via spring physics to a ~32 DIP header bar, with optional hover-to-unroll.
- **Magnetic Snap Alignment:** Pure-Rust geometry solver in `ijad-core` snaps Zone edges to monitor borders, peer Zones, or a layout grid (8 DIP threshold) with accent guide lines.
- **Double-Click Quick-Hide (Zero DLL Injection, Zero `WH_MOUSE_LL`):**
  1. Default zero-hook paths: global `RegisterHotKey` (`Win + Alt + Z`), tray toggle, or double-clicking empty space inside a Zone.
  2. Optional wallpaper double-click via **`Raw Input` (`WM_INPUT` + `RIDEV_INPUTSINK` for mouse buttons only)**—non-blocking OS API active only when Zones and the toggle are enabled, checking `GetDoubleClickTime()` and verifying the cursor is over `SHELLDLL_DefView`/`Progman`.

### 58. Automated Grouping Engine (`Auto-Routing Rules`)
- Pure-Rust rule evaluator in `ijad-core` (100% CI unit-testable) matching extensions, linear-time **glob patterns (`globset`, ReDoS-safe)**, and item kinds (Folder, `.lnk`, `.exe`, Image, Document, Archive).
- First-match-wins priority + **Manual Override** (user-dragged files stay pinned in their destination Zone) + mandatory **Catch-All Zone** so new files are never hidden silently.

### 59. Folder Portals Scalability
- Mirror any local/network folder directly on the desktop with **viewport virtualization**, inertial vertical scrolling, sorting (Name, Modified, Type, Size), and cancellable async thumbnail loading honoring the OneDrive anti-hydration rule.

### 60. Full Interactive File Operations Inside Zones
- Multi-selection via **Marquee/Lasso box**, `Ctrl+Click`, `Shift+Click`, `Ctrl+A`.
- **Inline Rename (`F2`):** Lightweight `windows-text` input with full IME support committing via `IFileOperation::RenameItem` (Undo-capable).
- **Native Shell Clipboard (`Ctrl+X / C / V`, `Del`, `Shift+Del`):** Uses `CF_HDROP` + `CFSTR_PREFERREDDROPEFFECT` (with dimmed visual feedback for Cut items) for seamless copy/paste between File Explorer and Zones.

---

## Category 7: Widgets Module, Shared Data Bus & Sandboxed Luau Scripting (Topics 61–70)

### 61. Shared Data Bus (Pub-Sub & Reference Counting)
- Centralized publisher topics (`system.cpu`, `system.ram`, `system.gpu`, `system.npu`, `system.net`, `system.disk`, `media.now_playing`, `audio.spectrum`) so 5 CPU widgets poll Windows only **once**.
- **Reference-counted subscriptions:** Topics with 0 subscribers tear down their acquisition loops immediately (e.g., closing the last audio visualizer stops WASAPI Loopback completely).
- Publishes immutable `Arc<SensorSnapshot>` frames and pauses all polling timers during Fullscreen Auto-Pause.

### 62. Pure User-Mode System Sensors
- **CPU (total & per-core):** `NtQuerySystemInformation(SystemProcessorPerformanceInformation)`
- **RAM (used, available, commit):** `GlobalMemoryStatusEx`
- **Network (RX/TX per active adapter):** `GetIfTable2`
- **Disk (read/write):** `PDH \PhysicalDisk(_Total)` (default 1,000 ms, user-configurable)

### 63. Anti-Cheat-Safe GPU & NPU Sensors (Zero Ring-0 Drivers)
- **GPU Utilization (NVIDIA/AMD/Intel/Qualcomm):** `PDH \GPU Engine(*)\Utilization Percentage` (`PdhGetFormattedCounterArrayW`).
- **GPU VRAM:** `PDH \GPU Adapter Memory(*)\Dedicated Usage` + `IDXGIAdapter3::QueryVideoMemoryInfo`.
- **Windows 11 NPU Utilization (Copilot+ PCs / Snapdragon X / Core Ultra / Ryzen AI):** `PDH` counters via `D3DKMTEnumAdapters3`—100% user-mode.
- **CPU/GPU Temperatures (Optional Safe Path):** Never ship Ring-0 kernel drivers (`WinRing0`). Offer an optional read-only connector to **HWiNFO Shared Memory** (`Global\HWiNFO_SENS_SM2`) if the user already runs HWiNFO.

### 64. Global Media Controls via Windows SMTC
- Event-driven WinRT `GlobalSystemMediaTransportControlsSessionManager` on an MTA worker thread subscribing to `CurrentSessionChanged`, `MediaPropertiesChanged`, `PlaybackInfoChanged`, and `TimelinePropertiesChanged` (0% polling).
- Displays track/artist/album/timeline + WIC-decoded album art (supporting Spotify, YouTube/browsers, Apple Music, VLC) and invokes `TryTogglePlayPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, and `TryChangePlaybackPositionAsync`.

### 65. Real-Time Audio Visualizer (`WASAPI Loopback` + `rustfft`)
- Captures speaker output cleanly via `IAudioClient::Initialize` (`AUDCLNT_STREAMFLAGS_LOOPBACK`).
- Computes frequency spectra with pure-Rust **`rustfft 6.2+`** featuring automatic **AVX/SSE (x64)** and **NEON (ARM64)** SIMD acceleration.
- **Silence Auto-Sleep:** When peak audio drops below `-70 dBFS` for > 1.5 s, FFT and widget frame rendering halt completely (0% CPU/GPU), waking instantaneously when playback resumes.

### 66. Sandboxed Luau Runtime (`mlua 0.12.2` / Luau `0.740`)
5-layer defense-in-depth sandbox for community widgets:
1. Safe constructor (`Lua::new_with`) stripping `DEBUG`, `io`, `os.execute`, and native DLL loading.
2. Luau sandbox mode (`lua.sandbox(true)`) freezing globals/metatables (`safeenv`), isolating widget environments, and restricting `collectgarbage` to `"count"`.
3. Hard RAM cap (`lua.set_memory_limit`, 4–8 MB per widget).
4. **Execution Watchdog (`lua.set_interrupt`, 5 ms per tick):** Verified to terminate infinite loops even inside `pcall` and coroutines.
5. Scoped `Require` trait restricting imports strictly to `.luau` files inside the widget's own directory (anti path-traversal).

### 67. Hybrid Luau Widget API (Declarative Taffy + Safe Canvas Primitives)
- Primary UI uses a declarative `view(state, flavour)` tree computed by **Taffy 0.17** (effortless High-DPI and automatic `accesskit` exposure).
- Complex visuals (analog clocks, sparklines, circular visualizers) embed a `canvas(w, h, draw_fn)` node issuing safe vector primitives (`fill_rect`, `rounded_rect`, `circle`, `arc`, `polyline`, `bar_spectrum`) executed natively by Direct2D.
- Ship generated **`.d.luau`** type definitions (`mlua-extras`) for VS Code `luau-lsp` autocomplete.

### 68. Widget Error Isolation & Sub-50 ms Hot-Reload
- Per-widget error boundary: syntax errors, OOM, or 5 ms timeouts halt only the offending widget and display an inline diagnostic card (line number + error + *Reload*/*Disable*), leaving Dock, Zones, and healthy widgets unaffected.
- File watcher reloads edited `main.luau` scripts in < 50 ms.

### 69. Community Widget Package Format & Explicit Permissions
- Directory or `.ijadwidget` ZIP containing `manifest.toml`, `main.luau`, and optional `assets/`.
- **Least-Privilege `permissions`:** e.g., `["data.cpu", "data.ram", "media.control", "net.http"]`. Undeclared capabilities are never injected into the widget's sandbox.
- **Built-in First-Party Widgets (v1.0):** Clock & Date, Calendar & Local Holidays (offline regional presets + `.ics`), News Feed (RSS/Atom Reader), System Monitor (CPU/RAM/GPU/NPU/Disk/Net), Adaptive SMTC Media Controls, WASAPI Audio Visualizer, Weather (opt-in Open-Meteo), and Quick Notes (offline Markdown).

### 70. Opt-In Host-Mediated HTTPS API (News RSS/Atom, Weather, Online `.ics`, Luau)
- Offline modules and widgets emit zero network traffic. Opt-in online widgets (**v1.0**: News RSS/Atom Reader, Weather, online `.ics` holiday/calendar subscriptions, and user-approved Luau widgets declaring `"net.http"` + `allowed_domains`) route exclusively through a **Host-Mediated `HTTPS GET` proxy** with explicit user consent, rate limiting (e.g., max 1 req/min per domain), local disk/memory caching, TLS validation, and automatic pause during fullscreen—never raw sockets.

---

## Category 8: Settings UI, Modular TOML Configuration & Theme System (Topics 71–80)

### 71. Settings UI Architecture Decision (`windows-reactor 0.101` WinUI 3)
- **Locked Selection: Option A — `windows-reactor` (WinUI 3 native)** in isolated binary `apps/itsjustadock-settings`, built in **Phase 4**.
- **Rationale:** Authentic Windows 11 / PowerToys look-and-feel (`NavigationView`, Mica backdrop, native controls), full built-in UI Automation/IME/keyboard support, fast declarative MVU development (including embedded `windows-canvas` previews), and compact **~5–10 MB** footprint via framework-dependent Windows App Runtime `2.6.x` on Microsoft Store MSIX and Winget (`PackageDependencies`).
- **Preview Risk Mitigation:** Isolated strictly to `apps/itsjustadock-settings` behind the stable Named Pipe IPC + TOML boundary, pinned in `Cargo.lock`, and built last (Phase 4) as `windows-reactor` matures.

### 72. Isolated Settings Lifecycle & 60 Hz Live Preview
- Core Runner spawns `itsjustadock-settings.exe --pipe <name>` on demand (or sends `FocusWindow` if already open).
- Slider drags stream throttled `PreviewPatch` IPC messages (~60 Hz) for real-time visual feedback and commit atomically to TOML after a 300 ms debounce.
- Closing Settings calls `exit(0)` → RAM returns immediately to **0 MB**.

### 73. Modular Human-Friendly TOML Schema (`toml 1.2` + `toml_edit 0.25`)
Split across `%APPDATA%\ItsJustADock\config\` (or `./data/config/` in Portable Mode):
- `app.toml` (`schema_version = 1`, `locale`, active modules, active flavour, auto-start, fullscreen rules, global hotkeys)
- `dock.toml`, `zones.toml`, `widgets.toml`, `theme.toml`
- Read fast via `toml 1.2`; write UI changes via **`toml_edit 0.25`** so **manual `# comments` and formatting authored by power users are preserved intact**.

### 74. Configuration Durability (Atomic Write, Backup & Schema Migration)
- **Atomic Write:** Write `.tmp` in same directory → `sync_all()` → `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` (prevents power-loss corruption).
- **Schema Migration:** Auto-backup (`config.bak.v1/`) before running unit-tested sequential migrations (`v1 → v2 → ...`).
- **Graceful Syntax Recovery:** On manual TOML typo, retain last-known-good config and surface a tray notification citing filename + line span (`toml_edit::Span`).

### 75. Hot-Reload Engine & Reload-Loop Prevention
- Watch config directory using **`notify 9.0.1` + `notify-debouncer-full 0.7.0`** (120 ms debounce for multi-step editor saves).
- Prevent self-triggered reload loops by hashing written content (BLAKE3/SHA-256) into `last_applied_hash` and skipping watcher events matching that hash.

### 76. Unified Design Tokens
Standardized semantic tokens in `ResolvedTheme` drive Dock, Zones, and Widgets uniformly (expanded into the 5-layer Multi-HIG Flavour Engine in Category 12).

### 77. Profile Export/Import & Portable Mode
- **`.ijadprofile` (ZIP):** Bundles `config/`, `themes/`, and widget manifest references with interactive path remapping when importing on a different user/PC.
- **Portable Mode (Win32 non-Store builds):** Presence of `portable.flag` beside `itsjustadock.exe` redirects all config, themes, widgets, and logs to `./data/`.

### 78. Privacy & 100% Zero-Telemetry Architecture
- Zero analytics, zero usage beacons, zero hidden background network calls.
- All logs and crash dumps remain strictly local; update checking is disabled at compile time on Store builds (`--features store-build`) and strictly manual/opt-in on Win32 builds.

### 79. Safe First-Run Onboarding
- Never hides desktop icons without explicit user consent.
- Brief 3-step (< 20 s) welcome flow: (1) choose initial modules (Dock ON, Zones OFF until user opts in, Widgets optional), (2) choose Dock edge (auto-aware of Windows Taskbar) and Desktop Flavour (`Fluent` default, or `Glass`/`Adwaita`/`Breeze`), (3) populate Dock with 5–6 verified installed apps on the user's PC.

### 80. Zero-Hook Global Hotkeys & Conflict Detection
- Uses Win32 **`RegisterHotKey`** exclusively (zero `WH_KEYBOARD_LL`).
- Defaults (fully rebindable/disableable): `Win + Alt + D` (Toggle Dock), `Win + Alt + Z` (Quick-Hide Zones), `Win + Alt + ,` (Open Settings).
- Handles `ERROR_HOTKEY_ALREADY_REGISTERED` gracefully by displaying a yellow conflict badge next to the shortcut in Settings.

---

## Category 9: Shell Integration, Dual Packaging & Security (Topics 81–90)

### 81. Windows 11 Modern Context Menu (`IExplorerCommand` Ultra-Thin Proxy)
- `crates/ijad-shell-ext` compiles to a tiny pure-Rust `cdylib` (`ijad_shell_ext.dll`, target < 300 KB) implementing `IExplorerCommand` + `IEnumExplorerCommand` (*ItsJustADock* submenu: *"Pin to Dock"* for files/apps, *"Create Folder Portal"* for folders).
- **Zero heavy dependencies inside Explorer:** Reads paths from `IShellItemArray` and sends a compact Named Pipe IPC command (launching Core Runner via CLI if stopped)—never loads Direct2D, Luau, or `windows-reactor` into `explorer.exe`.

### 82. Microsoft Store Certification Rules (`runFullTrust`)
- Verified 2025–2026: Microsoft abolished the individual Microsoft Store developer registration fee (**USD 0** since Sept 2025) and automatically **re-signs published MSIX bundles** with Microsoft's Store certificate (instant SmartScreen trust from download #1).
- Declare minimal capabilities (`runFullTrust` only, avoiding unnecessary `unvirtualizedResources`), supply a clear ≤ 500-character Partner Center justification + proactive AV explanation in *Additional Testing Information*, and omit internal self-updaters in Store builds.

### 83. Dual Packaging Architecture (`winapp` CLI + Inno Setup + Winget)
Adopt Microsoft's official 2026 **`winapp` CLI** (`microsoft/winappCli`, built for non-VS/Rust projects):
1. **Track A — Full MSIX Bundle (`x64` + `ARM64`):** Built with `winapp pack`, distributed on Microsoft Store & `winget` (`msstore`), framework-dependent on Windows App Runtime `2.6.x` (~5–10 MB).
2. **Track B — Win32 Installer (`Inno Setup` per-user, `x64` + `ARM64`):** Distributed via GitHub Releases & `microsoft/winget-pkgs` (`winget install ItsJustADock.ItsJustADock`), bundling an optional **Sparse Package** (`winapp init --exe ... --sparse`) so `IExplorerCommand` works on Win32 installs, plus silent install flags (`/VERYSILENT /SUPPRESSMSGBOXES`) and a portable `.zip` release.

### 84. MSIX Containerization & Config Path Mapping
- Centralized path resolver in `ijad-config`: Win32 → `%APPDATA%\ItsJustADock\`, Portable → `./data/`, MSIX Store → standard app data location with a convenient **"Open Config Folder"** button in Settings and System Tray. User desktop/portal folders remain unvirtualized under `runFullTrust`.

### 85. Zero-Cost Open-Source Code Signing Strategy (2026)
- **Microsoft Store MSIX:** Free Microsoft re-signing → zero SmartScreen warnings immediately.
- **Win32 Installer & Sparse Package:** Because Azure Artifact Signing individual verification remains restricted to US/Canada residency (unavailable for individual maintainers in Indonesia), apply for **SignPath Foundation's free open-source HSM Authenticode signing program** (MPL-2.0 qualifies; GitHub Actions integration + release signing policy).
- Pre-v1.0 alpha releases publish SHA-256 checksums (`SHA256SUMS.txt`); v1.0+ ships Store-signed MSIX + SignPath-signed Win32 installers.

### 86. Antivirus False-Positive Mitigation & Anti-Cheat Compatibility
Hard rules enforced across code reviews and `AGENTS.md`:
- Zero DLL injection, zero `WH_MOUSE_LL`/`WH_KEYBOARD_LL`, zero Ring-0 drivers, zero UPX/obfuscators.
- Open external processes exclusively with minimal **`PROCESS_QUERY_LIMITED_INFORMATION`** (strictly for Dock running-indicator matching).
- Scan release artifacts on VirusTotal pre-publish and submit any Defender false positives immediately via Microsoft Security Intelligence developer submission.

### 87. Conditional Update Strategy
- Compile-time `--features store-build` + runtime `GetCurrentPackageFullName` detection:
  - **Store MSIX build:** Zero update UI and zero update HTTP calls (Store handles updates).
  - **Win32 / Winget build:** No silent background updater; users update via `winget upgrade ItsJustADock.ItsJustADock` or an optional manual *"Check for Updates"* button verifying GitHub Release SHA-256 checksums.

### 88. Automated Winget Publishing (`microsoft/winget-pkgs`)
- Tagged releases (`vX.Y.Z`) trigger GitHub Actions parallel `x64`/`ARM64` builds → packaging → signing → GitHub Release + `SHA256SUMS.txt` → **`wingetcreate update`** PR to `microsoft/winget-pkgs` (declaring `PackageDependencies` on `Microsoft.WindowsAppRuntime.2.6`), validated via `winget validate --manifest`.

### 89. Clean Uninstall & Desktop Restoration Contract
Uninstalling (MSIX or Inno Setup) executes cleanly:
1. Signals Core Runner and Settings to exit via IPC `Shutdown`.
2. **Restores Windows Explorer desktop icons** if hidden by Zones.
3. Unregisters Sparse Package (`Remove-AppxPackage`) and per-user auto-start entries.
4. Inno Setup offers an optional *"Remove user configuration & widgets"* checkbox (unchecked by default to protect reinstalls).

### 90. Rust Supply-Chain Security
Four automated layers (motivated by real-world crates.io `build.rs` attacks in 2026):
1. Cargo 1.100 **`min-publish-age`** cooldown (7 days) in `.cargo/config.toml`.
2. **`cargo-deny`** in CI enforcing MPL-2.0-compatible licenses (banning GPL/AGPL) and blocking RustSec CVEs.
3. Committed **`Cargo.lock`** for deterministic application builds.
4. Mandatory manual review on any PR introducing new `build.rs` or C/C++ dependencies.

---

## Category 10: Engineering Quality, Automated Testing & Windows CI Standards for AI Agents (Topics 91–100)

### 91. Rust `unsafe` Safety Standards for Win32 & COM
- **`#![forbid(unsafe_code)]`** mandatory on all pure-logic crates (`ijad-core`, `ijad-config`, `ijad-dock` logic, `ijad-zones` rules).
- Isolate all `unsafe` inside boundary crates (`ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-shell-ext`), wrapped in strongly-typed RAII structs (`Drop` / `DropGuard`) with mandatory `// SAFETY:` invariants.
- Wrap every Win32 FFI callback (`WndProc`, `EnumWindows`, `WinEventProc`) with `std::panic::catch_unwind` (paired with `panic = "abort"` in release).

### 92. Testable Core (Hexagonal / Trait-Based Abstraction)
Decouple domain logic from Win32 via traits (`WindowHost`, `FileOps`, `IconProvider`, `SensorSource`, `Clock`) so Taffy layout, 144 Hz spring physics, magnification math, Zone auto-routing, EDID topology matching, TOML migrations, IPC framing, and Luau sandbox watchdogs run in seconds under `cargo test`.

### 93. Native Dual-Arch Windows CI (`windows-latest` x64 & `windows-11-arm` ARM64)
- GitHub Actions provides **free native `windows-11-arm` (ARM64 GA)** runners alongside **`windows-latest` (x64)** for public open-source repos.
- Mandatory PR gates on **both** architectures:
  1. `cargo fmt --all -- --check`
  2. `cargo clippy --workspace --all-targets -- -D warnings`
  3. `cargo test --workspace` (unit, Named Pipe IPC, File Watcher, Luau sandbox, WARP golden snapshots, handle-leak regression)
  4. `cargo deny check`
  5. Cached via `Swatinem/rust-cache` (~3–6 min CI runtime).

### 94. 3-Tier Headless Graphics & Physical Windows 11 Verification
- **Tier 1 (Unit & Logic CI):** Pure Rust core, rules, physics, squircle math, TOML, Luau sandbox.
- **Tier 2 (Headless Direct2D WARP + OS Integration CI):** Uses `windows-canvas 0.101`'s built-in off-screen **WARP** render target + pixel readback for deterministic golden PNG visual tests across themes/DPIs, plus live Named Pipe & `notify` tests.
- **Tier 3 (Pre-Release Physical Windows 11 QA Checklist):** Real hardware checks for `HostBackdropBrush`, `Win + D` on 24H2/25H2+, physical HDMI/USB-C mixed-DPI hot-plug, borderless/fullscreen games, and anti-cheat verification.

### 95. Automated Benchmarks & Handle/Memory Leak Regression Tests
- `criterion` micro-benchmarks: Taffy layout (< 0.5 ms), spring tick (< 0.05 ms), 1,000-file Zone rule match (< 1 ms), Luau widget tick (< 0.5 ms).
- CI leak test runs repeated stress cycles (500 WARP frames, 100 Luau widget load/drop cycles, 50 Named Pipe sessions) and asserts bounded `GetProcessMemoryInfo` (`PrivateUsage`) and stable `GetProcessHandleCount` (fails CI on handle leaks).

### 96. Internal Observability & Developer Debug Overlay
- Toggleable via `--debug-overlay` or *Settings → Advanced*: renders live Taffy bounding boxes/padding outlines plus a compact HUD showing frame time/FPS, GPU `GenerationId`, Fullscreen Auto-Pause state, Win32 handle count, and per-module private RAM.

### 97. Agent-Agnostic `AGENTS.md` (Anti-Hallucination Design)
Modeled after Microsoft PowerToys `AGENTS.md` to prevent coding agents from emitting outdated `windows-rs 0.5x` APIs or banned patterns: defines workspace dependency rules, locked 2026 crate versions, the hard Never-Do list, COM STA/MTA & `unsafe` rules, mandatory Windows CI verification commands, and clear Linux-vs-Windows verification boundaries.

### 98. Vertical-Slice Roadmap & Universal Definition of Done (DoD)
Vertical slices (**Phase 0 Foundation → Phase 1 Dock MVP → Phase 2 Desktop Zones → Phase 3 Widgets & Luau → Phase 4 Settings UI, Multi-HIG Flavours Polish & Dual Packaging**) sharing a universal DoD: dual-arch CI green (`x64` + `ARM64`), zero handle leaks within performance budget, Fluent `.ftl` (`en-US`/`id-ID`) + `accesskit` wired, and physical QA checklist passed.

### 99. Open-Source Contribution & Ecosystem Standards
- Conventional Commits (`feat(dock): ...`, `fix(zones): ...`) with automated changelogs (`git-cliff`).
- Structured Windows 11 GitHub Issue templates (OS build, install track, monitor/DPI count, local logs).
- Complete Luau Widget SDK docs + `.d.luau` definitions + 3 starter examples (*Hello Clock, Custom Counter, System Meter*).

### 100. Initial Risk Assessment Baseline
*(Consolidated with Flavour risks in the Unified Risk Register below.)*

---

## Category 11: Multi-HIG Design Standards & Anatomy of the 4 Official Flavours (Topics 101–110)

### 101. Flavour 1: `Fluent` (Windows 11 Fluent 2 — Default)
- **Material:** `HostBackdropBrush` Acrylic (`30 DIP` Gaussian blur + luminosity blend + 2% tiled noise + subtle `1px` top-lit elevation stroke).
- **Geometry & Spacing:** `4 DIP` base grid; `4 / 8 / 12 DIP` standard corner radii.
- **Idioms:** Windows Accent pill running indicator (`16×3 DIP` foreground, `6×3 DIP` background), subtle hover fill (`rgba(255,255,255,0.06)` in Dark Mode), native `Segoe UI Variable`.

### 102. Flavour 2: `Glass` (Inspired by Apple HIG / macOS 26 Tahoe *Liquid Glass*)
- **Material:** Clearer layered `HostBackdropBrush` (`28 DIP` blur + `1.35×` saturation boost + light 14–22% tint) paired with a Direct2D diagonal `ID2D1LinearGradientBrush` **specular rim highlight** (`1–1.25 DIP`) and soft ambient drop shadow.
- **Geometry:** Concentric **G2 continuous-curvature Squircles** (`radius_outer = radius_inner + padding`, `18–22 DIP` Dock capsule).
- **Idioms:** Parabolic **magnification wave** enabled by default, floating pill tooltip with soft beak, subtle `4×4 DIP` circular dot running indicator, thin vertical separator before folders/trash, and spring launch bounce.

### 103. Flavour 3: `Adwaita` (Inspired by GNOME HIG / Libadwaita 48+)
- **Verified 2025–2026 Palette:** Cool slate Dark Mode (`#222226` / `#242424` base, `#303034` elevated card, `#FFFFFF` primary text); crisp Light Mode (`#FAFAFA` base, `#FFFFFF` card); default GNOME Blue `#3584E4` (optionally synced to Windows Accent).
- **Material & Geometry:** Calm, high-legibility **matte / ultra-subtle frosted** surface (90–96% opacity, `0 DIP` backdrop blur by default for zero backdrop GPU cost), `12 DIP` cards, `16–18 DIP` Dash capsule, `6 DIP` small controls, boxed Zone header bar with pill action buttons.
- **Typography & Motion:** Uses `Inter Variable` (official basis of GNOME 48+ *Adwaita Sans*) and critically damped spring motion (`AdwSpringAnimation` character—smooth with zero playful bounce).

### 104. Flavour 4: `Breeze` (Inspired by KDE Plasma 6 HIG)
- **Verified Palette:** Breeze Dark (`#232629` base, `#1B1E20` contrast header, `#3DAEE9` Plasma Blue accent); Breeze Light (`#EFF0F1` base, `#FCFCFC` view area).
- **Material & Geometry:** Moderate crisp frost (`14 DIP` blur + 78–85% tint opacity), precise `5 / 8 / 10 DIP` corners, sharp `1px` outline frame, high information density, and outer-edge `2–3 DIP` accent bar running indicator.
- **Signature Feature — Floating Panel + Auto De-Float:** Floats `8 DIP` off the screen edge when unobstructed; automatically **de-floats** (slides flush to the edge with squared outer corners) whenever a maximized window touches the Dock on that monitor—reusing the existing event-driven window monitor with zero extra polling.

### 105. Multi-HIG Typography & Open-Source Font Bundling (OFL)
Bundle 3 compact **SIL OFL 1.1 Variable Fonts** in **WOFF2** format (< 1.2 MB total):
- `Fluent`: **`Segoe UI Variable`** (OS-built-in → **0 KB** bundle).
- `Glass` & `Adwaita`: **`Inter Variable`** (~350 KB WOFF2 — matches GNOME 48+ *Adwaita Sans* and crisp neo-grotesque screen proportions).
- `Breeze`: **`Noto Sans Variable`** (~320 KB WOFF2 — official KDE Plasma 6 UI typeface).
- Technical Widgets (Clocks, CPU/RAM/Net): **`JetBrains Mono Variable`** (~180 KB WOFF2) with `tnum` (tabular numerals) so changing digits never jitter horizontally.
- Global scripts (CJK, Arabic, Emoji) fall back automatically to Windows 11 system fonts via DirectWrite.

### 106. Multi-HIG UI Iconography & License Safety
- Native KDE Breeze icons (`LGPL-3.0`), GNOME icons (`CC-BY-SA`), and Apple `SF Symbols` (proprietary) are **excluded** to prevent license incompatibility or IP violations.
- **User App/File Icons:** Always extracted natively from Windows via `IShellItemImageFactory`.
- **Internal UI Chrome Icons:** **Microsoft Fluent UI System Icons (`MIT`)** for `Fluent`, and **Lucide Icons (`ISC`)** with per-flavour parameterized stroke widths (`1.5 px` `Glass`, `2.0 px` `Adwaita`, `1.25 px` `Breeze`) rendered directly at any DPI via Windows' built-in **`ID2D1DeviceContext5::CreateSvgDocument` & `DrawSvgDocument`** (zero third-party SVG crate).

### 107. Motion Physics & Animation Profiles per HIG
One unified motion engine in `ijad-gfx` supporting both cubic-bezier easing and real-time spring physics:
- `Fluent`: Fast exponential decelerate (`cubic-bezier(0, 0, 0, 1)`), `167–250 ms`, minimal optional magnification (`1.12×`).
- `Glass`: Smooth under-damped spring (`stiffness = 380, damping = 28` for `1.55×` magnification; `stiffness = 260, damping = 22` for launch bounce).
- `Adwaita`: Critically damped spring (`stiffness = 420, damping = 41`), calm `200 ms` roll-up transitions.
- `Breeze`: Crisp decelerate (`cubic-bezier(0.1, 0.9, 0.2, 1)`), snappy `150–180 ms` including panel de-float.

### 108. Spatial Behavior & Mix-and-Match Modularity
Every flavour changes Taffy geometry, surface material, indicators, tooltips, and behavioral defaults across Dock, Zones, and Widgets simultaneously—while exposing every signature behavior (`magnification`, `corner_smoothing`, `specular_rim`, `auto_defloat`, `indicator_style`) as modular tokens/toggles so power users can freely mix and match traits across flavours.

### 109. Dark/Light, Accent, High-Contrast & WCAG AA Legibility
- All 4 flavours ship complete **Dark** and **Light** palettes synced to Windows (`Auto / Dark / Light`) plus selectable accent source (`Follow Windows Accent` vs `Flavour Native Accent`).
- **Mandatory High Contrast Override (`SPI_GETHIGHCONTRAST`):** All 4 flavours immediately disable translucency/blur and switch to solid OS system colors (`GetSysColor`) with `2px` borders.
- **Adaptive Scrim:** Translucent flavours (`Glass`) apply subtle protective text shadows / contrast scrims behind Zone file labels and Widgets to meet **WCAG AA (≥ 4.5:1)** legibility over busy wallpapers.

### 110. Microsoft Store Trademark, Copyright & Trade-Dress Compliance (Policy v7.20)
- Strictly prohibit third-party trademarks (*"macOS"*, *"Apple"*, *"Mac"*, *"Finder"*, *"Tahoe"*) and copyrighted assets (`SF Pro`, `SF Symbols`, Apple icons/wallpapers) across UI, Store listings, screenshots, and repository assets.
- Use clean descriptive flavour names (**`Fluent`**, **`Glass`**, **`Adwaita`**, **`Breeze`**) backed exclusively by `MIT` / `ISC` / `SIL OFL 1.1` / `MPL-2.0` assets.

---

## Category 12: Flavour Engine Architecture, Rendering & Community Ecosystem (Topics 111–120)

### 111. 5-Layer Token Inheritance Cascade & `flavour.toml`
Resolved in `crates/ijad-config` into an immutable, zero-parse-at-render **`Arc<ResolvedTheme>`**:
1. **Layer 0 — Compiled Engine Fallback:** Guarantees zero crash even on corrupt/missing theme files.
2. **Layer 1 — Active Flavour (`flavour.toml`):** Built-in preset or imported `.ijadflavour`.
3. **Layer 2 — Reactive OS State:** Dark/Light, Windows Accent, High Contrast, Reduced Motion, Transparency toggle.
4. **Layer 3 — Global User Overrides (`theme.toml`):** User tweaks (e.g., `Glass` flavour with `Segoe UI Variable` font).
5. **Layer 4 — Per-Module Overrides (`dock.toml`, `zones.toml`, `widgets.toml`):** Fine-grained per-module overrides.

### 112. Unified GPU Material Pipeline
- `SpriteVisual` with `CreateHostBackdropBrush()` driven by `material.blur_radius`, `saturation`, `tint_opacity`, and optional `luminosity` + 2% `128×128` tiled noise.
- `Adwaita` defaults to `blur_radius = 0.0`, bypassing backdrop sampling completely for minimal GPU overhead.
- Foreground Direct2D layer draws specular rim gradients (`Glass`), elevation strokes (`Fluent`), crisp `1px` frames (`Breeze`), or flat cards (`Adwaita`).

### 113. Continuous-Curvature Squircle Geometry (`G2 Continuity`)
- Pure-Rust, unit-tested Bezier solver converting `(w, h, r, smoothing: 0.0..=1.0)` into a closed 4-corner cubic Bezier superellipse approximation.
- Fast path (`smoothing == 0.0`): uses `CompositionRoundedRectangleGeometry` & `FillRoundedRectangle`.
- Squircle path (`smoothing > 0.0`, e.g., `Glass` at `0.6`): builds a size-cached **`ID2D1PathGeometry`** for Direct2D strokes/fills **and** feeds **`Compositor::CreateGeometricClip`** via `CompositionPathGeometry` (`IGeometrySource2DInterop`) so the glass blur clips cleanly along the continuous squircle edge without aliasing.

### 114. Private In-Memory WOFF2 Font Loading (Zero OS Font Pollution)
- Lazily load bundled WOFF2 fonts only when a flavour requiring them is active (`Fluent` loads 0 private fonts → 0 MB overhead).
- Unpack WOFF2 natively via **`IDWriteFactory5::UnpackFontFile`** (zero external WOFF2 decoder crate) and register via **`IDWriteInMemoryFontFileLoader::CreateInMemoryFontFileReference`** → **`IDWriteFontSetBuilder1::AddFontFile`** → **`IDWriteFontCollection1`** for `windows-text`. Requires no Administrator privileges and leaves `C:\Windows\Fonts` untouched.

### 115. Zero-Restart Live Hot-Swap Flavour Switching
- Settings UI or System Tray sends `SetActiveFlavour { id }` over Named Pipe IPC → Core Runner resolves new `Arc<ResolvedTheme>`, lazy-loads required WOFF2 fonts, updates Composition backdrop brushes & clips, invalidates Taffy layout, animates transition (~`180 ms`, instant under Reduced Motion), and atomically persists `app.toml` via `toml_edit`—preserving 100% of Dock items, Zone positions, and running Luau widget state in < 100 ms.

### 116. Settings UI Flavour Gallery & Native Boundary
- **Locked UX Boundary:** Desktop Flavours style **desktop surfaces only** (Dock, Zones, Widgets). The Settings window (`apps/itsjustadock-settings`) remains 100% native Windows 11 WinUI 3 (`windows-reactor` + Mica) for optimal keyboard/accessibility consistency.
- *Appearance → Desktop Flavour* displays a visual **4-Flavour Gallery** with mini previews, instant live apply behind the Settings window, and a *Customize Overrides* drawer for mix-and-match tweaks.

### 117. Read-Only Flavour Token Exposure to Luau Widgets (`flavour.*`)
- Inject a frozen (`table.freeze`) read-only `flavour` table (`id`, `mode`, `colors.*`, `radii.*`, `fonts.*`, `spacing.*`) into every Luau widget sandbox and invoke optional `on_theme_changed(flavour)` callbacks on live switches so community widgets automatically harmonize with all 4 flavours.

### 118. Declarative Community Pack Format (`.ijadflavour`) & Security
- Standard ZIP archive restricted strictly to declarative assets (**zero executable code**): `flavour.toml` (≤ 256 KB), optional `assets/fonts/*.{woff2,ttf,otf}` (≤ 4 files, ≤ 5 MB total), optional `assets/icons/*.svg` (≤ 64 files, ≤ 32 KB each, rendered via Direct2D SVG without `<script>` or external URLs), and optional `preview.png` (≤ 512 KB).
- Hardened importer rejects zip-slip (`..`, drive letters, symlinks), enforces zip-bomb limits (≤ 10 MB uncompressed, ≤ 100 files), and clamps numeric ranges (`blur_radius` `0..=48`, `corner_smoothing` `0..=1`, font size `8..=48`).

### 119. Per-Flavour GPU Budget & Automatic Eco Degradation
- Zero idle repaints across all flavours (DWM displays cached VRAM surfaces at 0% GPU when stationary).
- Automatically honors Windows **Transparency Effects OFF** (`EnableTransparency = 0` / `AdvancedEffectsEnabled = false`), **Energy/Battery Saver** (optional Eco Downgrade to semi-solid frosted cards while preserving Squircle geometry & subtle rim), and **Reduced Motion** (`AnimationsEnabled = false`).

### 120. Automated Multi-Flavour Visual Regression Matrix (WARP CI)
- **Fast Unit Tests (< 1 s):** Validate all 4 built-in `flavour.toml` files, assert **WCAG AA ≥ 4.5:1** contrast across all 4 Flavours × Dark/Light, verify Squircle geometric invariants (closure, symmetry, no `NaN`/`Inf`), and fuzz `.ijadflavour` importer defenses (zip-slip, zip-bomb, out-of-range clamping).
- **Headless Direct2D WARP Golden Matrix (CI on `x64` & `ARM64`):** Render reference Dock + Zone + Widget cards across **4 Flavours × 2 Modes (Dark/Light) + 1 High-Contrast = 9 Golden PNGs**, verifying private WOFF2 fonts and Direct2D SVG glyph rendering automatically on every PR.

---

## Consolidated Risk Register & Fallback Plans

| ID | Risk | Likelihood / Impact | Mitigation & Fallback Plan |
| :--- | :--- | :--- | :--- |
| **R1** | `windows-reactor` (preview) introduces breaking API changes before/during Phase 4. | High / Medium | Pin exact version in `Cargo.lock`; isolate strictly in `apps/itsjustadock-settings` behind Named Pipe IPC + TOML so Settings can be updated or swapped with zero changes to Core Runner. |
| **R2** | Future Windows 11 updates (26H2/27H2) alter `Progman`/`Win + D` Z-order behavior. | Medium / High | Avoid `SetParent` to `WorkerW`; isolate desktop Z-order policy behind a small adapter trait in `ijad-win32` requiring only a localized patch if Shell behavior shifts. |
| **R3** | Microsoft Store certification delays or flags `runFullTrust` / automated AV false positive. | Medium / High | Provide clear ≤ 500-char justification + proactive *Additional Testing Information*, zero-telemetry guarantee, and no internal updater; keep GitHub Releases & Winget shipping in parallel. |
| **R4** | SmartScreen warns on Win32 Installer prior to certificate reputation maturity. | High / Medium | Direct mainstream users to Microsoft Store MSIX (instant free Microsoft signing); sign Win32 Installer & Sparse Package via SignPath Foundation OSS HSM to build Authenticode reputation. |
| **R5** | Third-party shell extensions crash inside `IContextMenu3` when invoked from Zones. | Medium / Medium | Harden COM error boundaries in v1.0; keep invocation behind a narrow trait so `IContextMenu3` can move into an isolated helper process (`--shell-menu`) if real-world crashes emerge. |
| **R6** | Luau C++ compilation or JIT instability on `aarch64-pc-windows-msvc`. | Low / Medium | Continuously build and run tests natively on GitHub Actions `windows-11-arm`; default/fall back to Luau bytecode interpreter on ARM64 if needed. |
| **R7** | `Glass` flavour (`HostBackdropBrush` + Squircle clip + specular rim) causes higher GPU usage on low-end/battery iGPUs. | Low / Medium | Enforce zero idle repaints, cache `ID2D1PathGeometry` by size, auto-downgrade under OS Transparency OFF / Battery Saver, and keep `Adwaita` zero-blur option available. |
| **R8** | Store policy rejection over third-party OS lookalike trademarks or trade dress. | Low / High | Enforce strict Policy v7.20 compliance: zero Apple/macOS trademarks or proprietary fonts/icons anywhere; use descriptive names (`Fluent`, `Glass`, `Adwaita`, `Breeze`) and 100% MIT/ISC/OFL/MPL-2.0 assets. |

---

## Verified Primary References (December 2026)

- **Rust & Cargo:** Rust `1.100.1` Release Notes (Nov 2026) — Edition 2024, `DropGuard`, Never Type, Allocator API, Cargo `min-publish-age`.
- **Microsoft `windows-rs` `0.101.0`:** Focused crates (`windows-window`, `windows-canvas`, `windows-text`, `windows-composition`, `windows-reactor`), `windows-bindgen`, Windows App Runtime `2.6.4`.
- **Microsoft Learn Win32 / DirectX / DirectWrite:** `DWMWA_USE_HOSTBACKDROPBRUSH`, `Compositor::CreateHostBackdropBrush`, `CompositionGeometricClip`, `ID2D1DeviceContext5::CreateSvgDocument`, `IDWriteFactory5::UnpackFontFile`, `IDWriteInMemoryFontFileLoader`, `IDWriteFontSetBuilder1`, `IFileOperation`, `IContextMenu3`, `IExplorerCommand`, `IShellItemImageFactory`, `IApplicationActivationManager`, `QueryDisplayConfig`, `SHAppBarMessage`.
- **Microsoft Packaging & Store Policies:** Microsoft Store Policies v7.20 (Sept 2026), Microsoft Store Individual Registration Fee Removal (Sept 2025), `microsoft/winappCli` (2026), `microsoft/PowerToys` Architecture & `AGENTS.md`, `microsoft/winget-pkgs` + `wingetcreate`.
- **Design Systems (HIG):** Microsoft Fluent 2 Design System (`fluent2.microsoft.design`), Apple Human Interface Guidelines & Liquid Glass (macOS 26 Tahoe, 2025–2026), GNOME Human Interface Guidelines & Libadwaita (`developer.gnome.org/hig`, Adwaita Sans / Inter), KDE Human Interface Guidelines & Plasma 6 Breeze (`develop.kde.org/hig`).
- **Rust Ecosystem & Open Assets:** `taffy 0.17.0`, `mlua 0.12.2` (Luau `0.740`), `toml 1.2.3` / `toml_edit 0.25.21`, `notify 9.0.1` / `notify-debouncer-full 0.7.0`, `accesskit`, `rustfft 6.2+`, `globset`, `i18n-embed` / `fluent-typed`, Fluent UI System Icons (MIT), Lucide Icons (ISC), Inter / Noto Sans / JetBrains Mono (SIL OFL 1.1), SignPath Foundation OSS Code Signing, GitHub Actions `windows-11-arm` GA.
