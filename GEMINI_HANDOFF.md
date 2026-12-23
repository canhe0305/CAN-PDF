# CAN PDF — Agent Quick-Start & Ecosystem Handoff

> **TL;DR for the next agent**: **CAN PDF** is the flagship desktop host of the **CAN Ecosystem**, built with **100% pure Rust (Tauri v2) + React 19 / Vite** (`can-pdf` desktop app + `canpdf` CLI/MCP server). **There is NO Java, NO Spring Boot, NO Python engine, NO Gradle, NO Taskfile, and NO Docker** in active builds. Read `AGENTS.md`, `docs/WHITEPAPER.md`, and `docs/CAN_ECOSYSTEM_PROTOCOL.md` before changing architecture or adding sibling tools.

**Snapshot Date**: 2026-12-23

## 2026-12-23 Update (Icons, Installed App & Cache Setup)

- Workspace migrated out of iCloud-synced `~/Documents/GitHub/` to `~/Developer/GitHub/CAN SERIES/CAN-PDF` (workspace index: `../AGENTS.md`).
- Icons in `src-tauri/icons/` and `can-series-web/can-series-icons/CAN PDF/` were unified onto the standard macOS `824×824` (`r=185`) rounded-rect template with the `#FCFCFD` → `#E3E7EC` vertical studio gradient, subtle 1.5px inner rim, and soft drop shadow.
- Rebuilt (`can-pdf` + `canpdf`) and installed `/Applications/CAN PDF.app` (`app.can.pdf`, `0.1.0`) via `ditto -X`, `xattr -cr`, ad-hoc `codesign --verify --deep --strict`, and `lsregister -f`. Removed staged `.app` bundles under `src-tauri/target/release/bundle/macos/` and `src-tauri/target/x86_64-apple-darwin/release/bundle/macos/`, and removed the unused `x86_64-apple-darwin` target dir (1.4 GB).
- `src-tauri/target/` carries `.metadata_never_index`. Global `~/.cargo/config.toml` now configures `sccache 0.20.1` (`~/Library/Caches/Mozilla.sccache`, `20 GiB` LRU cap) and `[profile.dev]` (`debug = "line-tables-only"`, `[profile.dev.package."*"] debug = false`). In sandboxed shells where `sccache` fails with `Operation not permitted`, prefix commands with `RUSTC_WRAPPER=""`.
- Remaining `src-tauri/target/debug/` (5.0 GB) holds pre-change full-debug dev cache (installed app uses `release`); safe to leave or rebuild under `sccache` whenever reclaiming disk space.

## 1. Repository Layout (Active vs Legacy)

### Active Core
- `src-tauri/` — Rust desktop app (`can-pdf`) and standalone CLI / MCP stdio server (`canpdf`):
  - `src/lib.rs` — Tauri builder, `canpdf://` mmap protocol, window commands (`app_minimize`, `app_toggle_maximize`, `app_close`), and macOS `RunEvent::Opened` file-open hook.
  - `src/files.rs` — Atomic local PDF read/write (`atomic_write_pdf`) and `OpenedFileQueue` (`get_launch_file`, `take_pending_open_files`, `handle_opened_urls`, emitting `"cans:open-file"`).
  - `src/pdf_engine.rs` & `src/pdf_ops.rs` — `memmap2` + `lopdf` PDF reading, info/text extraction, OCR orchestration, merge, split, rotate, delete-pages.
  - `src/fonts.rs` & `src/font_subset.rs` — Native OS font scanning + TrueType subsetting (`ttf-parser`, `subsetter`).
  - `src/system_ocr/` — Native offline OCR (`macos.rs` Apple Vision, `windows.rs` WinRT; other OSes return unavailable).
  - `src/mcp.rs` & `src/bin/canpdf.rs` — Standalone CLI (`--json` envelope) and MCP `stdio` server exposing 7 `pdf_*` tools (`protocolVersion: "2024-11-05"`).
  - `src/plugins.rs` — Blender-style companion plugin registry (`list_plugins`, `set_plugin_enabled`, `install_plugin_manifest`, `install_plugin_json`, `uninstall_plugin`, `invoke_cli_plugin`) scanning `~/.can-pdf/plugins/*.json` + `state.json`.
  - `tauri.conf.json` — Base config (`identifier: "app.can.pdf"`, `decorations: false`, `frontendDist: "../frontend/dist-cans"`, PDF `fileAssociations` for `.pdf` / `com.adobe.pdf`, `macOS.signingIdentity: "-"`, CSP allowing `http://127.0.0.1:*` / `http://localhost:*`).
  - `tauri.macos.conf.json` — macOS override (`decorations: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`).
- `frontend/` — React 19 + TypeScript + Mantine + Tailwind + PDF.js / EmbedPDF / pdf-lib:
  - `vite.cans.config.ts` — Builds slim desktop bundle into `frontend/dist-cans`.
  - `src/editor/core/components/cans/CansWorkspace.tsx` & `workspace.css` — Four-mode document workspace, tabs, titlebar, plugin manager modal, and OS open-file listener.
  - `src/editor/core/components/cans/nativeFiles.ts` — Tauri IPC & `@tauri-apps/api/event` bridge (`subscribeOpenPdfEvents`, `takePendingOpenPdfPaths`, `readLocalPdfFile`, `writeLocalPdfAtomic`, etc.).
