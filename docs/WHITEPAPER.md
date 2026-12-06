# CAN PDF 与 CAN 生态产品架构白皮书

文档版本：1.0  
更新日期：2026-12-06  
当前主力载体：`CAN PDF`（桌面端 `can-pdf` v0.1.0 + 命令行/MCP 二进制 `canpdf` v0.1.0）  
支持平台：macOS（Apple Silicon / Intel）、Windows（x86_64）；Linux 暂不列为交付目标  
协议：MIT License  
历史沿革：本白皮书取代归档版本 [Whos_PDF_Whitepaper_v0.2.md](history/macos-archive/Whos_PDF_Whitepaper_v0.2.md)（2026-10-05，旧称 Whos PDF）。项目已脱离早期上游后端架构，完成向纯 Rust（Tauri v2）本地桌面端与 CAN 生态宿主的迁移。

---

## 1. 为什么做 CAN，以及为什么从 PDF 开始

当代桌面效率软件普遍滑向两个极端：要么把完整的浏览器内核、Java 运行时或数百兆本地模型塞进单个安装包，让阅读一份几百 KB 的文档启动耗时数秒、占用数百兆磁盘；要么把文件上传到云端服务器换取编辑与识别能力，用户失去对文档流向的控制权。

**CAN** 的出发点是反向约束：把操作系统已经具备的底座（WebView、系统字体、系统原生 OCR、原生文件系统）直接接进轻量级原生壳体里，只保留必要的 Rust 核心引擎，把单应用体积压到十几兆级别，同时保证文件默认不离本机。

选择 **CAN PDF** 作为 CAN 系列第一个落地载体，原因很具体：PDF 是学术论文、合同、公文与申请材料最稳定的交付格式，既需要图形界面的阅读、原位微调、页面整理与签名，也需要被脚本、AI Agent 与后续兄弟应用（如 `CAN Translate`）以结构化方式读写。先把文档宿主立稳，后续翻译、笔记、检索等工具才不必各自重造一套阅读器与 PDF 引擎。

---

## 2. 工程铁律（全 CAN 系列共享约束）

凡归属 CAN 生态的应用与插件，共同遵守以下五条硬边界：

1. **本地优先，默认断网可用**：阅读、原位编辑、页面重组、签名、OCR 与批处理默认在用户本机完成。不内置账号系统，不默认上报遥测，不把文档静默发往云端。若某个扩展插件确需联网（例如外部翻译 API），必须由用户显式安装并启用该插件。
2. **克制体积，复用系统底座**：拒绝内嵌 Electron、JRE、Python 运行时或动辄数百兆的跨国字体包与通用 OCR 模型。以当前实测为例，`CAN PDF.app`（macOS arm64）约 **14 MB**，`.dmg` 安装包约 **11–13 MB**，独立命令行/MCP 二进制 `canpdf` 约 **2.3 MB**。
3. **文档优先的静默界面**：界面配色延续 [CANS_PLAN.md](../CANS_PLAN.md) 的低饱和中性体系（画布 `#ededeb`、纸面 `#fdfdfc`、正文 `#252724`、次级 `#818580`、强调 `#3f4843`、选中 `#e5e8e4`）。不设功能卡片墙、广告位或常驻营销侧栏，控件按当前操作上下文呈现。
4. **核心极简，能力外挂**：不把翻译、知识库、外部模型推理等重型或异构功能焊死在核心二进制里。主程序只维护稳定的文档工作区与底层读写原语，周边能力通过插件清单与本地 IPC/HTTP/CLI 协议接入。
5. **人机双入口同源**：凡能通过 GUI 完成的确定性批处理操作，同步通过无界面 CLI（`--json` 结构化输出）与标准 MCP（`stdio`）暴露给 AI Agent，共享同一套 Rust PDF 引擎，避免图形端与自动化端行为分裂。

---

## 3. CAN PDF 当前已落地现状（截至 2026-12-06）

下表只记录仓库源码中**已经实现并经过测试验证**的能力，不把规划项混入现状。

### 3.1 技术栈与运行形态

