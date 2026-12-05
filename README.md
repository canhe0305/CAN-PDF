# CAN PDF

<p align="center">
  <strong>祂的工具箱系列- 能！PDF - MACOS/WINDOWS</strong>
</p>

<p align="center">
  <img src="src-tauri/icons/icon.png" width="128" height="128" alt="CAN PDF Logo" />
</p>

<p align="center">
  <a href="https://github.com/tauri-apps/tauri"><img src="https://img.shields.io/badge/Desktop-Tauri%20v2-blue?logo=tauri" alt="Tauri v2"></a>
  <a href="https://react.dev/"><img src="https://img.shields.io/badge/Frontend-React%2019-61dafb?logo=react" alt="React 19"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-2021-orange?logo=rust" alt="Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-green.svg" alt="MIT License"></a>
</p>

---

##  核心特色 (Key Features)

* **以文件为中心的四合一无缝工作区（阅读 / 编辑原文 / 页面 / 电子签名）**  
  采用现代沉浸式极简无边框窗口与多标签页设计，支持本地原子覆盖保存与最近打开列表；四大模式切换时自动在内存中收敛修改、零弹窗打断，后台常驻预热阅读器使「编辑原文 → 阅读」切换即刻响应，仅在关闭前存在未落盘修改时提醒确认。

* **100% 本地离线与数据主权 (100% Local & Privacy-First)**  
  无任何后端依赖，不上传任何文档至第三方云端。所有文本编辑、页面拼装、密码解密以及系统原生离线 OCR（Windows WinRT / macOS Vision）均在本地完成，保障敏感文档绝对安全。

* **极致轻量与原生性能 (Lightweight & Native Performance)**  
  基于 **Tauri 2 (Rust)** 打造，调用系统原生 WebView2 / WebKit；内置 Rust 零拷贝 IPC、内存映射 PDF 读取及 TrueType 字体子集嵌入（自动按实际使用字符裁剪中文字体，导出的 PDF 体积轻巧且排版准确）。

* **深度行级原位编辑 (Line-Level In-Place Editing)**  
  针对学术论文、公文等高密度排版，采用行级绝对坐标原位微调、Acrobat 风格可编辑轮廓提示与高帧率缩放，配合背景底图自动锁定防误拖，彻底解决段落重排错位与误选背景的问题。

* **顺手的电子签名 (Sign & Stamp)**  
  支持手写、文字与图片签名库管理；盖章一次后自动退出连续放置并选中当前签名，直接拖动位置或四角缩放。

* **跨平台开箱即用 (Cross-Platform Ready)**  
  内置 GitHub Actions 全自动多平台编译流水线，支持一键为 **Windows** 和 **macOS (Apple Silicon M1~M4 / Intel)** 构建原生安装包。

* **AI 与命令行原生接管 (`canpdf` CLI & MCP Server)**  
  内置零外部依赖的单文件原生命令行工具 `canpdf.exe` 与标准 **MCP (Model Context Protocol)** `stdio` 服务；支持 `--json` 结构化输出与默认只写新文件保护，让 Codex / Claude / Cursor 等 AI Agent 直接查看、提取文本、执行 Windows 离线 OCR 以及合并/拆分/旋转/删页。

---

## 🤖 命令行与 AI / MCP 接口 (`canpdf`)

`canpdf.exe` 与桌面端共享底层 Rust 服务，无需打开图形界面即可直接批处理或由 AI Agent 接管调用：

```bash
# 查看 PDF 元数据、页数、尺寸与是否含可选文本（JSON 格式）
canpdf info document.pdf --json

# 按页提取嵌入式文本
canpdf text document.pdf --pages 1-3,5 --json

# 无图形界面直接调用 Windows 系统离线 OCR（扫描件识别）
canpdf ocr scan.pdf --pages 1-2 --lang chi_sim+eng --json

# 合并 / 拆分 / 旋转 / 删页（默认禁止覆盖已有文件，需显式传入 --overwrite）
canpdf merge a.pdf b.pdf -o merged.pdf --json
canpdf split book.pdf --pages 1-3,8 -o part.pdf --json
canpdf rotate report.pdf --pages 2 --angle 90 -o rotated.pdf --json
canpdf delete-pages draft.pdf --pages 2,4 -o clean.pdf --json
```

### 接入 MCP 客户端（Codex / Claude Desktop / Cursor / Antigravity）

在 MCP 配置文件中添加 `canpdf` `stdio` 服务即可直接暴露 `pdf_info`、`pdf_extract_text`、`pdf_ocr`、`pdf_merge`、`pdf_split`、`pdf_rotate`、`pdf_delete_pages` 共 7 个工具：

```json
{
  "mcpServers": {
    "canpdf": {
      "command": "<path-to-canpdf>/canpdf.exe",
      "args": ["mcp"]
    }
  }
}
```

