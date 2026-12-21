"""Private U comparison. Run with python3 -IB from the DSP root."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

U = Path(__file__).resolve().parent
PHASE_O = U.with_name("phase-1-o")
C = Path("../CarControl/tools/phase1_u").resolve()
DSP = "defbb83528747e7f1952cd09d503fff314c547f6"
CAR = "da22fa7fdcd94dd8a3031091b6e111bd2f254dd1"
IPC = "2268d29c877cdde8eb495b05993c0756568b6977"
RATES = (44100, 48000)
N = 256
STRIDE = 72


def sha(data):
    return hashlib.sha256(data).hexdigest()


def check(path, expected):
    actual = sha(path.read_bytes())
    if actual != expected:
        raise ValueError(f"{path}: expected {expected}, got {actual}")


def run(*args, **kw):
    subprocess.run(args, check=True, **kw)


def load_o():
    check(PHASE_O / "replay.py", "4d3ab5f7dd06603f12d2df6885c6df0faaf231e96f91a0248fef403ba7247717")
    spec = importlib.util.spec_from_file_location("phase1_o", PHASE_O / "replay.py")
    o = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(o)
    check(
        PHASE_O / "results.ndjson",
        "72c8d79fe00f25d238f377cc638691a15500a0630dc3bb863620befb6b07ef4c",
    )
    saved = list(map(json.loads, (PHASE_O / "results.ndjson").read_text().splitlines()))
    for name, digest in saved[0]["sources"].items():
        check(PHASE_O / name, digest)
    assert o.IPC == IPC
    return o, saved


def prepare(work, o, saved, ordinary):
    generator = work / "stimulus"
    run(
        "rustc",
        "--edition",
        "2024",
        "-O",
        "-D",
        "warnings",
        PHASE_O / "stimulus.rs",
        "-o",
        generator,
    )
    for rate in RATES:
        folder = work / str(rate)
        folder.mkdir(exist_ok=True)
        graph = o.prepare(folder, rate)
        assert graph == next(r["graph"] for r in saved if r.get("rate") == rate and "graph" in r)
        o.generate(folder, rate, generator)
        hashes = next(
            r["healthy"]["sha256"] for r in saved if r.get("rate") == rate and "healthy" in r
        )
        check(folder / "input.s32", hashes["input.s32"])
        opening = (2 * rate + N - 1) // N + 2
        for clear in (False, True):
            controls = [
                [[3, 0, 0, 0, 0], i >= opening + 2 and (not clear or i < opening + 6), ""]
                for i in range(opening + 7)
            ]
            o.write(folder / "controls.json", controls)
            run(
                ordinary,
                "--ignored",
                "--exact",
                "pipeline::reference::ordinary",
                cwd=folder,
                stdout=sys.stderr,
            )
            if not clear:
                for ext in ("s24", "f64"):
                    (folder / f"ordinary.{ext}").replace(folder / f"continuing.{ext}")


def replace(path, needle, replacement):
    text = path.read_text()
    assert text.count(needle) == 1, (path, needle)
    path.write_text(text.replace(needle, replacement))


def instrument(src, variant):
    # No priority request even on a host that could grant one.
    replace(
        src / "processing.rs",
        "let thread_handle =\n        match promote_",
        "let thread_handle = if cfg!(carmilla_peer) { None } else {\n        match promote_",
    )
    replace(
        src / "processing.rs",
        "        };\n\n    barrier_proc.wait();",
        "        } };\n\n    barrier_proc.wait();",
    )
    replace(
        src / "protection/peer.rs",
        "let mut block = pipeline.candidate(frames)?;",
        """let mut block = pipeline.candidate(frames)?;
        if inject("remute") || inject("missing") {
            pipeline.params.set_mute(0, true);
        }""",
    )
    with (src / "websocket_server/mod.rs").open("a") as out:
        out.write("\n" + (U / "commands.rs").read_text())
    with (src / "protection/peer/pcm.rs").open("a") as out:
        out.write("""
