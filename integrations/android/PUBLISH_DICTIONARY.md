# Как открыть скачивание полного словаря в Orthos для Android

**Загрузите файл `orthos-opencorpora-v2.zip` в Assets существующего релиза
[`morph-cache-v2` в `xa9e/orthos`](https://github.com/xa9e/orthos/releases/tag/morph-cache-v2).**
Версия приложения (например, 0.11.0) и тег словаря независимы. Не создавайте
релиз только для этого файла и не заменяйте имеющиеся `.zst` или манифест:
они по-прежнему нужны установщику словаря для CLI/Linux.

Публичный APK уже открывает именно этот релиз кнопкой **Словарь на GitHub**.
Пользователь скачивает новый ZIP из **Assets** на телефон, возвращается
в Orthos и нажимает **Выбрать ZIP со словарём**. ZIP не распаковывать.
Приложение не скачивает файлы само и не требует сетевого разрешения.
Для появившегося файла в Assets пересобирать APK не нужно.

## Собрать и проверить ZIP

Из корня исходников, с установленным `orthos`:

```sh
# Если полный официальный кэш morph-cache-v2 уже есть, используйте путь к нему
# вместо ./full-v2 и пропустите первую команду.
orthos morph-install --version morph-cache-v2 --dest ./full-v2
python3 integrations/android/pack-dictionary.py ./full-v2 orthos-opencorpora-v2.zip
unzip -tq orthos-opencorpora-v2.zip
unzip -Z1 orthos-opencorpora-v2.zip
sha256sum orthos-opencorpora-v2.zip
```

В корне архива должны быть `opencorpora.bincache`, `opencorpora.bincache.idx`,
`opencorpora.bincache.lidx` и `OpenCorpora.txt` с атрибуцией.
Упаковщик проверяет SHA‑256 всех трёх распакованных файлов. Если файлы
пересобраны локально и контрольные суммы не совпадают, установите официальный
кэш в новый каталог. Не убирайте проверку и не упаковывайте вручную
три исходных `.zst`. Автоматический **Source code (zip)** тоже не подходит.
Готовый архив занимает около 134 МБ; после импорта словарь занимает около
1,06 ГБ на диске телефона.

## Прикрепить и проверить публичное скачивание

В release `morph-cache-v2` нажмите **Edit** и добавьте этот файл в список
вложений, сохранив остальные. Либо с уже авторизованным GitHub CLI:

```sh
gh release view morph-cache-v2 --repo xa9e/orthos --json assets --jq '.assets[].name'
# Только если orthos-opencorpora-v2.zip ещё отсутствует:
gh release upload morph-cache-v2 ./orthos-opencorpora-v2.zip --repo xa9e/orthos
```

[Справка GitHub CLI](https://cli.github.com/manual/gh_release_upload).
Не используйте `--clobber`. Если файл уже есть, сравните содержимое;
если изменение релиза запрещено, остановитесь и сообщите владельцу.
Доступ на чтение к публичному файлу не должен требовать GitHub-аккаунта
или доступа к чату.

Ожидаемый адрес после загрузки:
`https://github.com/xa9e/orthos/releases/download/morph-cache-v2/orthos-opencorpora-v2.zip`.
Откройте его без входа или скачайте обычным `curl` без токена и сравните
SHA‑256 с локальным ZIP:

```sh
verify_dir=$(mktemp -d)
curl -fL https://github.com/xa9e/orthos/releases/download/morph-cache-v2/orthos-opencorpora-v2.zip \
  -o "$verify_dir/orthos-opencorpora-v2.zip"
cmp orthos-opencorpora-v2.zip "$verify_dir/orthos-opencorpora-v2.zip"
```
