//! CAN SERIES 注册：启动时把 CAN PDF 写入 `~/.can/apps/can-pdf.json`，
//! 让 CAN HUB 和其他 CAN 应用能发现它。
//!
//! 文件格式与 CAN-TRANSLATION `crates/can-protocol` 的 `AppManifest` 一致
//! （唯一定义在那里）。这里不引用该 crate，是因为 CAN PDF 需要独立构建发布。
//! 能力名遵循 CAN-HUB `docs/series/CAPABILITIES.md`。

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_ID: &str = "can-pdf";
const PROTOCOL_VERSION: u32 = 1;

/// 与 `canpdf mcp` 暴露的工具一一对应（MCP 工具名 = 能力名把 `.` 换成 `_`）。
pub const CAPABILITIES: &[&str] = &[
    "pdf.info",
    "pdf.extract_text",
    "pdf.ocr",
    "pdf.merge",
    "pdf.split",
    "pdf.rotate",
    "pdf.delete_pages",
];

#[derive(Debug, Serialize)]
struct AppManifest {
    protocol: u32,
    id: String,
    name: String,
    version: String,
    executable: String,
    cli: Option<String>,
    url_scheme: Option<String>,
    capabilities: Vec<String>,
    updated_at_ms: u64,
}

/// `CAN_SUITE_HOME` 可覆盖，默认 `~/.can`（Windows 为 `%USERPROFILE%\.can`）。
fn can_home_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("CAN_SUITE_HOME") {
        if !dir.trim().is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.map(|h| PathBuf::from(h).join(".can"))
}

fn sibling_cli(executable: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "canpdf.exe"
    } else {
        "canpdf"
    };
    let candidate = executable.parent()?.join(name);
    candidate.is_file().then_some(candidate)
}

fn build_manifest(executable: &Path) -> AppManifest {
    AppManifest {
        protocol: PROTOCOL_VERSION,
        id: APP_ID.to_string(),
        name: "CAN PDF".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        executable: executable.to_string_lossy().into_owned(),
        cli: sibling_cli(executable).map(|p| p.to_string_lossy().into_owned()),
        url_scheme: None,
        capabilities: CAPABILITIES.iter().map(|c| c.to_string()).collect(),
        updated_at_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    }
}

fn write_manifest(home: &Path, manifest: &AppManifest) -> Result<PathBuf, String> {
    let dir = home.join("apps");
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let path = dir.join(format!("{APP_ID}.json"));
    let body = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {}: {e}", path.display())
    })?;
    Ok(path)
}

/// 在后台线程注册，失败只打印日志，不影响 CAN PDF 启动。
pub fn register_in_background() {
    std::thread::spawn(|| {
        let (Some(home), Ok(exe)) = (can_home_dir(), std::env::current_exe()) else {
            return;
        };
        if let Err(err) = write_manifest(&home, &build_manifest(&exe)) {
            eprintln!("[can-suite] 注册 ~/.can/apps/{APP_ID}.json 失败：{err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_manifest_compatible_with_can_protocol() {
        let home = std::env::temp_dir().join(format!("can_pdf_suite_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let exe = PathBuf::from("/Applications/CAN PDF.app/Contents/MacOS/can-pdf");

        let path = write_manifest(&home, &build_manifest(&exe)).expect("write manifest");
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).expect("read back")).expect("valid json");

        // can-protocol AppManifest 的必填字段：id、name、executable。
        assert_eq!(json["protocol"], 1);
        assert_eq!(json["id"], "can-pdf");
        assert_eq!(json["name"], "CAN PDF");
        assert_eq!(json["executable"], exe.to_string_lossy().as_ref());
        assert_eq!(
            json["capabilities"].as_array().unwrap().len(),
            CAPABILITIES.len()
        );
        assert!(json["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c.as_str().unwrap().starts_with("pdf.")));

        let _ = fs::remove_dir_all(&home);
    }
}
