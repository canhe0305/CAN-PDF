use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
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
    /// Capability IDs such as `translate.text` (CAN-HUB docs/series/CAPABILITIES.md).
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Host UI slots the plugin appears in: `selection`, `page`, `document`.
    #[serde(default)]
    pub slots: Vec<String>,
    pub transport: PluginTransport,
}

/// UI slot names that older manifests listed under `capabilities`.
const LEGACY_SLOTS: [&str; 3] = ["selection", "page", "document"];

impl PluginManifest {
    /// Parse a manifest, moving legacy slot names out of `capabilities` into `slots`.
    pub fn parse(raw: &str) -> Result<Self, serde_json::Error> {
        let mut manifest: Self = serde_json::from_str(raw)?;
        let (legacy, capabilities): (Vec<String>, Vec<String>) = manifest
            .capabilities
            .into_iter()
            .partition(|c| LEGACY_SLOTS.contains(&c.as_str()));
        manifest.capabilities = capabilities;
        for slot in legacy {
            if !manifest.slots.contains(&slot) {
                manifest.slots.push(slot);
            }
        }
        Ok(manifest)
    }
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginEntry {
    #[serde(flatten)]
    pub manifest: PluginManifest,
    pub enabled: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PluginState {
    #[serde(default)]
    disabled: HashSet<String>,
}

fn default_method() -> String {
    "POST".into()
}

pub fn plugins_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".can-pdf").join("plugins"))
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

fn read_state(dir: &Path) -> PluginState {
    let Ok(raw) = std::fs::read_to_string(state_path(dir)) else {
        return PluginState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn write_state(dir: &Path, state: &PluginState) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("创建插件目录失败：{e}"))?;
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    std::fs::write(state_path(dir), bytes).map_err(|e| format!("保存插件状态失败：{e}"))
}

fn load_plugins_from_dir(dir: &Path) -> Vec<PluginEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let state = read_state(dir);
    let mut plugins = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.file_name().and_then(|n| n.to_str()) == Some("state.json") {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(manifest) = PluginManifest::parse(&raw) {
            if !manifest.id.trim().is_empty() && !manifest.name.trim().is_empty() {
                let enabled = !state.disabled.contains(&manifest.id);
                plugins.push(PluginEntry { manifest, enabled });
            }
        }
    }
    plugins.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
    });
    plugins
}

fn set_enabled_in_dir(dir: &Path, id: &str, enabled: bool) -> Result<Vec<PluginEntry>, String> {
    let mut state = read_state(dir);
    if enabled {
        state.disabled.remove(id);
    } else {
        state.disabled.insert(id.to_owned());
    }
    write_state(dir, &state)?;
    Ok(load_plugins_from_dir(dir))
}

fn install_raw_in_dir(dir: &Path, raw: &str) -> Result<Vec<PluginEntry>, String> {
    let manifest = PluginManifest::parse(raw).map_err(|e| format!("插件清单格式无效：{e}"))?;
    let id = manifest.id.trim();
    if id.is_empty()
        || manifest.name.trim().is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("插件 id 或名称无效（id 仅允许字母、数字、-、_）。".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("创建插件目录失败：{e}"))?;
    std::fs::write(dir.join(format!("{id}.json")), raw.as_bytes())
        .map_err(|e| format!("写入插件清单失败：{e}"))?;
    Ok(load_plugins_from_dir(dir))
}

fn install_in_dir(dir: &Path, source_path: &Path) -> Result<Vec<PluginEntry>, String> {
    let raw = std::fs::read_to_string(source_path).map_err(|e| format!("读取插件清单失败：{e}"))?;
    install_raw_in_dir(dir, &raw)
}

fn uninstall_in_dir(dir: &Path, id: &str) -> Result<Vec<PluginEntry>, String> {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().and_then(|n| n.to_str()) == Some("state.json")
                || path.extension().and_then(|e| e.to_str()) != Some("json")
            {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(manifest) = PluginManifest::parse(&raw) {
                    if manifest.id == id {
                        std::fs::remove_file(&path).map_err(|e| format!("卸载插件失败：{e}"))?;
                    }
                }
            }
        }
    }
    let mut state = read_state(dir);
    if state.disabled.remove(id) {
        write_state(dir, &state)?;
    }
    Ok(load_plugins_from_dir(dir))
}

#[tauri::command]
pub fn list_plugins() -> Vec<PluginEntry> {
    let Some(dir) = plugins_dir() else {
        return Vec::new();
    };
    load_plugins_from_dir(&dir)
}

#[tauri::command]
pub fn set_plugin_enabled(id: String, enabled: bool) -> Result<Vec<PluginEntry>, String> {
    let dir = plugins_dir().ok_or_else(|| "无法定位用户插件目录。".to_string())?;
    set_enabled_in_dir(&dir, &id, enabled)
}

#[tauri::command]
pub fn install_plugin_manifest(source_path: String) -> Result<Vec<PluginEntry>, String> {
    let dir = plugins_dir().ok_or_else(|| "无法定位用户插件目录。".to_string())?;
    install_in_dir(&dir, Path::new(&source_path))
}

#[tauri::command]
pub fn install_plugin_json(raw_json: String) -> Result<Vec<PluginEntry>, String> {
    let dir = plugins_dir().ok_or_else(|| "无法定位用户插件目录。".to_string())?;
    install_raw_in_dir(&dir, &raw_json)
}

#[tauri::command]
pub fn uninstall_plugin(id: String) -> Result<Vec<PluginEntry>, String> {
    let dir = plugins_dir().ok_or_else(|| "无法定位用户插件目录。".to_string())?;
    uninstall_in_dir(&dir, &id)
}

#[tauri::command]
pub fn invoke_cli_plugin(
    id: String,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let entry = list_plugins()
        .into_iter()
        .find(|p| p.manifest.id == id)
        .ok_or_else(|| format!("未找到插件：{id}"))?;

    if !entry.enabled {
        return Err("该插件当前未启用，请先在插件管理中开启。".into());
    }

    let PluginTransport::Cli { command, args } = entry.manifest.transport else {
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
    fn installs_toggles_and_uninstalls_plugins_like_addons() {
        let base = std::env::temp_dir().join(format!("canpdf_plugins_{}", std::process::id()));
        let dir = base.join("plugins");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let src = base.join("can-translate.json");
        std::fs::write(
            &src,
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

        let plugins = install_in_dir(&dir, &src).unwrap();
        assert_eq!(plugins.len(), 1);
        assert!(plugins[0].enabled);
        // Legacy slot names are read as slots, not capabilities.
        assert!(plugins[0].manifest.capabilities.is_empty());
        assert_eq!(plugins[0].manifest.slots, ["selection", "page", "document"]);

        let plugins = set_enabled_in_dir(&dir, "can-translate", false).unwrap();
        assert!(!plugins[0].enabled);

        let plugins = set_enabled_in_dir(&dir, "can-translate", true).unwrap();
        assert!(plugins[0].enabled);

        let plugins = uninstall_in_dir(&dir, "can-translate").unwrap();
        assert!(plugins.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn new_style_manifest_keeps_capabilities_and_slots() {
        let m = PluginManifest::parse(
            r#"{"id":"t","name":"T","capabilities":["translate.text","page"],"slots":["selection"],
                "transport":{"type":"cli","command":"x"}}"#,
        )
        .unwrap();
        assert_eq!(m.capabilities, ["translate.text"]);
        assert_eq!(m.slots, ["selection", "page"]);
    }
}
