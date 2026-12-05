use super::{Line, OcrPageResult, Request, Status};
use std::path::Path;
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Globalization::Language,
    Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

struct Apartment;
impl Apartment {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

fn error(e: windows::core::Error) -> String {
    format!("Windows OCR 不可用：{e}")
}

fn languages() -> windows::core::Result<Vec<(String, Language)>> {
    let mut result = Vec::new();
    for language in OcrEngine::AvailableRecognizerLanguages()? {
        let tag = language.LanguageTag()?.to_string().to_lowercase();
        let code = if tag.starts_with("en-") || tag == "en" {
            "eng"
        } else if tag.starts_with("zh-hans") || tag == "zh-cn" {
            "chi_sim"
        } else {
            continue;
        };
        if OcrEngine::TryCreateFromLanguage(&language).is_ok() {
            result.push((code.into(), language));
        }
    }
    Ok(result)
}

pub fn status() -> Result<Status, String> {
    let _apartment = Apartment::new().map_err(error)?;
    let mut codes: Vec<String> = languages()
        .map_err(error)?
        .into_iter()
        .map(|(code, _)| code)
        .collect();
    codes.sort();
    codes.dedup();
    Ok(Status {
        engine: "Windows OCR".into(),
        languages: codes,
        max_dimension: OcrEngine::MaxImageDimension().map_err(error)?.min(8192),
    })
}

pub fn recognize(request: &Request, pixels: &[u8]) -> Result<Vec<Line>, String> {
    let _apartment = Apartment::new().map_err(error)?;
    (|| -> windows::core::Result<Vec<Line>> {
        let available = languages()?;
        let code = if request.language == "eng" {
            "eng"
        } else {
            "chi_sim"
        };
        let language = available
            .into_iter()
            .find(|(c, _)| c == code)
            .map(|(_, l)| l)
            .ok_or_else(|| {
                windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    "所需系统识别语言未安装",
                )
            })?;
        let engine = OcrEngine::TryCreateFromLanguage(&language)?;
        let writer = DataWriter::new()?;
        let mut bgra = pixels.to_vec();
        for pixel in bgra.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        writer.WriteBytes(&bgra)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            request.width as i32,
            request.height as i32,
        )?;
        let recognized = engine.RecognizeAsync(&bitmap)?.join();
        let _ = bitmap.Close();
        let _ = writer.Close();
        let result = recognized?;
        collect_ocr_lines(&result)
    })()
    .map_err(error)
}

fn collect_ocr_lines(result: &windows::Media::Ocr::OcrResult) -> windows::core::Result<Vec<Line>> {
    let mut output = Vec::new();
    for line in result.Lines()? {
        let mut x0 = f64::INFINITY;
        let mut y0 = f64::INFINITY;
        let mut x1: f64 = 0.0;
        let mut y1: f64 = 0.0;
        for word in line.Words()? {
            let b = word.BoundingRect()?;
            x0 = x0.min(b.X as f64);
            y0 = y0.min(b.Y as f64);
            x1 = x1.max((b.X + b.Width) as f64);
            y1 = y1.max((b.Y + b.Height) as f64);
        }
        if x0.is_finite() {
            output.push(Line {
                text: line.Text()?.to_string(),
                confidence: None,
                x0,
                y0,
                x1,
                y1,
            });
        }
    }
    Ok(output)
}

fn resolve_ocr_language(
    available: Vec<(String, Language)>,
    requested: &str,
) -> windows::core::Result<(String, Language)> {
    let normalized = requested.trim().to_ascii_lowercase();
    let wants_eng_only = normalized == "eng" || normalized == "en" || normalized.starts_with("en-");
    let preferred = if wants_eng_only {
        vec!["eng"]
    } else {
        vec!["chi_sim", "eng"]
    };
    for code in preferred {
        if let Some(found) = available.iter().find(|(c, _)| c == code) {
            return Ok(found.clone());
        }
    }
    Err(windows::core::Error::new(
        windows::core::HRESULT(0x80004005u32 as i32),
        "所需系统识别语言未安装",
    ))
}

pub fn ocr_pdf_pages(
    path: &Path,
    pages: &[u32],
    language: &str,
) -> Result<(String, Vec<OcrPageResult>), String> {
    let pdf_bytes = std::fs::read(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let _apartment = Apartment::new().map_err(error)?;
    (|| -> windows::core::Result<(String, Vec<OcrPageResult>)> {
        let available = languages()?;
        let (resolved_code, lang) = resolve_ocr_language(available, language)?;
        let engine = OcrEngine::TryCreateFromLanguage(&lang)?;

        let pdf_stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&pdf_stream)?;
        writer.WriteBytes(&pdf_bytes)?;
        writer.StoreAsync()?.join()?;
        let _ = writer.DetachStream()?;
        let _ = writer.Close();
        pdf_stream.Seek(0)?;

        let pdf_doc = PdfDocument::LoadFromStreamAsync(&pdf_stream)?.join()?;
        let page_count = pdf_doc.PageCount()?;
        let mut results = Vec::with_capacity(pages.len());

        for &page_num in pages {
            if page_num == 0 || page_num > page_count {
                return Err(windows::core::Error::new(
                    windows::core::HRESULT(0x80070057u32 as i32),
                    format!("页码 {page_num} 超出范围 (1..={page_count})"),
                ));
            }
            let page = pdf_doc.GetPage(page_num - 1)?;
            let size = page.Size()?;
            let raw_w = (size.Width as f64 * 2.0).max(1.0);
            let raw_h = (size.Height as f64 * 2.0).max(1.0);
            let scale = (2400.0 / raw_w.max(raw_h)).min(1.0);
            let dest_w = (raw_w * scale).round().max(1.0) as u32;
            let dest_h = (raw_h * scale).round().max(1.0) as u32;

            let opts = PdfPageRenderOptions::new()?;
            opts.SetDestinationWidth(dest_w)?;
            opts.SetDestinationHeight(dest_h)?;

            let img_stream = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&img_stream, &opts)?
                .join()?;
            img_stream.Seek(0)?;

            let decoder = BitmapDecoder::CreateAsync(&img_stream)?.join()?;
            let raw_bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
            let bitmap = if raw_bitmap.BitmapPixelFormat()? == BitmapPixelFormat::Bgra8 {
                raw_bitmap
            } else {
                let converted = SoftwareBitmap::Convert(&raw_bitmap, BitmapPixelFormat::Bgra8)?;
                let _ = raw_bitmap.Close();
                converted
            };

            let recognized = engine.RecognizeAsync(&bitmap)?.join()?;
            let lines = collect_ocr_lines(&recognized)?;
            let text = lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");

            let _ = bitmap.Close();
            let _ = img_stream.Close();
            let _ = page.Close();

            results.push(OcrPageResult {
                page: page_num,
                width: dest_w,
                height: dest_h,
                text,
                lines,
            });
        }

        let _ = pdf_stream.Close();
        Ok((format!("Windows OCR ({resolved_code})"), results))
    })()
    .map_err(error)
}
