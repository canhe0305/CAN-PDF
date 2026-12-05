use lopdf::{dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub page: u32,
    pub width_pt: Option<f64>,
    pub height_pt: Option<f64>,
    pub rotation: i64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PdfMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PdfInfo {
    pub path: String,
    pub file_size_bytes: u64,
    pub version: String,
    pub page_count: u32,
    pub encrypted: bool,
    pub has_extractable_text: bool,
    pub metadata: PdfMetadata,
    pub pages: Vec<PageInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PageText {
    pub page: u32,
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExtractTextResult {
    pub path: String,
    pub page_count: u32,
    pub pages: Vec<PageText>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub path: String,
    pub engine: String,
    pub language: String,
    pub page_count: u32,
    pub pages: Vec<crate::system_ocr::OcrPageResult>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MutationResult {
    pub output_path: String,
    pub page_count: u32,
    pub file_size_bytes: u64,
}

pub fn parse_page_spec(spec: &str, total_pages: u32) -> Result<Vec<u32>, String> {
    if total_pages == 0 {
        return Err("PDF 文档没有任何页面。".into());
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("页码范围不能为空。".into());
    }

    let mut pages = Vec::new();
    for raw_part in trimmed.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            return Err(format!("无效的页码范围格式：{spec}"));
        }
        if let Some((start_s, end_s)) = part.split_once('-') {
            let start: u32 = start_s
                .trim()
                .parse()
                .map_err(|_| format!("无效的起始页码：{start_s}"))?;
            let end: u32 = end_s
                .trim()
                .parse()
                .map_err(|_| format!("无效的结束页码：{end_s}"))?;
            if start == 0 || end == 0 || start > total_pages || end > total_pages {
                return Err(format!("页码 {part} 超出范围 (1..={total_pages})。"));
            }
            if start <= end {
                pages.extend(start..=end);
            } else {
                pages.extend((end..=start).rev());
            }
        } else {
            let page: u32 = part
                .parse()
                .map_err(|_| format!("无效的页码：{part}"))?;
            if page == 0 || page > total_pages {
                return Err(format!("页码 {page} 超出范围 (1..={total_pages})。"));
            }
            pages.push(page);
        }
    }

    if pages.is_empty() {
        return Err("未解析到任何有效页码。".into());
    }
    Ok(pages)
}

fn resolve_pages_or_all(spec: Option<&str>, total_pages: u32) -> Result<Vec<u32>, String> {
    match spec.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => parse_page_spec(raw, total_pages),
        None => {
            if total_pages == 0 {
                Err("PDF 文档没有任何页面。".into())
            } else {
                Ok((1..=total_pages).collect())
            }
        }
    }
}

fn load_pdf(path: &Path) -> Result<(Document, u64), String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("无法访问 PDF 文件 {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("目标路径不是有效文件：{}", path.display()));
    }
    let doc = Document::load(path)
        .map_err(|e| format!("无法解析 PDF 文件 {}: {e}", path.display()))?;
    Ok((doc, meta.len()))
}

fn write_output_pdf(doc: &mut Document, output: &Path, overwrite: bool) -> Result<u64, String> {
    if output.exists() && !overwrite {
        return Err(format!(
            "输出文件已存在：{}。请指定新路径或传入 --overwrite。",
            output.display()
        ));
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| format!("序列化 PDF 失败：{e}"))?;
    crate::files::atomic_write_pdf(output, &bytes)?;
    Ok(bytes.len() as u64)
}

fn object_as_f64(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(v) => Some(*v as f64),
        Object::Real(v) => Some(*v as f64),
        _ => None,
    }
}

