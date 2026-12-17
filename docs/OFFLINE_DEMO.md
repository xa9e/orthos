# Offline Russian proofreading demo / Офлайн-проверка русского

A small, hand-written demonstration of proofreading chat text, not an independent
accuracy benchmark. Each case is run separately with a fixed local tool and dictionary.
The set includes cases chosen to demonstrate Orthos. The six controls are intentional
informal writing: capitalizing the first word or flagging a colloquial word may be
entirely appropriate in a document profile.

Небольшая ручная подборка с примерами для демонстрации Orthos, а не независимый
рейтинг. У каждой фразы с ошибкой
заранее указан один целевой фрагмент и ожидаемая замена. Шесть контрольных
сообщений считаются нормальной неформальной перепиской, но в документе
к ним могут быть уместные замечания.

## Tools / Инструменты

- Orthos: `--profile chat --no-config`, full OpenCorpora morphology, `--require-production --require-indexes`. Install it once with `orthos morph-install`.
- [LanguageTool 6.6 standalone](https://languagetool.org/download/LanguageTool-6.6.zip):
  local CLI, default Russian rules, no server, premium rules, remote rules or external models.
  Archive SHA-256: `53600506b399bb5ffe1e4c8dec794fd378212f14aaf38ccef9b6f89314d11631`.
- [Hunspell 1.7.2 from Debian trixie](https://packages.debian.org/trixie/hunspell)
  with the [Russian dictionary 25.2.3-1](https://packages.debian.org/trixie/hunspell-ru)
  (`ru_RU`), pipe mode and the dictionary defaults. Hunspell is a spelling checker,
  not a grammar checker.

**Exact** means that applying any one returned suggestion to its original range
produces the expected whole message, ignoring letter case. An unrelated warning,
such as a capitalization notice elsewhere in the sentence, does not count.
**Flagged only** means the target was marked without the required substitution.
**Missed** means no relevant diagnosis on the target. For clean controls we count all
diagnostics, including capitalization and other style differences. These cases do not
measure error coverage, deployment quality, or performance on other inputs.

## Result / Результат

| Tool | Exact edit (14) | Flagged only | Missed | Quiet controls (6) |
| --- | ---: | ---: | ---: | ---: |
| Orthos Chat | 14 | 0 | 0 | 6 |
| LanguageTool 6.6 | 11 | 2 | 1 | 0 |
| Hunspell 1.7.2 | 9 | 3 | 2 | 4 |

LanguageTool reported capitalization on all six controls; that reflects its
document defaults and is not scored as a missed spelling correction.
Hunspell marked two controls (the informal «щас» and the lowercase proper name
«айгуль»). No tool was forced to propose an edit for these controls.

## Reproduce / Повторить

Build Orthos, install its full dictionary, install Hunspell and its Russian dictionary or unpack the pinned
Debian packages, and extract the standalone LanguageTool ZIP. On these examples
none of the three tools needs a network connection at runtime.

```sh
cargo build --release --locked --bin orthos
./target/release/orthos morph-install
python3 scripts/eval/offline_ru_demo.py \
  --orthos ./target/release/orthos \
  --languagetool-jar /path/to/LanguageTool-6.6/languagetool-commandline.jar \
  --hunspell-dict /usr/share/hunspell/ru_RU > offline-ru-results.json
```

[Cases with target edits](../testdata/fixtures/demo/offline-ru.jsonl) ·
[Run script](../scripts/eval/offline_ru_demo.py) ·
[Versioned summary](data/offline-ru-results.tsv)

### Optional offline baseline: ruspell

The optional `scripts/eval/offline_ru_ruspell.py` adapter uses
[ruspell 0.5.6](https://pypi.org/project/ruspell/0.5.6/) in a separate Python
environment, with keyboard-layout correction off. It is not a runtime
dependency of Orthos. Input is JSONL with `id`, `text`, and `corrected`
(string, identical to `text` for controls), and optionally `group`.

On the separate 28 constructed «не + verb» probes from the research report,
safe and default returned the same exact whole-message counts: 4/12 simple
word-boundary errors, 0/8 combined boundary/soft-sign errors, 0/8 changes to
clean controls. Do not combine these numbers with the older demo table:
they are exact emitted texts on a different slice, not ranks of suggested
alternatives or a general evaluation of either tool.

```sh
python3 -m venv /tmp/orthos-ruspell-eval
/tmp/orthos-ruspell-eval/bin/pip install 'ruspell==0.5.6'
/tmp/orthos-ruspell-eval/bin/python scripts/eval/offline_ru_ruspell.py \
  /path/to/Orthos-ne-comparators-28.jsonl --profile safe
```
