# CAN 生态接入协议与插件开发规范

文档版本：0.1（对应 `CAN PDF` v0.1.0 当前源码实现）  
适用对象：CAN 家族兄弟仓库开发者（如 `CAN Translate`）、伴生插件作者、以及接入 `canpdf` 的 AI Agent / MCP 客户端。

本规范只描述已经落地在仓库中的真实接口契约，涉及未来扩展的字段会明确标注为“建议约定”。

---

## 1. 插件发现与生命周期协议（Blender 模式）

`CAN PDF` 不把扩展逻辑打包进核心二进制，而是通过用户目录下的清单文件动态发现与启停插件。实现源码见 [plugins.rs](../src-tauri/src/plugins.rs)。

### 1.1 存储目录与状态文件

- **清单目录**：
  - macOS / Unix：`~/.can-pdf/plugins/`
  - Windows：`%USERPROFILE%\.can-pdf\plugins\`
- **插件清单**：每个插件对应一个 `<id>.json` 文件。
- **启停状态**：`~/.can-pdf/plugins/state.json`，结构如下：

```json
{
  "disabled": ["can-translate"]
}
```

新安装的插件默认启用（不在 `disabled` 集合中即视为 `enabled: true`）。卸载时删除对应的 `<id>.json` 并清理 `state.json` 中的禁用记录。

### 1.2 清单 Schema（`PluginManifest`）

所有字段采用 `camelCase`，`id`、`name`、`transport` 为必填项。`id` 仅允许 ASCII 字母、数字、`-` 和 `_`（正则等价于 `^[A-Za-z0-9_-]+$`）。

#### HTTP 伴生服务示例（适用于 `CAN Translate` 等本地常驻守护进程）

```json
{
  "id": "can-translate",
  "name": "CAN Translate",
  "version": "0.1.0",
  "description": "本地划词与整页对照翻译服务，与浏览器插件共享同一守护进程",
  "capabilities": ["translate.text"],
  "slots": ["selection", "page", "document"],
  "transport": {
    "type": "http",
    "endpoint": "http://127.0.0.1:17890/v1/translate",
    "method": "POST"
  }
}
```

- `transport.method` 可省略，默认 `"POST"`。
- `src-tauri/tauri.conf.json` 的 CSP `connect-src` 已明确放行 `http://127.0.0.1:*` 与 `http://localhost:*`，前端可直接向本地服务发起请求。
- 安全约束：HTTP 伴生服务应当只监听 `127.0.0.1`（回环地址），不得暴露到局域网 `0.0.0.0`；CORS 只对白名单来源（`tauri://localhost`、`http(s)://tauri.localhost`、loopback 页面）返回 `Access-Control-Allow-Origin`，不得使用 `*`，并检查 `Host` 头防 DNS rebinding。参考实现：`CAN-TRANSLATION/crates/can-protocol` 的 `cors_response_headers`、`is_allowed_host_header`。

#### CLI 无状态工具示例（适用于单次执行的脚本或原生二进制）

```json
{
  "id": "can-bib-extract",
  "name": "CAN Citation Extractor",
  "version": "0.1.0",
  "description": "从当前 PDF 提取参考文献并输出 BibTeX",
  "capabilities": ["document"],
  "transport": {
    "type": "cli",
    "command": "/usr/local/bin/can-bib",
    "args": ["--json"]
  }
}
```

- 执行模型：由 Rust 命令 `invoke_cli_plugin(id, payload)` 拉起 `command`（不经由 shell 拼接，避免命令注入），把 JSON `payload` 写入子进程 `stdin`，等待退出后从 `stdout` 解析 JSON 返回值；退出码非 0 时将 `stderr` 作为错误返回前端。

### 1.3 `slots` 取值（界面插槽）与 `capabilities`

> 2026-12-12 已实现（`plugins.rs` 的 `PluginManifest::parse`）：`slots` 表示插件出现在宿主界面的哪个位置；`capabilities` 只填能力 ID（如 `translate.text`，见 `CAN-HUB/docs/series/CAPABILITIES.md`）。读取旧清单时，`capabilities` 里的 `selection` / `page` / `document` 会被移到 `slots`，其他值保留。前端目前只展示插件列表，尚未按 `slots` 渲染入口。

`slots` 的约定名称：

| Capability | 触发位置 | 典型输入 |
| :--- | :--- | :--- |
| `selection` | 文档内划词选中文本后触发 | 选中文本、页码、语言偏好 |
| `page` | 针对当前单页触发 | 页码、提取文本或页面渲染图像 |
| `document` | 针对整份打开的 PDF 触发 | 本地文件路径（`activeDiskPath`）或文档元信息 |

### 1.4 宿主暴露的 Tauri IPC 命令

前端工作区（[CansWorkspace.tsx](../frontend/src/editor/core/components/cans/CansWorkspace.tsx)）通过以下 6 个命令管理插件：

- `list_plugins() -> PluginEntry[]`
- `set_plugin_enabled(id: String, enabled: bool) -> Result<PluginEntry[], String>`
- `install_plugin_manifest(source_path: String) -> Result<PluginEntry[], String>`
- `install_plugin_json(raw_json: String) -> Result<PluginEntry[], String>`
- `uninstall_plugin(id: String) -> Result<PluginEntry[], String>`
- `invoke_cli_plugin(id: String, payload: Value) -> Result<Value, String>`

---

## 2. `canpdf` CLI 与 MCP (`stdio`) 协议

