fn technical_compound_hyphen_missing_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    prefixes: &[String],
    heads: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let heads: HashSet<String> = heads.iter().map(|head| lower_ru(head)).collect();
    let searchable = ctx.text.to_ascii_lowercase();
    let words = ctx.word_tokens();
    let mut reported = BTreeSet::new();
    let mut out = Vec::new();

    for prefix in prefixes {
        if prefix.is_empty() || !prefix.is_ascii() {
            continue;
        }
        let needle = prefix.to_ascii_lowercase();
        let mut search_from = 0usize;
        while let Some(local) = searchable[search_from..].find(&needle) {
            let start = search_from + local;
            let prefix_end = start + needle.len();
            search_from = prefix_end;

            if char_before(ctx.text, start)
                .is_some_and(|(_, ch)| ch.is_alphanumeric() || ch == '_')
            {
                continue;
            }
            let Some((ws_idx, ws)) = char_after(ctx.text, prefix_end) else {
                continue;
            };
            if ws_idx != prefix_end || !matches!(ws, ' ' | '\t') {
                continue;
            }
            let head_start = prefix_end + ws.len_utf8();
            let Some(head) = words.iter().find(|token| token.span.start == head_start) else {
                continue;
            };
            if !has_cyrillic(head.text) || has_latin(head.text) {
                continue;
            }
            if !heads.contains(&normalize_word(head.text)) {
                continue;
            }

            let span = Span::new(start, head.span.end);
            if !reported.insert((span.start, span.end)) {
                continue;
            }
            let replacement = format!("{}-{}", &ctx.text[start..prefix_end], head.text);
            out.push(mk_issue(
                rule,
                ctx,
                span,
                message.to_owned(),
                Some(replacement),
            ));
        }
    }

    for token in words {
        if !has_cyrillic(token.text) || !has_latin(token.text) {
            continue;
        }
        for prefix in prefixes {
            if prefix.is_empty()
                || !prefix.is_ascii()
                || token.text.len() <= prefix.len()
                || !token.text.is_char_boundary(prefix.len())
                || !token.text[..prefix.len()].eq_ignore_ascii_case(prefix)
            {
                continue;
            }
            let head = &token.text[prefix.len()..];
            if !heads.contains(&lower_ru(head)) {
                continue;
            }
            if !reported.insert((token.span.start, token.span.end)) {
                break;
            }
            out.push(mk_issue(
                rule,
                ctx,
                token.span,
                message.to_owned(),
                Some(format!("{}-{}", &token.text[..prefix.len()], head)),
            ));
            break;
        }
    }

    Ok(out)
}
