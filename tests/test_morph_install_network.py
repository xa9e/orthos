from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path

from tests.test_morph_cache_installer import _assert_installed, _write_mock_release
from tests.test_morph_install_command import ORTHOS, ROOT


def test_morph_install_retries_transient_http_failure(tmp_path: Path) -> None:
    import functools
    import http.server
    import threading

    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release"
    release.mkdir()
    payloads = _write_mock_release(release)

    class FlakyHandler(http.server.SimpleHTTPRequestHandler):
        failed_once = False

        def do_GET(self) -> None:  # noqa: N802 - stdlib callback name
            if self.path.endswith("/SHA256SUMS") and not type(self).failed_once:
                type(self).failed_once = True
                self.send_response(503)
                self.end_headers()
                return
            super().do_GET()

        def log_message(self, *_args: object) -> None:
            pass

    handler = functools.partial(FlakyHandler, directory=str(release))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        dest = tmp_path / "dest"
        env = os.environ.copy()
        env["XDG_CACHE_HOME"] = str(tmp_path / "cache")
        result = subprocess.run(
            [
                str(ORTHOS),
                "morph-install",
                "--base-url",
                f"http://127.0.0.1:{server.server_port}",
                "--dest",
                str(dest),
            ],
            cwd=tmp_path,
            env=env,
            text=True,
            capture_output=True,
            check=True,
        )
    finally:
        server.shutdown()
        thread.join(timeout=5)
        server.server_close()

    _assert_installed(dest, payloads)
    assert "download attempt 1/3 failed" in result.stderr


def test_morph_install_offline_reuses_verified_download_cache(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release"
    release.mkdir()
    payloads = _write_mock_release(release)
    downloads = tmp_path / "downloads"
    first = tmp_path / "first"
    second = tmp_path / "second"
    env = os.environ.copy()
    env["HOME"] = str(tmp_path / "home")

    subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--base-url",
            release.as_uri(),
            "--download-cache",
            str(downloads),
            "--dest",
            str(first),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )
    shutil.rmtree(release)

    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--offline",
            "--download-cache",
            str(downloads),
            "--dest",
            str(second),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    _assert_installed(second, payloads)
    assert result.stderr.count("using verified cached") == 3
    assert "downloading" not in result.stderr


def test_morph_install_offline_fails_closed_when_download_cache_is_incomplete(
    tmp_path: Path,
) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    downloads = tmp_path / "downloads"
    downloads.mkdir()
    (downloads / "SHA256SUMS").write_text(
        "0" * 64 + "  opencorpora.rlm2.bincache.zst\n"
    )
    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--offline",
            "--download-cache",
            str(downloads),
            "--dest",
            str(tmp_path / "dest"),
        ],
        cwd=tmp_path,
        text=True,
        capture_output=True,
    )
    assert result.returncode != 0
    assert "verified cached asset" in result.stderr
