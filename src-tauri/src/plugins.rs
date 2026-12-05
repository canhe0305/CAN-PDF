use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    pub transport: PluginTransport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PluginTransport {
    Http {
        endpoint: String,
        #[serde(default = "default_method")]
        method: String,
    },
    Cli {
        command: String,
        #[serde(default)]
        args: Vec<String>,
    },
}

fn default_method() -> String {
    "POST".into()
}

pub fn plugins_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".can-pdf").join("plugins"))
}

fn load_plugins_from_dir(dir: &std::path::Path) -> Vec<PluginManifest> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut plugins = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(manifest) = serde_json::from_str::<PluginManifest>(&raw) {
            if !manifest.id.trim().is_empty() && !manifest.name.trim().is_empty() {
                plugins.push(manifest);
            }
        }
    }
    plugins.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    plugins
}

#[tauri::command]
pub fn list_plugins() -> Vec<PluginManifest> {
    let Some(dir) = plugins_dir() else {
        return Vec::new();
    };
    load_plugins_from_dir(&dir)
}

#[tauri::command]
pub fn invoke_cli_plugin(
    id: String,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let manifest = list_plugins()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("未找到插件：{id}"))?;

    let PluginTransport::Cli { command, args } = manifest.transport else {
        return Err("HTTP 类型插件请直接由前端请求本地接口。".into());
    };

    let mut child = Command::new(&command)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动插件 {command} 失败：{e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        stdin.write_all(&bytes).map_err(|e| e.to_string())?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待插件返回失败：{e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("插件执行失败：{}", stderr.trim()));
    }

    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("插件返回的 JSON 无效：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_http_and_cli_plugin_manifests_from_directory() {
        let dir = std::env::temp_dir().join(format!("canpdf_plugins_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(
            dir.join("can-translate.json"),
            r#"{
              "id": "can-translate",
              "name": "CAN Translate",
              "version": "0.1.0",
              "capabilities": ["selection", "page", "document"],
              "transport": {
                "type": "http",
                "endpoint": "http://127.0.0.1:17890/v1/translate"
              }
            }"#,
        )
        .unwrap();

        std::fs::write(dir.join("broken.json"), "not-json").unwrap();

        let plugins = load_plugins_from_dir(&dir);
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "can-translate");
        assert_eq!(
            plugins[0].transport,
            PluginTransport::Http {
                endpoint: "http://127.0.0.1:17890/v1/translate".into(),
                method: "POST".into(),
            }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
