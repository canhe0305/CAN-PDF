# AGENTS.md

This repository is **CAN PDF** — the flagship desktop host and PDF engine of the **CAN Ecosystem** (local-first, ultra-slim native tools). It is a 100% local, offline desktop application (`can-pdf`) and standalone CLI / MCP server (`canpdf`) built with **Tauri v2 (Rust)** and **React 19 + TypeScript + Vite**.

There is **no Java backend, no Spring Boot, no Python engine, no Gradle, and no Docker dependency**.

## Essential Reading Order

1. `docs/WHITEPAPER.md` — CAN PDF & CAN Ecosystem product/architecture whitepaper (v1.0; supersedes archived `Whos_PDF_Whitepaper_v0.2.md`).
2. `can-manifest.json` — Machine-readable descriptor: capabilities with matching CLI commands and MCP tools.
3. `docs/CAN_ECOSYSTEM_PROTOCOL.md` — Companion plugin manifest protocol (`~/.can-pdf/plugins/*.json`), `canpdf` CLI `--json` contract, MCP `stdio` tools, and sibling CAN repo conventions.
4. `GEMINI_HANDOFF.md` — Current engineering snapshot and settled architectural decisions.
5. `CANS_PLAN.md` — Visual palette (`#ededeb` / `#fdfdfc` / `#252724` / `#818580` / `#3f4843` / `#e5e8e4`) and quiet document-first layout brief.

## Active Codebase Map

### Rust Backend (`src-tauri/`)
- `src-tauri/src/lib.rs` — Tauri v2 builder, `canpdf://` range-capable mmap URI scheme, Tauri command registration, window controls (`app_minimize`, `app_toggle_maximize`, `app_close`), and macOS `RunEvent::Opened` file-open dispatch.
- `src-tauri/src/files.rs` — Atomic local PDF read/write (`atomic_write_pdf`), plus `OpenedFileQueue` (`get_launch_file`, `take_pending_open_files`, `handle_opened_urls`, emitting `"cans:open-file"`).
- `src-tauri/src/pdf_engine.rs` & `src-tauri/src/pdf_ops.rs` — `memmap2` large-PDF store and `lopdf` operations (`pdf_info`, `pdf_extract_text`, `pdf_ocr`, `pdf_merge`, `pdf_split`, `pdf_rotate`, `pdf_delete_pages`).
- `src-tauri/src/fonts.rs` & `src-tauri/src/font_subset.rs` — OS-installed font scanning (macOS font dirs / Windows Registry) and TrueType glyph subsetting (`ttf-parser`, `subsetter`).
- `src-tauri/src/system_ocr/` — OS-native offline OCR (`macos.rs` Apple Vision via Objective-C FFI; `windows.rs` WinRT OCR; non-Win/Mac returns unavailable).
- `src-tauri/src/can_suite.rs` — CAN SERIES registration: on every launch writes `~/.can/apps/can-pdf.json` (background thread, never blocks startup) so CAN HUB and sibling apps can discover CAN PDF. Format matches `AppManifest` in `CAN-TRANSLATION/crates/can-protocol` (not a dependency; CAN PDF builds standalone). Capability names (`pdf.info` … `pdf.delete_pages`) follow `CAN-HUB/docs/series/CAPABILITIES.md`.
- `src-tauri/src/plugins.rs` — Blender-style companion plugin registry (`~/.can-pdf/plugins/<id>.json` + `state.json`) supporting `http` (localhost) and `cli` (`stdin`/`stdout` JSON) transports. Manifests have `capabilities` (capability IDs) and `slots` (`selection`/`page`/`document`); `PluginManifest::parse` moves legacy slot names out of `capabilities`.
- `src-tauri/src/mcp.rs` & `src-tauri/src/bin/canpdf.rs` — Standalone `canpdf` binary exposing 7 CLI subcommands (`--json` envelope with `error_detail` and CAN exit codes 0/1/2/3/5; `classify()` maps error-message prefixes, keep it in sync when adding errors) and 7 MCP `stdio` tools (`protocolVersion: "2024-11-05"`).
- `src-tauri/tauri.conf.json` — Base bundle config: `identifier: "app.can.pdf"`, `frontendDist: "../frontend/dist-cans"`, PDF `fileAssociations` (`ext: ["pdf"]`, `contentTypes: ["com.adobe.pdf"]`), `macOS.signingIdentity: "-"`, and CSP allowing `http://127.0.0.1:*` / `http://localhost:*`.
- `src-tauri/tauri.macos.conf.json` — macOS window override (`decorations: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`).

### Desktop Frontend (`frontend/`)
- `frontend/vite.cans.config.ts` — Builds the slim desktop static bundle into `frontend/dist-cans` (embedded directly into the Tauri binary).
- `frontend/src/editor/core/components/cans/CansWorkspace.tsx` & `workspace.css` — Four-mode document workspace (Read / Edit Text / Pages / Sign), multi-tab state, macOS/Windows window chrome adaptation, plugin manager modal, and OS open-file event subscription.
- `frontend/src/editor/core/components/cans/nativeFiles.ts` — Tauri IPC bridge (`readLocalPdfFile`, `writeLocalPdfAtomic`, `takePendingOpenPdfPaths`, `subscribeOpenPdfEvents`, `openMmapPdf`, `subsetFontInRust`, `recognizeSystemOcr`).

