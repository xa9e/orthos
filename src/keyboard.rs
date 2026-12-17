//! Local transposition-independent miss evidence for Russian ЙЦУКЕН.
//!
//! We see text, not taps. This is a layout assumption, not a calibrated
//! probability or a claim about a user's physical keyboard or IME. In
//! particular, some touch layouts omit ъ, move rows or hide letters behind
//! a long press. Ё is separate on desktop, often on Е on mobile: neither
//! е↔ё nor a speculative neighbour of ё is evidence here. Keep orthographic
//! folding, dictionary checks, ambiguous words and edit authority upstream.

/// Only the order is meaningful; consumers must not use a score as proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Proximity {
    Diagonal = 1,
    Direct = 2,
}

const ROWS: [&[char]; 3] = [
    &['й', 'ц', 'у', 'к', 'е', 'н', 'г', 'ш', 'щ', 'з', 'х', 'ъ'],
    &['ф', 'ы', 'в', 'а', 'п', 'р', 'о', 'л', 'д', 'ж', 'э'],
    &['я', 'ч', 'с', 'м', 'и', 'т', 'ь', 'б', 'ю'],
];

#[derive(Clone, Copy)]
struct Neighborhood {
    keys: [char; 6],
    len: u8,
    direct: u8,
}

impl Neighborhood {
    const EMPTY: Self = Self {
        keys: ['\0'; 6],
        len: 0,
        direct: 0,
    };

    const fn add(&mut self, key: char) {
        self.keys[self.len as usize] = key;
        self.len += 1;
    }
}

const fn index(key: char) -> usize {
    key as usize - 'а' as usize
}

// Direct keys first, then the two possible neighbours in each adjoining
// row. For row offsets 0, 1/4, 3/4 of a key width, lower key i touches
// upper keys i and i+1. No wrap at the ends, no two-row shortcuts.
// Build both directions once, at compile time. No per-word layout work.
const fn build_layout() -> [Neighborhood; 32] {
    let mut table = [Neighborhood::EMPTY; 32];
    let mut row = 0;
    while row < ROWS.len() {
        let keys = ROWS[row];
        let mut i = 0;
        while i < keys.len() {
            let k = index(keys[i]);
            if i > 0 {
                table[k].add(keys[i - 1]);
            }
            if i + 1 < keys.len() {
                table[k].add(keys[i + 1]);
            }
            table[k].direct = table[k].len;
            if row > 0 {
                let upper = ROWS[row - 1];
                table[k].add(upper[i]);
                table[k].add(upper[i + 1]);
                table[index(upper[i])].add(keys[i]);
                table[index(upper[i + 1])].add(keys[i]);
            }
            i += 1;
        }
        row += 1;
    }
    table
}

static LAYOUT: [Neighborhood; 32] = build_layout();

fn lowercase(key: char) -> Option<char> {
    match key {
        'а'..='я' => Some(key),
        'А'..='Я' => key.to_lowercase().next(),
        _ => None,
    }
}

/// Lowercase neighbours, strongest tier first. Order *within* a tier is
/// deterministic for iteration, never a reason to break a tie.
pub(crate) fn neighbors(observed: char) -> &'static [char] {
    let Some(key) = lowercase(observed) else {
        return &[];
    };
    let row = &LAYOUT[index(key)];
    &row.keys[..row.len as usize]
}

pub(crate) fn proximity(observed: char, intended: char) -> Option<Proximity> {
    let row = &LAYOUT[index(lowercase(observed)?)];
    let key = lowercase(intended)?;
    let pos = row.keys[..row.len as usize]
        .iter()
        .position(|&c| c == key)?;
    Some(if pos < row.direct as usize {
        Proximity::Direct
    } else {
        Proximity::Diagonal
    })
}

pub(crate) fn adjacent(observed: char, intended: char) -> bool {
    proximity(observed, intended).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_all_pairs_to_staggered_key_centres() {
        let keys: Vec<_> = ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]
            .into_iter()
            .enumerate()
            .flat_map(|(row, letters)| {
                letters
                    .chars()
                    .enumerate()
                    .map(move |(col, key)| (key, row, col * 4 + [0, 1, 3][row]))
            })
            .collect();
        for &(a, row, x) in &keys {
            let list = neighbors(a);
            assert!((2..=6).contains(&list.len()));
            assert_eq!(neighbors(a.to_uppercase().next().unwrap()), list);
            assert!(
                list.windows(2)
                    .all(|p| proximity(a, p[0]) >= proximity(a, p[1]))
            );
            for &(b, other_row, other_x) in &keys {
                let expected = match (row.abs_diff(other_row), x.abs_diff(other_x)) {
                    (0, 4) => Some(Proximity::Direct),
                    (1, 1..=3) => Some(Proximity::Diagonal),
                    _ => None,
                };
                assert_eq!(proximity(a, b), expected, "{a} → {b}");
                assert_eq!(proximity(a, b), proximity(b, a));
                assert_eq!(
                    list.iter().filter(|&&key| key == b).count(),
                    usize::from(expected.is_some())
                );
            }
        }
    }

    #[test]
    fn no_yo_folding_ascii_or_layout_wrap() {
        for invalid in ['ё', 'Ё', 'ґ', 'і', 'ә', 'a', 'A', '7', '-', ' ', '🧑', '\0'] {
            assert!(neighbors(invalid).is_empty());
            assert!(!adjacent(invalid, 'е'));
            assert!(!adjacent('е', invalid));
        }
        assert!(adjacent('ь', 'Б'));
        assert!(adjacent('Т', 'И'));
        assert_eq!(proximity('д', 'л'), Some(Proximity::Direct));
        assert_eq!(proximity('э', 'ъ'), Some(Proximity::Diagonal));
        assert!(!adjacent('й', 'ъ'));
        assert!(!adjacent('э', 'я'));
        assert!(!adjacent('х', 'ф'));
        assert!(!adjacent('ь', 'ъ'));
        assert!(!adjacent('а', 'А'));
    }
}
