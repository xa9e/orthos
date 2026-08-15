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
        "--checker-bin",
        type=Path,
        help="Path to compiled orthos-compatible binary. If omitted, uses `cargo run --quiet -- check`.",
    )
    parser.add_argument(
        "--profile",
        default="default",
        choices=("default", "strict", "typography-only", "grammar-research"),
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
        "--enforce-exact-expectations",
        action="store_true",
        help="Fail unless every record has exact expected_rule_ids, all source expectations match, and corrected targets are quiet.",
    )
    parser.add_argument("--output", type=Path, help="Optional JSON report path")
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


def shell_join(command: Sequence[str]) -> str:
    return " ".join(shlex.quote(part) for part in command)
