// A local, review-only proposal channel. This is NOT unrestricted radius-one
// correction: in particular one surviving dictionary neighbour does not make
// a colloquial word or the unfinished tail of a chat message incorrect.
//
// Only a small set of edits can propose. Some more edits (notably finishing
// the word) can only veto. Distinct matching *surfaces*, not the number or
// order of readings, determine competition. The caller owns span/case guards,
// per-document deduplication and the request budget.
// Bounded even on a 20-letter token with six physical neighbours per
// character. The caller independently caps distinct OOVs per request.
const PRODUCTIVE_EDIT_PROBES: usize = 256;

include!("productive_edit_search.rs");
include!("productive_edit_context.rs");
include!("productive_edit_gaps.rs");

fn eligible_edit_readings(
    surface: &str,
    readings: &[crate::morph::MorphAnalysis],
    kind: SpellingEditKind,
) -> bool {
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
        // A short participle is a predicate, not a reliable spelling
        // witness for a nearby unknown noun (после созвона → созвана).
        // The result is cached by surface, so require independent lexical
        // evidence rather than borrowing context from another occurrence.
        if reading.pos == PartOfSpeech::Participle
            && (reading.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
                || reading.has("PRTS"))
        {
            continue;
        }
        // Long, uninflected interjections (пожалуйста) are also evidenced
        // words. Do not extend this to arbitrary short colloquial particles.
        ordinary |= kind == SpellingEditKind::KeyboardNeighbor
            && reading.pos == PartOfSpeech::Interjection
            && surface.len() >= 14
            && reading.lemma == surface;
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

fn productive_edit_choice(
    ctx: &DetectorContext<'_>,
    surface: &str,
    allow_gap_fallback: bool,
) -> std::result::Result<Option<EditChoice>, ()> {
    if !ctx.morph.has_large_opencorpora()
        || !(10..=40).contains(&surface.len())
        || !surface.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || surface.starts_with("не")
        || !ctx.analysis.raw_surface_readings(surface).is_empty()
    {
        return Ok(None);
    }
    let letters: Vec<_> = surface.chars().collect();
    let n = letters.len();
    let mut search = EditSearch::new(ctx.morph, surface);
    if n < 7 {
        if allow_gap_fallback {
            search.short_internal_swap(&letters)?;
        }
        return if ctx.morph.has_large_opencorpora() {
            Ok(search.finish())
        } else {
            Err(())
        };
    }
    use SpellingEditKind::{
        ExtraLetter, KeyboardNeighbor, MissingLetter, Substitution, Transposition,
    };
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
        // Adjacent keys are evidence in their own right, not a reason to
        // mutate a known word or accept one of two equally plausible taps.
        // Keep nonphysical spelling cues and their inflection guards intact.
        if let Some(r) = replacement {
            search.probe(i, 1, &[r], internal.then_some(Substitution))?;
        }
        for &r in crate::keyboard::neighbors(c) {
            if Some(r) == replacement {
                continue;
            }
            search.probe(i, 1, &[r], internal.then_some(KeyboardNeighbor))?;
        }
        if let Some(d) = next.filter(|&d| d != c) {
            search.probe(i, 2, &[d, c], internal.then_some(Transposition))?;
        }
        if !internal {
            continue;
        }
        // Unrestricted deletion would turn пересборки into переборки or
        // сиводня into сводня. Here only handle spurious soft signs in
        // fixed clusters and an extra в before ств.
        if !touches_repeat(&letters, i)
            && ((i > 0
                && c == 'ь'
                && matches!(
                    (letters[i - 1], letters[i + 1]),
                    ('ч' | 'щ', 'к' | 'н') | ('н' | 'р', 'ч' | 'щ')
                ))
                || (c == 'в' && letters[i + 1..].starts_with(&['с', 'т', 'в'])))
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

    // Never bypass an existing ambiguity. Leave -тся/-ться to the rule
    // requiring a genuine controller (остатся may also mean остаётся).
    if allow_gap_fallback
        && search.found.is_none()
        && n <= 14
        && !surface.ends_with("тся")
        && !surface.ends_with("ться")
    {
        search.internal_gaps(&letters)?;
    }

    // Second stage only on a hit. Check a wider vowel neighbourhood around
    // the edit, and veto *any* one-letter completion of the original token.
    if let Some((index, candidate)) = &search.found {
        let pivot = *index;
        let kind = candidate.kind;
        for i in 0..n {
            search.probe(i, 1, &[], None)?;
        }
        // Tied keyboard readings share source, kind and pivot. All tests
        // here inspect those three only, so every veto covers both.
        // A skipped key can masquerade as a substitution. In particular,
        // «предагать» may lack л after д; the fact that л and д are next
        // to each other should not turn it into «прелагать».
        if kind == KeyboardNeighbor {
            search.veto_key_alternatives(&letters, pivot)?;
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
        search.veto_completions(n)?;
    }
    if !ctx.morph.has_large_opencorpora() {
        return Err(());
    }
    Ok(search.finish())
}

#[cfg(test)]
include!("productive_edit_tests.rs");
