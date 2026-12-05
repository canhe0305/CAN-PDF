use serde::Serialize;
use std::sync::OnceLock;
use tauri::ipc::Response;

#[derive(Clone, Serialize)]
pub struct SystemFont {
    id: String,
    name: String,
}

static FONT_CACHE: OnceLock<Vec<SystemFont>> = OnceLock::new();

#[cfg(windows)]
fn scan_installed_fonts() -> Vec<SystemFont> {
    use std::{collections::HashSet, path::PathBuf};
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        RegKey,
    };

    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for (hive, user) in [(HKEY_LOCAL_MACHINE, false), (HKEY_CURRENT_USER, true)] {
        let Ok(key) = RegKey::predef(hive)
            .open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")
        else {
            continue;
        };
        for name in key.enum_values().filter_map(Result::ok).map(|item| item.0) {
            let Ok(value) = key.get_value::<String, _>(&name) else {
                continue;
            };
            let file = PathBuf::from(&value);
            let extension = file
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or_default();
            if !extension.eq_ignore_ascii_case("ttf") && !extension.eq_ignore_ascii_case("otf") {
                continue;
            }
            let path = if file.is_absolute() {
                file
            } else if user {
                let Some(local) = std::env::var_os("LOCALAPPDATA") else {
                    continue;
                };
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts")
                    .join(file)
            } else {
                let Some(windir) = std::env::var_os("WINDIR") else {
                    continue;
                };
                PathBuf::from(windir).join("Fonts").join(file)
            };
            let Ok(path) = path.canonicalize() else {
                continue;
            };
            let id = path.to_string_lossy().into_owned();
            if !seen.insert(id.to_lowercase()) {
                continue;
            }
            let display = name
                .trim_end_matches(" (TrueType)")
                .trim_end_matches(" (OpenType)")
                .to_owned();
            found.push(SystemFont { id, name: display });
        }
    }
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    found
}

#[cfg(target_os = "macos")]
fn scan_installed_fonts() -> Vec<SystemFont> {
    use std::{
        collections::HashSet,
        fs,
        path::{Path, PathBuf},
    };

    fn walk(dir: &Path, seen: &mut HashSet<String>, out: &mut Vec<SystemFont>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, seen, out);
                continue;
            }
            let extension = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or_default();
            if !extension.eq_ignore_ascii_case("ttf") && !extension.eq_ignore_ascii_case("otf") {
                continue;
            }
            let Ok(canon) = path.canonicalize() else {
                continue;
            };
            let id = canon.to_string_lossy().into_owned();
            if !seen.insert(id.to_lowercase()) {
                continue;
            }
            let display = canon
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Font")
                .replace(['_', '-'], " ");
            out.push(SystemFont { id, name: display });
        }
    }

    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/Library/Fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Library").join("Fonts"));
    }

    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        walk(&dir, &mut seen, &mut found);
    }
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    found
}

#[cfg(not(any(windows, target_os = "macos")))]
fn scan_installed_fonts() -> Vec<SystemFont> {
    Vec::new()
}

fn installed_fonts() -> &'static [SystemFont] {
    FONT_CACHE.get_or_init(scan_installed_fonts).as_slice()
}

#[tauri::command]
pub fn list_system_fonts() -> Vec<SystemFont> {
    installed_fonts().to_vec()
}

pub fn read_system_font_bytes(id: &str) -> Result<Vec<u8>, String> {
    if !installed_fonts().iter().any(|font| font.id == id) {
        return Err("请选择已安装的本机字体。".into());
    }
    let metadata = std::fs::metadata(id).map_err(|error| error.to_string())?;
    if metadata.len() > 64 * 1024 * 1024 {
        return Err("该字体文件过大，无法嵌入 PDF。".into());
    }
    std::fs::read(id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn read_system_font(id: String) -> Result<Response, String> {
    let bytes = read_system_font_bytes(&id)?;
    Ok(Response::new(bytes))
}
