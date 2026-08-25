pub(super) fn is_standalone_markdown_image_line(value: &str) -> bool {
    let value = value.trim();
    let Some(after_open) = value.strip_prefix("![") else {
        return false;
    };
    let Some(label_end) = matching_square_close(after_open) else {
        return false;
    };
    let suffix = &after_open[label_end + 1..];
    if let Some(reference) = suffix.strip_prefix('[') {
        return matching_square_close(reference)
            .is_some_and(|close| reference[close + 1..].trim().is_empty());
    }
    let Some(inline) = suffix.strip_prefix('(') else {
        return false;
    };
    matching_inline_close(inline).is_some_and(|close| inline[close + 1..].trim().is_empty())
}

fn matching_square_close(value: &str) -> Option<usize> {
    let bytes = value.as_bytes();
    let mut depth = 1usize;
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' && cursor + 1 < bytes.len() {
            cursor += 2;
            continue;
        }
        match bytes[cursor] {
            b'[' => depth += 1,
            b']' if depth == 1 => return Some(cursor),
            b']' => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    None
}

fn matching_inline_close(value: &str) -> Option<usize> {
    let bytes = value.as_bytes();
    let mut depth = 1usize;
    let mut quote = None;
    let mut in_angle = false;
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if byte == b'\\' && cursor + 1 < bytes.len() {
            cursor += 2;
            continue;
        }
        if let Some(delimiter) = quote {
            if byte == delimiter {
                quote = None;
            }
            cursor += 1;
            continue;
        }
        if in_angle {
            if byte == b'>' {
                in_angle = false;
            }
            cursor += 1;
            continue;
        }
        match byte {
            b'<' => in_angle = true,
            b'\'' | b'"' => quote = Some(byte),
            b'(' => depth += 1,
            b')' if depth == 1 => return Some(cursor),
            b')' => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::is_standalone_markdown_image_line;

    #[test]
    fn recognizes_balanced_and_escaped_commonmark_image_forms() {
        for image in [
            "![](V01-01.png)",
            "![Схема [v2]](assets/diagram(v2).png)",
            r#"![Схема \[v2\]](diagram.png "Версия (v2)")"#,
            "![Схема](<assets/diagram)final.png>)",
            "![Схема][architecture]",
            "![Схема][]",
        ] {
            assert!(is_standalone_markdown_image_line(image), "{image}");
        }
    }

    #[test]
    fn rejects_inline_or_incomplete_image_like_text() {
        for value in [
            "Текст ![](image.png)",
            "![Схема](image.png) подпись",
            "![Схема](image.png",
            "![Схема][ref",
            "![Схема] обычный текст",
        ] {
            assert!(!is_standalone_markdown_image_line(value), "{value}");
        }
    }
}
