fn populate_russian_preposition_government_seed(
    registry: &mut PrepositionGovernmentRegistry,
) {
    for preposition in [
        "без", "близ", "вдоль", "вне", "вместо", "внутри", "внутрь", "возле",
        "вокруг", "для", "до", "из", "изо", "кроме", "мимо", "насчет", "насчёт",
        "около", "от", "позади", "помимо", "поперек", "поперёк", "после", "посреди",
        "поверх", "против", "ради", "среди", "средь", "у",
    ] {
        registry.insert_many(preposition, [Case::Genitive], "genitive preposition");
    }
    for preposition in ["из-за", "из-под"] {
        registry.insert_many(preposition, [Case::Genitive], "compound source preposition");
    }
    for preposition in ["к", "ко"] {
        registry.insert_many(preposition, [Case::Dative], "direction dative");
    }
    registry.insert_many("согласно", [Case::Dative], "normative dative");
    registry.insert_many("вследствие", [Case::Genitive], "causal genitive");
    registry.insert_many("благодаря", [Case::Dative], "causal dative");
    registry.insert_many("вопреки", [Case::Dative], "concessive dative");

    for preposition in ["о", "об", "обо"] {
        registry.insert_many(
            preposition,
            [Case::Prepositional, Case::Accusative],
            "topic prepositional; collision accusative",
        );
    }
    registry.insert_many("при", [Case::Prepositional], "circumstantial prepositional");

    registry.insert_many("между", [Case::Instrumental], "between instrumental");
    for preposition in ["над", "надо"] {
        registry.insert_many(preposition, [Case::Instrumental], "above instrumental");
    }
    for preposition in ["перед", "передо"] {
        registry.insert_many(preposition, [Case::Instrumental], "anterior instrumental");
    }
    registry.insert_many(
        "под",
        [Case::Instrumental, Case::Accusative],
        "location instrumental; direction accusative",
    );

    for preposition in ["в", "во", "на"] {
        registry.insert_many(
            preposition,
            [Case::Prepositional, Case::Accusative],
            "location prepositional; direction accusative",
        );
    }
    for preposition in ["с", "со"] {
        registry.insert_many(
            preposition,
            [Case::Genitive, Case::Accusative, Case::Instrumental],
            "source genitive; comitative instrumental; measure accusative",
        );
    }
    registry.insert_many(
        "по",
        [Case::Dative, Case::Accusative, Case::Prepositional],
        "distributive dative; limit accusative; temporal prepositional",
    );
    registry.insert_many(
        "за",
        [Case::Accusative, Case::Instrumental],
        "direction accusative; location instrumental",
    );
    for preposition in ["через", "сквозь", "про", "спустя"] {
        registry.insert_many(preposition, [Case::Accusative], "accusative preposition");
    }
}
