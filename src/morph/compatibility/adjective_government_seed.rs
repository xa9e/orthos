fn parse_adjective_government_seed_line(
    line_number: usize,
    line: &str,
) -> Result<AdjectiveGovernment, AdjectiveGovernmentSeedError> {
    let columns = line.split('\t').collect::<Vec<_>>();
    if columns.len() != 6 {
        return Err(AdjectiveGovernmentSeedError::new(
            line_number,
            format!("expected 6 tab-separated columns, got {}", columns.len()),
        ));
    }

    let lemma = required_adjective_government_column(line_number, columns[0], "lemma")?;
    let complement_kind =
        required_adjective_government_column(line_number, columns[1], "complement_kind")?;
    let preposition = columns[2].trim();
    let cases = parse_adjective_government_cases(line_number, columns[3])?;
    let source_id = required_adjective_government_column(line_number, columns[4], "source_id")?;
    let note = required_adjective_government_column(line_number, columns[5], "note")?;

    let mut government = match complement_kind {
        "direct_object" if preposition.is_empty() => AdjectiveGovernment::new(lemma, cases),
        "direct_object" => {
            return Err(AdjectiveGovernmentSeedError::new(
                line_number,
                "direct_object must not specify a preposition",
            ));
        }
        "prepositional_object" if preposition.is_empty() => {
            return Err(AdjectiveGovernmentSeedError::new(
                line_number,
                "prepositional_object requires a preposition",
            ));
        }
        "prepositional_object" => {
            AdjectiveGovernment::new_prepositional(lemma, preposition, cases)
        }
        other => {
            return Err(AdjectiveGovernmentSeedError::new(
                line_number,
                format!("unsupported complement kind `{other}`"),
            ));
        }
    }
    .ok_or_else(|| {
        AdjectiveGovernmentSeedError::new(line_number, "invalid adjective government entry")
    })?;
    government.source_id = Some(SourceId::new(source_id));
    government.note = Some(note.to_owned());
    Ok(government)
}

fn parse_adjective_government_cases(
    line_number: usize,
    raw: &str,
) -> Result<BTreeSet<Case>, AdjectiveGovernmentSeedError> {
    let mut cases = BTreeSet::new();
    for value in raw.split('|').map(str::trim).filter(|value| !value.is_empty()) {
        let Some(case) = Case::parse(value) else {
            return Err(AdjectiveGovernmentSeedError::new(
                line_number,
                format!("unknown case {value:?}"),
            ));
        };
        cases.insert(case);
    }
    if cases.is_empty() {
        return Err(AdjectiveGovernmentSeedError::new(
            line_number,
            "empty cases column",
        ));
    }
    Ok(cases)
}

fn required_adjective_government_column<'a>(
    line_number: usize,
    value: &'a str,
    name: &str,
) -> Result<&'a str, AdjectiveGovernmentSeedError> {
    let value = value.trim();
    if value.is_empty() {
        Err(AdjectiveGovernmentSeedError::new(
            line_number,
            format!("empty {name} column"),
        ))
    } else {
        Ok(value)
    }
}
