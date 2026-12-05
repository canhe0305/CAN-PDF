use crate::pdf_ops;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathArgs {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExtractTextArgs {
    path: String,
    pages: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OcrArgs {
    path: String,
    pages: Option<String>,
    language: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergeArgs {
    inputs: Vec<String>,
    output: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SplitArgs {
    input: String,
    pages: String,
    output: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RotateArgs {
    input: String,
    pages: Option<String>,
    angle: i32,
    output: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeletePagesArgs {
    input: String,
    pages: String,
    output: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into()
        }
    })
}

fn tool_definitions() -> Value {
    json!({
        "tools": [
            {
                "name": "pdf_info",
                "description": "Inspect a local PDF: page count, dimensions, rotation, encryption, metadata, and whether extractable text exists.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Absolute or relative path to the PDF file." }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "pdf_extract_text",
                "description": "Extract embedded text per page from a local PDF.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to the PDF file." },
                        "pages": { "type": "string", "description": "Optional 1-based page range such as '1-3,5'. Defaults to all pages." }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "pdf_ocr",
                "description": "Run local offline system OCR on PDF pages (ideal for scanned PDFs without embedded text).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to the PDF file." },
                        "pages": { "type": "string", "description": "Optional 1-based page range such as '1-3'. Defaults to all pages." },
                        "language": { "type": "string", "description": "OCR language: 'chi_sim+eng' (default) or 'eng'." }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "pdf_merge",
                "description": "Merge two or more local PDF files into a new PDF.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "inputs": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 2,
                            "description": "Ordered list of input PDF paths."
                        },
                        "output": { "type": "string", "description": "Output PDF path." },
                        "overwrite": { "type": "boolean", "description": "Overwrite output if it already exists (default false)." }
                    },
                    "required": ["inputs", "output"]
                }
            },
            {
                "name": "pdf_split",
                "description": "Extract selected pages or ranges from a PDF into a new PDF file.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "input": { "type": "string", "description": "Input PDF path." },
                        "pages": { "type": "string", "description": "1-based page selection, e.g. '1-3,5'." },
                        "output": { "type": "string", "description": "Output PDF path." },
                        "overwrite": { "type": "boolean", "description": "Overwrite output if it already exists (default false)." }
                    },
                    "required": ["input", "pages", "output"]
                }
            },
            {
                "name": "pdf_rotate",
                "description": "Rotate pages in a PDF by a multiple of 90 degrees and write to a PDF output path.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "input": { "type": "string", "description": "Input PDF path." },
                        "pages": { "type": "string", "description": "Optional 1-based page selection; defaults to all pages." },
                        "angle": { "type": "integer", "description": "Clockwise rotation angle in degrees (multiple of 90, e.g. 90, 180, 270, -90)." },
                        "output": { "type": "string", "description": "Output PDF path." },
                        "overwrite": { "type": "boolean", "description": "Overwrite output if it already exists (default false)." }
                    },
                    "required": ["input", "angle", "output"]
                }
            },
            {
                "name": "pdf_delete_pages",
                "description": "Remove specified pages from a PDF and write the remaining pages to an output PDF.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "input": { "type": "string", "description": "Input PDF path." },
                        "pages": { "type": "string", "description": "1-based pages to delete, e.g. '2,4-5'." },
                        "output": { "type": "string", "description": "Output PDF path." },
                        "overwrite": { "type": "boolean", "description": "Overwrite output if it already exists (default false)." }
                    },
                    "required": ["input", "pages", "output"]
                }
            }
        ]
    })
}

fn serialize_tool_output<T: Serialize>(result: Result<T, String>) -> Value {
    match result {
        Ok(payload) => {
            let text = serde_json::to_string_pretty(&payload)
                .unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"));
            json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            })
        }
        Err(err) => json!({
            "content": [{ "type": "text", "text": err }],
            "isError": true
        }),
    }
}

fn parse_args<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, String> {
    serde_json::from_value::<T>(args).map_err(|e| format!("参数解析失败：{e}"))
}

