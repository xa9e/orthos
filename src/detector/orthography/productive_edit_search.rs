// Do not put a preferred candidate in a tie. This keeps a pair from
// accidentally acquiring a single editor replacement or fix authority.
enum EditChoice {
    Single(SpellingCandidate),
    Ambiguous([String; 2]),
}

struct EditSearch<'a> {
    morph: &'a dyn MorphAnalyzer,
    source: &'a str,
    scratch: String,
    left: usize,
    found: Option<(usize, SpellingCandidate)>,
    alternative: Option<String>,
}

impl<'a> EditSearch<'a> {
    fn new(morph: &'a dyn MorphAnalyzer, source: &'a str) -> Self {
        Self {
            morph,
            source,
            scratch: String::with_capacity(source.len() + 8),
            left: PRODUCTIVE_EDIT_PROBES,
            found: None,
            alternative: None,
        }
    }

    fn veto_completions(&mut self, n: usize) -> std::result::Result<(), ()> {
        // A stem can be a prefix of a reflexive without itself being a
        // dictionary word: поглумит(есь). A completion can only veto, not win.
        if self.source.ends_with('т') {
            self.probe(n, 0, &['е', 'с', 'ь'], None)?;
        }
        // Common continuations of verb and adjective stems.
        for suffix in [
            &['с', 'я'][..],
            &['с', 'ь'],
            &['а', 'т', 'ь'],
            &['в', 'а', 'т', 'ь'],
            &['к', 'а'],
            &['а', 'н', 'и', 'е'],
            &['н', 'е', 'е'],
        ] {
            self.probe(n, 0, suffix, None)?;
        }
        for ch in 'а'..='я' {
            self.probe(n, 0, &[ch], None)?;
        }
        Ok(())
    }

    fn veto_key_alternatives(
        &mut self,
        letters: &[char],
        pivot: usize,
    ) -> std::result::Result<(), ()> {
        use crate::keyboard::{adjacent, neighbors};
        // When typing two nearby keys in succession either can be skipped.
        // Check both gaps adjoining the suspected hit; e.g. дрожашему
        // admits not only дрожащему but also дрожавшему.
        for gap in pivot..=pivot + 1 {
            if gap == letters.len() {
                continue; // Final completions are handled separately.
            }
            for &c in neighbors(letters[gap]) {
                self.probe(gap, 0, &[c], None)?;
            }
            if gap > 0 {
                for &c in neighbors(letters[gap - 1]) {
                    if !adjacent(letters[gap], c) {
                        self.probe(gap, 0, &[c], None)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn probe(
        &mut self,
        index: usize,
        remove: usize,
        add: &[char],
        operation: Option<SpellingEditKind>,
    ) -> std::result::Result<(), ()> {
        let readings = self.lookup(index, remove, add)?;
        if readings.is_empty() {
            return Ok(());
        }
        self.record(index, &readings, operation.ok_or(())?)
    }

    // All channels use the same scratch buffer and hard cap. Skip the
    // source and already accepted surfaces, including during veto scans.
    fn lookup(
        &mut self,
        index: usize,
        remove: usize,
        add: &[char],
    ) -> std::result::Result<Vec<crate::morph::MorphAnalysis>, ()> {
        // Eligibility checks every input letter is a two-byte Russian character.
        // Keep one reusable buffer; generated misses never enter a text cache.
        let s = &mut self.scratch;
        s.clear();
        s.push_str(&self.source[..2 * index]);
        s.extend(add);
        s.push_str(&self.source[2 * (index + remove)..]);
        if s == self.source
            || self.found.as_ref().is_some_and(|(_, c)| c.surface == *s)
            || self.alternative.as_ref() == Some(s)
        {
            return Ok(Vec::new());
        }
        self.left = self.left.checked_sub(1).ok_or(())?;
        Ok(self.morph.analyze(s))
    }

    fn record(
        &mut self,
        index: usize,
        readings: &[crate::morph::MorphAnalysis],
        kind: SpellingEditKind,
    ) -> std::result::Result<(), ()> {
        let s = &self.scratch;
        if !eligible_edit_readings(s, readings, kind) || self.alternative.is_some() {
            return Err(());
        }
        if let Some((pivot, first)) = self.found.as_ref() {
            // A single missed tap can explain two words. Offer both only
            // if they carry equal evidence, at precisely the same key.
            // Still scan for a third interpretation or a later veto.
            if *pivot != index || kind != SpellingEditKind::KeyboardNeighbor || first.kind != kind {
                return Err(());
            }
            let key = self.source.chars().nth(index).ok_or(())?;
            let rank = |word: &str| crate::keyboard::proximity(key, word.chars().nth(index)?);
            let first_rank = rank(&first.surface).ok_or(())?;
            if rank(s) != Some(first_rank) {
                return Err(());
            }
            self.alternative = Some(s.clone());
            return Ok(());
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

    fn finish(self) -> Option<EditChoice> {
        let (_, first) = self.found?;
        Some(if let Some(second) = self.alternative {
            // Stable display order, NOT an estimate of relative confidence.
            let mut pair = [first.surface, second];
            pair.sort_unstable();
            EditChoice::Ambiguous(pair)
        } else {
            EditChoice::Single(first)
        })
    }
}
