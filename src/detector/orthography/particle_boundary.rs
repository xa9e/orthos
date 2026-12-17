// Particle boundaries are a different channel from arbitrary spelling edits.
// There is exactly one possible split point and at most one letter operation.
// A plausible alternative split/whole word vetoes the combined search.
include!("particle_keyboard.rs");

fn productive_boundary_candidate(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> std::result::Result<Option<String>, ()> {
    use crate::morph::{Grammeme, Mood, Tense, VerbForm, proven_second_singular};

    if !(10..=48).contains(&surface.len())
        || !surface.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || !ctx.morph.has_large_opencorpora()
        || !ctx.analysis.raw_surface_readings(surface).is_empty()
    {
        return Ok(None);
    }

    // Each checked Russian letter occupies two bytes; both particles
    // occupy four. Never search arbitrary splits or fix both halves.
    let (raw, tail) = surface.split_at(surface.len() - "ли".len());
    let Some(particle) = intended_particle(tail) else {
        return Ok(None);
    };
    let mistyped_tail = tail != particle;
    if mistyped_tail
        && (particle_verb_stem(raw, particle).is_none() || !ctx.morph.analyze(tail).is_empty())
    {
        // «сваришьщи» could be «сваришь щи», not «сваришь ли».
        return Ok(None);
    }

    // Only restore final devoicing inside a licensed fixed expression, or
    // the 2sg soft sign. In particular, never search all substitutions of
    // «врят»: equally close «врут» and «врёт» are not a voicing confusion.
    let mut restored = if !mistyped_tail && particle == "ли" {
        li_adverb(raw)
            .filter(|&word| word != raw)
            .map(str::to_owned)
            .or_else(|| crate::morph::restore_second_singular_soft_sign(raw))
    } else {
        None
    };
    let raw_readings = ctx.morph.analyze(raw);
    if restored.is_some() && !raw_readings.is_empty() {
        return Err(());
    }
    if !mistyped_tail && restored.is_none() && raw_readings.is_empty() {
        restored = adjacent_particle_host(ctx.morph, raw, particle)?;
    }
    let host = restored.as_deref().unwrap_or(raw);
    let readings = if restored.is_some() {
        ctx.morph.analyze(host)
    } else {
        raw_readings
    };
    if (mistyped_tail || restored.is_some())
        && !ctx.morph.analyze(&format!("{host}{particle}")).is_empty()
    {
        return Err(());
    }
    if readings.is_empty() {
        return Ok(None);
    }
    if readings.iter().any(|a| {
        a.has_grammeme(Grammeme::ProperName)
            || a.has_grammeme(Grammeme::Abbreviation)
            || (host.contains('ё') && lower_ru(&a.form) != host)
            || ["Erro", "Dist", "Arch", "Slng"]
                .iter()
                .any(|tag| a.has(tag))
    }) {
        return Err(());
    }

    let finite = |a: &crate::morph::MorphAnalysis| {
        a.pos == PartOfSpeech::Verb
            && a.features.mood == Some(Mood::Indicative)
            && matches!(a.features.verb_form, None | Some(VerbForm::Finite))
    };
    let confirmed = match particle {
        "ли" if li_adverb(host) == Some(host) => readings
            .iter()
            .all(|a| a.pos == PartOfSpeech::Adverb && a.lemma == host),
        // A short neuter adjective reading (нужно) may coexist with a
        // predicative reading. It has the same boundary, but cannot prove it.
        "ли" if host.ends_with("но") => {
            readings
                .iter()
                .any(|a| a.is_opencorpora() && a.pos == PartOfSpeech::Predicative)
                && readings.iter().all(|a| {
                    a.pos == PartOfSpeech::Predicative
                        || (a.pos == PartOfSpeech::Adjective && a.has("ADJS") && a.has("neut"))
                        || (a.pos == PartOfSpeech::Conjunction && a.has("Prnt"))
                })
        }
        "ли" => proven_second_singular(host, &readings),
        "бы" => {
            let stem = host
                .strip_suffix("ся")
                .or_else(|| host.strip_suffix("сь"))
                .unwrap_or(host);
            // Don't generalize devoicing here: even «мок» and «мог» are
            // both finite past verbs. Require an overt past -л- instead.
            host.len() >= 8
                && ["л", "ла", "ли", "ло"].iter().any(|s| stem.ends_with(s))
                && readings
                    .iter()
                    .all(|a| finite(a) && a.features.tense == Some(Tense::Past))
        }
        _ => unreachable!(),
    };
    if !confirmed {
        // E.g. «врутли» has an exact finite host. Do not let an unrelated
        // one-letter spelling candidate win just because this rule abstains.
        return if readings.iter().any(finite) {
            Err(())
        } else {
            Ok(None)
        };
    }
    if !readings.iter().any(|a| a.is_opencorpora())
        || !ctx
            .morph
            .analyze(particle)
            .iter()
            .any(|a| a.is_opencorpora() && a.pos == PartOfSpeech::Particle && a.form == particle)
        || !ctx.morph.has_large_opencorpora()
    {
        return Err(());
    }
    Ok(Some(format!("{host} {particle}")))
}

// These are normative adverb hosts, not misspelling aliases. Match an
// unchanged host or only the paired consonant at its right boundary.
fn li_adverb(host: &str) -> Option<&'static str> {
    let (index, last) = host.char_indices().next_back()?;
    ["вряд", "навряд"].into_iter().find(|&target| {
        target == host
            || paired_voicing_consonant(last)
                .is_some_and(|c| target.strip_suffix(c) == Some(&host[..index]))
    })
}

