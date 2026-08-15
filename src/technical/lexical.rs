static CANONICAL_TECHNICAL_TOKENS: Lazy<Vec<&'static str>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_canonical_tokens.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

static TECHNICAL_CONFUSABLE_ALIASES: Lazy<Vec<(&'static str, &'static str)>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_confusable_aliases.tsv")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

static TECHNICAL_COMPOUND_PREFIXES: Lazy<HashSet<String>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_compound_prefixes.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.to_ascii_uppercase())
        .collect()
});

static TECHNICAL_COMPOUND_HEADS: Lazy<HashSet<String>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_compound_heads.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(lower_ru)
        .collect()
});

pub fn canonical_technical_confusable_replacement(value: &str) -> Option<String> {
    if !has_cyrillic(value) || !has_latin(value) {
        return None;
    }
    if let Some((_, canonical)) = TECHNICAL_CONFUSABLE_ALIASES
        .iter()
        .find(|(surface, _)| *surface == value)
    {
        return Some((*canonical).to_owned());
    }
    let normalized = value
        .chars()
        .map(cyrillic_confusable_to_latin)
        .collect::<String>();
    CANONICAL_TECHNICAL_TOKENS
        .iter()
        .find(|canonical| canonical.eq_ignore_ascii_case(&normalized))
        .map(|canonical| (*canonical).to_owned())
}

fn cyrillic_confusable_to_latin(ch: char) -> char {
    match ch {
        'А' => 'A',
        'а' => 'a',
        'В' => 'B',
        'в' => 'b',
        'С' => 'C',
        'с' => 'c',
        'Е' => 'E',
        'е' => 'e',
        'Н' => 'H',
        'н' => 'h',
        'К' => 'K',
        'к' => 'k',
        'М' => 'M',
        'м' => 'm',
        'О' => 'O',
        'о' => 'o',
        'Р' => 'P',
        'р' => 'p',
        'Т' => 'T',
        'т' => 't',
        'Х' => 'X',
        'х' => 'x',
        'У' => 'Y',
        'у' => 'y',
        'І' => 'I',
        'і' => 'i',
        other => other,
    }
}

static COMMON_TECHNICAL_NAME_ATOMS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_name_atoms.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

pub fn is_concatenated_technical_abbreviation_word(value: &str) -> bool {
    let Some(head_start) = value
        .char_indices()
        .find_map(|(index, ch)| (!ch.is_ascii()).then_some(index))
    else {
        return false;
    };
    let prefix = &value[..head_start];
    let head = &value[head_start..];
    !prefix.is_empty()
        && prefix.chars().all(|ch| ch.is_ascii_alphanumeric())
        && !head.is_empty()
        && has_cyrillic(head)
        && !has_latin(head)
        && TECHNICAL_COMPOUND_PREFIXES.contains(&prefix.to_ascii_uppercase())
        && TECHNICAL_COMPOUND_HEADS.contains(&lower_ru(head))
}

pub(crate) fn is_known_technical_name_atom(value: &str) -> bool {
    COMMON_TECHNICAL_NAME_ATOMS.contains(value.to_ascii_lowercase().as_str())
}

static COMMON_TECHNICAL_ABBREVIATIONS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    include_str!("../../data/lexicon/technical_abbreviations.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

pub fn is_common_technical_abbreviation(value: &str) -> bool {
    COMMON_TECHNICAL_ABBREVIATIONS.contains(value)
}
