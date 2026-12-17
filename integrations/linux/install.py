#!/usr/bin/env python3
"""Установка Orthos без sudo. Сеть используется только с --install-dictionary."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


SOURCE = Path(__file__).resolve().parent
DATA = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
APP = DATA / "orthos/proofreader"
PLUGIN = DATA / "nvim/site/pack/orthos/start/orthos/plugin/orthos.lua"
FILES = ("orthos", "orthos-lsp.py", "orthos.lua", "orthos-note", "note.lua", "install.py", "README.md")
EXECUTABLES = {"orthos", "orthos-lsp.py", "orthos-note", "install.py"}
RECEIPT = ".installed.json"
REQUIRE = ("--require-production", "--require-indexes")
DOWNLOAD = "OpenCorpora: загрузка около 90 МиБ, после установки около 1 ГиБ на диске"


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def check_owned_files():
    """Never replace unrelated files or delete user modifications."""
    if APP.is_symlink():
        raise SystemExit(f"Отказ: каталог установки является ссылкой: {APP}")
    if not APP.exists():
        return
    receipt = APP / RECEIPT
    if not receipt.is_file() or receipt.is_symlink():
        raise SystemExit(f"Здесь уже есть другая папка без метки Orthos: {APP}")
    hashes = json.loads(receipt.read_text(encoding="utf-8"))
    if not isinstance(hashes, dict) or set(hashes) != set(FILES):
        raise SystemExit(f"Неизвестная версия установщика: {receipt}")
    for name in FILES:
        path = APP / name
        if path.is_symlink() or (path.exists() and (not path.is_file() or digest(path) != hashes[name])):
            raise SystemExit(f"Файл изменился, не буду его трогать: {path}")


def uninstall(dry_run, linked):
    if linked:
        print("Убрать пакет Neovim:", PLUGIN)
        if not dry_run:
            PLUGIN.unlink()
            for directory in PLUGIN.parents:
                if directory.name == "pack" or any(directory.iterdir()):
                    break
                directory.rmdir()
    if APP.exists():
        print("Убрать файлы Orthos:", APP)
        if not dry_run:
            for name in (*FILES, RECEIPT):
                (APP / name).unlink(missing_ok=True)
            if not any(APP.iterdir()):
                APP.rmdir()
    elif not linked:
        print("Интеграция не установлена.")


def dictionary_state(folder):
    # Test the detached copy, not the binary in a checkout: discovery is
    # relative to the executable and its dictionary won't be copied with it.
    run = subprocess.run(
        [str(folder / "orthos"), "morph-status", "--format", "json", *REQUIRE],
        encoding="utf-8", cwd=folder, capture_output=True, timeout=30,
    )
    try:
        report = json.loads(run.stdout)
        path = Path(report["path"])
        production, indexes, full = report["production_ready"], report["indexes_ready"], report["full_opencorpora"]
        if not all(isinstance(flag, bool) for flag in (production, indexes, full)):
            raise ValueError("Invalid dictionary status")
    except (ValueError, TypeError, KeyError):
        raise SystemExit("Обновите Orthos: нужен morph-status с полем full_opencorpora и профиль chat.") from None
    if not path.is_absolute():
        raise SystemExit("Задайте абсолютный путь в ORTHOS_MORPH_CACHE или ORTHOS_HOME.")
    if full and production and indexes and not run.returncode:
        print("Полный словарь и индексы:", path)
        return "ready"
    if full or run.returncode not in (0, 1):
        raise SystemExit("Не удалось проверить словарь Orthos: " + run.stderr.strip())
    # morph-install writes the per-user cache, not an explicit override.
    if path != DATA / "orthos/lexicon/opencorpora.bincache" and (
        os.getenv("ORTHOS_MORPH_CACHE") or os.getenv("ORTHOS_HOME") or path.exists()
    ):
        raise SystemExit(
            f"Нет полного словаря OpenCorpora с индексами .idx и .lidx: {path}\n"
            "Проверьте ORTHOS_MORPH_CACHE и ORTHOS_HOME. Чтобы установить словарь "
            "пользователя, снимите переопределения и повторите с --install-dictionary."
        )
    return "partial" if production and indexes else "missing"


def ensure_dictionary(folder, allow_download):
    state = dictionary_state(folder)
    if state == "ready":
        return
    if not allow_download:
        raise SystemExit(
            "Нужен полный словарь OpenCorpora с индексами .idx и .lidx. "
            "Повторите установку с --install-dictionary или выполните «orthos morph-install».\n" + DOWNLOAD
        )
    print(DOWNLOAD, flush=True)
    command = [str(folder / "orthos"), "morph-install"]
    if state == "partial":
        # A leftover release marker can make the native installer skip a tiny indexed cache.
        command.append("--force")
    result = subprocess.run(command, cwd=folder)
    if result.returncode or dictionary_state(folder) != "ready":
        raise SystemExit("Словарь OpenCorpora не готов. Установка интеграции отменена.")


def smoke_test(folder):
    # Exercise the actual stream used by the editor before changing any installation.
    run = subprocess.run(
        [str(folder / "orthos"), "check-jsonl", "--no-config", "--profile", "chat", *REQUIRE],
        input=json.dumps({"version": 1, "id": 1, "text": "я незнаю"}) + "\n",
        encoding="utf-8", cwd=folder, capture_output=True, timeout=30,
    )
    if run.returncode:
        raise SystemExit("Не удалось запустить профиль chat. Обновите бинарник Orthos:\n" + run.stderr.strip())
    result = json.loads(run.stdout)
    if [i.get("replacement") for i in result.get("issues", [])] != ["не знаю"]:
        raise SystemExit("Профиль chat не прошёл проверку «я незнаю»; установка отменена.")
    if run.stderr:
        print(run.stderr.strip(), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--binary", type=Path, help="готовый бинарник orthos")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--neovim", action="store_true", help="подключить автопроверку в Neovim 0.11+")
    mode.add_argument("--uninstall", action="store_true", help="удалить установленные файлы и ссылку Neovim")
    parser.add_argument("--install-dictionary", action="store_true", help="если словарь не готов, " + DOWNLOAD)
    parser.add_argument("--dry-run", action="store_true", help="только показать план")
    args = parser.parse_args()
    if args.install_dictionary and args.uninstall:
        parser.error("--install-dictionary несовместим с --uninstall.")
    if sys.version_info < (3, 9):
        parser.error("Нужен Python 3.9+.")
    if not DATA.is_absolute():
        parser.error("XDG_DATA_HOME должен быть абсолютным путём.")
    check_owned_files()
    linked = PLUGIN.is_symlink() and PLUGIN.readlink() == APP / "orthos.lua"
    if args.uninstall:
        uninstall(args.dry_run, linked)
        return

    binary = args.binary or SOURCE / "orthos"
    if not args.binary and not binary.is_file():
        binary = SOURCE / "../../target/release/orthos"
    print("Движок:", binary.resolve())
    print("Установка:", APP)
    if args.neovim:
        print("Пакет Neovim:", PLUGIN)
        if not linked and (PLUGIN.exists() or PLUGIN.is_symlink()):
            parser.error(f"Не буду заменять существующий файл: {PLUGIN}")
    if args.dry_run:
        print("Проверить полный словарь OpenCorpora и оба индекса.")
        if args.install_dictionary:
            print("Если необходимо,", DOWNLOAD)
        return
    if not binary.is_file():
        parser.error("Нет orthos. Соберите cargo build --release --locked или укажите --binary ПУТЬ.")
    APP.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=APP.parent) as stage:
        folder = Path(stage)
        hashes = {}
        for name in FILES:
            copy = folder / name
            shutil.copyfile(binary if name == "orthos" else SOURCE / name, copy)
            copy.chmod(0o755 if name in EXECUTABLES else 0o644)
            hashes[name] = digest(copy)
        (folder / RECEIPT).write_text(json.dumps(hashes), encoding="utf-8")
        ensure_dictionary(folder, args.install_dictionary)
        smoke_test(folder)
        APP.mkdir(mode=0o700, exist_ok=True)
        for name in (*FILES, RECEIPT):
            (folder / name).replace(APP / name)
    if args.neovim and not linked:
        PLUGIN.parent.mkdir(parents=True, exist_ok=True)
        PLUGIN.symlink_to(APP / "orthos.lua")
    if args.neovim or linked:
        print("Перезапустите Neovim и наберите «я незнаю» в .txt или .md. Для замены: Esc, курсор на ошибку, gra.")
    print("Команда LSP:", APP / "orthos-lsp.py")
    print("Окно для ввода текста:", APP / "orthos-note")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(f"Установка Orthos: {error}") from None
