# Технический и IT-heavy текст

Orthos проверяет русский текст вокруг технических фрагментов, но не должен трактовать код, URL, имена файлов и английские вставки как сломанный русский язык.

## Что считается техническим контекстом

Слой `technical` выделяет переиспользуемые safe-zone'ы для:

- inline/fenced code в обратных кавычках;
- URL, email и package coordinates;
- путей, CLI-флагов и идентификаторов (`user_id`, `foo::bar`, `--dry-run`);
- dotted technical atoms (`Node.js`, `README.md`, `package-lock.json`);
- версий, сетевых адресов и записей с техническими символами;
- многословных латинских вставок вроде `don't repeat yourself`.

Поверхностные правила пробелов, пунктуации и регистра не срабатывают внутри этих зон. Русские ошибки рядом с зоной продолжают проверяться.

## Смешение алфавитов

`мaма` остаётся ошибкой. Если все латинские символы можно однозначно заменить кириллическими омоглифами и полученная форма существует в морфологическом словаре, диагностике даётся точное исправление.

Явная граница частей считается намеренной: `API-шлюз`, `JSON-файл`, `ГОСТ-ISO` не являются ошибкой смешанной раскладки.

## Аббревиатуры

`data/lexicon/technical_abbreviations.txt` содержит небольшой curated seed общеупотребительных IT-аббревиатур. Для `API`, `HTTP`, `JSON`, `KISS`, `DRY`, `SOLID` и подобных форм document-style правило не требует искусственной расшифровки при первом повторном упоминании.

Это именно suppression-словарь, а не словарь значений аббревиатур.

## Русская IT-морфология

`data/lexicon/technical_morph_supplement.tsv` и `data/lexicon/technical_morph_supplement_extended.tsv` добавляют полноценные парадигмы частотных русских технических существительных. Поддерживаются обе формы `хеш` и `хэш`, а также `коммит`, `токен`, `эндпоинт`, `контейнер`, `кластер`, `сервис`, `сервер`, `бэкенд`, `фронтенд`, `пайплайн`, `релиз`, `билд`, `лог`, `баг`, `фикс`, `плагин`, `скрипт`, `фреймворк`, `микросервис`, `деплой`, `фича`, `рантайм`, `таймаут`, `воркер`, `шард`, `инстанс` и другие частотные формы.

Поэтому общие грамматические модели работают без специальных IT-веток: `два новых коммит` → `два новых коммита`, `два новых деплой` → `два новых деплоя`, `Новая релиз` → `Новый релиз`. Последний пример использует общий механизм снятия падежной неоднозначности существительного по наблюдаемой форме согласованного определения.

## Технические сложные слова

Правило `ru.orthography.written_equivalents_complex_words` реализовано как whitelist-модель. Оно исправляет безопасные сочетания вроде `3D модель` → `3D-модель` и `API шлюз` → `API-шлюз`, но не трогает обычное управление вроде `API сервиса`.

## Регрессии и данные

Практический exact-набор `testdata/fixtures/eval/technical_practical.jsonl` хранит clean controls и намеренно испорченные IT-heavy предложения. Поле `metadata.expected_rule_ids` задаёт точный контракт: лишнее правило считается false positive, пропущенное — потерей recall, а исправленный target обязан быть тихим. Тот же контракт выполняется внутри `cargo test --test technical_text`.

Для внешних данных `scripts/import/technical_prose.py` импортирует только локальный каталог/ZIP с `orthos-technical-corpus.json`. Каждый файл обязан иметь `license`, `source_url` и явное `clean_reference: true`; Orthos ничего не скачивает и не объявляет случайный README эталоном автоматически.

`scripts/eval/inject_technical_errors.py` детерминированно создаёт из clean controls варианты с одной известной ошибкой: пробелы, запятые, `но/зато`, `не`, `-таки`, технический дефис и mixed-alphabet. `scripts/eval/run_technical_benchmark.py` объединяет всё в один gate: сначала измеряет false positives на чистом техническом тексте, затем exact precision/recall на внедрённых ошибках.

```bash
python scripts/eval/run_technical_benchmark.py \
  --input /datasets/my-technical-corpus \
  --checker-bin target/debug/orthos
```

## Практический IT-heavy слой

Technical layer теперь различает три класса текста. Непрозрачными для русской грамматики считаются inline/fenced/indented code, YAML/TOML front matter, HTML comments, URL, Markdown destinations, пути и английские фразовые островки. Технические атомы и mixed-script compounds, наоборот, остаются морфологически прозрачными: `API-шлюз`, `S3-бакет`, `K8s-нода`, `JSON-ответ` склоняются по русской головной части.

Видимый Markdown не прячется целиком. Текст checklist, blockquote и GitHub Alert проверяется после структурного маркера: например, `> API отвечает но база недоступна.` получает запятую, а скрытый `<!-- сервис работает но медленно -->` не диагностируется.

Отдельно поддерживаются canonical casing `GitHub`, `GitLab`, `JavaScript`, `TypeScript`, `PostgreSQL`, `OpenAPI`, `GraphQL`; распространённые SRE/cloud сокращения; русские единицы `мс/мкс/нс/МБ/Мбит`; SemVer, OCI refs, CIDR/IPv6, UUID, git hashes и env/path notation. Английские вставки `don't repeat yourself`, `best effort`, `eventual consistency`, `read your writes`, `zero downtime`, `fail open` и `fail closed` допустимы рядом с русской прозой.

Практические punctuation-модели включают доказанное согласование technical nouns, coordinated subjects, запятые перед `но/зато` и доказанным `а`, безопасное ССП с `и`, начальные деепричастные обороты, условные `если/когда` перед imperative-командой и morphology-backed `-ка`.

Текущий curated gate требует exact rule match для 241 записей и exact CLI repair для всех 134 dirty records. Manifested technical pipeline проверяет clean false positives, synthetic single-error detection и exact auto-fix. Дополнительный deep dogfood gate экспортирует все 44 русских Markdown-документа как clean controls и прогоняет 283 single-error варианта полного документа: detection precision/recall 1.0 и exact CLI repair 283/283. Self-doc gate отдельно требует ноль strict-диагностик во всей русской документации репозитория.
