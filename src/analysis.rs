//! Per-document analysis cache shared by detectors.
//!
//! The checker builds one `AnalysisContext` per input text. Detectors receive a
//! lightweight `DetectorContext` view and should reuse these cached layers
//! instead of retokenizing the same document independently.

use crate::issue::Span;
use crate::morph::{MorphAnalysis, MorphAnalyzer};
use crate::syntax::{LinguisticFactStore, MorphosyntaxDocument};
use crate::technical::{TechnicalSpan, TechnicalSpanIndex, technical_spans};
use crate::text::{LineIndex, Token, TokenKind, tokenize};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Index into the token sequence of one analyzed document.
///
/// This is intentionally distinct from byte offsets, line numbers, and lengths,
/// which are also represented by `usize` at lower-level boundaries.
///
/// ```compile_fail
/// use orthos::TokenIndex;
///
/// fn inspect_token(_: TokenIndex) {}
/// let byte_offset: usize = 7;
/// inspect_token(byte_offset);
/// ```
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TokenIndex(usize);

impl TokenIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Inclusive range in one token sequence. Construction proves `start <= end`.
///
/// The fields are private and the type is not deserializable, so a reversed
/// range cannot bypass the smart constructor.
///
/// ```compile_fail
/// use orthos::{TokenIndex, TokenRange};
///
/// let _forged = TokenRange {
///     start: TokenIndex::new(9),
///     end: TokenIndex::new(2),
/// };
/// ```
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TokenRange {
    start: TokenIndex,
    end: TokenIndex,
}

impl TokenRange {
    pub const fn new(start: TokenIndex, end: TokenIndex) -> Option<Self> {
        if start.get() <= end.get() {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub const fn from_usize(start: usize, end: usize) -> Option<Self> {
        Self::new(TokenIndex::new(start), TokenIndex::new(end))
    }

    pub const fn start(self) -> TokenIndex {
        self.start
    }

    pub const fn end(self) -> TokenIndex {
        self.end
    }

    pub const fn contains(self, token_index: TokenIndex) -> bool {
        self.start.get() <= token_index.get() && token_index.get() <= self.end.get()
    }
}

type SurfaceReadingCache<'a> = HashMap<&'a str, OnceLock<Arc<[MorphAnalysis]>>>;

pub struct AnalysisContext<'a> {
    text: &'a str,
    line_index: LineIndex<'a>,
    token_cache: OnceLock<Vec<Token<'a>>>,
    word_token_cache: OnceLock<Vec<Token<'a>>>,
    exact_word_key_cache: OnceLock<Vec<Cow<'a, str>>>,
    morph_analysis_cache: OnceLock<TokenMorphAnalysisCache>,
    surface_cache: OnceLock<SurfaceReadingCache<'a>>,
    morphosyntax_cache: OnceLock<MorphosyntaxDocument<'a>>,
    fact_store_cache: OnceLock<LinguisticFactStore<'a>>,
    technical_span_cache: OnceLock<Vec<TechnicalSpan>>,
    technical_index_cache: OnceLock<TechnicalSpanIndex>,
    sentence_cache: OnceLock<Vec<crate::syntax::SentenceSpan>>,
    metalinguistic_quote_cache: OnceLock<Vec<Span>>,
    lowercase_cache: OnceLock<crate::text::LowercaseText>,
    morph: &'a dyn MorphAnalyzer,
    prepared_rules: Option<&'a crate::detector::PreparedRuleData>,
    /// Same plan semantics as the low-noise Chat suppression index. Selecting
    /// individual rules for research does not enable the live Chat policy.
    pub(crate) chat_guards: bool,
    /// Some live rules share an ID with an advanced document detector.
    /// ID/status selection must not restore document edit authority in Chat.
    pub(crate) is_chat_profile: bool,
    pub(crate) productive_spelling: Option<&'a crate::detector::ProductiveSpellingPlan>,
}

impl std::fmt::Debug for AnalysisContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnalysisContext")
            .field("text_bytes", &self.text.len())
            .field("line_count", &self.line_index.line_count())
            .field("tokens_cached", &self.token_cache.get().is_some())
            .field("word_tokens_cached", &self.word_token_cache.get().is_some())
            .field(
                "morph_analyses_cached",
                &self.morph_analysis_cache.get().is_some(),
            )
            .field(
                "morphosyntax_cached",
                &self.morphosyntax_cache.get().is_some(),
            )
            .field("fact_store_cached", &self.fact_store_cache.get().is_some())
            .finish()
    }
}