- `docs/WHITEPAPER.md` — CAN PDF & CAN Ecosystem whitepaper (v1.0).
- `docs/CAN_ECOSYSTEM_PROTOCOL.md` — Plugin manifest, CLI/MCP, and sibling repo protocol spec.
- `docs/index.html` — GitHub Pages product landing page.
- `.github/workflows/release.yml` — Automated Windows (`x86_64`) & macOS (`aarch64`, `x86_64`) release builds.
- `AGENTS.md` / `CLAUDE.md` — Agent rules (`@editor/*` boundary, slim `dist-cans` policy, ecosystem modularity).
- `CANS_PLAN.md` — Visual palette and quiet document-first layout brief.

### Archived History (Read-Only Reference)
- `docs/history/` — Archived early handoffs and `Whos_PDF_Whitepaper_v0.2.md`.
- `docs/GITHUB_MAC_GUIDE.md` — Historical repo consolidation guide.
(Legacy upstream Stirling `frontend/src-tauri/`, `docs/developer/`, `docs/security/`, `docs/images/`, `docs/stirling.*`, `docs/data-extraction.md`, `docs/counter_translation.md`, `.devcontainer/`, and `.dockerignore` have been removed.)

## 2. Settled Architecture & Verified Baseline

1. **Compact Bundle Size (< 50 MB target)**:
   - Verified macOS arm64 outputs: `CAN PDF.app` **~14 MB**, `.dmg` **~11–13 MB**, `canpdf` CLI/MCP **~2.3 MB**.
   - `frontend/vite.cans.config.ts` strips `og_images/`, `mockServiceWorker.js`, `.gz`/`.br` pre-compressed duplicates, external `.ttf` font packs, and unused locales (keeps `en-US`, `en-GB`, `zh-CN`, `zh-TW`).
2. **Local System Fonts & OS-Native OCR**:
   - Reads OS fonts directly (macOS font dirs / Windows Registry) and subsets via Rust `subsetter`.
   - Uses macOS Vision and Windows WinRT OCR (`eng`, `chi_sim+eng`); no bundled OCR models.
3. **OS File Associations & macOS Default Reader Flow**:
   - `tauri.conf.json` registers `.pdf` / `com.adobe.pdf` (`CFBundleDocumentTypes`) and bundle-level ad-hoc signing (`signingIdentity: "-"`), binding `Info.plist` and `Identifier=app.can.pdf`.
   - macOS Finder double-clicks arrive via `RunEvent::Opened { urls }` -> `OpenedFileQueue` -> frontend `subscribeOpenPdfEvents` + `takePendingOpenPdfPaths`, avoiding cold-launch races and multi-open drops.
   - Known macOS limitation without Apple Developer ID ($99/yr) notarization: externally downloaded PDFs carrying `com.apple.quarantine` may still trigger Gatekeeper once when double-clicked; local or de-quarantined PDFs open directly.
4. **Companion Plugin Slot (CAN Ecosystem Entrypoint)**:
   - Users install/toggle/uninstall `.json` manifests in `~/.can-pdf/plugins/<id>.json` (`state.json` persists disabled IDs).
   - Supports `"http"` (local daemon such as `CAN Translate` shared with browser extensions) and `"cli"` (`stdin`/`stdout` JSON).
   - Next ecosystem step: build `CAN Translate` as a separate repo following `docs/CAN_ECOSYSTEM_PROTOCOL.md` and connect selection/page UI slots in `CansWorkspace.tsx`.
5. **Verified Test Suite**:
   - `cargo test --manifest-path src-tauri/Cargo.toml`: 13/13 passing (including `OpenedFileQueue`, `plugins`, `mcp`, `pdf_ops`, `pdf_engine`, `font_subset`, `system_ocr`).

## 3. Common Commands

```bash
# 1. Install & build slim frontend (outputs to frontend/dist-cans)
npm --prefix frontend ci
npm --prefix frontend run build:cans

# 2. Rust checks, unit tests & standalone CLI/MCP binary
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
cargo build --release --manifest-path src-tauri/Cargo.toml --bin canpdf

# 3. Build desktop installer (.app / .dmg / .msi / -setup.exe)
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches

# 4. Install locally on macOS (strips iCloud FileProvider xattrs from ~/Documents)
rm -rf "/Applications/CAN PDF.app"
cp -R "src-tauri/target/release/bundle/macos/CAN PDF.app" "/Applications/CAN PDF.app"
xattr -cr "/Applications/CAN PDF.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/CAN PDF.app"
```

> Note: `--ignore-version-mismatches` is required because `tauri` crate (`2.12.x`) and `@tauri-apps/api` (`2.10.x`) differ in minor version; `.github/workflows/release.yml` already includes this flag.