impl Sink {
    pub(super) fn prefix(&self) -> &[u8] {
        &self.accepted[..self.cursor * STRIDE]
    }
}
""")
    observer = "Some(p.main_word())" if variant == "candidate" else "None"
    observed = f"fn observed_word(p: &crate::ProcessingParameters) -> Option<u64> {{ let _ = p; {observer} }}\n"
    (src / "protection/peer/workload.rs").write_bytes(
        (PHASE_O / "workload.rs").read_bytes() + observed.encode() + (U / "probe.rs").read_bytes()
    )


def verify_sources(src, stage):
    expected = {
        "before": "63723ea7fb60fada5bb42e0717822ec191f5693e3d41e76f4b53222cb8905648",
        "baseline": "74fcbb142dce24e47a5e43a2b06d878e32283727f2d62ef888bd25b10670edc0",
        "candidate": "a1826074f37775a35eaaf7a1f6edbbc72f0918276fa240167033875d0a433afd",
    }
    inventory = b"".join(
        str(f.relative_to(src)).encode() + b"\0" + sha(f.read_bytes()).encode()
        for f in sorted(src.rglob("*.rs"))
    )
    assert sha(inventory) == expected[stage], (stage, sha(inventory))


def build(work, variant):
    tree = work / "peer"
    target = tree / "target"
    env = dict(
        os.environ,
        CARGO_TARGET_DIR=str(target),
        CARGO_NET_OFFLINE="true",
        CARGO_PROFILE_TEST_DEBUG="0",
        CARGO_PROFILE_DEV_DEBUG="0",
        D_REGISTRATION="{}",
    )
    if variant == "candidate":
        with (work / "src.tar").open("wb") as out:
            run("git", "archive", DSP, "src", stdout=out)
        run("tar", "-xf", work / "src.tar", "-C", tree)
        (tree / "src/protection/peer/workload.rs").unlink()
    verify_sources(tree / "src", "before")
    run("patch", "--quiet", "-F0", "-p1", "-i", PHASE_O / "peer.patch", cwd=tree)
    if variant == "candidate":
        run("patch", "--quiet", "-F0", "-p1", "-i", U / "guard.patch", cwd=tree)
    instrument(tree / "src", variant)
    verify_sources(tree / "src", variant)
    result = subprocess.check_output(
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
            "--",
            "--cfg",
            "carmilla_peer",
            "--extern",
            f"carmilla_ipc={target}/debug/libcarmilla_ipc.rlib",
            "-D",
            "warnings",
        ],
        env=env,
        cwd=tree,
    )
    (binary,) = [
        r["executable"] for r in map(json.loads, result.splitlines()) if r.get("executable")
    ]
    return binary


def controls(work, o):
    car = work / "CarControl"
    o.export(
        "../CarControl",
        CAR,
        car,
        "tools/phase1_r",
        "linux-agent/car-control.py",
        "linux-agent/config.toml",
    )
    r = car / "tools/phase1_r"
    target = work / "r"
    env = dict(
        os.environ,
        CARGO_TARGET_DIR=str(target),
        R_IPC=str(target / "debug/libphase1_r.so"),
        PYTHONPATH=str(r),
        PYTHONNOUSERSITE="1",
    )
    agent = car / "linux-agent/car-control.py"
    check(agent, "18ae09770d73c7dbd2c1bb64b795347dcfb388a5c6d8c83dbaf98f94b94ef7e8")
    check(
        agent.with_name("config.toml"),
        "a904d639370a202a301353c2d88c8be8594e4d2f571338f59b7b7592897b5166",
    )
    run("cargo", "build", "--lib", "--quiet", "--frozen", cwd=r, env=env)
    with (work / "recording.json").open("wb") as out:
        run(
            sys.executable,
            "-B",
            "-c",
            "import json,replay; print(json.dumps(replay.installed_control()))",
            env=env,
            cwd=r,
            stdout=out,
        )
    check(
        work / "recording.json", "b3f7ef5adf58bbbb6290af82733d52f8338e9d5a421f2c4c7eedb57d4799939a"
    )
    run("patch", "--quiet", "-F0", "-p1", "-i", C / "executor.patch", cwd=car)
    check(agent, "b11490cb74d4a64aad66f8fb5798cb1c6ab828ec649529cb780ef931cf7473bb")
    return env


def difference(folder, rate):
    start = ((2 * rate + N - 1) // N + 8) * N
    samples = [
        (folder / f"{name}.f64").read_bytes()[-N * 24 * 8 :] for name in ("ordinary", "continuing")
    ]
    a, b = samples
    frame = min((i // 8) % N for i, (lft, rgt) in enumerate(zip(a, b)) if lft != rgt)
    a, b = [
        (folder / f"{name}.s24").read_bytes()[-N * STRIDE :] for name in ("ordinary", "continuing")
    ]
    changed = [
        i for i in range(N) if a[i * STRIDE : (i + 1) * STRIDE] != b[i * STRIDE : (i + 1) * STRIDE]
    ]
    assert changed and any(a)
    return dict(
        block=start,
        first_float=start + frame,
        first_pcm=start + changed[0],
        different_frames=len(changed),
        reversal=sha(a),
        continuing=sha(b),
    )


def score(folder, rate, variant, case):
    rows = json.loads((folder / f"{case}.json").read_bytes())
    prior, cut, following = (rows[-3] if len(rows) > 2 else None), rows[-2], rows[-1]
    candidate = variant == "candidate"
    expected = 0
    if case == "suffix":
        expected = 17 if candidate else N
    elif not candidate and case in ("remute", "hidden", "pending"):
        expected = N
    assert cut["accepted"] == expected
    if not expected or expected == 17:
        assert cut["gate"] == following["gate"] == "Held" and following["accepted"] == 0
        assert cut["credit"] == 0 and not cut["ready"]
    if case == "missing":
        assert cut["fault"] == ["Peak", 0, cut["input"] + 37]
        assert not cut["complete"] and cut["converted"] == 0
    elif case == "remute":
        assert cut["main"] == ("Unknown" if candidate else "Muted")
        assert cut["levels"]["muted"] and cut["first_nonzero_offset"] == 0
    elif case == "pending":
        assert cut["entry"].startswith("Pending") and not cut["levels"]["muted"]
    elif case == "suffix" and candidate:
        assert cut["restriction"] == 2 and cut["offers"][1][0] == cut["offers"][1][2]
    packed = (folder / f"{case}.s24").read_bytes()
    with (folder / ("continuing.s24" if case == "hidden" else "ordinary.s24")).open("rb") as stream:
        stream.seek(cut["input"] * STRIDE)
        assert packed == stream.read(expected * STRIDE)
    if expected:
        assert any(packed)
    if prior:
        assert prior["accepted"] == N and prior["span"]["end"] == cut["input"]
    return dict(
        case=case,
        rate_hz=rate,
        variant=variant,
        prior=prior and prior["offers"],
        cut=cut,
        accepted_sha256=sha(packed),
        following={
            k: following[k]
            for k in ("input", "through", "accepted", "gate", "main", "restriction", "fault")
        },
    )


def execute(work):
    o, saved = load_o()
    ipc = work / "CarmillaIPC"
    o.export("../CarmillaIPC", IPC, ipc, "Cargo.toml", "Cargo.lock", "src")
    tree = work / "peer"
    o.export(".", DSP, tree)
    with (tree / "Cargo.lock").open("wb") as lock:
        run(
            "tar", "-xJOf", PHASE_O.parent / "phase-1-b/originals.tar.xz", "Cargo.lock", stdout=lock
        )
    check(tree / "Cargo.lock", o.LOCK)
    run(
        "cargo",
        "build",
        "--frozen",
        "--lib",
        "--quiet",
        cwd=ipc,
        env=dict(os.environ, CARGO_TARGET_DIR=str(tree / "target"), CARGO_PROFILE_DEV_DEBUG="0"),
    )
    env = controls(work, o)
    prepare(work, o, saved, o.build(work, False))
    results = []
    cases = b""
    for variant in ("baseline", "candidate"):
        binary = build(work, variant)
        for rate in RATES:
            folder = work / str(rate)

            def test(name):
                run(
                    binary,
                    "--ignored",
                    "--exact",
                    "protection::peer::workload::" + name,
                    "--nocapture",
                    cwd=folder,
                    stdout=sys.stderr,
                    timeout=180,
                )

            test("race")
            hashes = next(
                r["healthy"]["sha256"] for r in saved if r.get("rate") == rate and "healthy" in r
            )
            check(folder / "installed.json", hashes["installed.json"])
            if variant == "baseline":
                results.append(dict(rate_hz=rate, reference=difference(folder, rate)))
            for case in ("ordered", "remute", "pending", "hidden", "suffix", "missing"):
                results.append(score(folder, rate, variant, case))
            if variant == "candidate":
                test("retire")
                results.append(
                    dict(
                        rate_hz=rate,
                        retirement=json.loads((folder / "retirement.json").read_bytes()),
                    )
                )
                cases += subprocess.check_output(
                    [sys.executable, "-B", C / "experiment.py", str(rate), binary],
                    env=env,
                    cwd=folder,
                    timeout=180,
                )
    report = b"".join(
        (json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode() for row in results
    )
    return report, cases


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with tempfile.TemporaryDirectory(prefix="carmilla-phase1-u-", dir="/tmp") as tmp:
        result, paired = execute(Path(tmp))
        for path, data in ((U / "results.ndjson", result), (C / "cases.ndjson", paired)):
            check(path, sha(data))
            print(len(data.splitlines()), "rows", sha(data), path)
