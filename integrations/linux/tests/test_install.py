"""Isolated Linux install + real Neovim/Orthos tests (clipboard tools are fakes)."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


SOURCE = Path(__file__).resolve().parents[1]
BINARY = Path(os.getenv("ORTHOS_BIN") or os.getenv("ORTHOS_LSP_BINARY") or SOURCE / "../../target/release/orthos").resolve()
CACHE = os.getenv("ORTHOS_TEST_PRODUCTION_CACHE") or os.getenv("ORTHOS_LSP_LEXICON") or os.getenv("ORTHOS_MORPH_CACHE")
LIVE = BINARY.is_file() and CACHE and shutil.which("nvim")

# Instrument the installer without ever downloading a dictionary.
ENGINE = r"""
echo "$1" >> "$HOME/calls"
if [ "$1" = morph-install ]; then
  [ ! -f "$HOME/offline" ] || exit 1
  if [ -f "$HOME/partial" ]; then
    [ "$*" = "morph-install --force" ] || exit 32
    touch "$HOME/forced"
  else
    [ "$#" = 1 ] || exit 33
  fi
  [ -f "$HOME/broken" ] || touch "$HOME/ready"
  exit 0
fi
case "$*" in *"--require-production --require-indexes"*) ;; *) exit 31 ;; esac
if [ "$1" = morph-status ]; then
  ready=false
  if [ -f "$HOME/ready" ]; then ready=true; fi
  full=$ready
  if [ -f "$HOME/partial" ] && [ ! -f "$HOME/forced" ]; then full=false; fi
  printf '{"path":"%s","production_ready":%s,"indexes_ready":%s,"full_opencorpora":%s}\n' \
    "$XDG_DATA_HOME/orthos/lexicon/opencorpora.bincache" "$ready" "$ready" "$full"
  [ "$ready" = true ]
  exit
fi
[ "$*" = "check-jsonl --no-config --profile chat --require-production --require-indexes" ]
if [ -f "$HOME/legacy" ]; then
  echo '{"version":1,"id":1,"issues":[{"replacement":"Я"},{"replacement":"не знаю"},{"replacement":"."}]}'
else
  echo '{"version":1,"id":1,"issues":[{"replacement":"не знаю"}]}'
