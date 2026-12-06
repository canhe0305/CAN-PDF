<div align="center">
  <img src="src-tauri/icons/icon.png" width="108" height="108" alt="CAN PDF Logo" />
  <h1>CAN PDF</h1>
  <p><strong>CAN PDF (can-pdf) — A ~11–13 MB local-first offline desktop PDF editor for macOS &amp; Windows: Read, Edit in Place, Organize, Sign, OS-Native OCR, Plugin Slot, and CLI / MCP</strong></p>

  <p>
    <a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="docs/WHITEPAPER.md">Whitepaper (ZH)</a> · <a href="docs/CAN_ECOSYSTEM_PROTOCOL.md">Ecosystem Protocol</a> · <a href="https://canhe0305.github.io/CAN-PDF/">Website</a> · <a href="https://github.com/canhe0305/CAN-PDF/releases">Releases</a>
  </p>

  <p>
    <a href="https://github.com/canhe0305/CAN-PDF/releases"><img src="https://img.shields.io/github/v/release/canhe0305/CAN-PDF?style=flat-square&color=3f4843" alt="Release"></a>
    <img src="https://img.shields.io/badge/macOS%20DMG-~11%20MB-2ea44f?style=flat-square" alt="macOS Size">
    <img src="https://img.shields.io/badge/Tauri-v2%20(Rust)-orange?style=flat-square" alt="Tauri v2">
    <img src="https://img.shields.io/badge/Offline-100%25%20Local-blue?style=flat-square" alt="100% Offline">
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-green?style=flat-square" alt="MIT License"></a>
  </p>
</div>

---

Most desktop PDF tools ship hundreds of megabytes of bundled browser engines, Java runtimes, or cloud dependencies. **CAN PDF** takes the opposite path: a pure **Rust (Tauri v2)** backend paired with the OS WebView, local system fonts, and OS-native OCR—delivering a **~11–13 MB installer (~14 MB macOS `.app`, ~2.3 MB `canpdf` CLI/MCP binary)** that launches instantly and keeps every document on your machine. It also serves as the flagship document host of the **CAN Ecosystem**, exposing a Blender-style local plugin slot and MCP server for sibling tools and AI agents.

## Why CAN PDF

| Dimension | Typical Desktop PDF Apps | CAN PDF |
| :--- | :--- | :--- |
| **Installer Size** | 150 MB – 1 GB+ (bundled Electron / JRE / models) | **~11–13 MB** (`.dmg`) / **~14 MB** (`.app`) |
| **Runtime Dependencies** | Background servers, Docker, or external runtimes | **Zero external dependencies**, single offline app |
| **Privacy** | Cloud conversion or telemetry | **100% local**, no uploads, no analytics |
| **Fonts** | Tens of MB of bundled fallback font packs | **Reads OS-installed fonts directly** + TrueType subsetting |
| **Offline OCR** | Heavy bundled models or cloud APIs | **OS-native OCR** (macOS Vision / Windows WinRT) |
| **Extensibility & AI** | GUI-only or monolithic feature bloat | **Blender-style plugin slot + `canpdf` CLI / MCP (`stdio`)** |

---

## Core Capabilities

### 1. Four-in-One Document Workspace
Switch seamlessly between **Read**, **Edit Text**, **Pages**, and **Sign** on the active PDF:
- **Interruption-free transitions**: Edits converge in memory across modes without modal prompts; an instant background reader keeps switching snappy, prompting only when closing with unsaved changes.
- **Native file flow**: Multi-tab document management, OS PDF file associations (macOS `CFBundleDocumentTypes` + `RunEvent::Opened`), native open/save dialogs, and atomic local writes.

### 2. Line-Level In-Place Editing & Font Subsetting
- **Precise line-level positioning**: Designed for dense academic papers and official documents with locked background layers to avoid accidental reflows.
- **Local system fonts**: Scans installed OS fonts (`/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts` on macOS; Registry on Windows) and embeds only the used glyphs via Rust `subsetter`, keeping exported PDFs small.

