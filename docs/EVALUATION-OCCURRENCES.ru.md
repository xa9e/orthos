# Occurrence-level evaluation диагностик

[English](EVALUATION-OCCURRENCES.md) | **Русский**

Этот слой дополняет record-level `metadata.expected_rule_ids`. Он нужен для диагностических
корпусов, где в одном предложении может быть несколько occurrence одного rule ID или где качество
span нужно измерять отдельно от recall семейства правил.

## Gold-схема

```json
"metadata": {
  "expected_issues": [
    {
      "start": 18,
      "end": 32,
      "rule_ids_any_of": ["ru.grammar.preposition_government_basic"],
      "replacement_any_of": ["приказу"],
      "span_tolerance": 0,
      "external_label": "adp_government_case"
    }
  ],
  "span_unit": "utf8_bytes"
}
```

`start` и `end` — UTF-8 byte offsets, то есть та же система координат, что у Rust `Span`.
Нулевой диапазон допустим для insertion. `rule_ids_any_of` и `replacement_any_of` необязательны,
поэтому внешний корпус может дать надёжное место ошибки ещё до one-to-one mapping на taxonomy
Orthos. `external_label`, `generator`, `phenomenon` и другие provenance-поля сохраняются, но сами
по себе не требуют определённого Orthos rule ID.

Пустой `expected_issues` — явный clean control. Если ключ отсутствует, запись не участвует в
occurrence-level scoring.

## Matching

Evaluator выполняет one-to-one bipartite matching между gold occurrences и diagnostics Orthos.
Контракт намеренно разделён на слои:

1. **location** — byte span пересекается с gold span, совместим с zero-width insertion или попадает
   в `span_tolerance`;
2. **rule** — при наличии `rule_ids_any_of` emitted rule должен входить в этот набор;
3. **replacement** — при наличии `replacement_any_of` emitted replacement либо совпадает с локальной
   gold-заменой, либо для более широкого diagnostic span его применение к corrupted input точно
   восстанавливает один из clean targets.

One-to-one assignment предпочитает exact span, затем правильный rule, затем правильный replacement,
затем минимальную span-distance. Один diagnostic закрывает только один gold occurrence, поэтому два
occurrence одинакового rule ID в разных местах не схлопываются.

Strict TP/FN/FP используют **location + rule**. Качество replacement считается отдельно: если Orthos
правильно нашёл government conflict в `Для человеком`, но не смог синтезировать `человека`, это TP
детекции и ошибка replacement, а не искусственная пара FN+FP. Report показывает:

- TP/FP/FN и precision, recall/sensitivity, FNR, F1, F0.5 по location;
- rule accuracy при найденной позиции;
- strict TP/FP/FN и precision, recall/sensitivity, FNR, F1, F0.5 для location+rule;
- replacement accuracy для strict matches с gold replacement contract;
- clean-control counts и breakdown по Orthos rule / external label.

Occurrence-разметка перечисляет положительные gold spans, а не все возможные отрицательные spans. Поэтому `tn` и `location_tn` равны JSON `null`, а specificity, FPR, balanced accuracy, обычная accuracy и MCC на occurrence-уровне также `null`. Считать каждый неразмеченный диапазон TN нельзя: это создало бы произвольный огромный знаменатель. Метрики с нулевым собственным знаменателем тоже сериализуются как `null`.

В обычном JSON report остаётся только небольшой sample FN/FP для читаемости.

## Полные diagnostic dumps

`--diagnostic-dump-dir` записывает полный, не обрезанный occurrence audit:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/diagnostic/rublimp.jsonl \
  --checker-bin target/debug/orthos \
  --mode isolated-batch \
  --diagnostic-dump-dir reports/eval/rublimp-diagnostics \
  --output reports/eval/rublimp.json
```

Результат:

```text
tp.jsonl
fn.jsonl
fp.jsonl
by-rule.csv
paired-differential.jsonl  # если corpus содержит paired_differential records
```

Для registered datasets с `occurrence_expectations: true` запуск через
`scripts/eval/run_benchmark.py` по умолчанию использует
`<report-dir>/<dataset>-diagnostics`.

## Paired differential corpora

RuBLiMP и SyntErr дополнительно сохраняют clean target рядом с corrupted input. Это позволяет
в дальнейшем считать differential signal независимо от baseline-noise:

```text
Dclean = diagnostics(clean)
Dbad   = diagnostics(corrupted)
delta  = Dbad - Dclean
```

Benchmark также считает paired differential: для каждого `paired_differential` record он строит
multiset rule IDs на corrupted и clean side и вычитает clean baseline. `introduced_rule_counts`
показывает diagnostics, возникшие только на corrupted side; для mapped examples
`mapped_pair_recall` требует, чтобы хотя бы один ожидаемый Orthos rule появился именно в этом
дельта-наборе, а не просто шумел и на clean sentence. Полный per-record delta пишется в
`paired-differential.jsonl`.

Paired source **не равен** exact-occurrence source автоматически. Importer создаёт
`expected_issues` только при доказанном локальном alignment. Nonlocal mutations RuBLiMP и широкие
двухсторонние punctuation changes SyntErr остаются paired examples, но не получают выдуманный
single span.

## Mapping правил

External labels и Orthos rules — разные namespaces. Mapping files находятся в
`data/eval/mappings/` и намеренно консервативны. Mapping добавляется только если текущий Orthos
rule имеет тот же diagnostic contract, что внешний phenomenon. Широкие labels остаются external,
а не притягиваются к ближайшему rule family.

Локальный gold span тоже может остаться external-only, если correction зависит от информации,
которой нет в самом предложении. Например, past-tense gender первого/второго лица
(`я/ты ... пришёл/пришла`) не наблюдаем локально по местоимению. Importer поэтому может сохранить
occurrence и clean target, но не задавать `rule_ids_any_of`; audit metadata должен объяснять
suppression. Фильтр `--mapped-only` применяется только после row-level проверки наблюдаемости.

Так benchmark не становится circular: third-party generator определяет perturbation независимо,
а implementation Orthos только пытается её обнаружить.
