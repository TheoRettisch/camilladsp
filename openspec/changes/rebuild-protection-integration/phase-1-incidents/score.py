"""Score only completed captures. Never send these assertions or comparisons to the probe."""

from collections import defaultdict
import gzip
import json
import math
from pathlib import Path
import struct
import sys

from recovery import eligible


def read_packets(out):
    by_case = defaultdict(list)
    with gzip.open(out / "packets.ndjson.gz", "rt") as f:
        for line in f:
            rate, case, direction, t, h = json.loads(line)
            raw = bytes.fromhex(h)
            w = struct.unpack(f"<{len(raw) // 8}Q", raw)
            assert raw[:8] == b"D3INC001" and w[4] == len(raw) and w[19] == rate and w[14] <= t
            if direction == "D":
                by_case[rate, case].append((t, w))
    return by_case


def assess(r, packets, e):
    case = r["case"]
    row = r["candidate"]
    brief = [(t, w) for t, w in packets if w[3] != 3]
    results = {w[12]: w for t, w in brief if w[3] == 2}
    trips = [(t, w) for t, w in brief if w[3] == 4]
    summary = {}
    if "prefix" in r:
        n = r["prefix"]["end"]
        assert r["prefix"]["credit"] == n - 256 and r["prefix"]["ready"]
        assert row["state"]["context"] == "PreRelease" and row["state"]["end"] == n + 256
        assert results[23][35:38] == (r["u"] + 5000000, n, n + 256)
        if case == "healthy":
            assert (
                row["input_mask"] == 0xFFFFFF and row["unchanged"] and row["output"] == "Candidate"
            )
            assert results[23][33:35] == (1, 0) and r["next"]["context"] == "Normal"
            return {"open": True}
        assert results[23][33:35] == (2, 1) and not results[23][38]
        if case.startswith("peak-"):
            assert n == e[str(r["rate"])]["N"] and r["u"] == e[str(r["rate"])]["u"]
            assert row["input_mask"] == 0xFFFFFF and [w[3] for _, w in brief][-4:] == [4, 2, 10, 5]
            assert brief[-2][1][-1] == 0
    inc = row["incident"]
    p = inc["primary"]
    assert row["output"] == "Silence" and row["output_mask"] == 0 and inc["complete"]
    assert p["generation"] == 1 and p["origin"] == 1
    t, w = trips[0]
    assert w[39] == 0 and w[38] == 0xFFFFFF and w[34] == p["frame"] and w[40] == 1
    assert w[13] <= w[41] <= w[14] <= t and w[15] == w[41] + 20000000
    if "digest" in r:
        assert set(r["invalid"]) >= set(
            ("tag", "lane", "speaker", "assessment", "generation", "session", "truncated")
        )
        summary["sha256"] = r["digest"]
    if case.startswith("dc"):
        polarity, frame = e["dc"][0 if case == "dc1" else 1]
        assert w[30:35] == (6, 2, 4, polarity, frame)
    elif w[9] == 1:
        lane = int(case[-1]) // 2 if case.startswith("peak-") else 0
        assert p["speaker"] == e["peaks"][str(lane)] and p["policy"] == "hf_peak"
        assert w[30:35] == (1, 4 + lane, lane, 0, n + 17) and w[35:38] == (n, n + 256, n)
    else:
        members = [a for a, b in inc["members"] if a == b]
        assert sorted(
            [[a[k] for k in ("kind", "speaker", "policy", "lane")] for a in members]
        ) == sorted(e["mixed"])
        assert [
            p["kind"],
            p["speaker"],
            p["policy"],
            p["lane"],
            p["frame"] - n,
            p["generation"],
        ] == e["primary"]
        if case != "overflow":
            vector = next(v for _, v in brief if v[3] == 5)
            assert (
                len(vector) * 8 == 616 and vector[32] == 7 and vector[-6:] == (1, 4, 0, 0, n + 7, 1)
            )
            assert {"reverse", "duplicate", "absent"} <= r["invalid"].keys()
        if case == "inverted":
            return summary
        early, late = r["cooling"]
        assert not early["state"]["eligible"] and late["state"]["eligible"]
        assert early["power"]["sub_a"][1] > 0.6 * 10**-2.5
        for load, (short, long) in row["power"].items():
            tau = 0.002 if load == "mid_l" else 0.005
            for value, after, time in zip((short, long), late["power"][load], (tau, 0.01)):
                assert math.isclose(after, value * math.exp(-0.100 / time), rel_tol=1e-12)
        assert r["after"]["power"] == late["power"]
    if case == "coalesced":
        assert len(inc["members"]) == 1 and inc["members"][0][1]["frame"] == n + 23
    if case in e["reset"] or "retrip" in r:
        assert 24 in results
        result = results[24]
        applied = e["reset"].get(case, 1) == 1
        reason = {
            "omit": 4,
            "substitute": 4,
            "overflow": 5,
            "loss": 5,
            "coalesced": 5,
            "consent": 6,
        }.get(case, 0)
        assert result[33:35] == (1 if applied else 2, reason)
        assert result[22] == 4 + applied and not result[38] and r["inspection"]
        assert r["after"]["state"]["reset"] == int(applied)
        if not applied:
            assert r["after"]["incident"] == inc
        elif "retrip" in r:
            receipt, v = trips[1]
            assert v[28] == v[40] == 2 and v[34] == n + 265 and v[15] == v[41] + 20000000
            assert r["after"]["incident"]["generation"] == 2
            summary["retrip_ns"] = [v[13], v[41], v[14], receipt, v[15]]
        else:
            assert "incident" not in r["after"] and not r["after"]["state"]["credit"]
        summary["reset"] = [result[33], reason, result[22]]
    return summary