impl<'a> AnalysisContext<'a> {
    pub fn new(text: &'a str, morph: &'a dyn MorphAnalyzer) -> Self {
        Self {
            text,
            line_index: LineIndex::new(text),
            token_cache: OnceLock::new(),
            word_token_cache: OnceLock::new(),
            exact_word_key_cache: OnceLock::new(),
            morph_analysis_cache: OnceLock::new(),
            surface_cache: OnceLock::new(),
            morphosyntax_cache: OnceLock::new(),
            fact_store_cache: OnceLock::new(),
            technical_span_cache: OnceLock::new(),
            technical_index_cache: OnceLock::new(),
            sentence_cache: OnceLock::new(),
            metalinguistic_quote_cache: OnceLock::new(),
            lowercase_cache: OnceLock::new(),
            morph,
            prepared_rules: None,
            chat_guards: false,
            is_chat_profile: false,
            productive_spelling: None,
        }
    }

    pub(crate) fn with_prepared_rules(
        mut self,
        rules: &'a crate::detector::PreparedRuleData,
    ) -> Self {
        self.prepared_rules = Some(rules);
        self
    }

    pub(crate) fn prepared_rules(&self) -> Option<&crate::detector::PreparedRuleData> {
        self.prepared_rules
    }

    pub fn text(&self) -> &'a str {
        self.text
    }

    pub fn line_index(&self) -> &LineIndex<'a> {
        &self.line_index
    }

    pub fn morph(&self) -> &'a dyn MorphAnalyzer {
        self.morph
    }

    pub fn tokens(&self) -> &[Token<'a>] {
        self.token_cache
            .get_or_init(|| tokenize(self.text))
            .as_slice()
    }

    pub fn word_tokens(&self) -> &[Token<'a>] {
        self.word_token_cache
            .get_or_init(|| {
                self.tokens()
                    .iter()
                    .filter(|token| token.kind == TokenKind::Word)
                    .cloned()
                    .collect()
            })
            .as_slice()
    }

    /// All exact token maps share this view. Do not strip joiners or digits:
    /// matching `обст'рактно` as `обстрактно` would silently erase punctuation.
    /// Lowercase chat messages borrow the original text without per-word copies.
    pub(crate) fn exact_word_keys(&self) -> impl Iterator<Item = (&Token<'a>, &str)> {
        let words = self.word_tokens();
        let keys = self.exact_word_key_cache.get_or_init(|| {
            words
                .iter()
                .map(|token| {
                    if token.text.chars().any(char::is_uppercase) {
                        Cow::Owned(crate::text::lower_ru(token.text))
                    } else {
                        Cow::Borrowed(token.text)
                    }
                })
                .collect()
        });
        words.iter().zip(keys.iter().map(Cow::as_ref))
    }

    pub(crate) fn lowercase_text(&self) -> &crate::text::LowercaseText {
        self.lowercase_cache
            .get_or_init(|| crate::text::LowercaseText::new(self.text))
    }

    pub(crate) fn is_metalinguistic_quote(&self, span: Span) -> bool {
        self.metalinguistic_quote_cache
            .get_or_init(|| {
                crate::syntax::metalinguistic_quote_spans(self.text, || self.sentences())
            })
            .iter()
            .any(|quote| quote.start <= span.start && span.end <= quote.end)
    }

    pub fn technical_spans(&self) -> &[TechnicalSpan] {
        self.technical_span_cache
            .get_or_init(|| technical_spans(self.text, self.tokens()))
            .as_slice()
    }

    fn technical_index(&self) -> &TechnicalSpanIndex {
        self.technical_index_cache
            .get_or_init(|| TechnicalSpanIndex::new(self.technical_spans()))
    }

    pub fn sentences(&self) -> &[crate::syntax::SentenceSpan] {
        self.sentence_cache.get_or_init(|| {
            crate::syntax::sentence_spans_with_technical(self.text, self.technical_index())
        })
    }

    pub fn sentence_containing(&self, span: Span) -> Option<crate::syntax::SentenceSpan> {
        let sentences = self.sentences();
        let index = sentences.partition_point(|sentence| sentence.end < span.end);
        sentences
            .get(index)
            .copied()
            .filter(|sentence| sentence.start <= span.start)
    }

    pub fn span_overlaps_technical(&self, span: Span) -> bool {
        self.technical_index().overlaps(span)
    }

    pub fn span_overlaps_grammar_opaque(&self, span: Span) -> bool {
        self.technical_index().overlaps_opaque(span)
    }

    pub fn span_within_grammar_opaque(&self, span: Span) -> bool {
        self.technical_index().within_opaque(span)
    }

    pub fn offset_in_technical(&self, offset: usize) -> bool {
        self.technical_index().contains_offset(offset)
    }

    fn cached_surface(&self, surface: &str) -> Option<&Arc<[MorphAnalysis]>> {
        let cache = self.surface_cache.get_or_init(|| {
            self.tokens()
                .iter()
                .filter(|token| matches!(token.kind, TokenKind::Word | TokenKind::Number))
                .map(|token| (token.text, OnceLock::new()))
                .collect()
        });
        cache.get(surface).map(|cell| {
            cell.get_or_init(|| Arc::from(self.morph.analyze(surface).into_boxed_slice()))
        })
    }

    /// Raw readings, never contextually disambiguated. Only document surfaces
    /// are cached; generated candidates cannot grow this cache unboundedly.
    pub fn raw_surface_readings(&self, surface: &str) -> std::borrow::Cow<'_, [MorphAnalysis]> {
        match self.cached_surface(surface) {
            Some(readings) => std::borrow::Cow::Borrowed(readings.as_ref()),
            None => std::borrow::Cow::Owned(self.morph.analyze(surface)),
        }
    }

    pub fn morph_analyses(&self) -> &TokenMorphAnalysisCache {
        self.morph_analysis_cache
            .get_or_init(|| TokenMorphAnalysisCache {
                analyses_by_token: self
                    .tokens()
                    .iter()
                    .map(|token| {
                        if matches!(token.kind, TokenKind::Word | TokenKind::Number) {
                            self.cached_surface(token.text).cloned()
                        } else {
                            None
                        }
                    })
                    .collect(),
            })
    }

    pub fn analyses_for_token_index(&self, token_index: TokenIndex) -> &[MorphAnalysis] {
        self.morph_analyses().analyses_for_token_index(token_index)
    }

    /// Local relations built from cached raw token readings. This view does
    /// not run document disambiguation or shared-head retargeting. For the
    /// relations underlying the agreement graph, use `self.fact_store().morphosyntax()`.
    pub fn morphosyntax(&self) -> &MorphosyntaxDocument<'a> {
        self.morphosyntax_cache.get_or_init(|| {
            MorphosyntaxDocument::from_tokens_with_analyses(self.tokens(), |idx| {
                self.analyses_for_token_index(TokenIndex::new(idx)).to_vec()
            })
        })
    }

    pub fn fact_store(&self) -> &LinguisticFactStore<'a> {
        self.fact_store_cache.get_or_init(|| {
            LinguisticFactStore::from_document_spans(
                self.text,
                self.tokens(),
                |idx| self.analyses_for_token_index(TokenIndex::new(idx)).to_vec(),
                |surface| self.raw_surface_readings(surface).into_owned(),
                self.sentences(),
                self.technical_spans(),
            )
        })
    }

    pub fn summary(&self) -> AnalysisContextSummary {
        AnalysisContextSummary {
            text_bytes: self.text.len(),
            line_count: self.line_index.line_count(),
            tokens_cached: self.token_cache.get().is_some(),
            word_tokens_cached: self.word_token_cache.get().is_some(),
            morph_analyses_cached: self.morph_analysis_cache.get().is_some(),
            morphosyntax_cached: self.morphosyntax_cache.get().is_some(),
            fact_store_cached: self.fact_store_cache.get().is_some(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TokenMorphAnalysisCache {
    analyses_by_token: Vec<Option<Arc<[MorphAnalysis]>>>,
}

impl TokenMorphAnalysisCache {
    pub fn from_tokens(tokens: &[Token<'_>], morph: &dyn MorphAnalyzer) -> Self {
        let mut analyses_by_token = Vec::with_capacity(tokens.len());
        let mut by_surface: HashMap<&str, Arc<[MorphAnalysis]>> = HashMap::new();

        for token in tokens {
            if !matches!(token.kind, TokenKind::Word | TokenKind::Number) {
                analyses_by_token.push(None);
                continue;
            }

            let analyses = by_surface
                .entry(token.text)
                .or_insert_with(|| Arc::from(morph.analyze(token.text).into_boxed_slice()))
                .clone();
            analyses_by_token.push(Some(analyses));
        }

        Self { analyses_by_token }
    }

    pub fn analyses_for_token_index(&self, token_index: TokenIndex) -> &[MorphAnalysis] {
        self.analyses_by_token
            .get(token_index.get())
            .and_then(Option::as_deref)
            .unwrap_or(&[])
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct AnalysisContextSummary {
    pub text_bytes: usize,
    pub line_count: usize,
    pub tokens_cached: bool,
    pub word_tokens_cached: bool,
    #[serde(default)]
    pub morph_analyses_cached: bool,
    pub morphosyntax_cached: bool,
    #[serde(default)]
    pub fact_store_cached: bool,
}