### Release & Website
- `.github/workflows/release.yml` — Cross-platform Windows (`x86_64`) and macOS (`aarch64`, `x86_64`) GitHub Releases build pipeline.
- `docs/index.html` (+ `favicon.png`, `logo.png`, `robots.txt`, `sitemap.xml`, `.nojekyll`) — GitHub Pages landing page (`https://canhe0305.github.io/CAN-PDF/`).

## Archived History (Read-Only Reference)

- `docs/history/` — Archived pre-Rust handoffs and `Whos_PDF_Whitepaper_v0.2.md`. Kept for historical traceability only; do not wire into active builds.
- `docs/GITHUB_MAC_GUIDE.md` — Early personal repo consolidation and GitHub Actions setup note.

## Build, Test & Install Commands

### Frontend
```bash
npm --prefix frontend ci
npm --prefix frontend run build:cans
```

### Rust Checks & Tests
```bash
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
cargo build --release --manifest-path src-tauri/Cargo.toml --bin canpdf
```

### Desktop App Bundle (Tauri v2)
```bash
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches
```

Outputs (current baseline: `.app` ~14 MB, `.dmg` ~11–13 MB, `canpdf` ~2.3 MB):
- macOS `.app`: `src-tauri/target/release/bundle/macos/CAN PDF.app`
- macOS `.dmg`: `src-tauri/target/release/bundle/dmg/CAN PDF_0.1.0_aarch64.dmg`
- Rust CLI / MCP binary: `src-tauri/target/release/canpdf`

### Local macOS Install Caveat (iCloud Synced Workspace)
When the workspace lives under iCloud-synced `~/Documents`, macOS FileProvider attaches `com.apple.FinderInfo` / `com.apple.fileprovider.fpfs#P` attributes that cause `codesign --verify` detritus errors in-place. Always install outside iCloud and strip extended attributes before registering with LaunchServices:
```bash
rm -rf "/Applications/CAN PDF.app"
cp -R "src-tauri/target/release/bundle/macos/CAN PDF.app" "/Applications/CAN PDF.app"
xattr -cr "/Applications/CAN PDF.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/CAN PDF.app"
```
Note: Without a paid Apple Developer ID + notarization ticket, macOS Gatekeeper may still warn on externally downloaded PDFs carrying `com.apple.quarantine` when double-clicked.

## Strict Engineering Boundaries

- **Frontend imports**: Always use `@editor/*` (never `@editor-core/*` or `@editor-proprietary/*` in normal code).
- **Slim bundle discipline**: Never add web-only `og_images`, `.gz`/`.br` pre-compressed duplicates, unused locales (keep `en-US`, `en-GB`, `zh-CN`, `zh-TW`), external `.ttf` font packs, or heavy models into `frontend/dist-cans`.
- **CAN Ecosystem modularity**: Heavy sibling capabilities (such as translation, reference management, or cloud AI workflows) must live in separate CAN repositories and connect through `docs/CAN_ECOSYSTEM_PROTOCOL.md` (companion plugin manifest or MCP), never bloated into the core `CAN PDF` binary.
- **Target platforms**: macOS and Windows only; do not assume Linux font or OCR backends exist.
- **Tauri CLI version flag**: Keep `--ignore-version-mismatches` until `tauri` crate (`2.12.x`) and `@tauri-apps/api` (`2.10.x`) align on minor version.

## Local Dependencies & Shared Caches

- **Workspace index**: See [../AGENTS.md](../AGENTS.md).
- **Rust build cache**: `src-tauri/target/` (marked with `.metadata_never_index`; do not delete or run `cargo clean`). Global `~/.cargo/config.toml` configures `sccache` (`~/Library/Caches/Mozilla.sccache`, `20 GiB` LRU cap) and `[profile.dev]` (`debug = "line-tables-only"`, `[profile.dev.package."*"] debug = false`). In sandboxed shells where `sccache` fails with `Operation not permitted`, run with `RUSTC_WRAPPER="" cargo ...`.
- **Cargo registry**: `~/.cargo/registry`.
- **Frontend dependencies**: `npm` under `frontend/node_modules/` (`frontend/package-lock.json`). `frontend/src-tauri/` is an unused legacy directory; active Tauri config and icons live in `src-tauri/`.
- **Cross-repo dependencies**: None — `CAN PDF` builds standalone.
- **Bundle cleanup**: After installing `/Applications/CAN PDF.app` (`ditto -X`, `xattr -cr`, `codesign --force --deep --sign -`, `lsregister -f`), remove the staged `.app` under `src-tauri/target/.../bundle/macos/` to avoid duplicate Spotlight/LaunchServices entries. Do not keep unused `x86_64-apple-darwin` targets locally unless actively cross-building.
