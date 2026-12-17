# Orthos · живые подчёркивания на Linux

По умолчанию в Neovim, Helix и отдельной заметке включён профиль **chat**.
Он ищет заметные ошибки: «я незнаю» → «я не знаю», «если подумать обстрактно»
→ «если подумать абстрактно». Заглавную букву в начале и точку в конце
добавлять не предложит. Для документов доступны профили `default` и `strict`.

**В Neovim** замечания появляются прямо в тексте, без сохранения и выхода из
Insert. Для других редакторов есть локальный LSP-сервер, для приложений без
LSP — отдельное окно с той же проверкой. Это не перехват клавиш и не слой
поверх всех окон.

## Из готового архива

Нужны Python 3.9+ и Neovim 0.11+ (в Arch пакеты `python` и `neovim`).
Распакуйте архив под своим пользователем и из его каталога запустите:

```sh
python3 install.py --neovim
nvim заметка.txt
```

1. Нажмите `i`, наберите **я незнаю** и сделайте короткую паузу.
   Под словом «незнаю» появится подчёркивание.
2. Нажмите `Esc`, наведите курсор на слово. Команда `:OrthosExplain`
   покажет пояснение. Клавиши `g`, `r`, `a` откроют меню исправлений.
3. Выберите «не знаю». Подчёркивание исчезнет. Отменить замену можно клавишей `u`.

Правки не применяются автоматически. Не у каждого замечания есть готовая
замена. Если `gra` переназначено, вызовите `:lua vim.lsp.buf.code_action()`.
Для перехода к следующему или предыдущему замечанию — `]d` и `[d`.

## Подключение и отключение

Пакет загружается при следующем запуске Neovim. По умолчанию проверяет только
именованные обычные буферы `text` и `markdown`. В текущем документе
`:OrthosDisable` снимает подчёркивания, а `:OrthosEnable` подключает проверку
вручную, в том числе для других типов файлов. Не меняются сочетания клавиш
или настройки диагностики других серверов.

Дополнительно в своём `init.lua` до загрузки пакетов можно указать:

```lua
vim.g.orthos_profile = "default" -- полный профиль для документов; "strict" добавит эвристики
vim.g.orthos_filetypes = { "text", "markdown", "gitcommit" } -- {} для ручного включения
```

При нестандартной загрузке пакетов (например, `NVIM_APPNAME`, `loadplugins=false`)
можно вместо `--neovim` установить только сервер и подключить файл явно:

```lua
local data = vim.env.XDG_DATA_HOME or (vim.env.HOME .. "/.local/share")
dofile(data .. "/orthos/proofreader/orthos.lua")
```

Если подчёркиваний нет: проверьте `:set filetype?`, `:checkhealth vim.lsp`,
`:messages`, `:highlight DiagnosticUnderlineError` и `:OrthosExplain`. Вид
подчёркивания зависит от темы и терминала. Обычный запуск с `--clean` не
загружает пользовательские пакеты.

## Sway / Wayland: отдельная заметка

Если мессенджер не поддерживает LSP, откройте временное окно ввода. Здесь
тоже есть подчёркивания. Перенос текста через буфер обмена выполняется
**только по вашей команде**. Для него нужен пакет `wl-clipboard`.

```sh
dir="${XDG_DATA_HOME:-$HOME/.local/share}/orthos/proofreader"
"$dir/orthos-note"              # пустое окно в текущем терминале
"$dir/orthos-note" --clipboard  # взять текст из буфера один раз
"$dir/orthos-note" --profile default  # проверить документ с учётом оформления
```

Пример для Sway с терминалом `foot` и стандартным каталогом установки
(выберите свободные клавиши, добавьте нужные строки вручную, затем `swaymsg reload`):

```sway
bindsym --no-repeat $mod+Shift+p exec foot ~/.local/share/orthos/proofreader/orthos-note --clipboard
bindsym --no-repeat $mod+Shift+o exec foot ~/.local/share/orthos/proofreader/orthos-note
```

Наведите курсор на слово: `F2` — пояснить, `F3` — показать замены.
`F4` или `:OrthosCopy` копирует весь текст обратно, не вставляя его в другие
окна. `Esc`, затем `:q` закрывает заметку **без сохранения**. Это отдельный
чистый Neovim: пользовательские плагины, modeline, swap, ShaDa и постоянная
история отмены отключены. Содержимое системного буфера после копирования
доступно приложениям и менеджеру истории буфера обмена.

