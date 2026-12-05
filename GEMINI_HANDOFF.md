# CAN PDF — Agent Quick-Start & Handoff

> **TL;DR for the next agent**: This is a **100% pure Rust (Tauri v2) + React/Vite** offline desktop PDF application (`CAN PDF`) and CLI/MCP server (`canpdf`). **There is NO Java, NO Spring Boot, NO Python engine, NO Gradle, NO Taskfile, and NO Docker** in this repository. All legacy Stirling-PDF backend/container files have been removed.

## 1. Repository Layout

- `src-tauri/` — Rust desktop app (`can-pdf`) and CLI / MCP stdio server (`canpdf`):
  - `src/lib.rs` — Tauri builder, `canpdf://` mmap protocol, window commands (`app_minimize`, `app_toggle_maximize`, `app_close`).
  - `src/pdf_engine.rs` & `src/pdf_ops.rs` — `memmap2` + `lopdf` PDF reading, info/text extraction, merge, split, rotate, delete-pages.
  - `src/fonts.rs` & `src/font_subset.rs` — Native OS font scanning + TrueType subsetting (`ttf-parser`, `subsetter`).
  - `src/system_ocr/` — Native offline OCR (`windows.rs` WinRT, `macos.rs` Vision; non-Win/Mac returns unavailable).
  - `src/files.rs` — Atomic local PDF read/write and launch-file handling.
  - `src/mcp.rs` — MCP `stdio` server exposing `pdf_*` tools.
  - `src/plugins.rs` — Blender-style companion plugin registry (`list_plugins`, `set_plugin_enabled`, `install_plugin_manifest`, `uninstall_plugin`, `invoke_cli_plugin`) scanning `~/.can-pdf/plugins/*.json` + `state.json`.
  - `tauri.conf.json` — Base window config (`decorations: false`, `frontendDist: "../frontend/dist-cans"`, `connect-src` allows `http://127.0.0.1:*` / `http://localhost:*` for local plugins).
  - `tauri.macos.conf.json` — macOS override (`decorations: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`).
- `frontend/` — React 19 + TypeScript + Mantine + Tailwind + PDF.js / EmbedPDF / pdf-lib:
  - `vite.cans.config.ts` — Builds slim desktop bundle into `frontend/dist-cans`.
  - `src/editor/core/components/cans/CansWorkspace.tsx` & `workspace.css` — Desktop shell, tabs, titlebar, and macOS/Windows window control adaptation.
- `.github/workflows/release.yml` — Automated Windows (`x86_64`) & macOS (`aarch64`, `x86_64`) release builds.
- `AGENTS.md` / `CLAUDE.md` — Repo rules (`@editor/*` import boundary, slim `dist-cans` policy).
- `CANS_PLAN.md` — Visual palette and workspace layout brief.

## 2. Settled Architecture & Design Decisions

1. **Compact Bundle Size (< 50MB target; currently ~16MB `.app` / ~13MB `.dmg`)**:
   - `frontend/vite.cans.config.ts` strips web-only `og_images/`, `mockServiceWorker.js`, `.gz`/`.br` pre-compressed duplicates (Tauri compresses embedded assets itself), external `.ttf` font packs, and unused locales (currently keeps `en-US`, `en-GB`, `zh-CN`, `zh-TW` via `KEEP_LOCALES`).
   - Do **not** add `vite-plugin-compression2` or external font packs back into `dist-cans`.
2. **Local System Fonts Only**:
   - `src-tauri/src/fonts.rs` scans installed OS fonts (`/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts` on macOS; Registry on Windows).
   - `fallbackFont.ts` handles missing `/fonts/NotoSansSC-Regular.ttf` gracefully (`return null`).
3. **Platform Window Chrome**:
   - **macOS**: Uses `tauri.macos.conf.json` (`Overlay` titlebar + native traffic lights + native macOS rounded corners). `CansWorkspace.tsx` hides `.cans-window-controls` on macOS and adds left titlebar padding (`data-macos="true"`).
   - **Windows**: Uses `decorations: false` from `tauri.conf.json` and renders custom `.cans-window-controls`.
4. **Supported Platforms**:
   - Windows & macOS are supported and built in `.github/workflows/release.yml`. Linux is intentionally not targeted right now (`fonts.rs` and `system_ocr/mod.rs` do not implement Linux backends).
5. **Companion Plugin Slot (e.g., future `CAN Translate`)**:
   - Works like Blender add-ons: users can install/uninstall `.json` manifests in `~/.can-pdf/plugins/<id>.json` and toggle each plugin on/off (`state.json`) without bundling plugin code into the core binary. Supports `"http"` (local service shared with web pages) and `"cli"` (`stdin`/`stdout` JSON).

## 3. Common Commands

```bash
# 1. Install & build slim frontend (outputs to frontend/dist-cans)
npm --prefix frontend ci
npm --prefix frontend run build:cans

# 2. Frontend workspace test
./frontend/node_modules/.bin/vitest run --root frontend src/editor/core/components/cans/CansWorkspace.test.tsx

# 3. Rust checks & tests
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# 4. Build desktop installer (.app / .dmg / .msi / -setup.exe)
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches
```

> Note: `--ignore-version-mismatches` is required because `tauri` crate (`2.12.x`) and `@tauri-apps/api` (`2.10.x`) differ in minor version; `.github/workflows/release.yml` already includes this flag.
