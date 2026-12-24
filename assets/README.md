# Bundled Assets (`assets/`)

Static runtime assets packaged with `ItsJustADock`, organized by subsystem:

- `fonts/` — Private in-memory SIL OFL 1.1 variable WOFF2 fonts (`Inter Variable`, `Noto Sans Variable`, `JetBrains Mono Variable`), loaded lazily by `ijad-gfx` via `IDWriteFactory5::UnpackFontFile` (Phase 4, `P4-01`).
- `icons/` — Direct2D SVG UI glyphs exclusively from **MIT** (`Fluent System Icons`) and **ISC** (`Lucide`) collections.
- `calendars/` — Offline regional holiday `.ics` packs (e.g., `id-ID.ics`, `en-US.ics`) consumed by `ijad-net` and the Calendar widget (Phase 3, `P3-04`).
- `flavours/` — Declarative built-in `.ijadflavour` presets (`fluent`, `glass`, `adwaita`, `breeze`).

> **License & Trademark Guardrail (`AGENTS.md` §4.12):** Never commit proprietary fonts (`SF Pro`, `SF Symbols`), LGPL Breeze icons, CC-BY-SA GNOME icons, or third-party trademarks. Update `NOTICE.txt` whenever adding a new third-party asset.
