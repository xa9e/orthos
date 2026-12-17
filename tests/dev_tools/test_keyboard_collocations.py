"""Only hand-written, tiny fixtures; no corpus, OC cache or network needed."""
import hashlib

import pytest

from scripts.eval import keyboard_collocations as probe


PAIR = "набирать", "номер"
DIRECT = (
    "1\tнабираю\tнабирать\tVERB\t_\t_\t0\troot\t_\t_\n"
    "2\tномер\tномер\tNOUN\t_\t_\t1\tobj\t_\t_\n"
)


def observe(sentence):
    return [match for rows in probe.sentences(sentence.splitlines())
            for match in probe.observations(rows, {PAIR})]


def test_object_and_bigram_are_independent():
    assert set(observe(DIRECT)) == {("patient", PAIR), ("bigram", PAIR)}
    assert observe(DIRECT.replace("obj", "nsubj")) == [("bigram", PAIR)]
    assert observe(DIRECT.replace("\n", "\n\n")) == []
    assert observe(
        "1\tномер\tномер\tNOUN\t_\t_\t3\tobj\t_\t_\n"
        "2\tсейчас\tсейчас\tADV\t_\t_\t3\tadvmod\t_\t_\n"
        "3\tнабираю\tнабирать\tVERB\t_\t_\t0\troot\t_\t_"
    ) == [("patient", PAIR)]


def test_passive_patient_not_every_modifier():
    part = (
        "1\tнабираемый\tнабирать\tVERB\t_\tVerbForm=Part|Voice=Pass\t3\tacl\t_\t_\n"
        "2\tвручную\tвручную\tADV\t_\t_\t1\tadvmod\t_\t_\n"
        "3\tномер\tномер\tNOUN\t_\t_\t0\troot\t_\t_"
    )
    assert observe(part) == [("patient", PAIR)]
    assert not observe(part.replace("Voice=Pass", "Voice=Act"))
    assert not observe(part.replace("acl", "acl:relcl"))
    assert not observe(part.replace("номер", "знак"))
    assert observe(DIRECT.replace("obj", "nsubj:pass")) == observe(DIRECT)


def test_corpus_integrity_and_bounded_duplicate_votes(tmp_path, monkeypatch):
    duplicate = DIRECT.replace("набираю", "НАБИРАЮ")
    data = "\n".join(["# sent_id = synthetic\n" + DIRECT, duplicate,
                      DIRECT.replace("набираю", "набираем")])
    path = tmp_path / "fixture.conllu"
    path.write_bytes(data.encode())
    monkeypatch.setattr(probe, "TRAIN", {path.name: hashlib.sha256(data.encode()).hexdigest()})
    totals, hits = probe.count(tmp_path, {PAIR})
    assert totals[path.name] == {"sentences": 3, "syntactic_words": 6}
    assert len(hits["patient"][PAIR]) == len(hits["bigram"][PAIR]) == 2
    monkeypatch.setattr(probe, "CAP", 1)
    assert len(probe.count(tmp_path, {PAIR})[1]["patient"][PAIR]) == 1
    path.write_bytes(b"")
    with pytest.raises(ValueError, match="SHA256"):
        probe.count(tmp_path, {PAIR})


def test_full_readings_only_and_ambiguous_lemma_abstention():
    def reading(pos, lemma, gender="m", number="sg", voice="Passive"):
        return {"pos": pos, "lemma": lemma, "features": {
            "gender": gender, "number": number, "case": "gen", "voice": voice,
        }}

    noun = [reading("Noun", "сыр"), reading("Adjective", "сырой")]
    participles = [reading("Participle", "натирать", gender="f"),
                   reading("Participle", "натирать", number="pl"),
                   reading("Participle", "натирать", voice="Active")]
    with pytest.raises(ValueError):
        probe.paired_lemmas(participles, noun)
    participles.append(reading("Participle", "натирать"))
    assert probe.paired_lemmas(participles, noun) == ("натирать", "сыр")
    with pytest.raises(ValueError):
        probe.paired_lemmas(participles, noun + [reading("Noun", "другой")])


@pytest.mark.parametrize("a,b,winner", [
    (0, 0, None), (2, 0, None), (3, 0, "x"), (1, 5, None),
    (1, 7, "y"), (6, 6, None), (255, 255, None),
])
def test_preference_needs_a_margin_and_never_uses_order(a, b, winner):
    assert probe.preference({"x": a, "y": b}) == winner
    assert probe.preference({"y": b, "x": a}) == winner


def test_evidence_never_becomes_a_replacement_or_removes_an_option(monkeypatch):
    options = {"a": PAIR, "b": ("натирать", "номер")}
    votes = {PAIR: {1, 2, 3}, options["b"]: set()}
    monkeypatch.setattr(probe, "queries", lambda *_: {"trial": options})
    monkeypatch.setattr(probe, "count", lambda *_: ({}, {"patient": votes}))
    row = probe.probe(None, None, None)["trials"]["trial"]
    assert row == {"keep": True, "lemma_pairs": options,
                   "patient": {"votes": {"a": 3, "b": 0}, "preferred": "a"}}
