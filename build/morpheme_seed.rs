use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;

#[derive(Debug)]
struct MorphemeRow {
    kind: String,
    form: String,
    tags: Vec<String>,
    productivity: String,
}

fn kind_tokens(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "prefix" => ("PREFIXES", "MorphemeKind::Prefix"),
        "root" => ("ROOTS", "MorphemeKind::Root"),
        "derivational_suffix" => ("SUFFIXES", "MorphemeKind::DerivationalSuffix"),
        "ending" => ("ENDINGS", "MorphemeKind::Ending"),
        "interfix" => ("INTERFIXES", "MorphemeKind::Interfix"),
        "postfix" => ("POSTFIXES", "MorphemeKind::Postfix"),
        other => panic!("unsupported morpheme kind {other:?}"),
    }
}

fn productivity_token(value: &str) -> &'static str {
    match value {
        "closed" => "MorphemeProductivity::Closed",
        "limited" => "MorphemeProductivity::Limited",
        "productive" => "MorphemeProductivity::Productive",
        "highly_productive" => "MorphemeProductivity::HighlyProductive",
        other => panic!("unsupported morpheme productivity {other:?}"),
    }
}

fn has_tag(row: &MorphemeRow, tag: &str) -> bool {
    row.tags.iter().any(|candidate| candidate == tag)
}

fn is_russian_vowel(ch: char) -> bool {
    matches!(
        ch,
        'а' | 'е' | 'ё' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я'
    )
}

fn validate_morpheme_rows(rows: &[MorphemeRow]) {
    let mut seen = BTreeSet::new();
    for row in rows {
        kind_tokens(&row.kind);
        productivity_token(&row.productivity);
        assert!(
            !row.form.is_empty(),
            "morpheme form must not be empty in TSV seed"
        );
        assert_eq!(
            row.form,
            row.form.to_lowercase(),
            "morpheme form must be lowercase: {:?}",
            row.form
        );
        assert!(
            !row.tags.is_empty(),
            "morpheme {:?}/{:?} must have at least one tag",
            row.kind,
            row.form
        );
        let unique_tags = row.tags.iter().collect::<BTreeSet<_>>();
        assert_eq!(
            unique_tags.len(),
            row.tags.len(),
            "morpheme {:?}/{:?} contains duplicate tags",
            row.kind,
            row.form
        );
        assert!(
            seen.insert((row.kind.as_str(), row.form.as_str())),
            "duplicate morpheme {:?}/{:?}",
            row.kind,
            row.form
        );
        assert!(
            !(has_tag(row, "i_y_shift") && has_tag(row, "i_y_preserve")),
            "prefix {:?} cannot both shift and preserve initial и",
            row.form
        );
        if has_tag(row, "i_y_shift_base") {
            assert_eq!(row.kind, "root", "i_y_shift_base is only valid on roots");
            assert!(
                row.form.starts_with('и'),
                "i_y_shift_base root {:?} must start with и",
                row.form
            );
        }
        if has_tag(row, "i_y_shift") || has_tag(row, "i_y_preserve") {
            assert_eq!(
                row.kind, "prefix",
                "i/y prefix behavior is only valid on prefixes"
            );
            let final_char = row
                .form
                .chars()
                .next_back()
                .expect("non-empty form checked above");
            assert!(
                !is_russian_vowel(final_char),
                "i/y prefix behavior requires a consonant-final prefix: {:?}",
                row.form
            );
        }
        if has_tag(row, "i_y_shift") && has_tag(row, "z_s_pair") {
            assert!(
                row.form.ends_with('з'),
                "i_y_shift on a z/s pair must be attached to the з-form: {:?}",
                row.form
            );
        }
        if has_tag(row, "z_s_pair") {
            assert_eq!(row.kind, "prefix", "z_s_pair is only valid on prefixes");
            assert!(
                row.form.ends_with('з') || row.form.ends_with('с'),
                "z_s_pair prefix {:?} must end in з/с",
                row.form
            );
        }
    }

    for required_kind in [
        "prefix",
        "root",
        "derivational_suffix",
        "ending",
        "interfix",
        "postfix",
    ] {
        assert!(
            rows.iter().any(|row| row.kind == required_kind),
            "morpheme inventory kind {required_kind:?} must not be empty"
        );
    }

    let prefixes = rows
        .iter()
        .filter(|row| row.kind == "prefix")
        .map(|row| (row.form.as_str(), row))
        .collect::<BTreeMap<_, _>>();
    for row in rows.iter().filter(|row| has_tag(row, "z_s_pair")) {
        let counterpart = if let Some(stem) = row.form.strip_suffix('з') {
            format!("{stem}с")
        } else if let Some(stem) = row.form.strip_suffix('с') {
            format!("{stem}з")
        } else {
            unreachable!("z_s_pair suffix checked above")
        };
        let peer = prefixes.get(counterpart.as_str()).unwrap_or_else(|| {
            panic!(
                "z_s_pair prefix {:?} has no counterpart {:?}",
                row.form, counterpart
            )
        });
        assert!(
            has_tag(peer, "z_s_pair"),
            "z/s counterpart {:?} lacks z_s_pair tag",
            counterpart
        );
    }
}

pub fn generate(manifest: &Path, out_dir: &Path) {
    let source = manifest.join("data/morphemes/ru_derivational_morphemes.seed.tsv");
    println!("cargo:rerun-if-changed={}", source.display());
    let text = fs::read_to_string(&source)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", source.display()));
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("kind\tform\ttags\tproductivity\tnote"),
        "unexpected morpheme seed header in {}",
        source.display()
    );

    let mut rows = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let columns = line.split('\t').collect::<Vec<_>>();
        assert_eq!(
            columns.len(),
            5,
            "{}:{} must contain exactly five TSV columns",
            source.display(),
            index + 2
        );
        assert!(
            !columns[4].trim().is_empty(),
            "{}:{} note must not be empty",
            source.display(),
            index + 2
        );
        let tags = columns[2]
            .split('|')
            .map(str::trim)
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>();
        assert!(
            tags.iter().all(|tag| !tag.is_empty()),
            "{}:{} contains an empty tag",
            source.display(),
            index + 2
        );
        rows.push(MorphemeRow {
            kind: columns[0].to_owned(),
            form: columns[1].to_owned(),
            tags,
            productivity: columns[3].to_owned(),
        });
    }
    validate_morpheme_rows(&rows);

    let generated = out_dir.join("embedded_morpheme_seed.rs");
    let mut output = fs::File::create(&generated)
        .unwrap_or_else(|error| panic!("failed to create {}: {error}", generated.display()));
    for kind in [
        "prefix",
        "root",
        "derivational_suffix",
        "ending",
        "interfix",
        "postfix",
    ] {
        let (static_name, kind_token) = kind_tokens(kind);
        writeln!(
            output,
            "pub static {static_name}: &[MorphemeEntry] = morpheme_inventory!("
        )
        .expect("write morpheme static header");
        writeln!(output, "    {kind_token}, {{").expect("write morpheme kind");
        for row in rows.iter().filter(|row| row.kind == kind) {
            let tags = row
                .tags
                .iter()
                .map(|tag| format!("{tag:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                output,
                "        {:?} => ({}, [{}]),",
                row.form,
                productivity_token(&row.productivity),
                tags
            )
            .expect("write morpheme row");
        }
        writeln!(output, "    }}\n);\n").expect("write morpheme static footer");
    }
}
