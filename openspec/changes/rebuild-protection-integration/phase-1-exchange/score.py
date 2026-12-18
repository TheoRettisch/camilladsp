"""Contract checks and retained discrepancies. Run after all receipts are on disk."""

from collections import defaultdict
import hashlib
import json
import lzma
from pathlib import Path
import runpy
import struct
import sys

out = Path("results")
wd = Path("CamillaWatchdog/evidence/phase-1-w-protocol-2026-12-17")
a = Path("dsp/openspec/changes/rebuild-protection-integration/phase-1-incidents")
sys.path.insert(0, str(wd))
import decoder

importer = runpy.run_path(str(wd / "replay.py"))["read"]
previous = runpy.run_path(str(decoder.BASE / "replay.py"))["run"]
archive = (wd / "requests.bin").read_bytes()
requests = defaultdict(list)


def rows(path):
    return map(json.loads, path.read_bytes().splitlines())


for rate, name, b, t, o, n in rows(wd / "commands.ndjson"):
    requests[rate, name].append((t, archive[o : o + n]))


def check_capture(name):
    with lzma.open(out / (name + ".wire.xz")) as stream:
        for r, (rate, k, events) in zip(
            rows(out / (name + ".ndjson")), map(json.loads, stream), strict=True
        ):
            assert (rate, k) == (r["rate"], r["case"])
            # Replay the actual captured bytes again using W's external transport importer.
            buffers = {"W": bytearray(), "D": bytearray()}
            index = []
            packets = defaultdict(list)
            for t, kind, *args, ok in events:
                if kind in ("W", "D", "inspect"):
                    raw = bytes.fromhex(args[0])
                    buf = buffers["W" if kind == "W" else "D"]
                    args = [len(buf), len(raw)]
                    buf.extend(raw)
                    packets[kind].append((t, raw))
                index.append([t, kind, *args])
            data = {k: bytes(v) for k, v in buffers.items()}
            (decoded,) = importer(json.dumps([rate, k, r["binding"], index]), data)
            assert json.loads(json.dumps(decoded)) == dict(rate_hz=rate, case=k, **r["w"])
            w = r["w"]
            assert not w["arm"] and not w["music"] and w["closure"] == "unproved"
            assert w["stop"] == (k == "retire-clean")
            if name == "first":
                if k == "independent":
                    assert r["rx"] == 0 and r["refusal"] == "session" and w["unsettled"] == [21]
                    assert packets["W"][0][1][8:] == bytes.fromhex(r["d_stimulus"])[8:]
                    assert w["errors"][0] == "version or truncation"
                else:
                    assert w["unsettled"] == [23] and w["errors"][0] == "containment"
            elif name == "controls":
                assert packets["W"] == requests[rate, k]
            else:
                q = requests[rate, r["request_source"]]
                count = 2 if r.get("reissued") else 3
                assert packets["W"][:count] == q[:count]
                if k.startswith("probe-"):
                    assert packets["W"] == q
                if "generated" in r:
                    (incident,) = [raw for _, raw in packets["D"] if raw[24] == 5]
                    digest = hashlib.sha256(
                        incident[:8]
                        + incident[48:64]
                        + incident[72:96]
                        + incident[104:112]
                        + incident[128:]
                    ).hexdigest()
                    assert digest == w["digest"] == r["commitment"] == r["generated"][560:]
                    assert list(struct.iter_unpack("<6Q", incident[264:])) == list(
                        map(tuple, w["members"])
                    )
                    assert w["members"][w["primary_index"]] == w["trips"][0]["site"]
                    if "native_result" in r:
                        (reply,) = [
                            raw for _, raw in packets["D"] if raw[24] == 2 and raw[96] == 24
                        ]
                        assert r["inspection"] == "inspect" and packets["inspect"][0][1] == reply
            yield r