| 层级 | 实际实现 | 源码位置 |
| :--- | :--- | :--- |
| 桌面壳体 | Tauri v2（Rust），无 Java / Python / Docker 依赖 | `src-tauri/` |
| 前端工作区 | React 19 + TypeScript + Mantine UI + TailwindCSS + PDF.js / EmbedPDF / pdf-lib | `frontend/`（经 `vite.cans.config.ts` 输出至 `frontend/dist-cans`） |
| PDF 底层引擎 | `lopdf`（解析与页面重组）+ `memmap2`（大文件内存映射与 `canpdf://` Range 协议） | `src-tauri/src/pdf_engine.rs`、`pdf_ops.rs` |
| 字体与子集化 | 直读 macOS / Windows 本机字体 + `ttf-parser` / `subsetter` 按实需字符裁剪嵌入 | `src-tauri/src/fonts.rs`、`font_subset.rs` |
| 系统原生 OCR | macOS Apple Vision（Objective-C 桥接）+ Windows WinRT OCR | `src-tauri/src/system_ocr/` |
| 文件安全与打开 | 临时文件写入 + 原子重命名覆盖；macOS `RunEvent::Opened` 队列 + `CFBundleDocumentTypes` 关联 | `src-tauri/src/files.rs`、`lib.rs`、`tauri.conf.json` |
| 伴生插件宿主 | Blender 式 `.json` 清单扫描、启用/禁用持久化、本地 HTTP/CLI 调度 | `src-tauri/src/plugins.rs` |
| AI / 自动化入口 | `canpdf` 单文件 CLI + MCP JSON-RPC 2.0 (`stdio`) 服务 | `src-tauri/src/bin/canpdf.rs`、`mcp.rs` |

### 3.2 桌面端核心能力

- **四合一工作区**：围绕当前文档提供 **阅读 / 编辑原文 / 页面 / 电子签名** 四种模式，编辑结果在内存中收敛，模式切换无弹窗打断，仅在关闭存在未保存改动的文档或窗口时提示确认。
- **行级原位编辑**：面向论文、合同与公文场景提供绝对坐标行级微调与底图锁定；中文字体直接扫描本机已安装字库，保存时仅嵌入实际用到的字形子集。
- **电子签名与页面整理**：支持手写、文字与图片签名库管理，以及页面合并、拆分、旋转、删页与多标签文档切换。
- **系统级默认打开**：已声明 `.pdf` / `com.adobe.pdf` 文件关联；macOS 下通过 `OpenedFileQueue` 与 `RunEvent::Opened` 统一处理冷启动双击、运行期 Finder 双击及多文件打开，避免前端尚未挂载时丢失路径。
- **跨平台窗口适配**：macOS 使用 `tauri.macos.conf.json` 的原生 `Overlay` 标题栏与系统红黄绿按钮；Windows 使用无边框自定义窗口控制按钮。

### 3.3 `canpdf` CLI 与 MCP 服务

`canpdf` 与桌面端共享 `src-tauri/src/pdf_ops.rs` 和 `system_ocr`，现已支持 7 类核心操作：

| CLI 子命令 | MCP 工具名 | 说明 |
| :--- | :--- | :--- |
| `canpdf info <file>` | `pdf_info` | 读取页数、PDF 版本、尺寸、旋转角、加密状态、元数据及是否存在可选文本 |
| `canpdf text <file> [--pages]` | `pdf_extract_text` | 按页范围提取嵌入文本层 |
| `canpdf ocr <file> [--pages] [--lang]` | `pdf_ocr` | 调用系统原生离线 OCR（当前支持 `eng`、`chi_sim+eng`） |
| `canpdf merge <inputs...> -o <out>` | `pdf_merge` | 合并两个及以上 PDF（默认禁止覆写已有文件，需 `--overwrite`） |
| `canpdf split <file> --pages <range> -o <out>` | `pdf_split` | 按页范围提取为新 PDF |
| `canpdf rotate <file> --angle <deg> -o <out>` | `pdf_rotate` | 按 90 度倍数顺时针旋转指定页或全部页面 |
| `canpdf delete-pages <file> --pages <range> -o <out>` | `pdf_delete_pages` | 删除指定页面并写出新文件 |
| `canpdf mcp` | — | 启动基于 `stdio` 的 MCP JSON-RPC 2.0 服务端（协议版本 `2024-11-05`） |

### 3.4 验证基线

- Rust 单元测试：`cargo test --manifest-path src-tauri/Cargo.toml` 当前共 **13 项测试全部通过**（覆盖文件校验与原子写入、打开文件队列、`memmap2` 范围读取、`pdf_ops` 端到端操作、CJK 字体子集化、系统 OCR 参数校验、插件安装/启停/卸载、MCP 握手与工具列表）。
- 自动发布流水线：`.github/workflows/release.yml` 已配置 Windows (`x86_64`) 与 macOS (`aarch64`、`x86_64`) 的三端构建与 GitHub Release 上传。

---

## 4. CAN 生态拓扑与演进路线

CAN 生态不采用单体大而全的应用形态，而是由“轻量宿主 + 独立伴生工具 + 统一本地协议”组成：