fn execute_tool_call(name: &str, arguments: Value) -> Value {
    match name {
        "pdf_info" => serialize_tool_output(
            parse_args::<PathArgs>(arguments).and_then(|a| pdf_ops::pdf_info(&PathBuf::from(a.path))),
        ),
        "pdf_extract_text" => serialize_tool_output(
            parse_args::<ExtractTextArgs>(arguments)
                .and_then(|a| pdf_ops::pdf_extract_text(&PathBuf::from(a.path), a.pages.as_deref())),
        ),
        "pdf_ocr" => serialize_tool_output(parse_args::<OcrArgs>(arguments).and_then(|a| {
            let lang = a.language.as_deref().unwrap_or("chi_sim+eng");
            pdf_ops::pdf_ocr(&PathBuf::from(a.path), a.pages.as_deref(), lang)
        })),
        "pdf_merge" => serialize_tool_output(parse_args::<MergeArgs>(arguments).and_then(|a| {
            let inputs: Vec<PathBuf> = a.inputs.into_iter().map(PathBuf::from).collect();
            pdf_ops::pdf_merge(&inputs, &PathBuf::from(a.output), a.overwrite)
        })),
        "pdf_split" => serialize_tool_output(parse_args::<SplitArgs>(arguments).and_then(|a| {
            pdf_ops::pdf_split(
                &PathBuf::from(a.input),
                &a.pages,
                &PathBuf::from(a.output),
                a.overwrite,
            )
        })),
        "pdf_rotate" => serialize_tool_output(parse_args::<RotateArgs>(arguments).and_then(|a| {
            pdf_ops::pdf_rotate(
                &PathBuf::from(a.input),
                a.pages.as_deref(),
                a.angle,
                &PathBuf::from(a.output),
                a.overwrite,
            )
        })),
        "pdf_delete_pages" => {
            serialize_tool_output(parse_args::<DeletePagesArgs>(arguments).and_then(|a| {
                pdf_ops::pdf_delete_pages(
                    &PathBuf::from(a.input),
                    &a.pages,
                    &PathBuf::from(a.output),
                    a.overwrite,
                )
            }))
        }
        other => json!({
            "content": [{ "type": "text", "text": format!("未知工具：{other}") }],
            "isError": true
        }),
    }
}

pub fn handle_jsonrpc_message(line: &str) -> Option<Value> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
        Ok(parsed) => parsed,
        Err(err) => {
            return Some(jsonrpc_err(Value::Null, -32700, format!("JSON 解析错误：{err}")));
        }
    };

    let id = match req.id {
        Some(id) if !id.is_null() => id,
        _ => return None,
    };

    let response = match req.method.as_str() {
        "initialize" => jsonrpc_ok(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "canpdf",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        ),
        "ping" => jsonrpc_ok(id, json!({})),
        "tools/list" => jsonrpc_ok(id, tool_definitions()),
        "tools/call" => match serde_json::from_value::<ToolCallParams>(req.params) {
            Ok(params) => jsonrpc_ok(id, execute_tool_call(&params.name, params.arguments)),
            Err(err) => jsonrpc_err(id, -32602, format!("无效的工具调用参数：{err}")),
        },
        other => jsonrpc_err(id, -32601, format!("不支持的 MCP 方法：{other}")),
    };

    Some(response)
}

pub fn run_stdio_server() -> Result<(), String> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("读取标准输入失败：{e}"))?;
        if let Some(resp) = handle_jsonrpc_message(&line) {
            serde_json::to_writer(&mut out, &resp)
                .map_err(|e| format!("序列化 MCP 响应失败：{e}"))?;
            out.write_all(b"\n")
                .map_err(|e| format!("写入标准输出失败：{e}"))?;
            out.flush().map_err(|e| format!("刷新标准输出失败：{e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_initialize_ping_and_notifications() {
        let init = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        )
        .unwrap();
        assert_eq!(init["id"], 1);
        assert_eq!(init["result"]["serverInfo"]["name"], "canpdf");
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);

        let notif = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        assert!(notif.is_none());

        let ping = handle_jsonrpc_message(r#"{"jsonrpc":"2.0","id":"p1","method":"ping"}"#).unwrap();
        assert_eq!(ping["id"], "p1");
        assert!(ping["result"].is_object());
    }

    #[test]
    fn lists_all_tools_and_reports_tool_errors_cleanly() {
        let list = handle_jsonrpc_message(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "pdf_info",
                "pdf_extract_text",
                "pdf_ocr",
                "pdf_merge",
                "pdf_split",
                "pdf_rotate",
                "pdf_delete_pages"
            ]
        );

        let call_missing = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"pdf_info","arguments":{"path":"Z:/definitely-missing-file-12345.pdf"}}}"#,
        )
        .unwrap();
        assert_eq!(call_missing["result"]["isError"], true);
    }
}
