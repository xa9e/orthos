use std::cmp::Reverse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixAssimilationSuggestion {
    pub actual_prefix: String,
    pub expected_prefix: String,
    pub remainder: String,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixInitialIYShiftSuggestion {
    pub prefix: String,
    pub base: String,
    pub replacement: String,
}

pub fn prefix_initial_i_y_suggestion(word: &str) -> Option<PrefixInitialIYShiftSuggestion> {
    RussianDerivationModel::seed().prefix_initial_i_y_suggestion(word)
}

pub fn prefix_final_z_s_suggestion(word: &str) -> Option<PrefixAssimilationSuggestion> {
    RussianDerivationModel::seed().prefix_final_z_s_suggestion(word)
}

impl RussianDerivationModel {
    pub fn prefix_initial_i_y_suggestion(&self, word: &str) -> Option<PrefixInitialIYShiftSuggestion> {
        let lower = lower_ru(word);
        // Lexicalized exception to the general shift: взимать and its forms.
        if lower.starts_with("взим") {
            return None;
        }

        if self
            .matching_prefixes(&lower, PrefixOrthographyBehavior::PreserveInitialI)
            .into_iter()
            .any(|prefix| {
                lower
                    .strip_prefix(prefix.form)
                    .is_some_and(|base| base.starts_with('и'))
            })
        {
            return None;
        }

        for prefix in self.matching_prefixes(&lower, PrefixOrthographyBehavior::ShiftInitialIToY) {
            let Some(candidate_base) = lower.strip_prefix(prefix.form) else {
                continue;
            };
            if !candidate_base.starts_with('и') {
                continue;
            }
            let Some(proof) = self.prove_prefix_base_boundary(
                &lower,
                prefix,
                PrefixBaseEvidence::DirectInitialIYRoot,
            ) else {
                continue;
            };
            let base = proof.base_parse.surface;
            let Some(rest) = base.strip_prefix('и') else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            let replacement = format!("{}ы{rest}", proof.prefix.form);
            return Some(PrefixInitialIYShiftSuggestion {
                prefix: proof.prefix.form,
                base,
                replacement,
            });
        }
        None
    }

    pub fn prefix_final_z_s_suggestion(&self, word: &str) -> Option<PrefixAssimilationSuggestion> {
        let lower = lower_ru(word);
        for actual in self.matching_prefixes(&lower, PrefixOrthographyBehavior::FinalZsAlternation) {
            let Some(opposite) = self.z_s_counterpart(actual) else {
                continue;
            };
            let remainder = lower.strip_prefix(actual.form)?;
            let Some(first) = remainder.chars().next() else {
                continue;
            };
            let Some(expected) = expected_prefix(actual, opposite, first) else {
                continue;
            };
            if expected.form == actual.form {
                continue;
            }
            let base = lower.strip_prefix(actual.form)?;
            let evidence = if self.inventory().roots.iter().any(|root| {
                root.tags.contains(&"z_s_assimilation_base") && base.starts_with(root.form)
            }) {
                PrefixBaseEvidence::DirectZsAssimilationRoot
            } else {
                PrefixBaseEvidence::KnownBase
            };
            let Some(proof) = self.prove_prefix_base_boundary(&lower, actual, evidence) else {
                continue;
            };
            let Some(root) = proof.base_parse.root() else {
                continue;
            };
            if root.tags.contains(&"proper_root") {
                continue;
            }
            let proven_remainder = proof.base_parse.surface;
            return Some(PrefixAssimilationSuggestion {
                actual_prefix: proof.prefix.form,
                expected_prefix: expected.form.to_owned(),
                remainder: proven_remainder.clone(),
                replacement: format!("{}{proven_remainder}", expected.form),
            });
        }
        None
    }

    fn matching_prefixes<'a>(
        &'a self,
        word: &str,
        behavior: PrefixOrthographyBehavior,
    ) -> Vec<&'a MorphemeEntry> {
        let mut matches = self
            .inventory()
            .prefixes
            .iter()
            .filter(|prefix| prefix.has_prefix_behavior(behavior) && word.starts_with(prefix.form))
            .collect::<Vec<_>>();
        matches.sort_by_key(|prefix| Reverse(prefix.form.len()));
        matches
    }

    fn z_s_counterpart<'a>(&'a self, prefix: &MorphemeEntry) -> Option<&'a MorphemeEntry> {
        let counterpart = if let Some(stem) = prefix.form.strip_suffix('з') {
            format!("{stem}с")
        } else {
            let stem = prefix.form.strip_suffix('с')?;
            format!("{stem}з")
        };
        self.inventory().prefixes.iter().find(|candidate| {
            candidate.form == counterpart
                && candidate.has_prefix_behavior(PrefixOrthographyBehavior::FinalZsAlternation)
        })
    }
}

fn expected_prefix<'a>(
    actual: &'a MorphemeEntry,
    opposite: &'a MorphemeEntry,
    next: char,
) -> Option<&'a MorphemeEntry> {
    if is_voiceless_consonant(next) {
        Some(if ends_with_s(actual.form) { actual } else { opposite })
    } else if is_voiced_consonant(next) || is_vowel(next) {
        Some(if ends_with_z(actual.form) { actual } else { opposite })
    } else {
        None
    }
}

fn ends_with_s(value: &str) -> bool {
    value.ends_with('с')
}

fn ends_with_z(value: &str) -> bool {
    value.ends_with('з')
}

fn is_vowel(ch: char) -> bool {
    matches!(ch, 'а' | 'е' | 'ё' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я')
}

fn is_voiceless_consonant(ch: char) -> bool {
    matches!(ch, 'к' | 'п' | 'с' | 'т' | 'ф' | 'х' | 'ц' | 'ч' | 'ш' | 'щ')
}

fn is_voiced_consonant(ch: char) -> bool {
    matches!(ch, 'б' | 'в' | 'г' | 'д' | 'ж' | 'з' | 'й' | 'л' | 'м' | 'н' | 'р')
}
