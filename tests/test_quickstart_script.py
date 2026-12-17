from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
QUICKSTART = ROOT / "scripts/setup/quickstart.sh"


def test_quickstart_help_exposes_demo_and_user_link_modes() -> None:
    result = subprocess.run(
        [str(QUICKSTART), "--help"], text=True, capture_output=True, check=True
    )
    assert "--demo" in result.stdout
    assert "--link" in result.stdout
    assert "--link-dir DIR" in result.stdout
    text = QUICKSTART.read_text()
    assert '--dest "$PROJECT_ROOT/data/lexicon"' in text
    assert '"$ORTHOS" morph-install "${MORPH_INSTALL_ARGS[@]}"' in text


def test_quickstart_refuses_to_replace_existing_non_symlink(tmp_path: Path) -> None:
    existing = tmp_path / "orthos"
    existing.write_text("keep me\n")

    result = subprocess.run(
        [
            str(QUICKSTART),
            "--demo",
            "--no-smoke",
            "--link-dir",
            str(tmp_path),
        ],
        text=True,
        capture_output=True,
    )

    assert result.returncode == 2
    assert "refusing to replace non-symlink" in result.stderr
    assert existing.read_text() == "keep me\n"


def test_relative_link_dir_is_resolved_from_callers_working_directory(tmp_path: Path) -> None:
    # Refusal happens before the build, so this validates path resolution cheaply.
    relative = tmp_path / "bin"
    relative.mkdir()
    existing = relative / "orthos"
    existing.write_text("keep me\n")

    result = subprocess.run(
        [
            str(QUICKSTART),
            "--demo",
            "--no-smoke",
            "--link-dir",
            "bin",
        ],
        cwd=tmp_path,
        text=True,
        capture_output=True,
    )

    assert result.returncode == 2
    assert str(existing) in result.stderr
    assert existing.read_text() == "keep me\n"


def test_quickstart_reports_missing_link_dir_argument() -> None:
    result = subprocess.run(
        [str(QUICKSTART), "--link-dir"], text=True, capture_output=True
    )
    assert result.returncode == 2
    assert "--link-dir requires DIR" in result.stderr
    assert "Usage:" in result.stderr


def test_quickstart_setup_checks_ignore_project_policy() -> None:
    text = QUICKSTART.read_text()
    assert 'doctor --no-config "${MORPH_ARGS[@]}"' in text
    assert 'MORPH_VERSION=${ORTHOS_MORPH_CACHE_VERSION:-morph-cache-v2}' in text
    assert '--require-release "$MORPH_VERSION"' in text
    assert '--version "$MORPH_VERSION"' in text
    assert 'ORTHOS_MORPH_CACHE_BASE_URL' in text
    lines = text.splitlines()
    smoke_no_config = next(i for i, line in enumerate(lines) if line.strip() == "--no-config \\")
    assert lines[smoke_no_config + 1].strip() == "--profile strict \\"


def test_quickstart_runs_fresh_checkout_binary_with_custom_cargo_target(tmp_path: Path) -> None:
    """Simulate a shared Cargo cache, including a stale binary in the checkout."""
    root = tmp_path / "Orthos checkout"
    setup = root / "scripts/setup"
    setup.mkdir(parents=True)
    script = setup / QUICKSTART.name
    shutil.copy2(QUICKSTART, script)
    binary = root / "target/release/orthos"
    binary.parent.mkdir(parents=True)
    binary.write_text("#!/bin/sh\nexit 42\n")
    binary.chmod(0o755)

    cargo = tmp_path / "cargo"
    cargo.write_text(
        """#!/bin/sh
set -eu
target=$CARGO_TARGET_DIR
while [ "$#" -gt 0 ]; do
    if [ "$1" = "--target-dir" ]; then shift; target=$1; fi
    shift
done
mkdir -p "$target/release"
cat > "$target/release/orthos" <<'EOF'
#!/bin/sh
echo "fresh:$1"
if [ "$1" = validate ]; then echo "$*" > "$VALIDATE_LOG"; fi
EOF
chmod +x "$target/release/orthos"
"""
    )
    cargo.chmod(0o755)
    validate_log = tmp_path / "validate.log"
    result = subprocess.run(
        [str(script), "--demo", "--link-dir", "local bin"],
        cwd=tmp_path,
        env={
            **os.environ,
            "CARGO_TARGET_DIR": str(tmp_path / "shared target"),
            "VALIDATE_LOG": str(validate_log),
            "PATH": f"{tmp_path}{os.pathsep}{os.environ['PATH']}",
        },
        text=True,
        capture_output=True,
    )
    assert result.returncode == 0, result.stderr
    assert "fresh:doctor" in result.stdout
    assert "fresh:check" in result.stdout
    assert f"Orthos is ready: {binary}" in result.stdout
    assert (tmp_path / "local bin/orthos").resolve() == binary
    assert validate_log.read_text().strip() == "validate"
