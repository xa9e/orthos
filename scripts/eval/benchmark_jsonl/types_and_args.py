@dataclass(frozen=True)
class CheckResult:
    issue_count: int
    rule_ids: tuple[str, ...]
    issues: tuple[dict[str, Any], ...]


@dataclass
class RuntimeStats:
    checker_invocations: int = 0
    checker_seconds: float = 0.0

    def observe_checker_call(self, elapsed_seconds: float) -> None:
        self.checker_invocations += 1
        self.checker_seconds += elapsed_seconds

    def as_report(self, total_seconds: float) -> dict[str, Any]:
        return {
            "total_seconds": round(total_seconds, 6),
            "checker_seconds": round(self.checker_seconds, 6),
            "checker_invocations": self.checker_invocations,
            "avg_checker_ms": round(rate(self.checker_seconds * 1000, self.checker_invocations), 3),
        }


def probability_arg(value: str) -> float:
    try:
        parsed = float(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(f"expected a number in [0, 1], got {value!r}") from error
    if not 0.0 <= parsed <= 1.0:
        raise argparse.ArgumentTypeError(f"expected a number in [0, 1], got {value!r}")
    return parsed


def nonnegative_float_arg(value: str) -> float:
    try:
        parsed = float(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(f"expected a non-negative number, got {value!r}") from error
    if parsed < 0.0:
        raise argparse.ArgumentTypeError(f"expected a non-negative number, got {value!r}")
    return parsed


def positive_int_arg(value: str) -> int:
    try:
        parsed = int(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(f"expected an integer >= 1, got {value!r}") from error
    if parsed < 1:
        raise argparse.ArgumentTypeError(f"expected an integer >= 1, got {value!r}")
    return parsed


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="Normalized JSONL file")
    parser.add_argument("--rules", default=Path("rules"), type=Path, help="Rules directory for orthos")
    parser.add_argument("--morph-lexicon", type=Path, help="Optional morphology TSV")
    parser.add_argument("--limit", type=int, help="Evaluate only the first N JSONL records")
    parser.add_argument("--mode", choices=("per-record", "batch", "isolated-batch"), default="per-record")
    parser.add_argument(
        "--batch-size",
        type=int,
        default=500,
        help="Maximum records per checker invocation in batch or isolated-batch mode (default: 500).",
    )
    parser.add_argument(
        "--isolated-protocol",
        choices=("jsonl", "legacy-lines"),
        default="jsonl",
        help="Transport for isolated-batch: check-jsonl v1 (default, multiline-safe) or legacy check-lines fallback.",
    )
    parser.add_argument(
        "--no-deduplicate-documents",
        action="store_true",
        help="Evaluate source and target passes separately in isolated JSONL mode, including repeated documents.",
    )
    parser.add_argument(
        "--checker-bin",
        type=Path,
        help="Path to compiled orthos-compatible binary. If omitted, uses `cargo run --quiet -- check`.",
    )
    parser.add_argument(
        "--profile",
        default="default",
        choices=("default", "chat", "strict", "typography-only", "grammar-research"),
        help="orthos rule profile forwarded to `check`.",
    )
    parser.add_argument(
        "--checker-arg",
        action="append",
        default=[],
        help="Additional argument forwarded to `check`; repeat for each argument, e.g. --checker-arg --status=implemented.",
    )
    parser.add_argument(
        "--examples-per-rule",
        type=int,
        default=5,
        help="Maximum representative records stored for each fired rule (default: 5; 0 disables).",
    )
    parser.add_argument(
        "--audit-expectations",
        type=Path,
        help="Optional TSV mapping record_id + rule_id to audited diagnostic verdicts.",
    )
    parser.add_argument(
        "--gate-config",
        type=Path,
        help="Optional versioned JSON file with release-gate thresholds/pins; explicit CLI gate flags override threshold values.",
    )
    parser.add_argument(
        "--enforce-exact-expectations",
        action="store_true",
        help="Fail unless every record has exact expected_rule_ids, all source expectations match, and corrected targets are quiet.",
    )
    parser.add_argument(
        "--enforce-partial-rule-contract",
        action="store_true",
        help="Require at least one declared rule obligation and enforce all of them; ignore unspecified rules.",
    )
    parser.add_argument(
        "--gate-min-examples",
        type=positive_int_arg,
        help="Fail unless at least N records were evaluated.",
    )
    parser.add_argument(
        "--gate-min-dirty-examples",
        type=positive_int_arg,
        help="Fail unless at least N dirty source records contribute to recall metrics.",
    )
    parser.add_argument(
        "--gate-min-recall-proxy",
        type=probability_arg,
        help="Fail unless source detection recall proxy is at least this value in [0,1].",
    )
    parser.add_argument(
        "--gate-min-precision-proxy",
        type=probability_arg,
        help="Fail unless source detection precision proxy is at least this value in [0,1].",
    )
    parser.add_argument(
        "--gate-min-f0-5-proxy",
        type=probability_arg,
        help="Fail unless source detection F0.5 proxy is at least this value in [0,1].",
    )
    parser.add_argument(
        "--gate-max-fp-diagnostics-per-1000-target-tokens",
        type=nonnegative_float_arg,
        help="Fail when corrected-target diagnostics per 1,000 tokens exceed this ceiling.",
    )
    parser.add_argument(
        "--gate-max-fp-target-sentence-rate",
        type=probability_arg,
        help="Fail when the corrected-target sentence false-positive rate exceeds this value in [0,1].",
    )
    parser.add_argument(
        "--diagnostic-dump-dir",
        type=Path,
        help="Optional directory for complete occurrence-level tp.jsonl/fn.jsonl/fp.jsonl and by-rule.csv dumps.",
    )
    parser.add_argument("--output", type=Path, help="Optional JSON report path")
    parser.add_argument(
        "--summary-markdown",
        type=Path,
        help="Optional human-readable Markdown breakdown path.",
    )
    return parser.parse_args()


def checker_base_command(args: argparse.Namespace, subcommand: str = "check") -> list[str]:
    if args.checker_bin:
        return [str(args.checker_bin), subcommand]
    return ["cargo", "run", "--quiet", "--", subcommand]


def append_checker_configuration(cmd: list[str], args: argparse.Namespace) -> list[str]:
    cmd += ["--rules", str(args.rules), "--profile", args.profile]
    if args.morph_lexicon:
        cmd += ["--morph-lexicon", str(args.morph_lexicon)]
    cmd.extend(args.checker_arg)
    return cmd


def checker_command_for_file(path: Path, args: argparse.Namespace) -> list[str]:
    cmd = checker_base_command(args) + [str(path), "--format", "json"]
    return append_checker_configuration(cmd, args)


def checker_command_for_lines_file(path: Path, args: argparse.Namespace) -> list[str]:
    cmd = checker_base_command(args, "check-lines") + [str(path)]
    return append_checker_configuration(cmd, args)


def checker_command_for_jsonl(args: argparse.Namespace) -> list[str]:
    return append_checker_configuration(checker_base_command(args, "check-jsonl"), args)


def shell_join(command: Sequence[str]) -> str:
    return " ".join(shlex.quote(part) for part in command)
