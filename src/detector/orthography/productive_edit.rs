// A local, review-only proposal channel. This is NOT unrestricted radius-one
// correction: in particular one surviving dictionary neighbour does not make
// a colloquial word or the unfinished tail of a chat message incorrect.
//
// Only a small set of edits can propose. Some more edits (notably finishing
// the word) can only veto. Distinct matching *surfaces*, not the number or
// order of readings, determine competition. The caller owns span/case guards,
// per-document deduplication and the request budget.
const PRODUCTIVE_EDIT_PROBES: usize = 128;

struct EditSearch<'a> {
    morph: &'a dyn MorphAnalyzer,
    source: &'a str,
    scratch: String,
    left: usize,
    found: Option<(usize, SpellingCandidate)>,
}

impl EditSearch<'_> {
    fn probe(
        &mut self,
        index: usize,
        remove: usize,
        add: &[char],
        operation: Option<SpellingEditKind>,
    ) -> std::result::Result<(), ()> {
        // Eligibility checks every input letter is a two-byte Russian character.
        // Keep one reusable buffer; generated misses never enter a text cache.
        let s = &mut self.scratch;
        s.clear();
        s.push_str(&self.source[..2 * index]);
        s.extend(add);
        s.push_str(&self.source[2 * (index + remove)..]);
        if s == self.source || self.found.as_ref().is_some_and(|(_, c)| c.surface == *s) {
            return Ok(());
        }
        self.left = self.left.checked_sub(1).ok_or(())?;
        let readings = self.morph.analyze(s);
        if readings.is_empty() {
            return Ok(());
        }
        let kind = operation.ok_or(())?;
        if self.found.is_some() || !eligible_edit_readings(s, &readings) {
            return Err(());
        }
        self.found = Some((
            index,
            SpellingCandidate {
                surface: s.clone(),
                kind,
            },
        ));
        Ok(())
    }
}

fn eligible_edit_readings(surface: &str, readings: &[crate::morph::MorphAnalysis]) -> bool {
    use crate::morph::Grammeme;
    let mut ordinary = false;
    for reading in readings {
        // A project-only supplement can block an edit, but cannot license it.
        if reading.has_grammeme(Grammeme::ProperName)
            || reading.has_grammeme(Grammeme::Abbreviation)
            || ["Erro", "Dist", "Arch", "Slng"]
                .iter()
                .any(|tag| reading.has(tag))
        {
            return false;
        }
        if !reading.is_opencorpora() {
            continue;
        }
        // Preserve the user's е/ё convention at every unedited position.
        // A folded lookup must not silently change an explicit ё elsewhere.
        let mut letters = surface.chars();
        if !lower_ru(&reading.form).chars().all(|ch| {
            letters
                .next()
                .is_some_and(|c| c == ch || (ch == 'ё' && c == 'е'))
        }) || letters.next().is_some()
        {
            return false;
        }
        ordinary |= matches!(
            reading.pos,
            PartOfSpeech::Noun
                | PartOfSpeech::Adjective
                | PartOfSpeech::Verb
                | PartOfSpeech::Participle
                | PartOfSpeech::Gerund
                | PartOfSpeech::Adverb
                | PartOfSpeech::Comparative
                | PartOfSpeech::Predicative
        );
    }
    ordinary
}

