"""Usage from checkout root: python3 -B path/to/replay.py EMPTY_SCRATCH"""

import gzip
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

from protocol import protocol, readers
from recovery import recurrence, crossing, history

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
OLD = HERE.parent / "protocol-3"
REV = "1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f"


def run(cwd, *args):
    subprocess.run(args, cwd=cwd, check=True)


def prepare(out):
    run(ROOT, "sha256sum", "-c", HERE / "sources.sha256")
    run(OLD, "sha256sum", "-c", "SHA256SUMS")
    export = out / "dsp"
    export.mkdir()
    with subprocess.Popen(["git", "archive", REV], cwd=ROOT, stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as archive:
            archive.extractall(export, filter="data")
        assert git.wait() == 0
    shutil.copyfile(ROOT / "Cargo.lock", export / "Cargo.lock")
    prior = export / OLD.relative_to(ROOT)
    shutil.copytree(OLD, prior)
    path = Path("CamillaWatchdog/evidence/phase-1-protocol-3")
    shutil.copytree(ROOT.parent / path, out / path)
    os.environ["CARGO_TARGET_DIR"] = str(out / "target")
    os.environ["CARGO_NET_OFFLINE"] = "true"
    run(export, "cargo", "test", "--frozen", "--lib", "protection::tests::")
    run(export, sys.executable, "-B", prior / "replay.py", out)
    for saved, fresh in [
        ("receipts.ndjson", "receipts.ndjson"),
        ("first.bin", "first/dsp.bin"),
        ("dsp.bin", "clock/dsp.bin"),
    ]:
        run(export, "cmp", prior / saved, out / fresh)
    shutil.copyfile(HERE / "probe.rs", export / "src/protection/probe.rs")
    with (export / "src/protection.rs").open("a") as f:
        print("\npub mod probe;", file=f)
    (export / "src/bin").mkdir()
    (export / "src/bin/probe.rs").write_text(
        "fn main() -> camilladsp::Res<()> { camilladsp::protection::probe::run() }\n"
    )
    run(export, "cargo", "build", "--frozen", "--bin", "probe")


def line(row):
    return json.dumps(row, separators=(",", ":"), sort_keys=True) + "\n"


def capture(out):
    inputs = json.loads((HERE / "inputs.json").read_text())
    probe = out / "target/debug/probe"
    with (
        (out / "observed.ndjson").open("w") as obs,
        gzip.GzipFile(out / "packets.ndjson.gz", "wb", mtime=0) as wire,
    ):

        def record(rate, case, direction, t, packet):
            wire.write(line([rate, case, direction, t, packet.hex()]).encode())

        for rate in inputs["rates_hz"]:
            for name, rows in [
                ("protocol", protocol(probe, inputs, rate, record)),
                ("recurrence", recurrence(probe, inputs, rate)),
                ("write", crossing(probe, inputs, rate)),
                ("history", history(probe, inputs, rate)),
                ("expiry", readers(inputs, rate)),
            ]:
                for row in rows:
                    obs.write(line(dict(group=name, **row)))


if __name__ == "__main__":
    if not __debug__:
        sys.exit("assertions required")
    out = Path(sys.argv[1]).resolve()
    if any(out.iterdir()):
        sys.exit("use an empty scratch directory")
    prepare(out)
    capture(out)
    run(ROOT, sys.executable, "-B", HERE / "score.py", out)
