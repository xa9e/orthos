use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

const RULE: &str = "ru.orthography.technical_name_canonical_casing_expanded";
const MIXED: &str = "ru.orthography.mixed_alphabet_word";

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Checker::with_morph_lexicon(
        Corpus::load_dir(root.join("rules")).expect("corpus loads"),
        MorphLexicon::demo(),
    )
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn expanded_technical_names_get_exact_canonical_fixes() {
    let checker = checker();
    let options = strict_options();
    for (source, expected) in [
        ("Openai API вызывается через отдельный прокси.", "OpenAI"),
        ("MacOS используется на ноутбуках разработчиков.", "macOS"),
        ("IOS-клиент получает push-уведомления.", "iOS-клиент"),
        ("IpadOS поддерживается отдельной сборкой.", "iPadOS"),
        ("Opensearch индексирует журналы сервиса.", "OpenSearch"),
        ("Sqlite хранит локальную базу.", "SQLite"),
        ("Pypi публикует пакет.", "PyPI"),
        ("Fastapi обслуживает HTTP API.", "FastAPI"),
        ("Numpy обрабатывает массивы.", "NumPy"),
        ("Scipy используется для численных методов.", "SciPy"),
        ("Pyspark выполняет распределённую обработку.", "PySpark"),
        ("Webassembly загружается в браузере.", "WebAssembly"),
        ("Webgpu доступен в современном браузере.", "WebGPU"),
        ("Webgl рисует сцену на canvas.", "WebGL"),
        ("Ecmascript определяет стандарт языка.", "ECMAScript"),
        ("Oauth защищает доступ клиента.", "OAuth"),
        ("Openid используется в схеме идентификации.", "OpenID"),
        ("Pytest запускает тестовый набор.", "pytest"),
        ("Cmake генерирует файлы сборки.", "CMake"),
        ("Powershell запускает служебный скрипт.", "PowerShell"),
    ] {
        let issues = checker
            .check_with_options(source, &options)
            .expect("check succeeds")
            .into_issues();
        assert!(
            issues.iter().any(
                |issue| issue.rule_id == RULE && issue.replacement.as_deref() == Some(expected)
            ),
            "missing {source:?} -> {expected:?}: {issues:?}"
        );
    }
}

#[test]
fn canonical_names_and_literal_technical_zones_stay_quiet() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "OpenAI API вызывается через отдельный прокси.",
        "macOS и iOS поддерживаются отдельными сборками.",
        "OpenSearch, SQLite, PyPI, FastAPI, NumPy и SciPy используются в проекте.",
        "OAuth и OpenID описаны в документации.",
        "Пакет pytest запускается через скрипт.",
        "Маршрутизатор Cisco IOS обновлён до стабильной версии.",
        "В документации приведено `Openai` как буквальное значение.",
        "Путь /srv/Openai/config не должен переписываться.",
        "URL https://example.dev/Openai/docs не должен переписываться.",
        "Идентификатор Openai_API сохраняется без изменений.",
        "```text\nOpenai MacOS IOS-клиент Pytest\n```",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .expect("check succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| issue.rule_id != RULE),
            "unexpected canonical-name issue for {clean:?}: {issues:?}"
        );
    }
}

#[test]
fn curated_mixed_script_technical_names_get_exact_latin_fixes() {
    let checker = checker();
    let options = strict_options();
    for (source, expected) in [
        ("ОpenAI API отвечает стабильно.", "OpenAI"),
        ("SQLitе хранит локальную базу.", "SQLite"),
        ("PуPI публикует пакет.", "PyPI"),
    ] {
        let issues = checker
            .check_with_options(source, &options)
            .expect("check succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .any(|issue| issue.rule_id == MIXED
                    && issue.replacement.as_deref() == Some(expected)),
            "missing mixed-script fix {source:?} -> {expected:?}: {issues:?}"
        );
    }
}

#[test]
fn arbitrary_brand_and_package_names_are_not_canonicalized() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "Пакет fastapi установлен в отдельное окружение.",
        "Пакет FoobarJS подключён только в тестовом проекте.",
        "OpenaiKit — внутреннее имя неизвестного пакета.",
        "MacOSoft — имя внутреннего продукта команды.",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .expect("check succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| issue.rule_id != RULE),
            "unexpected canonicalization of arbitrary technical name {clean:?}: {issues:?}"
        );
    }
}
