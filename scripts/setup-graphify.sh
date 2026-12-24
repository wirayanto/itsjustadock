#!/usr/bin/env bash
# Check and bootstrap Graphify CLI, git hooks, and local AST + Cargo knowledge graph (Linux / macOS).
# Usage:
#   ./scripts/setup-graphify.sh          # Check status, notify user, ask confirmation before setup
#   ./scripts/setup-graphify.sh --check  # Read-only status check (no modifications)
#   ./scripts/setup-graphify.sh --yes    # Run setup without interactive prompt (use after user approval)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export PATH="$HOME/.local/bin:$PATH"

AUTO_YES=0
CHECK_ONLY=0
for arg in "$@"; do
    case "$arg" in
        --yes|-y) AUTO_YES=1 ;;
        --check) CHECK_ONLY=1 ;;
        *)
            echo "Unknown option: $arg (supported: --check, --yes)" >&2
            exit 1
            ;;
    esac
done

PYTHON_BIN=""
if command -v python3 >/dev/null 2>&1; then
    PYTHON_BIN="python3"
elif command -v python >/dev/null 2>&1; then
    PYTHON_BIN="python"
fi

if [ "$CHECK_ONLY" -eq 1 ]; then
    if [ -n "$PYTHON_BIN" ]; then
        exec "$PYTHON_BIN" scripts/check-graphify.py
    else
        echo "Error: python3/python is required for --check." >&2
        exit 1
    fi
fi

if [ -n "$PYTHON_BIN" ]; then
    set +e
    "$PYTHON_BIN" scripts/check-graphify.py
    CHECK_EXIT=$?
    set -e
    if [ "$CHECK_EXIT" -eq 0 ]; then
        echo "[graphify] Everything is already configured. Refreshing AST + Cargo graph..."
        if [ "$AUTO_YES" -eq 0 ]; then
            read -r -p "Proceed to refresh graphify-out/ now? [y/N] " REPLY
            if [[ ! "$REPLY" =~ ^[Yy]$ ]]; then
                echo "[graphify] Cancelled by user."
                exit 0
            fi
        fi
    elif [ "$AUTO_YES" -eq 0 ]; then
        echo
        read -r -p "Proceed with Graphify setup above (CLI, git hooks, and graphify-out/)? [y/N] " REPLY
        if [[ ! "$REPLY" =~ ^[Yy]$ ]]; then
            echo "[graphify] Setup cancelled by user. No changes were made."
            exit 0
        fi
    fi
elif [ "$AUTO_YES" -eq 0 ]; then
    read -r -p "Proceed with Graphify setup (CLI, git hooks, and graphify-out/)? [y/N] " REPLY
    if [[ ! "$REPLY" =~ ^[Yy]$ ]]; then
        echo "[graphify] Setup cancelled by user. No changes were made."
        exit 0
    fi
fi

if ! command -v graphify >/dev/null 2>&1; then
    if command -v uv >/dev/null 2>&1; then
        echo "[graphify] Installing official graphifyy CLI via uv..."
        uv tool install graphifyy
    elif command -v pipx >/dev/null 2>&1; then
        echo "[graphify] Installing official graphifyy CLI via pipx..."
        pipx install graphifyy
    else
        echo "Error: Neither 'uv' nor 'pipx' is installed. Install uv first: https://docs.astral.sh/uv/" >&2
        exit 1
    fi
fi

echo "[graphify] Installing git hooks for automatic graph refresh..."
graphify hook install

echo "[graphify] Building local AST + Cargo workspace knowledge graph..."
graphify extract . --code-only --cargo
graphify cluster-only . --no-label

echo "[graphify] Verifying architecture graph health..."
graphify cycles
graphify hook status
echo "[graphify] Ready! Inspect graphify-out/GRAPH_REPORT.md or open graphify-out/graph.html."
