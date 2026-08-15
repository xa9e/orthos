from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Callable

from technical_error_mutations_agreement import (
    break_cloud_subject_predicate_agreement,
    break_developer_agreement,
    break_indeclinable_technical_agreement,
    break_infrastructure_agreement,
    break_kafka_ops_agreement,
    break_mixed_english_russian_head_agreement,
    break_status_predicate_agreement,
    break_technical_name_agreement,
    break_verb_government,
)

CYR = "А-Яа-яЁё"


@dataclass(frozen=True)
class Mutation:
    name: str
    rule_id: str
    apply: Callable[[str], str | None]


def replace_first(pattern: str, replacement: str, text: str, *, flags: int = 0) -> str | None:
    updated, count = re.subn(pattern, replacement, text, count=1, flags=flags)
    return updated if count == 1 and updated != text else None


def double_space(text: str) -> str | None:
    return replace_first(rf"(?<=[{CYR}]) (?=[{CYR}])", "  ", text)


def remove_space_after_comma(text: str) -> str | None:
    return replace_first(rf"(?<=[{CYR}]), (?=[{CYR}])", ",", text)


def add_space_before_comma(text: str) -> str | None:
    return replace_first(rf"(?<=[{CYR}]),(?= )", " ,", text)


def remove_adversative_comma(text: str) -> str | None:
    return replace_first(rf"(?<=[{CYR}]), (но|зато) (?=[{CYR}A-Za-z])", r" \1 ", text, flags=re.IGNORECASE)


def split_taki(text: str) -> str | None:
    return replace_first(r"\b(всё|все|так|опять|прямо)-таки\b", r"\1 таки", text, flags=re.IGNORECASE)


def split_technical_compound(text: str) -> str | None:
    prefixes = r"(?:2D|3D|4D|4K|8K|5G|IT|AI|ML|API|HTTP|HTTPS|JSON|SQL|REST|RPC|SDK|CLI|GPU|CPU|TLS|DNS|VPN|SSH|TCP|UDP|UI|UX)"
    heads = (
        r"(?:модель|графика|печать|принтер|монитор|видео|сеть|сети|специалист|специалисты|"
        r"отдел|команда|система|интерфейс|шлюз|клиент|сервер|пайплайн|процесс|разработчик|"
        r"разработчики|стек|проект|запрос|ответ|протокол|инструмент|библиотека|приложение|"
        r"агент|провайдер|драйвер|модуль)"
    )
    return replace_first(rf"\b({prefixes})-({heads})\b", r"\1 \2", text, flags=re.IGNORECASE)


def break_kafka_numeral_group(text: str) -> str | None:
    for pattern, replacement in [
        (r"\bДва ретрая\b", "Два ретрай"),
        (r"\bдва ретрая\b", "два ретрай"),
        (r"\bТри консьюмера\b", "Три консьюмер"),
        (r"\bтри консьюмера\b", "три консьюмер"),
    ]:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def join_ne_verb(text: str) -> str | None:
    verbs = r"(?:знаю|знаем|может|можем|нужно|хочу|хотим|вижу|видим|работает|отвечает|поддерживает|запускается|подключается|обновляется|собирается|публикуется|сохраняется)"
    return replace_first(rf"\bне ({verbs})\b", r"не\1", text, flags=re.IGNORECASE)


def break_technology_casing(text: str) -> str | None:
    for good, bad in [
        ("GitHub", "Github"),
        ("GitLab", "Gitlab"),
        ("JavaScript", "Javascript"),
        ("TypeScript", "Typescript"),
        ("PostgreSQL", "Postgresql"),
        ("OpenAPI", "Openapi"),
        ("GraphQL", "Graphql"),
    ]:
        match = re.search(rf"\b{re.escape(good)}\b", text)
        if match:
            return text[: match.start()] + bad + text[match.end() :]
    return None


def join_russian_measurement_unit(text: str) -> str | None:
    return replace_first(
        r"\b(\d+) (мс|мкс|нс|КБ|МБ|ГБ|кбит|Мбит|Гбит)\b",
        r"\1\2",
        text,
        flags=re.IGNORECASE,
    )


