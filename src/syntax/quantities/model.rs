#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum NumeralComponentClass {
    UnitOne,
    UnitPaucal,
    UnitMany,
    Teen,
    Decade,
    Hundred,
    Thousand,
    Collective,
    Ordinal,
    Unknown,
}

impl NumeralComponentClass {
    pub fn can_select_governed_nominal_form(self) -> bool {
        !matches!(self, Self::Ordinal | Self::Unknown)
    }
}

pub fn numeral_component_classes_can_compose(
    left: NumeralComponentClass,
    right: NumeralComponentClass,
) -> bool {
    matches!(
        (left, right),
        (
            NumeralComponentClass::Hundred,
            NumeralComponentClass::Decade
                | NumeralComponentClass::Teen
                | NumeralComponentClass::UnitOne
                | NumeralComponentClass::UnitPaucal
                | NumeralComponentClass::UnitMany
        ) | (
            NumeralComponentClass::Decade,
            NumeralComponentClass::UnitOne
                | NumeralComponentClass::UnitPaucal
                | NumeralComponentClass::UnitMany
        )
    )
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NumeralComponentSlot<'a> {
    pub token_index: crate::analysis::TokenIndex,
    pub token: Token<'a>,
    pub component_class: NumeralComponentClass,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
}

impl<'a> NumeralComponentSlot<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NumeralPhraseCandidate<'a> {
    pub token_range: crate::analysis::TokenRange,
    pub tokens: Vec<Token<'a>>,
    pub components: Vec<NumeralComponentSlot<'a>>,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
}

impl<'a> NumeralPhraseCandidate<'a> {
    pub fn start_token(&self) -> usize {
        self.token_range.start().get()
    }

    pub fn end_token(&self) -> usize {
        self.token_range.end().get()
    }

    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn governing_component(&self) -> Option<&NumeralComponentSlot<'a>> {
        self.components
            .iter()
            .rev()
            .find(|component| component.component_class.can_select_governed_nominal_form())
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuantifiedNominalGroupCandidate<'a> {
    pub numeral_phrase: NumeralPhraseCandidate<'a>,
    pub group: NominalGroupCandidate<'a>,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
}

impl<'a> QuantifiedNominalGroupCandidate<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.numeral_phrase.is_actionable()
            && self.group.is_actionable()
    }
}

pub fn compound_numeral_nominal_group_candidates<'a>(
    tokens: &[Token<'a>],
    max_numeral_words: usize,
    max_modifiers: usize,
) -> Vec<QuantifiedNominalGroupCandidate<'a>> {
    let mut out = Vec::new();
    for start in 0..tokens.len() {
        if tokens[start].kind != TokenKind::Word {
            continue;
        }
        for numeral_word_count in 2..=max_numeral_words {
            let Some(numeral_phrase) = numeral_phrase_from_start(tokens, start, numeral_word_count) else {
                continue;
            };
            let Some(group_start) = following_word_after_plain_gap(tokens, numeral_phrase.end_token()) else {
                continue;
            };
            let phrase_group_blockers = gap_blockers_after(tokens, numeral_phrase.end_token());
            for modifier_count in 0..=max_modifiers {
                let Some(group) = nominal_group_from_start(tokens, group_start, modifier_count) else {
                    continue;
                };
                let blockers = merge_blockers(
                    merge_blockers(numeral_phrase.blockers.clone(), phrase_group_blockers.clone()),
                    group.blockers.clone(),
                );
                let confidence = confidence_from_blockers(&blockers);
                out.push(QuantifiedNominalGroupCandidate {
                    span: Span::new(numeral_phrase.span.start, group.span.end),
                    numeral_phrase: numeral_phrase.clone(),
                    group,
                    confidence,
                    blockers,
                });
            }
        }
    }
    out
}

