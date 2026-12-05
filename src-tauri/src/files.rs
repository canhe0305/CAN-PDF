use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::ipc::{InvokeBody, Request, Response};

const MAX_PDF_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
struct WritePdfMeta {
    path: String,
}

fn validate_pdf_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("文件路径不能为空。".into());
    }
    let path = PathBuf::from(trimmed);
    let is_pdf = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return Err("仅支持读写 PDF 文件。".into());
    }
    Ok(path)
}

pub(crate) fn atomic_write_pdf(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 5 || !bytes.starts_with(b"%PDF-") {
        return Err("写入失败：无效的 PDF 数据。".into());
    }
    let parent = target.parent().ok_or("无法确定目标目录。")?;
    if !parent.as_os_str().is_empty() && !parent.exists() {
        return Err("目标目录不存在。".into());
    }
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("无效的目标文件名。")?;
    let tmp_name = format!("{file_name}.cans-tmp.{}", std::process::id());
    let tmp_path = parent.join(tmp_name);

    if let Err(err) = std::fs::write(&tmp_path, bytes) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("写入临时文件失败：{err}"));
    }
    if let Err(err) = std::fs::rename(&tmp_path, target) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("替换原文件失败：{err}"));
    }
    Ok(())
}

#[tauri::command]
pub fn read_local_pdf(path: String) -> Result<Response, String> {
    let target = validate_pdf_path(&path)?;
    let metadata = std::fs::metadata(&target).map_err(|e| format!("无法访问文件：{e}"))?;
    if !metadata.is_file() {
        return Err("目标路径不是有效文件。".into());
    }
    if metadata.len() > MAX_PDF_BYTES {
        return Err("文件超过 512 MB 上限，无法直接加载。".into());
    }
    let bytes = std::fs::read(&target).map_err(|e| format!("读取文件失败：{e}"))?;
    Ok(Response::new(bytes))
}

#[tauri::command]
pub fn write_local_pdf(request: Request<'_>) -> Result<(), String> {
    let packet = match request.body() {
        InvokeBody::Raw(bytes) => bytes.as_slice(),
        InvokeBody::Json(_) => return Err("请使用二进制协议写入 PDF。".into()),
    };
    let (pdf_bytes, meta) = crate::binary::unpack::<WritePdfMeta>(packet)?;
    let target = validate_pdf_path(&meta.path)?;
    atomic_write_pdf(&target, &pdf_bytes)
}

#[tauri::command]
pub fn get_launch_file() -> Option<String> {
    for arg in std::env::args_os().skip(1) {
        let path = PathBuf::from(&arg);
        let is_pdf = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
        if is_pdf && path.is_file() {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_pdf_paths() {
        assert!(validate_pdf_path("").is_err());
        assert!(validate_pdf_path("notes.txt").is_err());
        assert!(validate_pdf_path("C:\\docs\\report.PDF").is_ok());
    }

    #[test]
    fn atomic_write_replaces_existing_pdf_without_leftover_temp_file() {
        let dir = std::env::temp_dir().join(format!("cans_pdf_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("sample.pdf");
        std::fs::write(&target, b"%PDF-1.4\nold").unwrap();

        let payload = b"%PDF-1.7\nupdated-content";
        atomic_write_pdf(&target, payload).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), payload);
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert_eq!(entries.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_rejects_invalid_pdf_header() {
        let dir = std::env::temp_dir().join(format!("cans_pdf_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("bad.pdf");
        assert!(atomic_write_pdf(&target, b"NOT_A_PDF").is_err());
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
