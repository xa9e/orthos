fn technical_compound_parts(value: &str) -> Option<(&str, &str)> {
    let (separator_start, separator) = value
        .char_indices()
        .rev()
        .find(|(_, ch)| matches!(ch, '-' | '‑' | '–'))?;
    let head_start = separator_start + separator.len_utf8();
    let prefix = &value[..head_start];
    let bare_prefix = &value[..separator_start];
    let head = &value[head_start..];
    if bare_prefix.is_empty()
        || head.is_empty()
        || has_cyrillic(bare_prefix)
        || !has_cyrillic(head)
        || has_latin(head)
        || !(has_latin(bare_prefix) || bare_prefix.chars().any(|ch| ch.is_ascii_digit()))
    {
        return None;
    }
    Some((prefix, head))
}

fn project_technical_compound_analyses(
    prefix: &str,
    analyses: Vec<MorphAnalysis>,
) -> Vec<MorphAnalysis> {
    analyses
        .into_iter()
        .map(|mut analysis| {
            analysis.form = format!("{prefix}{}", analysis.form);
            analysis.lemma = format!("{prefix}{}", analysis.lemma);
            analysis
        })
        .collect()
}
