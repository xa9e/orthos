# Taxonomy и coverage evaluation

**Русский** | [English](EVALUATION_COVERAGE.md)

Aggregate benchmark score отвечает, стала ли диагностика лучше, но не показывает, какие языковые и технические задачи benchmark вообще упражняет. `scripts/eval/taxonomy_coverage.py` строит такой semantic inventory без запуска checker и без пересчёта benchmark-метрик.

Стабильные high-level families заданы в `data/evaluation-task-taxonomy.json`. Это намеренно **не** классификация rule id 1:1: case или rule может относиться к нескольким families, а некоторым implementation rules отдельная task family не нужна. `clean_hard_negatives` и `correction_fix` — cross-cutting evaluation slices, а не языковые domains.

Отчёт показывает число cases, positives и clean controls по family; explicit rule expectation coverage; почти пустые families; uncovered implemented rules; cases и covered rules без task family; labels вне известной taxonomy/context vocabulary; подозрительно маленькие task/polarity и task/dataset slices; грубый distribution imbalance. Rule coverage считается только по явным fixture-contracts: `metadata.expected_rule_ids`, `expectations.input_must_trigger`, `input_must_not_trigger` и `correction_silent_rules`. Наблюдаемые diagnostics, TP/FP/FN math, duplicate/schema checks и generic structural audit сюда намеренно не входят.

Запуск по repository fixtures с обоими форматами:

```bash
python scripts/eval/taxonomy_coverage.py \
  --json-output reports/eval/taxonomy-coverage.json
```

Краткий human-readable отчёт идёт в stdout; JSON содержит полные rule lists и slice details. `--format json` печатает тот же machine-readable report в stdout. `--input PATH` можно повторять для явного набора файлов, а `--input-dir DIR` рекурсивно находит `*.jsonl`.

Без input flags checker рекурсивно сканирует `testdata/fixtures/eval`, поэтому новые eval fixtures после cherry-pick попадают в отчёт без hard-coded списка. Если новый label лишь вспомогательный context tag, добавляйте узкий pattern в `known_context_label_patterns`; если он описывает устойчивую benchmark-задачу, сопоставляйте его family. Не кодируйте в high-level taxonomy каждый dataset-specific label и каждый rule id.

`positive` определяется сначала по exact/explicit source expectations, затем по отличию `input` от `correction` или по edits. Пустой exact `metadata.expected_rule_ids` означает clean control; неизменённая пара source/correction и явные clean/false-positive labels тоже считаются controls. Неопределимые cases остаются `unclassified`, а не насильно относятся к одному из классов.
