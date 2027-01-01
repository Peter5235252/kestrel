/// Export a SentencePiece `bpe.model` into `bpe.vocab` for sherpa-onnx hotword biasing.
use crate::{screen, util};
use std::fs;

fn read_varint(data: &[u8], start: usize) -> (u64, usize) {
    let mut value: u64 = 0;
    let mut shift: u64 = 0;
    let mut pos = start;
    while pos < data.len() && shift < 64 {
        let byte = data[pos];
        value |= ((byte & 0x7f) as u64) << shift;
        pos += 1;
        if byte & 0x80 == 0 {
            return (value, pos);
        }
        shift += 7;
    }
    (value, data.len())
}

fn skip_proto_field(data: &[u8], pos: usize, wire: u64) -> usize {
    match wire {
        0 => read_varint(data, pos).1,
        1 => (pos + 8).min(data.len()),
        2 => {
            let (length, next) = read_varint(data, pos);
            (next.saturating_add(length as usize)).min(data.len())
        }
        5 => (pos + 4).min(data.len()),
        _ => data.len(),
    }
}

fn append_bpe_piece(out: &mut String, data: &[u8]) {
    let mut pos = 0usize;
    let mut piece: Option<&[u8]> = None;
    let mut score: f32 = 0.0;
    let mut has_score = false;
    while pos < data.len() {
        let (key, after_key) = read_varint(data, pos);
        let field = key >> 3;
        let wire = key & 7;
        if wire == 2 {
            let (length, after_len) = read_varint(data, after_key);
            let end = after_len.saturating_add(length as usize);
            if end > data.len() {
                break;
            }
            if field == 1 {
                piece = Some(&data[after_len..end]);
            }
            pos = end;
        } else if wire == 5 {
            if after_key + 4 > data.len() {
                break;
            }
            if field == 2 {
                let bits = u32::from_le_bytes([
                    data[after_key],
                    data[after_key + 1],
                    data[after_key + 2],
                    data[after_key + 3],
                ]);
                score = f32::from_bits(bits);
                has_score = true;
            }
            pos = after_key + 4;
        } else if wire == 0 {
            let (_, next) = read_varint(data, after_key);
            if next <= pos {
                break;
            }
            pos = next;
        } else if wire == 1 {
            if after_key + 8 > data.len() {
                break;
            }
            pos = after_key + 8;
        } else {
            break;
        }
    }
    let Some(bytes) = piece else { return };
    let Ok(piece_str) = std::str::from_utf8(bytes) else { return };
    if piece_str.is_empty()
        || piece_str.contains(' ')
        || piece_str.contains('\n')
        || piece_str.contains('\t')
    {
        return;
    }
    out.push_str(piece_str);
    out.push(' ');
    out.push_str(&format!("{:.6}\n", if has_score { score } else { 0.0 }));
}

pub fn parse_bpe_model(data: &[u8]) -> Result<String, String> {
    if data.is_empty() {
        return Err("empty bpe.model".to_string());
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut pieces = 0usize;
    while pos < data.len() {
        let (key, after_key) = read_varint(data, pos);
        if after_key <= pos {
            break;
        }
        let field = key >> 3;
        let wire = key & 7;
        if wire == 2 {
            let (length, after_len) = read_varint(data, after_key);
            let end = after_len.saturating_add(length as usize);
            if end > data.len() {
                break;
            }
            if field == 1 {
                append_bpe_piece(&mut out, &data[after_len..end]);
                pieces += 1;
            }
            pos = end;
        } else {
            let next = skip_proto_field(data, after_key, wire);
            if next <= pos {
                break;
            }
            pos = next;
        }
    }
    if pieces == 0 {
        return Err("bpe.model contained no SentencePiece entries".to_string());
    }
    Ok(out)
}

fn regular_file(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// Returns a usable bpe.vocab path, exporting bpe.model when needed.
pub fn ensure_bpe_vocab(model_dir: &str) -> Option<String> {
    let existing = format!("{}/bpe.vocab", model_dir.trim_end_matches('/'));
    if regular_file(&existing) {
        return Some(existing);
    }
    let model_path = format!("{}/bpe.model", model_dir.trim_end_matches('/'));
    if !regular_file(&model_path) {
        return None;
    }
    let data = fs::read(&model_path).ok()?;
    let vocab = parse_bpe_model(&data).ok()?;
    if fs::write(&existing, &vocab).is_ok() {
        return Some(existing);
    }
    let dir = format!("{}/asr", util::state_dir().trim_end_matches('/'));
    screen::ensure_dir_for(&dir);
    let fallback = format!("{}/bpe.vocab", dir);
    if fs::write(&fallback, &vocab).is_ok() {
        Some(fallback)
    } else {
        None
    }
}
