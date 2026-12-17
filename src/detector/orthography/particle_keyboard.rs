// Exactly one key miss. A known short word is checked separately, so a
// two-letter noun or name does not turn into a guessed particle.
fn intended_particle(tail: &str) -> Option<&'static str> {
    use crate::keyboard::adjacent;
    match tail {
        "ли" => Some("ли"),
        "бы" => Some("бы"),
        _ => {
            let mut chars = tail.chars();
            let a = chars.next()?;
            let b = chars.next()?;
            let li = (b == 'и' && adjacent(a, 'л')) || (a == 'л' && adjacent(b, 'и'));
            let by = (b == 'ы' && adjacent(a, 'б')) || (a == 'б' && adjacent(b, 'ы'));
            match (li, by) {
                (true, false) => Some("ли"),
                (false, true) => Some("бы"),
                _ => None,
            }
        }
    }
}

// A strong verb ending is a cheap gate, never the evidence of a verb on
// its own. The caller validates every surviving reading against OpenCorpora.
fn particle_verb_stem<'a>(raw: &'a str, particle: &str) -> Option<&'a str> {
    if !(10..=32).contains(&raw.len()) {
        return None;
    }
    let plain = raw
        .strip_suffix("ся")
        .or_else(|| raw.strip_suffix("сь"))
        .unwrap_or(raw);
    let endings: &[&str] = if particle == "ли" {
        &["ешь", "ёшь", "ишь"]
    } else {
        &["л", "ла", "ли", "ло"]
    };
    endings.iter().find_map(|ending| plain.strip_suffix(ending))
}

fn adjacent_particle_host(
    morph: &dyn MorphAnalyzer,
    raw: &str,
    particle: &str,
) -> std::result::Result<Option<String>, ()> {
    let Some(stem) = particle_verb_stem(raw, particle) else {
        return Ok(None);
    };
    // At most 16 letters × 6 neighbours; no completion and no second
    // lookup on recursive candidates. Even a competing non-verb is a veto.
    let mut probe = raw.to_owned();
    let mut found = None;
    for (i, observed) in raw.char_indices() {
        for &intended in crate::keyboard::neighbors(observed) {
            let mut pair = [0; 2];
            probe.replace_range(i..i + 2, intended.encode_utf8(&mut pair));
            if !morph.analyze(&probe).is_empty() {
                if found.is_some() || i == 0 || i >= stem.len() || probe.starts_with("не") {
                    return Err(());
                }
                found = Some((probe.clone(), i));
            }
        }
        probe.replace_range(i..i + 2, &raw[i..i + 2]);
    }
    let Some((host, pivot)) = found else {
        return Ok(None);
    };
    // «предагалбы» admits both «прелагал» and a skipped neighbour
    // («предлагал»). Only on a hit, veto nearby insertions in both gaps
    // surrounding the suspected key (at most 2 × 2 × 6 further probes).
    // The initial letter and the verb ending cannot be edited above.
    for gap in [pivot, pivot + 2] {
        for adjacent in raw[gap - 2..gap + 2].chars() {
            for &extra in crate::keyboard::neighbors(adjacent) {
                probe.insert(gap, extra);
                if !morph.analyze(&probe).is_empty() {
                    return Err(());
                }
                probe.remove(gap);
            }
        }
    }
    Ok(Some(host))
}
