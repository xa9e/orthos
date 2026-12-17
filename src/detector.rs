use crate::analysis::AnalysisContext;
use crate::corpus::{Capability, Detector, Rule};
use crate::issue::{Issue, Span};
use crate::morph::{
    CliticHyphenGroup, MorphAnalyzer, PartOfSpeech, RussianCliticModel,
    prefix_final_z_s_suggestion, prefix_initial_i_y_suggestion, split_negated_verb_candidate,
};
use crate::syntax::{
    AgreementGraphEdgeKind, ClauseBoundaryKind, GovernmentFrame, GovernmentFrameKind,
    LinguisticFactStore, MorphosyntaxDocument, NumeralComponentClass, PunctuationMark,
    SyntaxDocument, agreement_edge_proof, bounded_numeral_range_endpoints,
    compound_numeral_nominal_group_candidates, document_abbreviation_candidates,
    document_abbreviation_proof, document_style_candidates, document_style_proof,
    government_frame_proof, is_inside_punctuation_safe_zone, numeral_component_class_for_surface,
    numeral_component_classes_can_compose, punctuation_slot_proof,
};
use crate::technical::{
    is_intentional_mixed_script_compound, is_pure_latin_word,
    trim_trailing_markdown_structural_tail,
};
use crate::technical::{
    is_markdown_fragment_line_at, is_markdown_heading_line_at, is_markdown_structural_indentation,
};
use crate::text::{
    LineIndex, Token, TokenKind, char_after, char_before, has_cyrillic, has_latin, is_cyrillic,
    is_punctuation_requiring_space_after, lower_ru, normalize_word, uppercase_first,
};
use anyhow::{Context, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

static MULTI_SPACE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"[^\S\r\n]{2,}").unwrap());
static HYPHENATED_PARTICLE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?iu)\b([а-яё]+)-(же|бы|ли)\b").unwrap());
static DEFAULT_DETECTOR_REGISTRY: Lazy<DetectorRegistry> = Lazy::new(DetectorRegistry::default);

// The implementation is split into domain-oriented source shards to keep files small
// while preserving the original module API and private helper visibility.

include!("detector/registry.rs");
include!("detector/dispatch.rs");
include!("detector/dispatch/punctuation.rs");
include!("detector/dispatch/grammar.rs");
include!("detector/dispatch/orthography.rs");
include!("detector/surface/spacing_and_sentence.rs");
include!("detector/surface/repeated_word.rs");
include!("detector/syntax/punctuation.rs");
include!("detector/syntax/coordination_punctuation.rs");
include!("detector/syntax/introductory_predicate.rs");
include!("detector/punctuation/introductory_parenthetical.rs");
include!("detector/syntax/subordinator.rs");
include!("detector/syntax/subordinator_blockers.rs");
include!("detector/punctuation/adversative.rs");
include!("detector/punctuation/compound_sentence.rs");
include!("detector/punctuation/homogeneous_subordinate.rs");
include!("detector/punctuation/conjunction_junction.rs");
include!("detector/punctuation/gerund_instruction.rs");
include!("detector/punctuation/initial_subordinate.rs");
include!("detector/punctuation/direct_speech.rs");
include!("detector/punctuation/nominal_dash.rs");
include!("detector/punctuation/resultative.rs");
include!("detector/punctuation/paired_conjunction.rs");
include!("detector/punctuation/explanatory.rs");
include!("detector/punctuation/relative_clause.rs");
include!("detector/punctuation/participle_phrase_opening.rs");
include!("detector/punctuation/participle_phrase_closing.rs");
include!("detector/punctuation/participle_phrase_expanded.rs");
include!("detector/syntax/document.rs");
include!("detector/grammar/agreement_semantic_safety.rs");
include!("detector/grammar/agreement_safety.rs");
include!("detector/grammar/agreement.rs");
include!("detector/grammar/agreement_expanded.rs");
include!("detector/grammar/nominal_modifier_expanded.rs");
include!("detector/grammar/participle_relative.rs");
include!("detector/grammar/agreement_quantity.rs");
include!("detector/grammar/replacement_identity.rs");
include!("detector/grammar/agreement_replacement.rs");
include!("detector/grammar/relative_replacement.rs");
include!("detector/grammar/relative_case.rs");
include!("detector/grammar/agreement_predicate_replacement.rs");
include!("detector/grammar/government.rs");
include!("detector/grammar/preposition_government_expanded.rs");
include!("detector/grammar/government_replacement.rs");
include!("detector/grammar/government_target_inference.rs");
include!("detector/grammar/quantity.rs");
include!("detector/grammar/special_numerals.rs");
include!("detector/grammar/poltora.rs");
include!("detector/grammar/poltora_oblique.rs");
include!("detector/grammar/collective_numerals.rs");
include!("detector/grammar/collective_numerals_range.rs");
include!("detector/grammar/collective_numerals_modified.rs");
include!("detector/grammar/collective_numerals_oblique.rs");
include!("detector/grammar/collective_numerals_dative_preposition.rs");
include!("detector/grammar/collective_numerals_erykh.rs");
include!("detector/grammar/collective_numerals_erykh_verb.rs");
include!("detector/orthography/token_maps.rs");
include!("detector/orthography/tsya_context.rs");
#[path = "detector/orthography/function_words.rs"]
mod function_words;
include!("detector/orthography/spelling.rs");
include!("detector/orthography/single_edit.rs");
include!("detector/orthography/productive_edit.rs");
include!("detector/orthography/particle_boundary.rs");
include!("detector/orthography/keyboard_constraints.rs");
include!("detector/orthography/contextual_keyboard_review.rs");
include!("detector/orthography/productive_review.rs");
include!("detector/orthography/technical_compounds.rs");
include!("detector/orthography/clitics.rs");
include!("detector/orthography/negated_verb.rs");
include!("detector/orthography/negated_participle.rs");
include!("detector/orthography/nn_participle.rs");
include!("detector/orthography/negated_short_participle.rs");
include!("detector/orthography/ne_opposition.rs");
include!("detector/typography/typography_and_agreement.rs");
include!("detector/word_formation/pol_compounds.rs");
include!("detector/support/helpers.rs");
include!("detector/tests.rs");
