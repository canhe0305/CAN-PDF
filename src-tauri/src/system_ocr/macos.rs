use super::{Line, OcrPageResult, Request, Status};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double};
use std::path::Path;

#[repr(C)]
struct VisionLine {
    text: *mut c_char,
    confidence: c_double,
    x0: c_double,
    y0: c_double,
    x1: c_double,
    y1: c_double,
}

#[repr(C)]
#[derive(Default)]
struct VisionResult {
    lines: *mut VisionLine,
    count: usize,
    error: *mut c_char,
}

impl Default for VisionLine {
    fn default() -> Self {
        Self {
            text: std::ptr::null_mut(),
            confidence: 0.0,
            x0: 0.0,
            y0: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }
}

extern "C" {
    fn canpdf_vision_ocr_rgba(
        rgba: *const u8,
        width: u32,
        height: u32,
        lang: *const c_char,
        out: *mut VisionResult,
    );
    fn canpdf_vision_ocr_pdf_page(
        pdf_path: *const c_char,
        page_1based: u32,
        lang: *const c_char,
        out_w: *mut u32,
        out_h: *mut u32,
        out: *mut VisionResult,
    );
    fn canpdf_vision_free(res: *mut VisionResult);
}

struct ResultGuard(VisionResult);

impl Drop for ResultGuard {
    fn drop(&mut self) {
        unsafe { canpdf_vision_free(&mut self.0) };
    }
}

fn collect_lines(guard: &ResultGuard) -> Result<Vec<Line>, String> {
    if !guard.0.error.is_null() {
        let msg = unsafe { CStr::from_ptr(guard.0.error) }
            .to_string_lossy()
            .into_owned();
        return Err(msg);
    }
    if guard.0.lines.is_null() || guard.0.count == 0 {
        return Ok(Vec::new());
    }
    let slice = unsafe { std::slice::from_raw_parts(guard.0.lines, guard.0.count) };
    let mut out = Vec::with_capacity(slice.len());
    for item in slice {
        let text = if item.text.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(item.text) }
                .to_string_lossy()
                .into_owned()
        };
        if text.is_empty() {
            continue;
        }
        out.push(Line {
            text,
            confidence: Some(item.confidence),
            x0: item.x0,
            y0: item.y0,
            x1: item.x1,
            y1: item.y1,
        });
    }
    Ok(out)
}

fn resolve_lang_label(language: &str) -> &'static str {
    let normalized = language.trim().to_ascii_lowercase();
    if normalized == "eng" || normalized == "en" || normalized.starts_with("en-") {
        "eng"
    } else {
        "chi_sim"
    }
}

pub fn status() -> Result<Status, String> {
    Ok(Status {
        engine: "Apple Vision".into(),
        languages: vec!["eng".into(), "chi_sim".into()],
        max_dimension: 8192,
    })
}

pub fn recognize(request: &Request, pixels: &[u8]) -> Result<Vec<Line>, String> {
    let c_lang = CString::new(request.language.as_str())
        .map_err(|_| "OCR 语言参数无效。".to_string())?;
    let mut guard = ResultGuard(VisionResult::default());
    unsafe {
        canpdf_vision_ocr_rgba(
            pixels.as_ptr(),
            request.width,
            request.height,
            c_lang.as_ptr(),
            &mut guard.0,
        );
    }
    collect_lines(&guard)
}

pub fn ocr_pdf_pages(
    path: &Path,
    pages: &[u32],
    language: &str,
) -> Result<(String, Vec<OcrPageResult>), String> {
    let path_str = path
        .to_str()
        .ok_or_else(|| "PDF 路径包含无效字符。".to_string())?;
    let c_path = CString::new(path_str).map_err(|_| "PDF 路径包含非法空字符。".to_string())?;
    let c_lang = CString::new(language).map_err(|_| "OCR 语言参数无效。".to_string())?;

    let mut results = Vec::with_capacity(pages.len());
    for &page_num in pages {
        let mut width: u32 = 0;
        let mut height: u32 = 0;
        let mut guard = ResultGuard(VisionResult::default());
        unsafe {
            canpdf_vision_ocr_pdf_page(
                c_path.as_ptr(),
                page_num,
                c_lang.as_ptr(),
                &mut width,
                &mut height,
                &mut guard.0,
            );
        }
        let lines = collect_lines(&guard)?;
        let text = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        results.push(OcrPageResult {
            page: page_num,
            width,
            height,
            text,
            lines,
        });
    }

    let resolved = resolve_lang_label(language);
    Ok((format!("Apple Vision ({resolved})"), results))
}