def remove_initial_gerund_comma(text: str) -> str | None:
    gerunds = r"(?:Проверив|Получив|Запустив|Перезапустив|Открыв|Выполнив|Обновив|Прочитав|Сохранив)"
    predicates = r"(?:проверьте|перезапустите|сохраните|запустите|откройте|выполните|обновите)"
    return replace_first(
        rf"\b({gerunds})([^,\n]{{0,80}}), ({predicates})\b",
        r"\1\2 \3",
        text,
    )


def remove_stable_introductory_comma(text: str) -> str | None:
    return replace_first(
        r"\b(В частности|Иными словами|Более того|Как правило), (?=[А-Яа-яЁёA-Za-z])",
        r"\1 ",
        text,
    )


def remove_explanatory_comma(text: str) -> str | None:
    return replace_first(
        r", то есть (?=[А-Яа-яЁёA-Za-z])",
        " то есть ",
        text,
    )


def remove_kak_tak_i_comma(text: str) -> str | None:
    return replace_first(
        r"\bкак ([^,\n]{1,100}), так и\b",
        r"как \1 так и",
        text,
        flags=re.IGNORECASE,
    )


def remove_predicative_subordinator_comma(text: str) -> str | None:
    return replace_first(
        r", (потому что|так что|так как) (?=[А-Яа-яЁёA-Za-z])",
        r" \1 ",
        text,
        flags=re.IGNORECASE,
    )


def remove_resultative_comma(text: str) -> str | None:
    return replace_first(
        r"(?<=[А-Яа-яЁёA-Za-z]), поэтому (?=[А-Яа-яЁёA-Za-z])",
        " поэтому ",
        text,
    )


def split_imperative_ka(text: str) -> str | None:
    return replace_first(
        r"\b(проверьте|перезапустите|запустите|откройте|выполните|обновите)-ка\b",
        r"\1 ка",
        text,
        flags=re.IGNORECASE,
    )


def remove_initial_subordinate_comma(text: str) -> str | None:
    markers = r"(?:Если|Когда)"
    explicit_then = replace_first(
        rf"\b({markers})([^,\n]{{1,100}}), то\b",
        r"\1\2 то",
        text,
    )
    if explicit_then is not None:
        return explicit_then
    predicates = r"(?:перезапустите|проверьте|откройте|выполните|обновите|используйте|попробуйте)"
    return replace_first(
        rf"\b({markers})([^,\n]{{1,100}}), ({predicates})\b",
        r"\1\2 \3",
        text,
    )


def inject_technical_token_homoglyph(text: str) -> str | None:
    variants = [
        ("CPU", "СPU"),
        ("HTTP", "НTTP"),
        ("JSON", "JSОN"),
        ("GitHub", "GitНub"),
        ("K8s", "K8с"),
    ]
    for canonical, mixed in variants:
        match = re.search(rf"\b{re.escape(canonical)}\b", text)
        if match:
            return text[: match.start()] + mixed + text[match.end() :]
    return None


def duplicate_known_cyrillic_letter(text: str) -> str | None:
    replacements = [
        (r"\bСервер\b", "Серверр"),
        (r"\bсервер\b", "серверр"),
        (r"\bСервис\b", "Сервисс"),
        (r"\bсервис\b", "сервисс"),
        (r"\bКонфиг\b", "Конфигг"),
        (r"\bконфиг\b", "конфигг"),
        (r"\bКоммит\b", "Коммитт"),
        (r"\bкоммит\b", "коммитт"),
    ]
    for pattern, replacement in replacements:
        mutated = replace_first(pattern, replacement, text)
        if mutated is not None:
            return mutated
    return None


def inject_known_homoglyph(text: str) -> str | None:
    # Restrict to words present in the built-in technical morphology so the
    # generated correction remains dictionary-proven and auto-fixable.
    candidates = (
        "сервис",
        "сервер",
        "скрипт",
        "микросервис",
        "фикс",
        "таск",
        "стенд",
        "релиз",
    )
    for word in candidates:
        match = re.search(rf"(?iu)\b{re.escape(word)}\b", text)
        if not match:
            continue
        surface = match.group(0)
        replacements = {"с": "c", "С": "C", "о": "o", "О": "O", "а": "a", "А": "A", "е": "e", "Е": "E"}
        for index, char in enumerate(surface):
            if char in replacements:
                mutated = surface[:index] + replacements[char] + surface[index + 1 :]
                return text[: match.start()] + mutated + text[match.end() :]
    return None


