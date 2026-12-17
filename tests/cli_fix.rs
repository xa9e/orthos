use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-cli-fix-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path).expect("fixture directory creates");
    path
}

fn fix_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .arg("fix")
        .arg("--rules")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules"))
        .arg("--profile")
        .arg("strict")
        .arg("--rule-id")
        .arg("ru.typography.multiple_spaces");
    command
}

#[test]
fn fix_in_place_rewrites_file_without_stdout() {
    let dir = fixture_dir("in-place");
    let input = dir.join("input.txt");
    fs::write(&input, "Текст  с лишним пробелом.\n").expect("fixture writes");

    let output = fix_command()
        .arg(&input)
        .arg("--in-place")
        .output()
        .expect("fix executes");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "in-place fix must not emit corrected text to stdout"
    );
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "Текст с лишним пробелом.\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("Applied 1 verified fixes"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fix_output_keeps_input_unchanged() {
    let dir = fixture_dir("output");
    let input = dir.join("input.txt");
    let corrected = dir.join("corrected.txt");
    fs::write(&input, "Текст  с лишним пробелом.\n").expect("fixture writes");

    let output = fix_command()
        .arg(&input)
        .arg("--output")
        .arg(&corrected)
        .output()
        .expect("fix executes");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "Текст  с лишним пробелом.\n"
    );
    assert_eq!(
        fs::read_to_string(&corrected).unwrap(),
        "Текст с лишним пробелом.\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fix_in_place_requires_input_path() {
    let output = fix_command()
        .arg("--in-place")
        .output()
        .expect("fix executes");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--in-place requires an input file path")
    );
}

#[cfg(unix)]
#[test]
fn fix_in_place_preserves_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = fixture_dir("permissions");
    let input = dir.join("input.txt");
    fs::write(&input, "Текст  с лишним пробелом.\n").expect("fixture writes");
    fs::set_permissions(&input, fs::Permissions::from_mode(0o640)).unwrap();

    let output = fix_command()
        .arg(&input)
        .arg("--in-place")
        .output()
        .expect("fix executes");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::metadata(&input).unwrap().permissions().mode() & 0o777,
        0o640
    );
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_in_place_refuses_symbolic_link() {
    use std::os::unix::fs::symlink;

    let dir = fixture_dir("symlink");
    let target = dir.join("target.txt");
    let link = dir.join("link.txt");
    fs::write(&target, "Текст  с лишним пробелом.\n").expect("fixture writes");
    symlink(&target, &link).expect("symlink creates");

    let output = fix_command()
        .arg(&link)
        .arg("--in-place")
        .output()
        .expect("fix executes");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("refusing to atomically replace symbolic link")
    );
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "Текст  с лишним пробелом.\n"
    );
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_in_place_noop_does_not_replace_file() {
    use std::os::unix::fs::MetadataExt;

    let dir = fixture_dir("noop");
    let input = dir.join("input.txt");
    fs::write(&input, "Текст без лишнего пробела.\n").expect("fixture writes");
    let before = fs::metadata(&input).expect("fixture stats");

    let output = fix_command()
        .arg(&input)
        .arg("--in-place")
        .output()
        .expect("fix executes");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = fs::metadata(&input).expect("result stats");
    assert_eq!(
        before.ino(),
        after.ino(),
        "no-op in-place fix must not replace the file"
    );
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "Текст без лишнего пробела.\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("Applied 0 verified fixes"));
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_output_alias_treats_input_as_an_in_place_edit() {
    use std::os::unix::fs::PermissionsExt;

    let dir = fixture_dir("output-alias");
    let input = dir.join("input.txt");
    fs::write(&input, "Текст  с пробелом.\n").unwrap();
    fs::set_permissions(&input, fs::Permissions::from_mode(0o640)).unwrap();
    let output = fix_command()
        .current_dir(&dir)
        .args(["input.txt", "--output"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&input).unwrap(), "Текст с пробелом.\n");
    assert_eq!(
        fs::metadata(&input).unwrap().permissions().mode() & 0o777,
        0o640
    );
    fs::remove_dir_all(dir).unwrap();
}