```text
                ┌──────────────────────────────────────┐
                │            AI Agents / IDE           │
                │    (Claude / Cursor / Codex / CLI)   │
                └──────────────────┬───────────────────┘
                                   │ MCP (stdio) / CLI (--json)
                                   ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                          CAN PDF (核心宿主)                              │
│  Tauri v2 · Rust pdf_ops/memmap2/subsetter/system_ocr · React 工作区     │
└──────────────┬──────────────────────────────────────────┬───────────────┘
               │ HTTP (127.0.0.1 / localhost)             │ CLI (stdin/stdout JSON)
               ▼                                          ▼
┌──────────────────────────────┐            ┌─────────────────────────────┐
│   CAN Translate (规划/首个)   │            │   第三方 / 后续 CAN 工具      │
│ 本地翻译守护进程，同时服务     │            │ (文献管理 / 批注同步 / 归档)  │
│ CAN PDF 划词整页与浏览器网页  │            │ 以独立二进制或脚本形式挂载    │
└──────────────────────────────┘            └─────────────────────────────┘
```

### 4.1 生态协作机制

详细字段定义与错误约定见 [CAN_ECOSYSTEM_PROTOCOL.md](CAN_ECOSYSTEM_PROTOCOL.md)。核心分工如下：

- **插件注册表（Blender 模式）**：所有伴生工具通过单个 `.json` 清单注册到 `~/.can-pdf/plugins/<id>.json`，启停状态写入 `~/.can-pdf/plugins/state.json`。用户可在 CAN PDF 的“插件管理”弹窗中直接导入 `.json`、勾选启用或卸载。
- **双传输通道**：
  - `http` 通道：面向常驻型本地服务（例如 `CAN Translate` 同时服务 CAN PDF 与浏览器插件）。`tauri.conf.json` 的 CSP 已放行 `http://127.0.0.1:*` 与 `http://localhost:*`。
  - `cli` 通道：面向无状态工具与批处理脚本，由 Rust `invoke_cli_plugin` 拉起子进程，通过 `stdin`/`stdout` 交换 JSON。
- **互操作边界**：核心应用不持有插件私钥或云端凭据；插件崩溃或未启动时，CAN PDF 主工作区保持完整可用，仅提示对应插件不可达。

### 4.2 阶段规划

| 阶段 | 聚焦目标 | 验收标准 |
| :--- | :--- | :--- |
| **v0.1（当前基线）** | 纯 Rust 桌面宿主 + CLI/MCP + 插件槽位 + macOS/Windows 文件关联 | 双端可打包、Rust 13 项单测通过、本地 PDF 双击打开与原子保存闭环可用 |
| **v0.2（首个伴生落地）** | `CAN Translate` 独立仓库与 CAN PDF 划词/双语对照联动 + 插件交互协议定型 | 不增加 CAN PDF 主包体积；安装清单即可在文档内触发划词与整页翻译 |
| **v0.3（可信分发与文档深化）** | 接入 Apple Developer ID 签名公证与 Windows 代码签名；补齐大文件流式渲染、恢复草稿与密码学数字签名（PAdES）评估 | macOS 外部下载的隔离 PDF 可直接双击由 CAN PDF 打开且不触发 Gatekeeper 拦截 |
| **v0.4+（多工具协同）** | 扩展 CAN 家族其他本地工具（如笔记/归档/文献索引），共享统一视觉规范与 MCP 工具发现约定 | 各工具独立安装、独立卸载、可通过统一本地协议组合工作流 |

---

## 5. 当前已知边界与明确不做的事

如实列出当前限制，避免后续开发或对外说明出现误判：

1. **macOS 公证缺失**：当前使用 ad-hoc 签名（`signingIdentity: "-"`），未购买 Apple Developer Program（$99/年）证书，未做 Apple Notarization。从网络下载、带有 `com.apple.quarantine` 的 `.app` 或 `.pdf` 仍会受 macOS Gatekeeper 拦截，需通过 `xattr` 清除隔离标记或在“隐私与安全性”手动放行。
2. **Linux 暂未支持**：`src-tauri/src/fonts.rs` 与 `src-tauri/src/system_ocr/` 仅实现了 macOS 与 Windows 后端，Linux 下字体扫描与原生 OCR 不可用。
3. **密码学数字签名尚未实现**：当前“电子签名”提供手写、文字与图片盖章，不提供 X.509 / PAdES 密码学防篡改签章与证书链验证。
4. **安全与格式边界**：不执行 PDF 内嵌 JavaScript、不处理动态 XFA 表单脚本、不做 Word 式整篇重排编辑。
5. **插件执行 UI 尚在槽位阶段**：`src-tauri/src/plugins.rs` 与 `CansWorkspace.tsx` 已完成插件清单的发现、安装、启停、卸载及 CLI 调用通道，但面向具体能力（如划词翻译浮层、双语对照栏）的前端渲染槽位将在 `CAN Translate` 联调阶段按实际契约接入。
