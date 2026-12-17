// Compute once per active rule selection, not per token or over the entire
// corpus: an ablation with just the spelling detector must really disable
// exact maps, while a live check must never spend its search budget on them.
#[derive(Debug)]
pub(crate) struct ProductiveSpellingPlan {
    exact: HashSet<String>,
}

impl ProductiveSpellingPlan {
    pub(crate) fn for_rules(
        rules: &[&Rule],
        prepared: &PreparedRuleData,
        morph: &dyn MorphAnalyzer,
    ) -> Option<Self> {
        if !morph.has_large_opencorpora()
            || !rules
                .iter()
                .any(|rule| matches!(rule.detector, Detector::CyrillicLexiconTypoBasic { .. }))
        {
            return None;
        }
        let exact = rules
            .iter()
            .filter(|rule| rule.is_trusted_auto_fix_policy())
            .filter_map(|rule| match &rule.detector {
                Detector::ConfusableTokens { forms, .. } | Detector::PhraseMap { forms, .. } => {
                    prepared.replacement_map(forms)
                }
                _ => None,
            })
            .flat_map(|map| map.keys())
            .filter(|key| eligible_cyrillic_spelling_token(key))
            .cloned()
            .collect();
        Some(Self { exact })
    }
}

// Bounded per-document work. Unknown text and misses are not retained across
// requests. The pre-existing duplicate/alias paths run even after exhaustion.
const PRODUCTIVE_REVIEW_WORDS: usize = 16;

#[derive(Default)]
struct ProductiveSpellingReview {
    decisions: HashMap<String, Option<ProductiveCorrection>>,
}

enum ProductiveCorrection {
    Edit(SpellingCandidate),
    Particle(String),
    KeyboardChoices([String; 2]),
}

impl ProductiveCorrection {
    fn decide(
        edit: std::result::Result<Option<EditChoice>, ()>,
        boundary: std::result::Result<Option<String>, ()>,
    ) -> Option<Self> {
        // Err is a veto (ambiguity, an alternative analysis or an incomplete
        // search), not "no candidate". Never accept the first generator hit.
        match (edit, boundary) {
            (Ok(Some(EditChoice::Single(candidate))), Ok(None)) => Some(Self::Edit(candidate)),
            (Ok(Some(EditChoice::Ambiguous(choices))), Ok(None)) => Some(Self::KeyboardChoices(choices)),
            (Ok(None), Ok(Some(candidate))) => Some(Self::Particle(candidate)),
            _ => None,
        }
    }

    fn issue(&self, rule: &Rule, ctx: &DetectorContext<'_>, token: &Token<'_>) -> Issue {
        use crate::syntax::{
            DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind,
            SyntaxConfidence,
        };
        let (candidate, kind, operation, explanation) = match self {
            Self::Edit(candidate) => (
                &candidate.surface,
                "productive_spelling_edit",
                match candidate.kind {
                    SpellingEditKind::MissingLetter => "missing_letter",
                    SpellingEditKind::ExtraLetter => "extra_letter",
                    SpellingEditKind::Substitution => "substitution",
                    SpellingEditKind::KeyboardNeighbor => "keyboard_neighbor",
                    SpellingEditKind::Transposition => "transposition",
                    SpellingEditKind::DuplicateCollapse => "duplicate_collapse",
                },
                if candidate.kind == SpellingEditKind::KeyboardNeighbor {
                    "Возможен промах по соседней клавише ЙЦУКЕН. Вариант подтверждён словарём."
                } else {
                    "Среди проверенных вариантов с одной правкой только этот подтверждён словарём."
                },
            ),
            Self::KeyboardChoices(choices) => return keyboard_choice_issue(rule, ctx, token, choices),
            Self::Particle(replacement) => (
                replacement,
                "productive_particle_boundary",
                "particle_boundary",
                "Частица пишется отдельно. Проверьте пробел и возможную опечатку.",
            ),
        };
        let replacement = preserve_cyrillic_case(token.text, candidate);
        let mut issue = mk_issue(
            rule,
            ctx,
            token.span,
            format!("Возможно, вы имели в виду «{replacement}»."),
            Some(replacement.clone()),
        );
        issue.explanation = Some(explanation.to_owned());
        issue.suggestion = Some(format!("Заменить на «{replacement}»."));
        issue.proof = Some(
            DiagnosticProof::new(
                DiagnosticProofKind::LexicalConflict,
                SyntaxConfidence::Strong,
            )
            .for_fallback_review(token.span, ctx.text)
            .with_fact(DiagnosticFact::new(
                "unknown_cyrillic_word",
                token.text,
                Some(token.span),
            ))
            .with_fact(DiagnosticFact::new(
                "opencorpora_candidate",
                candidate,
                None,
            ))
            .with_fact(DiagnosticFact::new("edit_operation", operation, None))
            .with_conflict(DiagnosticConflict {
                kind: kind.to_owned(),
                expected: vec![replacement],
                observed: vec![token.text.to_owned()],
                span: token.span,
            }),
        );
        issue
    }
}


