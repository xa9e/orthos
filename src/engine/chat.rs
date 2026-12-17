/// Chat identifiers include Cyrillic handles, tags and mailboxes. They must
/// remain intact even if a detector matched a substring or a longer phrase.
/// Index once on the first diagnostic; a clean check never pays for the scan.
#[derive(Debug, Default, Clone)]
struct ChatGuards {
    identifiers: std::sync::OnceLock<Vec<Range<usize>>>,
}

impl ChatGuards {
    fn suppresses(&self, rule: &Rule, ctx: &DetectorContext<'_>, issue: &Issue) -> bool {
        use crate::corpus::Detector;
        use crate::morph::{Case, PartOfSpeech};

        let span = issue.span;
        let (Some(prefix), Some(surface)) = (
            ctx.text.get(..span.start),
            ctx.text.get(span.start..span.end),
        ) else {
            return true;
        };
        let ranges = self.identifiers.get_or_init(|| chat_identifiers(ctx.text));
        let first = ranges.partition_point(|r| r.end <= span.start);
        if ranges.get(first).is_some_and(|r| r.start < span.end)
            || ctx.analysis.span_overlaps_technical(span)
            || ctx.analysis.is_metalinguistic_quote(span)
            || chat_word_mention(prefix)
        {
            return true;
        }
        match rule.detector {
            // Never infer an unknown subject from its suffix in a fragment:
            // «ладно договорились» and «чем занят» are ordinary chat.
            Detector::SubjectPredicateAgreementExpanded { .. } => {
                let mut words = surface.split_whitespace();
                let subject = words.next().unwrap_or("");
                let predicate = words.next_back().unwrap_or("");
                let readings = ctx.analysis.raw_surface_readings(subject);
                // After a personal pronoun even «тут», «сразу», «лишь»
                // look like finite verbs by suffix alone. Require a real
                // predicate reading for this diagnostic-only fallback.
                if issue.replacement.is_none()
                    && readings.iter().any(|a| a.pos == PartOfSpeech::Pronoun)
                    && !ctx
                        .analysis
                        .raw_surface_readings(predicate)
                        .iter()
                        .any(|a| {
                            a.pos == PartOfSpeech::Verb
                                && a.features.verb_form == Some(crate::morph::VerbForm::Finite)
                        })
                {
                    return true;
                }
                !readings.iter().any(|a| {
                    matches!(a.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                        && a.features.case == Some(Case::Nominative)
                })
            }
            // A mechanical spelling pattern alone would rewrite names such as Шымкент.
            Detector::ZhiShiChaShcha { .. } => issue
                .replacement
                .as_deref()
                .is_none_or(|word| ctx.morph.analyze(word).is_empty()),
            _ => false,
        }
    }
}

fn chat_word_mention(prefix: &str) -> bool {
    let Some(before) = prefix.strip_suffix(['«', '“', '„', '"', '‘']) else {
        return false;
    };
    let word = before
        .trim_end()
        .rsplit(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("");
    matches!(
        lower_ru(word).as_str(),
        "слово" | "слова" | "слове" | "написание" | "опечатка" | "ошибка"
    )
}

fn chat_identifiers(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (end, ch) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if ch.is_alphanumeric() || matches!(ch, '@' | '#' | '_' | '.' | '-' | '+' | '/' | '\\') {
            continue;
        }
        let atom = text[start..end].trim_end_matches('.');
        if !atom.is_empty()
            && (atom.contains(['@', '#', '_', '/', '\\'])
                || atom.chars().any(char::is_numeric)
                || atom.rsplit_once('.').is_some_and(|(_, suffix)| {
                    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphabetic())
                })
                || (atom.chars().skip(1).any(char::is_uppercase)
                    && atom.chars().any(char::is_lowercase)))
        {
            ranges.push(start..start + atom.len());
        }
        start = end + ch.len_utf8();
    }
    ranges
}
