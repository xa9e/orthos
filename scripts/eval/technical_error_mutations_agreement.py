from __future__ import annotations

import re


def replace_first(pattern: str, replacement: str, text: str, *, flags: int = 0) -> str | None:
    updated, count = re.subn(pattern, replacement, text, count=1, flags=flags)
    return updated if count == 1 and updated != text else None


def break_mixed_english_russian_head_agreement(text: str) -> str | None:
    replacements = [
        (r"\bread-only режим доступен\b", "read-only режим доступна"),
        (r"\bbest-effort стратегия выбрана\b", "best-effort стратегия выбран"),
        (r"\bblue-green схема выбрана\b", "blue-green схема выбран"),
        (r"\bwrite-through кэш заполнен\b", "write-through кэш заполнена"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text, flags=re.IGNORECASE)
        if mutated is not None:
            return mutated
    return None


def break_verb_government(text: str) -> str | None:
    replacements = [
        (r"\bуправляет воркером\b", "управляет воркер"),
        (r"\bследует документации\b", "следует документацию"),
        (r"\bсоответствует контракту\b", "соответствует контракт"),
        (r"\bработает с базой\b", "работает с база"),
        (r"\bлежит в базе\b", "лежит в база"),
        (r"\bнаходится в базе\b", "находится в база"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text, flags=re.IGNORECASE)
        if mutated is not None:
            return mutated
    return None


def break_kafka_ops_agreement(text: str) -> str | None:
    replacements = [
        (r"\bКонсьюмер запущен\b", "Консьюмер запущена"),
        (r"\bконсьюмер запущен\b", "консьюмер запущена"),
        (r"\bПродюсер настроен\b", "Продюсер настроена"),
        (r"\bпродюсер настроен\b", "продюсер настроена"),
        (r"\bТаймаут увеличен\b", "Таймаут увеличена"),
        (r"\bтаймаут увеличен\b", "таймаут увеличена"),
        (r"\bДжоба завершена\b", "Джоба завершён"),
        (r"\bджоба завершена\b", "джоба завершён"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_status_predicate_agreement(text: str) -> str | None:
    replacements = [
        (r"\bЛоги записаны\b", "Логи записан"),
        (r"\bлоги записаны\b", "логи записан"),
        (r"\bМетрики собраны\b", "Метрики собран"),
        (r"\bметрики собраны\b", "метрики собран"),
        (r"\bТрейсы отправлены\b", "Трейсы отправлен"),
        (r"\bтрейсы отправлены\b", "трейсы отправлен"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_developer_agreement(text: str) -> str | None:
    replacements = [
        (r"\bРеквест получен\b", "Реквест получена"),
        (r"\bреквест получен\b", "реквест получена"),
        (r"\bХендлер доступен\b", "Хендлер доступна"),
        (r"\bхендлер доступен\b", "хендлер доступна"),
        (r"\bдва воркфлоу готовы\b", "два воркфлоу готово"),
        (r"\bДва воркфлоу готовы\b", "Два воркфлоу готово"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_infrastructure_agreement(text: str) -> str | None:
    replacements = [
        (r"\bАртефакт создан\b", "Артефакт создана"),
        (r"\bартефакт создан\b", "артефакт создана"),
        (r"\bСертификат готов\b", "Сертификат готова"),
        (r"\bсертификат готов\b", "сертификат готова"),
        (r"\bРоутер настроен\b", "Роутер настроена"),
        (r"\bроутер настроен\b", "роутер настроена"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_technical_name_agreement(text: str) -> str | None:
    replacements = [
        (r"\bДва API доступны\b", "Два API доступен"),
        (r"\bдва API доступны\b", "два API доступен"),
        (r"\bДва SDK установлены\b", "Два SDK установлен"),
        (r"\bдва SDK установлены\b", "два SDK установлен"),
        (r"\bAPI доступен\b", "API доступна"),
        (r"\bRedis доступен\b", "Redis доступна"),
        (r"\bPostgreSQL запущен\b", "PostgreSQL запущена"),
        (r"\bDocker установлен\b", "Docker установлена"),
        (r"\bKubernetes настроен\b", "Kubernetes настроена"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_indeclinable_technical_agreement(text: str) -> str | None:
    replacements = [
        (r"\bДва ревью готовы\b", "Два ревью готово"),
        (r"\bдва ревью готовы\b", "два ревью готово"),
        (r"\bТри прокси доступны\b", "Три прокси доступен"),
        (r"\bтри прокси доступны\b", "три прокси доступен"),
        (r"\bРевью готово\b", "Ревью готов"),
        (r"\bревью готово\b", "ревью готов"),
        (r"\bПрокси доступен\b", "Прокси доступна"),
        (r"\bпрокси доступен\b", "прокси доступна"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def break_cloud_subject_predicate_agreement(text: str) -> str | None:
    replacements = [
        (r"\bS3-бакеты доступны\b", "S3-бакеты доступна"),
        (r"\bK8s-ноды работают\b", "K8s-ноды работает"),
        (r"\bнеймспейсы созданы\b", "неймспейсы создана"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None
