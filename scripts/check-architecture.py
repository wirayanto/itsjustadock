#!/usr/bin/env python3
"""Deterministic Clean & Hexagonal Architecture validator for ItsJustADock.

Enforces the architectural invariants locked in ARCHITECTURE.md, AGENTS.md,
and docs/TECHNICAL_DESIGN.md using only the Python 3.11+ standard library:

  1. Workspace member inventory matches the 5-layer Clean Architecture map.
  2. All pure-logic crates declare `#![forbid(unsafe_code)]`.
  3. Internal crate dependencies obey the allowed inward DAG edges (zero cycles).
  4. Global forbidden crates (monolithic `windows`, `reqwest`, `ureq`, `openssl`,
     and misplaced `windows-reactor` / Direct2D / Luau deps) are rejected.
  5. Localization bundles maintain `en-US` <-> `id-ID` `.ftl` file parity.
"""

from __future__ import annotations

import pathlib
import sys
import tomllib

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent

PURE_LOGIC_CRATES: set[str] = {
    "ijad-core",
    "ijad-flavour",
    "ijad-config",
    "ijad-ipc",
    "ijad-net",
    "ijad-dock",
    "ijad-zones",
    "ijad-widgets",
}

ALLOWED_INTERNAL_DEPS: dict[str, set[str]] = {
    # Layer 1 — Domain & Ports
    "ijad-core": set(),
    # Layer 2 — Application Services & Protocols
    "ijad-flavour": {"ijad-core"},
    "ijad-ipc": {"ijad-core"},
    "ijad-net": {"ijad-core"},
    "ijad-config": {"ijad-core", "ijad-flavour"},
    # Layer 3 — Feature Use-Cases
    "ijad-dock": {"ijad-core", "ijad-flavour", "ijad-config", "ijad-gfx"},
    "ijad-zones": {"ijad-core", "ijad-flavour", "ijad-config", "ijad-gfx"},
    "ijad-widgets": {
        "ijad-core",
        "ijad-flavour",
        "ijad-config",
        "ijad-gfx",
        "ijad-databus",
        "ijad-net",
    },
    # Layer 4 — Infrastructure & OS Adapters
    "ijad-win32": {"ijad-core", "ijad-ipc"},
    "ijad-gfx": {"ijad-core", "ijad-flavour", "ijad-win32"},
    "ijad-databus": {"ijad-core", "ijad-win32"},
    "ijad-shell-ext": {"ijad-ipc", "ijad-win32"},
    # Layer 5 — Composition Roots
    "itsjustadock": {
        "ijad-core",
        "ijad-flavour",
        "ijad-config",
        "ijad-ipc",
        "ijad-net",
        "ijad-dock",
        "ijad-zones",
        "ijad-widgets",
        "ijad-win32",
        "ijad-gfx",
        "ijad-databus",
    },
    "itsjustadock-settings": {
        "ijad-core",
        "ijad-flavour",
        "ijad-config",
        "ijad-ipc",
    },
}

GLOBAL_FORBIDDEN_CRATES: set[str] = {
    "windows",
    "reqwest",
    "ureq",
    "openssl",
    "openssl-sys",
}

SHELL_EXT_FORBIDDEN_CRATES: set[str] = {
    "ijad-gfx",
    "ijad-widgets",
    "mlua",
    "taffy",
    "windows-canvas",
    "windows-composition",
    "windows-text",
    "windows-reactor",
}


def load_toml(path: pathlib.Path) -> dict:
    with path.open("rb") as handle:
        return tomllib.load(handle)


def collect_deps(manifest: dict) -> set[str]:
    """Collect runtime & build dependencies across default and target tables."""
    deps: set[str] = set()
    for section in ("dependencies", "build-dependencies"):
        deps.update(manifest.get(section, {}).keys())
    for target_cfg in manifest.get("target", {}).values():
        if isinstance(target_cfg, dict):
            for section in ("dependencies", "build-dependencies"):
                deps.update(target_cfg.get(section, {}).keys())
    return deps


def detect_cycles(graph: dict[str, set[str]]) -> list[list[str]]:
    visited: set[str] = set()
    in_stack: list[str] = []
    in_stack_set: set[str] = set()
    cycles: list[list[str]] = []

    def dfs(node: str) -> None:
        visited.add(node)
        in_stack.append(node)
        in_stack_set.add(node)
        for neighbor in sorted(graph.get(node, set())):
            if neighbor in in_stack_set:
                start = in_stack.index(neighbor)
                cycles.append(in_stack[start:] + [neighbor])
            elif neighbor not in visited:
                dfs(neighbor)
        in_stack.pop()
        in_stack_set.remove(node)

    for node in sorted(graph):
        if node not in visited:
            dfs(node)
    return cycles