fi
"""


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
            "ORTHOS_MORPH_CACHE_BASE_URL": self.path.as_uri() + "/no-network",
        }
        if CACHE:
            self.env["ORTHOS_MORPH_CACHE"] = str(Path(CACHE).resolve())
        self.tool("fake", ENGINE)
        self.fake = ("--binary", self.path / "fake")

    def command(self, *args, succeeds=True, timeout=25):
        result = subprocess.run(args, env=self.env, cwd=self.path, timeout=timeout,
                                encoding="utf-8", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(result.returncode == 0, succeeds, result.stdout)
        return result.stdout

    def install(self, *args, succeeds=True):
        return self.command(sys.executable, self.bundle / "install.py", *args, succeeds=succeeds)

    def test_dry_run_and_existing_plugin(self):
        plan = self.install("--neovim", "--dry-run", "--install-dictionary", *self.fake)
        self.assertIn("OpenCorpora", plan)
        self.assertIn("ГиБ", plan)
        self.assertFalse(self.data.exists())
        self.plugin.parent.mkdir(parents=True)
        self.plugin.write_text("-- personal")
        self.install("--neovim", "--install-dictionary", *self.fake, succeeds=False)
        self.assertFalse((self.path / "calls").exists())
        self.assertEqual(self.plugin.read_text(), "-- personal")
        self.assertFalse(self.app.exists())

    def test_requires_consent_and_rechecks_before_installation(self):
        calls = self.path / "calls"
        self.install("--install", *self.fake, succeeds=False)
        self.assertFalse(calls.exists(), "an abbreviated flag must not authorize a download")
        error = self.install("--neovim", *self.fake, succeeds=False)
        self.assertIn("--install-dictionary", error)
        self.assertIn("orthos morph-install", error)
        self.assertEqual(calls.read_text().splitlines(), ["morph-status"])
        self.assertFalse(self.app.exists())
        self.assertFalse(self.plugin.is_symlink())
        self.install("--install-dictionary", *self.fake)
        self.assertEqual(calls.read_text().splitlines()[1:], [
            "morph-status", "morph-install", "morph-status", "check-jsonl",
        ])
        self.install("--install-dictionary", "--neovim", *self.fake)
        self.assertEqual(calls.read_text().splitlines()[5:], ["morph-status", "check-jsonl"])
        self.assertTrue(self.plugin.is_symlink())
        self.install("--install-dictionary", "--uninstall", succeeds=False)
        self.assertTrue(self.plugin.is_symlink())

    def test_failed_download_or_still_missing_indexes_preserves_previous_install(self):
        (self.path / "ready").touch()
        self.install("--neovim", *self.fake)
        receipt = self.app / ".installed.json"
        before = receipt.read_bytes()
        (self.bundle / "README.md").write_text("updated")
        (self.path / "ready").unlink()
        for simulated_error in ["offline", "broken"]:
            marker = self.path / simulated_error
            marker.touch()
            self.install("--install-dictionary", *self.fake, succeeds=False)
            self.assertEqual(receipt.read_bytes(), before)
            self.assertTrue(self.plugin.is_symlink())
            marker.unlink()
        self.install("--uninstall")
        self.assertFalse(self.app.exists())

    def test_indexed_but_partial_dictionary_is_not_a_production_install(self):
        (self.path / "ready").touch()
        (self.path / "partial").touch()
        self.assertIn("OpenCorpora", self.install("--neovim", *self.fake, succeeds=False))
        self.assertFalse(self.plugin.is_symlink())
        self.assertFalse(self.app.exists())
        self.install("--install-dictionary", "--neovim", *self.fake)
        self.assertTrue((self.path / "forced").exists())
        self.assertTrue(self.plugin.is_symlink())

    @unittest.skipUnless(BINARY.is_file(), "build orthos or set ORTHOS_BIN")
    def test_real_missing_and_explicit_demo_never_enable_plugin(self):
        self.env.pop("ORTHOS_MORPH_CACHE", None)
        self.assertIn("morph-install", self.install("--neovim", succeeds=False))
        self.env["ORTHOS_MORPH_CACHE"] = str(SOURCE.parents[1] / "data/lexicon/demo_morph.tsv")
        self.assertIn("ORTHOS_MORPH_CACHE", self.install("--neovim", "--install-dictionary", succeeds=False))
        compiled = self.path / "opencorpora.bincache"
        self.command(BINARY, "compile-lexicon", "--input", self.env["ORTHOS_MORPH_CACHE"],
                     "--output", compiled, "--with-indexes")
        self.env["ORTHOS_MORPH_CACHE"] = str(compiled)
        self.assertIn("ORTHOS_MORPH_CACHE", self.install("--neovim", "--install-dictionary", succeeds=False))
        self.assertFalse(self.plugin.is_symlink())
        self.assertFalse(self.app.exists())
        self.assertFalse((self.data / "orthos/lexicon").exists())

    @unittest.skipUnless(BINARY.is_file() and CACHE, "set ORTHOS_BIN and ORTHOS_TEST_PRODUCTION_CACHE")
    def test_real_user_dictionary_is_reused_and_both_indexes_are_required(self):
        source = self.env.pop("ORTHOS_MORPH_CACHE")
        cache = self.data / "orthos/lexicon/opencorpora.bincache"
        cache.parent.mkdir(parents=True)
        cache.symlink_to(source)
        Path(str(cache) + ".idx").symlink_to(source + ".idx")
        self.assertIn(".lidx", self.install(succeeds=False))
        Path(str(cache) + ".lidx").symlink_to(source + ".lidx")
        self.assertIn(str(cache), self.install("--install-dictionary", "--neovim"))
        self.assertTrue(self.plugin.is_symlink())
        self.install("--uninstall")
        self.assertEqual(cache.readlink(), Path(source))

    @unittest.skipUnless(BINARY.is_file() and os.getenv("ORTHOS_TEST_MORPH_RELEASE_DIR"),
                         "set ORTHOS_TEST_MORPH_RELEASE_DIR to a local release mirror (needs ~1.2 GiB)")
    def test_first_install_from_real_release_then_reinstall_with_mirror_offline(self):
        self.env.pop("ORTHOS_MORPH_CACHE", None)
        mirror = Path(os.environ["ORTHOS_TEST_MORPH_RELEASE_DIR"]).resolve(strict=True)
        self.env["ORTHOS_MORPH_CACHE_BASE_URL"] = mirror.as_uri()
        self.command(sys.executable, self.bundle / "install.py", "--install-dictionary", timeout=180)
        self.command(self.app / "orthos", "morph-status", "--require-production", "--require-indexes")
        self.env["ORTHOS_MORPH_CACHE_BASE_URL"] = self.path.as_uri() + "/no-mirror"
        self.install("--install-dictionary", "--neovim")
        self.assertTrue(self.plugin.is_symlink())
        self.install("--uninstall")
        self.assertTrue((self.data / "orthos/lexicon/opencorpora.bincache").is_file())

    @unittest.skipUnless(LIVE, "needs real Orthos + OpenCorpora + Neovim")
    def test_neovim_reports_dictionary_loss_instead_of_demo_results(self):
        self.install("--neovim")
        self.env["ORTHOS_MORPH_CACHE"] = str(self.path / "missing.bincache")
        check = self.path / "availability.lua"
        check.write_text("""
