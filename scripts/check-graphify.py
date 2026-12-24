#!/usr/bin/env python3
"""Read-only Graphify health & fresh-clone detector for ItsJustADock.

Checks whether Graphify is ready on the current machine/clone without making
any modifications. Intended for both human developers and AI agents so that
missing or outdated setup is reported FIRST and confirmed before running
setup scripts.

Exit codes:
  0  Required Graphify components are installed and ready.
  2  One or more required components are missing or need re-setup.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
REQUIRED_HOOKS = ("post-commit", "post-checkout", "post-merge", "post-rewrite")
REQUIRED_ARTIFACTS = ("graph.json", "GRAPH_REPORT.md", "graph.html")


def find_graphify_binary() -> str | None:
    """Locate the `graphify` executable on PATH or standard uv/pipx bin dirs."""
    on_path = shutil.which("graphify")
    if on_path:
        return on_path

    home = pathlib.Path.home()
    candidates = [
        home / ".local" / "bin" / "graphify",
        home / ".local" / "bin" / "graphify.exe",
        home / "AppData" / "Roaming" / "Python" / "Scripts" / "graphify.exe",
    ]
    for candidate in candidates:
        if candidate.is_file():
            return str(candidate)
    return None


def check_git_hooks() -> tuple[list[str], list[str]]:
    """Inspect .git/hooks for Graphify-managed hooks (read-only)."""
    hooks_dir = REPO_ROOT / ".git" / "hooks"
    installed: list[str] = []
    missing: list[str] = []

    for hook_name in REQUIRED_HOOKS:
        hook_path = hooks_dir / hook_name
        if hook_path.is_file():
            try:
                content = hook_path.read_text(encoding="utf-8", errors="ignore")
            except OSError:
                missing.append(hook_name)
                continue
            if "graphify" in content.lower():
                installed.append(hook_name)
            else:
                missing.append(hook_name)
        else:
            missing.append(hook_name)

    return installed, missing


def check_graph_artifacts() -> tuple[list[str], list[str], bool]:
    """Check whether graphify-out artifacts exist and whether Cargo.toml is newer."""
    out_dir = REPO_ROOT / "graphify-out"
    present: list[str] = []
    missing: list[str] = []

    for name in REQUIRED_ARTIFACTS:
        if (out_dir / name).is_file():
            present.append(name)
        else:
            missing.append(name)

    cargo_stale = False
    graph_json = out_dir / "graph.json"
    if graph_json.is_file():
        graph_mtime = graph_json.stat().st_mtime
        cargo_files = [REPO_ROOT / "Cargo.toml"]
        cargo_files.extend((REPO_ROOT / "crates").glob("*/Cargo.toml"))
        cargo_files.extend((REPO_ROOT / "apps").glob("*/Cargo.toml"))
        for cargo_toml in cargo_files:
            if cargo_toml.is_file() and cargo_toml.stat().st_mtime > graph_mtime:
                cargo_stale = True
                break

    return present, missing, cargo_stale


def check_optional_mcp_config() -> tuple[bool, str]:
    """Check whether local Antigravity MCP config registers a `graphify` server."""
    mcp_path = pathlib.Path.home() / ".gemini" / "antigravity" / "mcp_config.json"
    if not mcp_path.is_file():
        return False, str(mcp_path)

    try:
        data = json.loads(mcp_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return False, str(mcp_path)

    servers = data.get("mcpServers", data)
    if isinstance(servers, dict) and "graphify" in servers:
        return True, str(mcp_path)
    return False, str(mcp_path)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Read-only Graphify environment & fresh-clone check."
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit machine-readable JSON status report.",
    )
    args = parser.parse_args()

    cli_path = find_graphify_binary()
    hooks_installed, hooks_missing = check_git_hooks()
    artifacts_present, artifacts_missing, cargo_stale = check_graph_artifacts()
    mcp_configured, mcp_path = check_optional_mcp_config()

    required_actions: list[str] = []
    if cli_path is None:
        required_actions.append("Install `graphifyy` CLI (`uv tool install graphifyy`)")
    if hooks_missing:
        required_actions.append(
            f"Install Graphify git hooks (missing: {', '.join(hooks_missing)})"
        )
    if artifacts_missing:
        required_actions.append(
            f"Build local knowledge graph in `graphify-out/` (missing: {', '.join(artifacts_missing)})"
        )
    elif cargo_stale:
        required_actions.append(
            "Refresh Cargo workspace graph (`Cargo.toml` changed since last `graph.json` build)"
        )

    optional_actions: list[str] = []
    if not mcp_configured:
        optional_actions.append(
            f"Optional: register local `graphify` MCP server in `{mcp_path}` (for local Antigravity IDE)"
        )

    setup_cmd = (
        r".\scripts\setup-graphify.ps1"
        if os.name == "nt"
        else "./scripts/setup-graphify.sh"
    )

    report = {
        "ready": len(required_actions) == 0,
        "cli_installed": cli_path is not None,
        "cli_path": cli_path,
        "hooks_installed": hooks_installed,
        "hooks_missing": hooks_missing,
        "artifacts_present": artifacts_present,
        "artifacts_missing": artifacts_missing,
        "cargo_graph_stale": cargo_stale,
        "optional_mcp_configured": mcp_configured,
        "required_actions": required_actions,
        "optional_actions": optional_actions,
        "recommended_setup_command": setup_cmd,
    }

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        status = "READY" if report["ready"] else "NEEDS_SETUP"
        print(f"Graphify status: {status}")
        print(f"  CLI       : {cli_path or 'MISSING'}")
        print(
            f"  Git hooks : {len(hooks_installed)}/{len(REQUIRED_HOOKS)} installed"
            + (f" (missing: {', '.join(hooks_missing)})" if hooks_missing else "")
        )
        print(
            f"  Artifacts : {len(artifacts_present)}/{len(REQUIRED_ARTIFACTS)} in graphify-out/"
            + (
                f" (missing: {', '.join(artifacts_missing)})"
                if artifacts_missing
                else (" (Cargo.toml newer -> refresh recommended)" if cargo_stale else "")
            )
        )
        print(
            f"  Local MCP : {'configured' if mcp_configured else 'not configured (optional)'}"
        )
        if required_actions:
            print("\nAction required (ask user confirmation before running):")
            for item in required_actions:
                print(f"  - {item}")
            print(f"\nRun after confirmation: {setup_cmd}")

    return 0 if report["ready"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
