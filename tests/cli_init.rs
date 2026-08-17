use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-init-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn init_creates_ci_ready_config_and_config_status_reads_it() {
    let root = fixture_dir("create");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("Next: orthos morph-install && orthos doctor && orthos check-tree")
    );

    let config = root.join(".orthos.yaml");
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.contains("version: 1"));
    assert!(text.contains("profile: default"));
    assert!(text.contains("fail_on: warning"));
    assert!(text.contains("require_production: true"));
    assert!(text.contains("require_indexes: true"));
    assert!(text.contains("release: morph-cache-v2"));

    let status = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(status.status.success());
    let report: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(report["loaded"], true);
    assert_eq!(report["config"]["profile"], "default");
    assert_eq!(report["config"]["fail_on"], "warning");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_refuses_to_overwrite_existing_config() {
    let root = fixture_dir("overwrite");
    let config = root.join(".orthos.yaml");
    fs::write(&config, "keep me\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to overwrite"));
    assert_eq!(fs::read_to_string(&config).unwrap(), "keep me\n");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_can_create_an_explicit_nested_path() {
    let root = fixture_dir("nested");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["init", "--path", "config/orthos.yaml"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("config/orthos.yaml").is_file());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resource_commands_ignore_broken_project_config() {
    let root = fixture_dir("resource");
    fs::write(root.join(".orthos.yaml"), "this: is: broken\n").unwrap();

    let morph = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        morph.status.success(),
        "{}",
        String::from_utf8_lossy(&morph.stderr)
    );

    let validate = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("validate")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        validate.status.success(),
        "{}",
        String::from_utf8_lossy(&validate.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resource_and_setup_commands_reject_meaningless_project_config_flags() {
    let root = fixture_dir("config-flags");
    for args in [
        vec!["init", "--no-config"],
        vec!["morph-status", "--no-config"],
        vec!["morph-install", "--no-config"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("independent of .orthos.yaml"));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn starter_config_requires_production_morphology_before_running_ci_gate() {
    let root = fixture_dir("ci-gate");
    let init = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(init.status.success());
    fs::write(root.join("README.md"), "Я незнаю.\n").unwrap();
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let rejected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--jobs", "1", "--morph-lexicon"])
        .arg(&demo)
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("project morphology policy"),
        "stderr={}",
        String::from_utf8_lossy(&rejected.stderr)
    );

    let raw = root.join("tiny.tsv");
    let cache = root.join("tiny.bincache");
    fs::write(&raw, "мама\tмама\tNOUN\tgender=fem|number=sing|case=nom\n").unwrap();
    let compiled = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(&raw)
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    fs::write(format!("{}.version", cache.display()), "morph-cache-v2\n").unwrap();

    let gate = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--jobs", "1", "--morph-lexicon"])
        .arg(&cache)
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(gate.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gate.stdout).contains("ru.orthography.ne_"));

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn init_refuses_dangling_symlink_instead_of_following_it() {
    use std::os::unix::fs::symlink;

    let root = fixture_dir("dangling-symlink");
    let outside = root.join("outside.yaml");
    symlink(&outside, root.join(".orthos.yaml")).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to overwrite"));
    assert!(!outside.exists());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_defaults_to_enclosing_git_root_from_nested_directory() {
    let root = fixture_dir("git-root");
    fs::create_dir_all(root.join(".git")).unwrap();
    let nested = root.join("docs/guide");
    fs::create_dir_all(&nested).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(root.join(".orthos.yaml").is_file());
    assert!(!nested.join(".orthos.yaml").exists());
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains(&root.join(".orthos.yaml").display().to_string())
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_explicit_relative_path_stays_relative_to_current_directory_inside_git() {
    let root = fixture_dir("explicit-inside-git");
    fs::create_dir_all(root.join(".git")).unwrap();
    let nested = root.join("docs");
    fs::create_dir_all(&nested).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["init", "--path", "local/orthos.yaml"])
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(nested.join("local/orthos.yaml").is_file());
    assert!(!root.join(".orthos.yaml").exists());

    fs::remove_dir_all(root).unwrap();
}
