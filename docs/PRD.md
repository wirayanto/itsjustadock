# ItsJustADock — Product Requirements Document (PRD)

> **Product:** `ItsJustADock`  
> **Target Release:** `v1.0` (Full Scope)  
> **Target Platform:** Windows 11 (`22H2` / `24H2+`, native `x86_64` & `ARM64`)  
> **License:** Mozilla Public License 2.0 (`MPL-2.0`)  
> **Document Status:** Drafted from Approved Product Scope & [RESEARCH.md](./RESEARCH.md)

---

## 1. Product Vision, Positioning & Explicit Non-Goals

### 1.1 Vision
**ItsJustADock** is a native, open-source Windows 11 desktop utility inspired by the engineering discipline of **Microsoft PowerToys**. It unifies a high-refresh-rate **Multi-Monitor Dock** (RocketDock-class), **Out-of-Process Desktop Zones** (Stardock Fences-class), a **Widget Engine with Sandboxed Luau Scripting** (Rainmeter-class), and **4 Multi-HIG Desktop Flavours** (`Fluent`, `Glass`, `Adwaita`, `Breeze`) inside one fast, modular Rust core—without ever injecting DLLs into `explorer.exe`.

### 1.2 Core Value Proposition
- **Modular Efficiency:** All modules share one lightweight tray-resident Core Runner. Disabled modules allocate ~0 MB delta RAM, zero worker threads, and zero GPU surfaces; the Settings window runs in an isolated process and drops to **0 MB RAM** when closed.
- **Anti-Cheat & Update Safe:** 100% out-of-process using public Windows 11 APIs. Zero DLL injection, zero `WH_MOUSE_LL`/`WH_KEYBOARD_LL` hooks, zero Ring-0 kernel drivers, and immunity to Windows 11 24H2+ `Progman`/`Win + D` shifts.
- **Native Graphics, Zero Browser Bloat:** Built on Rust + DirectComposition + Direct2D + DirectWrite + Taffy—no Electron, no WebView2, and no multi-gigabyte memory leaks.
- **Expressive Multi-HIG Identity:** Switch the entire desktop ecosystem (Dock, Zones, and Widgets) live between **4 trademark-safe, HIG-inspired flavours** (`Fluent`, `Glass`, `Adwaita`, `Breeze`), mix and match individual behaviors, or import declarative community `.ijadflavour` packs.
- **100% Zero-Telemetry & Privacy-First:** No accounts, no tracking beacons, no ads, and no MSN feed bloat. Network access happens solely when the user explicitly enables an online data widget (News RSS/Atom, Weather, online `.ics` calendar, or an approved Luau domain).

### 1.3 Explicit Non-Goals
ItsJustADock deliberately will **NOT**:
1. Inject DLLs into `explorer.exe` or patch Windows Taskbar/Start Menu binaries.
2. Ship native macOS or Linux binaries (the Multi-HIG Flavour system brings HIG-inspired aesthetics natively to Windows 11).
3. Install Ring-0 kernel hardware drivers (such as `WinRing0`) for sensor telemetry.
4. Collect telemetry, analytics, crash auto-uploads, or require user login accounts.
5. Embed third-party OS trademarks (*"macOS"*, *"Apple"*, *"Finder"*) or copyrighted fonts/icons (`SF Pro`, `SF Symbols`).

---

## 2. Target Personas & Jobs-to-be-Done (JTBD)

| Persona | Primary Pain Points Today | Core Jobs-to-be-Done with ItsJustADock |
| :--- | :--- | :--- |
| **1. PC Gamer & Anti-Cheat User** | Shell-injection mods trigger Vanguard/EAC/BattlEye warnings; browser-based docks eat RAM and drop frame pacing in borderless games. | Keep a clean desktop launcher and system widgets that automatically pause in **< 200 ms** when launching fullscreen/borderless games, with zero kernel/hook footprint. |
| **2. Multi-Monitor Creator & Knowledge Worker** | Mixed-DPI (4K + 1080p) breaks legacy tools; monitors renumber when undocking laptops; scattered project files clutter the desktop across Virtual Desktops. | Run independent Docks per monitor, organize active projects in **Folder Portals** and **Per-Virtual-Desktop Zones**, and keep layouts intact across docking/undocking. |
| **3. Developer & Power User** | Proprietary binary configs break dotfiles workflows; Rainmeter `.ini` scripting is fragile; power tools break after Windows 11 updates. | Edit comment-preserving **TOML** configs with instant hot-reload, sync profiles via **Git / Cloud Folder**, author typed **Luau** widgets, and install/update cleanly via **Winget**. |
| **4. Minimalist Desktop Enthusiast** | Wants cohesive modern glass, GNOME-like calm matte cards, or KDE Plasma floating panels out-of-the-box without writing code or paying subscriptions. | Install in 1 click from the **Microsoft Store**, choose one of 4 polished **Desktop Flavours** during a 20-second onboarding, and enjoy ready-to-use Calendar, News, Media, and Clock widgets. |

