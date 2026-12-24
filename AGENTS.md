# AGENTS.md — Engineering & CI Guardrails for ItsJustADock

> **Scope:** Authoritative, agent-agnostic instructions for all AI coding agents and human contributors working in `wirayanto/itsjustadock`.  
> **Platform:** Native **Windows 11 (`22H2` / `24H2+`)**, **`x86_64-pc-windows-msvc`** & **`aarch64-pc-windows-msvc`**.  
> **License:** `MPL-2.0`.

---

## 1. Source-of-Truth Documentation (Read Before Coding)

Always align changes with the locked project specifications before editing code:
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — 5-layer Clean & Hexagonal Architecture boundaries, canonical folder layout, internal crate module conventions, `scripts/check-architecture.py` validator, and Graphify workflow.
- [`docs/PRD.md`](docs/PRD.md) — `v1.0` full-scope product requirements, acceptance criteria, personas, and non-goals.
- [`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md) — system architecture, crate graph, STA/MTA concurrency, TOML schemas, Named Pipe IPC `v1`, graphics/flavour pipeline, and security boundaries.
- [`docs/BUILD_PLAN.md`](docs/BUILD_PLAN.md) — phased vertical-slice milestones, task order, and milestone Definition of Done.
- [`docs/PROGRESS.md`](docs/PROGRESS.md) — live execution tracker, wave dependencies, GitHub Milestone/Issue links, and PR governance cadence.
- [`docs/RESEARCH.md`](docs/RESEARCH.md) — 120 verified technical decisions and disqualified anti-patterns.

If code and specifications diverge, stop and ask the maintainer rather than silently changing architectural invariants.

---

## 2. Cargo Workspace Map & Strict Crate Boundaries

Never break dependency directions or place Win32/COM calls inside pure-logic crates.

| Crate / Binary | `unsafe` Rule | Allowed Scope |
| :--- | :--- | :--- |
| `crates/ijad-core` | `#![forbid(unsafe_code)]` | Domain models, hexagonal traits (`WindowHost`, `FileOps`, `IconProvider`, `SensorSource`, `HttpTransport`, `Clock`), spring physics, magnification math, magnetic snap, EDID topology keys, WCAG math |
| `crates/ijad-flavour` | `#![forbid(unsafe_code)]` | 5-layer `ResolvedTheme` cascade, G2 Squircle Bezier math, 4 built-in presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`), hardened `.ijadflavour` validator, WCAG AA checks |
| `crates/ijad-config` | `#![forbid(unsafe_code)]` | Portable vs machine-local (`machines/<id>.toml`) TOML schemas, `bootstrap.toml` (`sync_root`), `toml_edit` atomic saves, migrations (`v1 → vN`), hash anti-reload-loop, `.ijadprofile` |
| `crates/ijad-ipc` | `#![forbid(unsafe_code)]` | `protocol_version = 1` JSON messages, 4-byte framing codec, client/server traits |
| `crates/ijad-net` | `#![forbid(unsafe_code)]` | Host-Mediated HTTPS policy engine (domain allowlist, rate limiter, disk cache, fullscreen pause), `feed-rs` RSS/Atom parser, `icalendar` `.ics` parser, Open-Meteo adapter |
| `crates/ijad-dock` | `#![forbid(unsafe_code)]` | Multi-Dock (`[[docks]]`) logic, 3-tier running matcher logic, Drag-and-Drop / Drop-to-Open / Folder Stacks / Auto De-Float state machines, zero-`unsafe` `cfb` Jump List parser |
| `crates/ijad-zones` | `#![forbid(unsafe_code)]` | Desktop/Public/Portal virtual model, OneDrive anti-hydration policy, `globset` auto-routing + Manual Override + Catch-All, Roll-Up/Quick-Hide/Marquee/Clipboard state, Virtual Desktop filter |
| `crates/ijad-widgets` | `#![forbid(unsafe_code)]` | 8 built-in widgets, 5-layer `mlua` Luau sandbox, Hybrid Declarative Taffy + Canvas command bridge, frozen `flavour.*` injection, `.d.luau` typings, error boundary cards |
| `crates/ijad-win32` | **Audited `unsafe` + RAII** | `windows-bindgen` & `windows-rs 0.101` wrappers: SDDL Named Pipes, `QueryDisplayConfig`, `SetWinEventHook`, `IVirtualDesktopManager`, `IFileOperation`, `IContextMenu3`, `IShellItemImageFactory`, `IApplicationActivationManager`, `SHAppBarMessage`, `WinHttpClient` |
| `crates/ijad-gfx` | **Audited `unsafe` + RAII** | `HostBackdropBrush` + Direct2D (`windows-canvas`, `windows-composition`, `windows-text`), Squircle `CompositionPathGeometry` clip, Direct2D SVG, `IDWriteFactory5` private WOFF2 loader, `GenerationId` device-loss recovery, WARP off-screen backend, `accesskit_windows` |
| `crates/ijad-databus` | **Audited `unsafe` + RAII** | Reference-counted Pub-Sub bus, user-mode CPU/RAM/Disk/Net/GPU/NPU, WinRT SMTC, WASAPI Loopback + `rustfft` (`-70 dBFS` silence sleep), optional read-only HWiNFO Shared Memory |
| `crates/ijad-shell-ext` | **Audited COM `unsafe`** | Ultra-thin `cdylib` (`ijad_shell_ext.dll`, < 300 KB) implementing `IExplorerCommand` + `IEnumExplorerCommand`; forwards paths over Named Pipe IPC only |
| `apps/itsjustadock` | Minimal glue | Core Runner (tray, single-instance mutex, panic-hook recovery, `tracing`, `.ftl` i18n, `--debug-overlay`) |
| `apps/itsjustadock-settings` | Minimal glue | Isolated native WinUI 3 (`windows-reactor 0.101`) Settings UI process; must exit to **0 MB RAM** on close |

---

## 3. Locked Stack Contract (Anti-Hallucination Rules)

Use **only** the verified December 2026 baseline stack. Do **not** generate outdated `windows-rs 0.5x` APIs or pull deprecated substitutes.

- **Toolchain:** Rust `1.100.1+` (**Edition 2024**). Leverage stabilized `std::mem::DropGuard` and Cargo `min-publish-age`.
- **Windows Bindings:** Use **`windows-rs` `0.101.0` focused crates** (`windows-core`, `windows-window`, `windows-canvas`, `windows-text`, `windows-composition`, `windows-animation`, `windows-threading`, `windows-registry`, `windows-result`, `windows-reactor`) plus **`windows-bindgen`** inside `ijad-win32`. **Never** add the monolithic `windows` umbrella crate across the workspace.
- **Core Libraries:** `taffy 0.17.x`, `mlua 0.12.x` (Luau `0.740`), `toml 1.2.x`, `toml_edit 0.25.x`, `notify 9.0.x` + `notify-debouncer-full 0.7.x`, `accesskit` (`accesskit_windows`), `rustfft 6.2+`, `globset`, `jiff 1.1.x` (not `chrono`), `feed-rs 3.1.x`, `icalendar 0.17.x`, `cfb 0.13.x`, `blake3`, `thiserror`, `tracing` + `tracing-appender`, `i18n-embed` / `fluent-typed`.
- **HTTPS Transport:** Native Windows **WinHTTP** wrapped inside `ijad-win32::WinHttpClient` behind `ijad_core::HttpTransport`. Do **not** add `reqwest`, `ureq`, or `openssl`.
- **Settings UI Isolation:** Keep `windows-reactor` strictly inside `apps/itsjustadock-settings` behind Named Pipe IPC + TOML; never link WinUI 3 into `apps/itsjustadock` or `crates/ijad-shell-ext`.

### Dependency Addition Governance
1. **License Check:** Only `MPL-2.0`-compatible licenses are permitted (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, `CC0-1.0`, `Unlicense`, `MPL-2.0`, `SIL OFL-1.1`). **GPL/AGPL/proprietary crates are strictly forbidden.**
2. **Supply-Chain Cooldown:** Respect Cargo 1.100 `min-publish-age` (7 days) in `.cargo/config.toml`; keep `Cargo.lock` committed.
3. **Human Approval for Build Scripts / Native Code:** **Always ask the human maintainer for explicit approval** before adding any new crate that includes a `build.rs` script or C/C++ native code.

---

## 4. Hard Never-Do List (Non-Negotiable Invariants)

Violating any item below is an automatic rejection:

1. **Zero DLL Injection:** Never inject code into `explorer.exe` (`CreateRemoteThread`, `WriteProcessMemory`, shell hooking). `ijad_shell_ext.dll` is exclusively an official `IExplorerCommand` COM proxy and must never load Direct2D, Luau, or WinUI 3.
2. **Zero Low-Level Global Hooks:** Never use `WH_MOUSE_LL` or `WH_KEYBOARD_LL`. Use 2 px **Edge Trigger HWNDs**, `RegisterHotKey`, and mouse-button-only opt-in `Raw Input` (`WM_INPUT`).
3. **Zero Ring-0 Drivers or Packers:** Never ship kernel drivers (`WinRing0`) or binary packers/obfuscators (`UPX`). Open external processes strictly with `PROCESS_QUERY_LIMITED_INFORMATION`.
4. **Zero `WorkerW` `SetParent` Hacks:** Never call `SetParent` onto `WorkerW` or `Progman` (broken by Windows 11 24H2+). Keep Zones/Widgets as `HWND_BOTTOM` top-level windows managed via `WM_WINDOWPOSCHANGING` + `SetWinEventHook`.
5. **Zero Unfocused Backdrop Regressions:** Never use `DWMWA_SYSTEMBACKDROP_TYPE` or undocumented `SetWindowCompositionAttribute` on Dock, Zones, or Widgets. Always use `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) + `Compositor::CreateHostBackdropBrush()`.
6. **Zero ClearType on Transparent Surfaces:** Always use `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE` on per-pixel alpha Direct2D surfaces.
7. **Zero Blocking / Tokio on the UI Thread:** Never run Tokio or synchronous disk/network I/O on the Win32 UI `STA` thread. Dispatch work to `MTA` workers and wake UI via channels + `PostMessageW`.
8. **Zero `.unwrap()` / `.expect()` on Runtime Paths:** Handle all Win32/COM/I/O/parse failures via `Result` (`thiserror` / `windows-result`). Only test code may call `.unwrap()`.
9. **Zero OneDrive Cloud Hydration:** Never open file contents or request non-cached thumbnails without first checking `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE`. Force `SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY` on cloud-only files.
10. **Zero `std::fs` User File Mutations in Zones:** Always execute user move/copy/delete/rename operations through COM **`IFileOperation`** (`FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE`).
11. **Zero Telemetry or Silent Network Calls:** Never add analytics, beacons, crash auto-uploads, or hidden HTTP calls. Offline modules/widgets must emit 0 packets; Store builds (`--features store-build`) must compile out update checks completely.
12. **Zero Third-Party Trademarks or Proprietary Assets:** Never use *"macOS"*, *"Apple"*, *"Mac"*, *"Finder"*, *"Tahoe"*, `SF Pro`, `SF Symbols`, LGPL Breeze icons, or CC-BY-SA GNOME icons anywhere in code, UI, docs, or Store assets. Use `Fluent`, `Glass`, `Adwaita`, `Breeze`, OS app icons, MIT Fluent System Icons, ISC Lucide icons, and SIL OFL 1.1 fonts (`Inter`, `Noto Sans`, `JetBrains Mono`).
13. **Zero Executable Code in `.ijadflavour` Packs:** Flavours must remain 100% declarative TOML + fonts + Direct2D SVGs, validated against zip-slip, symlinks, zip-bombs (≤ 10 MB / ≤ 100 files), and numeric clamping.

---

## 5. Win32, COM & `unsafe` Coding Standards

- **RAII Mandatory:** Every raw Windows handle (`HWND`, `HDC`, `HICON`, `HANDLE`, `HINTERNET`, `HMENU`, PDH handles) must live in a strongly-typed RAII struct implementing `Drop` or wrapped in Rust 1.100 `std::mem::DropGuard`.
- **Mandatory `// SAFETY:` Comments:** Every `unsafe` block and `unsafe fn` must document the exact memory, lifetime, pointer-validity, and COM apartment (`STA` vs `MTA`) invariants that make the call sound.
- **FFI Panic Containment:** Never allow a Rust panic to unwind across Win32/COM callback boundaries (`WndProc`, `WinEventProc`, `EnumChildWindows`, `IDropTarget`, `IExplorerCommand`). Wrap callbacks with `std::panic::catch_unwind` and preserve `panic = "abort"` in release builds.
- **Desktop Recovery Guarantee:** Any code path that hides Explorer desktop icons (`WM_COMMAND 0x7402`) must first verify `IsWindowVisible(SysListView32)`, persist state, and register restoration with the core panic hook, module shutdown, and uninstaller.
- **Comment-Preserving Config Saves:** Always persist user TOML changes via `toml_edit` + atomic `.tmp` + `sync_all()` + `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` and update `last_written_hashes` to prevent reload loops.

---

## 6. Mandatory Windows CI Verification Gates (`x64` & `ARM64`)

All pull requests are gated natively on **both** GitHub Actions runners: **`windows-latest` (`x86_64`)** and **`windows-11-arm` (`ARM64`)**. Run these exact commands locally on Windows before opening or finalizing a PR:

```powershell
# 1. Formatting (Edition 2024)
cargo fmt --all -- --check

# 2. Strict linting (zero warnings allowed)
cargo clippy --workspace --all-targets -- -D warnings

# 3. Full test suite (unit, IPC Named Pipe, Luau sandbox, 9-variant WARP snapshots, handle-leak test)
cargo test --workspace

# 4. License (MPL-2.0) & RustSec CVE audit
cargo deny check
```

When changing visual rendering or Flavour tokens, verify the **9-variant headless Direct2D WARP Golden Matrix** (`4 Flavours × Dark/Light + High Contrast` at 100% and 150% DPI) and inspect diffs intentionally before updating golden PNGs.

---

## 7. Cross-OS Agent Verification Protocol (Linux/macOS vs Windows)

Coding agents frequently operate inside Linux/macOS sandboxes. Follow this strict honesty rule:

- **Pure-Logic Crates (Testable Anywhere):** `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`, and platform-independent modules inside `ijad-dock`, `ijad-zones`, and `ijad-widgets` **must** build and pass `cargo test -p <crate>` on both Linux and Windows.
- **Windows-Native Crates (Windows Verification Required):** `ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-shell-ext`, `apps/itsjustadock`, and `apps/itsjustadock-settings` depend on real Windows 11 APIs, Direct2D WARP, Named Pipes, and Windows App Runtime.
  - Agents running on Linux **must NEVER claim** Windows-native crates, Direct2D rendering, COM interop, or WinUI 3 UI are verified.
  - Explicitly report which pure-logic tests ran locally and state that full verification requires native Windows or GitHub Actions CI (`windows-latest` + `windows-11-arm`).

---

## 8. Agent Definition of Done (Required for Every Task)

Before marking any coding task complete, verify all 6 items:

1. **Invariant Compliance:** Zero violations of the Hard Never-Do List and `#![forbid(unsafe_code)]` boundaries; every new `unsafe` block in OS/GFX crates has RAII cleanup and a `// SAFETY:` comment.
2. **Localization & Accessibility:** All user-facing UI strings are placed in Project Fluent `.ftl` bundles for **both `en-US` and `id-ID`** (zero hardcoded strings), and new interactive Direct2D elements expose `accesskit` nodes + pass WCAG AA (≥ 4.5:1) contrast checks.
3. **Automated Tests:** Every new feature or bug fix includes deterministic unit tests (plus WARP snapshot updates when visual output changes, and hostile-script/bounds tests for Luau, `.ijadflavour`, `cfb` Jump Lists, or `ijad-net`).
4. **Commit & PR Hygiene:** Work follows **1 ticket = 1 atomic branch & PR** (`feat/p<phase>-<num>-<slug>`). Commit messages follow **Conventional Commits** (`feat(dock): ...`, `fix(zones): ...`, `refactor(gfx): ...`, `docs: ...`, `ci: ...`) and never commit secrets, `.pdb` artifacts, or generated build outputs.
5. **Progress Tracker Sync:** Every ticket PR updates its status row, newly unblocked `READY` downstream tickets, and dashboard totals in [`docs/PROGRESS.md`](docs/PROGRESS.md) and includes `Closes #<issue>` in the PR body to keep GitHub Issues & Milestones synchronized.
6. **CI Gates Green:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo deny check` pass on Windows (`x64` & `ARM64`), or non-Windows execution limits are explicitly disclosed per Section 7.