local warned = vim.wait(9000, function()
  local log = vim.api.nvim_exec2("messages", {output = true}).output
  return log:find("OpenCorpora", 1, true) and log:find("morph-install", 1, true)
end)
if warned and #vim.diagnostic.get(0) == 0 then print("ORTHOS_UNAVAILABLE_OK") end
vim.cmd("qa!")
""")
        self.env["CHECK"] = str(check)
        (self.path / "проверка.txt").write_text("я незнаю")
        result = self.command("nvim", "--headless", "-n", "-i", "NONE", "проверка.txt",
                              "-c", "lua dofile(vim.env.CHECK)")
        self.assertIn("ORTHOS_UNAVAILABLE_OK", result)

    def test_incompatible_engine_rejected_before_installation(self):
        # A legacy binary does suggest «не знаю», but also capitalizes and adds a period.
        (self.path / "legacy").touch()
        (self.path / "ready").touch()
        output = self.install("--neovim", *self.fake, succeeds=False)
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

    def test_ownership(self):
        (self.path / "ready").touch()
        self.install(*self.fake)
        self.assertFalse(self.plugin.exists())
        self.install("--neovim", *self.fake)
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

    @unittest.skipUnless(LIVE, "needs real Orthos + OpenCorpora + Neovim")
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

    @unittest.skipUnless(LIVE, "needs real Orthos + OpenCorpora + Neovim")
    def test_neovim_underlines_only_the_target_and_offers_one_contextual_form(self):
        self.install("--neovim")
        for phrase, wrong, suggestion in [
            ("🙂 он пишкт", "пишкт", "пишет"),
            ("🙂 они пишкт", "пишкт", "пишут"),
            ("🙂 надо учится", "учится", "учиться"),
            ("Он снова учиться", "учиться", "учится"),
            ("🙂 Редактор открыл новую статью, который мы вчера подготовили для журнала.", "который", "которую"),
            ("🙂 Я хочу, что бы ты пришёл.", "что бы", "чтобы"),
            ("что бы успеть на поезд, выходи заранее", "что бы", "чтобы"),
            ("Чтобы ты ни выбрал, я тебя поддержу.", "Чтобы", "Что бы"),
        ]:
            with self.subTest(phrase=phrase):
                self.env.update(ORTHOS_TEST_BEFORE=phrase, ORTHOS_TEST_WRONG=wrong,
                                ORTHOS_TEST_SUGGESTION=suggestion)
                output = self.command("nvim", "--headless", "-n", "-i", "NONE", "чат.txt",
                                      "-c", "lua dofile(vim.env.NVIM_TEST)")
                self.assertIn("ORTHOS_LIVE_OK", output)
                self.assertFalse((self.path / "чат.txt").exists())

    @unittest.skipUnless(LIVE, "needs real Orthos + OpenCorpora + Neovim")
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
