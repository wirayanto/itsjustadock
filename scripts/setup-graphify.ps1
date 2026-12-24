# Check and bootstrap Graphify CLI, git hooks, and local AST + Cargo knowledge graph (Windows 11 PowerShell).
# Usage:
#   .\scripts\setup-graphify.ps1          # Check status, notify user, ask confirmation before setup
#   .\scripts\setup-graphify.ps1 -Check   # Read-only status check (no modifications)
#   .\scripts\setup-graphify.ps1 -Yes     # Run setup without interactive prompt (use after user approval)
param(
    [switch]$Check,
    [switch]$Yes
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    $LocalBin = Join-Path $env:USERPROFILE ".local\bin"
    if (Test-Path $LocalBin) {
        $env:PATH = "$LocalBin;$env:PATH"
    }

    $PythonCmd = Get-Command python -ErrorAction SilentlyContinue
    if (-not $PythonCmd) {
        $PythonCmd = Get-Command python3 -ErrorAction SilentlyContinue
    }

    if ($Check) {
        if (-not $PythonCmd) {
            throw "Python is required for -Check."
        }
        & $PythonCmd.Source "scripts/check-graphify.py"
        exit $LASTEXITCODE
    }

    if ($PythonCmd) {
        & $PythonCmd.Source "scripts/check-graphify.py"
        $CheckExit = $LASTEXITCODE
        if (-not $Yes) {
            if ($CheckExit -eq 0) {
                $Reply = Read-Host "Graphify is already ready. Refresh graphify-out/ now? [y/N]"
            } else {
                $Reply = Read-Host "Proceed with Graphify setup above (CLI, git hooks, and graphify-out/)? [y/N]"
            }
            if ($Reply -notmatch "^[Yy]$") {
                Write-Host "[graphify] Setup cancelled by user. No changes were made."
                exit 0
            }
        }
    } elseif (-not $Yes) {
        $Reply = Read-Host "Proceed with Graphify setup (CLI, git hooks, and graphify-out/)? [y/N]"
        if ($Reply -notmatch "^[Yy]$") {
            Write-Host "[graphify] Setup cancelled by user. No changes were made."
            exit 0
        }
    }

    if (-not (Get-Command graphify -ErrorAction SilentlyContinue)) {
        if (Get-Command uv -ErrorAction SilentlyContinue) {
            Write-Host "[graphify] Installing official graphifyy CLI via uv..."
            uv tool install graphifyy
        } elseif (Get-Command pipx -ErrorAction SilentlyContinue) {
            Write-Host "[graphify] Installing official graphifyy CLI via pipx..."
            pipx install graphifyy
        } else {
            throw "Neither 'uv' nor 'pipx' was found. Install uv via: winget install astral-sh.uv"
        }
    }

    Write-Host "[graphify] Installing git hooks for automatic graph refresh..."
    graphify hook install

    Write-Host "[graphify] Building local AST + Cargo workspace knowledge graph..."
    graphify extract . --code-only --cargo
    graphify cluster-only . --no-label

    Write-Host "[graphify] Verifying architecture graph health..."
    graphify cycles
    graphify hook status
    Write-Host "[graphify] Ready! Inspect graphify-out/GRAPH_REPORT.md or open graphify-out/graph.html."
} finally {
    Pop-Location
}
