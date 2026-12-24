# Dual-Track Windows 11 Packaging (`packaging/`)

Packaging manifests and scripts for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` (Phase 5):

- `msix/` — **Track A (Microsoft Store MSIX Bundle, `P5-02`):** `AppxManifest.xml` (`runFullTrust` + `internetClient`, `StartupTask`, `desktop4:ExplorerCommandHandler`), built with `--features store-build` and `winapp pack`.
- `inno/` — **Track B (Win32 Installer, `P5-03`):** Per-user Inno Setup `.iss` script, clean uninstall Desktop icon restoration hook, and Portable `.zip` layout (`portable.flag`).
- `sparse/` — **Track B (Sparse Package, `P5-03`):** External-location Sparse Package manifest enabling Windows 11 `IExplorerCommand` shell menu integration on Win32 installs.
