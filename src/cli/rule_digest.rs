fn rule_corpus_sha256(corpus: &Corpus) -> Result<String> {
    use sha2::Digest as _;

    let mut rules = corpus.rules().iter().collect::<Vec<_>>();
    rules.sort_by_key(|rule| rule.id.to_string());
    let serialized = serde_json::to_vec(&rules).context("failed to serialize rule corpus for digest")?;
    let digest = sha2::Sha256::digest(serialized);
    Ok(format!("{digest:x}"))
}
