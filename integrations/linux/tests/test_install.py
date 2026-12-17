"""Isolated Linux install + real Neovim/Orthos tests (clipboard tools are fakes)."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


SOURCE = Path(__file__).resolve().parents[1]
BINARY = Path(os.getenv("ORTHOS_BIN", SOURCE / "../../target/release/orthos")).resolve()


class Install(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="orthos тест ")
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        self.bundle = self.path / "archive"
        self.data = self.path / "share"
        self.app = self.data / "orthos/proofreader"
        self.plugin = self.data / "nvim/site/pack/orthos/start/orthos/plugin/orthos.lua"
        self.bundle.mkdir()
        for source in SOURCE.iterdir():
            if source.is_file():
                shutil.copyfile(source, self.bundle / source.name)
        if BINARY.is_file():
            (self.bundle / "orthos").symlink_to(BINARY)
        self.env = {
            "HOME": str(self.path), "XDG_DATA_HOME": str(self.data),
            "PATH": str(self.path) + os.pathsep + os.environ["PATH"],
            "LANG": "C.UTF-8", "NVIM_TEST": str(SOURCE / "tests/nvim_live.lua"),
            "CLIP_OUT": str(self.path / "out"),
        }
        if "ORTHOS_MORPH_CACHE" in os.environ:
            self.env["ORTHOS_MORPH_CACHE"] = os.environ["ORTHOS_MORPH_CACHE"]

    def command(self, *args, succeeds=True):
        result = subprocess.run(args, env=self.env, cwd=self.path, timeout=25,
                                encoding="utf-8", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(result.returncode == 0, succeeds, result.stdout)
        return result.stdout

    def install(self, *args, succeeds=True):
        return self.command(sys.executable, self.bundle / "install.py", *args, succeeds=succeeds)

    def test_dry_run_and_existing_plugin(self):
        self.install("--neovim", "--dry-run")
        self.assertFalse(self.data.exists())
        self.plugin.parent.mkdir(parents=True)
        self.plugin.write_text("-- personal")
        self.install("--neovim", succeeds=False)
        self.assertEqual(self.plugin.read_text(), "-- personal")
        self.assertFalse(self.app.exists())

    @unittest.skipUnless(BINARY.is_file(), "build orthos or set ORTHOS_BIN")
    def test_ownership(self):
        self.install()
        self.assertFalse(self.plugin.exists())
        self.install("--neovim")
        self.assertTrue(self.plugin.is_symlink())
        self.install("--uninstall", "--dry-run")
        script = self.app / "note.lua"
        original = script.read_bytes()
        script.write_text("-- personal")
        self.install("--uninstall", succeeds=False)
        self.install("--neovim", succeeds=False)
        self.assertTrue(self.plugin.exists())
        self.assertEqual(script.read_text(), "-- personal")
        script.write_bytes(original)
        foreign = self.app / "private.txt"
        foreign.write_text("user text")
        self.command(sys.executable, self.app / "install.py", "--uninstall")
        self.assertFalse(self.plugin.is_symlink())
        self.assertEqual(list(self.app.iterdir()), [foreign])

    def tool(self, name, source):
        script = self.path / name
        script.write_text("#!/bin/sh\nset -eu\n" + source)
        script.chmod(0o755)

    @unittest.skipUnless(BINARY.is_file() and shutil.which("nvim"), "needs real Orthos + Neovim")
    def test_underlines_before_insert_leave_and_explicit_repair(self):
        self.install("--neovim")
        output = self.command("nvim", "--headless", "-n", "-i", "NONE", "новая заметка.txt",
                              "-c", "lua dofile(vim.env.NVIM_TEST)")
        self.assertIn("ORTHOS_LIVE_OK", output)
        self.assertFalse((self.path / "новая заметка.txt").exists())

        # Exercise the shipped shell launcher in a clean Neovim. No real clipboard access.
        self.env["REAL_NVIM"] = shutil.which("nvim")
        self.tool("nvim", """exec "$REAL_NVIM" --headless "$@" -c 'lua dofile(vim.env.NVIM_TEST)'""")
        self.tool("wl-paste", """[ "$*" = "--no-newline --type text" ]
printf '🚀 Я незнаю.\\nСтрока с пробелами  \\n'""")
        self.tool("wl-copy", """[ "$*" = "--type text/plain;charset=utf-8" ]
cat > "$CLIP_OUT" """)
        output = self.command(self.app / "orthos-note", "--clipboard")
        self.assertIn("ORTHOS_LIVE_OK", output)
        self.assertEqual((self.path / "out").read_bytes(), "🚀 Я не знаю.\nСтрока с пробелами  \n".encode())


if __name__ == "__main__":
    unittest.main()
