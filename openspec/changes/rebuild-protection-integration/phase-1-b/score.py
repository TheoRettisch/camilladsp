"""Offline semantic comparison. No endpoint imports."""

from collections import defaultdict, deque
from hashlib import sha256
import json
import lzma
import math
from pathlib import Path
import struct

expected = json.loads(Path(__file__).with_name("expected.json").read_bytes())
root = Path("capture")
events = defaultdict(list)
exchanges = defaultdict(deque)
retained = {}
stamps = {}
observer = defaultdict(lambda: 8)
pcm = defaultdict(list)
pending = {}
source_ends = {}
ms = 10**6


def key(r):
    return r["rate"], r["case"], r["variant"]


def matching_attempts(wire, event):
    return (
        wire["producer_attempt"] == event["producer_attempt"]
        and wire["observer_attempt"] == event["observer_attempt"]
    )


def exchange(wire, name):
    event = exchanges[key(wire)].popleft()
    assert event["event"] == name and event["observed_ns"] == [wire["stimulus"]["t"]] * 2
    assert wire["reply"] == event["disposition"] and matching_attempts(wire, event)
    if key(wire)[1:] == ("reset-order", "trip-first"):
        if name == "trip" and event["generation"] == 2:
            assert not matching_attempts(wire | {"producer_attempt": 8}, event)
        if name == "result" and wire["reply"]["op"] == 24:
            assert not matching_attempts(wire | {"observer_attempt": 8}, event)


for r in map(json.loads, (root / "events.ndjson").open()):
    events[key(r)].append(r)
    if r["event"] in ("trip", "result"):
        exchanges[key(r)].append(r)
    if r["event"] == "result":
        assert r["observed_ns"][1] < r["original_end_ns"] == r["source_ns"] + 30 * ms
        if "attempt" in r["disposition"]:
            assert r["observer_attempt"] == r["disposition"]["attempt"]
    if r["event"] == "snapshot":
        assert not r["disposition"]["hardware"]
        assert r["observer_attempt"] == r["disposition"]["attempt"]
    if r["event"] == "trip":
        assert r["original_end_ns"] == r["source_ns"] + 20 * ms
        if r["generation"] <= 4:
            stamp = bytes.fromhex(r["stamp"])
            assert r["producer_attempt"] == struct.unpack_from("<Q", stamp, 72)[0]
            stamps[key(r), r["generation"]] = stamp[8:]

for r in map(json.loads, lzma.open(root / "wire.ndjson.xz")):
    k = key(r)
    if "pcm" in r:
        pcm[k].append(bytes.fromhex(r["pcm"]))
    q = r.get("stimulus", {})
    if q.get("event") == "trip":
        exchange(r, "trip")
    if q.get("event") == "ready" and "digest" in r["reply"]:
        retained[k, r["seq"]] = r
    if "retained" in r:
        ready = retained.pop((k, r["seq"]))
        data = bytes.fromhex(r["retained"])
        assert matching_attempts(r, ready)
        assert sha256(struct.pack("<Q", 1) + data).hexdigest() == ready["reply"]["digest"]
        for rows in ready["reply"]["members"]:
            attempt, generation = struct.unpack_from("<QQ", data, 72)
            assert attempt == r["producer_attempt"] and data[8:168] == stamps[k, generation]
            data = data[192 + 80 * len(rows) :]
        assert not data
    if q.get("event") == "command" and isinstance(r["reply"], str):
        data = bytes.fromhex(r["reply"])
        v = struct.unpack("<28Q", data)
        assert v[18] == r["observer_attempt"] == r["producer_attempt"]
        assert v[13] == q["t"] and v[20] == q["t"] + 30 * ms
        verb = q["verb"]
        end = q["t"] + (10 if verb == 3 else 30) * ms
        if verb in (3, 4):
            end = min(end, source_ends[k, 3 if verb == 3 else 6])
        assert q["t"] < v[15] == end
        assert k not in pending
        pending[k] = data
    if "lost" in r or q.get("event") == "packet":
        data = bytes.fromhex(r["lost"] if "lost" in r else q["raw"])
        kind = struct.unpack_from("<Q", data, 24)[0]
        if kind in (3, 6):
            assert r["producer_attempt"] == struct.unpack_from("<Q", data, 136)[0]
            source, _, end = struct.unpack_from("<3Q", data, 104)
            assert end == source + 30 * ms
            source_ends[k, kind] = end
        if kind == 2:
            assert r["producer_attempt"] == struct.unpack_from("<Q", data, 160)[0]
            request = pending.pop(k)
            assert data[208:] == sha256(request).digest()
            assert request[96:112] == data[96:112]
            if "lost" in r:
                assert k[2] in ("lost-result", "timeout")
            else:
                exchange(r, "result")
                if "attempt" in r["reply"]:
                    observer[k] = r["producer_attempt"]
    assert r["observer_attempt"] == observer[k]