### 3. Signing & Page Operations
- **Signature wallet**: Manage handwritten, typed, and image signatures; single-click stamping exits placement mode and selects the stamp for immediate dragging or resizing.
- **Fast page tools**: Merge, split, rotate, delete pages, and stream large PDFs via `memmap2`.

### 4. `canpdf` CLI & MCP Server
Alongside the desktop app, `canpdf` (`canpdf.exe` on Windows) exposes the same Rust PDF engine as a single-binary CLI and standard **MCP (`stdio`)** server for Claude, Cursor, Codex, and automation scripts:

```bash
canpdf info document.pdf --json
canpdf text document.pdf --pages 1-3,5 --json
canpdf ocr scan.pdf --pages 1-2 --lang chi_sim+eng --json
canpdf merge a.pdf b.pdf -o merged.pdf --json
canpdf split book.pdf --pages 1-3,8 -o part.pdf --json
canpdf rotate report.pdf --pages 2 --angle 90 -o rotated.pdf --json
canpdf delete-pages draft.pdf --pages 2,4 -o clean.pdf --json
```

Register the MCP `stdio` server to expose `pdf_info`, `pdf_extract_text`, `pdf_ocr`, `pdf_merge`, `pdf_split`, `pdf_rotate`, and `pdf_delete_pages`:

```json
{
  "mcpServers": {
    "canpdf": {
      "command": "<path-to-canpdf>/canpdf",
      "args": ["mcp"]
    }
  }
}
```

### 5. Companion Plugin Slot & CAN Ecosystem
To keep the core binary small, heavy sibling capabilities (such as the planned `CAN Translate`) attach as external companion plugins via JSON manifests in `~/.can-pdf/plugins/<id>.json` (with toggle state in `state.json`):
- Supports `http` (local loopback daemon shareable with browser extensions) and `cli` (`stdin`/`stdout` JSON) transports.
- Install, enable/disable, and uninstall manifests directly from the built-in Plugins modal.
- See [docs/WHITEPAPER.md](docs/WHITEPAPER.md), [docs/CAN_ECOSYSTEM_PROTOCOL.md](docs/CAN_ECOSYSTEM_PROTOCOL.md), and [AGENTS.md](AGENTS.md) for the full ecosystem architecture and integration contract.

---

## Downloads

Grab the latest installers from [**GitHub Releases**](https://github.com/canhe0305/CAN-PDF/releases):

| Platform | Package | Notes |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | `CAN PDF_..._aarch64.dmg` | M1–M4 Macs; drag into Applications |
| **macOS (Intel)** | `CAN PDF_..._x64.dmg` | Intel Macs; drag into Applications |
| **Windows (64-bit)** | `.msi` / `-setup.exe` | Standard Windows installer |

> **macOS Gatekeeper notice ("app is damaged" or "unidentified developer")**  
> Prebuilt open-source releases are not yet Apple-notarized. After dragging `CAN PDF.app` into `/Applications`, clear the browser quarantine attribute once:
> ```bash
> xattr -cr "/Applications/CAN PDF.app"
> ```

---

## Build from Source

Requires **Node.js >= 20** and **Rust >= 1.88** (`cargo`). No Java, Python, or Docker required.

```bash
# 1. Install frontend dependencies & build slim desktop bundle (frontend/dist-cans)
npm --prefix frontend ci
npm --prefix frontend run build:cans

# 2. Build desktop app & installer
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches

# 3. Run Rust tests
cargo test --manifest-path src-tauri/Cargo.toml

# 4. Build standalone CLI / MCP binary (canpdf)
cargo build --release --manifest-path src-tauri/Cargo.toml --bin canpdf
```

---

## License & Acknowledgements

Licensed under the [MIT License](LICENSE). Built with [Tauri](https://github.com/tauri-apps/tauri), [lopdf](https://github.com/J-F-Liu/lopdf), [subsetter](https://github.com/typst/subsetter), [Mozilla PDF.js](https://github.com/mozilla/pdf.js), [Google PDFium](https://pdfium.googlesource.com/pdfium/), [pdf-lib](https://github.com/Hopding/pdf-lib), and [Stirling-PDF (Core)](https://github.com/Stirling-Tools/Stirling-PDF).
