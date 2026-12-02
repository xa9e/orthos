def per_record_results(texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats) -> list[CheckResult]:
    results: list[CheckResult] = []
    for text in texts:
        issues = run_checker_on_text(text, args, runtime)
        results.append(summarize_issues(issues))
    return results


def batch_results(texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats) -> list[CheckResult]:
    if not texts:
        return []
    if args.batch_size < 1:
        raise ValueError("--batch-size must be at least 1")

    results: list[CheckResult] = []
    for start in range(0, len(texts), args.batch_size):
        batch = texts[start : start + args.batch_size]
        joined = "\n".join(one_line(text) for text in batch)
        issues = run_checker_on_text(joined, args, runtime)
        by_line: dict[int, list[dict[str, Any]]] = defaultdict(list)
        for issue in issues:
            line = int(issue.get("start", {}).get("line", 1))
            by_line[line].append(issue)
        results.extend(summarize_issues(by_line.get(index, [])) for index in range(1, len(batch) + 1))
    return results



def isolated_batch_results(
    texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats
) -> list[CheckResult]:
    if not texts:
        return []
    if args.batch_size < 1:
        raise ValueError("--batch-size must be at least 1")
    if args.isolated_protocol == "jsonl":
        results: list[CheckResult] = []
        for start in range(0, len(texts), args.batch_size):
            rows = run_checker_on_jsonl(texts[start : start + args.batch_size], args, runtime)
            results.extend(summarize_issues(issues) for issues in rows)
        return results
    return isolated_batch_legacy_lines(texts, args, runtime)


def deduplicated_isolated_results(
    sources: Sequence[str], targets: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats
) -> tuple[list[CheckResult], list[CheckResult]]:
    # JSONL v1 requests are independent documents. Reuse only byte-identical
    # surfaces under the same checker configuration, never normalized text.
    unique = list(dict.fromkeys([*sources, *targets]))
    checked = isolated_batch_results(unique, args, runtime)
    if len(checked) != len(unique):
        raise RuntimeError("checker result count does not match unique document count")
    by_text = dict(zip(unique, checked))
    return [by_text[text] for text in sources], [by_text[text] for text in targets]


def isolated_batch_legacy_lines(
    texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats
) -> list[CheckResult]:
    results: list[CheckResult] = []
    pending_single_line: list[str] = []

    def flush_single_line_batch() -> None:
        if not pending_single_line:
            return
        rows = run_checker_on_lines(pending_single_line, args, runtime)
        results.extend(summarize_issues(issues) for issues in rows)
        pending_single_line.clear()

    for text in texts:
        if "\n" in text or "\r" in text:
            flush_single_line_batch()
            results.append(summarize_issues(run_checker_on_text(text, args, runtime)))
            continue
        pending_single_line.append(text)
        if len(pending_single_line) >= args.batch_size:
            flush_single_line_batch()
    flush_single_line_batch()
    return results

def label_domains(labels: Sequence[str]) -> set[str]:
    domains: set[str] = set()
    joined = " ".join(labels).casefold()
    if any(token in joined for token in ("punct", "comma", "запят", "пункт")):
        domains.add("punctuation")
    if any(token in joined for token in ("spell", "ortho", "орф", "spelling", "hyphen", "space", "не", "жи", "ши")):
        domains.add("orthography")
    if any(
        token in joined
        for token in (
            "grammar",
            "morph",
            "syntax",
            "agr",
            "gov",
            "prep",
            "case",
            "num",
            "грам",
            "синтак",
        )
    ):
        domains.add("grammar")
    if "semantics" in joined or "lex" in joined or "style" in joined:
        domains.add("style")
    return domains


def rule_domain(rule_id: str) -> str:
    if ".punctuation." in rule_id:
        return "punctuation"
    if ".orthography." in rule_id or ".typography." in rule_id:
        return "orthography"
    if ".grammar." in rule_id or ".syntax." in rule_id:
        return "grammar"
    if ".style." in rule_id:
        return "style"
    return "unknown"