assert not pending and not retained and not any(exchanges.values())


def check(rate):
    e = expected[str(rate)]

    def records(c, v, name):
        return [r for r in events[rate, c, v] if r["event"] == name]

    def get(c, v, name="snapshot"):
        return [r["disposition"] for r in records(c, v, name)]

    def one(c, v, name="snapshot"):
        (out,) = get(c, v, name)
        return out

    def seven(name):
        return get("seven", "held", name)

    u = e["u"]
    assert [a["credit"] for a in seven("window")] == [0, 7680, 88320, 95744, 96000] * 2
    assert [r["source_ns"] for r in records("seven", "held", "trip")] == [u + 5 * ms]
    assert seven("trip") == [
        dict(primary=[1, 4, 0, 0, 96263, 1], pending_count=True, end=u + 25 * ms, inhibited=True)
    ]
    assert [[r[k] for k in ("op", "reason", "reset", "held")] for r in seven("result")] == expected[
        "seven_results"
    ]
    assert seven("manual") == [False, False, False, True, False] and seven("proof") == [False, True]
    late = records("seven", "held", "manual")[2]
    assert u + 6100000 < late["inputs"]["release"] < u + 15 * ms < late["observed_ns"][0]
    assert seven("unmute-intent") == [{"remembered": True, "muted": True}]
    assert seven("duplicate") == [True] and seven("eligible") == [False, True, True]
    assert [r["end"] for r in seven("held") if not r["credit"]] == expected["held"]
    applied = seven("result")[3]
    assert (applied["floor"], applied["actual"], applied["attempt"]) == (97024, 97280, 9)
    assert (
        seven("assessment")[-1]["state"]["context"] == "PreRelease"
        and seven("next")[0]["state"]["context"] == "Normal"
    )
    inspected = seven("lost-wake-inspection")
    assert inspected == seven("duplicate-ready") == get("seven", "after-exit", "post-exit")
    assert one("seven", "after-exit")["critical"]
    members = inspected[0]["members"][0]
    assert [r[:3] for r in members] == expected["sites"]
    assert [r[4] for r in members] == [96512] * 5 + [e["excursion"], 96263]
    assert all(r[3] == 0 and r[5] == 1 and r[8] == 1 for r in members)
    assert members[-1][:6] == seven("trip")[0]["primary"]
    for entry in members:
        detector, speaker = entry[:2]
        if detector in (5, 6):
            tau = 0.002 if detector == 5 else 0.010
            mean = 0.28**2 if speaker == 0 else 0.45**2
            limit = 10 ** (-2.5) if detector == 6 and speaker == 2 else 0.01
            rise = math.ceil(-rate * tau * math.log1p(-limit / mean)) - 1
            assert entry[6:] == [96256 + rise, 96256 + rise, 1, 1]
    raw = (root / f"{rate}.page").read_bytes()[4096 : 4096 + 752]
    assert sha256(bytes([1]) + bytes(7) + raw).hexdigest() == inspected[0]["digest"]
    first = seven("assessment")[0]
    assert first["output"] == "Silence" and not first["output_mask"]
    assert (
        first["incident"]["primary"]["speaker"] == "tw_l" and len(first["incident"]["members"]) == 7
    )
    for seconds, r in zip((0.005, 0.100), seven("cool"), strict=True):
        for sp, pair in first["power"].items():
            for i, value in enumerate(pair):
                tau = (0.002 if sp == "mid_l" else 0.005) if i == 0 else 0.01
                assert math.isclose(
                    r["power"][sp][i], value * math.exp(-seconds / tau), rel_tol=1e-12
                )
    reset = seven("application")[0]
    assert reset["applied"] and reset["power"] == seven("assessment")[-2]["power"]
    assert not reset["state"]["credit"] and reset["state"]["floor"] == 97280
    assert one("seven", "held")["open"] and one("seven", "held")["reset"] == 5
    for v in ("expired-power", "power-in-transit"):
        final = one("seven", v)
        assert final["latched"] == [1] and final["reset"] == 4 and not final["consent"]
        assert not final["open"] and not final["guard"] and not final["unsettled"]
        assert get("seven", v, "manual")[-1] is True and get("seven", v, "eligible")[-1] is True
    first, repeated = records("seven", "power-in-transit", "eligible")[-2:]
    assert first["source_ns"] == repeated["source_ns"] < repeated["commit_ns"]
    refused = records("seven", "expired-power", "request")[-1]
    assert refused["source_ns"] == u + 145 * ms and refused["disposition"] is None
    assert not get("seven", "expired-power", "application")
    for c, v, op, end in (
        ("seven", "power-in-transit", 24, u + 145 * ms),
        ("qualification", "expired-open", 23, 1006 * ms + 96000 * 10**9 // rate + 30 * ms),
    ):
        request = records(c, v, "request")[-1]
        assert request["source_ns"] == end - ms and request["application_end_ns"] == end
        (application,) = records(c, v, "application")
        assert application["source_ns"] == end and application["disposition"] is None
        assert not application["open"] and not application["candidate_pcm"]
        result = get(c, v, "result")[-1]
        assert (result["op"], result["reason"], result["held"]) == (op, 3, 1)
        assert one(c, v)["unsettled"] is None and not one(c, v)["critical"]
    assert one("qualification", "expired-open")["frame"] == 96256
    q = "qualification"
    assert [r["reason"] for r in get(q, "early", "result")] == [0, 0, 2, 0, 0]
    assert [r["credit"] for r in get(q, "early", "window")][-5:] == [0, 7680, 88320, 95744, 96000]
    assert one(q, "lost-result")["critical"] and one(q, "lost-result")["unsettled"] == 23
    for v in expected["prior"] + expected["later"] + expected["unknown"] + ["subset"]:
        c = "reset-order"
        final = one(c, v)
        assert not final["open"]
        if v in expected["later"] + expected["unknown"]:
            (application,) = records(c, v, "application")
            (retrip,) = records(c, v, "retrip")
            _, trip = records(c, v, "trip")
            assert (application["producer_attempt"], application["observer_attempt"]) == (9, 8)
            for row in (retrip, trip):
                assert row["producer_attempt"] == 9
                assert row["observer_attempt"] == (9 if v == "result-first" else 8)
            assert final["attempt"] == (8 if v in expected["unknown"] else 9)
        if v in expected["unknown"]:
            assert final["critical"] and final["unsettled"] == 24 and not final["consent"]
            continue
        result = get(c, v, "result")[-1]
        assert result["op"] == 24 and result["held"] == 1 and one(c, v, "duplicate")
        if v in expected["later"]:
            assert result["reason"] == 0 and final["reset"] == 5 and final["latched"] == [2]
            assert get(c, v, "request")[-1] is None and final["consent"]
            assert (
                get(c, v, "trip")[-1]["end"] == e["parity_u"] + (30 if v == "shifted" else 29) * ms
            )
        else:
            assert final["reset"] == 4 and result["reason"] == (4 if v == "subset" else 5)
            if v == "before":
                assert final["latched"] == [1, 2]
    assert [len(s) for s in get("successive", "three", "ready")[-1]["members"]] == [1, 1, 3]
    assert one("successive", "three")["reset"] == 5
    for v, last, count in [("one", 0, 1), ("two", 105, 2)]:
        assert one("power", v, "ready")["members"] == [[[5, 4, 0, 0, 256, 1, 0, last, count, 0]]]
    assert one("power", "persistent")["reset"] == 5
    assert (
        one("power", "recurrence")["latched"] == [1, 2]
        and not one("power", "recurrence")["consent"]
    )
    assert (
        one("power", "missing-update")["critical"] and not one("power", "missing-update")["consent"]
    )
    assert get("peak", "three", "ready")[0]["members"][0][0][6:] == [17, 23, 3, 0]
    cross = get("peak", "cross-block", "ready")[-1]["members"]
    assert cross == [
        [[1, 4, 0, 0, 255, 1, 255, 255, 1, 1]],
        [[1, 4, 0, 0, 256, 2, 258, 258, 1, 0]],
    ]
    final = one("peak", "cross-block")
    assert one("peak", "cross-block", "manual") and not final["consent"]
    assert final["latched"] == [1, 2] and not final["critical"]
    initial, recurrence = get("excursion", "domain-prefix", "ready")[-1]["members"]
    assert initial[-1][0] == 13 and initial[-1][-1] == 1
    rise = 444 if rate == 44100 else 461
    assert recurrence == [
        [13, 3, 4, 0, 257, 2, rise, rise, 1, 1],
        [14, 3, 4, 0, 256, 2, 256, 256, 1, 0],
    ]
    cap = one("peak", "three", "capacity")
    assert cap["loss"] == 1 and cap["head"] == 4 and one("peak", "three")["critical"]
    assert (
        bytes.fromhex(cap["first"])[8:168]
        == bytes.fromhex(records("peak", "three", "trip")[0]["stamp"])[8:]
    )
    for sign, reason, tag in [("1", 10, 1), ("-1", 11, 2)]:
        assert one("dc", sign, "ready")["members"][0][0][:6] == [reason, 2, 4, tag, 32768, 1]
    for lane in (0, 1):
        a, b = [one("signed", f"{lane}-{s}", "ready") for s in ("1.0", "-1.0")]
        assert a == b and a["members"][0][0][:6] == [1, lane + 4, lane, 0, e["start"] + 17, 1]
        for s in ("1.0", "-1.0"):
            row = one("signed", f"{lane}-{s}", "assessment")
            assert row["input_mask"] == 0xFFFFFF and row["output_mask"] == 0
    assert one("signed", "0-0.5", "assessment")["unchanged"]
    for v in ("threaded", "undersized", "window", "definition", "site"):
        assert "denied" in one("admission", v, "binding")
    injected = {
        r["variant"]: r["disposition"]
        for r in map(json.loads, (root / "faults.ndjson").open())
        if r["rate"] == rate
    }
    assert len(injected.pop("full")["members"][0]) == 9 and injected == expected["damage"]
    for v, (verdict, marker) in expected["converter"].items():
        (r,) = records("converter", v, "bypass")
        assert (
            r["disposition"]["output"] == verdict and r["marker"] == marker and r["length"] == 18432
        )
    for v in expected["refuse"]:
        assert len(get("admit", v, "offer")) == 1
        assert one("admit", v, "boundary")["frozen"] == 8448
    for v in ("lost-publication", "late-stage", "retired-before-stage"):
        (stage,) = records("admit", v, "staging")
        candidate = stage["disposition"]
        assert candidate["output"] == "Candidate" and candidate["open"]
        assert stage["original_end_ns"] == stage["source_ns"] + 30 * ms
        assert records("admit", v, "denied")[0]["observed_ns"] == stage["observed_ns"]
        if v == "lost-publication":
            missed = one("admit", v, "candidate")
            assert missed["output"] == "Candidate" and missed["state"]["end"] == stage["frames"][0]
            assert stage["frames"] == [e["start"] + 512, e["start"] + 768]
            assert (
                stage["observed_ns"][0] < records("admit", v, "candidate")[0]["source_ns"] + 30 * ms
            )
        elif v == "late-stage":
            assert stage["observed_ns"][0] == stage["original_end_ns"]
        else:
            assert (candidate["assessed"][0], candidate["current"][0]) == (1, 2)
    for v in expected["manual"]:
        assert not one("admit", v, "candidate")["incident"]["complete"]
        assert one("admit", v)["critical"] and get("admit", v, "request")[-1] is None
        actions = get("admit", v, "replace")
        assert (
            actions[:6] == [False] * 6 and actions[6]["rebuild_held"] == 2 and actions[-1] is False
        )
        assert (
            one("replacement", v, "old-command") == "binding/time" and one("replacement", v)["open"]
        )
    assert one("admit", "missing", "candidate")["sample"] == 0.99
    assert one("admit", "limit", "boundary")["ceiling"] == e["ceiling"]
    assert get("admit", "limit", "offer")[1]["accepted"] == [8448, 8704]
    healthy = get("admit", "healthy", "offer")
    assert [r["accepted"] for r in healthy] == [[8192 + 256 * i, 8448 + 256 * i] for i in range(10)]
    assert all(b == pcm[rate, "converter", "healthy"][0] for b in pcm[rate, "admit", "healthy"])
    for v in ["continuous", "xrun", "suspend", "padding", "replacement", "unknown", "veto"]:
        offers = get("partial", v, "offer")
        state = one("partial", v, "boundary")
        assert state["authorized"] == 8704
        if v == "continuous":
            assert offers[-1]["accepted"] == [8465, 8704]
            assert pcm[rate, "partial", v][2] == pcm[rate, "partial", v][1][17 * 72 :]
        elif v == "unknown":
            assert state["unknown"] and offers[-1]["accepted"] is None
        else:
            assert state["paid"] == 8465 and state["frozen"] == 8704 and len(offers) == 2
    for v in ("partial", "queued", "cleared", "retained", "unknown-owner"):
        p = one("marker", v, "backend")
        assert (
            p["debit"] == [256, 273] and p["discard"] == [273, 512] and p["strictly_before"] is None
        )
        if v == "unknown-owner":
            assert one("marker", v)["critical"] and not get("marker", v, "first-block")
            continue
        old = one("marker", v, "first-block")["lane4"]
        if v == "retained":
            assert all(abs(x - 128 * i) <= 1 for i, x in enumerate(old, 1))
        else:
            assert not any(old)
        if v in ("partial", "queued"):
            assert one("marker", v, "qualification-marker") == 17 / 65536
        if v == "cleared":
            before = one("marker", v, "input")
            assert before == one("marker", "partial", "input") and before["remaining"] == 9
            assert all(math.isclose(before["held"][i - 1], i / 65536) for i in range(1, 9))
            assert one("marker", v, "cleanup")["queue"] == 0
            assert (
                one("marker", v, "qualification-marker") == 0
                and one("marker", v, "offer")["marker"] == "ae4701"
            )
            assert pcm[rate, "marker", v] == pcm[rate, "converter", "healthy"]
    for v in ("healthy", "known", "hidden", "missed-notice"):
        assert get("hidden-loss", v, "attempt") == [
            v != "known",
            v in ("healthy", "missed-notice"),
            False,
        ]
        if v != "known":
            assert bool(one("hidden-loss", v, "marker")) == (v == "healthy")
    for k, data in pcm.items():
        if k[0] != rate or k[1] == "converter":
            continue
        offers = get(k[1], k[2], "offer")
        assert [r["sha256"] for r in offers] == [sha256(b).hexdigest() for b in data]
    print(
        json.dumps(
            dict(
                rate=rate,
                seven=members,
                reset=applied,
                healthy_frames=256 * len(healthy),
                cases=sum(k[0] == rate for k in events),
                injected=len(injected) + 1,
                strict_cut="unproved",
                retained_marker_frames=17,
                clean_marker_frames=0,
                integrated_A3=False,
            )
        )
    )


for rate in (44100, 48000):
    check(rate)
