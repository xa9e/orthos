// A *domain*, not a correction: only call under an independently certified
// subject–predicate context. A singleton, unreadable dictionary, incomplete
// search or ambiguous lemma cannot become evidence to change a short word.
// The ordinary edit path still excludes short words and the final two keys.
fn contextual_keyboard_pair(
    ctx: &DetectorContext<'_>,
    surface: &str,
) -> std::result::Result<Option<[String; 2]>, ()> {
    use crate::keyboard::{Proximity, neighbors, proximity};

    if !(10..=12).contains(&surface.len())
        || !surface.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || surface.starts_with("не")
        || !ctx.morph.has_large_opencorpora()
        || !ctx.analysis.raw_surface_readings(surface).is_empty()
    {
        return Ok(None);
    }
    let letters: Vec<_> = surface.chars().collect();
    let n = letters.len();
    let mut search = EditSearch::new(ctx.morph, surface);
    let direct = |key, other| proximity(key, other) == Some(Proximity::Direct);
    let mut lemma = None;
    // At most four initial lookups. Both alternatives must be a horizontal
    // miss at the very same position, in one and the same verb paradigm.
    for (i, &key) in letters.iter().enumerate().skip(n - 2) {
        for &other in neighbors(key) {
            if !direct(key, other) {
                continue;
            }
            let readings = search.lookup(i, 1, &[other])?;
            if readings.is_empty() {
                continue;
            }
            for r in &readings {
                let id = r.lemma_id.as_ref().ok_or(())?;
                if !r.is_opencorpora()
                    || r.pos != PartOfSpeech::Verb
                    || lemma.get_or_insert_with(|| id.clone()) != id
                {
                    return Err(());
                }
            }
            search.record(i, &readings, SpellingEditKind::KeyboardNeighbor)?;
        }
    }
    let (Some((pivot, _)), Some(_)) = (&search.found, &search.alternative) else {
        return Ok(None);
    };
    let pivot = *pivot;
    // Expensive vetoes only after a complete pair. Other substitutions
    // (even distant ones), adjacent swaps, missed neighbouring keys and
    // plausible completions are never broken by a grammatical preference.
    search.veto_key_alternatives(&letters, pivot)?;
    search.veto_completions(n)?;
    for suffix in [['с', 'я'], ['с', 'ь']] {
        search.probe(n, 0, &suffix, None)?;
    }
    for (i, &key) in letters.iter().enumerate() {
        search.veto_extra_key(&letters, i)?;
        if let Some(&next) = letters.get(i + 1) {
            search.probe(i, 2, &[next, key], None)?;
        }
        for other in 'а'..='я' {
            // Already tested above. The production index folds ё to е.
            if i >= n - 2 && direct(key, other) {
                continue;
            }
            search.probe(i, 1, &[other], None)?;
        }
    }
    if !ctx.morph.has_large_opencorpora() {
        return Err(());
    }
    match search.finish() {
        Some(EditChoice::Ambiguous(pair)) => Ok(Some(pair)),
        _ => Err(()),
    }
}

impl EditSearch<'_> {
    fn veto_extra_key(&mut self, letters: &[char], i: usize) -> std::result::Result<(), ()> {
        let readings = self.lookup(i, 1, &[])?;
        if readings.is_empty() {
            return Ok(());
        }
        // Extra taps of a repeated or adjacent key always compete. Deleting
        // an unrelated key to make a plain noun (пишкт → пикт) is outside
        // this verb channel. Even a distant deletion to a possible verb
        // (пишеи → пиши) must still block the pair.
        let key = letters[i];
        let near = |&c: &char| key == c || crate::keyboard::adjacent(key, c);
        if (i > 0 && near(&letters[i - 1]))
            || letters.get(i + 1).is_some_and(near)
            || !readings
                .iter()
                .all(|r| r.is_opencorpora() && r.pos == PartOfSpeech::Noun)
            || !eligible_edit_readings(&self.scratch, &readings, SpellingEditKind::KeyboardNeighbor)
        {
            return Err(());
        }
        Ok(())
    }
}
