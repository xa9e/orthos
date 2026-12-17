import tempfile
import unittest
from pathlib import Path

from scripts.dev.project_health import (
    cargo_lock_errors,
    dangling_rust_attribute_errors,
    embedded_nul_errors,
    find_oversized_files,
    invalid_utf8_errors,
    onboarding_errors,
    pytest_discovery_errors,
    license_metadata_errors,
    rust_include_str_errors,
)


class ProjectHealthTests(unittest.TestCase):
    def test_finds_oversized_checked_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "src").mkdir()
            target = root / "src" / "large.rs"
            target.write_text("x\n" * 4, encoding="utf-8")

            oversized = find_oversized_files(root, limit=3)

        self.assertEqual(len(oversized), 1)
        self.assertEqual(str(oversized[0].path), "src/large.rs")
        self.assertEqual(oversized[0].line_count, 4)

    def test_allows_large_demo_morph_fixture(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = root / "data" / "lexicon" / "demo_morph.tsv"
            target.parent.mkdir(parents=True)
            target.write_text("x\n" * 4, encoding="utf-8")

            oversized = find_oversized_files(root, limit=3)

        self.assertEqual(oversized, [])


    def test_rejects_embedded_nul_in_textual_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "src"
            src.mkdir()
            (src / "bad.rs").write_bytes(b"fn x() {}\n\0hidden\n")
            (src / "ok.rs").write_text("fn y() {}\n", encoding="utf-8")

            errors = embedded_nul_errors(root)

        self.assertEqual(len(errors), 1)
        self.assertIn("src/bad.rs", errors[0])
        self.assertIn("embedded NUL", errors[0])

    def test_rejects_invalid_utf8_in_textual_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "src"
            src.mkdir()
            (src / "bad.rs").write_bytes(b"fn x() {}\n\xff\n")
            (src / "ok.rs").write_text("fn y() {}\n", encoding="utf-8")

            errors = invalid_utf8_errors(root)

        self.assertEqual(len(errors), 1)
        self.assertIn("src/bad.rs", errors[0])
        self.assertIn("invalid UTF-8", errors[0])

    def test_rejects_placeholder_cargo_lock_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.lock").write_text(
                'checksum = "Could not get crate checksum"\n', encoding="utf-8"
            )

            errors = cargo_lock_errors(root, require_lock=False)

        self.assertEqual(len(errors), 1)
        self.assertIn("placeholder crate checksums", errors[0])

    def test_allows_missing_lock_when_not_required(self):
        with tempfile.TemporaryDirectory() as tmp:
            errors = cargo_lock_errors(Path(tmp), require_lock=False)

        self.assertEqual(errors, [])

    def test_rejects_missing_include_str_targets(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "src"
            src.mkdir()
            (src / "lib.rs").write_text(
                'const DATA: &str = include_str!("../data/missing.tsv");\n',
                encoding="utf-8",
            )

            errors = rust_include_str_errors(root)

        self.assertEqual(len(errors), 1)
        self.assertIn("missing include_str target", errors[0])

    def test_rejects_dangling_rust_attributes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "src"
            src.mkdir()
            (src / "lib.rs").write_text("#[cfg(test)]\n", encoding="utf-8")

            errors = dangling_rust_attribute_errors(root)

        self.assertEqual(len(errors), 1)
        self.assertIn("dangling Rust attribute", errors[0])


    def test_onboarding_errors_require_real_quickstart_markers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for relative in (
                "docs/PROJECT_CONFIG.md",
                "docs/PROJECT_CONFIG.ru.md",
                "docs/CI_INTEGRATION.md",
                "docs/CI_INTEGRATION.ru.md",
                "docs/AUTOMATION.md",
                "docs/AUTOMATION.ru.md",
                "scripts/setup/quickstart.sh",
                "scripts/setup/install_morph_cache.sh",
            ):
                path = root / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture\n", encoding="utf-8")
                if relative.startswith("scripts/"):
                    path.chmod(0o755)
            (root / "README.md").write_text("orthos check file\n", encoding="utf-8")
            (root / "README.ru.md").write_text("orthos check file\n", encoding="utf-8")

            errors = onboarding_errors(root)

        self.assertTrue(any("cargo install --path . --locked" in error for error in errors))
        self.assertTrue(any("orthos morph-install" in error for error in errors))
        self.assertTrue(any("orthos fix --profile chat" in error for error in errors))

    def test_onboarding_errors_accept_complete_minimal_surface(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for relative in (
                "docs/PROJECT_CONFIG.md",
                "docs/PROJECT_CONFIG.ru.md",
                "docs/CI_INTEGRATION.md",
                "docs/CI_INTEGRATION.ru.md",
                "docs/AUTOMATION.md",
                "docs/AUTOMATION.ru.md",
                "scripts/setup/quickstart.sh",
                "scripts/setup/install_morph_cache.sh",
            ):
                path = root / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture\n", encoding="utf-8")
                if relative.startswith("scripts/"):
                    path.chmod(0o755)
            markers = (
                "cargo install --path . --locked\n"
                "orthos fix --profile chat\n"
                "orthos morph-install\n"
                "integrations/android/BUILD.md\n"
                "integrations/linux/README.md\n"
            )
            (root / "README.md").write_text(
                markers + "docs/CLI_USAGE.md\ndocs/PROJECT_CONFIG.md\n", encoding="utf-8")
            (root / "README.ru.md").write_text(
                markers + "docs/CLI_USAGE.ru.md\ndocs/PROJECT_CONFIG.ru.md\n", encoding="utf-8")

            errors = onboarding_errors(root)

        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()


def test_pytest_discovery_errors_require_target_exclusion(tmp_path: Path) -> None:
    assert any("missing" in issue for issue in pytest_discovery_errors(tmp_path))
    (tmp_path / "pytest.ini").write_text("[pytest]\ntestpaths = tests\n")
    assert pytest_discovery_errors(tmp_path) == [
        "pytest.ini: target must be excluded from recursive test discovery"
    ]
    (tmp_path / "pytest.ini").write_text(
        "[pytest]\ntestpaths = tests\nnorecursedirs = .git .venv target\n"
    )
    assert pytest_discovery_errors(tmp_path) == []


def test_license_metadata_errors_requires_declared_license_file(tmp_path: Path) -> None:
    (tmp_path / "Cargo.toml").write_text(
        '[package]\nname = "x"\nlicense = "AGPL-3.0-or-later"\n'
    )
    assert license_metadata_errors(tmp_path) == [
        "LICENSE: missing for Cargo.toml AGPL-3.0-or-later metadata"
    ]
    (tmp_path / "LICENSE").write_text("GNU AFFERO GENERAL PUBLIC LICENSE\n")
    assert license_metadata_errors(tmp_path) == []