fn productive_edit_candidate(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> std::result::Result<Option<SpellingCandidate>, ()> {
    if !ctx.morph.has_large_opencorpora()
        || !(14..=40).contains(&surface.len())
        || !surface.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || surface.starts_with("не")
        || !ctx.analysis.raw_surface_readings(surface).is_empty()
    {
        return Ok(None);
    }
    let letters: Vec<_> = surface.chars().collect();
    let n = letters.len();
    let mut search = EditSearch {
        morph: ctx.morph,
        source: surface,
        scratch: String::with_capacity(surface.len() + 8),
        left: PRODUCTIVE_EDIT_PROBES,
        found: None,
    };
    use SpellingEditKind::{ExtraLetter, MissingLetter, Substitution, Transposition};
    for (i, &c) in letters.iter().enumerate() {
        // Do not infer inflections or append the final letter as the user types.
        let internal = i + 2 < n;
        let next = letters.get(i + 1).copied();
        let replacement = match c {
            'о' => Some('а'),
            'а' => Some('о'),
            'е' => Some('и'),
            'и' => Some('е'),
            'ъ' => Some('ь'),
            'ь' => Some('ъ'),
            _ => paired_voicing_consonant(c),
        };
        if let Some(r) = replacement {
            search.probe(i, 1, &[r], internal.then_some(Substitution))?;
        }
        if let Some(d) = next.filter(|&d| d != c) {
            search.probe(i, 2, &[d, c], internal.then_some(Transposition))?;
        }
        if !internal {
            continue;
        }
        // Unrestricted deletion would turn пересборки into переборки or
        // сиводня into сводня. Only a spurious soft sign in fixed clusters
        // or an extra в before ств is evidence enough to offer a deletion.
        if (i > 0
            && c == 'ь'
            && matches!(
                (letters[i - 1], letters[i + 1]),
                ('ч' | 'щ', 'к' | 'н') | ('н' | 'р', 'ч' | 'щ')
            ))
            || (c == 'в' && letters[i + 1..].starts_with(&['с', 'т', 'в']))
        {
            search.probe(i, 1, &[], Some(ExtraLetter))?;
        }
        // Missing double consonants and a few common silent/soft-letter
        // environments. No insertion of the entire alphabet at every gap.
        if "бвгджзклмнпрстфц".contains(c) && next != Some(c) && (i == 0 || letters[i - 1] != c)
        {
            search.probe(i + 1, 0, &[c], Some(MissingLetter))?;
        }
        let missing: &[char] = match (c, letters[i + 1]) {
            ('с', 'н') => &['т'],
            ('з', 'н') => &['д'],
            ('с', 'т') => &['в'],
            ('л', 'н' | 'ш' | 'с' | 'ц' | 'ч' | 'к' | 'з') => &['ь'],
            ('н' | 'т' | 'с' | 'д' | 'в' | 'р' | 'б' | 'з', 'я' | 'ю' | 'е' | 'ё') => {
                &['ь', 'ъ']
            }
            ('у', 'с') => &['в', 'й'],
            ('е', 'с') => &['т'],
            _ => &[],
        };
        for &ch in missing {
            search.probe(i + 1, 0, &[ch], Some(MissingLetter))?;
        }
    }

    // Second stage only on a hit. Check a wider vowel neighbourhood around
    // the edit, and veto *any* one-letter completion of the original token.
    if let Some((index, candidate)) = &search.found {
        let pivot = *index;
        let kind = candidate.kind;
        for i in 0..n {
            search.probe(i, 1, &[], None)?;
        }
        // A transposition can also be a missing letter (промжете,
        // разработчки). In particular, look for vowel gaps and the start
        // of a participial suffix after the suspected swap.
        if kind == Transposition {
            for ch in "аеиоуыюя".chars() {
                search.probe(pivot + 1, 0, &[ch], None)?;
            }
            if SINGLE_SUBSTITUTION_VOWELS.contains(&letters[pivot + 1]) {
                for ch in "вгдклмнрст".chars() {
                    search.probe(pivot + 2, 0, &[ch], None)?;
                }
            }
        }
        for (i, letter) in letters
            .iter()
            .enumerate()
            .take(pivot + 2)
            .skip(pivot.saturating_sub(1))
        {
            if SINGLE_SUBSTITUTION_VOWELS.contains(letter) {
                for &vowel in SINGLE_SUBSTITUTION_VOWELS {
                    if vowel != 'ё' {
                        search.probe(i, 1, &[vowel], None)?;
                    }
                }
            }
        }
        // Common continuations of verb and adjective stems.
        for suffix in [
            &['а', 'т', 'ь'][..],
            &['в', 'а', 'т', 'ь'],
            &['к', 'а'],
            &['а', 'н', 'и', 'е'],
            &['н', 'е', 'е'],
        ] {
            search.probe(n, 0, suffix, None)?;
        }
        for ch in 'а'..='я' {
            search.probe(n, 0, &[ch], None)?;
        }
    }
    if !ctx.morph.has_large_opencorpora() {
        return Err(());
    }
    Ok(search.found.map(|(_, c)| c))
}

#[cfg(test)]
mod productive_edit_tests {
    use super::*;
    use crate::morph::{IndexedMorphAnalyzer, MorphAnalysis, MorphLexicon};

    fn find(model: &dyn MorphAnalyzer, word: &str) -> Option<(String, SpellingEditKind)> {
        let analysis = AnalysisContext::new(word, model);
        let ctx = DetectorContext::new(&analysis);
        productive_edit_candidate(&ctx, word)
            .ok()
            .flatten()
            .map(|c| (c.surface, c.kind))
    }

    #[test]
    fn productive_edits_are_not_licensed_by_the_demo() {
        let model = MorphLexicon::demo();
        for word in [
            "олгоритм",
            "докумнеты",
            "обстрактно",
            "программист",
            "чисто",
        ] {
            assert_eq!(find(&model, word), None);
        }
    }

    #[test]
    fn productive_edit_budget_never_returns_a_partial_winner() {
        #[derive(Debug)]
        struct One;
        impl MorphAnalyzer for One {
            fn analyze(&self, s: &str) -> Vec<MorphAnalysis> {
                panic!("unexpected over-budget lookup: {s}");
            }
        }
        let mut search = EditSearch {
            morph: &One,
            source: "олгоритм",
            scratch: String::new(),
            left: 0,
            found: Some((
                0,
                SpellingCandidate {
                    surface: "алгоритм".to_owned(),
                    kind: SpellingEditKind::Substitution,
                },
            )),
        };
        assert!(search.probe(0, 1, &['е'], None).is_err());
    }

    #[test]
    fn productive_edits_on_full_release_if_requested() {
        let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
            return;
        };
        use SpellingEditKind::{ExtraLetter, MissingLetter, Substitution, Transposition};
        // Test the generator directly, with no exact map, rule, or curated
        // supplement. Multiple readings of one word are not competing repairs.
        for limit in [0, 1, 64] {
            let model = IndexedMorphAnalyzer::open(&path, false, limit).unwrap();
            assert!(model.has_large_opencorpora());
            for (bad, good, kind) in [
                ("обстрактно", "абстрактно", Substitution),
                ("олгоритм", "алгоритм", Substitution),
                ("розработчики", "разработчики", Substitution),
                ("докумнеты", "документы", Transposition),
                ("предпринимателство", "предпринимательство", MissingLetter),
                ("обстоятелство", "обстоятельство", MissingLetter),
                ("отсрочька", "отсрочка", ExtraLetter),
            ] {
                assert_eq!(find(&model, bad), Some((good.to_owned(), kind)), "{bad}");
                assert_eq!(find(&model, good), None, "{good}");
            }
            for word in [
                "пересборки",
                "трассиров",
                "подрожатель",
                "промжете",
                "дрожашему",
                "сиводня",
                "спутнки",
                "разработчки",
                "увидили",
                "празник",
                "чуствовать",
                "чисто",
                "неполучается",
                "компания",
                "телеграм",
                "алгорит",
                "докумен",
                "олГоритм",
                "докумнеты2",
                "докум_неты",
                "oлгоритм",
            ] {
                assert_eq!(find(&model, word), None, "{word}");
            }
            model.check_health().unwrap();
        }
    }
}