---

## 📋 最近更新 (Changelog)

* **AI 与命令行原生接管 (`canpdf` CLI & MCP)**
  * 新增单文件原生命令行工具 `canpdf.exe`（支持 `info`、`text`、`ocr`、`merge`、`split`、`rotate`、`delete-pages` 及 `--json` 结构化输出，默认禁止覆盖已有文件）。
  * 内置标准 **MCP (`stdio`)** 服务端（`canpdf mcp`），暴露 7 个 PDF 与 Windows 原生离线 OCR 工具，可由 Codex / Claude / Cursor 等 AI Agent 直接接管执行。
* **全新透明底应用图标**
  * 更新为透明背景的翻页纸张 + 荧光绿主题图标，并完善 Windows `.ico` 构建缓存依赖与图标资源重嵌入。
* **「编辑原文 → 阅读」切换性能优化**
  * 通过后台常驻预热阅读器、复用已有页面缩略图，并在无 `/Shading` / `/StructTreeRoot` 时跳过冗余全文解析，显著缩短模式切换等待时间。
* **四合一工作流与交互细节修复**
  * 四大模式（阅读 / 编辑原文 / 页面 / 电子签名）切换时自动收敛内存修改、零弹窗打断，并统一右上角保存入口，仅在关闭前存在未导出修改时弹窗提示。
  * 修复图片签名首次点击即盖章后自动退出连续放置并选中，以及窄窗口下「页面」视图悬浮操作条互相重叠的问题。

---

## 🚀 快速下载与安装 (Downloads)

您可以在本仓库右侧的 [**Releases**](../../releases) 页面直接下载对应系统的安装包：

| 操作系统 / 芯片架构 | 推荐下载格式 | 说明 |
| :--- | :--- | :--- |
| **Windows (x64)** | `CAN PDF.exe` 或 `...setup.exe` | 下载即可双击打开，免安装绿色轻量 |
| **macOS (Apple Silicon)** | `CAN_PDF_..._aarch64.dmg` | 适用于 M1 / M2 / M3 / M4 芯片 Mac，拖入“应用程序”即可 |
| **macOS (Intel)** | `CAN_PDF_..._x64.dmg` | 适用于 Intel 处理器 Mac，拖入“应用程序”即可 |

---

## 🛠️ 本地源码构建与开发 (Local Development)

### 1. 环境准备
* **Node.js** >= 20
* **Rust** >= 1.88 (包含 `cargo`)

### 2. 构建命令
```bash
# 进入前端目录并安装依赖
cd frontend
npm ci --ignore-scripts

# 编译 CAN PDF 前端资源
npm run build:cans

# 启动桌面端调试
npm run tauri -- dev

# 打包生产桌面可执行文件
npm run tauri -- build

# 单独编译无 GUI 的命令行与 MCP 工具 (canpdf / canpdf.exe)
cd ../src-tauri
cargo build --release --bin canpdf
```

---

## 💡 致谢与开源生态 (Acknowledgements)

CAN PDF 的诞生离不开开源社区多个优秀工程的奠基与启发。我们秉持开放、合规与尊重的开源精神，特此向以下核心项目及贡献者致以崇高的敬意：

* **[Stirling-PDF (Core)](https://github.com/Stirling-Tools/Stirling-PDF)** (MIT License)  
  提供了极为出色的 PDF 工具流与交互架构基石。本项目基于其开源核心层（Core），剥离服务端运行负担，深度重构为纯本地沉浸式无边框工作区。
* **[Tauri](https://github.com/tauri-apps/tauri)** (Apache-2.0 / MIT License)  
  赋予了本项目安全、轻量的跨平台桌面底层。通过轻量 Rust IPC 与系统原生 Web 运行时绑定，实现了无感启动与微秒级响应。
* **[Google PDFium](https://pdfium.googlesource.com/pdfium/)** (Apache-2.0 License)  
  驱动了底层的 C++ / WebAssembly 高性能 PDF 渲染与二进制解析引擎。
* **[pdf-lib](https://github.com/Hopding/pdf-lib)** (MIT License)  
  提供了纯客户端高效安全的 PDF 页面重排、合并与底层对象流操作支持。
* **[Mozilla PDF.js](https://github.com/mozilla/pdf.js)** (Apache-2.0 License)  
  提供了高保真文档阅读视口与前端文字排版图层。
* **[Lucide Icons](https://github.com/lucide-icons/lucide)** (ISC License)  
  为现代化的无边框桌面界面提供了清晰、一致的高质量设计语言。

---

## 📄 开源许可证 (License)

本项目基于 **[MIT License](LICENSE)** 授权开源。您可以自由地使用、修改和分发，使用时请保留原始版权与开源许可声明。