def main() -> int:
    errors: list[str] = []

    root_manifest = load_toml(REPO_ROOT / "Cargo.toml")
    workspace_members: list[str] = root_manifest.get("workspace", {}).get("members", [])
    workspace_deps: set[str] = set(
        root_manifest.get("workspace", {}).get("dependencies", {}).keys()
    )

    # Check global forbidden crates in [workspace.dependencies]
    for bad in sorted(workspace_deps & GLOBAL_FORBIDDEN_CRATES):
        errors.append(f"Cargo.toml: forbidden crate `{bad}` in [workspace.dependencies]")

    internal_graph: dict[str, set[str]] = {}
    discovered_packages: set[str] = set()

    for member_rel in workspace_members:
        member_dir = REPO_ROOT / member_rel
        cargo_toml = member_dir / "Cargo.toml"
        if not cargo_toml.is_file():
            errors.append(f"{member_rel}: missing Cargo.toml")
            continue

        manifest = load_toml(cargo_toml)
        pkg_name = manifest.get("package", {}).get("name")
        if not pkg_name:
            errors.append(f"{member_rel}/Cargo.toml: missing [package].name")
            continue

        discovered_packages.add(pkg_name)
        deps = collect_deps(manifest)

        # 1. Global forbidden crates
        for bad in sorted(deps & GLOBAL_FORBIDDEN_CRATES):
            errors.append(f"{pkg_name}: forbidden crate dependency `{bad}`")

        # 2. WinUI 3 isolation (windows-reactor strictly inside itsjustadock-settings)
        if "windows-reactor" in deps and pkg_name != "itsjustadock-settings":
            errors.append(
                f"{pkg_name}: `windows-reactor` is strictly restricted to `itsjustadock-settings`"
            )

        # 3. Shell extension isolation (< 300 KB, zero D2D/Luau/WinUI)
        if pkg_name == "ijad-shell-ext":
            for bad in sorted(deps & SHELL_EXT_FORBIDDEN_CRATES):
                errors.append(f"ijad-shell-ext: forbidden heavy dependency `{bad}`")

        # 4. Internal layer dependency rules
        if pkg_name not in ALLOWED_INTERNAL_DEPS:
            errors.append(
                f"{pkg_name}: unregistered workspace package (add layer rules in ARCHITECTURE.md and scripts/check-architecture.py)"
            )
            continue

        internal_deps = deps & set(ALLOWED_INTERNAL_DEPS.keys())
        internal_graph[pkg_name] = internal_deps
        allowed = ALLOWED_INTERNAL_DEPS[pkg_name]
        for dep in sorted(internal_deps - allowed):
            errors.append(
                f"{pkg_name}: forbidden internal dependency `{dep}` "
                f"(allowed: {sorted(allowed) if allowed else 'none'})"
            )

        # 5. Pure-logic `#![forbid(unsafe_code)]` enforcement
        if pkg_name in PURE_LOGIC_CRATES:
            lib_rs = member_dir / "src" / "lib.rs"
            if not lib_rs.is_file():
                errors.append(f"{pkg_name}: missing src/lib.rs")
            else:
                text = lib_rs.read_text(encoding="utf-8")
                if "#![forbid(unsafe_code)]" not in text:
                    errors.append(
                        f"{pkg_name}: pure-logic crate must declare `#![forbid(unsafe_code)]` in src/lib.rs"
                    )

    # 6. Ensure all expected Clean Architecture crates are present
    missing_pkgs = set(ALLOWED_INTERNAL_DEPS.keys()) - discovered_packages
    for pkg in sorted(missing_pkgs):
        errors.append(f"workspace: expected Clean Architecture package `{pkg}` is missing")

    # 7. Acyclic dependency graph check
    for cycle in detect_cycles(internal_graph):
        errors.append(f"workspace: circular internal dependency detected: {' -> '.join(cycle)}")

    # 8. Localization parity check (`en-US` <-> `id-ID`)
    en_dir = REPO_ROOT / "locales" / "en-US"
    id_dir = REPO_ROOT / "locales" / "id-ID"
    if not en_dir.is_dir() or not id_dir.is_dir():
        errors.append("locales: both `locales/en-US/` and `locales/id-ID/` directories must exist")
    else:
        en_files = {p.name for p in en_dir.glob("*.ftl")}
        id_files = {p.name for p in id_dir.glob("*.ftl")}
        if en_files != id_files:
            errors.append(
                f"locales: `.ftl` file mismatch between en-US ({sorted(en_files)}) "
                f"and id-ID ({sorted(id_files)})"
            )

    if errors:
        print("Clean Architecture check FAILED:", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(
        f"Clean Architecture check PASSED "
        f"({len(discovered_packages)} workspace packages, "
        f"{len(PURE_LOGIC_CRATES)} #![forbid(unsafe_code)] crates, 0 cycles, en-US/id-ID synced)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
