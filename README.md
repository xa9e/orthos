# Orthos

[Русский](README.ru.md)

**Offline proofreading for Russian, without making your chat sound like a school essay.**

```text
> незнаю но если подумать обстрактно
< не знаю но если подумать абстрактно
```

**Chat mode** fixes «незнаю» and «обстрактно» without making you capitalize the first word or add a final period.

For a nearby-key typo, Orthos can suggest «программа» for «прлграмма». If two words are equally plausible, it offers a choice rather than picking one.

Repeating a letter is not a typo by itself: «дааа» stays «дааа».

Context can change the suggestion: «он пишкт» → «он пишет», while «они пишкт» → «они пишут». This agreement check is offline and uses no neural model.

## What the offline checkers found

| Input | Orthos | LanguageTool 6.6 | Hunspell 1.7.2 |
| --- | --- | --- | --- |
| если подумать **обстрактно** | абстрактно | абстрактно | абстрактно |
| я **незнаю** куда идти | не знаю | не знаю | не знаю |
| **вообщем** всё понятно | в общем | flagged, no «в общем» | flagged, no «в общем» |
| мы **врятли** успеем | вряд ли | flagged, no «вряд ли» | flagged, no «вряд ли» |
| **девочка пришёл** домой | девочка пришла | missed agreement | missed agreement |
| я **попрежнему** жду | по-прежнему | по-прежнему | flagged, no «по-прежнему» |

Exact fixes on this set: Orthos **14/14**, LanguageTool **11/14**, Hunspell **9/14**. This demo is not a general quality ranking.
The exact edit can be any suggestion, not necessarily the first.
[Full results and reproduction](docs/OFFLINE_DEMO.md).

## Try it

```sh
git clone https://github.com/xa9e/orthos.git
cd orthos
cargo install --path . --locked
orthos morph-install

printf '%s' 'незнаю но если подумать обстрактно' | orthos fix --profile chat
```

No account; your text stays on your device. Building requires Rust 1.91+.
Real proofreading requires the full OpenCorpora dictionary. The small lexicon is for tests only.

- **Android:** [system spell checker and APK build](integrations/android/BUILD.md). Chat is the default. Supported text fields can underline errors and offer fixes without changing keyboards. [Publish the dictionary ZIP to GitHub Releases](integrations/android/PUBLISH_DICTIONARY.md).
- **Linux:** [live underlines in Neovim and Helix](integrations/linux/README.md). An optional scratchpad works with Wayland/Sway.
- **Documents and CI:** `orthos check file.md`, `orthos fix file.md` (preview on stdout), [project configuration](docs/PROJECT_CONFIG.md). The CLI's default is unchanged; `strict` checks more.

Orthos does not guess a replacement for every unknown word, and editor fixes are applied only when you choose them.

[CLI reference](docs/CLI_USAGE.md) · [Engine architecture](docs/ARCHITECTURE.md) · [Evaluation](docs/EVALUATION.md) · [AGPL-3.0-or-later](LICENSE)
