use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[path = "build/morpheme_seed.rs"]
mod morpheme_seed;

fn collect_yaml(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", dir.display()))
        .map(|entry| entry.expect("failed to read rules directory entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_yaml(root, &path, out);
            continue;
        }
        if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
        {
            let relative = path
                .strip_prefix(root.parent().expect("rules directory has parent"))
                .expect("rule path is below manifest root")
                .to_path_buf();
            out.push(relative);
        }
    }
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let rules = manifest.join("rules");
    println!("cargo:rerun-if-changed={}", rules.display());

    let mut files = Vec::new();
    collect_yaml(&rules, &rules, &mut files);
    assert!(
        !files.is_empty(),
        "no YAML rule files found below {}",
        rules.display()
    );

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let generated = out_dir.join("embedded_rules.rs");
    let mut output = fs::File::create(&generated)
        .unwrap_or_else(|error| panic!("failed to create {}: {error}", generated.display()));
    writeln!(
        output,
        "const EMBEDDED_RULE_DOCUMENTS: &[(&str, &str)] = &["
    )
    .expect("write embedded rule header");
    for relative in files {
        let absolute = manifest.join(&relative);
        writeln!(
            output,
            "    ({:?}, include_str!({:?})),",
            relative.to_string_lossy(),
            absolute.to_string_lossy()
        )
        .expect("write embedded rule entry");
    }
    writeln!(output, "];\n").expect("write embedded rule footer");

    morpheme_seed::generate(&manifest, &out_dir);
}
