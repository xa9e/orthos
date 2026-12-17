# Release gates для benchmark

**Русский** | [English](EVALUATION_GATES.md)

`benchmark_jsonl.py` умеет превращать evaluation run в fail-closed CI gate и
при этом всегда сохраняет полный JSON report. Thresholds задаются явно: один
универсальный quality score для разных corpora и domains Orthos не выдумывает.

## Thresholds

Gate может сочетать:

- `--gate-min-examples N` — минимум evaluated records;
- `--gate-min-dirty-examples N` — минимум dirty source records для recall;
- `--gate-min-recall-proxy P` — нижняя граница source recall proxy;
- `--gate-min-precision-proxy P` — нижняя граница precision proxy;
- `--gate-min-f0-5-proxy P` — нижняя граница F0.5 proxy;
- `--gate-max-fp-diagnostics-per-1000-target-tokens N` — потолок diagnostics на corrected targets на 1 000 target tokens;
- `--gate-max-fp-target-sentence-rate P` — потолок доли corrected target records хотя бы с одной diagnostic.

Probability thresholds принимают `[0, 1]`, остальные ceilings — неотрицательные
числа. Если запрошенная метрика для dataset не определена, gate падает, а не
пропускает проверку. Например, clean-only corpus не имеет recall proxy, поэтому
для него recall threshold задавать нельзя.

`--enforce-exact-expectations` входит в тот же gate: каждая запись должна иметь
`metadata.expected_rule_ids`, source rule ids должны совпасть точно, а corrected
targets — остаться тихими.

Для частичной разметки задайте `--enforce-partial-rule-contract`. Проверяются
только явные требования в `expectations`: `input_must_trigger`,
`input_must_not_trigger` и `correction_silent_rules`. Другие правила и строки
без разметки на эту проверку не влияют. Код выхода 2 означает, что хотя бы одно
требование нарушено или в проверенной выборке вовсе нет требований.
Все нарушения перечислены в `partial_rule_contract.failures` в JSON-отчёте.
Без этого флага нарушения сами по себе не прерывают сборку.

## CI example

Approved corpus-specific thresholds храните в CI/release configuration; shell
может сразу сделать отсутствие значения ошибкой:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/release/orthos \
  --rules rules \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --profile strict \
  --mode isolated-batch \
  --batch-size 5000 \
  --gate-min-examples "${ORTHOS_GATE_MIN_EXAMPLES:?}" \
  --gate-min-dirty-examples "${ORTHOS_GATE_MIN_DIRTY_EXAMPLES:?}" \
  --gate-min-recall-proxy "${ORTHOS_GATE_MIN_RECALL:?}" \
  --gate-min-precision-proxy "${ORTHOS_GATE_MIN_PRECISION:?}" \
  --gate-min-f0-5-proxy "${ORTHOS_GATE_MIN_F05:?}" \
  --gate-max-fp-diagnostics-per-1000-target-tokens "${ORTHOS_GATE_MAX_FP_PER_1K:?}" \
  --gate-max-fp-target-sentence-rate "${ORTHOS_GATE_MAX_FP_SENTENCE_RATE:?}" \
  --output reports/eval/release-gate.json
```

Не прошедший threshold возвращает exit status `2` уже после записи report.
Runtime/checker failure остаётся execution error, а не quality-gate failure.
JSON object `gate` содержит enabled/pass state, comparator, actual value,
threshold и actionable failures для каждой проверки.

## Versioned gate config

`--gate-config PATH` позволяет version-control thresholds вместе с corpus.
Schema version 1 принимает threshold fields, а также `dataset_sha256`,
`expected_profile`, `expected_mode`, `expected_isolated_protocol`, `enforce_exact_expectations`, `enforce_partial_rule_contract`,
`exact_domains` и `exact_rules`. Dataset, profile, mode и transport именно проверяются, а не молча меняют
runtime. Явный CLI threshold перекрывает соответствующий aggregate threshold.
`exact_domains` отдельно фиксирует minimum expected rule occurrences, precision,
recall и F0.5 для каждого rule-domain exact expectations. `exact_rules` принимает
те же thresholds для отдельных rule id, чтобы регрессия одного правила не
маскировалась агрегатом домена.

Curated technical contract репозитория зафиксирован в
`testdata/fixtures/eval/technical_practical.release-gate.json`: hash dataset,
sample floors 319/178, exact expectations, strict profile, `isolated-batch`,
`isolated-batch` + `jsonl`, aggregate precision/recall/F0.5 proxies 1.0, domain-specific exact floors для grammar/orthography/punctuation и нулевые corrected-target FP ceilings.

```bash
python scripts/eval/benchmark_jsonl.py   --input testdata/fixtures/eval/technical_practical.jsonl   --checker-bin target/release/orthos   --rules rules   --morph-lexicon data/lexicon/opencorpora.bincache   --profile strict   --mode isolated-batch   --gate-config testdata/fixtures/eval/technical_practical.release-gate.json   --output reports/eval/technical-practical-release-gate.json
```

Unknown config keys, unsupported schema versions, invalid thresholds, dataset
hash drift, profile/mode drift и transport drift завершают gate fail-closed.

Каждый JSON report также всегда содержит `configuration.dataset_sha256`, даже
без gate config. Это позволяет доказать, что сравниваемые отчёты построены на
идентичных байтах нормализованного корпуса.

## Локальный preflight контрактов

Тот же pytest step, который запускает CI, проверяет registry metadata и что
каждый `*.release-gate.json` соответствует sibling JSONL по hash, sample floors,
record ids и exact coverage:

```bash
python -m pytest -q tests/dev_tools/test_evaluation_assets.py tests/dev_tools/test_benchmark_exact_rule_gate.py
```

Проверка детерминирована и не требует сети.

## Как выбирать thresholds

Фиксируйте thresholds по reviewed baseline с pinned dataset, Orthos build, rule
corpus, morphology release, profile и benchmark mode. Для release claims
используйте `isolated-batch` или `per-record`; joined `batch` допускает
cross-record document context и годится прежде всего для exploration.

Всегда сочетайте quality thresholds с sample floors. Без `--gate-min-examples`,
а для recall ещё и `--gate-min-dirty-examples`, случайно отфильтрованный или
обрезанный dataset может выглядеть лучше утверждённого benchmark.

Для clean-corpus precision audit задавайте только false-positive thresholds и
sample floor. Для curated exact regressions добавляйте
`--enforce-exact-expectations`. Proxy metrics по-прежнему не являются ERRANT/M2
scores; перед публичными сравнительными claims см.
[Evaluation methodology](evaluation-methodology.md).