---

## 3. Release Scope Matrix (`v1.0` Full Scope)

Per product scope alignment, all core capabilities—including multi-monitor independent Docks, Jump Lists, Per-Virtual-Desktop pinning, Host-Mediated HTTPS widgets (News, Weather, online `.ics` calendars), Folder/Git Profile Sync, 8 built-in widgets, and 4 Multi-HIG Flavours—are **committed for `v1.0`**:

| Domain | Committed for **`v1.0`** | Reserved for Future (`v2.0+`) |
| :--- | :--- | :--- |
| **Core & Sync** | Modular Core Runner, System Tray, 3-step Onboarding, Per-Monitor Fullscreen Auto-Pause, Global Hotkeys (`RegisterHotKey`), `.ijadprofile` Export/Import, Portable Mode, **Cloud Folder & Git Dotfiles Sync** | Optional automated conflict-merge UI for multi-PC Git sync |
| **Dock** | **Independent Multi-Monitor Docks (`[[docks]]`)** + Mirror/Follow-Cursor modes, 4 edges, 60–144 FPS zoom/spring, Store/MSIX apps, 3-tier Running Indicators, Drop-to-Open, Folder Stacks, Intellihide/AppBar, Broken-Link recovery, **Jump Lists (Recent/Pinned)** | Live thumbnail window previews (DWM Thumbnail API) inside multi-window switcher |
| **Desktop Zones** | Reversible Explorer icon toggle, Desktop + Public Desktop (OneDrive KFM-aware) + unlimited Folder Portals, OneDrive anti-hydration, Roll-Up, Quick-Hide (hotkey/tray/Zone + optional mouse-only `Raw Input`), Magnetic Snap, Auto-Routing Rules (`globset`), `IFileOperation`, `IContextMenu3`, OLE DnD, `F2` rename, Clipboard, **Per-Virtual-Desktop Pinning** | Multi-page swipeable desktop pages inside Zones |
| **Widgets & Luau** | Shared Data Bus (CPU, RAM, Disk, Net, GPU, NPU, SMTC, WASAPI + `rustfft`, optional HWiNFO Shared Memory), **8 Built-in Widgets** (Clock, Calendar + Local Holidays, News RSS/Atom, System Monitor, Media Controls, Audio Visualizer, Weather, Quick Notes), **Per-Virtual-Desktop Pinning**, 5-layer **Luau Sandbox**, Hybrid Taffy + Canvas API, `.d.luau` typings, **Host-Mediated HTTPS (`net.http` + `allowed_domains`)** | Curated in-app community browser/registry for discovering third-party `.ijadwidget` packs |
| **Multi-HIG Flavours** | **4 Official Flavours** (`Fluent`, `Glass`, `Adwaita`, `Breeze`) × Dark/Light/High-Contrast, 3 lazy-loaded OFL WOFF2 fonts, Mix & Match modular toggles, Breeze Auto De-Float, Glass Squircle + Specular Rim, Luau `flavour.*` API, **`.ijadflavour` declarative community pack import** | Visual drag-and-drop Flavour theme editor wizard inside Settings |
| **Settings & Distribution** | Separate-process **`windows-reactor` (WinUI 3)** Settings UI with 4-Flavour Gallery & 60 Hz Live Preview, `IExplorerCommand` Explorer submenu, **Dual Packaging** (Microsoft Store MSIX `x64`+`ARM64` + Win32 Inno Setup/Sparse Package + Winget + Portable `.zip`), `en-US` & `id-ID` | Additional community-contributed UI locales beyond `en-US` and `id-ID` |

---

## 4. Functional Requirements & Acceptance Criteria

### 4.1 Core Runner, Onboarding, Lifecycle & Sync (`FR-CORE`)

- **`FR-CORE-01` — Modular Lazy Lifecycle:** Users can enable or disable **Dock**, **Desktop Zones**, and **Widgets** independently without restarting the app.
  - *Acceptance Criteria:* Toggling a module OFF destroys its HWNDs, stops its worker threads/sensors/Luau VMs, and releases its GPU textures within 500 ms. If all visual modules are OFF, the GPU device is released.
- **`FR-CORE-02` — First-Run Onboarding (< 20 s):** On first launch (no existing `app.toml`), display a concise 3-step welcome flow:
  1. Visual **4-Flavour Picker** (`Fluent` selected by default; 1-click preview/selection of `Glass`, `Adwaita`, or `Breeze`).
  2. **Module Selection** (`Dock` ON by default; `Widgets` ON by default; `Desktop Zones` OFF by default with explicit opt-in explanation of reversible Explorer icon hiding vs Folder Portals-only mode).
  3. **Ready Setup** (detects Windows Taskbar edge via `SHAppBarMessage` to propose conflict-free Dock placement, and seeds 5–6 real installed apps discovered on the PC).
  - *Acceptance Criteria:* Desktop icons are never hidden on first run without explicit user opt-in; completing onboarding opens the configured desktop immediately in < 1 s.
