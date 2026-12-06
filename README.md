<div align="center">
  <img src="src-tauri/icons/icon.png" width="108" height="108" alt="CAN PDF Logo" />
  <h1>CAN PDF</h1>
  <p><strong>CAN PDF (can-pdf) — 约 11–13 MB 安装包的纯本地离线桌面 PDF 编辑器（macOS / Windows）：阅读、原位编辑、页面拼装、签名、原生 OCR、插件槽位与 CLI / MCP</strong></p>

  <p>
    <a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="docs/WHITEPAPER.md">产品与生态白皮书</a> · <a href="docs/CAN_ECOSYSTEM_PROTOCOL.md">CAN 生态接入协议</a> · <a href="https://canhe0305.github.io/CAN-PDF/">产品主页</a> · <a href="https://github.com/canhe0305/CAN-PDF/releases">下载 Releases</a>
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

大多数桌面 PDF 软件要么塞进了几百 MB 的浏览器内核或 Java 运行时，要么把文档上传到云端。**CAN PDF** 反过来做减法：用 **Rust (Tauri v2)** 重写本地底层，调用系统自带 WebView、系统字体和系统原生 OCR，把完整的桌面端压到 **11–13 MB 安装包（macOS `.app` 约 14 MB，独立 `canpdf` 二进制约 2.3 MB）**，双击秒开，文档全程不离本机。它同时也是 **CAN 生态** 的首个核心文档宿主，对外预留伴生插件清单槽位与 MCP 协议接口。

## 为什么是 CAN PDF

| 维度 | 常见桌面 PDF 工具 | CAN PDF |
| :--- | :--- | :--- |
| **安装包体积** | 150 MB – 1 GB+（内嵌 Electron / JRE / 模型） | **~11–13 MB**（`.dmg`）/ **~14 MB**（`.app`） |
| **运行依赖** | 常需后台服务、Docker 或独立运行时 | **零外部依赖**，单包离线运行 |
| **隐私边界** | 部分工具依赖云端转换或统计上报 | **100% 本地处理**，无云端上传、无埋点 |
| **字体策略** | 打包几十 MB 跨国字体库 | **直接读取本机已安装字体** + TrueType 子集嵌入 |
| **离线 OCR** | 内置数百 MB OCR 模型或依赖联网 | **调用系统原生 OCR**（macOS Vision / Windows WinRT） |
| **扩展与 AI** | 仅支持图形界面或把所有功能堆进主程序 | **Blender 式本地插件槽位 + `canpdf` CLI / MCP (`stdio`)** |

---

## 核心能力

### 1. 四合一文件工作区
围绕单个打开的 PDF 提供 **阅读 / 编辑原文 / 页面 / 电子签名** 四种模式：
- **内存收敛与无打断切换**：四个模式之间直接切换，不弹确认框；后台常驻预热阅读器，仅在关闭文档或窗口时对未落盘修改做一次确认。
- **原子保存与默认打开**：支持原生文件对话框打开、多文档标签切换、系统默认 PDF 关联（macOS `CFBundleDocumentTypes` + `RunEvent::Opened`）与本地原子覆盖保存。

### 2. 行级原位编辑与本机字体子集化
- **行级绝对坐标微调**：针对论文、公文等高密度排版做行级定位，配合背景底图锁定，避免整段重排错位。
- **本机字体直读**：直接扫描系统字体目录（macOS 读取 `/System/Library/Fonts`、`/Library/Fonts`、`~/Library/Fonts`；Windows 读取系统注册表字体），写入 PDF 时由 Rust `subsetter` 按实际使用的字符裁剪嵌入，导出的 PDF 体积依然轻巧。

### 3. 电子签名与页面处理
- **签名工作台**：支持手写、文字与图片签名库管理，单次盖章后自动退出连续放置并选中，直接拖拽或缩放。
- **页面级操作**：支持合并、拆分、旋转、删页与大文件内存映射（`memmap2`）读取。

### 4. `canpdf` CLI 与 MCP 原生接入
桌面端之外，仓库内置无 GUI 的原生单文件工具 `canpdf`（Windows 为 `canpdf.exe`），共享同一套 Rust PDF 引擎，方便脚本批处理或由 Claude / Cursor / Codex 等 AI Agent 直接调用：

