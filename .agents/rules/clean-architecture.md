---
trigger: always_on
description: Enforce ItsJustADock five-layer Clean & Hexagonal Architecture boundaries and folder conventions.
---

## Clean & Hexagonal Architecture Rules

Follow `ARCHITECTURE.md` and `AGENTS.md` on every code change:

1. **Five Strict Layers (Inward Dependencies Only):**
   - **L1 Domain & Ports (`#![forbid(unsafe_code)]`):** `crates/ijad-core` (`src/domain/`, `src/math/`, `src/ports/`) — zero internal workspace dependencies.
   - **L2 Application Services (`#![forbid(unsafe_code)]`):** `ijad-flavour`, `ijad-config`, `ijad-ipc`, `ijad-net`.
   - **L3 Feature Use-Cases (`#![forbid(unsafe_code)]`):** `ijad-dock`, `ijad-zones`, `ijad-widgets`.
   - **L4 Infrastructure Adapters (Audited `unsafe` + RAII):** `ijad-win32`, `ijad-gfx`, `ijad-databus`, `ijad-shell-ext`.
   - **L5 Composition Roots:** `apps/itsjustadock`, `apps/itsjustadock-settings`.
2. **Internal Crate Organization:**
   - Avoid dumping unrelated modules flat into `src/`. Group by role (`domain/`, `math/`, `ports/`, `model/`, `engine/`, `state/`, `adapters/`, `raii/`) and keep `src/lib.rs` as a clean facade.
   - Keep one hexagonal port trait per file under `ports/` where practical.
3. **Isolation Invariants:**
   - Never link `windows-reactor` outside `apps/itsjustadock-settings`.
   - Never link Direct2D, Luau, Taffy, or WinUI 3 into `crates/ijad-shell-ext`.
   - Keep `locales/en-US/` and `locales/id-ID/` `.ftl` files strictly synchronized.
4. **Verification Gate:**
   - After modifying `Cargo.toml`, crate boundaries, or `locales/`, run `python3 scripts/check-architecture.py` (or `python scripts/check-architecture.py` on Windows) and `graphify cycles`.
