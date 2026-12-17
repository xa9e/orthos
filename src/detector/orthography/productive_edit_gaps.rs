// Ordinary insertion and accidental extra keystrokes are weaker evidence
// than historical spelling cues. Probe them only on an otherwise empty
// search, using the same finite budget, reading checks and vetoes.
fn touches_repeat(letters: &[char], i: usize) -> bool {
    (i > 0 && letters[i - 1] == letters[i]) || letters.get(i + 1) == Some(&letters[i])
}

impl EditSearch<'_> {
    fn internal_gaps(&mut self, letters: &[char]) -> std::result::Result<(), ()> {
        use SpellingEditKind::{ExtraLetter, MissingLetter};
        let n = letters.len();
        for i in 1..n - 1 {
            let (left, right) = (letters[i - 1], letters[i]);
            let vowel = |c| SINGLE_SUBSTITUTION_VOWELS.contains(&c);
            // A missed keystroke may leave a consonant cluster or a run
            // of vowels. Never append a letter to guess a grammatical ending;
            // the full dictionary folds ё to е at a newly proposed position.
            let insertions = match (vowel(left), vowel(right)) {
                (false, false) => "аеиоуыэюяь",
                (true, true) if left != right => "бвгджзйклмнпрстфхцчшщ",
                _ => "",
            };
            for key in insertions.chars() {
                if key != left && key != right {
                    self.probe(i, 0, &[key], Some(MissingLetter))?;
                }
            }
            // Hitting a neighbouring key as well as the intended one, or
            // anticipating a key a beat too early (...ф-а-ф...). Never
            // delete either copy of a repeated letter, even at a boundary.
            if i > 1
                && i + 2 < n
                && !touches_repeat(letters, i)
                && (crate::keyboard::adjacent(left, right)
                    || crate::keyboard::adjacent(right, letters[i + 1])
                    || letters[i + 2] == right
                    || letters[i - 2] == right)
            {
                self.probe(i, 1, &[], Some(ExtraLetter))?;
            }
        }
        if self.found.is_some() {
            self.veto_other_gaps(letters, false)?;
        }
        Ok(())
    }

    // A consonant followed by a vowel can also hide a cluster (пр-, сл-,
    // вн-). Consider common medial consonants only as competitors: a weak
    // deletion to an unrelated word must not trump an equally cheap insertion.
    // Short swaps have not yet tested runs of vowels or consonants either.
    fn veto_other_gaps(&mut self, letters: &[char], short: bool) -> std::result::Result<(), ()> {
        for (i, pair) in letters.windows(2).enumerate() {
            let vowel = |c| SINGLE_SUBSTITUTION_VOWELS.contains(&c);
            let vetoes = match (vowel(pair[0]), vowel(pair[1])) {
                (false, true) => "влнр",
                (true, true) if short => "влнр",
                (false, false) if short => "аеио",
                _ => "",
            };
            for key in vetoes.chars() {
                self.probe(i + 1, 0, &[key], None)?;
            }
        }
        Ok(())
    }

    fn short_internal_swap(&mut self, letters: &[char]) -> std::result::Result<(), ()> {
        // Five- and six-letter words have many close unrelated neighbours.
        // Require an internal swap and veto every other substitution,
        // deletion or swap, including changes to inflections.
        let n = letters.len();
        if letters.windows(2).any(|w| w[0] == w[1]) {
            return Ok(());
        }
        for i in 1..n - 2 {
            self.probe(
                i,
                2,
                &[letters[i + 1], letters[i]],
                Some(SpellingEditKind::Transposition),
            )?;
        }
        if self.found.is_none() {
            return Ok(());
        }
        for i in [0, n - 2] {
            self.probe(i, 2, &[letters[i + 1], letters[i]], None)?;
        }
        self.veto_completions(n)?;
        self.veto_other_gaps(letters, true)?;
        for i in 0..n {
            self.probe(i, 1, &[], None)?;
            for key in 'а'..='я' {
                self.probe(i, 1, &[key], None)?;
            }
        }
        Ok(())
    }
}