#[cfg(test)]
mod particle_boundary_tests {
    use super::*;
    use crate::morph::{IndexedMorphAnalyzer, MorphLexicon};

    fn candidate(model: &dyn MorphAnalyzer, word: &str) -> std::result::Result<Option<String>, ()> {
        let analysis = AnalysisContext::new(word, model);
        productive_boundary_candidate(&DetectorContext::new(&analysis), word)
    }

    #[test]
    fn partial_data_cannot_prove_a_boundary_even_with_valid_source_ids() {
        let partial = MorphLexicon::parse_tsv(
            "вряд\tвряд\tADVB\tADVB\t\t\topencorpora\n\
             ли\tли\tPRCL\tPRCL\t\t\topencorpora\n",
        );
        assert!(partial.analyze("вряд")[0].is_opencorpora());
        for word in [
            "врятли",
            "врядли",
            "можноли",
            "позвонилбы",
            "знаешьои",
            "позвлнилбы",
        ] {
            assert_eq!(candidate(&partial, word), Ok(None));
        }
    }

    #[test]
    #[ignore = "requires indexed OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
    fn boundaries_are_productive_without_exact_typo_maps() {
        let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
        // Direct generator call: no YAML aliases. Evict after one hit in one
        // run; don't retain even a single generated lookup in the other.
        for (supplement, limit) in [(false, 0), (true, 1)] {
            let model = IndexedMorphAnalyzer::open(&path, supplement, limit).unwrap();
            assert!(model.has_large_opencorpora());
            for (source, expected) in [
                ("врятли", "вряд ли"),
                ("наврятли", "навряд ли"),
                ("врядли", "вряд ли"),
                ("наврядли", "навряд ли"),
                ("можноли", "можно ли"),
                ("нужноли", "нужно ли"),
                ("знаешьли", "знаешь ли"),
                ("ответишьли", "ответишь ли"),
                ("сможешли", "сможешь ли"),
                ("согласишсяли", "согласишься ли"),
                ("пойдёшли", "пойдёшь ли"),
                ("пойдешли", "пойдешь ли"),
                ("ответилбы", "ответил бы"),
                ("передумалабы", "передумала бы"),
                ("случилосьбы", "случилось бы"),
                ("проверилибы", "проверили бы"),
                ("позвлнилбы", "позвонил бы"),
                ("смлжешьли", "сможешь ли"),
                ("помлглибы", "помогли бы"),
                ("передумалибв", "передумали бы"),
                ("придёшьлт", "придёшь ли"),
                ("согласилсялы", "согласился бы"),
            ] {
                assert_eq!(
                    candidate(&model, source),
                    Ok(Some(expected.to_owned())),
                    "{source}"
                );
                assert_eq!(candidate(&model, expected), Ok(None));
            }
            for source in ["могли", "грабли", "столбы", "умели", "сказали"]
            {
                assert!(!model.analyze(source).is_empty());
                assert_eq!(candidate(&model, source), Ok(None), "{source}");
            }
            for source in ["врутли", "врётли", "мокбы", "смокбы", "читаюбы"]
            {
                assert_eq!(candidate(&model, source), Err(()), "{source}");
            }
            for source in [
                "врут ли",
                "врёт ли",
                "вратли",
                "врёт",
                "сегоднябы",
                "ответилпы",
                "замктилбы",    // two valid neighbours: заметил and замутил
                "провкрилибы",  // проверили and проварили
                "сваришьщи",    // valid noun after the split
                "расскажешьди", // valid particle after the split
                "ответишьбв",   // wrong mood/tense for «бы»
                "ответилои",    // not second-person singular
                "смлжешьои",    // never repair two letters
                "сможешои",     // nor a missing soft sign and a key miss
                "сможёшьои",    // never quietly change ё
                "вернкшьсяли",  // would require changing the ending
                "розвонилбы",   // no prefix guesses
                "вяртли",
                "врядели",
                "котли",
                "домабы",
                "сможёшли",
                "сможеш_ли",
                "вряТли",
                "врятли1",
                "заинтересуешьсялибо",
            ] {
                assert!(
                    candidate(&model, source).ok().flatten().is_none(),
                    "{source}"
                );
            }
            model.check_health().unwrap();
        }
    }
}