def score(rate, full, local):
    n = 88576 if rate == 44100 else 96256

    def get(key):
        return full[key]["w"]

    assert get("probe-0-0.5")["digital_open"] == n
    assert full["probe-0-0.5"]["candidate"]["unchanged"]
    for lane in (0, 1):
        keys = [f"probe-{lane}-{x}" for x in (1.0, -1.0)]
        for k in keys:
            for name in (k, "meter-" + k):
                d, w = full[name], get(name)
                b = d["candidate"]
                assert (
                    b["input_mask"] == 0xFFFFFF
                    and b["output"] == "Silence"
                    and not b["output_mask"]
                )
                (trip,) = w["trips"]
                assert trip["site"] == [1, lane, lane, 0, n + 17, 1] and trip["forbidden"] == n
                assert w["results"][2][:3] == [23, 2, 1] and not w["unsettled"]
                if name != k:
                    assert d["before_meter"] == dict(results=w["results"], pending=[], latch=1)
                    assert w["errors"] == ["telemetry"]
        assert get(keys[0])["digest"] == get(keys[1])["digest"]
    for sign, tag in [(1, 1), (-1, 2)]:
        row = local[f"dc-tw_r-{sign}"]
        assert row["last"][1] == row["list"][1] == [[4, 1, 1, tag, 32767, 1]]
        assert row["unsigned"][1] == "detector polarity/occurrence"
        assert local[f"dc-sub_a-{sign}"]["last"][1] == "direction/session"
    if rate == 44100:
        assert not full["early-open"]["prefix"]["ready"] and get("early-open")["unsettled"] == [23]
    original = full["original-plan"]
    assert len(original["candidate"]["incident"]["members"]) == 7
    assert (
        original["plan"]["reserve"] == 133 and full["original-overflow"]["diagnosis"] == "withheld"
    )
    assert full["complete"]["plan"]["required"] == 96000
    assert not full["coalesced"]["eligible"] and full["coalesced"]["diagnosis"] == "withheld"
    assert not full["original-overflow"]["eligible"] and get("original-overflow")["latch"] == 1
    excursion = 96461 if rate == 44100 else 96479
    expected = [
        [1, 0, 0, 0, 96263, 1],
        [2, 2, 2, 0, 96511, 1],
        [3, 5, 4, 0, excursion, 1],
        [5, 2, 2, 0, 96511, 1],
    ]
    assert get("complete")["members"] == expected
    assert (
        get("secondary-primary")["members"] == expected[1:]
        and get("secondary-primary")["primary_index"] == 1
    )
    assert get("complete")["digest"] == get("inverted")["digest"]
    for k in ["complete", "secondary-primary", "inverted", "below"] + [
        k for k in full if k.startswith("probe-") and k != "probe-0-0.5"
    ]:
        r, w = full[k], get(k)
        assert not w["errors"] and w["results"][-1][:3] == [24, 1, 0] and w["inspections"] == 1
        assert w["reset"] == 5 and not w["latch"] and not w["digital_open"]
        assert r["application"]["applied"] and not r["after"]["state"]["credit"]
        if "cooling" in r:
            assert [ok for _, ok in r["cooling"]] == [False, True]
            assert r["after"]["power"] == r["cooling"][-1][0]["power"]
    for k in ("omit", "substitute", "archived-target", "before-apply"):
        w = get(k)
        prior = k == "before-apply"
        assert w["results"][-1][:3] == [24, 2, 5 if prior else 4] and not w["errors"]
        assert w["reset"] == 4 and w["latch"] == full[k]["after"]["incident"]["generation"] == (
            2 if prior else 1
        )
    for k in ("missing-history", "threshold", "short-equal", "recurrence", "gap", "stale-consent"):
        assert not full[k]["eligible"] and get(k)["latch"] == 1 and "generated" not in full[k]
    assert get("gap")["consent"] == get("recurrence")["consent"] == "cancelled"
    assert (
        full["persistent"]["refusal"] == "order"
        and full["persistent"]["held"][0]["state"]["end"] == 96768
    )
    assert (
        full["competing"]["application"]["applied"]
        and full["competing"]["after"]["incident"]["generation"] == 2
    )
    for k in ("competing", "wire-consent", "native-context", "native-digest", "persistent"):
        assert get(k)["unsettled"] == [24] and get(k)["latch"] == 1
    for k in (
        "native-site",
        "signed-peak",
        "wrong-lane",
        "wrong-occurrence",
        "unknown-count",
        "latch-end",
    ):
        assert get(k)["unsettled"] == [23] and not get(k)["latch"]
    for k in (
        "partial",
        "order",
        "duplicate",
        "no-primary",
        "overflow",
        "signed-power",
        "foreign",
        "truncated",
        "original-plan",
        "exclusive-end",
    ):
        assert get(k)["errors"] and get(k)["latch"] == 1 and "generated" not in full[k]
    u = full["complete"]["u"]
    clocks = []
    for k, s, t in [("retrip-9", 9, 11), ("retrip-10", 10, 11), ("receipt-shift", 9, 12)]:
        w = get(k)
        assert (
            not w["errors"]
            and w["latch"] == 2
            and w["source_ends"] == get("probe-0-1.0")["source_ends"]
        )
        trip = w["trips"][1]
        onset = full[k]["u"] + s * 1000000
        times = [trip[key] for key in ("source", "latch", "store", "receipt", "end")]
        assert times == [
            onset,
            onset + 100000,
            onset + 300000,
            full[k]["u"] + t * 1000000,
            onset + 20000000,
        ]
        clocks.append(times)
    for k in ("private", "stored"):
        w = get(k)
        assert (
            w["cut_ns"] - w["expiry_ns"] == 200000 and w["mock_high_ns"] - w["expiry_ns"] == 500000
        )
        assert w["attribution"] == ("unknown" if k == "private" else "known")
    for k in ("routine-full", "urgent-full"):
        assert get(k)["latch"] == 1 and get(k)["errors"] == [k.replace("-", " ")]
    assert get("cancel")["results"][-2][:3] == [23, 2, 2] and get("cancel")["hold"] == 32
    assert get("equality")["results"][-1][:3] == [23, 2, 3] and get("late")["unsettled"] == [23]
    for k in ("threaded", "threaded-only", "cancel-foreign", "missing-C", "missing-B", "redated"):
        assert get(k)["errors"] and get(k)["cut_ns"]
    assert full["finite"]["d"]["join_probes"] == [True, False, False]
    for k in ("finite", "forward"):
        m = full[k]["d"]["markers"]
        assert (
            m["assessed"]
            and m["ring"] == (k == "forward")
            and not m["short"]
            and not m["substituted"]
        )
    assert (
        get("retire-unknown")["uncertain"] == [768, 1024]
        and get("retire-clean")["accepted_end"] == 785
    )
    assert not get("retire-after-seal")["valid_seal"]
    return dict(
        rate=rate,
        mixed_open_ns=u,
        mixed_digest=get("complete")["digest"],
        retrip=clocks,
        unresolved={
            k: [get(k)["errors"][0], get(k)["unsettled"]] for k in full if get(k)["unsettled"]
        },
    )


