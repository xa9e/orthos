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

    def test_incompatible_engine_rejected_before_installation(self):
        # A legacy binary does suggest «не знаю», but also capitalizes and adds a period.
        self.tool("legacy", """echo '{"issues":[{"replacement":"Я"},{"replacement":"не знаю"},{"replacement":"."}]}'""")
        output = self.install("--neovim", "--binary", self.path / "legacy", succeeds=False)
        self.assertIn("chat", output)
        self.assertFalse(self.app.exists())
        self.assertFalse(self.plugin.is_symlink())

    def test_note_profile_is_explicit_and_validated_before_starting_neovim(self):
        self.tool("nvim", """printf '%s:%s' "$ORTHOS_NOTE_PROFILE" "$ORTHOS_READ_CLIPBOARD" """)
        launcher = SOURCE / "orthos-note"
        self.assertEqual(self.command(launcher, "--profile", "default", "--clipboard"), "default:yes")
        self.assertEqual(self.command(launcher, "--profile", "strict"), "strict:no")
        self.assertEqual(self.command(launcher, "--clipboard", "--profile", "chat"), "chat:yes")
        for args in (("--profile",), ("--profile", "typo"), ("--profile", "strict", "--profile", "chat")):
            self.assertIn("Usage:", self.command(launcher, *args, succeeds=False))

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
    def test_document_profile_can_be_restored_for_neovim_and_notes(self):
        self.install("--neovim")
        check = self.path / "check.lua"
        check.write_text("""
local seen = {}
local ok = vim.wait(9000, function()
  for _, d in ipairs(vim.diagnostic.get(0)) do seen[d.code] = true end
  return seen["ru.orthography.sentence_initial_capital"] and seen["ru.punctuation.sentence_terminal"]
end)
if ok then print("ORTHOS_DOCUMENT_OK") end
vim.cmd("qa!")
""")
        self.env["CHECK"] = str(check)
        (self.path / "документ.md").write_text("я знаю")
        result = self.command("nvim", "--headless", "-n", "-i", "NONE",
                              "--cmd", 'let g:orthos_profile="default"', "документ.md",
                              "-c", "lua dofile(vim.env.CHECK)")
        self.assertIn("ORTHOS_DOCUMENT_OK", result)
        self.env["REAL_NVIM"] = shutil.which("nvim")
        self.tool("nvim", """exec "$REAL_NVIM" --headless "$@" -c 'lua dofile(vim.env.CHECK)'""")
        self.tool("wl-paste", """printf 'я знаю'""")
        result = self.command(self.app / "orthos-note", "--clipboard", "--profile", "strict")
        self.assertIn("ORTHOS_DOCUMENT_OK", result)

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
printf '🚀 я незнаю\\nСтрока с пробелами  \\n'""")
        self.tool("wl-copy", """[ "$*" = "--type text/plain;charset=utf-8" ]
cat > "$CLIP_OUT" """)
        output = self.command(self.app / "orthos-note", "--clipboard")
        self.assertIn("ORTHOS_LIVE_OK", output)
        self.assertEqual((self.path / "out").read_bytes(), "🚀 я не знаю\nСтрока с пробелами  \n".encode())


if __name__ == "__main__":
    unittest.main()
