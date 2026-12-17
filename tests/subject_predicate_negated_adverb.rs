use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

const BASIC: &str = "ru.grammar.subject_predicate_agreement_basic";

#[test]
fn negated_adverbial_bridge_requires_a_proven_nominative_noun() {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n",
        "сказал\tсказать\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf\n",
        "что\tчто\tCONJ\tindecl\n",
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "программа\tпрограмма\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "документ\tдокумент\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "документ\tдокумент\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "базы\tбаза\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n",
        "базы\tбаза\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\n",
        "вчера\tвчера\tADVB\tindecl\n",
        "давно\tдавно\tADVB\tindecl\n",
        "не\tне\tPRCL\tindecl\n",
        "и\tи\tCONJ\tindecl\n",
        "работала\tработать\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite|intr\n",
        "работал\tработать\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|intr\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|intr\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|tense=pres|verb_form=finite|intr\n",
        "проверяют\tпроверять\tVERB\tnumber=plur|person=3|tense=pres|verb_form=finite|tran\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let check = |text: &str| {
        checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues()
            .into_iter()
            .filter(|issue| issue.rule_id == BASIC)
            .collect::<Vec<_>>()
    };

    for (span, replacement) in [
        ("система вчера не работал", "система вчера не работала"),
        ("программа давно не работают", "программа давно не работает"),
    ] {
        let text = format!("Он сказал, что {span}.");
        let issues = check(&text);
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        let issue = &issues[0];
        assert_eq!(&text[issue.span.start..issue.span.end], span);
        assert!(issue.proof.is_some());
        assert_eq!(issue.replacement.as_deref(), Some(replacement));
    }

    for text in [
        "Он сказал, что система вчера не работала.",
        "Он сказал, что программа давно не работает.",
        "Программа и система давно не работают.",
        "Он сказал, что документ давно не проверяют.",
        "Он сказал, что система базы давно не работает.",
        "Система вчера. Не работал.",
        "Система вчера не\n\nработал.",
    ] {
        let issues = check(text);
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
}
