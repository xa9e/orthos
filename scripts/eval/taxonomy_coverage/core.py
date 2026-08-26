@dataclass(frozen=True)
class RuleInfo:
    rule_id: str
    domain: str
    status: str
    rule_family: str
    source_file: str


def _scalar(value: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in {'"', "'"}:
        return value[1:-1]
    return value


def load_rule_inventory(rules_dir: Path) -> dict[str, RuleInfo]:
    """Extract only stable top-level rule metadata without requiring a YAML dependency."""
    inventory: dict[str, RuleInfo] = {}
    for path in sorted(rules_dir.rglob("*.yaml")):
        in_rules = False
        current: dict[str, str] | None = None

        def commit() -> None:
            nonlocal current
            if not current or not current.get("id"):
                return
            rule_id = current["id"]
            inventory[rule_id] = RuleInfo(
                rule_id=rule_id,
                domain=current.get("domain", ""),
                status=current.get("status", ""),
                rule_family=current.get("rule_family", ""),
                source_file=str(path),
            )

        for line in path.read_text(encoding="utf-8").splitlines():
            if line == "rules:":
                in_rules = True
                continue
            if not in_rules:
                continue
            match = re.match(r"^- id:\s*(.+?)\s*$", line)
            if match:
                commit()
                current = {"id": _scalar(match.group(1))}
                continue
            if current:
                field = re.match(r"^  (domain|status|rule_family):\s*(.*?)\s*$", line)
                if field:
                    current[field.group(1)] = _scalar(field.group(2))
        commit()
    return inventory


def load_taxonomy(path: Path) -> dict[str, Any]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict) or not isinstance(raw.get("families"), list):
        raise ValueError(f"{path}: taxonomy must contain a families list")
    ids = [family.get("id") for family in raw["families"] if isinstance(family, dict)]
    if any(not isinstance(family_id, str) or not family_id for family_id in ids):
        raise ValueError(f"{path}: every family needs a non-empty string id")
    if len(ids) != len(set(ids)):
        raise ValueError(f"{path}: duplicate task family ids")
    return raw


def discover_inputs(inputs: Sequence[Path], input_dirs: Sequence[Path]) -> list[Path]:
    found = list(inputs)
    for directory in input_dirs:
        found.extend(directory.rglob("*.jsonl"))
    unique = {str(path.resolve()): path for path in found if path.is_file()}
    return [unique[key] for key in sorted(unique)]


def load_records(paths: Sequence[Path]) -> list[dict[str, Any]]:
    records: list[dict[str, Any]] = []
    for path in paths:
        with path.open(encoding="utf-8") as handle:
            for line_number, line in enumerate(handle, 1):
                if not line.strip():
                    continue
                try:
                    record = json.loads(line)
                except json.JSONDecodeError as error:
                    raise ValueError(f"{path}:{line_number}: invalid JSON: {error.msg}") from error
                if not isinstance(record, dict):
                    raise ValueError(f"{path}:{line_number}: JSONL record must be an object")
                record = dict(record)
                record["__coverage_source_file"] = str(path)
                record["__coverage_line"] = line_number
                records.append(record)
    return records


def _labels(record: Mapping[str, Any]) -> list[str]:
    raw = record.get("labels", [])
    if not isinstance(raw, list):
        return []
    return [str(value).strip() for value in raw if str(value).strip()]


def _string_list(value: Any) -> list[str]:
    if not isinstance(value, list):
        return []
    return [item for item in value if isinstance(item, str) and item]


def rule_references(record: Mapping[str, Any]) -> tuple[set[str], set[str]]:
    """Return explicit positive and precision/control rule references for one case."""
    positive: set[str] = set()
    control: set[str] = set()
    metadata = record.get("metadata")
    if isinstance(metadata, Mapping):
        positive.update(_string_list(metadata.get("expected_rule_ids")))
    expectations = record.get("expectations")
    if isinstance(expectations, Mapping):
        positive.update(_string_list(expectations.get("input_must_trigger")))
        control.update(_string_list(expectations.get("input_must_not_trigger")))
        control.update(_string_list(expectations.get("correction_silent_rules")))
    return positive, control


def case_polarity(record: Mapping[str, Any]) -> str:
    """Infer source-case role from existing benchmark contracts, without metric math."""
    metadata = record.get("metadata")
    if isinstance(metadata, Mapping) and "expected_rule_ids" in metadata:
        exact = _string_list(metadata.get("expected_rule_ids"))
        if exact:
            return "positive"
        if isinstance(metadata.get("expected_rule_ids"), list):
            return "clean_control"

    positive_refs, _ = rule_references(record)
    if positive_refs:
        return "positive"

    labels = " ".join(_labels(record)).casefold()
    if "clean-reference" in labels or "false positive" in labels or "hard negative" in labels:
        return "clean_control"

    source = record.get("input")
    correction = record.get("correction")
    if isinstance(source, str) and isinstance(correction, str):
        if source != correction:
            return "positive"
        return "clean_control"
    if record.get("edits"):
        return "positive"
    return "unclassified"


def _compile(patterns: Iterable[str]) -> list[re.Pattern[str]]:
    return [re.compile(pattern, re.IGNORECASE) for pattern in patterns]


def _matches(value: str, patterns: Sequence[re.Pattern[str]]) -> bool:
    return any(pattern.search(value) for pattern in patterns)


def _family_matchers(taxonomy: Mapping[str, Any]) -> dict[str, dict[str, Any]]:
    result: dict[str, dict[str, Any]] = {}
    for family in taxonomy["families"]:
        result[family["id"]] = {
            "label": _compile(family.get("label_patterns", [])),
            "rule": _compile(family.get("rule_patterns", [])),
            "rule_exclude": _compile(family.get("rule_exclude_patterns", [])),
            "metadata_keys": tuple(family.get("metadata_keys", [])),
            "assign_clean_controls": bool(family.get("assign_clean_controls", False)),
        }
    return result


def rule_matches_family(rule_id: str, matcher: Mapping[str, Any]) -> bool:
    if not matcher["rule"] or not _matches(rule_id, matcher["rule"]):
        return False
    return not _matches(rule_id, matcher["rule_exclude"])


def case_families(
    record: Mapping[str, Any], polarity: str, matchers: Mapping[str, Mapping[str, Any]]
) -> set[str]:
    labels = _labels(record)
    positive_refs, control_refs = rule_references(record)
    refs = positive_refs | control_refs
    metadata = record.get("metadata") if isinstance(record.get("metadata"), Mapping) else {}
    families: set[str] = set()
    for family_id, matcher in matchers.items():
        if any(_matches(label, matcher["label"]) for label in labels):
            families.add(family_id)
            continue
        if any(rule_matches_family(rule_id, matcher) for rule_id in refs):
            families.add(family_id)
            continue
        if any(key in metadata for key in matcher["metadata_keys"]):
            families.add(family_id)
            continue
        if matcher["assign_clean_controls"] and polarity == "clean_control":
            families.add(family_id)
    return families
