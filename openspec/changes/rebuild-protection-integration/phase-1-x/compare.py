"""Closed comparison only. No ordinary process or results in the launch tree."""

import json
from hashlib import sha256
import runpy
import struct
import subprocess

from replay import HERE, WD, HOST, RATES, TOOLS, additions, checksum, digest, pinned, read, run

N = 256
CHANGE = 64 * N + 37
MS = 1_000_000
FAULTS = ("decisive", "peak", "missing", "corrupt", "stale", "missed")
CASES = ("combined", "music", *FAULTS, "prefix", "overflow", "demand", "publisher")


def plan(hz, case):
    return dict(
        v=1,
        workload="phase-1-x",
        rate_hz=hz,
        profile="music" if case == "music" else "combined",
        seed=CHANGE,
        warmup_ns=90 * MS,
        duration_ns=(720 if case in ("combined", "music") else 360) * MS,
        play_offset_ns=30 * MS,
        trace="detail" if case in ("overflow", "demand", "prefix") else "summary",
    )


def geometry(hz):
    def blocks(ms):
        return (ms * hz + 1000 * N - 1) // (1000 * N)

    return blocks(2000) + 2, blocks(30), blocks(810)


def sample(i, lane):
    # Independent reconstruction of O's signed 32-bit sequence.
    if i < 0:
        return 0
    x = i ^ (0x1E35A7BD, 0x78DFA593, 0xB9BA6A35, 0xE9A5439D)[lane]
    if lane < 2 and i >= CHANGE:
        x ^= 0x86B915C5
    x = ((x ^ (x >> 16)) * 0x7FEB352D) % 2**32
    x = ((x ^ (x >> 15)) * 0x846CA68B) % 2**32
    return ((x if x < 2**31 else x - 2**32) // 8) | 1


def reference(work, hz, profile, retired=None):
    o, _ = pinned()
    base = work / "baseline"
    (binary,) = [p for p in (base / "v5/target/debug/deps").glob("camilladsp-*") if not p.suffix]
    root = work / f"v5-{profile}-{hz}"
    root.mkdir()
    o["prepare"](root, hz)
    opening, offset, count = geometry(hz)
    # O's leading markers include the held blocks, OPEN and next NORMAL.
    with (
        (base / str(hz) / "input.s32").open("rb") as stream,
        (root / "input.s32").open("xb") as out,
    ):
        out.write(stream.read((opening + 2) * N * 16))
        out.write(bytes(N * 16))
        for pos in range(count * N):
            music = pos - offset * N
            if retired is not None and music >= retired:
                music = -1
            optical = -1 if profile == "music" else pos
            out.write(
                struct.pack(
                    "<4i",
                    sample(music, 0),
                    sample(music, 1),
                    sample(optical, 2),
                    sample(optical, 3),
                )
            )
    controls = list(o["controls"](hz))
    # Preserve the order and spacing of O's 272, 304, 368 changes.
    sequence = [controls[i if i < opening + 16 else i + 256] for i in range(opening + 3 + count)]
    assert not any(mute for _, mute, _ in sequence)
    o["write"](root / "controls.json", sequence)
    run(binary, "--ignored", "--exact", "pipeline::reference::ordinary", cwd=root)
    with (root / "ordinary.gains").open() as gains, (root / "gain.words").open("xb") as out:
        for line in gains:
            out.write(struct.pack("<3Q", *json.loads(line)))
    expected = ranges(work, hz, profile, len(sequence) * N)
    expected.update(
        profile=profile,
        rate=hz,
        controls=digest(root / "controls.json"),
        ordinary_pcm=digest(root / "ordinary.s24"),
        binary=digest(binary),
    )
    (root / "expected.json").write_text(json.dumps(expected, sort_keys=True) + "\n")
    print(hz, profile, expected, flush=True)


def ranges(work, hz, profile, end):
    root = work / f"v5-{profile}-{hz}"
    opening, _, blocks = geometry(hz)
    assert end % N == 0 and end <= (opening + 3 + blocks) * N
    held = min(opening * N, end)
    hashes = []
    for name, stride in (("input.s32", 16), ("ordinary.f64", 192), ("gain.words", 24)):
        with (root / name).open("rb") as stream:
            size = stride * (end // N if name == "gain.words" else end)
            data = stream.read(size)
            assert len(data) == size
            hashes.append(sha256(data).hexdigest())
    # No flag from D decides admission. Apply the absolute opening boundary
    # to the original bytes, preserving FIR latency and any filter tails.
    with (root / "ordinary.s24").open("rb") as stream:
        stream.seek(held * 72)
        signal = stream.read((end - held) * 72)
    assert len(signal) == (end - held) * 72
    zeros = bytes(held * 72)
    hashes.extend(sha256(data).hexdigest() for data in (zeros + signal, signal, zeros))
    nonzero = live = 0
    lanes = [0] * 5
    for i, (*samples, silent) in enumerate(struct.iter_unpack("<3s3s3s3s3s57s", signal)):
        assert silent == bytes(57), (hz, held + i, "silent outputs")
        active = [s != bytes(3) for s in samples]
        lanes = [a + b for a, b in zip(lanes, active)]
        nonzero += any(active)
        live += i >= 3 * N and any(active)
    return dict(
        held=held,
        accepted=end - held,
        nonzero=nonzero,
        source_nonzero=live,
        lanes=lanes,
        sha256=hashes,
    )


def controls():
    h = WD / "tools/n100_a/sustained-replay.py"
    j = WD / "evidence/phase-1-j-2026-12-21/replay.py"
    assert digest(h) == "389965e461861028609f72cced7c875627d0566a2bce1c27089cb3e77dbb18ba"
    assert digest(j) == "6f78c861a0ba5a103eb379af6e209dcc208a2fd0fec515cb1b3a39831a09b255"
    assert (
        digest(j.with_name("score.py"))
        == "55cd7a157c52d1bea5f567463a0176bb9c2f23897a7a55c9a92e6875f4f95c2d"
    )
    return runpy.run_path(str(h))["control"], runpy.run_path(str(j))["exchange"]


def fault(case, opening, d, w):
    # The first block is split 17/239. No consumption before the later cut.
    peak = case in ("decisive", "peak", "missed")
    direct = d["direct"]
    if not direct[8] or w["DTRIP001"] != direct:
        return False
    if w["cut"] != [direct[6], "DSP restriction"]:
        return False
    first = case == "decisive"
    frame = opening if first else opening + N
    assert d["missed"] == (case == "missed")
    assert d["input"] == frame + N and d["span"]["start"] == frame
    assert d["through"] == (frame if case == "missing" else frame + N)
    assert d["complete"] == (case != "missing")
    assert d["accepted"] == (0 if first else N)
    assert d["held"] == opening and d["prefix"] == (None if first else [opening, opening + 17])
    assert d["authorized"] == (None if first else frame + N if case == "stale" else frame)
    assert d["backlog"] == d["accepted"] + (N if case == "stale" else 0)
    assert direct[8] == (1 if peak else 2) and direct[5] == d["span"]["ticket"]
    assert d["conversions"] == frame // N + int(case in ("corrupt", "stale"))
    if case in ("corrupt", "stale"):
        assert d["candidate_published"] and d["published"] == [0] * 5
        assert d["decision"] == "Some(Candidate)" and d["fault"] is None
    else:
        assert d["published"] == direct[5:] and not d["candidate_published"]
        assert d["fault"] == ["Peak", 0, frame + 37]
        assert d["decision"] == ("Some(Silence)" if peak else "Some(Discard)")
    return True


def compare(work, path, case, hz, control, exchange):
    s = read(path / "summary.json")
    scorer = work / "host-tree" / TOOLS / "autonomous_plan.py"
    assert runpy.run_path(str(scorer))["replay"](path) == s
    manifest = read(path / "manifest.json")
    log = read(path / "launch/run.json")
    p = plan(hz, case)
    owners = s["owners"]
    assert read(path / "plan.json") == p
    assert log["case"] == (case if case not in ("combined", "music") else "plan")
    assert log["run"] == s["run"] and s["plan_sha256"] == digest(path / "plan.json")
    if s["anomalies"] and s["anomalies"] != ["record loss"]:
        return False
    assert manifest["stable"] and log["reaped_ns"]
    assert manifest["sources"] == read(work / "build/build.json")["sources"]
    d = owners["D"]["diagnostics"]
    w = owners["W"]["diagnostics"]
    o = w["opening"]
    opening, offset, count = geometry(hz)
    opening *= N
    # Even on early withdrawal compare the completed prefix. A direct fault
    # terminates this launch without submitting the reserved block.
    end = d["input"] - (N if d["direct"][8] else 0)
    profile = p["profile"]
    retired = owners["W"]["last"].get("retired", [None, {}])[1]
    if retired.get("music_cut_ns"):
        cursor = owners["F"]["ranges"][0]["through"]
        if cursor < end - opening - (3 + offset) * N:
            assert profile == "combined"
            profile = f"retired-{cursor}"
            if not (work / f"v5-{profile}-{hz}").exists():
                reference(work, hz, profile, cursor)
    expected = ranges(work, hz, profile, end)
    for name, value in expected.items():
        assert d[name] == value, (path, name, end, d[name], value)
    if o["baseline"] != [4, 512, 0] or o["credited"] != opening - 512 or not o["issued"][2]:
        return False
    assert o["open"] == opening and o["required"] == o["credited"]
    assert o["lease"] == log["window"]["stop_ns"]
    assert w["run"] == s["run"] and d["registered"]
    assert log["closed_ns"] < s["start_ns"] - log["request"]["advance_ns"] <= o["issued"][0]
    for i, (issued, receipt) in enumerate(zip(o["issued"], o["receipts"])):
        if receipt:
            assert issued <= receipt < issued + 10 * MS
        if i:
            assert 0 < o["receipts"][i - 1] < issued
    if case in FAULTS:
        if s["lost_records"] or not fault(case, opening, d, w):
            return False
        assert retired["cut_ns"] == d["direct"][6] <= retired["trip_admitted_ns"]
        assert retired["trip_admitted_ns"] <= retired["assert_requested_ns"]
        if case == "missed":
            if retired["notice_mask"] or any(retired["first_hints"]):
                return False
            assert retired["trip_admitted_ns"] < w["reads"]["prior_limit"][0]
        assert bool(o["receipts"][2]) == (case != "decisive")
        assert not o["confirmed"] and not s["music_frames"] and not s["optical_frames"]
    else:
        if not o["confirmed"] or not control(path, s):
            return False
        assert o["normal"] == opening + N and 0 < o["receipts"][2] < s["start_ns"]
        if case == "prefix":
            # Use the existing detailed control to check W's actual inhibition
            # across OPEN, independently of D's gate and accepted counts.
            records = read(path / "launch/W")["records"]
            last = 0
            for _, (at, kind, facts) in records:
                if kind == "service" and at < s["start_ns"]:
                    assert facts["inhibited"] and facts["revision"] == 0
                    last = at
            assert last >= o["receipts"][2]
        if case in ("music", "combined"):
            assert log["returned_ns"] >= o["lease"] >= s["end_ns"]
            assert s["due_frames"] == hz * 720 // 1000 == s["music_frames"]
            assert s["optical_frames"] == (0 if case == "music" else s["due_frames"])
            assert s["renderer_renewals"] >= 2 and s["demand_renewals"] >= 2
            assert w["cut"] == [o["lease"], "finish"] and not d["backlog"]
            assert d["through"] == d["input"] == o["next"] == opening + (3 + count) * N
            assert d["authorized"] == d["through"]
            assert d["prefix"] == [opening, opening + 17] and min(d["lanes"]) > 0
            assert d["source_nonzero"] > 0 and d["conversions"] == d["input"] // N
            assert owners["F"]["ranges"][0]["through"] == (count - offset) * N > CHANGE
            assert all(
                a["through"] == b["through"]
                for a, b in zip(owners["F"]["ranges"], owners["D"]["ranges"])
            )
            first = owners["F"]["last"]["opening"][1]
            assert first["continuous"] and first["cursor"] == 0
            assert first["q_ns"] == 4 * MS
            assert (
                first["first_commit_ns"] <= s["first_music_ns"] < first["first_commit_ns"] + 4 * MS
            )
            assert s["first_music_ns"] + 600 * MS < s["end_ns"]
            ack = owners["W"]["last"]["demand_accepted"][1]
            req = ack["receipt"]
            assert (
                ack["issued_ns"]
                == req["intent"]["issued_ns"]
                <= req["intent"]["observed_ns"]
                <= req["checked_ns"]
                <= ack["accepted_ns"]
                < ack["lease_end_ns"]
                == ack["issued_ns"] + 300 * MS
            )
            if w["pulse"]["witness_ns"] is None:
                print(path.name, "last pulse lacks witness", flush=True)
                return False
            exchange(owners)
    return True


def launch(work, hz, case, path):
    request = path.with_suffix(".json")
    request.write_text(json.dumps(plan(hz, case), sort_keys=True) + "\n")
    args = [] if case in ("music", "combined") else ["--control", case]
    with path.with_suffix(".log").open("xb") as out:
        return subprocess.call(
            [
                HOST,
                "-B",
                work / "host-tree" / TOOLS / "autonomous.py",
                work / "build",
                path,
                "--plan",
                request,
                *args,
            ],
            cwd=work / str(hz),
            stdout=out,
            stderr=subprocess.STDOUT,
        )


def review(work):
    """Reconstruct the archived audio prefixes. Live ordering needs fresh launches."""
    m = read(HERE / "manifest.json")
    current = read(work / "manifest.json")
    for key in ("after", "baseline", "graphs", "joined", "lock", "ordinary", "revisions"):
        assert current[key] == m[key], key
    assert additions() == m["sources"]
    for hz in RATES:
        assert read(work / str(hz) / "projection.json") == m["projection"][str(hz)]
    for name, old in m["references"].items():
        root = work / name
        if not root.exists() and old["profile"].startswith("retired-"):
            reference(work, old["rate"], old["profile"], int(old["profile"].split("-")[1]))
        new = read(root / "expected.json")
        # Path-dependent debug binaries can differ in fresh exports.
        del new["binary"], old["binary"]
        assert new == old, name
    data = HERE / "attempts.ndjson"
    assert digest(data) == m["attempts"]["sha256"]
    rows = list(map(json.loads, data.read_text().splitlines()))
    assert len({r["run"] for r in rows}) == len(rows) == m["attempts"]["count"]
    checked = 0
    for row in rows:
        case, hz = row["case"], row["hz"]
        if case.startswith("dev-"):
            continue
        p = plan(hz, case)
        assert sha256((json.dumps(p, sort_keys=True) + "\n").encode()).hexdigest() == row["plan"]
        profile = p["profile"]
        if row["progress"][3]:
            profile = f"retired-{row['prefix'][0]}"
        end = row["input"] - (N if row.get("direct") else 0)
        expected = ranges(work, hz, profile, end)
        for key in ("accepted", "held", "nonzero"):
            assert row[key] == expected[key], (row["run"], key)
        assert row["pcm"] == expected["sha256"][3], row["run"]
        if row["reached"]:
            assert row["range_hashes"] == expected["sha256"], row["run"]
        else:
            assert row["ranges"] == checksum(expected["sha256"]), row["run"]
        checked += 1
    print(checked, "closed audio prefixes reproduced")


def main(work, stage, cases):
    if stage == "review":
        review(work)
        return
    if stage == "reference":
        for hz in RATES:
            for profile in ("music", "combined"):
                reference(work, hz, profile)
        return
    control, exchange = controls()
    runs = work / "attempts"
    runs.mkdir(exist_ok=True)
    todo = set(cases or (f"{hz}-{case}" for hz in RATES for case in CASES))
    reached = set()
    for key in sorted(todo):
        rate, case = key.split("-", 1)
        hz = int(rate)
        assert hz in RATES and case in CASES
        if stage == "launch":
            path = runs / f"{key}-{len(list(runs.glob(key + '-*.log'))) + 1:03}"
            code = launch(work, hz, case, path)
            if code:
                print(path.name, "launcher returned", code, flush=True)
            paths = [path]
        else:
            paths = sorted(p.with_suffix("") for p in runs.glob(key + "-*.log"))
        for path in paths:
            if not (path / "summary.json").exists():
                print(path.name, "no summary")
                continue
            result = read(path / "summary.json")
            ok = compare(work, path, case, hz, control, exchange)
            print(
                path.name,
                result["status"],
                (result["first_blocker"] or {}).get("reason"),
                "reached" if ok else "miss",
                flush=True,
            )
            if ok:
                reached.add(key)
    if todo - reached:
        print("Unreached", *sorted(todo - reached))
        if stage == "check":
            raise SystemExit(1)
