# ItsJustADock — Clean & Hexagonal Architecture Guide

> **Authoritative Specs:** [docs/TECHNICAL_DESIGN.md](docs/TECHNICAL_DESIGN.md) · [docs/PRD.md](docs/PRD.md) · [docs/BUILD_PLAN.md](docs/BUILD_PLAN.md) · [AGENTS.md](AGENTS.md)  
> **Architecture Decisions:** [docs/adr/](docs/adr/README.md)

This document defines the canonical folder structure, Clean/Hexagonal Architecture layer rules, internal crate module conventions, and Graphify knowledge-graph workflow for `ItsJustADock`.

---

## 1. Five-Layer Clean & Hexagonal Architecture

Every crate in this Cargo workspace belongs to exactly **one** architectural layer. Dependencies **must only point inward** (never upward, never sideways across sibling modules, and never forming cycles).

```mermaid
flowchart TB
    subgraph L5["Layer 5 — Composition Roots (Binaries)"]
        AppCore["apps/itsjustadock"]
        AppSettings["apps/itsjustadock-settings"]
    end

    subgraph L4["Layer 4 — Infrastructure & OS Adapters (Audited unsafe + RAII)"]
        Win32["crates/ijad-win32"]
        Gfx["crates/ijad-gfx"]
        DataBus["crates/ijad-databus"]
        ShellExt["crates/ijad-shell-ext (cdylib < 300 KB)"]
    end

    subgraph L3["Layer 3 — Feature Use-Cases (#![forbid(unsafe_code)])"]
        Dock["crates/ijad-dock"]
        Zones["crates/ijad-zones"]
        Widgets["crates/ijad-widgets"]
    end

    subgraph L2["Layer 2 — Application Services & Protocols (#![forbid(unsafe_code)])"]
        Flavour["crates/ijad-flavour"]
        Config["crates/ijad-config"]
        Ipc["crates/ijad-ipc"]
        Net["crates/ijad-net"]
    end

    subgraph L1["Layer 1 — Domain & Hexagonal Ports (#![forbid(unsafe_code)])"]
        Core["crates/ijad-core (domain/ · math/ · ports/)"]
    end

    AppCore --> L3 & L4 & L2 & L1
    AppSettings --> Flavour & Config & Ipc & Core
    ShellExt --> Ipc & Win32
    Dock & Zones --> Flavour & Config & Gfx & Core
    Widgets --> Flavour & Config & Gfx & DataBus & Net & Core
    Gfx --> Flavour & Win32 & Core
    DataBus --> Win32 & Core
    Win32 --> Ipc & Core
    Config --> Flavour & Core
    Flavour & Ipc & Net --> Core
```

### Strict Layer Boundary Matrix

| Layer | Crates / Apps | `unsafe` Policy | Allowed Internal Workspace Dependencies |
| :--- | :--- | :--- | :--- |
| **L1 — Domain & Ports** | `ijad-core` | `#![forbid(unsafe_code)]` | *(none — zero internal deps)* |
| **L2 — Application Services** | `ijad-flavour`, `ijad-ipc`, `ijad-net` | `#![forbid(unsafe_code)]` | `ijad-core` |
| **L2 — Configuration** | `ijad-config` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour` |
| **L3 — Feature Use-Cases** | `ijad-dock`, `ijad-zones` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-gfx` |
| **L3 — Widgets & Scripting** | `ijad-widgets` | `#![forbid(unsafe_code)]` | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-gfx`, `ijad-databus`, `ijad-net` |
| **L4 — Win32 / COM / WinHTTP** | `ijad-win32` | Audited `unsafe` + RAII | `ijad-core`, `ijad-ipc` |
| **L4 — Graphics & AccessKit** | `ijad-gfx` | Audited `unsafe` + RAII | `ijad-core`, `ijad-flavour`, `ijad-win32` |
| **L4 — Sensor Data Bus** | `ijad-databus` | Audited `unsafe` + RAII | `ijad-core`, `ijad-win32` |
| **L4 — Shell Extension Proxy** | `ijad-shell-ext` | Audited COM `unsafe` | `ijad-ipc`, `ijad-win32` *(never `ijad-gfx`, `ijad-widgets`, or WinUI 3)* |
| **L5 — Core Runner** | `apps/itsjustadock` | Minimal glue | All core, service, feature, and adapter crates *(never `windows-reactor`)* |
| **L5 — Settings UI** | `apps/itsjustadock-settings` | Minimal glue | `ijad-core`, `ijad-flavour`, `ijad-config`, `ijad-ipc` *(isolated WinUI 3)* |

> **Automated Enforcement:** Run `python3 scripts/check-architecture.py` (or `python scripts/check-architecture.py` on Windows) to verify `#![forbid(unsafe_code)]`, allowed dependency edges, forbidden crates, zero cycles, and locale parity (`en-US` & `id-ID`).