fn keyboard_choice_issue(rule: &Rule, ctx: &DetectorContext<'_>, token: &Token<'_>, choices: &[String; 2]) -> Issue {
    use crate::syntax::{DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence};
    let choices: Vec<_> = choices.iter().map(|c| preserve_cyrillic_case(token.text, c)).collect();
    let mut issue = mk_issue(rule, ctx, token.span, "Возможно, вы имели в виду:".to_owned(), None);
    issue.severity = crate::corpus::Severity::Info;
    issue.suggestion = Some(choices.iter().map(|c| format!("«{c}»")).collect::<Vec<_>>().join(" / "));
    issue.explanation = Some("Оба варианта есть в словаре. Соседство клавиш не позволяет выбрать один.".to_owned());
    issue.proof = Some(DiagnosticProof::new(DiagnosticProofKind::LexicalConflict, SyntaxConfidence::Strong)
        .for_fallback_review(token.span, ctx.text)
        .with_fact(DiagnosticFact::new("edit_operation", "keyboard_neighbor", None))
        .with_conflict(DiagnosticConflict {
            kind: "keyboard_neighbor_choices".to_owned(),
            expected: choices,
            observed: vec![token.text.to_owned()],
            span: token.span,
        }));
    issue
}

impl ProductiveSpellingReview {
    fn propose(
        &mut self,
        rule: &Rule,
        ctx: &DetectorContext<'_>,
        token: &Token<'_>,
        index: usize,
    ) -> Option<Issue> {
        let plan = ctx.analysis.productive_spelling?;
        // The caller has already required an unknown, all-Cyrillic token.
        // Protect mixed case, shouting, mid-sentence names, technical atoms
        // and detached marks even when a rule ID bypasses the Chat guards.
        let source = lower_ru(token.text);
        if source.starts_with("не")
            || plan.exact.contains(&source)
            || !productive_surface_safe(ctx, token, index)
        {
            return None;
        }
        if self.decisions.len() >= PRODUCTIVE_REVIEW_WORDS && !self.decisions.contains_key(&source)
        {
            return None;
        }
        let decision = self.decisions.entry(source).or_insert_with_key(|key| {
            let decision = ProductiveCorrection::decide(
                productive_edit_choice(ctx, key),
                productive_boundary_candidate(ctx, key),
            )?;
            // OpenCorpora also records nonstandard headwords. Never turn
            // «поочериди» into an intermediate error such as «поочереди».
            if let Some(rules) = ctx.analysis.prepared_rules() {
                let invalid = |surface: &str| surface.split_whitespace()
                    .any(|word| rules.invalid_spellings.contains(word));
                if match &decision {
                    ProductiveCorrection::Edit(c) => invalid(&c.surface),
                    ProductiveCorrection::Particle(s) => invalid(s),
                    ProductiveCorrection::KeyboardChoices(choices) => choices.iter().any(|s| invalid(s)),
                } {
                    return None;
                }
            }
            Some(decision)
        });
        decision.as_ref().map(|c| c.issue(rule, ctx, token))
    }
}

fn productive_surface_safe(ctx: &DetectorContext<'_>, token: &Token<'_>, index: usize) -> bool {
    if negation_protected(ctx, token.span)
        || crate::engine::chat_unsafe_word_edges(ctx.text, token.span)
        || token.text.chars().skip(1).any(char::is_uppercase)
    {
        return false;
    }
    if token.text.chars().next().is_none_or(char::is_lowercase) {
        return true;
    }
    ctx.analysis
        .sentence_containing(token.span)
        .is_some_and(|sentence| {
            index == 0 || ctx.word_tokens()[index - 1].span.end <= sentence.start
        })
}

#[cfg(test)]
mod productive_policy_tests {
    use super::*;

    #[test]
    fn a_veto_or_two_different_channels_force_keep() {
        let edit = || {
            Ok(Some(EditChoice::Single(SpellingCandidate {
                kind: SpellingEditKind::Transposition,
                surface: "документы".to_owned(),
            })))
        };
        let boundary = || Ok(Some("ответишь ли".to_owned()));
        assert!(ProductiveCorrection::decide(edit(), boundary()).is_none());
        assert!(ProductiveCorrection::decide(Err(()), boundary()).is_none());
        assert!(ProductiveCorrection::decide(edit(), Err(())).is_none());
        assert!(ProductiveCorrection::decide(Ok(None), Ok(None)).is_none());
        assert!(ProductiveCorrection::decide(edit(), Ok(None)).is_some());
        assert!(ProductiveCorrection::decide(Ok(None), boundary()).is_some());
    }
}