```bash
# 查看页数、尺寸与可选文本状态
canpdf info document.pdf --json

# 按页提取文本
canpdf text document.pdf --pages 1-3,5 --json

# 调用系统原生离线 OCR 识别扫描件
canpdf ocr scan.pdf --pages 1-2 --lang chi_sim+eng --json

# 合并 / 拆分 / 旋转 / 删页（默认不覆盖已有文件，需显式加 --overwrite）
canpdf merge a.pdf b.pdf -o merged.pdf --json
canpdf split book.pdf --pages 1-3,8 -o part.pdf --json
canpdf rotate report.pdf --pages 2 --angle 90 -o rotated.pdf --json
canpdf delete-pages draft.pdf --pages 2,4 -o clean.pdf --json
```

在 MCP 客户端配置中加入 `stdio` 服务即可暴露 `pdf_info`、`pdf_extract_text`、`pdf_ocr`、`pdf_merge`、`pdf_split`、`pdf_rotate`、`pdf_delete_pages` 共 7 个工具：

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

### 5. 伴生插件槽位与 CAN 生态
主程序刻意保持精简，不把翻译、文献库或外部模型塞进核心二进制，而是通过 Blender 式插件清单目录（`~/.can-pdf/plugins/<id>.json` + `state.json`）挂载独立伴生工具（如规划中的 `CAN Translate`）：
- 支持 `http`（本地回环守护进程，可与浏览器插件共享）与 `cli`（`stdin`/`stdout` JSON）两种传输协议。
- 工作区内置插件管理弹窗，可直接导入 `.json` 清单、随时开关或卸载。
- 完整的生态定位、协议字段与兄弟仓库约定见 [产品与生态白皮书](docs/WHITEPAPER.md)、[CAN 生态接入协议](docs/CAN_ECOSYSTEM_PROTOCOL.md) 与 [AGENTS.md](AGENTS.md)。

---

## 下载与安装

前往 [**GitHub Releases**](https://github.com/canhe0305/CAN-PDF/releases) 下载对应平台的最新构建：

| 平台与架构 | 安装包 | 说明 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | `CAN PDF_..._aarch64.dmg` | 适用于 M1–M4 Mac，拖入「应用程序」即可 |
| **macOS (Intel)** | `CAN PDF_..._x64.dmg` | 适用于 Intel Mac，拖入「应用程序」即可 |
| **Windows (64-bit)** | `.msi` / `-setup.exe` | 双击安装即可离线使用 |

> **macOS 首次打开提示“已损坏”或“无法验证开发者”？**  
> 开源构建尚未接入付费 Apple Developer 公证证书，浏览器下载的 `.dmg`/`.app` 会被系统打上网络隔离标记。将 `CAN PDF.app` 拖入「应用程序」后，在终端执行一次即可正常打开：
> ```bash
> xattr -cr "/Applications/CAN PDF.app"
> ```

---

## 本地源码构建

环境要求：**Node.js >= 20**、**Rust >= 1.88**（`cargo`）。无 Java、Python 或 Docker 依赖。

```bash
# 1. 安装前端依赖并构建精简桌面静态资源（输出至 frontend/dist-cans）
npm --prefix frontend ci
npm --prefix frontend run build:cans

# 2. 打包当前平台的桌面安装包与 Rust 二进制
./frontend/node_modules/.bin/tauri build --ignore-version-mismatches

# 3. 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml

# 4. 仅编译命令行 / MCP 工具 (canpdf)
cargo build --release --manifest-path src-tauri/Cargo.toml --bin canpdf
```

---

## 致谢与许可

基于 MIT 开源协议分发，见 [LICENSE](LICENSE)。底层能力得益于 [Tauri](https://github.com/tauri-apps/tauri)、[lopdf](https://github.com/J-F-Liu/lopdf)、[subsetter](https://github.com/typst/subsetter)、[Mozilla PDF.js](https://github.com/mozilla/pdf.js)、[Google PDFium](https://pdfium.googlesource.com/pdfium/)、[pdf-lib](https://github.com/Hopding/pdf-lib) 与 [Stirling-PDF (Core)](https://github.com/Stirling-Tools/Stirling-PDF) 的开源贡献。