其他 CAN 工具、shell 脚本或 AI Agent（Claude Code、Cursor、Codex、Antigravity 等）可通过独立二进制 `canpdf` 直接操作本地 PDF，无需启动桌面窗口。实现源码见 [canpdf.rs](../src-tauri/src/bin/canpdf.rs) 与 [mcp.rs](../src-tauri/src/mcp.rs)。

### 2.1 CLI `--json` 统一信封格式

所有子命令支持全局参数 `--json`，成功与失败均返回标准 JSON 信封：

```json
{
  "ok": true,
  "command": "info",
  "data": { "...": "..." }
}
```

```json
{
  "ok": false,
  "command": "merge",
  "error": "输出文件已存在：out.pdf。请指定新路径或传入 --overwrite。",
  "error_detail": { "code": "CONFLICT", "message": "输出文件已存在：out.pdf。请指定新路径或传入 --overwrite。", "retryable": false }
}
```

`error` 保留旧的字符串格式；`error_detail` 使用 CAN 系列错误码（2026-12-12 起）。退出码：`0` 成功、`1` 内部错误、`2` 参数或输入无效（`INVALID_REQUEST`）、`3` 输出已存在（`CONFLICT`）、`5` OCR 引擎不可用（`MODEL_UNAVAILABLE`）或识别区域过多（`CAPACITY_EXCEEDED`）。`pdf_ops` 的错误是字符串，`canpdf.rs` 的 `classify()` 按固定前缀分类；新增错误文案时要同步该函数。

破坏性写盘子命令（`merge`、`split`、`rotate`、`delete-pages`）默认拒绝覆盖已有文件，必须显式传入 `--overwrite`；底层采用临时文件校验后原子重命名替换。

### 2.2 MCP (`stdio`) 接入配置

- **启动命令**：`canpdf mcp`
- **传输方式**：标准输入输出换行分隔 JSON-RPC 2.0（`protocolVersion: "2024-11-05"`）
- **暴露工具（7 个）**：
  1. `pdf_info`：`{ path }`
  2. `pdf_extract_text`：`{ path, pages? }`
  3. `pdf_ocr`：`{ path, pages?, language? }`（`language` 支持 `"chi_sim+eng"` / `"eng"`）
  4. `pdf_merge`：`{ inputs: string[], output, overwrite? }`
  5. `pdf_split`：`{ input, pages, output, overwrite? }`
  6. `pdf_rotate`：`{ input, pages?, angle, output, overwrite? }`
  7. `pdf_delete_pages`：`{ input, pages, output, overwrite? }`

MCP 客户端最小配置示例：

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

---

## 3. 新建 CAN 生态兄弟仓库的基线约定

当开启下一个 CAN 项目（例如 `CAN-Translate`、`CAN-Note`）时，建议遵循与 `CAN PDF` 一致的骨架与约束，降低跨仓库协作成本：

1. **命名与标识**：
   - 应用名：`CAN <Domain>`（例如 `CAN PDF`、`CAN Translate`）
   - Bundle ID：`app.can.<domain>`（例如 `app.can.pdf`、`app.can.translate`）
   - 本地配置目录：`~/.can-<domain>/`；面向 `CAN PDF` 挂载的清单统一投递至 `~/.can-pdf/plugins/<id>.json`。
2. **视觉与交互同源**：
   - 共用 [CANS_PLAN.md](../CANS_PLAN.md) 的中性色板（`#ededeb` / `#fdfdfc` / `#252724` / `#818580` / `#3f4843` / `#e5e8e4`）与系统字体栈（macOS PingFang SC / 系统字体，Windows Segoe UI Variable / Microsoft YaHei UI）。
   - macOS 使用 `Overlay` 原生标题栏与红黄绿控制钮；Windows 使用无边框自定义窗口控制条。
3. **交付与 Agent 友好**：
   - 每个兄弟仓库在根目录维护 `AGENTS.md`（并令 `CLAUDE.md` 指向 `AGENTS.md`），写明构建命令、测试命令、协议边界与禁止项。
   - 若提供命令行或本地服务能力，同步输出 `--json` 或 MCP `stdio` 接口，方便多个 CAN 工具被同一 Agent 编排调用。

---

## 4. CAN SERIES 注册（`~/.can/apps`）

除了上述插件机制，`CAN PDF` 每次启动都会把自己注册到 CAN 系列的共享目录，供 CAN HUB 与其他 CAN 应用发现（实现：[can_suite.rs](../src-tauri/src/can_suite.rs)）：

- 位置：`~/.can/apps/can-pdf.json`（Windows 为 `%USERPROFILE%\.can\apps\`；环境变量 `CAN_SUITE_HOME` 可覆盖 `~/.can`）。
- 格式：与 `CAN-TRANSLATION/crates/can-protocol` 的 `AppManifest` 一致（`protocol`、`id`、`name`、`version`、`executable`、`cli`、`url_scheme`、`capabilities`、`updated_at_ms`）。
- 能力：`pdf.info`、`pdf.extract_text`、`pdf.ocr`、`pdf.merge`、`pdf.split`、`pdf.rotate`、`pdf.delete_pages`，与 MCP 工具一一对应（MCP 工具名 = 能力名把 `.` 换成 `_`）。命名规则见 `CAN-HUB/docs/series/CAPABILITIES.md`。
- `CAN PDF` 没有常驻 HTTP 服务，因此不写 `~/.can/runtime/` 租约；CAN HUB 会把它显示为「已安装、未执行」，通过 CLI / MCP 使用。
- 完整的机器可读描述见仓库根目录 [`can-manifest.json`](../can-manifest.json)。

