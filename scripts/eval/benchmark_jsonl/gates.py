GATE_CONFIG_VERSION = 1
GATE_CONFIG_THRESHOLD_KEYS = {
    "min_examples": ("gate_min_examples", positive_int_arg),
    "min_dirty_examples": ("gate_min_dirty_examples", positive_int_arg),
    "min_recall_proxy": ("gate_min_recall_proxy", probability_arg),
    "min_precision_proxy": ("gate_min_precision_proxy", probability_arg),
    "min_f0_5_proxy": ("gate_min_f0_5_proxy", probability_arg),
    "max_fp_diagnostics_per_1000_target_tokens": (
        "gate_max_fp_diagnostics_per_1000_target_tokens",
        nonnegative_float_arg,
    ),
    "max_fp_target_sentence_rate": ("gate_max_fp_target_sentence_rate", probability_arg),
}
GATE_CONFIG_META_KEYS = {
    "schema_version",
    "dataset_sha256",
    "expected_profile",
    "expected_mode",
    "expected_isolated_protocol",
    "enforce_exact_expectations",
    "enforce_partial_rule_contract",
    "exact_domains",
    "exact_rules",
}


def _validate_sha256(value: Any, path: Path) -> str:
    text = str(value).lower()
    if len(text) != 64 or any(char not in "0123456789abcdef" for char in text):
        raise ValueError(f"invalid dataset_sha256 in {path}: expected 64 lowercase/uppercase hex characters")
    return text


def _validate_exact_metric_config(
    value: Any, path: Path, config_key: str
) -> dict[str, dict[str, Any]]:
    if not isinstance(value, dict) or not value:
        raise ValueError(f"{config_key} in {path} must be a non-empty JSON object")
    validators = {
        "min_expected_rule_occurrences": positive_int_arg,
        "min_precision": probability_arg,
        "min_recall": probability_arg,
        "min_f0_5": probability_arg,
    }
    normalized: dict[str, dict[str, Any]] = {}
    for domain, raw in value.items():
        if not isinstance(domain, str) or not domain.strip():
            raise ValueError(f"{config_key} in {path} contains an empty/non-string key")
        if not isinstance(raw, dict) or not raw:
            raise ValueError(f"{config_key}.{domain} in {path} must be a non-empty JSON object")
        unknown = sorted(set(raw) - set(validators))
        if unknown:
            raise ValueError(
                f"unknown {config_key}.{domain} keys in {path}: {', '.join(unknown)}"
            )
        values: dict[str, Any] = {}
        for key, raw_value in raw.items():
            try:
                values[key] = validators[key](str(raw_value))
            except argparse.ArgumentTypeError as error:
                raise ValueError(
                    f"invalid {config_key}.{domain}.{key} in {path}: {error}"
                ) from error
        normalized[domain] = values
    return normalized


def _validate_exact_domain_config(value: Any, path: Path) -> dict[str, dict[str, Any]]:
    return _validate_exact_metric_config(value, path, "exact_domains")


def _validate_exact_rule_config(value: Any, path: Path) -> dict[str, dict[str, Any]]:
    return _validate_exact_metric_config(value, path, "exact_rules")


