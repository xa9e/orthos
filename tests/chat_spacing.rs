// Isolate the three overlapping rules; this exercises the same compact rules
// and morphology as Android without requiring an SDK or downloaded lexicon.
use orthos::{
    CheckOptions, Checker, Corpus, RuleId, apply_verified_issue_replacements,
    retain_postcondition_safe_fix_closure,
};

fn compact() -> (Checker, CheckOptions) {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    let mut options = CheckOptions::default();
    for id in [
        "ru.orthography.ne_common_confusables",
        "ru.orthography.ne_with_common_verbs",
        "ru.orthography.common_function_word_spacing_expanded",
    ] {
        options
            .rule_filter
            .include_rule_ids
            .insert(RuleId::new(id).unwrap());
    }
    (checker, options)
}

#[test]
fn fused_chat_forms_have_one_rechecked_edit_each() {
    let (checker, options) = compact();
    for (original, corrected, expected_edits) in [
        ("я незнаю", "я не знаю", 1),
        ("врятли", "вряд ли", 1),
        ("Наврятли он придёт", "Навряд ли он придёт", 1),
        ("Незнаешь?", "Не знаешь?", 1),
        ("НЕЗНАЕТ", "НЕ ЗНАЕТ", 1),
        ("я непонимаю", "я не понимаю", 1),
        ("Непоняла тебя", "Не поняла тебя", 1),
        ("непомню пароль", "не помню пароль", 1),
        ("НЕПОЛУЧАЕТСЯ", "НЕ ПОЛУЧАЕТСЯ", 1),
        ("ты непоймёшь без примера", "ты не поймёшь без примера", 1),
        ("нехватает времени", "не хватает времени", 1),
        ("я невкурсе", "я не в курсе", 1),
        ("мы никчему не пришли", "мы ни к чему не пришли", 1),
        ("я ниразу не видел", "я ни разу не видел", 1),
        (
            "🦊 непереживай, всё впорядке",
            "🦊 не переживай, всё в порядке",
            2,
        ),
        (
            "Покачто неможем, несмогли войти",
            "Пока что не можем, не смогли войти",
            3,
        ),
        (
            "Она сказала: «Незабудь ключи»",
            "Она сказала: «Не забудь ключи»",
            1,
        ),
    ] {
        let check = |text: &str| checker.check_with_options(text, &options);
        let before = check(original).unwrap();
        assert_eq!(before.issues().len(), expected_edits, "{original:?}");
        let edits = apply_verified_issue_replacements(original, before.checked_issues());
        let safe = retain_postcondition_safe_fix_closure(original, &before, edits, check).unwrap();
        assert_eq!(safe.text(), corrected, "{original:?}");
        assert_eq!(safe.stage_count(), 1);
        assert_eq!(safe.applied_count(), expected_edits);
        assert!(
            check(corrected).unwrap().issues().is_empty(),
            "{corrected:?}"
        );
    }
}

#[test]
fn lexicalized_forms_quotes_and_code_stay_intact() {
    let (checker, options) = compact();
    for text in [
        "Эти небыли не имеют ничего общего с правдой.",
        "немой фильм, неверный ответ, неделя, невеста, немножко",
        "ненавижу недосып, недоедаю, недоумеваю",
        "это требование избыточно и ненужно",
        "неважно, непонятно, неизвестно, недорого, неплохо",
        "вовремя, во время, тоже, то же, поэтому, по этому",
        "не против, не надо, не всегда, не за что, ни за что",
        "В словаре обсуждают формы «незнаешь» и «непомню».",
        "В учебнике разбирают слово «невкурсе».",
        "Ключ `неволнуйся` и путь https://example.org/непонимаю",
        "Параметры: `непонимаю=1`, `НЕЗНАЕТ=true`.",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text:?}: {:?}",
            checked.issues()
        );
    }
}
