// A quotation is not automatically a linguistic example. Require independent
// evidence of a mention and its source/evaluation, and keep speech checkable.
pub(crate) fn metalinguistic_quote_spans<'a>(
    text: &str,
    sentences: impl FnOnce() -> &'a [SentenceSpan],
) -> Vec<Span> {
    let quotes = direct_speech_spans(text);
    if quotes.is_empty() {
        return Vec::new();
    }
    let sentences = sentences();
    let mut result = Vec::new();
    let mut mentions = vec![false; quotes.len()];
    let mut by_end: Vec<_> = quotes
        .iter()
        .enumerate()
        .map(|(index, quote)| (quote.quote_span.end, index))
        .collect();
    by_end.sort_unstable();
    for (index, quote) in quotes.iter().enumerate() {
        let sentence_index =
            sentences.partition_point(|sentence| sentence.end <= quote.quote_span.start);
        let Some(sentence) = sentences.get(sentence_index) else {
            continue;
        };
        if quote.quote_span.start < sentence.start {
            continue;
        }
        // Earlier quotations are separate contexts, except for explicit lists
        // of mentioned forms (e.g. «ехай» и «ложить»).
        let previous = by_end
            .partition_point(|(end, _)| *end <= quote.quote_span.start)
            .checked_sub(1)
            .map(|position| by_end[position])
            .filter(|(end, _)| *end >= sentence.start);
        let start = previous.map_or(sentence.start, |(end, _)| end);
        let prefix = &text[start..quote.quote_span.start];
        let words: Vec<String> = prefix
            .split(|ch: char| !ch.is_alphabetic())
            .filter(|word| !word.is_empty())
            .map(lower_ru)
            .collect();
        let has_stem = |stems: &[&str]| {
            words
                .iter()
                .any(|word| stems.iter().any(|stem| word.starts_with(stem)))
        };
        let source = has_stem(&["словар", "учебник", "лингвист"])
            || words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "статья"
                        | "статьи"
                        | "статье"
                        | "статью"
                        | "статьёй"
                        | "статьей"
                        | "статьях"
                )
            });
        let mention = has_stem(&["выражени", "словосочетан", "пример", "вариант"])
            || words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "форма"
                        | "форму"
                        | "формы"
                        | "формой"
                        | "форме"
                        | "слово"
                        | "слова"
                        | "словом"
                        | "слове"
                        | "форм"
                        | "формами"
                        | "формах"
                        | "слов"
                        | "словами"
                )
            });
        let evaluation = has_stem(&[
            "ошиб",
            "ненорматив",
            "простореч",
            "разговорн",
            "неправильн",
            "правописан",
            "орфограф",
        ]);
        // A speech introducer after the mention/source is stronger evidence
        // than the mere presence of linguistic vocabulary in the sentence.
        let speech = prefix.trim_end().ends_with(':')
            && words.iter().rev().take(4).any(|word| {
                [
                    "сказа",
                    "крикну",
                    "ответи",
                    "спроси",
                    "воскликну",
                    "прошепта",
                    "произнес",
                    "приказа",
                ]
                .iter()
                .any(|stem| word.starts_with(stem))
            });
        let coordinated_mention = previous.is_some_and(|(_, previous_index)| {
            mentions[previous_index]
                && prefix
                    .chars()
                    .all(|ch| ch.is_whitespace() || ch.is_alphabetic() || ch == ',')
                && (prefix.contains(',') || !words.is_empty())
                && words
                    .iter()
                    .all(|word| matches!(word.as_str(), "и" | "или" | "либо"))
        });
        // Explicit scholarly quotation is evidence of verbatim reproduction;
        // ordinary speech or a generic quotation verb is not enough.
        let scholarly_verbatim = has_stem(&["исследовател", "лингвист", "филолог"])
            && has_stem(&["процитир", "цитиру"])
            && has_stem(&["реплик", "фраз", "выражени", "слово"]);
        if !speech && (coordinated_mention || mention && (source || evaluation) || scholarly_verbatim) {
            mentions[index] = true;
            result.push(quote.inner_span);
        }
    }
    result
}