def apply_gate_config(args: argparse.Namespace) -> None:
    args.gate_config_data = None
    args.gate_dataset_sha256_expected = None
    args.gate_expected_profile = None
    args.gate_expected_mode = None
    args.gate_expected_isolated_protocol = None
    args.gate_exact_domains = {}
    args.gate_exact_rules = {}
    path = getattr(args, "gate_config", None)
    if path is None:
        return
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"failed to read benchmark gate config {path}: {error}") from error
    if not isinstance(payload, dict):
        raise ValueError(f"benchmark gate config {path} must contain one JSON object")
    allowed = set(GATE_CONFIG_THRESHOLD_KEYS) | GATE_CONFIG_META_KEYS
    unknown = sorted(set(payload) - allowed)
    if unknown:
        raise ValueError(f"unknown benchmark gate config keys in {path}: {', '.join(unknown)}")
    if payload.get("schema_version") != GATE_CONFIG_VERSION:
        raise ValueError(
            f"unsupported benchmark gate config schema_version in {path}: "
            f"expected {GATE_CONFIG_VERSION}, got {payload.get('schema_version')!r}"
        )

    for key, (attribute, validator) in GATE_CONFIG_THRESHOLD_KEYS.items():
        if key not in payload or getattr(args, attribute) is not None:
            continue
        try:
            setattr(args, attribute, validator(str(payload[key])))
        except argparse.ArgumentTypeError as error:
            raise ValueError(f"invalid {key} in benchmark gate config {path}: {error}") from error
    for key in ("enforce_exact_expectations", "enforce_partial_rule_contract"):
        if key in payload:
            if not isinstance(payload[key], bool):
                raise ValueError(f"{key} in {path} must be a JSON boolean")
            if payload[key]:
                setattr(args, key, True)
    if "dataset_sha256" in payload:
        args.gate_dataset_sha256_expected = _validate_sha256(payload["dataset_sha256"], path)
    if "expected_profile" in payload:
        profile = payload["expected_profile"]
        if profile not in {"default", "chat", "strict", "typography-only", "grammar-research"}:
            raise ValueError(f"invalid expected_profile in benchmark gate config {path}: {profile!r}")
        args.gate_expected_profile = profile
    if "expected_mode" in payload:
        mode = payload["expected_mode"]
        if mode not in {"per-record", "isolated-batch", "batch"}:
            raise ValueError(f"invalid expected_mode in benchmark gate config {path}: {mode!r}")
        args.gate_expected_mode = mode
    if "expected_isolated_protocol" in payload:
        protocol = payload["expected_isolated_protocol"]
        if protocol not in {"jsonl", "legacy-lines"}:
            raise ValueError(
                f"invalid expected_isolated_protocol in benchmark gate config {path}: {protocol!r}"
            )
        args.gate_expected_isolated_protocol = protocol
    if "exact_domains" in payload:
        args.gate_exact_domains = _validate_exact_domain_config(payload["exact_domains"], path)
    if "exact_rules" in payload:
        args.gate_exact_rules = _validate_exact_rule_config(payload["exact_rules"], path)
    args.gate_config_data = payload


def exact_regression_failures(report: MappingLike) -> list[str]:
    exact = report.get("source_exact_rule_expectations")
    if not isinstance(exact, Mapping):
        return ["no metadata.expected_rule_ids expectations were found"]
    failures: list[str] = []
    if exact.get("evaluated_records") != report.get("examples"):
        failures.append(
            f"only {exact.get('evaluated_records')} of {report.get('examples')} records have exact expectations"
        )
    if exact.get("fully_matched_records") != exact.get("evaluated_records"):
        failures.append(
            f"{exact.get('evaluated_records', 0) - exact.get('fully_matched_records', 0)} source records mismatch exact rule expectations"
        )
    if report.get("target_diagnostics") != 0:
        failures.append(f"corrected targets produced {report.get('target_diagnostics')} diagnostics")
    return failures


def _gate_check(metric: str, actual: Any, threshold: Any, comparator: str) -> dict[str, Any]:
    if actual is None:
        return {
            "metric": metric,
            "actual": None,
            "threshold": threshold,
            "comparator": comparator,
            "passed": False,
            "reason": "metric unavailable for this dataset slice",
        }
    if comparator == ">=":
        passed = actual >= threshold
    elif comparator == "<=":
        passed = actual <= threshold
    elif comparator == "==":
        passed = actual == threshold
    else:
        raise ValueError(f"unsupported gate comparator: {comparator}")
    return {
        "metric": metric,
        "actual": actual,
        "threshold": threshold,
        "comparator": comparator,
        "passed": passed,
    }