---

## 2. Canonical Repository Layout

```text
itsjustadock/
├── .agents/                    # Antigravity workspace customizations (rules, skills, workflows)
│   ├── rules/                  # Always-on guardrails (clean-architecture.md, graphify.md)
│   ├── skills/                 # On-demand project skills (graphify/)
│   └── workflows/              # Project workflow definitions
├── .cargo/                     # Cargo supply-chain cooldown (min-publish-age = 7d)
├── .github/workflows/          # Dual-arch Windows CI (x64 & ARM64)
├── apps/                       # Layer 5: Composition Roots (executable entrypoints)
│   ├── itsjustadock/           # Tray-resident Core Runner (<= 8 MB idle)
│   └── itsjustadock-settings/  # Isolated WinUI 3 Settings UI (0 MB when closed)
├── assets/                     # Bundled SIL OFL 1.1 fonts, MIT/ISC SVGs, offline .ics, flavours
├── crates/                     # Layers 1–4: Modular Cargo workspace crates
│   ├── ijad-core/              # L1: domain/ + math/ + ports/
│   ├── ijad-flavour/           # L2: 5-layer ResolvedTheme cascade & G2 Squircle
│   ├── ijad-config/            # L2: Portable + machine-local TOML & atomic saves
│   ├── ijad-ipc/               # L2: protocol_version = 1 framing & messages
│   ├── ijad-net/               # L2: Host-Mediated HTTPS policy, RSS, ICS, weather
│   ├── ijad-dock/              # L3: Multi-Dock controller, stacks, Jump Lists
│   ├── ijad-zones/             # L3: Desktop Zones, auto-routing, anti-hydration
│   ├── ijad-widgets/           # L3: 8 built-in widgets & 5-layer Luau sandbox
│   ├── ijad-win32/             # L4: Audited RAII Win32/COM/Shell/WinHTTP adapters
│   ├── ijad-gfx/               # L4: HostBackdrop + Direct2D + DirectWrite + WARP
│   ├── ijad-databus/           # L4: Ref-counted Pub-Sub sensors, SMTC, WASAPI FFT
│   └── ijad-shell-ext/         # L4: Ultra-thin IExplorerCommand cdylib (< 300 KB)
├── docs/                       # Product, technical, research specs, roadmap & ADRs
│   └── adr/                    # Architecture Decision Records (indexed by Graphify)
├── examples/                   # Community Luau widget starter templates (Phase 3+)
├── locales/                    # Project Fluent (.ftl) bundles (en-US & id-ID parity)
│   ├── en-US/
│   └── id-ID/
├── packaging/                  # Track A (MSIX) & Track B (Inno Setup + Sparse Package)
├── scripts/                    # Developer automation (architecture checks & Graphify setup)
├── AGENTS.md                   # Authoritative engineering & CI guardrails
├── ARCHITECTURE.md             # This Clean/Hexagonal Architecture reference
├── Cargo.toml                  # Workspace root manifest & workspace lints
├── .editorconfig               # Cross-OS editor formatting defaults
├── .gitattributes              # Cross-OS LF/CRLF line-ending policy
├── .graphifyignore             # Exclusions for Graphify AST/knowledge-graph indexing
├── .graphifyrc                 # Graphify defaults (query budget/depth, .luau -> lua)
├── clippy.toml                 # Clippy test-only unwrap/expect policy
├── deny.toml                   # cargo-deny MPL-2.0 & RustSec policy
└── rustfmt.toml                # Rust Edition 2024 formatting configuration
```

