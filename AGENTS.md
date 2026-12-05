# AGENTS.md

This repository is **CAN PDF** — a 100% local, offline desktop PDF application built with **Tauri v2 (Rust)** and **React + TypeScript + Vite**. There is no Java backend, no Python engine, and no Gradle/Docker dependency.

## Project Structure

- `src-tauri/` — Rust backend (`can-pdf` desktop app and `canpdf` CLI / MCP stdio server), using `lopdf`, `subsetter`, `ttf-parser`, `memmap2`, and native OS OCR (`system_ocr`).
- `frontend/` — React 19 + TypeScript + Mantine UI + TailwindCSS + PDF.js / EmbedPDF / pdf-lib workspace.
  - `frontend/vite.cans.config.ts` — builds the slim desktop frontend into `frontend/dist-cans` (embedded into the Tauri binary).
- `.github/workflows/release.yml` — cross-platform Windows & macOS release pipeline.
- `CANS_PLAN.md` — accepted visual & workspace direction.

## Build & Run Commands

### Frontend
```bash
npm --prefix frontend ci
npm --prefix frontend run build:cans
```

### Desktop App (Tauri + Rust)
```bash
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches
```

Outputs:
- macOS `.app`: `src-tauri/target/release/bundle/macos/CAN PDF.app`
- macOS `.dmg`: `src-tauri/target/release/bundle/dmg/CAN PDF_0.1.0_aarch64.dmg`
- Rust CLI (`canpdf`): `src-tauri/target/release/canpdf`

### Rust Checks
```bash
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

## Frontend Layering Rules

- Always use `@editor/*` for imports (never `@editor-core/*` or `@editor-proprietary/*` in normal code).
- Keep `frontend/vite.cans.config.ts` slim: do not bundle web-only `og_images`, `.gz`/`.br` pre-compressed duplicates, unused locales, or external `.ttf` font packs into `frontend/dist-cans`.
