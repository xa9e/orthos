## Нормализованная форма YAML

**Русский** | [English](02-normalized-yaml-and-sources.md)

Правило имеет исторические основные поля и необязательные метаданные модели:

```yaml
- id: ru.grammar.subject_predicate_agreement_basic
  title: Согласование подлежащего и сказуемого в числе и роде
  domain: grammar
  level: advanced
  status: research
  severity: warning
  source_refs: [ruscorpora_morph, ruscorpora_syntax]
  requires: [morphology, syntax]

  rule_family: syntax_dependent
  confidence: low
  false_positive_risk: high

  pattern:
    kind: dependency
    description: Типизированная связь подлежащего и конечного сказуемого.
    captures: [subject, predicate]

  constraints:
    - kind: agreement
      features: [number, gender]
      description: Форма сказуемого совместима с числом и применимым родом подлежащего.
    - kind: coordination
      description: Однородные подлежащие меняют цель согласования и число.

  exceptions:
    - kind: idiom_fixed_expression_exception
      value: fixed expression or curated exception id

  evidence:
    - kind: corpus_attestation
      source_ref: ruscorpora_syntax

  related_rules: [ru.grammar.participle_agreement]
  supersedes: []
  implementation_notes: Оставить research до измеримой надёжности синтаксиса и координации.

  detector:
    kind: manual
    note: Только исследовательская модель.
```

## Соглашение об id

```text
ru.<namespace>.<snake_case_slug>
```

Компонент после `ru` начинается со строчной ASCII-буквы и содержит строчные буквы, цифры и одиночные `_`. Запрещены пустые компоненты, заглавные, дефисы, конечные и повторные `_`. Namespace обычно совпадает с `domain`, но допустим архитектурный `syntax`, если он намерен и объяснён.

## Метаданные источника

`source_refs` сохраняет совместимые `id`, `title`, `url`, `note` и может добавлять:

- `source_type`: `normative_reference`, `corpus_annotation_standard`, `dictionary`, `donor_project`, `dataset_taxonomy`, `online_reference`, `editorial_practice`, `project_internal`;
- `bibliographic_pointer`, `license_note`, `year`;
- `authority`: `normative`, `descriptive`, `corpus_derived`, `project_internal`.

Эти поля не лицензируют внешний материал. Они документируют допустимое использование и мешают случайно превратить метку набора в скопированное правило.
