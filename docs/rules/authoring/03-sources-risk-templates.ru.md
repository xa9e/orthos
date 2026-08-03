## `source_refs`

**Русский** | [English](03-sources-risk-templates.md)

Каждое правило объявляет хотя бы один `source_ref`. Источники задаются на уровне YAML-файла:

```yaml
source_refs:
  - id: gramota_lopatin_full
    title: В. В. Лопатин (ред.). Правила русской орфографии и пунктуации. Полный академический справочник
    source_type: normative_reference
    year: current online edition
    authority: normative
    url: https://gramota.ru/biblioteka/spravochniki/pravila-russkoy-orfografii-i-punktuatsii
    license_note: Только ссылка; формулировки и примеры написаны проектом.
```

Необязательные поля:

- `source_type`: `normative_reference`, `corpus_annotation_standard`, `dictionary`, `donor_project`, `dataset_taxonomy`, `online_reference`, `editorial_practice`, `project_internal`;
- `url`, `bibliographic_pointer`, `license_note`, `year`, `note`;
- `authority`: `normative`, `descriptive`, `corpus_derived`, `project_internal`.

Метаданные мешают культу ссылок и превращению меток набора данных в скопированные правила.

## `confidence`

- `high` — детерминировано или строго ограничено;
- `medium` — норма стабильна, но есть неоднозначность и исключения;
- `low` — не зрелы анализатор, доказательства или стратегия.

Для `implemented` поле обязательно.

## `false_positive_risk`

- `low` — ложные тревоги редки;
- `medium` — контекст может изменить решение;
- `high` — нужны дизамбигуация, словарь, синтаксис, benchmark или исключения.

Риск независим от confidence: норма может быть бесспорна, а распознавание — шумно.

## Минимальные шаблоны

### Реализуемое поверхностное правило

```yaml
- id: ru.typography.example_surface_rule
  title: Краткое название явления
  domain: typography
  rule_family: typography
  level: basic
  status: implemented
  severity: warning
  source_refs: [editorial_style_general]
  requires: [tokenization]
  confidence: high
  false_positive_risk: low
  pattern:
    kind: surface
    description: Поверхностная сигнатура соседних токенов.
  evidence:
    - kind: expert_review
      note: Детерминированное типографическое правило проекта.
  detector:
    kind: manual
    note: Перед status=implemented заменить на исполняемый детектор.
  examples:
    valid: ["Корректный пример."]
    invalid: ["Некорректный  пример."]
```

При настоящем `implemented` детектор не может быть `manual`.

### Исследовательское правило управления

```yaml
- id: ru.grammar.example_government_research
  title: Управление зависимого слова
  domain: grammar
  rule_family: syntax_dependent
  level: advanced
  status: research
  severity: warning
  source_refs: [gramota_lopatin_full, ruscorpora_syntax]
  requires: [morphology, syntax, lexicon]
  confidence: low
  false_positive_risk: high
  pattern:
    kind: dependency
    description: Лемма вершины и падежно-предложная рамка зависимого.
    captures: [head, dependent]
  constraints:
    - kind: government
      description: Вершина допускает только выбранные рамки.
  evidence:
    - kind: normative_source
      source_ref: gramota_lopatin_full
    - kind: syntax
      source_ref: ruscorpora_syntax
  detector:
    kind: manual
    note: Нужны dependency parser и словарь валентностей.
  examples:
    valid: ["Согласно приказу, встреча перенесена."]
    invalid: ["Согласно приказа, встреча перенесена."]
```

## Команды проверки

```bash
cargo fmt
cargo test
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
```

Если инструменты Rust недоступны, выполните статическую проверку YAML и явно укажите ограничение. Нельзя утверждать, что проверки со сборкой прошли, если они не запускались.
