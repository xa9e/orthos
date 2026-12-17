#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpellingEditKind {
    MissingLetter,
    ExtraLetter,
    Transposition,
    Substitution,
    KeyboardNeighbor,
}

struct SpellingCandidate {
    surface: String,
    kind: SpellingEditKind,
}

static CYRILLIC_TYPO_ALIASES: std::sync::LazyLock<std::collections::HashMap<&'static str, &'static str>> =
    std::sync::LazyLock::new(|| {
        include_str!("../../../data/lexicon/cyrillic_typo_aliases.tsv")
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| line.split_once('\t'))
            .collect()
    });

fn cyrillic_lexicon_typo_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut review = ProductiveSpellingReview::default();
    for (index, token) in ctx.word_tokens().iter().enumerate() {
        // Real-word contrasts require their own context, before the ordinary
        // unknown-word gate. No candidate from the typo search can feed them.
        if ctx.analysis.productive_spelling.is_some()
            && let Some(issue) = function_words::review(rule, ctx, index)
        {
            out.push(issue);
            continue;
        }
        if ctx.analysis.span_overlaps_grammar_opaque(token.span)
            || !eligible_cyrillic_spelling_token(token.text)
            || !ctx.analysis.raw_surface_readings(token.text).is_empty()
        {
            continue;
        }
        // A shorter dictionary word is not evidence of an accidental key
        // repeat («он бродии» need not mean «он броди»). Only curated
        // aliases can take this automatic path; generic edits require review.
        let Some(canonical) = curated_cyrillic_typo_candidate(ctx, token.text) else {
            if let Some(issue) = review.propose(rule, ctx, token, index) {
                out.push(issue);
            }
            continue;
        };
        let replacement = preserve_cyrillic_case(token.text, canonical);
        let mut issue = mk_issue(
            rule,
            ctx,
            token.span,
            message.to_owned(),
            Some(replacement.clone()),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::LexicalConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "unknown_cyrillic_word",
                token.text,
                Some(token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "curated_typo_alias",
                replacement,
                None,
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "known_cyrillic_typo_alias".to_owned(),
                expected: vec!["curated canonical spelling".to_owned()],
                observed: vec![token.text.to_owned()],
                span: token.span,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn sibilant_o_yo_adjective_family_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    families: &[String],
    endings: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let families = prepared_replacement_map(ctx, families);
    let endings = endings.iter().map(|ending| lower_ru(ending)).collect::<HashSet<_>>();
    let mut out = Vec::new();

    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_grammar_opaque(token.span)
            || ctx.analysis.span_overlaps_technical(token.span)
            || span_touches_identifier_underscore(ctx.text, token.span)
            || !eligible_cyrillic_spelling_token(token.text)
            || token.text.chars().any(char::is_uppercase)
            || !ctx.analysis.raw_surface_readings(token.text).is_empty()
        {
            continue;
        }

        let source = lower_ru(token.text);
        for (bad_stem, canonical_stem) in families.iter() {
            if !is_reviewed_sibilant_o_yo_stem_pair(bad_stem, canonical_stem) {
                continue;
            }
            let Some(ending) = source.strip_prefix(bad_stem) else {
                continue;
            };
            if ending.is_empty() || !endings.contains(ending) {
                continue;
            }

            // This detector deliberately handles adjective inflection families only.
            // Requiring a known canonical masculine nominative supplies lexical/morphological
            // evidence without pretending that every о after a sibilant is an error.
            let canonical_lemma = format!("{canonical_stem}ый");
            if ctx.morph.analyze(&canonical_lemma).is_empty() {
                continue;
            }
            let replacement = format!("{canonical_stem}{ending}");
            let mut issue = mk_issue(
                rule,
                ctx,
                token.span,
                message.to_owned(),
                Some(replacement.clone()),
            );
            issue.proof = Some(
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::LexicalConflict,
                    crate::syntax::SyntaxConfidence::Strong,
                )
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "reviewed_sibilant_adjective_family",
                    canonical_lemma,
                    None,
                ))
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "reviewed_inflectional_ending",
                    ending,
                    Some(token.span),
                ))
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "sibilant_o_in_reviewed_yo_adjective_family".to_owned(),
                    expected: vec![replacement.clone()],
                    observed: vec![token.text.to_owned()],
                    span: token.span,
                }),
            );
            out.push(issue);
            break;
        }
    }
    Ok(out)
}

fn is_reviewed_sibilant_o_yo_stem_pair(bad: &str, canonical: &str) -> bool {
    let bad = bad.chars().collect::<Vec<_>>();
    let canonical = canonical.chars().collect::<Vec<_>>();
    if bad.len() != canonical.len() {
        return false;
    }
    let differences = bad
        .iter()
        .zip(canonical.iter())
        .enumerate()
        .filter_map(|(index, (left, right))| (left != right).then_some(index))
        .collect::<Vec<_>>();
    let [index] = differences.as_slice() else {
        return false;
    };
    *index > 0
        && bad[*index] == 'о'
        && canonical[*index] == 'ё'
        && matches!(bad[*index - 1], 'ж' | 'ш' | 'ч' | 'щ' | 'ц')
}

fn eligible_cyrillic_spelling_token(surface: &str) -> bool {
    // Russian letters take two bytes. Three successive copies are an
    // expressive stretch, not evidence for an edit in the middle of a run
    // («устааал» → «уставал»). Guard before any lexical/graph probes.
    if !(10..=48).contains(&surface.len()) {
        return false;
    }
    let mut previous = None;
    let mut run = 0;
    for ch in surface.chars() {
        let letter = ch.to_lowercase().next().unwrap_or(ch);
        if !matches!(letter, 'а'..='я' | 'ё') {
            return false;
        }
        run = if previous == Some(letter) { run + 1 } else { 1 };
        if run >= 3 {
            return false;
        }
        previous = Some(letter);
    }
    true
}

fn curated_cyrillic_typo_candidate(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> Option<&'static str> {
    let source = lower_ru(surface);
    let canonical = *CYRILLIC_TYPO_ALIASES.get(source.as_str())?;
    // Use a reviewable lexical map for a known spelling with an extra
    // double consonant, never an automatic alias.
    if removes_repeated_letter(&source, canonical) || ctx.morph.analyze(canonical).is_empty() {
        return None;
    }
    Some(canonical)
}

fn preserve_cyrillic_case(source: &str, candidate: &str) -> String {
    if source.chars().all(|ch| !ch.is_lowercase()) {
        return candidate.to_uppercase();
    }
    let mut source_chars = source.chars();
    let title_case = source_chars.next().is_some_and(char::is_uppercase)
        && source_chars.all(|ch| !ch.is_uppercase());
    if !title_case {
        return candidate.to_owned();
    }
    let mut chars = candidate.chars();
    let Some(first) = chars.next() else {
        return candidate.to_owned();
    };
    format!("{}{}", first.to_uppercase(), chars.collect::<String>())
}
