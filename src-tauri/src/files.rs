use serde::Deserialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request, Response};

pub const OPEN_FILE_EVENT: &str = "cans:open-file";
const MAX_PDF_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Default)]
struct OpenedFileQueueInner {
    frontend_ready: bool,
    pending: VecDeque<String>,
}

#[derive(Default)]
pub struct OpenedFileQueue {
    inner: Mutex<OpenedFileQueueInner>,
}

impl OpenedFileQueue {
    pub fn from_env_args() -> Self {
        let initial: Vec<String> = std::env::args_os()
            .skip(1)
            .filter_map(|arg| extract_existing_pdf_path(Path::new(&arg)))
            .collect();
        Self::from_paths(initial)
    }

    fn from_paths(paths: impl IntoIterator<Item = String>) -> Self {
        let mut pending = VecDeque::new();
        for path in paths {
            if !path.is_empty() && !pending.contains(&path) {
                pending.push_back(path);
            }
        }
        Self {
            inner: Mutex::new(OpenedFileQueueInner {
                frontend_ready: false,
                pending,
            }),
        }
    }

    pub fn enqueue_or_ready(&self, paths: Vec<String>) -> Option<Vec<String>> {
        let mut unique = Vec::new();
        for path in paths {
            if !path.is_empty() && !unique.contains(&path) {
                unique.push(path);
            }
        }
        if unique.is_empty() {
            return None;
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.frontend_ready {
            return Some(unique);
        }
        for path in unique {
            if !guard.pending.contains(&path) {
                guard.pending.push_back(path);
            }
        }
        None
    }

    pub fn mark_ready_and_drain(&self) -> Vec<String> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.frontend_ready = true;
        guard.pending.drain(..).collect()
    }

    pub fn mark_ready_and_pop(&self) -> Option<String> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.frontend_ready = true;
        guard.pending.pop_front()
    }
}

fn extract_existing_pdf_path(path: &Path) -> Option<String> {
    let is_pdf = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    if is_pdf && path.is_file() {
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn handle_opened_urls(app: &tauri::AppHandle, urls: Vec<tauri::Url>) {
    use tauri::{Emitter, Manager};

    let paths: Vec<String> = urls
        .into_iter()
        .filter_map(|url| url.to_file_path().ok())
        .filter_map(|path| extract_existing_pdf_path(&path))
        .collect();
    if paths.is_empty() {
        return;
    }

    let queue = app.state::<OpenedFileQueue>();
    if let Some(dispatch_paths) = queue.enqueue_or_ready(paths) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        let _ = app.emit(OPEN_FILE_EVENT, dispatch_paths);
    }
}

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
pub fn get_launch_file(queue: tauri::State<'_, OpenedFileQueue>) -> Option<String> {
    queue.mark_ready_and_pop()
}

#[tauri::command]
pub fn take_pending_open_files(queue: tauri::State<'_, OpenedFileQueue>) -> Vec<String> {
    queue.mark_ready_and_drain()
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

    #[test]
    fn opened_file_queue_buffers_until_ready_and_dispatches_after() {
        let queue = OpenedFileQueue::from_paths(vec!["/tmp/a.pdf".into(), "/tmp/a.pdf".into()]);
        assert_eq!(
            queue.enqueue_or_ready(vec!["/tmp/b.pdf".into(), "/tmp/a.pdf".into()]),
            None
        );

        let initial = queue.mark_ready_and_drain();
        assert_eq!(
            initial,
            vec!["/tmp/a.pdf".to_string(), "/tmp/b.pdf".to_string()]
        );
        assert!(queue.mark_ready_and_drain().is_empty());

        let live = queue.enqueue_or_ready(vec!["/tmp/c.pdf".into(), "/tmp/c.pdf".into()]);
        assert_eq!(live, Some(vec!["/tmp/c.pdf".to_string()]));
    }
}
