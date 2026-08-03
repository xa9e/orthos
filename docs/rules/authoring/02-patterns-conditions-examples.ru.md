## `pattern`

**Русский** | [English](02-patterns-conditions-examples.md)

`pattern` описывает лингвистическую цель детектора:

```yaml
pattern:
  kind: dependency
  description: Типизированная связь подлежащего и конечного сказуемого.
  captures: [subject, predicate]
```

`value` подходит для компактного литерала, regex или списка. `captures` задаёт стабильные роли: `head`, `dependent`, `subject`, `predicate`, `marker`, `left_context`, `right_context`.

Допустимые `pattern.kind`:

- `surface`
- `regex`
- `token_sequence`
- `morphological`
- `syntactic`
- `dependency`
- `punctuation_context`
- `word_formation`
- `stress`
- `lexical_set`

Даже временный seed-детектор должен иметь шаблон целевой модели, а не описание сегодняшнего хака.

## `constraints`

Определяют, когда кандидат действительно является ошибкой:

```yaml
constraints:
  - kind: agreement
    features: [case, number, gender]
    description: Зависимое прилагательное согласуется с вершиной-существительным.
```

Хорошее ограничение переиспользуемо и ориентировано на анализатор. `features` хранит машиночитаемые признаки, `description` — человеческое объяснение. Должно быть хотя бы одно из `value`, `description`, `features`.

## `exceptions`

Подавляют ложные срабатывания:

```yaml
exceptions:
  - kind: idiom_fixed_expression_exception
    value: curated_fixed_expression_id
```

Исключения нормальны: русский язык содержит лексикализованные формы, идиомы, авторскую пунктуацию, имена, цитаты и регистры. Документируйте их, не прячьте в коде.

## `evidence`

Фиксирует обоснование существования или приоритета правила:

```yaml
evidence:
  - kind: normative_source
    source_ref: gramota_lopatin_full
  - kind: donor_taxonomy
    source_ref: lorugec_dataset
    note: Только сигнал таксономии; сырые строки не использованы.
```

`evidence.source_ref` должен совпадать с объявленным `source_refs[].id`. `note` подходит для экспертного решения или проектного обоснования без конкретного источника.

Виды:

- `normative_source`
- `corpus_attestation`
- `donor_taxonomy`
- `benchmark`
- `lexicon`
- `morphology`
- `syntax`
- `stress_dictionary`
- `expert_review`

## `examples.valid` и `examples.invalid`

Примеры — исполняемые спецификации:

```yaml
examples:
  valid:
    - Согласно приказу, встреча перенесена.
  invalid:
    - Согласно приказа, встреча перенесена.
```

Правила:

- у `implemented` есть минимум один valid и один invalid;
- примеры короткие, оригинальные и безопасные по лицензии;
- нет повторов внутри и между списками;
- valid не срабатывает на своё правило;
- invalid обязан срабатывать при `cargo run -- test-examples --rules rules`;
- корпусные примеры не включаются без ясной лицензии и права использования.

У `planned`/`research` примеры всё равно документируют желаемое поведение, но не заменяют детектор.