fn resolve_inheritable_attr<'a>(
    doc: &'a Document,
    page_id: ObjectId,
    key: &[u8],
) -> Option<&'a Object> {
    let mut current_id = Some(page_id);
    let mut depth = 0;
    while let Some(id) = current_id {
        if depth > 32 {
            break;
        }
        depth += 1;
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(val) = dict.get(key) {
            return Some(match val {
                Object::Reference(ref_id) => doc.get_object(*ref_id).unwrap_or(val),
                _ => val,
            });
        }
        current_id = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn resolve_inheritable_attr_cloned(
    doc: &Document,
    page_id: ObjectId,
    key: &[u8],
) -> Option<Object> {
    let mut current_id = Some(page_id);
    let mut depth = 0;
    while let Some(id) = current_id {
        if depth > 32 {
            break;
        }
        depth += 1;
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(val) = dict.get(key) {
            return Some(val.clone());
        }
        current_id = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn page_dimensions(doc: &Document, page_id: ObjectId) -> (Option<f64>, Option<f64>, i64) {
    let box_obj = resolve_inheritable_attr(doc, page_id, b"CropBox")
        .or_else(|| resolve_inheritable_attr(doc, page_id, b"MediaBox"));
    let (width_pt, height_pt) = match box_obj.and_then(|o| o.as_array().ok()) {
        Some(arr) if arr.len() == 4 => {
            let vals: Option<Vec<f64>> = arr.iter().map(object_as_f64).collect();
            match vals {
                Some(v) => (Some((v[2] - v[0]).abs()), Some((v[3] - v[1]).abs())),
                None => (None, None),
            }
        }
        _ => (None, None),
    };
    let rotation = resolve_inheritable_attr(doc, page_id, b"Rotate")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0)
        .rem_euclid(360);
    (width_pt, height_pt, rotation)
}

fn read_info_string(doc: &Document, info_dict: &lopdf::Dictionary, key: &[u8]) -> Option<String> {
    let raw = info_dict.get(key).ok()?;
    let resolved = match raw {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    let bytes = match resolved {
        Object::String(b, _) => b,
        _ => return None,
    };
    let decoded = lopdf::decode_text_string(resolved).ok().or_else(|| {
        if bytes.starts_with(&[0xFE, 0xFF]) {
            let units: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            Some(String::from_utf16_lossy(&units))
        } else {
            Some(String::from_utf8_lossy(bytes).into_owned())
        }
    })?;
    let trimmed = decoded.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn read_metadata(doc: &Document) -> PdfMetadata {
    let info_dict = doc
        .trailer
        .get(b"Info")
        .and_then(Object::as_reference)
        .and_then(|id| doc.get_dictionary(id))
        .ok();
    let Some(dict) = info_dict else {
        return PdfMetadata {
            title: None,
            author: None,
            subject: None,
            creator: None,
            producer: None,
        };
    };
    PdfMetadata {
        title: read_info_string(doc, dict, b"Title"),
        author: read_info_string(doc, dict, b"Author"),
        subject: read_info_string(doc, dict, b"Subject"),
        creator: read_info_string(doc, dict, b"Creator"),
        producer: read_info_string(doc, dict, b"Producer"),
    }
}

pub fn pdf_info(path: &Path) -> Result<PdfInfo, String> {
    let (doc, file_size_bytes) = load_pdf(path)?;
    let pages_map = doc.get_pages();
    let page_count = pages_map.len() as u32;
    let encrypted = doc.is_encrypted();

    let mut pages = Vec::with_capacity(pages_map.len());
    for (&page_num, &page_id) in &pages_map {
        let (width_pt, height_pt, rotation) = page_dimensions(&doc, page_id);
        pages.push(PageInfo {
            page: page_num,
            width_pt,
            height_pt,
            rotation,
        });
    }

    let sample_pages: Vec<u32> = pages_map.keys().copied().take(3).collect();
    let has_extractable_text = if !encrypted && !sample_pages.is_empty() {
        doc.extract_text(&sample_pages)
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false)
    } else {
        false
    };

    Ok(PdfInfo {
        path: path.display().to_string(),
        file_size_bytes,
        version: doc.version.clone(),
        page_count,
        encrypted,
        has_extractable_text,
        metadata: read_metadata(&doc),
        pages,
    })
}

pub fn pdf_extract_text(path: &Path, pages_spec: Option<&str>) -> Result<ExtractTextResult, String> {
    let (doc, _) = load_pdf(path)?;
    if doc.is_encrypted() {
        return Err("PDF 已加密，无法提取文本。".into());
    }
    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;
    let selected = resolve_pages_or_all(pages_spec, total_pages)?;

    let mut pages = Vec::with_capacity(selected.len());
    for page_num in selected {
        let raw = doc
            .extract_text(&[page_num])
            .map_err(|e| format!("提取第 {page_num} 页文本失败：{e}"))?;
        pages.push(PageText {
            page: page_num,
            text: raw.trim_end().to_string(),
        });
    }

    Ok(ExtractTextResult {
        path: path.display().to_string(),
        page_count: total_pages,
        pages,
    })
}

pub fn pdf_ocr(
    path: &Path,
    pages_spec: Option<&str>,
    language: &str,
) -> Result<OcrResult, String> {
    let (doc, _) = load_pdf(path)?;
    if doc.is_encrypted() {
        return Err("PDF 已加密，无法执行 OCR。".into());
    }
    let total_pages = doc.get_pages().len() as u32;
    let selected = resolve_pages_or_all(pages_spec, total_pages)?;
    let (engine, pages) = crate::system_ocr::ocr_pdf_pages(path, &selected, language)?;

    Ok(OcrResult {
        path: path.display().to_string(),
        engine,
        language: language.to_string(),
        page_count: total_pages,
        pages,
    })
}

fn materialize_inherited_page_attrs(doc: &mut Document, page_ids: &[ObjectId]) {
    let keys: [&[u8]; 4] = [b"MediaBox", b"CropBox", b"Resources", b"Rotate"];
    for &page_id in page_ids {
        let mut additions = Vec::new();
        for key in keys {
            let has_own = doc
                .get_dictionary(page_id)
                .map(|d| d.has(key))
                .unwrap_or(false);
            if !has_own {
                if let Some(val) = resolve_inheritable_attr_cloned(doc, page_id, key) {
                    additions.push((key, val));
                }
            }
        }
        if let Ok(dict) = doc.get_dictionary_mut(page_id) {
            for (key, val) in additions {
                dict.set(key, val);
            }
        }
    }
}

fn build_pdf_from_page_selections(
    mut sources: Vec<(Document, Vec<u32>)>,
) -> Result<Document, String> {
    if sources.is_empty() {
        return Err("至少需要一个源 PDF 文档。".into());
    }

    let mut merged = Document::with_version("1.5");
    let mut merged_kids: Vec<Object> = Vec::new();
    let mut seen_page_ids: BTreeSet<ObjectId> = BTreeSet::new();

    for (src_doc, selected_pages) in &mut sources {
        if src_doc.is_encrypted() {
            return Err("不支持处理加密的 PDF 文档。".into());
        }
        let page_map = src_doc.get_pages();
        let total = page_map.len() as u32;
        if total == 0 || selected_pages.is_empty() {
            return Err("源 PDF 不包含任何页面。".into());
        }

        let mut keep_set = BTreeSet::new();
        let mut unique_selected_ids = Vec::new();
        for &p in selected_pages.iter() {
            let id = page_map
                .get(&p)
                .copied()
                .ok_or_else(|| format!("页码 {p} 超出范围 (1..={total})。"))?;
            if keep_set.insert(p) {
                unique_selected_ids.push(id);
            }
        }

        materialize_inherited_page_attrs(src_doc, &unique_selected_ids);

        let delete_nums: Vec<u32> = page_map
            .keys()
            .copied()
            .filter(|p| !keep_set.contains(p))
            .collect();
        if !delete_nums.is_empty() {
            src_doc.delete_pages(&delete_nums);
        }
        src_doc.prune_objects();
        src_doc.renumber_objects_with(merged.max_id + 1);
        merged.max_id = src_doc.max_id;

        let post_pages = src_doc.get_pages();
        if post_pages.len() != keep_set.len() {
            return Err("合并或拆分页面时页数映射不一致。".into());
        }
        let orig_to_new: BTreeMap<u32, ObjectId> = keep_set
            .iter()
            .copied()
            .zip(post_pages.into_values())
            .collect();

        for (id, obj) in std::mem::take(&mut src_doc.objects) {
            merged.objects.insert(id, obj);
        }

        for &orig_p in selected_pages.iter() {
            let new_id = *orig_to_new
                .get(&orig_p)
                .ok_or("合并或拆分页面时找不到重编号后的页面对象。")?;
            if seen_page_ids.insert(new_id) {
                merged_kids.push(Object::Reference(new_id));
            } else {
                let cloned_dict = merged
                    .get_dictionary(new_id)
                    .map_err(|e| format!("复制重复页面失败：{e}"))?
                    .clone();
                let dup_id = merged.add_object(Object::Dictionary(cloned_dict));
                merged_kids.push(Object::Reference(dup_id));
            }
        }
    }

    let pages_count = merged_kids.len() as i64;
    let pages_id = merged.new_object_id();

    for kid in &merged_kids {
        if let Ok(page_id) = kid.as_reference() {
            if let Ok(dict) = merged.get_dictionary_mut(page_id) {
                dict.set("Parent", pages_id);
            }
        }
    }

    let pages_dict = dictionary! {
        "Type" => "Pages",
        "Count" => pages_count,
        "Kids" => merged_kids,
    };
    merged.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = merged.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    merged.trailer.set("Root", catalog_id);
    merged.prune_objects();
    merged.compress();

    Ok(merged)
}

pub fn pdf_merge(
    inputs: &[PathBuf],
    output: &Path,
    overwrite: bool,
) -> Result<MutationResult, String> {
    if inputs.len() < 2 {
        return Err("合并至少需要 2 个输入 PDF 文件。".into());
    }
    let mut sources = Vec::with_capacity(inputs.len());
    for path in inputs {
        let (doc, _) = load_pdf(path)?;
        let total = doc.get_pages().len() as u32;
        if total == 0 {
            return Err(format!("输入 PDF 没有页面：{}", path.display()));
        }
        sources.push((doc, (1..=total).collect()));
    }
    let mut merged = build_pdf_from_page_selections(sources)?;
    let page_count = merged.get_pages().len() as u32;
    let file_size_bytes = write_output_pdf(&mut merged, output, overwrite)?;
    Ok(MutationResult {
        output_path: output.display().to_string(),
        page_count,
        file_size_bytes,
    })
}

pub fn pdf_split(
    input: &Path,
    pages_spec: &str,
    output: &Path,
    overwrite: bool,
) -> Result<MutationResult, String> {
    let (doc, _) = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    let selected = parse_page_spec(pages_spec, total)?;
    let mut out_doc = build_pdf_from_page_selections(vec![(doc, selected)])?;
    let page_count = out_doc.get_pages().len() as u32;
    let file_size_bytes = write_output_pdf(&mut out_doc, output, overwrite)?;
    Ok(MutationResult {
        output_path: output.display().to_string(),
        page_count,
        file_size_bytes,
    })
}

pub fn pdf_rotate(
    input: &Path,
    pages_spec: Option<&str>,
    angle: i32,
    output: &Path,
    overwrite: bool,
) -> Result<MutationResult, String> {
    if angle.rem_euclid(90) != 0 {
        return Err(format!("旋转角度必须是 90 的倍数，收到：{angle}"));
    }
    let (mut doc, _) = load_pdf(input)?;
    if doc.is_encrypted() {
        return Err("不支持旋转加密的 PDF 文档。".into());
    }
    let pages_map = doc.get_pages();
    let total = pages_map.len() as u32;
    let selected = resolve_pages_or_all(pages_spec, total)?;

    for page_num in selected {
        let page_id = pages_map[&page_num];
        let current = resolve_inheritable_attr(&doc, page_id, b"Rotate")
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        let next = (current + i64::from(angle)).rem_euclid(360);
        let dict = doc
            .get_dictionary_mut(page_id)
            .map_err(|e| format!("更新第 {page_num} 页旋转角度失败：{e}"))?;
        dict.set("Rotate", next);
    }

    let file_size_bytes = write_output_pdf(&mut doc, output, overwrite)?;
    Ok(MutationResult {
        output_path: output.display().to_string(),
        page_count: total,
        file_size_bytes,
    })
}

pub fn pdf_delete_pages(
    input: &Path,
    pages_spec: &str,
    output: &Path,
    overwrite: bool,
) -> Result<MutationResult, String> {
    let (mut doc, _) = load_pdf(input)?;
    if doc.is_encrypted() {
        return Err("不支持编辑加密的 PDF 文档。".into());
    }
    let total = doc.get_pages().len() as u32;
    let unique_targets: Vec<u32> = parse_page_spec(pages_spec, total)?
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique_targets.len() as u32 >= total {
        return Err("不能删除全部页面，PDF 至少需保留 1 页。".into());
    }
    doc.delete_pages(&unique_targets);
    doc.prune_objects();
    let remaining = doc.get_pages().len() as u32;
    let file_size_bytes = write_output_pdf(&mut doc, output, overwrite)?;
    Ok(MutationResult {
        output_path: output.display().to_string(),
        page_count: remaining,
        file_size_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::Stream;

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("canpdf_ops_{label}_{}_{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_sample_pdf(path: &Path, texts: &[&str]) {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! {
                "F1" => font_id,
            },
        });

        let mut kids = Vec::with_capacity(texts.len());
        for text in texts {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 18.into()]),
                    Operation::new("Td", vec![72.into(), 720.into()]),
                    Operation::new("Tj", vec![Object::string_literal(*text)]),
                    Operation::new("ET", vec![]),
                ],
            };
            let content_id = doc.add_object(Stream::new(
                dictionary! {},
                content.encode().unwrap(),
            ));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Resources" => resources_id,
                "Contents" => content_id,
            });
            kids.push(page_id.into());
        }

        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => texts.len() as i64,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let info_id = doc.add_object(dictionary! {
            "Title" => Object::string_literal("Sample Document"),
            "Author" => Object::string_literal("CAN PDF"),
        });
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc.trailer.set("Info", info_id);
        doc.compress();
        doc.save(path).unwrap();
    }

    #[test]
    fn parses_page_ranges_and_rejects_invalid_inputs() {
        assert_eq!(parse_page_spec("1-3, 5, 4-3", 6).unwrap(), vec![1, 2, 3, 5, 4, 3]);
        assert!(parse_page_spec("", 5).is_err());
        assert!(parse_page_spec("0", 5).is_err());
        assert!(parse_page_spec("1-6", 5).is_err());
        assert!(parse_page_spec("abc", 5).is_err());
    }

    #[test]
    fn info_text_rotate_split_merge_and_delete_work_end_to_end() {
        let dir = make_temp_dir("e2e");
        let pdf_a = dir.join("a.pdf");
        let pdf_b = dir.join("b.pdf");
        create_sample_pdf(&pdf_a, &["Alpha Page 1", "Alpha Page 2", "Alpha Page 3"]);
        create_sample_pdf(&pdf_b, &["Beta Page 1"]);

        let info = pdf_info(&pdf_a).unwrap();
        assert_eq!(info.page_count, 3);
        assert!(info.has_extractable_text);
        assert_eq!(info.metadata.title.as_deref(), Some("Sample Document"));
        assert_eq!(info.pages[0].width_pt, Some(612.0));
        assert_eq!(info.pages[0].height_pt, Some(792.0));

        let extracted = pdf_extract_text(&pdf_a, Some("2-3")).unwrap();
        assert_eq!(extracted.pages.len(), 2);
        assert!(extracted.pages[0].text.contains("Alpha Page 2"));
        assert!(extracted.pages[1].text.contains("Alpha Page 3"));

        let rotated = dir.join("rotated.pdf");
        pdf_rotate(&pdf_a, Some("2"), 90, &rotated, false).unwrap();
        let rotated_info = pdf_info(&rotated).unwrap();
        assert_eq!(rotated_info.pages[0].rotation, 0);
        assert_eq!(rotated_info.pages[1].rotation, 90);
        assert!(pdf_rotate(&pdf_a, None, 90, &rotated, false).is_err());

        let split_out = dir.join("split.pdf");
        let split_res = pdf_split(&pdf_a, "3,1", &split_out, false).unwrap();
        assert_eq!(split_res.page_count, 2);
        let split_text = pdf_extract_text(&split_out, None).unwrap();
        assert!(split_text.pages[0].text.contains("Alpha Page 3"));
        assert!(split_text.pages[1].text.contains("Alpha Page 1"));

        let merged_out = dir.join("merged.pdf");
        let merge_res = pdf_merge(&[pdf_a.clone(), pdf_b.clone()], &merged_out, false).unwrap();
        assert_eq!(merge_res.page_count, 4);
        let merged_text = pdf_extract_text(&merged_out, None).unwrap();
        assert!(merged_text.pages[0].text.contains("Alpha Page 1"));
        assert!(merged_text.pages[3].text.contains("Beta Page 1"));

        let deleted_out = dir.join("deleted.pdf");
        let del_res = pdf_delete_pages(&merged_out, "2,3", &deleted_out, false).unwrap();
        assert_eq!(del_res.page_count, 2);
        let deleted_text = pdf_extract_text(&deleted_out, None).unwrap();
        assert!(deleted_text.pages[0].text.contains("Alpha Page 1"));
        assert!(deleted_text.pages[1].text.contains("Beta Page 1"));

        assert!(pdf_delete_pages(&pdf_b, "1", &dir.join("empty.pdf"), false).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
