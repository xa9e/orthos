#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpellingEditKind {
    DuplicateCollapse,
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
        if ctx.analysis.span_overlaps_grammar_opaque(token.span)
            || !eligible_cyrillic_spelling_token(token.text)
            || !ctx.analysis.raw_surface_readings(token.text).is_empty()
        {
            continue;
        }
        let candidate = unique_known_duplicate_collapse(ctx, token.text)
            .or_else(|| curated_cyrillic_typo_candidate(ctx, token.text));
        let Some(candidate) = candidate else {
            if let Some(issue) = review.propose(rule, ctx, token, index) {
                out.push(issue);
            }
            continue;
        };
        // A doubled н whose unique correction is a proven short passive participle
        // belongs to the dedicated Н/НН rule. Leaving it to the generic typo rule
        // would discard the stronger morphology-specific explanation during issue
        // consolidation.
        if candidate.kind == SpellingEditKind::DuplicateCollapse
            && short_passive_participle_single_n_candidate(token.text, ctx.morph).as_deref()
                == Some(candidate.surface.as_str())
        {
            continue;
        }
        let replacement = preserve_cyrillic_case(token.text, &candidate.surface);
        let mut issue = mk_issue(
            rule,
            ctx,
            token.span,
            message.to_owned(),
            Some(replacement.clone()),
        );
        let (fact_key, conflict_kind, expected) = if candidate.kind
            == SpellingEditKind::DuplicateCollapse
        {
            (
                "unique_dictionary_candidate",
                "duplicated_letter_in_unknown_word",
                "known dictionary form after collapsing duplicate",
            )
        } else {
            (
                "curated_typo_alias",
                "known_cyrillic_typo_alias",
                "curated canonical spelling",
            )
        };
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
                fact_key,
                replacement,
                None,
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: conflict_kind.to_owned(),
                expected: vec![expected.to_owned()],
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
    let chars = surface.chars().collect::<Vec<_>>();
    (5..=24).contains(&chars.len())
        && chars.iter().all(|ch| ch.is_alphabetic())
        && chars.iter().all(|ch| {
            let lower = ch.to_lowercase().next().unwrap_or(*ch);
            matches!(lower, 'а'..='я' | 'ё')
        })
}

fn unique_known_duplicate_collapse(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> Option<SpellingCandidate> {
    let source = lower_ru(surface);
    let chars = source.chars().collect::<Vec<_>>();
    let mut candidates = BTreeSet::new();
    for index in 0..chars.len().saturating_sub(1) {
        if chars[index] != chars[index + 1] {
            continue;
        }
        let mut candidate = chars.clone();
        candidate.remove(index + 1);
        let candidate = candidate.into_iter().collect::<String>();
        if !ctx.morph.analyze(&candidate).is_empty() {
            candidates.insert(candidate);
        }
    }
    (candidates.len() == 1).then(|| SpellingCandidate {
        surface: candidates
            .into_iter()
            .next()
            .expect("single duplicate-collapse spelling candidate"),
        kind: SpellingEditKind::DuplicateCollapse,
    })
}

fn curated_cyrillic_typo_candidate(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> Option<SpellingCandidate> {
    let source = lower_ru(surface);
    let canonical = *CYRILLIC_TYPO_ALIASES.get(source.as_str())?;
    if ctx.morph.analyze(canonical).is_empty() {
        return None;
    }
    Some(SpellingCandidate {
        surface: canonical.to_owned(),
        kind: classify_one_edit(&source, canonical).unwrap_or(SpellingEditKind::Substitution),
    })
}

fn classify_one_edit(source: &str, candidate: &str) -> Option<SpellingEditKind> {
    let source = source.chars().collect::<Vec<_>>();
    let candidate = candidate.chars().collect::<Vec<_>>();
    match source.len().cmp(&candidate.len()) {
        std::cmp::Ordering::Less if candidate.len() == source.len() + 1 => {
            one_insert_away(&source, &candidate).then_some(SpellingEditKind::MissingLetter)
        }
        std::cmp::Ordering::Greater if source.len() == candidate.len() + 1 => {
            one_insert_away(&candidate, &source).then_some(SpellingEditKind::ExtraLetter)
        }
        std::cmp::Ordering::Equal => {
            let differences = source
                .iter()
                .zip(candidate.iter())
                .enumerate()
                .filter_map(|(index, (left, right))| (left != right).then_some(index))
                .collect::<Vec<_>>();
            if differences.len() == 1 {
                Some(SpellingEditKind::Substitution)
            } else if differences.len() == 2
                && differences[1] == differences[0] + 1
                && source[differences[0]] == candidate[differences[1]]
                && source[differences[1]] == candidate[differences[0]]
            {
                Some(SpellingEditKind::Transposition)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn one_insert_away(shorter: &[char], longer: &[char]) -> bool {
    let mut short_index = 0usize;
    let mut long_index = 0usize;
    let mut skipped = false;
    while short_index < shorter.len() && long_index < longer.len() {
        if shorter[short_index] == longer[long_index] {
            short_index += 1;
            long_index += 1;
        } else if skipped {
            return false;
        } else {
            skipped = true;
            long_index += 1;
        }
    }
    true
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
