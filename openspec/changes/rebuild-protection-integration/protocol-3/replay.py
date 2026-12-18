"""Reproduce the two owners' offline exchange into an empty scratch export."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

from dsp import BLOCK, MS
from exchange import exchange

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MANIFEST = "0ea237139cec0ab6730cc8c70ace3235b4e93186063c1057d4662d6d9fbc98b8"


def build(executable):
    cargo = subprocess.check_output(
        ["cargo", "build", "--frozen", "--lib", "--message-format=json"], cwd=ROOT
    )
    libs = {
        row["target"]["name"]: f
        for row in map(json.loads, cargo.splitlines())
        if row["reason"] == "compiler-artifact"
        for f in row["filenames"]
        if f.endswith(".rlib")
    }
    args = [
        "rustc",
        "--edition=2024",
        "-Dwarnings",
        "-Ldependency=" + str(Path(libs["camilladsp"]).parent / "deps"),
    ]
    for lib in ("camilladsp", "serde_json", "yaml_serde"):
        args.extend(["--extern", lib + "=" + libs[lib]])
    subprocess.run([*args, HERE / "candidate.rs", "-o", executable], check=True)


def read(path):
    return list(map(json.loads, path.read_bytes().splitlines()))


def capture(scratch):
    bundle = scratch / "watchdog"
    shutil.copytree(ROOT.parent / "CamillaWatchdog/evidence/phase-1-protocol-3", bundle)
    assert hashlib.sha256((bundle / "SHA256SUMS").read_bytes()).hexdigest() == MANIFEST
    subprocess.run(["sha256sum", "-c", "SHA256SUMS"], check=True, cwd=bundle)
    engine = scratch / "candidate"
    build(engine)
    for name in ("first", "aligned", "clock", "negative"):
        out = scratch / name
        out.mkdir()
        # The next block has no source time in inputs.json. Inject a distinct event.
        exchange(
            bundle,
            engine,
            out,
            name != "first",
            9 * MS if name == "aligned" else 10 * MS,
            negative=name == "negative",
        )
        with (out / "watchdog.ndjson").open("wb") as stream:
            subprocess.run(
                [
                    sys.executable,
                    "-B",
                    bundle / "replay.py",
                    "--dsp",
                    out / "dsp.bin",
                    "--index",
                    out / "index.ndjson",
                ],
                stdout=stream,
                check=True,
                cwd=bundle,
            )


def differences(events, raw, reference):
    # First changed byte of each unequal packet. Absolute offsets are in the DSP file.
    for event in events:
        if event[1] == "D":
            _, _, off, n = event
            for i in range(off, off + n):
                if raw[i] != reference[i]:
                    yield [off, i, raw[i], reference[i]]
                    break


def delta(row, base):
    return {k: row.get(k) for k in sorted(row.keys() | base.keys()) if row.get(k) != base.get(k)}


def verify(expected, d, w):
    case = d["case"]
    r = expected["rates"][str(d["rate_hz"])]
    n, end = r["candidate"]
    assert case in expected["forks"] and not w["arm"] and not w["music"]
    assert w["stop"] == (case == "retire-clean") and w["closure"] == "unproved"
    assert w["physical"] == expected["physical"]
    assert w["digital_open"] == (n if case in ("normal", "forward") else None)
    if "candidate" in d:
        assert d["floor"] == n and d["credit"] == r["credited"] and d["baseline"] == BLOCK
        assert d["candidate"]["end"] == end
    if case == "normal":
        assert d["u_ns"] == r["u_ns"] and w["normal_from"] == end
    elif case == "peak+bad-meter":
        assert w["trips"][0]["frame"] == r["peak"] and w["errors"] == ["telemetry"]
    elif case == "late":
        assert d["gate"] and w["unsettled"] == [23]
    elif case == "partial":
        assert d["partial_reset"] == "incident digest" and w["reset"] == 4
    elif case == "reset+retrip":
        assert d["reset"] == w["reset"] == 5 and d["trip"] == w["latch"] == 2
        assert w["trips"][1]["frame"] == r["retrip"]
    elif case in ("stored", "private"):
        assert w["expiry_ns"] == d["u_ns"] + 12 * MS
        assert w["attribution"] == ("known" if case == "stored" else "unknown")
    elif case in ("finite", "forward"):
        m = d["markers"]
        assert m["assessed"] and not any(m[k] for k in ("short", "shifted", "substituted"))
        assert m["ring"] == (case == "forward") and m["held_zero"] == (case == "finite")
        if case == "finite":
            assert d["join_probes"] == [True, False, False] and d["join"]["slack_ns"] > 0
            for role, gap in zip(("C", "B"), d["gaps"], strict=True):
                assert gap["missing"] == {role: 1} and not gap["writer_allowed"]
    elif case.startswith("retire-"):
        assert w["valid_seal"] == d["seal_valid"]
        assert (w.get("uncertain") or []) == d["disputed"]
        assert w["accepted_end"] == d["accepted"][1]


def compare(scratch):
    bundle = scratch / "watchdog"
    expected = json.loads((HERE / "expected.json").read_text())
    reference = (bundle / "synthetic-dsp.bin").read_bytes()
    # Read peer observations for comparison only after all imports.
    assert (scratch / "clock/dsp.bin").read_bytes() == reference
    assert (scratch / "clock/watchdog.ndjson").read_bytes() == (
        bundle / "observed.ndjson"
    ).read_bytes()
    negative = scratch / "negative"
    probes = {}
    for d, w in zip(
        read(negative / "local.ndjson"), read(negative / "watchdog.ndjson"), strict=True
    ):
        assert d["trip"] == 1 and not d["gate"] and w["digital_open"] is None
        probes[d["rate_hz"]] = (d, w)
    runs = {}
    for name in ("first", "aligned", "clock"):
        p = scratch / name
        raw = (p / "dsp.bin").read_bytes()
        runs[name] = list(
            zip(
                read(p / "local.ndjson"),
                read(p / "watchdog.ndjson"),
                [
                    list(differences(events, raw, reference))
                    for _, _, _, events in read(p / "index.ndjson")
                ],
                strict=True,
            )
        )
    with (scratch / "receipts.ndjson").open("w") as stream:
        for first, aligned, clock in zip(*runs.values(), strict=True):
            d, w, _ = clock
            verify(expected, d, w)
            row = dict(
                dsp=d,
                watchdog=w,
                first_dsp=delta(first[0], d),
                first_watchdog=delta(first[1], w),
                first_bytes=first[2],
                aligned_bytes=aligned[2],
                aligned_watchdog=delta(aligned[1], w),
            )
            if d["case"] == "peak+bad-meter":
                probe, peer = probes[d["rate_hz"]]
                row["negative"] = dict(
                    sample=-1.0, polarity=2, dsp=delta(probe, d), watchdog=delta(peer, w)
                )
            print(json.dumps(row, separators=(",", ":")), file=stream)
    for name, rows in runs.items():
        print(
            name,
            sum(d["rx"] for d, _, _ in rows),
            "accepted W requests,",
            sum(not diffs and "refused" not in d for d, _, diffs in rows),
            "byte matches,",
            sum(w == ref for (_, w, _), (_, ref, _) in zip(rows, runs["clock"])),
            "W row matches",
        )


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Use Python without optimization")
    scratch = Path(sys.argv[1]).resolve()
    capture(scratch)
    compare(scratch)
