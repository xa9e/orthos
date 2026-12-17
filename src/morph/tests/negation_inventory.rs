/// Productive-template stress test, not precision on independently authored text.
/// Derive the input inventory from the full RLM2 stream, independently of the
/// indexed lookups exercised by the detector. Do not ship the inventory itself.
#[test]
#[ignore = "slow OpenCorpora inventory sweep; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn opencorpora_negation_inventory() -> anyhow::Result<()> {
    use crate::{CheckOptions, Checker, Corpus, Profile, RuleId};
    use std::io::Read;

    let path = PathBuf::from(std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache"));
    let morph = IndexedMorphAnalyzer::open(&path, false, 128)?;
    assert!(morph.has_large_opencorpora());
    let checker = Checker::with_morph_analyzer(Corpus::load_embedded()?, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new("ru.orthography.ne_with_common_verbs")?);
    let check = |word: &str| checker.check_with_options(&format!("ты {word}"), &options);

    // RLM2 has one key per folded surface, not one per lemma or analysis.
    let mut reader = io::BufReader::with_capacity(CACHE_IO_BUFFER_BYTES, fs::File::open(&path)?);
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;
    assert_eq!(&magic, b"RLM2");
    let mut second_person = BTreeSet::new();
    let mut known_ne = BTreeSet::new();
    let mut protected_verbs = 0;
    let keys = read_u32(&mut reader, &path)?;
    for _ in 0..keys {
        let key = read_str(&mut reader, &path)?;
        let count = read_u32(&mut reader, &path)? as usize;
        let is_target = ["ешь", "ишь", "ешься", "ишься"]
            .iter()
            .any(|suffix| key.ends_with(suffix));
        if !is_target && !key.starts_with("не") {
            skip_analysis_records(&mut reader, count, &path)?;
            continue;
        }
        let analyses = read_analysis_records(&mut reader, count, &path)?;
        if key.starts_with("не") {
            known_ne.insert(key.clone());
            if analyses
                .iter()
                .any(|a| matches!(a.pos, PartOfSpeech::Verb | PartOfSpeech::Gerund))
            {
                assert!(check(&key)?.issues().is_empty(), "split known word: {key}");
                protected_verbs += 1;
            }
        }
        if is_target
            && analyses.iter().any(|a| {
                a.pos == PartOfSpeech::Verb
                    && a.has("2per")
                    && a.has("sing")
                    && a.has("indc")
                    && (a.has("pres") || a.has("futr"))
            })
        {
            second_person.insert(key);
        }
    }

    let (mut recovered, mut abstained, mut competing) = (0, 0, 0);
    for verb in &second_person {
        let stem = verb.strip_suffix("ся").unwrap_or(verb);
        let raw = format!(
            "не{}{}",
            stem.strip_suffix('ь').unwrap(),
            &verb[stem.len()..]
        );
        let checked = check(&raw)?;
        if known_ne.contains(&raw) || known_ne.contains(&format!("не{verb}")) {
            assert!(checked.issues().is_empty(), "split competing whole: {raw}");
            competing += 1;
            continue;
        }
        match checked.issues() {
            [] => abstained += 1,
            [issue] => {
                assert_eq!(
                    issue.span,
                    crate::Span::new("ты ".len(), "ты ".len() + raw.len())
                );
                assert_eq!(
                    issue.replacement.as_deref(),
                    Some(format!("не {verb}").as_str())
                );
                assert!(issue.proof.as_ref().is_some_and(|p| p.is_review_only()));
                recovered += 1;
            }
            issues => panic!("competing suggestions for {raw}: {issues:?}"),
        }
    }
    println!(
        "RLM2 keys={keys}; synthetic 2sg={}; exact={recovered}; abstained={abstained}; protected whole competitors={competing}; protected known verbs/gerunds={protected_verbs}",
        second_person.len(),
    );
    // Reject vacuous runs and a silent return to a list of isolated patches.
    assert!(recovered > 10_000 && competing > 0 && protected_verbs > 0);
    Ok(())
}
