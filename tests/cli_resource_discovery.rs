use std::fs;
use std::process::{Command, Output};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn scratch_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("orthos-{label}-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&path).expect("create scratch directory");
    path
}

fn output_with_text_file_busy_retry(command: &mut Command) -> std::io::Result<Output> {
    const MAX_ATTEMPTS: usize = 5;
    for attempt in 0..MAX_ATTEMPTS {
        match command.output() {
            Err(error) if error.raw_os_error() == Some(26) && attempt + 1 < MAX_ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
    unreachable!("bounded command retry always returns")
}

#[test]
fn default_rules_are_discovered_from_binary_checkout_when_cwd_is_elsewhere() {
    let cwd = scratch_dir("resource-discovery");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("validate")
        .current_dir(&cwd)
        .output()
        .expect("run orthos validate");
    let _ = fs::remove_dir_all(&cwd);

    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn default_rules_do_not_collide_with_an_unrelated_rules_directory_in_cwd() {
    let cwd = scratch_dir("resource-collision");
    let local_rules = cwd.join("rules");
    fs::create_dir_all(&local_rules).expect("create unrelated rules directory");
    fs::write(
        local_rules.join("broken.yaml"),
        ": definitely not an Orthos rule
",
    )
    .expect("write unrelated rule file");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("validate")
        .current_dir(&cwd)
        .output()
        .expect("run orthos validate");
    let _ = fs::remove_dir_all(&cwd);

    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn explicit_rules_path_is_not_replaced_by_checkout_discovery() {
    let cwd = scratch_dir("explicit-resource");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["validate", "--rules", "definitely-missing-rules"])
        .current_dir(&cwd)
        .output()
        .expect("run orthos validate");
    let _ = fs::remove_dir_all(&cwd);

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("definitely-missing-rules"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn orthos_home_allows_a_copied_binary_to_use_checkout_resources() {
    let cwd = scratch_dir("resource-home-cwd");
    let bin_dir = scratch_dir("resource-home-bin");
    let copied = bin_dir.join("orthos-copy");
    fs::copy(env!("CARGO_BIN_EXE_orthos"), &copied).expect("copy test binary");

    let output = output_with_text_file_busy_retry(
        Command::new(&copied)
            .arg("validate")
            .env("ORTHOS_HOME", env!("CARGO_MANIFEST_DIR"))
            .current_dir(&cwd),
    )
    .expect("run copied orthos binary");
    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let status = output_with_text_file_busy_retry(
        Command::new(&copied)
            .args(["morph-status", "--format", "json"])
            .env("ORTHOS_HOME", env!("CARGO_MANIFEST_DIR"))
            .env_remove("ORTHOS_MORPH_CACHE")
            .current_dir(&cwd),
    )
    .expect("run copied orthos morph-status");
    assert!(status.status.success());
    let report: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(
        report["path"],
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/lexicon/opencorpora.bincache")
            .display()
            .to_string()
    );

    let _ = fs::remove_dir_all(&cwd);
    let _ = fs::remove_dir_all(&bin_dir);
}

#[cfg(unix)]
#[test]
fn symlinked_checkout_binary_keeps_checkout_resource_discovery() {
    use std::os::unix::fs::symlink;

    let cwd = scratch_dir("resource-symlink-cwd");
    let bin_dir = scratch_dir("resource-symlink-bin");
    let link = bin_dir.join("orthos");
    symlink(env!("CARGO_BIN_EXE_orthos"), &link).expect("symlink test binary");

    let output = Command::new(&link)
        .arg("validate")
        .current_dir(&cwd)
        .output()
        .expect("run symlinked orthos binary");
    let _ = fs::remove_dir_all(&cwd);
    let _ = fs::remove_dir_all(&bin_dir);

    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn copied_binary_does_not_treat_an_unrelated_cwd_rules_directory_as_orthos_home() {
    let cwd = scratch_dir("copied-unrelated-cwd");
    fs::create_dir_all(cwd.join("rules")).expect("create unrelated rules directory");
    fs::write(
        cwd.join("rules/not-orthos.yaml"),
        "this is intentionally not an Orthos rule corpus
",
    )
    .expect("write unrelated rules file");
    let bin_dir = scratch_dir("copied-unrelated-bin");
    let copied = bin_dir.join("orthos-copy");
    fs::copy(env!("CARGO_BIN_EXE_orthos"), &copied).expect("copy test binary");

    let output = output_with_text_file_busy_retry(
        Command::new(&copied)
            .arg("validate")
            .env("ORTHOS_HOME", "")
            .env("ORTHOS_MORPH_CACHE", "")
            .current_dir(&cwd),
    )
    .expect("run copied orthos binary");
    assert!(
        output.status.success(),
        "detached binary should fall back to embedded rules: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("not-orthos.yaml"),
        "unrelated cwd rules must not be parsed: stderr={stderr}"
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with("Corpus OK:"),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );

    let explicit_local = Command::new(&copied)
        .args(["validate", "--rules", "rules"])
        .env("ORTHOS_HOME", "")
        .current_dir(&cwd)
        .output()
        .expect("validate explicit local rules");
    assert!(
        !explicit_local.status.success(),
        "explicit --rules rules must use the local directory instead of embedded rules"
    );
    assert!(
        String::from_utf8_lossy(&explicit_local.stderr).contains("not-orthos.yaml"),
        "stderr={}",
        String::from_utf8_lossy(&explicit_local.stderr)
    );

    let input = cwd.join("input.txt");
    fs::write(&input, "Я незнаю.\n").expect("write detached-binary input");
    let missing = cwd.join("no-production.bincache");
    let run_check = |lexicon: Option<&std::path::Path>| {
        let mut command = Command::new(&copied);
        command
            .args([
                "check",
                "--profile",
                "strict",
                "--format",
                "json",
                "--no-config",
            ])
            .arg(&input)
            .env("ORTHOS_HOME", "")
            .env("ORTHOS_MORPH_CACHE", &missing)
            .current_dir(&cwd);
        if let Some(path) = lexicon {
            command.arg("--morph-lexicon").arg(path);
        }
        command.output().expect("check with copied orthos binary")
    };
    let denied = run_check(None);
    assert!(!denied.status.success());
    assert!(denied.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&denied.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&denied.stderr)
    );
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let checked = run_check(Some(&demo));
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    let issues: Vec<serde_json::Value> = serde_json::from_slice(&checked.stdout).unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue["rule_id"] == "ru.orthography.ne_common_confusables"),
        "debug check should still accept an explicitly selected demo source: {issues:?}"
    );

    let _ = fs::remove_dir_all(&cwd);
    let _ = fs::remove_dir_all(&bin_dir);
}
