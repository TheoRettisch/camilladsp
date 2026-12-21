"""Private host build, full logical projection and autonomous launches for X."""

import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
OWNER = HERE.with_name("phase-1-o")
WD = Path("../CamillaWatchdog").resolve()
JK = WD / "evidence/phase-1-jk-2026-12-21"
TOOLS = "CarmillaDSP-Buildroot/tools/phase1-supervision"
HOST = "/home/ozie/build/carmilladsp/dev/host/bin/python3"
PIN = "defbb83528747e7f1952cd09d503fff314c547f6"
RATES = (44100, 48000)


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def checksum(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def inventory(root):
    return {
        p.relative_to(root).as_posix(): digest(p)
        for p in root.rglob("*")
        if p.is_file() and ".git" not in p.parts
    }


def run(*cmd, **kw):
    subprocess.run(cmd, check=True, **kw)


def pinned():
    assert (
        digest(OWNER / "results.ndjson")
        == "72c8d79fe00f25d238f377cc638691a15500a0630dc3bb863620befb6b07ef4c"
    )
    header, *rows = map(json.loads, (OWNER / "results.ndjson").read_text().splitlines())
    for name, sha in header["sources"].items():
        assert digest(OWNER / name) == sha
    assert (
        digest(JK / "prepare.py")
        == "2aa4afa33c6a7361bdb6c0110b97cb25067db8c7747feecdb9a337c529badf91"
    )
    assert (
        digest(JK / "replay.py")
        == "7587e6a9933608bc085f8a49d29d4c3c780b6bf89293a9ea7ed8d672dfbf7a40"
    )
    return runpy.run_path(str(OWNER / "replay.py")), rows


def baseline(work):
    o, _ = pinned()
    run("git", "diff", "--exit-code", PIN, "--", OWNER)
    root = work / "baseline"
    root.mkdir()
    with (work / "baseline.ndjson").open("x") as out, contextlib.redirect_stdout(out):
        o["replay"](root)
    assert digest(work / "baseline.ndjson") == digest(OWNER / "results.ndjson")
    run(sys.executable, "-IB", JK / "replay.py", cwd=WD)


def build(work):
    import compare

    o, rows = pinned()
    assert digest(work / "baseline.ndjson") == digest(OWNER / "results.ndjson")
    run(sys.executable, "-IB", JK / "prepare.py", work, "--host", cwd=WD)
    tree = work / "host-tree"
    joined = checksum(inventory(work / "joined"))
    assert joined == "d64330c9c28e0f89e43d318ad96f0ee0c60f70d4c4732ecf5945b1e2dcbdace5"
    before = inventory(tree)
    assert checksum(before) == "fa40aa7204054badb57eadae929a13032e7fa95501fe739d828f6e33f505a4ca"
    dsp = tree / "camilladsp-protected"
    peer = dsp / "src/protection/peer"
    run("patch", "--batch", "-F0", "-p1", "-i", OWNER / "peer.patch", cwd=dsp)
    shutil.copyfile(OWNER / "workload.rs", peer / "workload.rs")
    assert (
        checksum(inventory(tree))
        == "a546026da5e943381195802a03c1c294078b8c8db72d9ae8ac7d735184591f89"
    )
    run("patch", "--batch", "-F0", "-p1", "-i", HERE / "roles.patch", cwd=tree)
    shutil.copyfile(HERE / "playback.rs", peer / "playback.rs")
    shutil.copyfile(HERE / "opening.rs", tree / "CamillaWatchdog/tools/wd_p1/src/peer/opening.rs")
    after = inventory(tree)
    assert checksum(after) == "503240f52d2dd5bd442776259fe111bf16abb2ac7db248085df1886b4a7f56e7"
    for rate in RATES:
        root = work / str(rate)
        root.mkdir()
        graph, result, *_ = [row for row in rows if row["rate"] == rate]
        assert o["prepare"](root, rate) == graph["graph"]
        installed = work / "baseline" / str(rate) / "installed.json"
        assert digest(installed) == result["healthy"]["sha256"]["installed.json"]
        shutil.copyfile(installed, root / installed.name)
    run("bash", tree / "CamillaWatchdog/tools/n100_a/autonomous-build.sh", work / "build", cwd=tree)
    assert inventory(tree) == after
    build = read(work / "build/build.json")
    data = dict(
        workload="phase-1-x",
        owner=PIN,
        catalog=o["CATALOG"],
        prepared={row["rate"]: row["graph"] for row in rows if "graph" in row},
        plans={f"{hz}-{case}": compare.plan(hz, case) for hz in RATES for case in compare.CASES},
        revisions=read(work / "joined/revisions.json"),
        ordinary=o["V5"],
        lock=o["LOCK"],
        baseline=digest(work / "baseline.ndjson"),
        joined=joined,
        before=checksum(before),
        after=checksum(after),
        delta={k: [before.get(k), v] for k, v in after.items() if before.get(k) != v},
        graphs={str(rate): inventory(work / str(rate)) for rate in RATES},
        build=digest(work / "build/build.json"),
        rust=build["rustc"],
        cargo=build["cargo"],
        binaries={k: v["sha256"] for k, v in build["native"].items()},
        observer=dict(detail=4096, summary=0, capture="off", scheduling="SCHED_OTHER"),
        python=digest(Path(HOST)),
        sources=additions(),
    )
    (work / "manifest.json").write_text(json.dumps(data, sort_keys=True, indent=2) + "\n")


def additions():
    return {p.name: digest(p) for p in HERE.iterdir() if p.suffix in (".rs", ".patch", ".py")}


def logical(work):
    """Reuse J's actual owners and separately reject unsolicited empty tickets."""
    from io import BytesIO
    from types import SimpleNamespace

    tree = work / "host-tree"
    target = work / "logical"
    for crate in (
        "CarmillaBackend/music/integration/phase1",
        "CamillaWatchdog/tools/wd_p1",
        "CarmillaController/qualification/wd_p2_d01/renewal",
    ):
        features = [] if crate.endswith("renewal") else ["--features", "n100-a/read-controls"]
        run(
            "cargo",
            "build",
            "--manifest-path",
            tree / crate / "Cargo.toml",
            *features,
            "--frozen",
            "--target-dir",
            target,
        )
    test = tree / "CamillaWatchdog/tools/n100_a/continuity.py"
    directory = target / "debug"
    with (work / "controls.jsonl").open("xb") as out:
        run(sys.executable, "-IB", test, directory, stdout=out)
    score = WD / "evidence/phase-1-j-2026-12-21/score.py"
    assert digest(score) == "55cd7a157c52d1bea5f567463a0176bb9c2f23897a7a55c9a92e6875f4f95c2d"
    run(sys.executable, "-IB", score, work / "controls.jsonl")
    j = runpy.run_path(str(test))
    for hz in RATES:
        opts = SimpleNamespace(
            bin_dir=directory, rate=hz, W=f"{directory}/wd-p1 --mock-gpio exercise", D=None
        )
        with contextlib.closing(j["Run"](opts, BytesIO(), BytesIO(), "J", "stable")) as r:
            r.launch()
            t = 1_000_000
            at = j["T"] + t
            row = [
                0,
                int.from_bytes(b"DASSESS1", "little"),
                int(r.init["binding"]),
                int(r.init["roles"]["D"]),
                r.init["scope"]["pipeline"],
                1,
                3,
                0,
                0,
                at,
                at,
                1,
            ]
            r.peers["D"].request(at, "assessment_fixture", dict(row=row))
            decision = r.step("W", t)
            assert decision["inhibited"] and decision["reason"] == "assessment discontinuity"
            print(hz, r.nonce, decision["reason"])


def project(work):
    _, rows = pinned()
    for rate in RATES:
        expected = next(
            row["combined"] for row in rows if row["rate"] == rate and "combined" in row
        )
        root = work / str(rate)
        with subprocess.Popen(
            [work / "baseline/stimulus", str(rate), "combined"], stdout=subprocess.PIPE
        ) as stream:
            run(
                work / "build/d-peer",
                "--ignored",
                "--exact",
                "protection::peer::playback::project",
                cwd=root,
                stdin=stream.stdout,
            )
            assert stream.wait() == 0
        result = read(root / "projection.json")
        assert result["assessed"] == result["blocks"] * 256 == (360 * rate + 255) // 256 * 256
        assert result["change"] == 210 * rate + 37
        assert result["frames"] == [rate * 60, rate * 300, 96 if rate == 44100 else 0]
        for j, part in enumerate(("warmup", "measurement", "overhang")):
            assert expected[part] == dict(frames=result["frames"][j], sha256=result["digests"][j])
        print(rate, result, flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument(
        "stage",
        choices=(
            "baseline",
            "build",
            "logical",
            "project",
            "reference",
            "review",
            "launch",
            "check",
        ),
    )
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args()
    work = args.work.resolve(strict=True)
    os.environ.update(CARGO_NET_OFFLINE="true", TMPDIR=str(work))
    os.environ.setdefault("CARGO_BUILD_JOBS", "3")
    if args.stage in ("baseline", "build"):
        globals()[args.stage](work)
    else:
        manifest = read(work / "manifest.json")
        assert digest(work / "build/build.json") == manifest["build"]
        assert checksum(inventory(work / "host-tree")) == manifest["after"]
        assert digest(Path(HOST)) == manifest["python"]
        for rate in RATES:
            for name, sha in manifest["graphs"][str(rate)].items():
                assert digest(work / str(rate) / name) == sha
        if args.stage == "project":
            project(work)
        elif args.stage == "logical":
            logical(work)
        else:
            import compare

            compare.main(work, args.stage, args.cases)
