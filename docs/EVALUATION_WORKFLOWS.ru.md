# Evaluation и release workflows

## Публикация релиза OpenCorpora cache

После отправки коммита и аннотированной метки `morph-cache-v2` опубликуйте каталог, созданный `package_morph_cache.py`:

```bash
scripts/release/publish_morph_cache.sh /path/to/morph-cache-v2/assets
```

Скрипт публикации требует авторизованный GitHub CLI, проверяет удалённую метку, `SHA256SUMS` и все zstd-потоки, затем создаёт или обновляет релиз и загружает три нативных компонента кэша, манифест и контрольные суммы. Для ответвления репозитория задайте `GH_REPO=OWNER/REPO`.

## Precision-аудит на чистой OpenCorpora

Преобразование официального размеченного экспорта OpenCorpora в нормализованный чистый JSONL без загрузки всего XML-дерева в память:

```bash
python scripts/import/opencorpora_annotated.py \
  --input annot.opcorpora.xml.bz2 \
  --output data/eval/opencorpora-clean.jsonl
```

Импортёр принимает обычный XML, bzip2 и zip, удаляет повторяющиеся поверхности предложений и сохраняет исходный id. В каждой записи `input` совпадает с `correction`, поэтому любая диагностика является кандидатом на ложное срабатывание и должна быть проверена вручную:

```bash
cargo build --release
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --mode isolated-batch \
  --batch-size 5000 \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

По умолчанию checker добавляет к указанному кэшу OpenCorpora небольшое морфологическое дополнение проекта. Для изолированного аудита внешнего словаря передайте явный opt-out:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --checker-arg=--no-curated-morph-supplement \
  --mode batch \
  --batch-size 500
```

Тот же флаг принимают `check`, `fix`, `debug` и `test-examples`; он требует `--morph-lexicon`.

Для быстрых итераций используйте `--limit`. Режим `batch` подходит только для исследовательского ранжирования: он намеренно объединяет записи блока. Для финального precision-gate используйте `isolated-batch`: однострочные записи идут через быстрый `check-lines`, а многострочные автоматически проверяются как цельные документы обычным `check`. `per-record` остаётся самым простым точным smoke-режимом. Когда `input` совпадает с target, исходный результат переиспользуется вместо второго запуска checker-а.

В CI clean-only corpus можно gate-ить false-positive ceilings и sample floor из [Benchmark release gates](EVALUATION_GATES.ru.md); recall threshold здесь задавать нельзя, потому что у clean controls нет recall denominator.

## Перекрёстный аудит примеров правил

Запустите каждое выбранное правило на каждом корректном встроенном примере, чтобы найти взаимодействия, невидимые в изолированных тестах:

```bash
cargo run -- test-examples \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --cross-rule-valid
```

Некорректные примеры проверяются своим правилом. Корректные — всем выбранным набором. Правила заглавной буквы и конечной пунктуации пропускаются только для примеров, явно помеченных как фрагменты, а не полные предложения; остальные перекрёстные диагностики считаются ошибкой. Для быстрого морфологического контрольного прогона используйте `--domain grammar`, для полного корпуса strict не указывайте домен.
