//! Conservative document-level syntax primitives for punctuation-aware rules.
//!
//! This module is intentionally shallow: it does not pretend to parse Russian.
//! It centralizes reusable scanning, segmentation and suppression logic so
//! punctuation detectors do not grow into one-off regex soup.

use crate::issue::Span;
use crate::morph::prefer_specific_inflection_analyses;
use crate::text::{
    Token, TokenKind, is_sentence_boundary, lower_ru, morph_lookup_key, next_non_ws,
    previous_non_ws, tokenize,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

static SYNTAX_PREPOSITION_GOVERNMENT: once_cell::sync::Lazy<
    crate::morph::PrepositionGovernmentRegistry,
> = once_cell::sync::Lazy::new(crate::morph::PrepositionGovernmentRegistry::russian_seed);
static SYNTAX_VERB_GOVERNMENT: once_cell::sync::Lazy<crate::morph::VerbGovernmentRegistry> =
    once_cell::sync::Lazy::new(crate::morph::VerbGovernmentRegistry::russian_seed);
static SYNTAX_ADJECTIVE_GOVERNMENT: once_cell::sync::Lazy<
    crate::morph::AdjectiveGovernmentRegistry,
> = once_cell::sync::Lazy::new(crate::morph::AdjectiveGovernmentRegistry::russian_seed);
static SYNTAX_NOUN_GOVERNMENT: once_cell::sync::Lazy<crate::morph::NounGovernmentRegistry> =
    once_cell::sync::Lazy::new(crate::morph::NounGovernmentRegistry::russian_seed);

// The implementation is split into domain-oriented source shards to keep files small
// while preserving the original module API and private helper visibility.

include!("syntax/model.rs");
include!("syntax/sentences/windows.rs");
include!("syntax/relations/model.rs");
include!("syntax/proof/model.rs");
include!("syntax/ambiguity/model.rs");
include!("syntax/islands/model.rs");
include!("syntax/nominal_groups/model.rs");
include!("syntax/nominal_groups/resolved.rs");
include!("syntax/prepositional_scope/model.rs");
include!("syntax/prepositional_scope/builder.rs");
include!("syntax/quantities/model.rs");
include!("syntax/quantities/bounded_ranges.rs");
include!("syntax/morphosyntax/core.rs");
include!("syntax/morphosyntax/agreement.rs");
include!("syntax/morphosyntax/builders.rs");
include!("syntax/morphosyntax/attributive_relations.rs");
include!("syntax/morphosyntax/attributive_role_projection.rs");
include!("syntax/morphosyntax/attributive_subject_case.rs");
include!("syntax/morphosyntax/attributive_nominal_groups.rs");
include!("syntax/morphosyntax/attributive_context.rs");
include!("syntax/morphosyntax/antecedent_resolution.rs");
include!("syntax/morphosyntax/postpositive_participle.rs");
include!("syntax/morphosyntax/expanded_participle.rs");
include!("syntax/morphosyntax/relative_pronoun.rs");
include!("syntax/relative_clauses/fronted.rs");
include!("syntax/relative_clauses/role.rs");
include!("syntax/relative_clauses/model.rs");
include!("syntax/relative_clauses/coordination.rs");
include!("syntax/relative_clauses/nested_preposition.rs");
include!("syntax/morphosyntax/subject_predicate_relations.rs");
include!("syntax/morphosyntax/subject_predicate_recovered.rs");
include!("syntax/morphosyntax/subject_predicate_bounded.rs");
include!("syntax/morphosyntax/subject_predicate_postpositive_possessive.rs");
include!("syntax/morphosyntax/subject_predicate_pronoun_span.rs");
include!("syntax/morphosyntax/subject_predicate_appositive.rs");
include!("syntax/morphosyntax/quantified_subject.rs");
include!("syntax/morphosyntax/subject_predicate_roles.rs");
include!("syntax/morphosyntax/subject_predicate_copula.rs");
include!("syntax/morphosyntax/subject_predicate_context.rs");
include!("syntax/morphosyntax/subject_predicate_builder.rs");
include!("syntax/morphosyntax/subject_predicate_postposed.rs");
include!("syntax/morphosyntax/subject_predicate_postposed_modified.rs");
include!("syntax/morphosyntax/subject_predicate_preposed_modified.rs");
include!("syntax/morphosyntax/subject_predicate_genitive_dependent.rs");
include!("syntax/morphosyntax/subject_predicate_order_expanded.rs");
include!("syntax/morphosyntax/preposition_relations.rs");
include!("syntax/morphosyntax/numeral_relations.rs");
include!("syntax/agreement_graph/coordination.rs");
include!("syntax/agreement_graph/prepositional_subject.rs");
include!("syntax/agreement_graph/model.rs");
include!("syntax/coordination/model.rs");
include!("syntax/coordination/series_model.rs");
include!("syntax/coordination/series_builder.rs");
include!("syntax/coordination/series_predicate_context.rs");
include!("syntax/coordination/inference.rs");
include!("syntax/nominal_reference/model.rs");
include!("syntax/nominal_reference/collect.rs");
include!("syntax/nominal_reference/resolution.rs");
include!("syntax/nominal_reference/retarget.rs");
include!("syntax/nominal_reference/fronted_edge.rs");
include!("syntax/nominal_reference/tests.rs");
include!("syntax/coordination/clause_link_model.rs");
include!("syntax/coordination/clause_links.rs");
include!("syntax/coordination/clause_subjects.rs");
include!("syntax/coordination/clause_common_element.rs");
include!("syntax/coordination/clause_common_subordinate.rs");
include!("syntax/coordination/builders.rs");
include!("syntax/coordination/phraseology.rs");
include!("syntax/disambiguation/model.rs");
include!("syntax/disambiguation/constraints.rs");
include!("syntax/disambiguation/preposition_and_lexical.rs");
include!("syntax/disambiguation/modifier_agreement.rs");
include!("syntax/disambiguation/subject_predicate.rs");
include!("syntax/disambiguation/relative_pronoun_subject.rs");
include!("syntax/disambiguation/relative_pronoun_object.rs");
include!("syntax/disambiguation/verb_government.rs");
include!("syntax/disambiguation/adjective_government.rs");
include!("syntax/disambiguation/numeral_government.rs");
include!("syntax/disambiguation/compound_numeral.rs");
include!("syntax/punctuation/slot_model.rs");
include!("syntax/punctuation/slot_evidence.rs");
include!("syntax/punctuation/coordination_slots.rs");
include!("syntax/punctuation/slots.rs");
include!("syntax/introductory/model.rs");
include!("syntax/introductory/builder.rs");
include!("syntax/document_context/model.rs");
include!("syntax/document_context/terms.rs");
include!("syntax/document_context/abbreviations.rs");
include!("syntax/document_context/glossary.rs");
include!("syntax/document_context/structure.rs");
include!("syntax/document_context/metalinguistic.rs");
include!("syntax/government_frames/model.rs");
include!("syntax/government_frames/model_ref.rs");
include!("syntax/government_frames/verb.rs");
include!("syntax/government_frames/relative_ownership.rs");
include!("syntax/government_frames/verb_recipient.rs");
include!("syntax/government_frames/verb_adjunct.rs");
include!("syntax/government_frames/verb_negation.rs");
include!("syntax/government_frames/subject_guard.rs");
include!("syntax/government_frames/adjective.rs");
include!("syntax/government_frames/noun.rs");
include!("syntax/government_frames/verb_case.rs");
include!("syntax/proof/agreement_builders.rs");
include!("syntax/proof/builders.rs");
include!("syntax/proof/document_builders.rs");
include!("syntax/diagnostic_ledger/model.rs");
include!("syntax/clauses/candidates.rs");
include!("syntax/clauses/cores.rs");
include!("syntax/clauses/coordinated_cores.rs");
include!("syntax/clauses/zero_copula_core_projection.rs");
include!("syntax/zero_copula/model.rs");
include!("syntax/zero_copula/builder.rs");
include!("syntax/clauses/dependency_graph.rs");
include!("syntax/clauses/dependency_links.rs");
include!("syntax/clauses/dependency_junctions.rs");
include!("syntax/clauses/dependency_refinement.rs");
include!("syntax/clauses/dependency_hierarchy.rs");
include!("syntax/clauses/subject_context.rs");
include!("syntax/constructions/model.rs");
include!("syntax/rule_contracts/model.rs");
include!("syntax/tests_rule_contracts.rs");
include!("syntax/facts/store.rs");
include!("syntax/facts/accessors.rs");
include!("syntax/punctuation/safe_zones.rs");
include!("syntax/clauses/boundaries.rs");
include!("syntax/sentences/segmentation_helpers.rs");
include!("syntax/clauses/markers.rs");
include!("syntax/clauses/link_map.rs");
include!("syntax/tests.rs");
include!("syntax/tests_linguistic_layers.rs");
include!("syntax/tests_coordination_series.rs");
include!("syntax/tests_prepositional_scope.rs");
include!("syntax/tests_attributive_role_projection.rs");
include!("syntax/tests_introductory.rs");
include!("syntax/tests_clause_common_introductory.rs");
include!("syntax/tests_clause_cores.rs");
include!("syntax/tests_clause_dependency_graph.rs");
include!("syntax/tests_clause_dependency_refinement.rs");
include!("syntax/tests_clause_hierarchy.rs");
include!("syntax/tests_zero_copula.rs");
include!("syntax/tests_clause_coordination.rs");
include!("syntax/tests_relative_participle.rs");
include!("syntax/tests_relative_disambiguation.rs");
include!("syntax/tests_relative_coordination.rs");
include!("syntax/tests_fronted_relative.rs");
include!("syntax/tests_quantified_indeclinable.rs");
include!("syntax/tests_coordination_subject.rs");
include!("syntax/tests_verb_government.rs");
include!("syntax/tests_verb_government_recipient.rs");
include!("syntax/tests_adjective_government_subject_guard.rs");
include!("syntax/tests_verb_government_negation.rs");
include!("syntax/tests_subject_predicate_person.rs");
include!("syntax/tests_subject_predicate_bounded.rs");
include!("syntax/tests_diagnostic_ledger.rs");
include!("syntax/tests_disambiguation.rs");
