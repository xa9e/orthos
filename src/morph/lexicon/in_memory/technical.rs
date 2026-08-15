fn built_in_technical_project_supplement() -> MorphLexicon {
        let core_metadata = DictionaryMetadata::curated_project(
            "project.technical_morph_supplement",
            "Built-in core technical Russian morphology supplement",
        );
        let mut lexicon = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_morph_supplement.tsv"),
            core_metadata,
        )
        .expect("built-in core technical morphology supplement must be valid");
        let extended_metadata = DictionaryMetadata::curated_project(
            "project.technical_morph_supplement.extended",
            "Built-in extended technical Russian morphology supplement",
        );
        let extended = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_morph_supplement_extended.tsv"),
            extended_metadata,
        )
        .expect("built-in extended technical morphology supplement must be valid");
        lexicon.merge(extended);
        let cloud_metadata = DictionaryMetadata::curated_project(
            "project.technical_cloud_morph_supplement",
            "Built-in cloud and platform Russian morphology supplement",
        );
        let cloud = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_cloud_morph_supplement.tsv"),
            cloud_metadata,
        )
        .expect("built-in cloud technical morphology supplement must be valid");
        lexicon.merge(cloud);
        let ops_metadata = DictionaryMetadata::curated_project(
            "project.technical_ops_morph_supplement",
            "Built-in operations and infrastructure Russian morphology supplement",
        );
        let ops = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_ops_morph_supplement.tsv"),
            ops_metadata,
        )
        .expect("built-in operations technical morphology supplement must be valid");
        lexicon.merge(ops);
        let documentation_metadata = DictionaryMetadata::curated_project(
            "project.technical_documentation_morph_supplement",
            "Built-in documentation and style morphology supplement",
        );
        let documentation = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_documentation_morph_supplement.tsv"),
            documentation_metadata,
        )
        .expect("built-in documentation morphology supplement must be valid");
        lexicon.merge(documentation);
        let developer_metadata = DictionaryMetadata::curated_project(
            "project.technical_developer_morph_supplement",
            "Built-in developer-language morphology supplement",
        );
        let developer = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_developer_morph_supplement.tsv"),
            developer_metadata,
        )
        .expect("built-in developer morphology supplement must be valid");
        lexicon.merge(developer);
        let developer_verb_metadata = DictionaryMetadata::curated_project(
            "project.technical_developer_verb_morph_supplement",
            "Built-in developer-language verb morphology supplement",
        );
        let developer_verbs = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_developer_verb_morph_supplement.tsv"),
            developer_verb_metadata,
        )
        .expect("built-in developer verb morphology supplement must be valid");
        lexicon.merge(developer_verbs);
        let runtime_metadata = DictionaryMetadata::curated_project(
            "project.technical_runtime_morph_supplement",
            "Built-in runtime and tooling morphology supplement",
        );
        let runtime = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_runtime_morph_supplement.tsv"),
            runtime_metadata,
        )
        .expect("built-in runtime morphology supplement must be valid");
        lexicon.merge(runtime);
        let adjective_metadata = DictionaryMetadata::curated_project(
            "project.technical_adjective_morph_supplement",
            "Built-in technical short-adjective morphology supplement",
        );
        let adjectives = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_adjective_morph_supplement.tsv"),
            adjective_metadata,
        )
        .expect("built-in technical adjective morphology supplement must be valid");
        lexicon.merge(adjectives);
        let observability_metadata = DictionaryMetadata::curated_project(
            "project.technical_observability_morph_supplement",
            "Built-in observability morphology supplement",
        );
        let observability = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_observability_morph_supplement.tsv"),
            observability_metadata,
        )
        .expect("built-in observability morphology supplement must be valid");
        lexicon.merge(observability);
        let name_metadata = DictionaryMetadata::curated_project(
            "project.technical_name_morph_supplement",
            "Built-in nominative morphology for common technology names",
        );
        let names = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_name_morph_supplement.tsv"),
            name_metadata,
        )
        .expect("built-in technical name morphology supplement must be valid");
        lexicon.merge(names);
        let abbreviation_metadata = DictionaryMetadata::curated_project(
            "project.technical_abbreviation_morph_supplement",
            "Built-in nominative morphology for common technical abbreviations",
        );
        let abbreviations = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_abbreviation_morph_supplement.tsv"),
            abbreviation_metadata,
        )
        .expect("built-in technical abbreviation morphology supplement must be valid");
        lexicon.merge(abbreviations);
        let indeclinable_metadata = DictionaryMetadata::curated_project(
            "project.technical_indeclinable_morph_supplement",
            "Built-in indeclinable technical noun morphology supplement",
        );
        let indeclinable = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_indeclinable_morph_supplement.tsv"),
            indeclinable_metadata,
        )
        .expect("built-in indeclinable technical morphology supplement must be valid");
        lexicon.merge(indeclinable);
        let infrastructure_metadata = DictionaryMetadata::curated_project(
            "project.technical_infrastructure_morph_supplement",
            "Built-in infrastructure and systems Russian morphology supplement",
        );
        let infrastructure = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_infrastructure_morph_supplement.tsv"),
            infrastructure_metadata,
        )
        .expect("built-in infrastructure technical morphology supplement must be valid");
        lexicon.merge(infrastructure);
        let numeral_metadata = DictionaryMetadata::curated_project(
            "project.core_numeral_morph_supplement",
            "Built-in cardinal numeral disambiguation supplement",
        );
        let numerals = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/core_numeral_morph_supplement.tsv"),
            numeral_metadata,
        )
        .expect("built-in numeral morphology supplement must be valid");
        lexicon.merge(numerals);
        let verb_metadata = DictionaryMetadata::curated_project(
            "project.technical_verb_morph_supplement",
            "Built-in technical-prose verb morphology supplement",
        );
        let verbs = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_verb_morph_supplement.tsv"),
            verb_metadata,
        )
        .expect("built-in technical verb morphology supplement must be valid");
        lexicon.merge(verbs);
        let reflexive_metadata = DictionaryMetadata::curated_project(
            "project.technical_reflexive_verb_morph_supplement",
            "Built-in reflexive verb morphology for technical prose",
        );
        let reflexive = MorphLexicon::parse_tsv_with_metadata(
            include_str!("../../../../data/lexicon/technical_reflexive_verb_morph_supplement.tsv"),
            reflexive_metadata,
        )
        .expect("built-in technical reflexive verb morphology supplement must be valid");
        lexicon.merge(reflexive);
        lexicon
    }