- **`FR-CORE-03` — System Tray & Single-Instance:** Display a DPI-aware monochrome tray icon adapting to Dark/Light Taskbar with quick toggles for Modules, Flavour switching, Quick-Hide Zones, Edit Widgets, Open Config Folder, Open Settings, and Exit.
  - *Acceptance Criteria:* Launching a second instance focuses Settings (or signals the running instance) and exits with code `0`; restarting `explorer.exe` automatically restores the tray icon upon `TaskbarCreated`.
- **`FR-CORE-04` — Hybrid Per-Monitor Fullscreen Auto-Pause:** Automatically detect both exclusive D3D fullscreen and borderless fullscreen applications/videos per monitor, pausing non-essential animations, WASAPI FFT, and background widget/HTTP polling within **< 200 ms**.
  - *Acceptance Criteria:* Playing a borderless fullscreen game on Monitor 1 pauses active widget polling and audio FFT in < 200 ms while leaving Monitor 2's Dock usable (unless user selects "Pause All Monitors"); exiting fullscreen resumes smoothly within 300 ms; users can whitelist specific apps.
- **`FR-CORE-05` — Zero-Hook Global Hotkeys:** Register customizable shortcuts via `RegisterHotKey` (`Win + Alt + D` Toggle Dock, `Win + Alt + Z` Quick-Hide Zones, `Win + Alt + ,` Open Settings).
  - *Acceptance Criteria:* Conflicting hotkeys (`ERROR_HOTKEY_ALREADY_REGISTERED`) never crash the app and display a clear warning badge in Settings.
- **`FR-CORE-06` — Cloud Folder & Git Dotfiles Sync + Profiles:**
  - Support `.ijadprofile` ZIP export/import (remapping absolute user paths on import) and Win32 Portable Mode (`portable.flag` → `./data/`).
  - Support **Profile Sync Mode** where users can point configuration storage to a cloud-synced folder (OneDrive, Google Drive, Dropbox, Syncthing) or a local **Git repository** directory.
  - Machine-specific physical monitor EDID bindings (`monitorDevicePath`) are isolated under machine/topology keys so syncing one config repo across a laptop and desktop PC never overwrites the other machine's monitor placements.
  - *Acceptance Criteria:* External updates written by OneDrive or `git pull` trigger debounced hot-reload (`notify`) cleanly without reload loops, preserving comments via `toml_edit`.

---

### 4.2 Multi-Monitor Independent Docks (`FR-DOCK`)

- **`FR-DOCK-01` — Independent Multi-Monitor Dock Instances:** Users can create, configure, duplicate, or remove **multiple independent Docks** (`[[docks]]` in `dock.toml`). Each Dock binds to either a specific physical monitor (identified by stable EDID `monitorDevicePath`), `"primary"`, or `"follow_cursor"`, with independent edge (`Top`, `Bottom`, `Left`, `Right`), layering mode (`Floating + Intellihide`, `Always Visible AppBar`, `Desktop-Only`), optional per-Dock Flavour overrides, and either its own `items` list or live mirroring (`mirror_from = "<dock_id>"`).
  - *Acceptance Criteria:* On a dual-monitor setup, a user can run a Bottom `Glass` Dock with work apps on Monitor 1 and a Left `Fluent` Dock with media/folder stacks on Monitor 2 simultaneously, with independent DPI scaling and independent auto-hide triggers.
- **`FR-DOCK-02` — Universal Windows 11 App Support & Crisp Icons:** Support `.exe`, `.lnk` (clean target icon resolution without shortcut arrow by default), folders, documents, and Microsoft Store/MSIX/UWP apps (enumerated via `FOLDERID_AppsFolder`, launched via `IApplicationActivationManager` using `AUMID`, prioritizing `unplated`/`lightunplated` icons up to 256×256 px).
  - *Acceptance Criteria:* Pinned Microsoft Store apps (e.g., Windows Terminal, WhatsApp, Calculator) launch reliably with zero `WindowsApps` permission errors and render sharply on 100%–200% DPI screens.
- **`FR-DOCK-03` — Event-Driven Running Indicators & Smart Click:** Track running windows via 3-tier matching (process AUMID, `ApplicationFrameHost.exe` child unwrapping, property store + `.exe` path), ignoring cloaked Virtual Desktop windows.
  - *Acceptance Criteria:* Clicking an inactive icon launches it; clicking a single-window running app restores/focuses or minimizes it; clicking a multi-window app cycles or opens a frosted window-switcher popup; `Shift+Click`/Middle-Click opens a new instance; `Ctrl+Shift+Click` runs as Administrator.