def benchmark_gate_report(report: MappingLike, args: argparse.Namespace) -> dict[str, Any]:
    specs = [
        ("examples", getattr(args, "gate_min_examples", None), ">="),
        ("expected_dirty_examples", getattr(args, "gate_min_dirty_examples", None), ">="),
        ("source_detection_recall_proxy", getattr(args, "gate_min_recall_proxy", None), ">="),
        ("source_detection_precision_proxy", getattr(args, "gate_min_precision_proxy", None), ">="),
        ("source_detection_f0_5_proxy", getattr(args, "gate_min_f0_5_proxy", None), ">="),
        (
            "false_positive_diagnostics_per_1000_target_tokens",
            getattr(args, "gate_max_fp_diagnostics_per_1000_target_tokens", None),
            "<=",
        ),
        (
            "false_positive_target_sentence_rate",
            getattr(args, "gate_max_fp_target_sentence_rate", None),
            "<=",
        ),
    ]
    checks = [
        _gate_check(metric, report.get(metric), threshold, comparator)
        for metric, threshold, comparator in specs
        if threshold is not None
    ]
    if getattr(args, "enforce_partial_rule_contract", False):
        contract = report.get("partial_rule_contract")
        # An unannotated slice must not pass by having zero failures.
        violations = len(contract["failures"]) if contract and contract["evaluated_records"] else None
        checks.append(_gate_check("partial_rule_contract.failed_obligations", violations, 0, "=="))
    expected_hash = getattr(args, "gate_dataset_sha256_expected", None)
    if expected_hash is not None:
        checks.append(_gate_check("dataset_sha256", report["configuration"]["dataset_sha256"], expected_hash, "=="))
    expected_profile = getattr(args, "gate_expected_profile", None)
    if expected_profile is not None:
        checks.append(_gate_check("profile", report["configuration"]["profile"], expected_profile, "=="))
    expected_mode = getattr(args, "gate_expected_mode", None)
    if expected_mode is not None:
        checks.append(_gate_check("mode", report["mode"], expected_mode, "=="))
    expected_protocol = getattr(args, "gate_expected_isolated_protocol", None)
    if expected_protocol is not None:
        checks.append(
            _gate_check(
                "isolated_protocol",
                report["configuration"]["isolated_protocol"],
                expected_protocol,
                "==",
            )
        )

    exact_report = report.get("source_exact_rule_expectations")
    exact_by_domain = exact_report.get("by_domain", {}) if isinstance(exact_report, Mapping) else {}
    domain_metric_map = {
        "min_expected_rule_occurrences": "expected_rule_occurrences",
        "min_precision": "rule_precision",
        "min_recall": "rule_recall",
        "min_f0_5": "rule_f0_5",
    }
    for domain, requirements in getattr(args, "gate_exact_domains", {}).items():
        metrics = exact_by_domain.get(domain, {})
        for requirement, threshold in requirements.items():
            metric = domain_metric_map[requirement]
            checks.append(
                _gate_check(
                    f"exact_domain.{domain}.{metric}",
                    metrics.get(metric),
                    threshold,
                    ">=",
                )
            )

    exact_by_rule = exact_report.get("by_rule", {}) if isinstance(exact_report, Mapping) else {}
    for rule_id, requirements in getattr(args, "gate_exact_rules", {}).items():
        metrics = exact_by_rule.get(rule_id, {})
        for requirement, threshold in requirements.items():
            metric = domain_metric_map[requirement]
            checks.append(
                _gate_check(
                    f"exact_rule.{rule_id}.{metric}",
                    metrics.get(metric),
                    threshold,
                    ">=",
                )
            )

    failures = []
    for check in checks:
        if check["passed"]:
            continue
        if check.get("reason"):
            failures.append(
                f"{check['metric']} unavailable; required {check['comparator']} {check['threshold']}"
            )
        else:
            failures.append(
                f"{check['metric']}={check['actual']} does not satisfy {check['comparator']} {check['threshold']}"
            )

    exact_failures: list[str] = []
    if getattr(args, "enforce_exact_expectations", False):
        exact_failures = exact_regression_failures(report)
        failures.extend(f"exact expectations: {failure}" for failure in exact_failures)

    enabled = bool(checks) or bool(getattr(args, "enforce_exact_expectations", False))
    return {
        "enabled": enabled,
        "passed": not failures,
        "config_path": str(args.gate_config) if getattr(args, "gate_config", None) else None,
        "checks": checks,
        "exact_expectations_enforced": bool(getattr(args, "enforce_exact_expectations", False)),
        "exact_expectation_failures": exact_failures,
        "failures": failures,
    }
