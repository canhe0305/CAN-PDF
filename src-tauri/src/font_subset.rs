use serde::Deserialize;
use std::collections::BTreeMap;
use tauri::ipc::{InvokeBody, Request, Response};

#[derive(Deserialize)]
struct SubsetFontMeta {
    text: String,
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut chunks = data.chunks_exact(4);
    for chunk in &mut chunks {
        sum = sum.wrapping_add(u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut last = [0u8; 4];
        last[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(last));
    }
    sum
}

fn build_cmap_format4(bmp_entries: &[(u16, u16)]) -> Vec<u8> {
    // One segment per contiguous (cp + 1, gid + 1) run plus the required 0xFFFF sentinel.
    let mut segments: Vec<(u16, u16, u16)> = Vec::new();
    for &(cp, gid) in bmp_entries {
        if cp == 0xFFFF {
            continue;
        }
        if let Some(last) = segments.last_mut() {
            let expected_cp = last.1.saturating_add(1);
            let expected_gid = last.2.wrapping_add(last.1 - last.0 + 1);
            if cp == expected_cp && gid == expected_gid {
                last.1 = cp;
                continue;
            }
        }
        segments.push((cp, cp, gid));
    }
    segments.push((0xFFFF, 0xFFFF, 0));

    let seg_count = segments.len() as u16;
    let seg_count_x2 = seg_count * 2;
    let entry_selector = (seg_count as u32).ilog2() as u16;
    let search_range = (1u16 << entry_selector) * 2;
    let range_shift = seg_count_x2 - search_range;
    let length = 16 + segments.len() * 8;

    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(&4u16.to_be_bytes()); // format
    out.extend_from_slice(&(length as u16).to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes()); // language
    out.extend_from_slice(&seg_count_x2.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    for &(_, end, _) in &segments {
        out.extend_from_slice(&end.to_be_bytes());
    }
    out.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
    for &(start, _, _) in &segments {
        out.extend_from_slice(&start.to_be_bytes());
    }
    for &(start, end, gid) in &segments {
        let delta = if start == 0xFFFF && end == 0xFFFF {
            1i16
        } else {
            gid.wrapping_sub(start) as i16
        };
        out.extend_from_slice(&delta.to_be_bytes());
    }
    for _ in &segments {
        out.extend_from_slice(&0u16.to_be_bytes()); // idRangeOffset
    }
    out
}

fn build_cmap_format12(entries: &[(u32, u16)]) -> Vec<u8> {
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for &(cp, gid) in entries {
        if let Some(last) = groups.last_mut() {
            let expected_cp = last.1 + 1;
            let expected_gid = last.2 + (last.1 - last.0 + 1);
            if cp == expected_cp && u32::from(gid) == expected_gid {
                last.1 = cp;
                continue;
            }
        }
        groups.push((cp, cp, u32::from(gid)));
    }

    let length = 16 + groups.len() * 12;
    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(&12u16.to_be_bytes()); // format
    out.extend_from_slice(&0u16.to_be_bytes()); // reserved
    out.extend_from_slice(&(length as u32).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes()); // language
    out.extend_from_slice(&(groups.len() as u32).to_be_bytes());
    for (start, end, start_gid) in groups {
        out.extend_from_slice(&start.to_be_bytes());
        out.extend_from_slice(&end.to_be_bytes());
        out.extend_from_slice(&start_gid.to_be_bytes());
    }
    out
}

fn build_cmap_table(entries: &[(u32, u16)]) -> Vec<u8> {
    let bmp: Vec<(u16, u16)> = entries
        .iter()
        .filter_map(|&(cp, gid)| u16::try_from(cp).ok().map(|u| (u, gid)))
        .collect();
    let format4 = build_cmap_format4(&bmp);
    let format12 = build_cmap_format12(entries);

    let header_len = 4 + 2 * 8;
    let format4_offset = header_len as u32;
    let format12_offset = format4_offset + format4.len() as u32;

    let mut cmap = Vec::with_capacity(header_len + format4.len() + format12.len());
    cmap.extend_from_slice(&0u16.to_be_bytes()); // version
    cmap.extend_from_slice(&2u16.to_be_bytes()); // numTables
    // (3, 1): Windows Unicode BMP
    cmap.extend_from_slice(&3u16.to_be_bytes());
    cmap.extend_from_slice(&1u16.to_be_bytes());
    cmap.extend_from_slice(&format4_offset.to_be_bytes());
    // (3, 10): Windows Unicode full repertoire
    cmap.extend_from_slice(&3u16.to_be_bytes());
    cmap.extend_from_slice(&10u16.to_be_bytes());
    cmap.extend_from_slice(&format12_offset.to_be_bytes());
    cmap.extend_from_slice(&format4);
    cmap.extend_from_slice(&format12);
    cmap
}

fn inject_cmap_table(sfnt: &[u8], cmap_bytes: &[u8]) -> Result<Vec<u8>, String> {
    if sfnt.len() < 12 {
        return Err("子集字体头部无效。".into());
    }
    let num_tables = u16::from_be_bytes([sfnt[4], sfnt[5]]) as usize;
    if sfnt.len() < 12 + num_tables * 16 {
        return Err("子集字体表目录不完整。".into());
    }

    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(num_tables + 1);
    for idx in 0..num_tables {
        let rec = &sfnt[12 + idx * 16..12 + (idx + 1) * 16];
        let tag = [rec[0], rec[1], rec[2], rec[3]];
        if &tag == b"cmap" {
            continue;
        }
        let offset = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as usize;
        let length = u32::from_be_bytes([rec[12], rec[13], rec[14], rec[15]]) as usize;
        let end = offset
            .checked_add(length)
            .filter(|&e| e <= sfnt.len())
            .ok_or("子集字体表偏移越界。")?;
        tables.push((tag, sfnt[offset..end].to_vec()));
    }
    tables.push((*b"cmap", cmap_bytes.to_vec()));
    tables.sort_by(|a, b| a.0.cmp(&b.0));

    let total_tables = tables.len() as u16;
    let entry_selector = (total_tables as u32).ilog2() as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = total_tables * 16 - search_range;

    let dir_end = 12 + tables.len() * 16;
    let mut data_offset = (dir_end + 3) & !3;
    let mut records = Vec::with_capacity(tables.len());
    let mut head_offset_in_out: Option<usize> = None;

    for (tag, mut body) in tables {
        if &tag == b"head" && body.len() >= 12 {
            body[8..12].fill(0);
            head_offset_in_out = Some(data_offset);
        }
        let length = body.len() as u32;
        let checksum = table_checksum(&body);
        let padded_len = (body.len() + 3) & !3;
        records.push((tag, checksum, data_offset as u32, length, body, padded_len));
        data_offset += padded_len;
    }

    let mut out = vec![0u8; data_offset];
    out[0..4].copy_from_slice(&sfnt[0..4]);
    out[4..6].copy_from_slice(&total_tables.to_be_bytes());
    out[6..8].copy_from_slice(&search_range.to_be_bytes());
    out[8..10].copy_from_slice(&entry_selector.to_be_bytes());
    out[10..12].copy_from_slice(&range_shift.to_be_bytes());

    for (idx, (tag, checksum, offset, length, body, _)) in records.into_iter().enumerate() {
        let rec_pos = 12 + idx * 16;
        out[rec_pos..rec_pos + 4].copy_from_slice(&tag);
        out[rec_pos + 4..rec_pos + 8].copy_from_slice(&checksum.to_be_bytes());
        out[rec_pos + 8..rec_pos + 12].copy_from_slice(&offset.to_be_bytes());
        out[rec_pos + 12..rec_pos + 16].copy_from_slice(&length.to_be_bytes());
        let start = offset as usize;
        out[start..start + body.len()].copy_from_slice(&body);
    }

    if let Some(head_off) = head_offset_in_out {
        let whole_checksum = table_checksum(&out);
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(whole_checksum);
        out[head_off + 8..head_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }

    Ok(out)
}

pub fn subset_ttf_bytes(font_bytes: &[u8], text: &str) -> Result<Vec<u8>, String> {
    let face = ttf_parser::Face::parse(font_bytes, 0)
        .map_err(|err| format!("解析字体失败：{err}"))?;

    let mut remapper = subsetter::GlyphRemapper::new();
    remapper.remap(0); // Always preserve .notdef (GID 0).

    let mut cmap_entries: BTreeMap<u32, u16> = BTreeMap::new();
    for ch in ('\u{0020}'..='\u{007E}').chain(text.chars()) {
        let cp = ch as u32;
        if cmap_entries.contains_key(&cp) {
            continue;
        }
        if let Some(old_gid) = face.glyph_index(ch) {
            let new_gid = remapper.remap(old_gid.0);
            cmap_entries.insert(cp, new_gid);
        }
    }

    let subset_sfnt = subsetter::subset(font_bytes, 0, &remapper)
        .map_err(|err| format!("字体子集化失败：{err:?}"))?;
    let sorted_entries: Vec<(u32, u16)> = cmap_entries.into_iter().collect();
    let cmap = build_cmap_table(&sorted_entries);
    inject_cmap_table(&subset_sfnt, &cmap)
}

#[tauri::command]
pub fn subset_font(request: Request<'_>) -> Result<Response, String> {
    let packet = match request.body() {
        InvokeBody::Raw(bytes) => bytes.as_slice(),
        InvokeBody::Json(_) => return Err("请使用二进制协议发送字体数据。".into()),
    };
    let (font_bytes, meta) = crate::binary::unpack::<SubsetFontMeta>(packet)?;
    let subset = subset_ttf_bytes(&font_bytes, &meta.text)?;
    Ok(Response::new(subset))
}

#[tauri::command]
pub fn subset_system_font(id: String, text: String) -> Result<Response, String> {
    let font_bytes = crate::fonts::read_system_font_bytes(&id)?;
    let subset = subset_ttf_bytes(&font_bytes, &text)?;
    Ok(Response::new(subset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn subsets_noto_sans_sc_dramatically_smaller_while_preserving_cjk_glyphs() {
        let font_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("app/core/src/main/resources/static/fonts/NotoSansSC-Regular.ttf");
        if !font_path.exists() {
            return;
        }
        let raw = std::fs::read(&font_path).unwrap();
        let sample = "原文编辑验证";
        let subset = subset_ttf_bytes(&raw, sample).unwrap();
        assert!(
            subset.len() < 200 * 1024,
            "expected subset < 200 KB, got {} bytes",
            subset.len()
        );

        let parsed = ttf_parser::Face::parse(&subset, 0).unwrap();
        for ch in sample.chars() {
            assert!(
                parsed.glyph_index(ch).is_some(),
                "subset missing glyph for '{ch}'"
            );
        }
    }
}
