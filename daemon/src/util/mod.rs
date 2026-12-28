pub mod atomic;

pub use atomic::{atomic_write, atomic_write_executable};

use std::path::Path;

/// Renders `path` relative to `root` using `/` separators on every platform.
///
/// Every tool listing that names files goes through here. The model reads
/// these paths and feeds them straight back as JSON arguments, where a Windows
/// `\` has to be escaped and routinely is not; forward slashes keep the output
/// byte-identical across platforms and are accepted by the Windows path APIs
/// the sandbox resolves through.
pub fn portable_rel_path(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Truncate UTF-8 text using a 60% head / 40% tail strategy when `s.len() > max_bytes`.
/// Always splits on valid UTF-8 character boundaries.
pub fn truncate_head_tail(s: &str, max_bytes: usize) -> (String, bool) {
    if s.len() <= max_bytes {
        return (s.to_string(), false);
    }
    if max_bytes == 0 {
        return (String::new(), true);
    }
    if max_bytes < 64 {
        let mut end = max_bytes;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        return (s[..end].to_string(), true);
    }

    let head_budget = (max_bytes * 60) / 100;
    let tail_budget = max_bytes.saturating_sub(head_budget);

    let mut head_end = head_budget.min(s.len());
    while head_end > 0 && !s.is_char_boundary(head_end) {
        head_end -= 1;
    }

    let mut tail_start = s.len().saturating_sub(tail_budget);
    while tail_start < s.len() && !s.is_char_boundary(tail_start) {
        tail_start += 1;
    }

    if tail_start <= head_end {
        return (s.to_string(), false);
    }

    let omitted = tail_start - head_end;
    let mut out = String::with_capacity(head_end + (s.len() - tail_start) + 48);
    out.push_str(&s[..head_end]);
    out.push_str(&format!("\n... [truncated {omitted} bytes] ...\n"));
    out.push_str(&s[tail_start..]);
    (out, true)
}

/// Errors returned by [`decode_text_bytes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDecodeError {
    /// Raw bytes contain a NUL byte/code unit and are treated as binary.
    Binary,
    /// Bytes are neither valid UTF-8 nor valid UTF-16 (with BOM).
    InvalidEncoding,
}

fn decode_utf16_body(
    body: &[u8],
    from_bytes: fn([u8; 2]) -> u16,
) -> Result<String, TextDecodeError> {
    let (chunks, remainder) = body.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(TextDecodeError::InvalidEncoding);
    }
    let units: Vec<u16> = chunks.iter().copied().map(from_bytes).collect();
    if units.iter().take(4096).any(|&u| u == 0) {
        return Err(TextDecodeError::Binary);
    }
    String::from_utf16(&units).map_err(|_| TextDecodeError::InvalidEncoding)
}

/// Decodes raw file bytes into UTF-8 text.
///
/// Supports UTF-16 LE BOM (`FF FE`, e.g. PowerShell 5.1 redirection),
/// UTF-16 BE BOM (`FE FF`), and plain UTF-8. Rejects binary files containing
/// NUL bytes/code units in the first 8 KiB.
pub fn decode_text_bytes(bytes: Vec<u8>) -> Result<String, TextDecodeError> {
    if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16_body(body, u16::from_le_bytes);
    }
    if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16_body(body, u16::from_be_bytes);
    }
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return Err(TextDecodeError::Binary);
    }
    String::from_utf8(bytes).map_err(|_| TextDecodeError::InvalidEncoding)
}

#[cfg(test)]
mod tests {
    use super::{decode_text_bytes, portable_rel_path, truncate_head_tail, TextDecodeError};
    use std::path::Path;

    #[test]
    fn rel_paths_use_forward_slashes_on_every_platform() {
        // Built with `join` so the input carries the host separator: `ws\src`
        // on Windows, `ws/src` elsewhere. Both must render identically, which
        // is what keeps `list_dir`, `search_code` and `find_files` agreeing on
        // one format for the model.
        let root = Path::new("ws");
        let nested = root.join("src").join("demo.txt");
        let rendered = portable_rel_path(&nested, root);
        assert_eq!(rendered, "src/demo.txt");
        assert!(!rendered.contains('\\'));

        // A path outside the root is rendered whole rather than silently dropped.
        let outside = Path::new("other").join("file.txt");
        assert_eq!(portable_rel_path(&outside, root), "other/file.txt");

        assert_eq!(portable_rel_path(root, root), "");
    }

    #[test]
    fn truncate_preserves_short_and_utf8_boundaries() {
        let short = "hello world";
        assert_eq!(truncate_head_tail(short, 100), (short.to_string(), false));

        let text = "中文测试".repeat(50); // 600 bytes
        let (truncated, did_truncate) = truncate_head_tail(&text, 120);
        assert!(did_truncate);
        assert!(truncated.contains("[truncated"));
        assert!(truncated.starts_with("中文"));
        assert!(truncated.ends_with("测试"));
    }

    #[test]
    fn decode_text_bytes_supports_utf8_and_utf16_boms() {
        let plain = b"hello\nworld".to_vec();
        assert_eq!(decode_text_bytes(plain), Ok("hello\nworld".to_string()));

        let sample = "日志 line1\r\nline2";
        let mut le = vec![0xFF, 0xFE];
        for unit in sample.encode_utf16() {
            le.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_text_bytes(le), Ok(sample.to_string()));

        let mut be = vec![0xFE, 0xFF];
        for unit in sample.encode_utf16() {
            be.extend_from_slice(&unit.to_be_bytes());
        }
        assert_eq!(decode_text_bytes(be), Ok(sample.to_string()));
    }

    #[test]
    fn decode_text_bytes_rejects_binary_and_malformed_inputs() {
        assert_eq!(
            decode_text_bytes(vec![0x00, 0x01, 0x02]),
            Err(TextDecodeError::Binary)
        );
        // UTF-32 LE BOM starts with FF FE 00 00 -> rejected as binary NUL unit.
        assert_eq!(
            decode_text_bytes(vec![0xFF, 0xFE, 0x00, 0x00, 0x41, 0x00]),
            Err(TextDecodeError::Binary)
        );
        // Odd byte count after UTF-16 LE BOM.
        assert_eq!(
            decode_text_bytes(vec![0xFF, 0xFE, 0x41]),
            Err(TextDecodeError::InvalidEncoding)
        );
        // Invalid UTF-8 bytes without NUL.
        assert_eq!(
            decode_text_bytes(vec![0xC3, 0x28]),
            Err(TextDecodeError::InvalidEncoding)
        );
    }
}