- **`FR-DOCK-04` — 60–144 FPS Magnification, Spring Physics & Auto-Hide:** Smooth cosine/parabolic magnification and Flavour-defined motion curves inside a pre-padded headroom HWND (`HTTRANSPARENT` outside active visuals). Auto-hide uses a 2 px **Edge Trigger HWND** (zero `WH_MOUSE_LL`) with configurable dwell delay and shared-monitor-border protection.
  - *Acceptance Criteria:* Rapid horizontal hover at 144 Hz produces zero HWND resize jitter; clicking transparent headroom pixels passes through cleanly to underlying apps; idle CPU/GPU drops to 0% after settling.
- **`FR-DOCK-05` — Drag-and-Drop, Separators, Folder Stacks & Broken Links:** Support `CF_HDROP` and `CFSTR_SHELLIDLIST` (Start Menu drags) for pinning with animated insertion gap, **Drop-to-Open** (> 250 ms hover over an app icon), reordering, and drag-out unpin (> 60 DIP away, never deleting source files). Support visual separators, clickable **Folder Stacks** popups, and persistent broken-link warning badges with *Locate Target*.
  - *Acceptance Criteria:* Dragging a `.txt` file onto a pinned editor icon opens that file in the editor; disconnecting an external drive shows a broken-link badge rather than deleting the Dock entry.
- **`FR-DOCK-06` — Dock Context Menu & Jump Lists (Recent/Pinned Items):** Right-clicking a Dock item opens a clean menu (*Open / New Window, Run as Administrator, Open File Location, Close Window(s), Item Settings, Unpin*) plus an optional **Recent / Pinned Jump List** section parsed safely in pure Rust (`cfb` + `LNK`) from Windows' Recent destinations cache.
  - *Acceptance Criteria:* Applications with valid Windows Jump Lists (e.g., VS Code, Notepad, Word, Explorer) display clickable recent/pinned files; applications with unrecognized or corrupt destination caches fail silently and still show all core context actions with zero crashes.

---

### 4.3 Desktop Zones — Out-of-Process Safe Path (`FR-ZONES`)

