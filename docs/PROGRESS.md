# ItsJustADock — Progress Tracking & Execution Roadmap (`v1.0.0`)

> **Source of Truth for Execution State** · Synchronized with [BUILD_PLAN.md](./BUILD_PLAN.md), [GitHub Milestones](https://github.com/wirayanto/itsjustadock/milestones), and [GitHub Issues](https://github.com/wirayanto/itsjustadock/issues)  
> **Cadence Rule:** `1 Ticket = 1 Atomic Branch & PR` · Every ticket PR **must** update this file and reference `Closes #<issue>`  
> **Last Updated:** 2026-12-28 (`feat/p0-09-core-runner`)

---

## 1. Executive Progress Dashboard

| Phase | Milestone | Target Tag | Done / Total | Progress | Status |
| :--- | :--- | :--- | :---: | :---: | :--- |
| **Phase 0** — Foundation, Workspace & Dual-Arch Windows CI | [Milestone #1](https://github.com/wirayanto/itsjustadock/milestone/1) | `v0.1.0-alpha` | **9 / 9** | `100.0%` | `DONE` |
| **Phase 1** — Multi-Monitor Independent Dock MVP | [Milestone #2](https://github.com/wirayanto/itsjustadock/milestone/2) | `v0.2.0-alpha` | **0 / 10** | `0.0%` | `READY` |
| **Phase 2** — Out-of-Process Desktop Zones | [Milestone #3](https://github.com/wirayanto/itsjustadock/milestone/3) | `v0.3.0-alpha` | **0 / 9** | `0.0%` | `QUEUED` |
| **Phase 3** — Widgets, Shared Data Bus, Host-Mediated HTTPS & Luau | [Milestone #4](https://github.com/wirayanto/itsjustadock/milestone/4) | `v0.4.0-beta` | **0 / 10** | `0.0%` | `QUEUED` |
| **Phase 4** — Multi-HIG Flavours Full Polish, Native Settings UI & Sync | [Milestone #5](https://github.com/wirayanto/itsjustadock/milestone/5) | `v0.9.0-rc` | **0 / 9** | `0.0%` | `QUEUED` |
| **Phase 5** — Shell Integration, Dual Packaging, Hardening & Launch | [Milestone #6](https://github.com/wirayanto/itsjustadock/milestone/6) | `v1.0.0 GA` | **0 / 7** | `0.0%` | `QUEUED` |
| **TOTAL (`v1.0.0` Full Scope)** | [All Milestones](https://github.com/wirayanto/itsjustadock/milestones) | **`v1.0.0` GA** | **9 / 54** | **`16.7%`** | **`ACTIVE`** |

### Status & Verification Tier Legend

| Code | Meaning |
| :--- | :--- |
| `DONE` | Merged to `main` via squash-merge with both `Windows (x64)` & `Windows (arm64)` CI green; linked GitHub Issue closed |
| `IN_PROGRESS` | Active feature branch / open PR under development or CI verification |
| `READY` | All upstream dependencies are `DONE` — unlocked to start immediately |
| `BLOCKED` | Waiting on one or more upstream tickets |
| `QA_PENDING` | Code & CI green; awaiting physical Windows 11 `24H2+` hardware sign-off (`Tier 3`) |
| `T1` | **Pure-Logic (`#![forbid(unsafe_code)]`)** — deterministic unit tests pass on Linux & Windows CI |
| `T2` | **Windows-Native Headless CI** — Win32/COM/Named Pipe/Direct2D WARP/handle-leak tests on `windows-latest` & `windows-11-arm` |
| `T3` | **Physical Windows 11 `24H2+` QA** — manual real-hardware verification (`HostBackdropBrush`, `Win + D`, mixed-DPI, anti-cheat, 24h soak) |

---

## 2. Active Phase Critical Path & Execution Waves (`Phase 0` -> `v0.1.0-alpha`)

```mermaid
flowchart LR
    subgraph W1["Wave 1 (DONE)"]
        P01["P0-01 (#3): Workspace & CI (DONE)"]
        P02["P0-02 (#4): ijad-core (DONE)"]
        P01 --> P02
    end

    subgraph W2["Wave 2 (DONE)"]
        P03["P0-03 (#5): ijad-flavour (DONE)"]
        P05["P0-05 (#7): ijad-ipc (DONE)"]
    end

    subgraph W3["Wave 3 (DONE)"]
        P04["P0-04 (#6): ijad-config (DONE)"]
        P06["P0-06 (#8): ijad-win32 Core (DONE)"]
    end

    subgraph W4["Wave 4 (DONE)"]
        P07["P0-07 (#9): ijad-win32 Fullscreen/OS (DONE)"]
        P08["P0-08 (#10): ijad-gfx HostBackdrop/WARP (DONE)"]
    end

    subgraph W5["Wave 5 (DONE -> v0.1.0-alpha)"]
        P09["P0-09 (#11): apps/itsjustadock Runner (DONE)"]
    end

    P02 --> P03
    P02 --> P05
    P03 --> P04
    P05 --> P06
    P06 --> P07
    P03 --> P08
    P06 --> P08
    P04 --> P09
    P07 --> P09
    P08 --> P09
```

**Recommended Next Sequence:** Verify physical Windows 11 smoke check & tag `v0.1.0-alpha` -> begin Phase 1 (`P1-01` `#12`).

---

## 3. Master Ticket Ledger (All 54 Tickets)

### Phase 0 — Foundation, Workspace & Dual-Arch Windows CI (`v0.1.0-alpha`) · [Milestone #1](https://github.com/wirayanto/itsjustadock/milestone/1)

**Exit Gate:** Core Runner cold start `< 150 ms`, idle RAM `<= 8 MB`, `0.0%` idle CPU, Named Pipe IPC + EDID + Fullscreen Auto-Pause + WARP golden test green on `x64` & `ARM64`.

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P0-01`** | [#3](https://github.com/wirayanto/itsjustadock/issues/3) | `W1` | Workspace root, `.github/` | — | `T1/T2` | `DONE` | [#1](https://github.com/wirayanto/itsjustadock/pull/1) (`8147204`) | Initialize 12-crate + 2-binary workspace & dual-arch Windows CI |
| **`P0-02`** | [#4](https://github.com/wirayanto/itsjustadock/issues/4) | `W1` | `ijad-core` | `P0-01` | `T1` | `DONE` | [#2](https://github.com/wirayanto/itsjustadock/pull/2) (`51c22d4`) | Implement ijad-core domain models, hexagonal traits & core math |
| **`P0-03`** | [#5](https://github.com/wirayanto/itsjustadock/issues/5) | `W2` | `ijad-flavour` | `P0-02` | `T1` | `DONE` | [#59](https://github.com/wirayanto/itsjustadock/pull/59) (`80f886e`) | Implement ijad-flavour 5-layer cascade, G2 Squircle & WCAG AA validator |
| **`P0-04`** | [#6](https://github.com/wirayanto/itsjustadock/issues/6) | `W3` | `ijad-config` | `P0-03` | `T1/T2` | `DONE` | [#60](https://github.com/wirayanto/itsjustadock/pull/60) (`b3e821e`) | Implement ijad-config modular TOML schemas, toml_edit atomic saves & watcher |
| **`P0-05`** | [#7](https://github.com/wirayanto/itsjustadock/issues/7) | `W2` | `ijad-ipc` | `P0-02` | `T1` | `DONE` | [#61](https://github.com/wirayanto/itsjustadock/pull/61) (`f1964a8`) | Implement ijad-ipc protocol v1 JSON schema & 4-byte framing codec |
| **`P0-06`** | [#8](https://github.com/wirayanto/itsjustadock/issues/8) | `W3` | `ijad-win32` | `P0-05` | `T2` | `DONE` | [#62](https://github.com/wirayanto/itsjustadock/pull/62) (`1ddebd2`) | Implement ijad-win32 RAII wrappers: SDDL Named Pipe, DPI, EDID, Tray & Hotkeys |
| **`P0-07`** | [#9](https://github.com/wirayanto/itsjustadock/issues/9) | `W4` | `ijad-win32` | `P0-06` | `T2` | `DONE` | [#64](https://github.com/wirayanto/itsjustadock/pull/64) (`9834898`) | Implement ijad-win32 SetWinEventHook Fullscreen Auto-Pause & OS appearance listener |
| **`P0-08`** | [#10](https://github.com/wirayanto/itsjustadock/issues/10) | `W4` | `ijad-gfx` | `P0-03`, `P0-06` | `T2` | `DONE` | [#65](https://github.com/wirayanto/itsjustadock/pull/65) (`48ee06e`) | Implement ijad-gfx HostBackdrop, Direct2D/Taffy, device-loss recovery, WARP & AccessKit |
| **`P0-09`** | [#11](https://github.com/wirayanto/itsjustadock/issues/11) | `W5` | `apps/itsjustadock` | `P0-04`, `P0-07`, `P0-08` | `T2/T3` | `DONE` | `feat/p0-09-core-runner` | Implement Core Runner tray app, lazy ModuleRuntime, i18n (.ftl) & --debug-overlay |

### Phase 1 — Multi-Monitor Independent Dock MVP (`v0.2.0-alpha`) · [Milestone #2](https://github.com/wirayanto/itsjustadock/milestone/2)

**Exit Gate:** Multi-monitor independent `[[docks]]` across 4 edges, mixed-DPI, Store/MSIX apps, Folder Stacks, safe `cfb` Jump Lists, Dock `<= 20 MB` RAM (`+<= 8 MB` per extra Dock), zero handle leaks.

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P1-01`** | [#12](https://github.com/wirayanto/itsjustadock/issues/12) | `W6` | `ijad-win32` | `P0-06` | `T2` | `READY` | — | Implement High-DPI Shell icon extraction & Microsoft Store/MSIX app activation |
| **`P1-02`** | [#13](https://github.com/wirayanto/itsjustadock/issues/13) | `W7` | `ijad-win32`, `ijad-dock` | `P1-01` | `T1/T2` | `BLOCKED` | — | Implement 3-tier event-driven Running Indicator matcher & cloak filter |
| **`P1-03`** | [#14](https://github.com/wirayanto/itsjustadock/issues/14) | `W7` | `ijad-dock`, `ijad-gfx` | `P0-08`, `P1-01` | `T1/T2` | `BLOCKED` | — | Implement Multi-Dock controller ([[docks]]), mirroring & 4-edge Taffy layout |
| **`P1-04`** | [#15](https://github.com/wirayanto/itsjustadock/issues/15) | `W8` | `ijad-dock`, `ijad-gfx` | `P1-03` | `T1/T2` | `BLOCKED` | — | Implement zoom headroom HWND, 60-144 FPS magnification spring & WARP snapshot |
| **`P1-05`** | [#16](https://github.com/wirayanto/itsjustadock/issues/16) | `W8` | `ijad-win32`, `ijad-dock` | `P1-03` | `T1/T2/T3` | `BLOCKED` | — | Implement 2 px Edge Trigger HWND, Intellihide, AppBar & Taskbar coexistence |
| **`P1-06`** | [#17](https://github.com/wirayanto/itsjustadock/issues/17) | `W9` | `ijad-dock`, `ijad-win32` | `P1-02`, `P1-04` | `T1/T2` | `BLOCKED` | — | Implement Smart Click, multi-window switcher popup & Broken-Link recovery |
| **`P1-07`** | [#18](https://github.com/wirayanto/itsjustadock/issues/18) | `W9` | `ijad-win32`, `ijad-dock` | `P1-04` | `T1/T2/T3` | `BLOCKED` | — | Implement COM IDropTarget pinning, Drop-to-Open, reorder & drag-out unpin |
| **`P1-08`** | [#19](https://github.com/wirayanto/itsjustadock/issues/19) | `W9` | `ijad-dock`, `ijad-gfx` | `P1-03` | `T1/T2` | `BLOCKED` | — | Implement Dock Separators & frosted Folder Stacks grid/list popup |
| **`P1-09`** | [#20](https://github.com/wirayanto/itsjustadock/issues/20) | `W10` | `ijad-dock` | `P1-06` | `T1` | `BLOCKED` | — | Implement Dock context menu & zero-unsafe pure-Rust cfb Jump Lists parser |
| **`P1-10`** | [#21](https://github.com/wirayanto/itsjustadock/issues/21) | `W10` | `ijad-dock`, `apps/itsjustadock` | `P1-09` | `T2/T3` | `BLOCKED` | — | Wire Dock AccessKit nodes, en-US/id-ID .ftl strings & tag v0.2.0-alpha |

### Phase 2 — Out-of-Process Desktop Zones (`v0.3.0-alpha`) · [Milestone #3](https://github.com/wirayanto/itsjustadock/milestone/3)

**Exit Gate:** Zero-DLL-injection Desktop Zones & Folder Portals immune to `Win + D` (`24H2+`), Per-Virtual-Desktop Pinning, 0-byte OneDrive cloud hydration, Zones `<= 30 MB` RAM.

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P2-01`** | [#22](https://github.com/wirayanto/itsjustadock/issues/22) | `W11` | `ijad-win32`, `ijad-zones` | `P0-07` | `T2` | `READY` | — | Implement reversible Explorer desktop icon toggle & panic-hook restoration |
| **`P2-02`** | [#23](https://github.com/wirayanto/itsjustadock/issues/23) | `W11` | `ijad-win32`, `ijad-zones` | `P0-07` | `T1/T2/T3` | `READY` | — | Implement Win+D Immunity Z-Order controller & Per-Virtual-Desktop Pinning |
| **`P2-03`** | [#24](https://github.com/wirayanto/itsjustadock/issues/24) | `W11` | `ijad-win32`, `ijad-zones` | `P0-06` | `T2` | `READY` | — | Implement merged Desktop + Public Desktop + Folder Portals & ReadDirectoryChangesW watcher |
| **`P2-04`** | [#25](https://github.com/wirayanto/itsjustadock/issues/25) | `W12` | `ijad-win32`, `ijad-zones` | `P2-03` | `T1/T2/T3` | `BLOCKED` | — | Implement OneDrive Files On-Demand anti-hydration guard & cloud badges |
| **`P2-05`** | [#26](https://github.com/wirayanto/itsjustadock/issues/26) | `W12` | `ijad-zones` | `P2-03` | `T1` | `BLOCKED` | — | Implement pure-Rust globset Auto-Routing Rules Engine, Manual Override & Catch-All |
| **`P2-06`** | [#27](https://github.com/wirayanto/itsjustadock/issues/27) | `W13` | `ijad-zones`, `ijad-gfx` | `P2-02`, `P2-05` | `T2` | `BLOCKED` | — | Implement viewport-virtualized Zone card renderer, Roll-Up spring & Magnetic Snap |
| **`P2-07`** | [#28](https://github.com/wirayanto/itsjustadock/issues/28) | `W13` | `ijad-win32`, `ijad-zones` | `P2-06` | `T1/T2/T3` | `BLOCKED` | — | Implement Quick-Hide (hotkey, tray, Zone double-click & opt-in mouse Raw Input) |
| **`P2-08`** | [#29](https://github.com/wirayanto/itsjustadock/issues/29) | `W14` | `ijad-win32`, `ijad-zones` | `P2-06` | `T2/T3` | `BLOCKED` | — | Implement COM IFileOperation, IContextMenu3, OLE DnD, Marquee, F2 rename & Shell Clipboard |
| **`P2-09`** | [#30](https://github.com/wirayanto/itsjustadock/issues/30) | `W14` | `ijad-zones`, `apps/itsjustadock` | `P2-08` | `T2/T3` | `BLOCKED` | — | Wire Zones AccessKit nodes, en-US/id-ID .ftl strings & tag v0.3.0-alpha |

### Phase 3 — Widgets, Shared Data Bus, Host-Mediated HTTPS & Luau (`v0.4.0-beta`) · [Milestone #4](https://github.com/wirayanto/itsjustadock/milestone/4)

**Exit Gate:** All 8 built-in widgets, Shared Data Bus, WinHTTP proxy, and 5-layer Luau sandbox verified on `x64` & `ARM64` (`<= 35–40 MB` RAM, `< 200 ms` fullscreen auto-pause, 0 offline packets).

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P3-01`** | [#31](https://github.com/wirayanto/itsjustadock/issues/31) | `W15` | `ijad-databus`, `ijad-win32` | `P0-07` | `T1/T2` | `READY` | — | Implement ref-counted SharedDataBus, user-mode CPU/RAM/Disk/Net/GPU/NPU & HWiNFO SHM |
| **`P3-02`** | [#32](https://github.com/wirayanto/itsjustadock/issues/32) | `W15` | `ijad-databus` | `P3-01` | `T1/T2` | `BLOCKED` | — | Implement WinRT SMTC media listener & WASAPI Loopback + rustfft silence sleep |
| **`P3-03`** | [#33](https://github.com/wirayanto/itsjustadock/issues/33) | `W15` | `ijad-win32`, `ijad-net` | `P0-02`, `P0-07` | `T1/T2` | `READY` | — | Implement WinHttpClient & Host-Mediated HTTPS GET policy engine (allowlist/cache/rate limit) |
| **`P3-04`** | [#34](https://github.com/wirayanto/itsjustadock/issues/34) | `W16` | `ijad-net` | `P3-03` | `T1` | `BLOCKED` | — | Implement feed-rs RSS/Atom, icalendar + jiff ICS, Open-Meteo & offline holiday packs (id-ID/en-US) |
| **`P3-05`** | [#35](https://github.com/wirayanto/itsjustadock/issues/35) | `W16` | `ijad-widgets`, `ijad-gfx` | `P2-02`, `P3-01`, `P3-02` | `T2` | `BLOCKED` | — | Implement Widget window host & 4 offline widgets (Clock, System Monitor, Media, Visualizer) |
| **`P3-06`** | [#36](https://github.com/wirayanto/itsjustadock/issues/36) | `W17` | `ijad-widgets`, `ijad-net` | `P3-04`, `P3-05` | `T1/T2` | `BLOCKED` | — | Implement 4 productivity/opt-in widgets (Calendar, News RSS, Weather, Quick Notes) |
| **`P3-07`** | [#37](https://github.com/wirayanto/itsjustadock/issues/37) | `W17` | `ijad-widgets` | `P3-01`, `P3-03` | `T1/T2` | `BLOCKED` | — | Implement 5-layer mlua Luau 0.740 sandbox & hostile-script CI security suite |
| **`P3-08`** | [#38](https://github.com/wirayanto/itsjustadock/issues/38) | `W18` | `ijad-widgets`, `ijad-gfx` | `P3-07` | `T1/T2` | `BLOCKED` | — | Implement Hybrid Declarative Taffy + Safe Canvas Luau bridge, frozen flavour.* & hot-reload |
| **`P3-09`** | [#39](https://github.com/wirayanto/itsjustadock/issues/39) | `W18` | `docs/`, `examples/` | `P3-08` | `T1` | `BLOCKED` | — | Generate .d.luau VS Code typings & 3 starter community widget examples |
| **`P3-10`** | [#40](https://github.com/wirayanto/itsjustadock/issues/40) | `W18` | `ijad-widgets`, `apps/itsjustadock` | `P3-09` | `T2/T3` | `BLOCKED` | — | Wire Widgets AccessKit nodes, en-US/id-ID .ftl, ARM64 Luau check & tag v0.4.0-beta |

### Phase 4 — Multi-HIG Flavours Full Polish, Native Settings UI & Sync (`v0.9.0-rc`) · [Milestone #5](https://github.com/wirayanto/itsjustadock/milestone/5)

**Exit Gate:** All 4 official flavours (`Fluent`, `Glass`, `Adwaita`, `Breeze`) passing `9/9` WARP Golden Matrix & WCAG AA, isolated WinUI 3 Settings UI (`0 MB` closed), Onboarding (`< 20 s`), Cloud/Git Sync.

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P4-01`** | [#41](https://github.com/wirayanto/itsjustadock/issues/41) | `W19` | `ijad-gfx` | `P0-08` | `T2` | `READY` | — | Implement lazy private in-memory WOFF2 font loader & Direct2D SVG glyph renderer |
| **`P4-02`** | [#42](https://github.com/wirayanto/itsjustadock/issues/42) | `W19` | `ijad-flavour`, `ijad-gfx`, `ijad-dock` | `P4-01` | `T1/T2` | `BLOCKED` | — | Complete full visual & behavioral polish for Fluent, Glass, Adwaita & Breeze flavours |
| **`P4-03`** | [#43](https://github.com/wirayanto/itsjustadock/issues/43) | `W20` | `ijad-flavour`, `ijad-gfx` | `P4-02` | `T1/T2` | `BLOCKED` | — | Implement hardened .ijadflavour importer, 9-variant WARP Golden Matrix & < 100 ms live swap |
| **`P4-04`** | [#44](https://github.com/wirayanto/itsjustadock/issues/44) | `W20` | `apps/itsjustadock-settings` | `P0-05`, `P4-02` | `T2/T3` | `BLOCKED` | — | Bootstrap isolated WinUI 3 itsjustadock-settings (windows-reactor) & 60 Hz PreviewPatch |
| **`P4-05`** | [#45](https://github.com/wirayanto/itsjustadock/issues/45) | `W21` | `apps/itsjustadock-settings` | `P4-04` | `T2/T3` | `BLOCKED` | — | Implement Settings UI Part 1: Home/Modules, Multi-Dock Manager & Zones Auto-Rules |
| **`P4-06`** | [#46](https://github.com/wirayanto/itsjustadock/issues/46) | `W21` | `apps/itsjustadock-settings` | `P4-04`, `P3-06` | `T2/T3` | `BLOCKED` | — | Implement Settings UI Part 2: Widgets Manager & 4-Flavour Gallery / Mix-and-Match |
| **`P4-07`** | [#47](https://github.com/wirayanto/itsjustadock/issues/47) | `W21` | `apps/itsjustadock-settings`, `ijad-config` | `P4-04` | `T1/T2/T3` | `BLOCKED` | — | Implement Settings UI Part 3: Profiles & Cloud/Git Sync, Hotkeys & About/Diagnostics |
| **`P4-08`** | [#48](https://github.com/wirayanto/itsjustadock/issues/48) | `W22` | `apps/itsjustadock-settings`, `apps/itsjustadock` | `P4-06` | `T2/T3` | `BLOCKED` | — | Implement 3-Step First-Run Onboarding (< 20 s) with safe desktop icon consent |
| **`P4-09`** | [#49](https://github.com/wirayanto/itsjustadock/issues/49) | `W22` | Workspace | `P4-08` | `T1/T2/T3` | `BLOCKED` | — | Audit en-US/id-ID .ftl translations, trademark/IP compliance, 9/9 WARP & tag v0.9.0-rc |

### Phase 5 — Shell Integration, Dual Packaging, Hardening & Launch (`v1.0.0 GA`) · [Milestone #6](https://github.com/wirayanto/itsjustadock/milestone/6)

**Exit Gate:** `< 300 KB` `ijad_shell_ext.dll`, WACK-validated Store MSIX Bundle (`x64`+`ARM64`), SignPath-signed Win32 Inno Setup + Sparse Package + Winget + Portable `.zip`, 24h soak green, `v1.0.0` GA live.

| Ticket | Issue | Wave | Crate(s) | Depends On | Tier | Status | PR / Commit | Scope |
| :--- | :---: | :---: | :--- | :--- | :---: | :---: | :--- | :--- |
| **`P5-01`** | [#50](https://github.com/wirayanto/itsjustadock/issues/50) | `W23` | `crates/ijad-shell-ext` | `P0-05`, `P1-03`, `P2-03` | `T2/T3` | `BLOCKED` | — | Implement ultra-thin < 300 KB ijad_shell_ext.dll (IExplorerCommand -> Named Pipe IPC) |
| **`P5-02`** | [#51](https://github.com/wirayanto/itsjustadock/issues/51) | `W23` | `packaging/msix/` | `P4-09`, `P5-01` | `T2/T3` | `BLOCKED` | — | Create Track A Microsoft Store MSIX Bundle (x64 + ARM64, winapp pack, WACK check) |
| **`P5-03`** | [#52](https://github.com/wirayanto/itsjustadock/issues/52) | `W23` | `packaging/inno/`, `packaging/sparse/` | `P4-09`, `P5-01` | `T2/T3` | `BLOCKED` | — | Create Track B Win32 Inno Setup + Sparse Package + Clean Uninstall + Portable .zip |
| **`P5-04`** | [#53](https://github.com/wirayanto/itsjustadock/issues/53) | `W24` | `.github/workflows/release.yml` | `P5-02`, `P5-03` | `T2` | `BLOCKED` | — | Add tag-triggered release.yml (x64/ARM64 builds, SignPath signing, SHA256SUMS, wingetcreate) |
| **`P5-05`** | [#54](https://github.com/wirayanto/itsjustadock/issues/54) | `W24` | `docs/`, Partner Center | `P5-02` | `T3` | `BLOCKED` | — | Prepare Microsoft Store submission package, VirusTotal scan & certification review |
| **`P5-06`** | [#55](https://github.com/wirayanto/itsjustadock/issues/55) | `W25` | Physical QA | `P5-02`, `P5-03` | `T3` | `BLOCKED` | — | Execute Tier 3 Physical Windows 11 24H2+ QA Checklist & 24-hour soak test (x64 & ARM64) |
| **`P5-07`** | [#56](https://github.com/wirayanto/itsjustadock/issues/56) | `W25` | `docs/`, Repo | `P5-04`, `P5-05`, `P5-06` | `T3` | `BLOCKED` | — | Finalize README, CHANGELOG, SDK guides, issue templates & launch v1.0.0 GA |

---

## 4. Measurable Performance & Quality Scorecards

| Metric | Target Budget | Enforced At | Verification Method |
| :--- | :--- | :--- | :--- |
| Core Runner Cold Start | `< 150 ms` | `v0.1.0-alpha` (`P0-09`) | Timed Windows 11 startup check |
| Core Runner Idle RAM / CPU | `<= 8 MB` / `0.0%` | `v0.1.0-alpha` (`P0-09`) | Private Working Set + CI handle-leak check |
| Active Dock RAM / Zoom Tick | `<= 20 MB` / `< 0.05 ms` | `v0.2.0-alpha` (`P1-10`) | `criterion` benchmark + Windows CI |
| Active Zones RAM / Rule Routing | `<= 30 MB` / `< 1 ms` (1k files) | `v0.3.0-alpha` (`P2-09`) | `criterion` benchmark + 500-file scroll check |
| Fullscreen Auto-Pause Latency | `< 200 ms` | `v0.4.0-beta` (`P3-10`) | Event-hook integration test & physical QA |
| Active Widgets RAM / Luau Tick | `<= 35–40 MB` / `< 0.5 ms` | `v0.4.0-beta` (`P3-10`) | Hostile-script sandbox suite + `criterion` |
| Settings UI Closed Footprint | `0 MB` RAM (`exit(0)`) | `v0.9.0-rc` (`P4-04`) | Process termination integration test |
| Visual & Accessibility Matrix | `9/9` WARP PNGs + WCAG AA `>= 4.5:1` | `v0.9.0-rc` (`P4-03`) | Headless Direct2D WARP CI (`x64` & `ARM64`) |
| Shell Extension DLL Footprint | `< 300 KB` (zero D2D/Luau/WinUI) | `v1.0.0` GA (`P5-01`) | CI binary size gate + `dumpbin /imports` |
| Long-Running Soak Stability | 24h flat RAM & handle curve | `v1.0.0` GA (`P5-06`) | Tier 3 soak test on physical `x64` & `ARM64` |

---

## 5. PR Cadence & Tracking Governance

1. **1 Ticket = 1 Atomic Branch & PR:** Branch naming follows `feat/p<phase>-<num>-<slug>` (e.g., `feat/p0-03-ijad-flavour`).
2. **Synchronized Tracker Update (Mandatory):** Every ticket PR **must**:
   - Update its row and Executive Dashboard totals in `docs/PROGRESS.md` (marking newly unblocked downstream tickets `READY`).
   - Include `Closes #<issue>` in the PR description so merging automatically closes the GitHub Issue and advances the GitHub Milestone progress bar.
3. **Dual-Arch Windows CI Gate:** Squash-merge to `main` only after both `Windows (x64)` (`windows-latest`) and `Windows (arm64)` (`windows-11-arm`) pass `cargo fmt`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `--features store-build`, `cargo test --workspace --locked`, `cargo build --workspace --release --locked`, and `cargo deny check`.
4. **Honest Cross-OS Reporting:** Per [`AGENTS.md`](../AGENTS.md) Section 7, Linux agents verify `T1` locally and rely strictly on GitHub Actions Windows runners for `T2` verification; `T3` hardware checks are signed off at Phase Exit Gates on physical Windows 11 `24H2+`.
5. **Dependency Governance:** Any new crate outside the locked stack or introducing `build.rs`/C++ native code requires explicit maintainer approval before adding.