def labels_for_record(record: MappingLike) -> list[str]:
    labels = [clean_text(label) for label in record.get("labels", [])]
    labels = [label for label in labels if label]
    return labels or ["__unlabeled__"]


def count_issues_by_dataset_label(records: Sequence[MappingLike], results: Sequence[CheckResult]) -> dict[str, int]:
    counts: Counter[str] = Counter()
    for record, result in zip(records, results):
        for label in labels_for_record(record):
            counts[label] += result.issue_count
    return dict(sorted(counts.items()))


def count_detected_records_by_dataset_label(records: Sequence[MappingLike], results: Sequence[CheckResult]) -> dict[str, int]:
    counts: Counter[str] = Counter()
    for record, result in zip(records, results):
        if result.issue_count == 0:
            continue
        for label in labels_for_record(record):
            counts[label] += 1
    return dict(sorted(counts.items()))


def rate(numerator: float, denominator: float) -> float:
    if denominator == 0:
        return 0.0
    return numerator / denominator


def fbeta(precision: float | None, recall: float | None, beta: float = 0.5) -> float | None:
    if precision is None or recall is None:
        return None
    if precision == 0 and recall == 0:
        return 0.0
    beta2 = beta * beta
    return (1 + beta2) * precision * recall / ((beta2 * precision) + recall)


def rounded_or_none(value: float | None, ndigits: int = 6) -> float | None:
    return None if value is None else round(value, ndigits)


def _ratio_or_none(numerator: float, denominator: float) -> float | None:
    return None if denominator == 0 else numerator / denominator


def binary_confusion_metrics(tp: int, fp: int, fn: int, tn: int | None) -> dict[str, Any]:
    """Return strict binary metrics, preserving undefined denominators as null.

    ``tn=None`` means the evaluation contract does not enumerate negative
    opportunities. In that case TN-dependent metrics are intentionally null.
    """
    counts = (tp, fp, fn) if tn is None else (tp, fp, fn, tn)
    if any(value < 0 for value in counts):
        raise ValueError("confusion-matrix counts must be non-negative")

    precision = _ratio_or_none(tp, tp + fp)
    recall = _ratio_or_none(tp, tp + fn)
    fnr = _ratio_or_none(fn, tp + fn)
    f1 = fbeta(precision, recall, beta=1.0)
    f0_5 = fbeta(precision, recall, beta=0.5)

    specificity = fpr = balanced_accuracy = accuracy = mcc = None
    if tn is not None:
        specificity = _ratio_or_none(tn, tn + fp)
        fpr = _ratio_or_none(fp, tn + fp)
        if recall is not None and specificity is not None:
            balanced_accuracy = (recall + specificity) / 2
        accuracy = _ratio_or_none(tp + tn, tp + fp + fn + tn)
        mcc_denominator_product = (tp + fp) * (tp + fn) * (tn + fp) * (tn + fn)
        if mcc_denominator_product:
            mcc = ((tp * tn) - (fp * fn)) / math.sqrt(mcc_denominator_product)

    return {
        "tp": tp,
        "fp": fp,
        "fn": fn,
        "tn": tn,
        "precision": rounded_or_none(precision),
        "recall": rounded_or_none(recall),
        "sensitivity": rounded_or_none(recall),
        "specificity": rounded_or_none(specificity),
        "fpr": rounded_or_none(fpr),
        "fnr": rounded_or_none(fnr),
        "f1": rounded_or_none(f1),
        "f0_5": rounded_or_none(f0_5),
        "balanced_accuracy": rounded_or_none(balanced_accuracy),
        "accuracy": rounded_or_none(accuracy),
        "mcc": rounded_or_none(mcc),
    }


def truncate_text(text: str, limit: int = MAX_EXAMPLE_TEXT) -> str:
    text = one_line(text)
    if len(text) <= limit:
        return text
    return text[: limit - 1] + "…"
