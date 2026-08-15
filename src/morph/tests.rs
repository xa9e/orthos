#[cfg(test)]
mod tests {
    use super::*;

    fn first(lexicon: &MorphLexicon, token: &str) -> MorphAnalysis {
        lexicon
            .analyze(token)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("missing analysis for {token}"))
    }

    include!("tests/lexicon_core.rs");
    include!("tests/technical_lexicon.rs");
    include!("tests/agreement_government.rs");
    include!("tests/clitics_cache.rs");
    include!("tests/compatibility_models.rs");
    include!("tests/verb_government.rs");
}