- **`FR-ZONES-01` — Safe Reversible Explorer Icon Toggle:** When Desktop Zones is activated, users may choose either **Full Desktop Mode** (safely hiding Explorer's native desktop icons via `WM_COMMAND 0x7402` after checking `IsWindowVisible`) or **Folder Portals Only** (leaving Explorer icons visible).
  - *Acceptance Criteria:* Disabling Zones, triggering an unhandled panic, or uninstalling ItsJustADock unconditionally restores Explorer desktop icons if hidden by the app, without restarting `explorer.exe`.
- **`FR-ZONES-02` — Unified Desktop, Public Desktop & Unlimited Folder Portals:** Dynamically merge `FOLDERID_Desktop` (OneDrive KFM-aware) and `FOLDERID_PublicDesktop` (UAC-aware), filtering `desktop.ini`, and allow creating unlimited **Folder Portals** mirroring any local/network folder with viewport virtualization, sorting, and 150 ms debounced `ReadDirectoryChangesW` updates.
  - *Acceptance Criteria:* Moving Windows Desktop into OneDrive KFM automatically reflects files inside Zones; scrolling a 500-file Folder Portal maintains 60–144 FPS and stays under the RAM budget.
- **`FR-ZONES-03` — Zero OneDrive Cloud Hydration:** Inspect `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`, and `FILE_ATTRIBUTE_OFFLINE` before thumbnail generation; use `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` with a cloud badge for online-only files.
  - *Acceptance Criteria:* Browsing a Zone or Folder Portal containing 50 OneDrive online-only videos triggers **0 bytes** of cloud downloads.
- **`FR-ZONES-04` — Signature UX & Per-Virtual-Desktop Pinning:**
  - **Roll-Up:** Double-clicking a Zone title bar folds it smoothly to ~32 DIP, with optional hover-to-unroll.
  - **Magnetic Snap Alignment:** Snap Zone edges to monitor borders, peer Zones, and grid (8 DIP threshold) with accent alignment guides.
  - **Quick-Hide:** Toggle all Zones via Global Hotkey, System Tray, empty Zone double-click, or opt-in mouse-only `Raw Input` (`WM_INPUT`) wallpaper double-click.
  - **`Win + D` Immunity & Multi-Monitor Topology:** Zones remain visible above `Progman`/`WorkerW` on `Win + D` and persist coordinates relative to physical monitor EDIDs per topology profile.
  - **Per-Virtual-Desktop Pinning:** Each Zone defaults to *"All Virtual Desktops"* and can be pinned to one or more specific Windows 11 Virtual Desktops via public `IVirtualDesktopManager`.
  - *Acceptance Criteria:* Switching from Virtual Desktop 1 to Virtual Desktop 2 hides Zones pinned exclusively to Desktop 1 and displays Zones pinned to Desktop 2 (plus All-Desktop Zones) within 100 ms.
- **`FR-ZONES-05` — Automated Grouping Engine (`Auto-Routing Rules`):** Evaluate ordered rules matching extensions, `globset` filename patterns, and item categories (Folder, `.lnk`, `.exe`, Image, Document, Archive), respecting **Manual Override** pinning and routing unmatched files to a mandatory **Catch-All Zone**.
  - *Acceptance Criteria:* Dropping a new `.pdf` onto the Desktop routes it automatically into the configured "Documents" Zone; dragging it manually to another Zone pins it there so rules do not pull it back.
- **`FR-ZONES-06` — Full Native Shell File Interactivity:** Support Marquee/Lasso selection, `Ctrl/Shift+Click`, `Ctrl+A`, `F2` inline rename (IME-safe), native Shell clipboard (`Ctrl+X/C/V` with cut-dimming), bidirectional OLE drag-and-drop, native **`IContextMenu3`** right-click menu, and **`IFileOperation`** for all moves/copies/deletes/renames.
  - *Acceptance Criteria:* Deleting a file in a Zone moves it to the Windows Recycle Bin (`Shift+Del` prompts permanent delete); pressing `Ctrl+Z` in File Explorer undoes a file move/rename initiated from a Zone; copying a file in Explorer and pressing `Ctrl+V` inside a Zone copies it cleanly.

---

### 4.4 Widgets Module, Shared Data Bus & Sandboxed Luau (`FR-WIDGETS`)

- **`FR-WIDGETS-01` — Centralized Shared Data Bus & User-Mode Sensors:** Single reference-counted Pub-Sub hub publishing `system.cpu`, `system.ram`, `system.disk`, `system.net`, `system.gpu`, `system.npu`, `media.now_playing`, `audio.spectrum`, and optional read-only `hwinfo.sensors`.
  - *Acceptance Criteria:* Running 4 widgets subscribed to CPU polls Windows only once per interval; closing the last audio visualizer terminates WASAPI Loopback capture immediately; zero Ring-0 drivers exist anywhere in the installer or runtime.
- **`FR-WIDGETS-02` — 8 Built-in Widgets (Auto-Adapting to All 4 Flavours):**
  1. **Clock & Date:** Multi-style typography clock (digital/minimal/world clock), 12/24h format, tabular numerals (`tnum`).
  2. **Calendar & Local Holidays:** Interactive monthly calendar grid displaying **local/national public holidays & observances** via:
     - **Bundled offline regional holiday presets** (including Indonesia *Hari Libur Nasional & Cuti Bersama* and major global countries/regions, selectable in Settings and auto-defaulted from OS region),
     - **Local `.ics` (iCalendar) file import**, and
     - **Optional online `.ics` calendar URL subscription** (via Host-Mediated HTTPS with local caching so annual holiday schedules and personal read-only calendars stay up to date).
     - Displays today's highlight, upcoming holiday countdown, and day tooltip details.
  3. **News Feed (RSS / Atom Reader):** Clean, ad-free, tracker-free news widget powered by opt-in **Host-Mediated HTTPS**:
     - Ships optional curated starter RSS/Atom presets by region/topic (e.g., Indonesia National & Tech RSS, Global Tech/World RSS — **disabled/unfetched until user enables the widget**),
     - Allows adding, reordering, or removing arbitrary custom **RSS 2.0 / Atom** feed URLs,
     - Displays scrollable headline cards or compact ticker with source badge & relative publish time, caches feeds locally (configurable refresh interval, default 15 min), and opens articles in the user's default browser on click.
  4. **System Monitor:** Compact or expanded meters/sparklines for CPU, RAM, GPU, NPU (Copilot+ PCs), Disk I/O, and Network RX/TX.
  5. **Media Controls:** Event-driven Windows SMTC card (Spotify, YouTube/browsers, Apple Music, VLC) with album art, adaptive tint, track scrub bar, and Play/Pause/Prev/Next controls.
  6. **Audio Visualizer:** Real-time WASAPI Loopback + `rustfft` bar/wave/radial spectrum with automatic **`-70 dBFS` silence sleep** (0% CPU/GPU when silent > 1.5 s).
  7. **Weather (Opt-In):** Current conditions & multi-day forecast using privacy-friendly Open-Meteo via Host-Mediated HTTPS (manual city/coordinates—no silent GPS/location tracking), cached locally.
  8. **Quick Notes:** Lightweight offline desktop sticky note supporting simple Markdown checklists/bullets, auto-saved atomically to local storage.
  - *Acceptance Criteria:* All 8 widgets render crisply across 100%–200% DPI, harmonize immediately upon live Flavour switching, support Full Click-Through Lock (`WS_EX_TRANSPARENT`) and **Per-Virtual-Desktop Pinning**, and emit **0 network packets** when News, Weather, and online `.ics` subscriptions are disabled.
- **`FR-WIDGETS-03` — 5-Layer Sandboxed Luau Custom Widgets & Hybrid API:** Execute community `.ijadwidget` / folder widgets inside `mlua` Luau with safe stdlib, `sandbox(true)`, 4–8 MB memory limit, 5 ms `set_interrupt` watchdog, scoped local `require`, Hybrid Declarative Taffy + Safe Direct2D Canvas API, `.d.luau` editor typings, per-widget error boundary cards, and < 50 ms hot-reload.
  - *Acceptance Criteria:* A malicious test widget containing `pcall(function() while true do end end)` or an unbounded memory allocation loop is terminated within 5 ms / 8 MB and displays an inline diagnostic card while Dock, Zones, and all other widgets continue at 144 FPS.
- **`FR-WIDGETS-04` — Explicit Permissions & Host-Mediated HTTPS Proxy (`net.http`):** Widgets declare required capabilities in `manifest.toml` (`data.*`, `media.control`, `net.http` + `allowed_domains`).
  - *Acceptance Criteria:* Undeclared APIs are absent from the sandbox; `net.http` permits `HTTPS GET` exclusively to explicitly approved `allowed_domains`, enforces rate limits and disk caching, strips tracking headers, pauses during fullscreen, and prompts explicit user consent when installing/enabling any network-capable community widget.

---

### 4.5 Multi-HIG Desktop Flavours (`FR-FLAVOURS`)

- **`FR-FLAVOURS-01` — 4 Built-in Trademark-Safe Official Flavours:**
  1. **`Fluent` (Default):** Windows 11 Fluent 2 Acrylic (`30 DIP` blur + luminosity + 2% noise + top-lit stroke), `4/8/12 DIP` corners, `Segoe UI Variable`, Fluent System Icons (MIT), elongated Accent pill running indicators, exponential decelerate motion (`167–250 ms`).
  2. **`Glass`:** Layered translucent glass (`28 DIP` blur + `1.35×` saturation + light tint + diagonal Direct2D specular rim + soft ambient shadow), concentric **G2 Squircle** corners, `Inter Variable` (OFL), Lucide icons (ISC, `1.5 px` stroke), parabolic magnification + spring bounce, floating pill tooltips, dot indicators.
  3. **`Adwaita`:** Calm high-legibility GNOME HIG matte/frosted cards (`#222226` Dark / `#FAFAFA` Light, `0 DIP` blur default), `6/12/18 DIP` corners, `Inter Variable` (OFL — official basis of *Adwaita Sans*), Lucide icons (`2.0 px` stroke), critically damped spring motion.
  4. **`Breeze`:** High-density KDE Plasma 6 HIG frosted panels (`14 DIP` blur + `1px` crisp outline, `#232629` Dark / `#EFF0F1` Light), `5/8/10 DIP` corners, `Noto Sans Variable` (OFL), Lucide icons (`1.25 px` stroke), outer-edge accent bar indicators, and **Floating Panel + Auto De-Float** (automatically snaps flush to the screen edge when a maximized window touches the Dock).
  - *Acceptance Criteria:* Every flavour ships complete Dark, Light, and automatic OS High-Contrast modes, passes automated **WCAG AA (≥ 4.5:1)** contrast checks, and uses zero third-party trademarks or copyrighted assets.
- **`FR-FLAVOURS-02` — 5-Layer Token Cascade, Mix & Match, & Live Hot-Swap:** Resolve tokens through `Engine Fallback → Active Flavour → OS State → theme.toml → Per-Module Overrides` into `Arc<ResolvedTheme>`. Signature traits (`magnification`, `corner_smoothing`, `specular_rim`, `auto_defloat`, `blur_radius`, `font_family`, `accent_source`) are individually overridable.
  - *Acceptance Criteria:* Switching between any of the 4 flavours updates all Docks, Zones, built-in Widgets, and Luau widgets (`on_theme_changed(flavour)`) in **< 100 ms** with zero process restarts and 100% preserved state; private OFL WOFF2 fonts load in-memory lazily without touching `C:\Windows\Fonts`.
- **`FR-FLAVOURS-03` — Declarative Community `.ijadflavour` Packs:** Import community ZIP packs restricted strictly to `flavour.toml`, fonts (`.woff2`/`.ttf`/`.otf`), UI glyphs (`.svg`), and `preview.png`.
  - *Acceptance Criteria:* Zero executable code permitted; importer rejects zip-slip paths, symlinks, files exceeding strict size/count budgets (≤ 10 MB total, ≤ 100 files), and clamps out-of-range numeric tokens safely.

---

### 4.6 Settings UI (`FR-SETTINGS`)

- **`FR-SETTINGS-01` — Isolated Native WinUI 3 Process (`windows-reactor`):** Separate executable `itsjustadock-settings.exe` using native Windows 11 Mica styling (unaffected by desktop Flavour chrome), exiting cleanly to **0 MB RAM** on window close.
- **`FR-SETTINGS-02` — Complete Management & 60 Hz Live Preview:** Provide structured navigation pages (*Home/Modules, Docks, Desktop Zones & Auto-Rules, Widgets & Feeds/Calendars/Permissions, Appearance & 4-Flavour Gallery + Mix & Match, Profiles & Cloud/Git Sync, Global Hotkeys, About & Diagnostics*).
  - *Acceptance Criteria:* Dragging sliders streams `PreviewPatch` IPC at up to 60 Hz with live desktop updates behind the Settings window and commits comment-preserving TOML via `toml_edit` after 300 ms debounce.

---

### 4.7 Shell Integration & Dual Packaging (`FR-SHELL`, `FR-DIST`)

- **`FR-SHELL-01` — Windows 11 Modern Context Menu (`IExplorerCommand`):** Ultra-thin pure-Rust COM DLL (< 300 KB) adding an *ItsJustADock* submenu in File Explorer's top-level Windows 11 menu: *"Pin to Dock"* (offering target Dock selection when multiple Docks are configured) and *"Create Folder Portal"* (for directories).
  - *Acceptance Criteria:* Clicking an action forwards paths over SDDL-locked Named Pipe IPC without loading Direct2D, Luau, or WinUI 3 into `explorer.exe`.
- **`FR-DIST-01` — Dual Open-Source Distribution & Clean Uninstall:** Ship synchronized `x64` and `ARM64` builds via **Microsoft Store MSIX Bundle** (no internal updater, free Microsoft Store signing) and **Win32 Inno Setup Installer (+ optional Sparse Package)** via GitHub Releases & **`microsoft/winget-pkgs`** (SignPath Foundation OSS signing), plus Portable `.zip`.
  - *Acceptance Criteria:* Store MSIX passes certification cleanly with `runFullTrust` + standard `internetClient` (for opt-in RSS/Weather/ICS widgets); uninstalling via either track cleanly shuts down processes, restores Explorer desktop icons if hidden, and removes Sparse Package/auto-start registrations.

---

## 5. Key End-to-End User Journeys

1. **First-Run Setup (< 20 s):** User installs via Microsoft Store or `winget install ItsJustADock.ItsJustADock` → Onboarding appears → selects `Glass` or keeps `Fluent` → keeps Dock + Widgets ON (leaves Zones OFF or opts in to Full Desktop/Portals) → Dock glides in cleanly above/opposite Taskbar pre-seeded with real installed apps.
2. **Multi-Monitor Independent Dock Setup:** User opens *Settings → Docks → Add Dock* → selects Monitor 2 (`"LG UltraGear 27\""` via EDID) → chooses Left edge + `Breeze` Auto De-Float override → pins creative tools independently from Monitor 1's Bottom Dock.
3. **One-Click Live Flavour Switch:** User opens *Settings → Appearance → Desktop Flavour* → clicks `Adwaita` → within 100 ms, Docks, Zones, Calendar, News, Media, and custom Luau widgets transition seamlessly to crisp matte cards & `Inter Variable` with zero restart; user then enables *Auto De-Float* toggle for a custom mix-and-match setup.
4. **Calendar Holidays & Privacy-First News Setup:** User enables **Calendar** (selects `Indonesia — National Holidays` preset + optionally imports work `.ics`) and **News Feed** (picks Indonesian/Global Tech RSS presets or pastes a favorite blog RSS URL) → Settings explicitly shows enabled feed domains → widget updates cleanly via Host-Mediated HTTPS and pauses automatically during fullscreen gaming.
5. **Safe Desktop Zones & Emergency Recovery:** User enables Zones Full Desktop Mode → Explorer icons hide reversibly → files auto-route into *Documents*, *Media*, and *Work Portal* → user renames a file (`F2`), deletes one to Recycle Bin (`Del`), and presses `Ctrl+Z` to undo. If user later disables Zones or uninstalls, native Explorer icons reappear intact.
6. **Gaming Session Auto-Pause:** User launches an anti-cheat game in borderless fullscreen → within 200 ms, widget animations, WASAPI FFT, sensor polling, and RSS timers pause → 0% CPU interference, zero AV/anti-cheat warnings → closing the game resumes widgets smoothly.

---

## 6. Non-Functional Requirements (NFRs)

### 6.1 Pragmatic Performance Budget
Resource limits prioritize smooth, jitter-free UX while keeping footprint drastically lower than WebView2/Electron alternatives:

| Scenario | Private Working Set RAM | CPU Usage | Latency / Responsiveness |
| :--- | :--- | :--- | :--- |
| **Core Runner only** (all modules OFF) | **≤ 8 MB** | **0.0% idle** | Cold start < 150 ms |
| **Disabled module delta** | **~0 MB** | **0.0%** | 0 threads, 0 GPU surfaces |
| **Single Dock active** (15–20 icons) | **≤ 20 MB** (+≤ 8 MB per additional Dock) | **0.0% idle** / < 2% at 144 Hz zoom | Input-to-frame < 8 ms |
| **Desktop Zones active** (4 zones + 100 files) | **≤ 30 MB** | **0.0% idle** | File-change reflect < 100 ms |
| **Widgets active** (built-in suite + 2 Luau) | **≤ 40 MB** | **< 1.5% average** | Fullscreen auto-pause **< 200 ms** |
| **Settings UI** (separate process) | **0 MB when closed** | **0.0% when closed** | Launch < 300 ms; Live Flavour swap < 100 ms |

### 6.2 Security, Anti-Cheat & Antivirus Safety
- **Zero-Compromise Invariants:** Zero DLL injection into `explorer.exe`, zero `WH_MOUSE_LL`/`WH_KEYBOARD_LL` hooks, zero Ring-0 drivers, zero binary packers (UPX), and minimum `PROCESS_QUERY_LIMITED_INFORMATION` for window matching.
- **IPC Isolation:** Named Pipes locked to active user SID via SDDL.
- **Extensibility Containment:** 5-layer Luau sandbox, declarative-only `.ijadflavour` packs (zip-slip/zip-bomb hardened), read-only bounds-checked Jump List parser, and domain-allowlisted Host-Mediated HTTPS (`HTTPS GET` only, TLS certificate verification enforced, zero raw sockets).

### 6.3 Privacy & Zero-Telemetry Guarantee
- **0 telemetry endpoints, 0 analytics SDKs, 0 user accounts, 0 auto-uploaded crash dumps.**
- **Explicit Network Boundary:** When only offline modules/widgets are active (Dock, Zones, Clock, Offline Calendar, System Monitor, Media, Audio Visualizer, Quick Notes), ItsJustADock makes **zero outbound network connections**. Network traffic occurs strictly for explicitly user-enabled News RSS/Atom feeds, Weather, online `.ics` URLs, user-approved Luau `allowed_domains`, or manual Win32 update checks.

### 6.4 Accessibility, Localization & Visual Resilience
- **Accessibility:** Full `accesskit` UI Automation tree on Direct2D surfaces + native WinUI 3 accessibility in Settings; WCAG AA (≥ 4.5:1) contrast verified in CI; automatic compliance with OS **High Contrast**, **Reduced Motion**, **Transparency Effects OFF**, and **Battery Saver**.
- **Localization:** Project Fluent `.ftl` bundles shipping **`en-US`** and **`id-ID`** at `v1.0` with zero hardcoded UI strings.
- **Reliability:** < 100 ms GPU Device Loss recovery (`GenerationId` + WARP fallback), atomic `toml_edit` saves with automatic pre-migration backups, 24-hour soak stability with zero handle leaks, and full `Win + D` resilience on Windows 11 24H2+.

---

## 7. Zero-Telemetry Success Metrics & `v1.0` Launch Readiness Gates

Because ItsJustADock collects zero in-app telemetry, `v1.0` launch readiness and product health are measured exclusively through objective engineering gates and public ecosystem signals:

1. **Automated CI Gates (`windows-latest` x64 + `windows-11-arm` ARM64):** 100% green `cargo fmt`, `cargo clippy -D warnings`, `cargo deny`, unit/integration tests, 9-variant Multi-Flavour Direct2D WARP visual golden snapshots, Luau sandbox hostile-script tests, Jump List fuzz/safety tests, and zero Win32 handle-leak regressions.
2. **Physical Windows 11 QA Sign-Off:** Verified on physical `x64` and `ARM64` Windows 11 24H2+ hardware across mixed-DPI multi-monitor hot-plugging, `Win + D`, Virtual Desktops, OneDrive KFM online-only files, 24-hour continuous soak test (flat RAM/handle curve), and popular anti-cheat titles.
3. **Store & Security Trust:** Clean Microsoft Store `v1.0` certification, 0/70+ antivirus detections on VirusTotal pre-release scans, SignPath Foundation Authenticode signing active for Win32/Winget builds, and 0 reported `explorer.exe` crashes.
4. **Open-Source Community Health:** Public adoption across Microsoft Store & Winget downloads, community-contributed `.ijadwidget` scripts, `.ijadflavour` packs, holiday/RSS community presets, and additional Fluent `.ftl` language translations.
