"""Private, device-free Phase 1 O exports and comparison. Run from the DSP root."""

import hashlib
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import yaml

HERE = Path(__file__).resolve().parent
DATA = Path("../CarmillaBackend/.n100/p0-recovery-20261213/installed/etc/camilladsp")
DSP = "8c2624800a6a0c052a46d225b61d11ecb9fcd2ce"
V5 = "49ffe5be49fa49e1506fc081abeb7537e7a8169d"
IPC = "2268d29c877cdde8eb495b05993c0756568b6977"
LOCK = "ef788b87874a10ab2988ac67667259f7765db8a781f26772770766f8060e3ec2"
CATALOG = "4dc4eec7742551c1eb2779a4a358895773761170d81dc9570915596c06423cbe"
N = 256
STRIDE = 24 * 3


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verified(path, expected):
    data = path.read_bytes()
    assert hashlib.sha256(data).hexdigest() == expected, path
    return data


def write(path, data):
    path.write_text(json.dumps(data, sort_keys=True, allow_nan=False))


def prepare(root, rate):
    catalog = DATA / "protection-identities.json"
    (row,) = (
        r
        for r in json.loads(verified(catalog, CATALOG))["configs"]
        if r["path"] == f"prepared-{rate}.yml"
    )
    src = DATA / row["path"]
    graph = yaml.safe_load(verified(src, row["artifact_sha256"]))
    d = graph["devices"]
    assert (d["samplerate"], d["chunksize"]) == (rate, N)
    assert d.pop("adjust_period") is None
    d["adjust_interval_s"] = 10.0
    for old, unit in [
        ("silence_timeout", "s"),
        ("rate_measure_interval", "s"),
        ("volume_ramp_time", "ms"),
    ]:
        d[old + "_" + unit] = d.pop(old)
    assets = {}
    combos = {}
    for name, f in graph["filters"].items():
        p = f["parameters"]
        if f["type"] == "Delay":
            p["delay_unit"] = p.pop("unit")
        if f["type"] == "Volume":
            p["ramp_time_ms"] = p.pop("ramp_time")
        if f["type"] == "Conv":
            rel = Path(p["filename"]).relative_to("/etc/camilladsp")
            assert p["type"] == "Raw" and p["format"] == "F64_LE"
            assert p["skip_bytes_lines"] is None and p["read_bytes_lines"] is None
            expected = p.pop("coefficients_sha256")
            raw = verified(DATA / rel, expected)
            assets[name] = [len(raw) // 8, expected]
            for dest in (root / rel, root / "verified" / rel.name):
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(raw)
                assert digest(dest) == expected
            p["filename"] = str(rel)
        if f["type"] == "BiquadCombo":
            combos[name] = p
    if rate == 44100:
        assert not combos and {k: v[0] for k, v in assets.items()} == {
            "mid_hp": 4096,
            "sub_lp": 4096,
            "tweeter_hp": 256,
            "mid_lp": 256,
        }
    else:
        assert not assets and len(combos) == 4
        for name, freq in [("mid_hp", 80), ("mid_lp", 3000), ("sub_lp", 80), ("tweeter_hp", 3000)]:
            kind = "Highpass" if name.endswith("_hp") else "Lowpass"
            assert combos[name] == dict(type="LinkwitzRiley" + kind, order=4, freq=freq)
    p = graph.pop("processors")["protection"]["parameters"]
    profile = row["protection"]["profile"]
    assert p == profile["parameters"]
    route = p.pop("routing_sha256")
    p.pop("activity")
    graph["protection"] = dict(name="protection", channels=24, mode="Managed", parameters=p)
    write(root / "managed.json", graph)
    guard = graph.pop("protection")
    last = graph["pipeline"].pop()
    assert guard["name"] == last["name"] == "protection" and last["type"] == "Processor"
    write(root / "ordinary.json", graph)

    # Derive the independent minimum from the parity fixture, never from the edit.
    parity = subprocess.check_output(["git", "show", f"{DSP}:testdata/protection-parity.yml"])
    targets = yaml.safe_load(parity)["processors"]["protection"]["parameters"]
    targets.pop("routing_sha256")
    targets.pop("activity")
    actual = {}
    for name, signal in targets["destinations"].items():
        kinds = sorted(v["kind"] for v in targets["policies"].values() if name in v["targets"])
        actual[name] = dict(targets["signals"][signal], required_kinds=kinds)
    assert row["destinations"] == actual
    write(root / "requirements.json", dict(calibration=1, targets=targets))
    identity = dict(
        yaml=row["artifact_sha256"],
        semantic=row["semantic_sha256"],
        route=route,
        profile=row["protection"]["profile_sha256"],
        fir=assets,
        managed=digest(root / "managed.json"),
        ordinary=digest(root / "ordinary.json"),
        requirements=digest(root / "requirements.json"),
    )
    binding = hashlib.sha256(json.dumps(["phase-1-o", DSP, identity], sort_keys=True).encode())
    identity["binding"] = int.from_bytes(binding.digest()[:8], "little")
    write(root / "scope.json", [rate, identity["binding"]])
    return identity


def controls(rate):
    window = math.ceil(2 * rate / N)
    first = window + 2
    second = first + 537 + window
    fade = round(0.400 * rate / N)
    commands = {
        0: "hold",
        1: "observe",
        first: "open",
        first + 536: "observe",
        second: "open",
        second + 16 + fade: "hold",
    }
    for i in range(second + 176):
        k, j = i - first, i - second
        aux = [0] * 4 if k < 272 else [-6, -3, -9, -6] if k < 304 else [18, 12, 6, 6]
        main = 3 if k < 368 else -6 if j < 94 else -12
        yield [[main, *aux], 448 <= k < 456 or 16 <= j < 96, commands.get(i, "")]


def generate(root, rate, generator):
    schedule = list(controls(rate))
    write(root / "controls.json", schedule)
    with (root / "input.s32").open("wb") as stream:
        subprocess.run([generator, str(rate), "short"], stdout=stream, check=True)
    assert (root / "input.s32").stat().st_size == len(schedule) * N * 16


def lr4(samples, freq, high):
    # Bilinear Butterworth pair, direct form I, independent of the v5 cascade.
    k = math.tan(math.pi * freq / 48000)
    norm = 1 + math.sqrt(2) * k + k * k
    a1, a2 = 2 * (k * k - 1) / norm, (1 - math.sqrt(2) * k + k * k) / norm
    b = (1 if high else k * k) / norm
    for _ in range(2):
        x1 = x2 = y1 = y2 = 0.0
        result = []
        for x in samples:
            y = b * (x + (-2 if high else 2) * x1 + x2) - a1 * y1 - a2 * y2
            result.append(y)
            x2, x1, y2, y1 = x1, x, y1, y
        samples = result
    return samples


def impulses(root, rate, opening):
    # Up to 4351 taps in series. Allow 8192 frames for decay between impulses.
    if rate == 44100:

        def taps(name):
            raw = (root / "verified" / f"{name}.raw").read_bytes()
            return struct.unpack(f"<{len(raw) // 8}d", raw)

        high, low = taps("mid_hp"), taps("mid_lp")
        mid = [0.0] * (len(high) + len(low) - 1)
        for i, a in enumerate(high):
            for j, b in enumerate(low):
                mid[i + j] += a * b
        responses = taps("tweeter_hp"), mid, taps("sub_lp")
    else:
        delta = [1.0] + [0.0] * (32 * N - 1)
        responses = (
            lr4(delta, 3000, True),
            lr4(lr4(delta, 80, True), 3000, False),
            lr4(delta, 80, False),
        )
    maximum = 0.0
    with (root / "ordinary.f64").open("rb") as stream:
        for source, scale in enumerate((0.025, -0.025, 0.00625, -0.00625)):
            start = (opening + 32 * (source + 1)) * N
            stream.seek(start * 24 * 8)
            for block in range(32):
                data = struct.unpack("<6144d", stream.read(24 * N * 8))
                for i in range(N):
                    offset = block * N + i - 37
                    for lane in range(5):
                        response = responses[lane // 2]
                        expected = 0.0
                        if (lane == 4 or lane % 2 == source % 2) and 0 <= offset < len(response):
                            expected = scale * response[offset] * (0.125 if lane == 4 else 1)
                        error = abs(data[lane * N + i] - expected)
                        assert error <= 2**-38, (
                            "impulse",
                            lane,
                            start + block * N + i,
                            expected,
                            error,
                        )
                        maximum = max(error, maximum)
    return maximum


def check_applied(rows, rate, first, second):
    fade = round(0.400 * rate / N)
    for i, row in enumerate(rows):
        k, j = i - first, i - second
        ramp_up = 456 <= k < 456 + fade or 96 <= j < 96 + fade
        muted = 448 <= k < 456 or 16 <= j < 96
        expected = "Opening" if ramp_up else "Muted" if muted else "Observable"
        assert row["main"] == expected, row
        if ramp_up or muted:
            assert row["credit"] == 0, row
        assert all(v <= cap for v, cap in zip(row["db"], [0, 12, 6, 0, 0])), row
        if 16 + fade <= j < 96:
            assert row["gain"] == [1, 0, 0], row
        if row["gain"][0] == 2:
            start, end = struct.unpack("<ff", struct.pack("<II", *row["gain"][1:]))
            assert start == rows[i - 1]["db"][0] and end == row["db"][0], row
            assert (end > start) == ramp_up, row
    assert rows[0]["db"] == [0] * 5
    assert rows[first + 303]["db"] == [0, -6, -3, -9, -6]
    assert rows[first + 367]["db"] == [0, 12, 6, 0, 0]
    assert rows[first + 447]["db"][0] == -6
    assert rows[-1]["db"][0] == -12


def score(root, rate):
    rows = list(map(json.loads, (root / "healthy.jsonl").read_text().splitlines()))
    window = math.ceil(2 * rate / N)
    first, second = window + 2, 2 * window + 539
    fade = round(0.400 * rate / N)
    assert len(rows) == second + 176
    assert len({row["id"] for row in rows}) == 1
    installed = json.loads((root / "installed.json").read_bytes())
    assert installed["required_frames"] == window * N
    assert sorted(installed["targets"]) == sorted(
        [
            [policy, speaker, lane, kind, 1, raw, effective]
            for lane, speaker in enumerate(["tw_l", "tw_r"])
            for policy, kind, raw, effective in [
                ("hf_peak", "peak", 0, 0),
                ("hf_freeze", "frozen", 2 * rate, window * N),
            ]
        ]
    )
    for opening in (first, second):
        baseline = opening - window - 1
        for n, row in enumerate(rows[baseline:opening]):
            assert row["credit"] == n * N and row["ready"] == (n == window), row
            assert row["gate"] == "Observing" and row["context"] == "PreRelease", row
        assert rows[opening]["context"] == "PreRelease" and rows[opening]["ready"]
        assert rows[opening + 1]["context"] == "Normal" and rows[opening + 1]["credit"] == 0
    check_applied(rows, rate, first, second)
    signal = useful = nonzero = 0
    lanes = [0] * 5
    zeros = bytes(N * STRIDE)
    accepted = hashlib.sha256()
    with (root / "output.s24").open("rb") as out, (root / "ordinary.s24").open("rb") as ref:
        for i, row in enumerate(rows):
            admit = first <= i < first + 456 or second <= i < second + 16 + fade
            assert row["start"] == i * N and row["history"] == (i + 1) * N, row
            assert row["signal"] == admit and (row["gate"] == "Open") == admit, row
            pre = i <= first or first + 536 <= i <= second
            assert row["context"] == ("PreRelease" if pre else "Normal"), row
            assert row["accepted"] == (N if admit else 0), row
            data, upstream = out.read(len(zeros)), ref.read(len(zeros))
            assert len(data) == len(upstream) == len(zeros)
            expected = upstream if admit else zeros
            if data != expected:
                b = next(j for j, (a, v) in enumerate(zip(data, expected)) if a != v)
                raise AssertionError(
                    (
                        "S24_3_LE" if admit else "containment",
                        b % STRIDE // 3,
                        i * N + b // STRIDE,
                        data[b],
                        expected[b],
                    )
                )
            if not admit:
                continue
            signal += N
            accepted.update(data)
            k = i - first
            if 150 <= k < 176:
                assert data == zeros, row
            counts = [0] * 5
            for n in range(N):
                frame = data[n * STRIDE : (n + 1) * STRIDE]
                assert frame[15:] == zeros[15:STRIDE], ("silent lanes", i * N + n)
                if frame[:15] != zeros[:15]:
                    nonzero += 1
                    if k < 16 or k >= 176:
                        useful += 1
                for lane in range(5):
                    counts[lane] += frame[lane * 3 : lane * 3 + 3] != zeros[:3]
            if k in (0, 1, 200, 232, 260, 350) or i in (second, second + 1):
                assert min(counts) > 0, (i, counts)
            lanes = [a + b for a, b in zip(lanes, counts)]
        assert not out.read(1) and not ref.read(1)
    assert useful > 0
    cases = {}
    for path in sorted(root.glob("*.jsonl")):
        if path.name != "healthy.jsonl":
            cut, following = map(json.loads, path.read_text().splitlines())
            name = cut.pop("case")
            cases[name] = dict(cut, following=following)
    assert len(cases) == 10
    stages = {"pre_held": 0, "pre_signal": 0, "normal_held": 0, "normal_signal": 0}
    for row in rows:
        context = "pre" if row["context"] == "PreRelease" else "normal"
        stages[context + ("_signal" if row["signal"] else "_held")] += 1
    return dict(
        id=rows[0]["id"],
        blocks=len(rows),
        stages=stages,
        through=rows[-1]["history"],
        signal=signal,
        held=len(rows) * N - signal,
        nonzero=nonzero,
        steady_nonzero=useful,
        per_lane=lanes,
        opened=[first * N, second * N],
        first_normal=(first + 1) * N,
        impulse_max_error=impulses(root, rate, first),
        last_ticket=rows[-1]["ticket"],
        sha256={
            name: digest(root / name)
            for name in [
                "controls.json",
                "input.s32",
                "installed.json",
                "ordinary.f64",
                "ordinary.s24",
                "healthy.jsonl",
                "output.s24",
            ]
        }
        | {"accepted": accepted.hexdigest()},
        controls=cases,
    )


def combined(generator, rate):
    """Fingerprint the later input only. Never pace or run the long DSP workload here."""
    result = {}
    blocks = math.ceil(360 * rate / N)
    with subprocess.Popen([generator, str(rate), "combined"], stdout=subprocess.PIPE) as proc:
        for part, frames in (
            ("warmup", 60 * rate),
            ("measurement", 300 * rate),
            ("overhang", blocks * N - 360 * rate),
        ):
            sha = hashlib.sha256()
            remaining = frames * 16
            while remaining:
                data = proc.stdout.read(min(remaining, 65536))
                assert data, (part, remaining)
                sha.update(data)
                remaining -= len(data)
            result[part] = dict(frames=frames, sha256=sha.hexdigest())
        assert not proc.stdout.read(1) and proc.wait() == 0
    return result


def export(repo, revision, dest, *paths):
    dest.mkdir()
    with subprocess.Popen(
        ["git", "-C", repo, "archive", revision, *paths], stdout=subprocess.PIPE
    ) as archive:
        subprocess.run(["tar", "-xf", "-", "-C", dest], stdin=archive.stdout, check=True)
        assert archive.wait() == 0


def build(work, protected):
    tree = work / ("peer" if protected else "v5")
    target = tree / "target"
    export(".", DSP if protected else V5, tree)
    # Reuse the retained host lock even in an export with no ignored files.
    archive = HERE.parent / "phase-1-b/originals.tar.xz"
    with (tree / "Cargo.lock").open("wb") as lock:
        subprocess.run(["tar", "-xJOf", archive, "Cargo.lock"], stdout=lock, check=True)
    assert digest(tree / "Cargo.lock") == LOCK
    env = dict(
        os.environ,
        CARGO_TARGET_DIR=str(target),
        CARGO_NET_OFFLINE="true",
        CARGO_PROFILE_TEST_DEBUG="0",
        CARGO_PROFILE_DEV_DEBUG="0",
    )
    extra = []
    if protected:
        ipc = work / "ipc"
        export("../CarmillaIPC", IPC, ipc, "Cargo.toml", "Cargo.lock", "src")
        subprocess.run(["cargo", "build", "--frozen", "--quiet", "--lib"], cwd=ipc, env=env, check=True)
        subprocess.run(
            ["patch", "--quiet", "-F0", "-p1", "-i", HERE / "peer.patch"], cwd=tree, check=True
        )
        shutil.copyfile(HERE / "workload.rs", tree / "src/protection/peer/workload.rs")
        env["D_REGISTRATION"] = "{}"  # No registered endpoint, launcher or J/K inputs.
        extra = [
            "--",
            "--cfg",
            "carmilla_peer",
            "--extern",
            f"carmilla_ipc={target}/debug/libcarmilla_ipc.rlib",
            "-D",
            "warnings",
        ]
    else:
        shutil.copyfile(HERE / "reference.rs", tree / "src/reference.rs")
        with (tree / "src/pipeline.rs").open("a") as out:
            out.write('\n#[cfg(test)]\n#[path = "reference.rs"]\nmod reference;\n')
    result = subprocess.run(
        [
            "cargo",
            "rustc",
            "--frozen",
            "--quiet",
            "--lib",
            "--profile",
            "test",
            "--features",
            "serde_json/float_roundtrip",
            "--message-format=json-render-diagnostics",
            *extra,
        ],
        cwd=tree,
        env=env,
        stdout=subprocess.PIPE,
        check=True,
    )
    (binary,) = (
        r["executable"] for r in map(json.loads, result.stdout.splitlines()) if r.get("executable")
    )
    return binary


def emit(**record):
    print(json.dumps(record, sort_keys=True), flush=True)


def replay(work):
    generator = work / "stimulus"
    sources = ["stimulus.rs", "reference.rs", "workload.rs", "peer.patch", "replay.py"]
    emit(
        workload="phase-1-o",
        dsp=DSP,
        v5=V5,
        ipc=IPC,
        lock=LOCK,
        catalog=CATALOG,
        sources={name: digest(HERE / name) for name in sources},
    )
    subprocess.run(
        ["rustc", "--edition", "2024", "-O", "-D", "warnings", HERE / "stimulus.rs", "-o", generator],
        check=True,
    )
    identities = {}
    for rate in (44100, 48000):
        root = work / str(rate)
        root.mkdir()
        identities[rate] = prepare(root, rate)
        generate(root, rate, generator)
    ordinary = build(work, False)
    peer = build(work, True)
    for rate, identity in identities.items():
        root = work / str(rate)
        emit(rate=rate, graph=identity, combined=combined(generator, rate))
        for binary, name in [
            (ordinary, "pipeline::reference::ordinary"),
            (peer, "protection::peer::workload::retained"),
        ]:
            subprocess.run(
                [binary, "--ignored", "--exact", name, "--nocapture"],
                cwd=root,
                stdout=sys.stderr,
                check=True,
                timeout=180,
            )
        result = score(root, rate)
        cases = result.pop("controls")
        emit(rate=rate, healthy=result)
        for name, row in cases.items():
            emit(rate=rate, case=name, observed=row)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    with tempfile.TemporaryDirectory(prefix="carmilla-phase-1-o-", dir="/tmp") as tmp:
        replay(Path(tmp))
