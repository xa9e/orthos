# Цена проверки одного фрагмента

Это **не тест телефона**. Сценарий запускает на Linux настоящие Java-методы
`OrthosSpellCheckerService.check` и `Reply.sentence`, Android-классы данных
и release JNI для текущей архитектуры. Время включает проверку, перепроверку
вариантов, JSON и создание ответа. Нет Binder, экранной клавиатуры и отрисовки.
Зависимости теста не добавляются в APK.

Из корня проекта: Linux с доступом к `/proc`, Python 3.10+, JDK 21 HotSpot,
Rust и **реализация** Android API 35 из Maven Central
[`org.robolectric:android-all:15-robolectric-12650502`](https://repo.maven.apache.org/maven2/org/robolectric/android-all/15-robolectric-12650502/)
(не заглушки Android SDK). После подготовки зависимостей сеть не нужна.

```sh
export ORTHOS_MORPH_CACHE="$PWD/full-v2/opencorpora.bincache"
export CARGO_TARGET_DIR="$PWD/integrations/android/native/target"
cargo build --release --locked --manifest-path integrations/android/native/Cargo.toml
python3 integrations/android/tests/bench/bench-service.py \
  --jni "$CARGO_TARGET_DIR/release" \
  --android-all /path/to/android-all-15-robolectric-12650502.jar > bench.json
```

По умолчанию выполняются три независимых запуска JVM; `--runs 1` — быстрый
прогон. Используются только заранее заданные фразы. Локальный текст не читается.
Если библиотека не загрузилась или не вернула «не знаю» для «незнаю»,
сценарий завершится ошибкой.

## Читать результаты

- `time_ms`: `cold` — первый русский запрос, включая загрузку JNI,
  инициализацию движка и открытие полного словаря OpenCorpora;
  `extended` — 1000 коротких фраз, `window_350` —
  350 единиц UTF-16. `normal_limit` и `dense_limit` проверяют крайние входы
  длиной `SpellReview.MAX_SENTENCE`: проза и повтор «я ». Вторая
  проба может быть отключена лимитом плотности — проверяйте `accepted`.
  `dense_512` проверяет вход из 512 односимвольных слов. Для этих проб и для
  `cold` единичные прогоны не являются оценкой p95.
- Проверяйте `accepted` (сколько фрагментов прошли входной фильтр) и
  `candidates` (сколько ответов с заменой). Отклонённый фрагмент не означает
  быстрой проверки. `control` нужен лишь для загрузки Java-классов.
- `cpu_*` — CPU-время вызывающего потока, без фоновых потоков JIT и GC.
  `wall_*` — прошедшее время. Для оценки средней занятости **одного ядра**
  умножьте `cpu_mean` в мс на число принятых запросов в секунду и разделите
  на 10. Пример: 2 мс × 5 / 10 = 1%. Не путайте запросы с нажатиями клавиш.
  Частоту системной проверки выбирает клиент, а таймер внутреннего редактора
  не определяет эту частоту.
- `process_kib` — снимки **всего процесса JVM** в КиБ. Вычитайте
  `before_load` из `after_100` и `after_1500` в том же запуске: разница
  включает JNI, отображённые страницы библиотеки (`lib_rss`) и изменения JVM,
  это не размер Java/Rust-кучи. `VmHWM` — пиковый RSS с запуска процесса.
  RSS считает общие страницы полностью, PSS — пропорционально. Ни размер
  APK, ни память HotSpot не равны расходу Android Runtime.
  [Как Android учитывает память](https://developer.android.com/topic/performance/memory-overview).
