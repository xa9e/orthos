use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn cli_usage_errors_use_runtime_error_status_not_findings_status() {
    for args in [
        vec!["--definitely-invalid"],
        vec!["check", "--definitely-invalid"],
        vec!["check-tree", "--fail-on", "not-a-severity"],
    ] {
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty(), "args={args:?}");
        assert!(!output.stderr.is_empty(), "args={args:?}");
    }
}

#[test]
fn help_and_version_remain_successful_control_flow() {
    for args in [vec!["--help"], vec!["--version"], vec!["check", "--help"]] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(0), "args={args:?}");
        assert!(!output.stdout.is_empty(), "args={args:?}");
        assert!(output.stderr.is_empty(), "args={args:?}");
    }
}
