## Нормализованные модели по доменам

**Русский** | [English](06-domain-specific-models.md)

### Орфография

`domain: orthography`; семейство `orthography`, `morphology_dependent`, `word_formation` или `stress_dependent`; подходящий `pattern.kind`; ограничения `spelling_pattern`, `derivation`, `stress_requirement`, `idiom_fixed_expression_exception`; честный `requires`.

Отличайте **поверхностный симптом** от **лингвистической причины**. Regex для `незнаю` не решает весь класс `не + глагол`.

### Пунктуация

`domain: punctuation`; `rule_family: punctuation|syntax_dependent`; обычно `punctuation_context`, `token_sequence`, `syntactic`, `dependency`; ограничения границ, координации, вставности и прямой речи. Риск высок, если правило не чисто типографическое.

### Грамматика

`domain: grammar`; `grammar`, `morphology_dependent` или `syntax_dependent`; `morphological`, `syntactic`, `dependency`; `agreement`, `government`, `coordination`; обычно `morphology`, часто `syntax`, иногда `lexicon`.

### Морфологически зависимые

`rule_family: morphology_dependent`, `pattern.kind: morphological`, требования POS/признаков/леммы и `requires: [morphology]`. Примеры: `-тся/-ться`, согласование, причастия, числительные.

### Синтаксически зависимые

`rule_family: syntax_dependent`; шаблон `syntactic`, `dependency` или `punctuation_context`; ограничения части, координации, согласования, управления, вставности и прямой речи; `requires: [syntax]` плюс морфология при проверке признаков.

### Словообразование

`rule_family: word_formation`, `pattern.kind: word_formation`, `derivation`, возможно `spelling_pattern`; `requires: [word_formation]`, обычно с морфологией и словарём.

### Зависимость от ударения

`rule_family: stress_dependent`, шаблон `stress` или `word_formation`, ограничение `stress_requirement`, `requires: [stress]` плюс нужные лингвистические слои.

### Лексика и стиль

`domain: style` либо `rule_family: lexical_style`; `pattern.kind: lexical_set`; ограничения лексики, регистра, управления и идиом; обычно `severity: info|warning`, риск `medium|high`.

## Политика перевода между статусами

`research` → `planned`, когда явление нормализовано, известны возможности, перечислены исключения и риск, есть valid и invalid пример.

`planned` → `implemented`, только когда детектор исполняется, invalid срабатывает, valid молчит, профиль выбран явно, а риск закрыт strict/research-профилем или benchmark-ом.
