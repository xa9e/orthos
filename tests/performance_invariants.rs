use orthos::syntax::sentence_spans;
use orthos::technical::{
    offset_in_technical, span_overlaps_grammar_opaque, span_overlaps_technical,
    span_within_grammar_opaque,
};
use orthos::text::{LineIndex, TokenKind, tokenize};
use orthos::{
    AmbiguityModel, AnalysisContext, CheckOptions, Checker, Corpus, ExecutionStrategy,
    MorphAnalysis, MorphAnalyzer, MorphLexicon, Profile, Span, SyntacticIslandMap, TokenIndex,
};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn technical_index_matches_linear_predicates_at_every_byte_boundary() {
    let morph = MorphLexicon::demo();
    let text = "# Тест\n`a.b` https://example.org/path (API client)\n```sh\nfoo\n```\n";
    let ctx = AnalysisContext::new(text, &morph);
    let spans = ctx.technical_spans();
    for start in 0..=text.len() {
        assert_eq!(
            ctx.offset_in_technical(start),
            offset_in_technical(spans, start)
        );
        for end in start..=text.len() {
            let span = Span::new(start, end);
            assert_eq!(
                ctx.span_overlaps_technical(span),
                span_overlaps_technical(spans, span)
            );
            assert_eq!(
                ctx.span_overlaps_grammar_opaque(span),
                span_overlaps_grammar_opaque(spans, span)
            );
            assert_eq!(
                ctx.span_within_grammar_opaque(span),
                span_within_grammar_opaque(spans, span)
            );
        }
    }
}

#[test]
fn cached_sentences_and_first_match_indices_agree_with_linear_search() {
    let morph = MorphLexicon::demo();
    for text in [
        "",
        "   ",
        "Дом. Он пришёл!",
        "Он сказал: «Это (пример).» Потом ушёл.",
        "# Тест\n`незакрытая строка.\nТекст",
    ] {
        let ctx = AnalysisContext::new(text, &morph);
        let spans = sentence_spans(text);
        assert_eq!(ctx.sentences(), spans.as_slice());
        for start in 0..=text.len() {
            for end in start..=text.len() {
                let expected = spans
                    .iter()
                    .copied()
                    .find(|s| s.start <= start && end <= s.end);
                assert_eq!(ctx.sentence_containing(Span::new(start, end)), expected);
            }
        }
        let tokens = tokenize(text);
        let ambiguity = AmbiguityModel::from_tokens(&tokens, &morph);
        let islands = SyntacticIslandMap::from_text_tokens(text, &tokens);
        for index in 0..=tokens.len() {
            let ti = TokenIndex::new(index);
            assert_eq!(
                ambiguity.for_token_index(ti),
                ambiguity
                    .token_ambiguities()
                    .iter()
                    .find(|a| a.token_index == ti)
            );
            assert_eq!(
                islands.island_for_token(index),
                islands.islands().iter().find(|i| i.contains_token(index))
            );
        }
    }
}

#[derive(Debug, Default)]
struct CountingMorph(AtomicUsize);
impl MorphAnalyzer for CountingMorph {
    fn analyze(&self, _: &str) -> Vec<MorphAnalysis> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Vec::new()
    }
}

#[test]
fn raw_surface_cache_shares_negative_results_across_threads_and_token_lookup() {
    let morph = CountingMorph::default();
    let ctx = AnalysisContext::new("дом дом дом 42 42", &morph);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert!(ctx.raw_surface_readings("дом").is_empty()));
        }
    });
    assert_eq!(morph.0.load(Ordering::Relaxed), 1);
    for (index, token) in ctx.tokens().iter().enumerate() {
        if matches!(token.kind, TokenKind::Word | TokenKind::Number) {
            assert!(
                ctx.analyses_for_token_index(TokenIndex::new(index))
                    .is_empty()
            );
        }
    }
    assert_eq!(morph.0.load(Ordering::Relaxed), 2);
    // Generated candidates do not accumulate in the document cache.
    assert!(ctx.raw_surface_readings("новый").is_empty());
    assert!(ctx.raw_surface_readings("новый").is_empty());
    assert_eq!(morph.0.load(Ordering::Relaxed), 4);
}

#[test]
fn incremental_lemma_index_matches_fresh_rebuild_after_bucket_reordering() {
    let seed = "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n";
    let addition = concat!(
        "дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n",
        "дом\tдом\tNOUN\tgender=masc|number=sing|case=acc\n",
        "был\tбыть\tVERB\tgender=masc|number=sing|tense=past\n",
    );
    let mut indexed = MorphLexicon::parse_tsv(seed);
    let mut fresh = indexed.clone();
    assert!(!indexed.analyses_for_lemma("дом").is_empty());
    for _ in 0..2 {
        indexed.merge(MorphLexicon::parse_tsv(addition));
        fresh.merge(MorphLexicon::parse_tsv(addition));
    }
    for lemma in ["дом", "быть", "неизвестно"] {
        assert_eq!(
            indexed.analyses_for_lemma(lemma),
            fresh.analyses_for_lemma(lemma)
        );
    }
}

#[test]
fn line_positions_match_reference_for_multibyte_and_long_lines() {
    let text = format!("{}\n\nёж🙂\r\n{}", "аa🙂".repeat(100), "б".repeat(200));
    let index = LineIndex::new(&text);
    for offset in 0..=text.len() + 2 {
        let mut boundary = offset.min(text.len());
        while !text.is_char_boundary(boundary) {
            boundary -= 1;
        }
        let prefix = &text[..boundary];
        let expected_line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
        let expected_column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
        assert_eq!(index.position(offset).line, expected_line);
        assert_eq!(index.position(offset).column, expected_column);
    }
}

#[test]
fn cached_plan_and_lazy_facts_preserve_serial_parallel_diagnostics() {
    let checker = Checker::new(Corpus::load_embedded().unwrap()).with_rule_worker_limit(4);
    let text = "# Пример\nДрузья позвал его. Я незнаю , что делать. `a.b`\n";
    let mut strict = CheckOptions::default();
    strict.rule_filter.profile = Profile::Strict;
    let original = checker.check_with_options(text, &strict).unwrap();
    let other = CheckOptions::default();
    let _ = checker.check_with_options(text, &other).unwrap();
    strict.execution_strategy = ExecutionStrategy::DeterministicParallel;
    let parallel = checker.check_with_options(text, &strict).unwrap();
    assert_eq!(original.issues(), parallel.issues());
    assert_eq!(original.execution_plan, parallel.execution_plan);
}
