enum BoundedUtf8Line {
    Text(String),
    TooLarge(usize),
    InvalidUtf8(std::string::FromUtf8Error),
}

fn read_bounded_utf8_line(
    reader: &mut impl std::io::BufRead,
    max_bytes: usize,
) -> io::Result<Option<BoundedUtf8Line>> {
    // Keep at most one byte beyond the logical limit so a terminal CR from
    // CRLF framing can be recognized without making Windows input one byte
    // stricter than LF input.
    let storage_limit = max_bytes.saturating_add(1);
    let mut bytes = Vec::with_capacity(max_bytes.min(8 * 1024));
    let mut total_bytes = 0usize;
    let mut definitely_too_large = false;
    let mut last_byte = None;
    let mut saw_any = false;
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            if !saw_any {
                return Ok(None);
            }
            break;
        }
        saw_any = true;
        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let chunk_len = newline.unwrap_or(buffer.len());
        if chunk_len > 0 {
            last_byte = Some(buffer[chunk_len - 1]);
        }
        total_bytes = total_bytes.saturating_add(chunk_len);
        if !definitely_too_large {
            if total_bytes > storage_limit {
                definitely_too_large = true;
                bytes.clear();
            } else {
                bytes.extend_from_slice(&buffer[..chunk_len]);
            }
        }
        reader.consume(chunk_len + usize::from(newline.is_some()));
        if newline.is_some() {
            break;
        }
    }

    let terminal_cr = last_byte == Some(b'\r');
    let logical_bytes = total_bytes.saturating_sub(usize::from(terminal_cr));
    if definitely_too_large || logical_bytes > max_bytes {
        return Ok(Some(BoundedUtf8Line::TooLarge(logical_bytes)));
    }
    if terminal_cr {
        bytes.pop();
    }
    Ok(Some(match String::from_utf8(bytes) {
        Ok(text) => BoundedUtf8Line::Text(text),
        Err(error) => BoundedUtf8Line::InvalidUtf8(error),
    }))
}

#[cfg(test)]
mod bounded_utf8_line_tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    #[test]
    fn crlf_split_across_buffers_does_not_consume_payload_budget() {
        let input = Cursor::new(b"12345\r\n".to_vec());
        let mut reader = BufReader::with_capacity(6, input);
        let line = read_bounded_utf8_line(&mut reader, 5).unwrap().unwrap();
        match line {
            BoundedUtf8Line::Text(text) => assert_eq!(text, "12345"),
            _ => panic!("exact-limit CRLF payload should be accepted"),
        }
    }

    #[test]
    fn oversized_crlf_reports_payload_bytes_without_framing_cr() {
        let input = Cursor::new(b"123456\r\n".to_vec());
        let mut reader = BufReader::with_capacity(7, input);
        let line = read_bounded_utf8_line(&mut reader, 5).unwrap().unwrap();
        match line {
            BoundedUtf8Line::TooLarge(actual) => assert_eq!(actual, 6),
            _ => panic!("oversized CRLF payload should be rejected"),
        }
    }
}