fn numeral_phrase_from_start<'a>(
    tokens: &[Token<'a>],
    start: usize,
    word_count: usize,
) -> Option<NumeralPhraseCandidate<'a>> {
    let mut phrase_tokens = Vec::with_capacity(word_count);
    let mut components = Vec::with_capacity(word_count);
    let mut blockers = Vec::new();
    let mut current = start;

    for position in 0..word_count {
        let token = tokens.get(current)?;
        if token.kind != TokenKind::Word {
            return None;
        }
        let component_blockers = if position == 0 {
            Vec::new()
        } else {
            gap_blockers_after(tokens, current.saturating_sub(2))
        };
        phrase_tokens.push(token.clone());
        components.push(NumeralComponentSlot {
            token_index: crate::analysis::TokenIndex::new(current),
            token: token.clone(),
            component_class: numeral_component_class_for_surface(token.text),
            span: token.span,
            confidence: confidence_from_blockers(&component_blockers),
            blockers: component_blockers,
        });
        if position + 1 < word_count {
            blockers.extend(gap_blockers_after(tokens, current));
            current = following_word_after_plain_gap(tokens, current)?;
        }
    }

    let end = phrase_tokens.last()?;
    let token_range = crate::analysis::TokenRange::from_usize(start, current)?;
    Some(NumeralPhraseCandidate {
        token_range,
        span: Span::new(tokens[start].span.start, end.span.end),
        tokens: phrase_tokens,
        components,
        confidence: confidence_from_blockers(&blockers),
        blockers,
    })
}

pub fn numeral_component_class_for_surface(surface: &str) -> NumeralComponentClass {
    match lower_ru(surface).as_str() {
        "один" | "одна" | "одно" | "одни" => NumeralComponentClass::UnitOne,
        "два" | "две" | "три" | "четыре" => NumeralComponentClass::UnitPaucal,
        "пять" | "шесть" | "семь" | "восемь" | "девять" => NumeralComponentClass::UnitMany,
        "десять" | "одиннадцать" | "двенадцать" | "тринадцать" | "четырнадцать"
        | "пятнадцать" | "шестнадцать" | "семнадцать" | "восемнадцать" | "девятнадцать" => {
            NumeralComponentClass::Teen
        }
        "двадцать" | "тридцать" | "сорок" | "пятьдесят" | "шестьдесят" | "семьдесят"
        | "восемьдесят" | "девяносто" => NumeralComponentClass::Decade,
        "сто" | "двести" | "триста" | "четыреста" | "пятьсот" | "шестьсот" | "семьсот"
        | "восемьсот" | "девятьсот" => NumeralComponentClass::Hundred,
        "тысяча" | "тысячи" | "тысяч" => NumeralComponentClass::Thousand,
        "оба" | "обе" | "двое" | "трое" | "четверо" | "пятеро" | "шестеро" | "семеро" => {
            NumeralComponentClass::Collective
        }
        _ => NumeralComponentClass::Unknown,
    }
}

/// The dictionary's POS is a lexical property; the cardinal role is local.
/// OpenCorpora represents `один` as a full adjective. Project it to a
/// numeral only inside a structurally composable cardinal phrase, keeping
/// all case/number/gender/animacy alternatives and dictionary identity.
pub(crate) fn compound_component_readings(
    surface: &str,
    readings: Vec<crate::morph::MorphAnalysis>,
) -> Option<(NumeralComponentClass, Vec<crate::morph::MorphAnalysis>)> {
    use crate::morph::{AdjectiveForm, Grammeme, PartOfSpeech};
    let mut class = None;
    let mut projected = Vec::with_capacity(readings.len());
    for mut analysis in readings {
        // The production dictionary also contains СТО as an indeclinable
        // abbreviation in the case-folded bucket of "сто". Within a
        // composable cardinal sequence, accept the lexical numeral, but
        // never discard this homonym for all-uppercase text or bare tokens.
        if lower_ru(surface) == "сто"
            && surface.chars().any(char::is_lowercase)
            && analysis.pos == PartOfSpeech::Noun
            && lower_ru(&analysis.lemma) == "сто"
            && analysis.has_grammeme(Grammeme::Abbreviation)
            && analysis.has_grammeme(Grammeme::Indeclinable)
        {
            continue;
        }
        let current = numeral_component_class_for_surface(&analysis.lemma);
        if current == NumeralComponentClass::Unknown
            || analysis.features.case.is_none()
            || class.is_some_and(|previous| previous != current)
        {
            return None;
        }
        match analysis.pos {
            PartOfSpeech::Numeral => {}
            PartOfSpeech::Adjective
                if current == NumeralComponentClass::UnitOne
                    && lower_ru(&analysis.lemma) == "один"
                    && analysis.features.adjective_form == Some(AdjectiveForm::Full)
                    && analysis.features.number.is_some() =>
            {
                analysis.pos = PartOfSpeech::Numeral;
            }
            _ => return None,
        }
        class = Some(current);
        projected.push(analysis);
    }
    Some((class?, projected))
}
