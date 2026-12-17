# Сборка Android-приложения Orthos

Результат: `integrations/android/build/orthos-arm64-v8a.apk` для ARM64, Android 8.0+
(min API 26, target/compile 35). Пакет `org.orthos.proofreader`. Для установки
готового APK эти инструменты не нужны. Сборка не подключается к телефону.

## Как работает проверка

Системный корректор, редактор и «Поделиться» по умолчанию используют
**«Переписку»**. Фраза «если подумать обстрактно» получает только замену
«абстрактно», без заглавной буквы и точки. Проверить обе типичные ошибки
можно кнопкой «Пример». Нажмите «Режим: Переписка» под полем ввода, чтобы
проверить **документ** или выбрать **строгий** режим. Выбор относится только
к открытому редактору. При смене режима старые подсказки и предпросмотр
сбрасываются. Текст меняется лишь по явной команде.

## Один раз на машине сборки

Нужны Bash, Python 3.9+, Info-ZIP (`zip`), JDK 21 с `java` и `keytool` в PATH,
Rust с Cargo (проверено на 1.91.0) и Android SDK
[Command-line Tools](https://developer.android.com/tools/sdkmanager).
Проверено на Linux x86_64. В Android Studio подойдёт тот же каталог SDK,
Gradle не требуется. Из корня проекта:

```bash
export ANDROID_HOME="$HOME/Android/Sdk"  # замените, если SDK лежит в другом месте
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$ANDROID_HOME" \
  'platforms;android-35' 'build-tools;35.0.0' 'ndk;28.2.13676358'
rustup toolchain install 1.91.0 --profile minimal
rustup target add --toolchain 1.91.0 aarch64-linux-android
```

## Собрать и проверить

```bash
export RUSTUP_TOOLCHAIN=1.91.0
./integrations/android/build-apk.sh
```

При первом запуске Cargo загружает зависимости по `native/Cargo.lock`. После
этого можно добавить `CARGO_NET_OFFLINE=true`. Приложение использует встроенные
правила и компактную морфологию без загрузки большого словаря или отправки
текста на сервер. Если NDK r28c лежит отдельно, задайте `ANDROID_NDK_HOME`.

Скрипт собирает ресурсы и Java-код, кросс-компилирует реальное ядро на Rust,
подписывает APK, проверяет готовый файл и выводит два разных SHA-256: сертификата
и самого APK. Для повторной проверки без пересборки:

```bash
python3 integrations/android/verify-apk.py integrations/android/build/orthos-arm64-v8a.apk
```

Проверяются [подпись](https://developer.android.com/tools/apksigner), отсутствие
запросов разрешений в манифесте, точки входа приложения и службы, русский
подтип, DEX, JNI и [выравнивание ZIP и ELF на 16 КиБ](https://developer.android.com/guide/practices/page-sizes).
Это статическая проверка, не замена запуску на устройстве.

Для теста сборки диапазонов и кандидатов на машине разработки:
`./integrations/android/tests/test-spell.sh`. При подключении локального JNI
и Android framework JAR скрипт дополнительно проверяет, что служба возвращает
«абстрактно», «не знаю» и грамматические замены на точных диапазонах.
Переменные описаны в скрипте. См. также [тест JNI](native/README.md) и
[проверку интерфейса на Robolectric](tests/robolectric/README.md).

## Подпись и обновления

По умолчанию создаётся **локальная** пара ключей RSA. Повторные сборки
используют тот же ключ. Файлы `local.p12` и `local.pass` хранятся в
`${XDG_DATA_HOME:-$HOME/.local/share}/orthos/android/` вне репозитория.
Не отправляйте их с APK и не добавляйте в Git. Если один файл потерян,
скрипт остановится, а не заменит ключ молча.

Для публикации используйте собственный постоянный ключ (PKCS#12, единый пароль
контейнера и ключа). Увеличивайте код версии, сохраняйте сертификат и сверяйте
его отпечаток перед распространением:

```bash
ORTHOS_KEYSTORE=/private/release.p12 \
ORTHOS_KEYSTORE_PASS_FILE=/private/release.pass \
ORTHOS_KEY_ALIAS=orthos ORTHOS_VERSION_CODE=3 ORTHOS_VERSION_NAME=0.2.1 \
  ./integrations/android/build-apk.sh
```

Android не обновит установленный пакет поверх сборки с другой подписью.
При переходе с тестовой сборки на самостоятельно подписанную сначала сохраните
нужный текст, удалите старое приложение, установите новое и заново выберите
Orthos как службу проверки. Для распространения передайте вместе с APK
соответствующие исходники и [лицензию](../../LICENSE).