## Любой редактор с поддержкой LSP

`python3 install.py` без `--neovim` ставит сервер и окно заметки, не подключая
плагин. В настройках редактора выберите локальный сервер через stdio,
в качестве команды укажите **абсолютный путь** к `orthos-lsp.py` из вывода
установщика, аргумент `--stdio`. Включите его только для нужных типов файлов.
Сервер работает с полной синхронизацией текста, UTF-16 и push-диагностикой.
Для меню замен клиент должен поддерживать CodeAction literals и версионированные
`documentChanges`. Параметры запуска: `--profile chat|default|strict`,
`--debounce-ms 180`, `--max-bytes 262144`, `--binary ПУТЬ`, `--morph-lexicon ПУТЬ`.

Текст открытого документа передаётся целиком локальному процессу Orthos.
Нет фонового доступа к буферу, сетевой службы, индексации проекта или
автопоиска `.orthos.yaml`. Документы свыше 256 КиБ по умолчанию пропускаются.
Журналы LSP самого редактора при включённой подробной трассировке могут
содержать текст. Базовый словарь встроен. Для более полной проверки русской
грамматики есть отдельная необязательная загрузка OpenCorpora (~90 МиБ,
около 1 ГиБ после установки):

```sh
dir="${XDG_DATA_HOME:-$HOME/.local/share}/orthos/proofreader"
"$dir/orthos" morph-install
"$dir/orthos" morph-status --require-production --require-indexes
```

Перезапустите редактор. Для уже установленного словаря можно перед запуском
редактора задать `ORTHOS_MORPH_CACHE=/полный/путь/opencorpora.bincache`.

### Helix

В `~/.config/helix/languages.toml` укажите абсолютный путь из установщика
вместо `/home/me/…`. Если язык уже настроен, добавьте `"orthos"` к
существующему списку `language-servers`, чтобы сохранить другие серверы.
Не дублируйте секции.

```toml
[language-server.orthos]
command = "/home/me/.local/share/orthos/proofreader/orthos-lsp.py"
args = ["--stdio"]

[[language]]
name = "markdown"
language-servers = ["orthos"]

[[language]]
name = "text"
scope = "text.plain"
file-types = ["txt"]
language-servers = ["orthos"]
```

Для проверки оформления в Helix замените строку аргументов на
`args = ["--stdio", "--profile", "default"]`.

Проверьте `hx --health markdown` и `hx --health text`. В новом сеансе откройте
`hx заметка.md`, нажмите `i` и наберите «я незнаю». Для замены нажмите
`Esc`, наведите курсор на подчёркивание, затем `Space`, `a` и `Enter` на
нужном варианте. [Настройка серверов в Helix](https://docs.helix-editor.com/languages.html#language-server-configuration).

## Из исходников и удаление

Из корня репозитория:

```sh
cargo build --release --locked
python3 integrations/linux/install.py --neovim --dry-run
python3 integrations/linux/install.py --neovim
```

Путь к готовому бинарнику можно передать через `--binary /путь/orthos`.
Установщик копирует файлы в `$XDG_DATA_HOME/orthos/proofreader` (обычно
`~/.local/share/orthos/proofreader`), а с `--neovim` добавляет ссылку в
`nvim/site/pack/orthos/start/orthos/plugin`. Конфиги не редактирует, sudo не
нужен. Архив и дерево исходников после установки не требуются. Для обновления
повторите команду установки из новой версии. Нужен бинарник с поддержкой
`--profile chat`: установщик проверяет его до замены файлов. Для удаления:

```sh
dir="${XDG_DATA_HOME:-$HOME/.local/share}/orthos/proofreader"
python3 "$dir/install.py" --uninstall --dry-run
python3 "$dir/install.py" --uninstall
```

Изменённые файлы установщик не заменяет. Пользовательские настройки, отдельный
словарь и другие установки CLI останутся на месте. Если сами добавили строки
в конфиг Sway, Helix или `dofile` в Neovim, уберите их вручную.

Справка: [встроенный LSP Neovim](https://neovim.io/doc/user/lsp/),
[отображение диагностики](https://neovim.io/doc/user/diagnostic/),
[wl-clipboard](https://github.com/bugaevc/wl-clipboard).