def verify(r, e, packets):
    group, rate, k = r["group"], r["rate"], r["case"]
    if group == "protocol":
        return assess(r, packets[rate, k], e)
    if group == "recurrence" and k in ("one-rise", "two-rises"):
        row = r["candidate"]
        assert row["output"] == "Silence" and row["state"]["eligible"]
        # Independent impulse response at each sample, including the intervening valley.
        power = [
            sum(
                x * x * (-math.expm1(-200 / rate)) * math.exp(-200 * (n - j) / rate)
                for _, j, x in r["put"]
                if j <= n
            )
            for n in range(256)
        ]
        rises = [n for n, x in enumerate(power) if x >= 0.01 and (not n or power[n - 1] < 0.01)]
        assert rises == ([0] if k == "one-rise" else [0, 105])
        return {"rises": rises, "incident": row["incident"]}
    if group == "recurrence":
        assert r["first"]["incident"] == r["continued"]["incident"]
        assert r["after"]["incident"]["primary"] == r["first"]["incident"]["primary"]
        assert r["after"]["state"]["eligible"] and r["reset"]["applied"] == e["prior_consent"][k]
        assert r["after"]["incident"]["generation"] == (2 if k == "recurrence" else 1)
        return {"old_request": r["reset"]["applied"]}
    if group == "expiry":
        assert [ok for _, ok in r["probes"]] == [True, False]
        return {"denied_ns": r["probes"][1][0]}
    if group == "write":
        assert 41 * rate // 1000 == e[str(rate)]["ceiling"]
        verdict = eligible(r)
        assert (verdict == "conditional") == (k in e["eligible_input_only"])
        assert r["assumed_authorized_end"] == 1024 and r["previous"]["output"] == "Candidate"
        if "reset_probe" in r:
            assert not r["reset_probe"]["applied"] and r["trip"]["output"] in ("Silence", "Discard")
        if "marker" in r:
            assert r["marker"]["in4"] == [(j + 1) / 65536 for j in range(17)]
            assert not r["marker"]["output_mask"]
        t = r["times"]
        return {
            "input_only": verdict,
            "reset_allowed": r["writer_settled_at_request"] and r["old_buffers_excluded"],
            "time_slack_ns": t["authorization"] + 1000000 - t["return"] if t["return"] else None,
            "ceiling_frames": 41 * rate // 1000,
        }
    if k == "competing-held":
        assert (
            not r["denied"]["applied"]
            and r["cooled"]["state"]["eligible"]
            and not r["stale"]["applied"]
        )
        assert r["other"]["incident"]["generation"] == 2
        return {"old_request": False}
    assert r["reset"]["applied"] and not r["baseline"]["state"]["credit"]
    assert not r["marker"]["output_mask"] and r["ready"]["state"]["ready"]
    assert r["probe"]["output"] == "Candidate"
    if k in ("queued", "partial"):
        first = r["first_affected"]
        assert first["state"]["credit"] == 256 and not first["output_mask"]
        assert sum(abs(x) > 1e-8 for x in first["in4"]) == (17 if k == "queued" else 9)
        return {"stale_credit": 256, "end": first["state"]["end"]}
    out = r["probe"]["out4"]
    count = sum(math.isclose(x, j / 65536, abs_tol=1e-15) for j, x in enumerate(out, 1))
    assert count == (17 if k == "retained" else 0)
    return {"stale_frames": count, "permitted": e["stale_effect_allowed"]}


def main(out):
    e = json.loads(Path(__file__).with_name("expected.json").read_text())
    packets = read_packets(out)
    scores = {}
    for line in (out / "observed.ndjson").read_text().splitlines():
        r = json.loads(line)
        key = (r["rate"], r["group"], r["case"])
        assert key not in scores
        scores[key] = verify(r, e, packets)
    for rate in (44100, 48000):
        assert (
            scores[rate, "recurrence", "one-rise"]["incident"]
            == scores[rate, "recurrence", "two-rises"]["incident"]
        )

        def get(case):
            return scores[rate, "protocol", case]

        for a, b in [("peak-0", "peak-1"), ("peak-2", "peak-3"), ("exact", "inverted")]:
            assert get(a)["sha256"] == get(b)["sha256"]
        x, y, z = [
            get(case)["retrip_ns"] for case in ("retrip-9000000", "retrip-10000000", "delayed")
        ]
        assert [b - a for a, b in zip(x, y)] == [1000000, 1000000, 1000000, 0, 1000000]
        assert [b - a for a, b in zip(x, z)] == [0, 0, 0, 2000000, 0]
    with (out / "scores.ndjson").open("w") as f:
        for key, row in scores.items():
            print(json.dumps([*key, row], separators=(",", ":")), file=f)
    print(len(scores), "scored rows including adverse controls")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
