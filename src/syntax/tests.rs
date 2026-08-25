#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tokenize;
    use std::collections::{BTreeSet, HashSet};

    include!("tests/sentences_punctuation.rs");
    include!("tests/candidate_extraction.rs");
    include!("tests/numeral_relations.rs");
    include!("tests/quantity_ranges.rs");
    include!("tests/attributive_a.rs");
    include!("tests/attributive_b.rs");
    include!("tests/subject_clause.rs");
    include!("tests/document_relations.rs");
}
