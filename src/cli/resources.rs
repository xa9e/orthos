const DEFAULT_RULES_PATH: &str = "rules";
const DEFAULT_MORPH_CACHE_PATH: &str = "data/lexicon/opencorpora.bincache";
const DEFAULT_DEMO_MORPH_PATH: &str = "data/lexicon/demo_morph.tsv";
const ORTHOS_HOME_ENV: &str = "ORTHOS_HOME";
const ORTHOS_MORPH_CACHE_ENV: &str = "ORTHOS_MORPH_CACHE";

fn nonempty_env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuleCorpusSource {
    Embedded,
    Directory(PathBuf),
}

fn resolve_rules_source(path: Option<PathBuf>) -> RuleCorpusSource {
    if let Some(path) = path {
        return RuleCorpusSource::Directory(path);
    }
    discover_existing_project_resource(DEFAULT_RULES_PATH)
        .map(RuleCorpusSource::Directory)
        .unwrap_or(RuleCorpusSource::Embedded)
}

fn load_rules_corpus(source: &RuleCorpusSource) -> anyhow::Result<Corpus> {
    match source {
        RuleCorpusSource::Embedded => Corpus::load_embedded(),
        RuleCorpusSource::Directory(path) => Corpus::load_dir(path),
    }
}

fn default_morph_cache_path() -> PathBuf {
    default_morph_cache_selection().0
}

fn default_morph_cache_selection() -> (PathBuf, &'static str) {
    if let Some(path) = nonempty_env_path(ORTHOS_MORPH_CACHE_ENV) {
        return (path, "env:ORTHOS_MORPH_CACHE");
    }
    if let Some(home) = nonempty_env_path(ORTHOS_HOME_ENV) {
        return (home.join(DEFAULT_MORPH_CACHE_PATH), "env:ORTHOS_HOME");
    }
    let relative = std::path::Path::new(DEFAULT_MORPH_CACHE_PATH);
    let executable = std::env::current_exe().ok();
    let checkout = executable
        .as_deref()
        .and_then(|value| discover_resource_from_executable(value, relative));
    let user = user_morph_cache_path();
    let fallback = executable
        .as_deref()
        .and_then(std::path::Path::parent)
        .map(|parent| parent.join(relative))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_MORPH_CACHE_PATH));
    let selected = choose_discovered_morph_cache(checkout.clone(), user.clone(), fallback);
    let source = if checkout.as_ref() == Some(&selected) {
        "checkout"
    } else if user.as_ref() == Some(&selected) {
        "user"
    } else {
        "detached-fallback"
    };
    (selected, source)
}

fn choose_discovered_morph_cache(
    checkout_candidate: Option<PathBuf>,
    user_candidate: Option<PathBuf>,
    detached_fallback: PathBuf,
) -> PathBuf {
    if let Some(path) = checkout_candidate.as_ref().filter(|path| path.is_file()) {
        return path.clone();
    }
    if let Some(path) = user_candidate.as_ref().filter(|path| path.is_file()) {
        return path.clone();
    }
    checkout_candidate
        .or(user_candidate)
        .unwrap_or(detached_fallback)
}

fn is_user_morph_cache_path(path: &std::path::Path) -> bool {
    user_morph_cache_path().as_deref() == Some(path)
}

fn user_morph_cache_path() -> Option<PathBuf> {
    Some(user_data_home()?.join("orthos/lexicon/opencorpora.bincache"))
}

