use orthos::MorphLexicon;
use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let mut roots = Vec::new();
    let mut cache = None::<PathBuf>;
    let mut russian_only = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cache" => cache = Some(PathBuf::from(args.next().expect("--cache requires PATH"))),
            "--russian-only" => russian_only = true,
            _ => roots.push(PathBuf::from(arg)),
        }
    }
    if roots.is_empty() {
        eprintln!(
            "usage: cargo run --example morph_coverage -- [--cache PATH] [--russian-only] <file-or-dir>..."
        );
        std::process::exit(2);
    }

    let mut files = Vec::new();
    for root in roots {
        collect_markdown(&root, russian_only, &mut files);
    }
    files.sort();
    files.dedup();

    let mut frequencies = HashMap::<String, usize>::new();
    for path in &files {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for word in cyrillic_words(&text) {
            if word.chars().count() >= 3 {
                *frequencies.entry(word.to_lowercase()).or_default() += 1;
            }
        }
    }
    let requested = frequencies.keys().cloned().collect::<BTreeSet<_>>();
    let morph = match cache {
        Some(path) => MorphLexicon::load_cache_for_forms(&path, &requested)
            .unwrap_or_else(|err| panic!("failed to load {}: {err}", path.display()))
            .with_curated_project_supplement(),
        None => MorphLexicon::demo(),
    };

    let total = frequencies.values().sum::<usize>();
    let mut analyzed = 0usize;
    let mut unknown = Vec::new();
    for (word, count) in frequencies {
        if morph.analyze(&word).is_empty() {
            unknown.push((word, count));
        } else {
            analyzed += count;
        }
    }
    unknown.sort_by(|(left_word, left_count), (right_word, right_count)| {
        right_count
            .cmp(left_count)
            .then_with(|| left_word.cmp(right_word))
    });
    println!(
        "files={} cyrillic_tokens={} analyzed={} unknown={} coverage={:.4}",
        files.len(),
        total,
        analyzed,
        total.saturating_sub(analyzed),
        if total == 0 {
            1.0
        } else {
            analyzed as f64 / total as f64
        }
    );
    for (word, count) in unknown {
        println!("{count}\t{word}");
    }
}

fn collect_markdown(path: &Path, russian_only: bool, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if path.extension().and_then(|ext| ext.to_str()) == Some("md")
            && (!russian_only || name.ends_with(".ru.md"))
        {
            out.push(path.to_path_buf());
        }
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        collect_markdown(&entry.path(), russian_only, out);
    }
}

fn cyrillic_words(text: &str) -> impl Iterator<Item = &str> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, ch) in text.char_indices() {
        if is_cyrillic(ch) {
            start.get_or_insert(index);
        } else if let Some(word_start) = start.take() {
            spans.push((word_start, index));
        }
    }
    if let Some(word_start) = start {
        spans.push((word_start, text.len()));
    }
    spans.into_iter().map(|(start, end)| &text[start..end])
}

fn is_cyrillic(ch: char) -> bool {
    matches!(ch, '\u{0400}'..='\u{04FF}' | '\u{0500}'..='\u{052F}')
}