MUTATIONS = (
    Mutation("double-space", "ru.typography.multiple_spaces", double_space),
    Mutation("missing-space-after-comma", "ru.punctuation.missing_space_after_mark", remove_space_after_comma),
    Mutation("space-before-comma", "ru.punctuation.no_space_before_mark", add_space_before_comma),
    Mutation("missing-adversative-comma", "ru.punctuation.comma_before_adversative_conjunction_basic", remove_adversative_comma),
    Mutation("split-taki", "ru.orthography.taki_particle", split_taki),
    Mutation("split-technical-compound", "ru.orthography.written_equivalents_complex_words", split_technical_compound),
    Mutation("kafka-numeral-group", "ru.grammar.numeral_noun_agreement", break_kafka_numeral_group),
    Mutation("joined-ne-verb", "ru.orthography.ne_common_confusables", join_ne_verb),
    Mutation("technical-name-casing", "ru.orthography.technical_name_canonical_casing", break_technology_casing),
    Mutation("joined-russian-unit", "ru.typography.number_unit_spacing", join_russian_measurement_unit),
    Mutation("missing-gerund-comma", "ru.punctuation.initial_gerund_comma_basic", remove_initial_gerund_comma),
    Mutation("cloud-subject-predicate", "ru.grammar.subject_predicate_agreement_basic", break_cloud_subject_predicate_agreement),
    Mutation("indeclinable-technical-agreement", "ru.grammar.subject_predicate_agreement_basic", break_indeclinable_technical_agreement),
    Mutation("technical-name-agreement", "ru.grammar.subject_predicate_agreement_basic", break_technical_name_agreement),
    Mutation("infrastructure-agreement", "ru.grammar.subject_predicate_agreement_basic", break_infrastructure_agreement),
    Mutation("mixed-english-russian-head-agreement", "ru.grammar.subject_predicate_agreement_basic", break_mixed_english_russian_head_agreement),
    Mutation("verb-government", "ru.grammar.verb_government_basic", break_verb_government),
    Mutation("kafka-ops-agreement", "ru.grammar.subject_predicate_agreement_basic", break_kafka_ops_agreement),
    Mutation("status-predicate-agreement", "ru.grammar.subject_predicate_agreement_basic", break_status_predicate_agreement),
    Mutation("developer-agreement", "ru.grammar.subject_predicate_agreement_basic", break_developer_agreement),
    Mutation("missing-initial-subordinate-comma", "ru.punctuation.initial_subordinate_clause_comma", remove_initial_subordinate_comma),
    Mutation("split-imperative-ka", "ru.orthography.ka_particle_hyphen_seed", split_imperative_ka),
    Mutation("missing-kak-tak-i-comma", "ru.punctuation.kak_tak_i_comma_basic", remove_kak_tak_i_comma),
    Mutation("missing-predicative-subordinator-comma", "ru.punctuation.comma_before_subordinator_basic", remove_predicative_subordinator_comma),
    Mutation("missing-resultative-comma", "ru.punctuation.comma_before_resultative_connector_basic", remove_resultative_comma),
    Mutation("missing-explanatory-comma", "ru.punctuation.comma_before_explanatory_connector_basic", remove_explanatory_comma),
    Mutation("missing-stable-introductory-comma", "ru.punctuation.stable_initial_introductory_phrase_comma", remove_stable_introductory_comma),
    Mutation("technical-token-homoglyph", "ru.orthography.mixed_alphabet_word", inject_technical_token_homoglyph),
    Mutation("technical-homoglyph", "ru.orthography.mixed_alphabet_word", inject_known_homoglyph),
    Mutation("duplicated-cyrillic-letter", "ru.orthography.cyrillic_lexicon_typo_basic", duplicate_known_cyrillic_letter),
)
