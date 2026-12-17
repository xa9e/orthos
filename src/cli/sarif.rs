const SARIF_VERSION: &str = "2.1.0";
const SARIF_SCHEMA: &str = "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";

fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

fn sarif_source_root() -> Option<PathBuf> {
    if let Some(root) = current_git_root() {
        return Some(root);
    }
    let cwd = std::env::current_dir().ok()?;
    Some(fs::canonicalize(&cwd).unwrap_or(cwd))
}

fn sarif_absolute_path(path: &std::path::Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    fs::canonicalize(&absolute).unwrap_or(absolute)
}

#[cfg(unix)]
fn sarif_path_bytes(path: &std::path::Path, _windows_separators: bool) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn sarif_path_bytes(path: &std::path::Path, windows_separators: bool) -> Vec<u8> {
    let text = path.to_string_lossy();
    if windows_separators {
        text.replace('\\', "/").into_bytes()
    } else {
        text.into_owned().into_bytes()
    }
}

fn sarif_percent_encode_path(bytes: &[u8], allow_colon: bool) -> String {
    let mut encoded = String::with_capacity(bytes.len() + 8);
    for byte in bytes {
        match *byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'/' => encoded.push(*byte as char),
            b':' if allow_colon => encoded.push(':'),
            _ => {
                use std::fmt::Write as _;
                write!(&mut encoded, "%{byte:02X}").expect("writing to String cannot fail");
            }
        }
    }
    encoded
}

struct TreeArtifactUris {
    source_root: Option<PathBuf>,
    git_snapshot: bool,
}

impl TreeArtifactUris {
    fn new(tree: &TreeInputArgs) -> Self {
        Self {
            source_root: sarif_source_root(),
            git_snapshot: tree.staged || tree.changed_from.is_some(),
        }
    }

    fn uri(&self, path: &std::path::Path) -> String {
        // Git supplies absolute paths rooted at the canonical worktree root.
        // An unstaged symlink (including in a parent directory) must not move
        // an index/HEAD diagnostic onto a different artifact.
        let resolved = (!self.git_snapshot).then(|| sarif_absolute_path(path));
        let absolute = resolved.as_deref().unwrap_or(path);
        if let Some(root) = &self.source_root
            && let Ok(relative) = absolute.strip_prefix(root)
        {
            return sarif_percent_encode_path(&sarif_path_bytes(relative, true), false);
        }

        let encoded = sarif_percent_encode_path(&sarif_path_bytes(absolute, true), true);
        #[cfg(windows)]
        {
            format!("file:///{}", encoded.trim_start_matches('/'))
        }
        #[cfg(not(windows))]
        {
            format!("file://{encoded}")
        }
    }
}

fn sarif_region(issue: &orthos::Issue) -> serde_json::Value {
    serde_json::json!({
        "startLine": issue.start.line,
        "startColumn": issue.start.column,
        "endLine": issue.end.line,
        "endColumn": issue.end.column,
    })
}

fn sarif_rule_descriptors(corpus: &Corpus, filter: &orthos::RuleFilter) -> Vec<serde_json::Value> {
    let mut rules = corpus
        .rules()
        .iter()
        .filter(|rule| filter.matches(rule))
        .collect::<Vec<_>>();
    rules.sort_by(|left, right| left.id.cmp(&right.id));
    rules
        .into_iter()
        .map(|rule| {
            serde_json::json!({
                "id": rule.id.to_string(),
                "shortDescription": { "text": rule.title },
                "defaultConfiguration": { "level": sarif_level(rule.severity) },
                "properties": {
                    "domain": rule.domain.to_string(),
                    "status": rule.status.to_string(),
                    "detector": rule.detector.kind(),
                    "defaultSafe": rule.is_default_safe(),
                },
            })
        })
        .collect()
}

fn sarif_result(artifact_uri: &str, issue: &orthos::Issue) -> serde_json::Value {
    let region = sarif_region(issue);
    let mut result = serde_json::json!({
        "ruleId": issue.rule_id.to_string(),
        "level": sarif_level(issue.severity),
        "message": { "text": issue.message },
        "locations": [{
            "physicalLocation": {
                "artifactLocation": { "uri": artifact_uri },
                "region": region,
            }
        }],
        "properties": {
            "excerpt": issue.excerpt,
        },
    });

    if let Some(properties) = result.get_mut("properties").and_then(serde_json::Value::as_object_mut) {
        if let Some(suggestion) = issue.suggestion.as_deref() {
            properties.insert("suggestion".to_owned(), suggestion.into());
        }
        if let Some(explanation) = issue.explanation.as_deref() {
            properties.insert("explanation".to_owned(), explanation.into());
        }
        if !issue.source_refs.is_empty() {
            properties.insert(
                "sourceRefs".to_owned(),
                serde_json::Value::Array(
                    issue
                        .source_refs
                        .iter()
                        .map(|value| value.to_string().into())
                        .collect(),
                ),
            );
        }
        if let Some(replacement) = issue.replacement.as_deref() {
            // A diagnostic replacement is useful to reviewers but is not yet a
            // postcondition-safe auto-fix. `orthos fix` performs the stronger
            // overlap/policy/re-check closure before writing any replacement.
            properties.insert("replacementCandidate".to_owned(), replacement.into());
        }
    }
    result
}

fn sarif_report(
    corpus: &Corpus,
    documents: &[(PathBuf, String)],
    results: &[orthos::CheckResult],
    filter: &orthos::RuleFilter,
    morphology: &MorphStatusReport,
    artifact_uris: &TreeArtifactUris,
) -> Result<serde_json::Value> {
    let rule_corpus_sha256 = rule_corpus_sha256(corpus)?;
    let mut sarif_artifacts = Vec::with_capacity(documents.len());
    let mut sarif_results = Vec::new();
    for ((path, text), result) in documents.iter().zip(results) {
        let uri = artifact_uris.uri(path);
        sarif_artifacts.push(serde_json::json!({
            "location": { "uri": uri },
            "length": text.len(),
            "hashes": { "sha-256": sha256_text(text) },
        }));
        sarif_results.extend(result.issues().iter().map(|issue| sarif_result(&uri, issue)));
    }

    Ok(serde_json::json!({
        "$schema": SARIF_SCHEMA,
        "version": SARIF_VERSION,
        "runs": [{
            "columnKind": "unicodeCodePoints",
            "newlineSequences": ["\n"],
            "tool": {
                "driver": {
                    "name": "Orthos",
                    "semanticVersion": env!("CARGO_PKG_VERSION"),
                    "informationUri": env!("CARGO_PKG_REPOSITORY"),
                    "rules": sarif_rule_descriptors(corpus, filter),
                }
            },
            "artifacts": sarif_artifacts,
            "results": sarif_results,
            "properties": {
                "ruleCorpusSha256": rule_corpus_sha256,
                "morphology": {
                    "backend": morphology.backend,
                    "productionReady": morphology.production_ready,
                    "indexesReady": morphology.indexes_ready,
                    "releaseTag": morphology.release_tag,
                    "discovery": morphology.discovery,
                    "path": morphology.path,
                },
            },
        }],
    }))
}