all_rows = {name: list(check_capture(name)) for name in ("first", "revised", "controls")}
# Import the negative historical prefix without the meter, from the actual new D run.
negative = []
for r, k, b, events in rows(Path("negative/index.ndjson")):
    negative.append(json.dumps([r, k, b, events[:-1]]))
bad = previous(
    "\n".join(negative),
    {"W": (decoder.BASE / "requests.bin").read_bytes(), "D": Path("negative/dsp.bin").read_bytes()},
)
assert len(bad) == 2 and all(r["unsettled"] == [23] and not r["latch"] for r in bad.values())
sys.path.insert(0, str(a))
sys.modules.pop("codec")
verify = runpy.run_path(str(a / "score.py"))["verify"]
expected = json.loads((a / "expected.json").read_bytes())
with (out / "scores.ndjson").open("w") as f:
    for rate in (44100, 48000):
        full = {r["case"]: r for group in all_rows.values() for r in group if r["rate"] == rate}
        local = {r["case"]: r for r in rows(out / "local.ndjson") if r["rate"] == rate}
        result = score(rate, full, local)
        result["negative_before_meter"] = bad[rate, "peak+bad-meter"]
        for k, r in local.items():
            if not k.startswith("dc-"):
                group = "expiry" if k.startswith("reader-") else "recurrence"
                result[k] = verify(dict(r, group=group), expected, {})
        assert result["one-rise"]["incident"] == result["two-rises"]["incident"]
        result["local_consent"] = {
            k: result.pop(k) for k in ("persistent", "recurrence", "gap", "masked")
        }
        print(json.dumps(result, separators=(",", ":"), sort_keys=True), file=f)