---

## 3. Standard Internal Crate Structure

Every non-trivial crate should mirror Clean Architecture internally rather than dumping unrelated modules flat under `src/`:

| Crate Category | Recommended `src/` Subdirectories | Example (`ijad-core`) |
| :--- | :--- | :--- |
| **Domain / Pure Core (`ijad-core`)** | `domain/`, `math/`, `ports/` | `domain/{error,geometry,model,monitor}.rs`, `math/{color,magnification,physics,snap}.rs`, `ports/{window,file_ops,icon,sensor,http,clock}.rs` |
| **Application Services (`ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`)** | `model/` (or `schema/`), `engine/` (or `policy/`), `parser/` (or `codec/`), `error.rs` | Keep `src/lib.rs` as a thin facade re-exporting public types and traits |
| **Feature Modules (`ijad-dock`, `ijad-zones`, `ijad-widgets`)** | `model/`, `state/` (pure state machines), `use_cases/` (or `controller/`), `render/` (scene descriptions) | Pure state machines must be testable with `FakeClock` and mock ports on Linux & Windows |
| **OS / GFX Adapters (`ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-shell-ext`)** | `raii/` (handle guards), `adapters/` (implementing `ijad_core::ports`), subsystem folders (`ipc/`, `shell/`, `d2d/`, `warp/`) | Every `unsafe` block requires RAII cleanup + `// SAFETY:` comment + FFI panic containment |
| **Composition Roots (`apps/*`)** | `bootstrap/`, `runtime/`, `ui/` (or `tray/`), `i18n/` | Wire concrete adapters into use-cases; zero domain business logic in `main.rs` |

---

## 4. Knowledge Graph Workflow (Graphify)

This repository is pre-configured with **Graphify** (`graphifyy`) for deterministic local AST + Cargo dependency graph navigation:

- **Read-only health check (safe on fresh clones, makes no changes):**
  - Linux / macOS: `python3 scripts/check-graphify.py` (or `./scripts/setup-graphify.sh --check`)
  - Windows PowerShell: `python scripts/check-graphify.py` (or `.\scripts\setup-graphify.ps1 -Check`)
- **Interactive setup / re-setup (notifies what is missing and asks confirmation first):**
  - Linux / macOS: `./scripts/setup-graphify.sh` *(pass `--yes` only after explicit approval)*
  - Windows PowerShell: `.\scripts\setup-graphify.ps1` *(pass `-Yes` only after explicit approval)*
- **Refresh after edits (no LLM API key required):** `graphify update .` (or `graphify extract . --code-only --cargo && graphify cluster-only . --no-label` after modifying `Cargo.toml` dependencies)
- **Fast structural lookups:**
  - `graphify def <Symbol>` / `graphify callers <Symbol>` / `graphify callees <Symbol>`
  - `graphify chain <From> <To>` / `graphify importers <File>`
  - `graphify god-nodes` / `graphify cycles`
  - `graphify query "<question>"` / `graphify explain "<concept>"`
- Generated files in `graphify-out/` are gitignored to avoid merge noise and prompt-cache invalidation, and are automatically kept fresh via Git hooks installed by `graphify hook install`. On fresh local clones, AI agents check `scripts/check-graphify.py` first, notify the user of any missing setup, and wait for user approval before running setup.
