# ADR-0001: Clean & Hexagonal Five-Layer Cargo Workspace

- **Status:** Accepted
- **Date:** 2026-12-24
- **References:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [docs/TECHNICAL_DESIGN.md](../TECHNICAL_DESIGN.md), [AGENTS.md](../../AGENTS.md)

## Context

`ItsJustADock` targets native Windows 11 (`x64` & `ARM64`) with strict memory, security, and anti-cheat invariants:
- Zero DLL injection into `explorer.exe` and zero `WH_MOUSE_LL` / `WH_KEYBOARD_LL` hooks.
- Pure business logic, solvers, parsers, and sandboxes must remain deterministically testable on both Linux and Windows with `#![forbid(unsafe_code)]`.
- Native Win32, COM, Direct2D/DirectComposition, WinHTTP, and WinUI 3 (`windows-reactor`) boundaries must stay isolated so Settings UI exits to 0 MB RAM and `ijad_shell_ext.dll` remains under 300 KB.

## Decision

1. **Five Strict Layers:** Organize the Cargo workspace into Domain & Ports (`ijad-core`), Application Services (`ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`), Feature Use-Cases (`ijad-dock`, `ijad-zones`, `ijad-widgets`), Infrastructure Adapters (`ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-shell-ext`), and Composition Roots (`apps/itsjustadock`, `apps/itsjustadock-settings`).
2. **Internal Layering:** Structure `ijad-core` into `domain/`, `math/`, and `ports/` (one file per hexagonal port), and follow the same domain/engine/ports/adapters convention in all downstream crates.
3. **Automated Guardrail:** Enforce `#![forbid(unsafe_code)]`, allowed internal crate dependency edges, forbidden crate rules, acyclic dependencies, and `en-US`/`id-ID` locale parity via `scripts/check-architecture.py`.
4. **Knowledge Graph Navigation:** Maintain Graphify configuration (`.graphifyrc`, `.graphifyignore`, `.agents/`) so human contributors and AI agents navigate architectural boundaries deterministically.

## Consequences

- Pure-logic crates remain 100% platform-independent and testable in Linux sandboxes as well as dual-arch Windows CI.
- Any accidental upward dependency (e.g., `ijad-core` importing `ijad-win32`, or `ijad-shell-ext` importing `ijad-gfx`) is caught immediately by `scripts/check-architecture.py` and `graphify cycles`.
