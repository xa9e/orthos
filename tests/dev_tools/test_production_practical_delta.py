import hashlib

from scripts.eval.production_practical_delta import cases, compare, pack


def checksum(text):
    return hashlib.sha256(text.encode()).hexdigest()


def test_manifest_population_matches_published_v0_7_fixture():
    rows = cases()
    assert len(rows) == 2224
    assert len({r["dataset"] for r in rows.values()}) >= 30


def test_rejected_automatic_edit_separate_from_available_editor_suggestion():
    bad, gold = "Он вернулась.", "Он вернулся."
    record = {"input": bad, "correction": gold, "targets": [gold]}
    span = {"start": len("Он ".encode()), "end": len(bad.removesuffix(".").encode())}
    issue = {"rule_id": "ru.grammar.example", "severity": "warning", "span": span, "replacement": "вернулся"}
    old = pack([issue], "t", bad)
    review = {"facts": [{"key": "edit_policy", "value": "review_only"}]}
    new = pack([{**issue, "proof": review}], "t", bad)
    report = compare({"t": record}, ({"t": old}, {"t": checksum(gold)}), ({"t": new}, {}))
    assert report["totals"]["auto_removed"] == 1
    assert report["changed"]["t"]["after"][0][-1] == "review_only"
    assert report["changed"]["t"]["after"][0][2] == "вернулся"
    assert report["changed"]["t"]["clean"] is False


def test_new_needle_of_automatic_authority_reported_on_clean_control():
    record = {"input": "Чистый текст.", "correction": "Чистый текст.", "targets": []}
    report = compare({"t": record}, ({"t": []}, {}), ({"t": []}, {"t": checksum("Другой текст.")}))
    assert report["totals"]["clean"] == 1
    assert report["totals"]["auto_changed_not_gold"] == 1
    assert report["changed"]["t"]["bulk"] == "changed_not_gold"