fn user_data_home() -> Option<PathBuf> {
    if let Some(path) = nonempty_env_path("XDG_DATA_HOME").filter(|path| path.is_absolute()) {
        return Some(path);
    }
    #[cfg(windows)]
    if let Some(path) = nonempty_env_path("LOCALAPPDATA") {
        return Some(path);
    }
    let home = nonempty_env_path("HOME")?;
    #[cfg(target_os = "macos")]
    return Some(home.join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    return Some(home.join(".local/share"));
    #[allow(unreachable_code)]
    None
}

fn user_cache_home() -> Option<PathBuf> {
    if let Some(path) = nonempty_env_path("XDG_CACHE_HOME").filter(|path| path.is_absolute()) {
        return Some(path);
    }
    #[cfg(windows)]
    if let Some(path) = nonempty_env_path("LOCALAPPDATA") {
        return Some(path);
    }
    let home = nonempty_env_path("HOME")?;
    #[cfg(target_os = "macos")]
    return Some(home.join("Library/Caches"));
    #[cfg(all(unix, not(target_os = "macos")))]
    return Some(home.join(".cache"));
    #[allow(unreachable_code)]
    None
}

fn discover_existing_project_resource(relative: &str) -> Option<PathBuf> {
    let relative = std::path::Path::new(relative);
    if let Some(home) = nonempty_env_path(ORTHOS_HOME_ENV) {
        let candidate = home.join(relative);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    let executable = std::env::current_exe().ok()?;
    discover_resource_from_executable(&executable, relative)
        .filter(|candidate| candidate.exists())
}

fn discover_project_resource(relative: &str) -> Option<PathBuf> {
    let relative = std::path::Path::new(relative);

    if let Some(home) = nonempty_env_path(ORTHOS_HOME_ENV) {
        return Some(home.join(relative));
    }

    let executable = std::env::current_exe().ok()?;
    if let Some(candidate) = discover_resource_from_executable(&executable, relative) {
        return Some(candidate);
    }

    // A detached/copied binary must not silently consume a same-named `rules/`
    // or morphology path from an unrelated working directory. Keep the fallback
    // anchored to the executable so the resulting error/warning is deterministic;
    // ORTHOS_HOME is the explicit way to bind a detached binary to its resources.
    executable.parent().map(|parent| parent.join(relative))
}

fn discover_resource_from_executable(
    executable: &std::path::Path,
    relative: &std::path::Path,
) -> Option<PathBuf> {
    executable.parent()?.ancestors().find_map(|ancestor| {
        if !is_orthos_resource_root(ancestor) {
            return None;
        }
        Some(ancestor.join(relative))
    })
}

fn is_orthos_resource_root(path: &std::path::Path) -> bool {
    path.join(DEFAULT_RULES_PATH).is_dir()
        && path.join(DEFAULT_DEMO_MORPH_PATH).is_file()
}

#[cfg(test)]
mod resource_tests {
    use super::*;

    #[test]
    fn discovers_source_checkout_resource_from_target_binary() {
        let root = std::env::temp_dir().join(format!(
            "orthos-resource-test-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("unnamed")
        ));
        let resource = root.join("rules");
        std::fs::create_dir_all(&resource).unwrap();
        let demo = root.join("data/lexicon/demo_morph.tsv");
        std::fs::create_dir_all(demo.parent().unwrap()).unwrap();
        std::fs::write(&demo, "").unwrap();
        let executable = root.join("target/release/orthos");
        std::fs::create_dir_all(executable.parent().unwrap()).unwrap();

        let found = discover_resource_from_executable(&executable, std::path::Path::new("rules"));
        assert_eq!(found, Some(resource));
        let missing_production = discover_resource_from_executable(
            &executable,
            std::path::Path::new(DEFAULT_MORPH_CACHE_PATH),
        );
        assert_eq!(missing_production, Some(root.join(DEFAULT_MORPH_CACHE_PATH)));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn explicit_rules_path_is_never_rewritten() {
        let explicit = PathBuf::from("rules");
        assert_eq!(
            resolve_rules_source(Some(explicit.clone())),
            RuleCorpusSource::Directory(explicit)
        );
    }

    #[test]
    fn existing_user_cache_wins_over_missing_checkout_cache() {
        let root = std::env::temp_dir().join(format!(
            "orthos-resource-cache-choice-{}",
            std::process::id()
        ));
        let checkout = root.join("checkout/opencorpora.bincache");
        let user = root.join("user/opencorpora.bincache");
        std::fs::create_dir_all(user.parent().unwrap()).unwrap();
        std::fs::write(&user, b"RLM2").unwrap();

        let selected = choose_discovered_morph_cache(
            Some(checkout),
            Some(user.clone()),
            root.join("detached/opencorpora.bincache"),
        );
        assert_eq!(selected, user);
        std::fs::remove_dir_all(root).unwrap();
    }
}
