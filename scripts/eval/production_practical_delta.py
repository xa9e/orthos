"""Compare embedded rules of independent release binaries on the same practical data."""
import argparse
import hashlib
import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
if not __package__:
    sys.path.insert(0, str(ROOT))
from scripts.eval.production_ne import Case, byte_span, decode_issues
from scripts.eval.production_p2 import preview_fixes
from scripts.eval.suite_orchestration.audit import _dirty_evidence
MANIFEST = ROOT / "testdata/fixtures/eval/practical-suite.manifest.json"


def cases():
    records = {}
    for sl in json.loads(MANIFEST.read_text(encoding="utf-8"))["slices"]:
        for line in (ROOT / sl["path"]).read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            v = json.loads(line)
            assert v["id"] not in records
            records[v["id"]] = v
    return records


def pack(issues, name, source):
    # Ignore display strings; preserve decisions, replacements and review authority.
    result = []
    for i in issues:
        span = byte_span(name, source.encode(), i)
        proof = i.get("proof") or {}
        conflict = proof.get("conflict") or {}
        facts = {v["key"]: v["value"] for v in proof.get("facts", [])}
        result.append((i["rule_id"], span, i.get("replacement"), i["severity"], conflict.get("kind"),
                       tuple(conflict.get("expected") or []), facts.get("edit_policy")))
    return sorted(result, key=repr)


def run(binary, cache, profile, records):
    flags = ["--no-config", "--profile", profile, "--require-production", "--require-indexes",
             "--require-release", "morph-cache-v2", "--morph-lexicon", str(cache)]
    env = dict(os.environ)
    env.pop("ORTHOS_HOME", None)

    def invoke(*cmd, requests=None):
        return subprocess.check_output([binary, *cmd], env=env, input=requests, text=True,
                                       encoding="utf-8", timeout=180)
    cs = [Case(i, v["dataset"], v["input"]) for i, v in records.items()]
    req = "".join(json.dumps({"version": 1, "id": c.id, "text": c.text}, ensure_ascii=False) + "\n" for c in cs)
    answers = decode_issues(cs, invoke("check-jsonl", *flags, requests=req))
    packed = {c.id: pack(answers[c.id], c.id, c.text) for c in cs}
    auto = preview_fixes(cs, invoke, *flags)["applied"]
    return packed, auto


def texts(c):
    src = c["input"]
    return set(c.get("targets", [])) | {x for x in [c.get("correction")] if x and x != src}


def compare(records, base, new):
    bd, bf = base
    nd, nf = new
    changed = {}
    totals = Counter(total=len(records), old_bulk=len(bf), new_bulk=len(nf))
    for i, row in records.items():
        source = row["input"]
        gold = texts(row)
        clean = not _dirty_evidence(row)
        old, after = bd[i], nd[i]
        if clean:
            totals.update(["clean"])
            if not old and after:
                totals.update(["new_clean_issue"])
            if old and not after:
                totals.update(["clean_now_quiet"])
        if (old == after and bf.get(i) == nf.get(i)):
            continue
        auto = "same"
        if bf.get(i) != nf.get(i):
            auto = "removed" if i not in nf else (
                "gold" if nf[i] in {hashlib.sha256(s.encode()).hexdigest() for s in gold}
                else "changed_not_gold"
            )
            totals.update([f"auto_{auto}"])
        changed[i] = dict(source=source, clean=clean, before=old, after=after, gold=sorted(gold),
                          bulk=auto)
    return {"totals": totals, "changed": changed}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline")
    p.add_argument("candidate")
    p.add_argument("cache", type=Path)
    p.add_argument("--profile", action="append", choices=["chat", "strict", "default"])
    a = p.parse_args()
    rs = cases()
    out = {}
    for profile in a.profile or ["chat", "strict"]:
        old, new = [run(x, a.cache, profile, rs) for x in [a.baseline, a.candidate]]
        out[profile] = compare(rs, old, new)
    out["binary_sha256"] = {
        name: hashlib.sha256(Path(path).read_bytes()).hexdigest()
        for name, path in (("baseline", a.baseline), ("candidate", a.candidate))
    }
    print(json.dumps(out, indent=2, ensure_ascii=False))
