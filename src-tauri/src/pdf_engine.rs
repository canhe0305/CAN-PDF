use memmap2::Mmap;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use tauri::http::{header, Response as HttpResponse, StatusCode};
use tauri::ipc::Response;
use tauri::State;

#[derive(Default)]
pub struct PdfStore {
    next_id: AtomicU64,
    docs: RwLock<HashMap<String, Arc<Mmap>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MmapPdfInfo {
    pub doc_id: String,
    pub file_name: String,
    pub byte_length: usize,
    pub url: String,
}

impl PdfStore {
    pub fn open_path(&self, raw_path: &str) -> Result<MmapPdfInfo, String> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err("文件路径不能为空。".into());
        }
        let path = PathBuf::from(trimmed);
        let is_pdf = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
        if !is_pdf {
            return Err("仅支持打开 PDF 文件。".into());
        }
        let file = File::open(&path).map_err(|e| format!("无法打开文件：{e}"))?;
        // Safety: The file is opened read-only and stays immutable while mapped;
        // atomic saves write to a separate temp file and rename.
        let mmap = unsafe { Mmap::map(&file) }.map_err(|e| format!("内存映射失败：{e}"))?;
        if mmap.len() < 5 || !mmap.starts_with(b"%PDF-") {
            return Err("无效的 PDF 文件。".into());
        }
        let byte_length = mmap.len();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf")
            .to_owned();
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let doc_id = format!("doc-{id}");
        self.docs
            .write()
            .map_err(|_| "PDF 缓存锁已损坏。".to_string())?
            .insert(doc_id.clone(), Arc::new(mmap));
        Ok(MmapPdfInfo {
            url: format!("canpdf://localhost/pdf/{doc_id}"),
            doc_id,
            file_name,
            byte_length,
        })
    }

    pub fn get(&self, doc_id: &str) -> Option<Arc<Mmap>> {
        self.docs.read().ok()?.get(doc_id).cloned()
    }

    pub fn close(&self, doc_id: &str) -> bool {
        self.docs
            .write()
            .ok()
            .and_then(|mut map| map.remove(doc_id))
            .is_some()
    }
}

#[tauri::command]
pub fn open_mmap_pdf(path: String, state: State<'_, PdfStore>) -> Result<MmapPdfInfo, String> {
    state.open_path(&path)
}

#[tauri::command]
pub fn close_mmap_pdf(doc_id: String, state: State<'_, PdfStore>) -> bool {
    state.close(&doc_id)
}

#[tauri::command]
pub fn read_mmap_range(
    doc_id: String,
    offset: usize,
    length: usize,
    state: State<'_, PdfStore>,
) -> Result<Response, String> {
    let mmap = state.get(&doc_id).ok_or("未找到已映射的 PDF 文档。")?;
    if offset >= mmap.len() {
        return Ok(Response::new(Vec::new()));
    }
    let end = offset.saturating_add(length).min(mmap.len());
    Ok(Response::new(mmap[offset..end].to_vec()))
}

fn parse_range(header_val: &str, total: usize) -> Option<(usize, usize)> {
    let spec = header_val.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_str, end_str) = first.split_once('-')?;
    if total == 0 {
        return None;
    }
    if start_str.is_empty() {
        let suffix: usize = end_str.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: usize = start_str.parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_str.is_empty() {
        total - 1
    } else {
        end_str.parse::<usize>().ok()?.min(total - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn empty_response(status: StatusCode) -> HttpResponse<Vec<u8>> {
    HttpResponse::builder()
        .status(status)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .unwrap_or_else(|_| HttpResponse::new(Vec::new()))
}

pub fn handle_protocol_request(
    store: &PdfStore,
    uri_path: &str,
    range_header: Option<&str>,
) -> HttpResponse<Vec<u8>> {
    let trimmed = uri_path.trim_start_matches('/');
    let Some(doc_id) = trimmed.strip_prefix("pdf/") else {
        return empty_response(StatusCode::NOT_FOUND);
    };
    let doc_id = doc_id.split('/').next().unwrap_or("");
    let Some(mmap) = store.get(doc_id) else {
        return empty_response(StatusCode::NOT_FOUND);
    };
    let total = mmap.len();
    if let Some(raw_range) = range_header {
        let Some((start, end)) = parse_range(raw_range, total) else {
            return HttpResponse::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                .body(Vec::new())
                .unwrap_or_else(|_| HttpResponse::new(Vec::new()));
        };
        let slice = mmap[start..=end].to_vec();
        return HttpResponse::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, "application/pdf")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(slice)
            .unwrap_or_else(|_| HttpResponse::new(Vec::new()));
    }
    HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(mmap.to_vec())
        .unwrap_or_else(|_| HttpResponse::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmap_store_opens_serves_ranges_and_closes() {
        let dir = std::env::temp_dir().join(format!("cans_mmap_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("sample.pdf");
        let content = b"%PDF-1.7\n0123456789ABCDEF";
        std::fs::write(&file_path, content).unwrap();

        let store = PdfStore::default();
        let info = store.open_path(file_path.to_str().unwrap()).unwrap();
        assert_eq!(info.byte_length, content.len());
        assert_eq!(info.file_name, "sample.pdf");

        let full = handle_protocol_request(&store, &format!("/pdf/{}", info.doc_id), None);
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.body(), content);

        let partial = handle_protocol_request(
            &store,
            &format!("/pdf/{}", info.doc_id),
            Some("bytes=0-8"),
        );
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(partial.body(), b"%PDF-1.7\n");

        let invalid = handle_protocol_request(
            &store,
            &format!("/pdf/{}", info.doc_id),
            Some("bytes=9999-10000"),
        );
        assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);

        assert!(store.close(&info.doc_id));
        let missing = handle_protocol_request(&store, &format!("/pdf/{}", info.doc_id), None);
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
