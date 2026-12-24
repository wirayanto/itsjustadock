---
trigger: always_on
description: Auto-check Graphify readiness (notify and wait for user approval before setup) and consult graphify-out/ for codebase and architecture questions.
---

## graphify

This project uses a Graphify knowledge graph at `graphify-out/` (rebuilt locally per clone).

### 1. Fresh-Clone Auto-Check & Notify-Before-Setup Protocol
- Whenever `graphify-out/graph.json` does not exist, a `graphify` command is missing/fails, or you are starting work in a freshly cloned local repository, run the read-only health check first:
  - Linux / macOS: `python3 scripts/check-graphify.py`
  - Windows: `python scripts/check-graphify.py`
- **NEVER install, re-configure, or run setup scripts silently.** If `scripts/check-graphify.py` reports missing or outdated setup (missing `graphify` CLI, missing git hooks, missing/stale `graphify-out/` artifacts, or optional local MCP config not configured):
  1. **Notify the user first** with the exact list of items that are missing or need re-setup and the exact command that will be run (`./scripts/setup-graphify.sh --yes` on Linux/macOS or `.\scripts\setup-graphify.ps1 -Yes` on Windows).
  2. **Wait for the user's explicit response/confirmation** before running any installation, hook setup, or configuration update.
  3. Only execute the setup after the user confirms.

### 2. Query & Continuous Update Rules
- For codebase or architecture questions, when `graphify-out/graph.json` exists, use the graph first. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with `rg`, so do not grep again to confirm. For a broad question about how a feature spans files, run `graphify query "<question>"` (CLI) or `query_graph` (MCP). Use `graphify path "<A>" "<B>"` / `shortest_path` for relationships and `graphify explain "<concept>"` / `get_node` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` / `get_section` returns that section's text, so the `.md` need not be opened.
- If `graphify-out/wiki/index.md` exists, navigate it instead of reading raw files.
- Read `graphify-out/GRAPH_REPORT.md` only for broad architecture review or when `query`/`path`/`explain` do not surface enough context.
- After modifying code files in this session, run `graphify update .` to keep the graph current (AST-only, no API cost). When `Cargo.toml` dependencies change, run `graphify extract . --code-only --cargo && graphify cluster-only . --no-label`.
