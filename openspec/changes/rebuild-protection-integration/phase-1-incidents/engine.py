"""One disposable engine per branch. No schedule or verdict crosses stdin."""

import json
import struct
import subprocess
from contextlib import contextmanager
from pathlib import Path


def excursion(rate):
    # Repack the synthetic SI model at the new rate in compiler operation order.
    model = json.loads(
        (Path(__file__).resolve().parents[4] / "testdata/excursion-sub-b.json").read_text()
    )
    s = model["si"]
    t = 0.5 / rate
    spring = (
        1 / s["cms_m_per_n"]
        + s["rho_kg_per_m3"]
        * s["c_m_per_s"]
        * s["c_m_per_s"]
        * s["sd_m2"]
        * s["sd_m2"]
        / s["vb_m3"]
    )
    a, b = 1 + t * s["re_ohm"] / s["le_h"], t * s["bl_n_per_a"] / s["le_h"]
    d, e, f = (
        t * s["bl_n_per_a"] / s["mms_kg"],
        1 + t * s["rms_ns_per_m"] / s["mms_kg"],
        t * spring / s["mms_kg"],
    )

    def solve(x, y, z):
        v = (y + d * (x / a) - f * z) / (e + f * t + d * b / a)
        return [(x - b * v) / a, v, z + t * v]

    columns = [solve(1, 0, 0), solve(0, 1, 0), solve(0, 0, 1)]
    values = [2 * columns[j][i] - (i == j) for i in range(3) for j in range(3)] + solve(
        t / s["le_h"], 0, 0
    )
    words = [struct.pack(">d", x).hex() for x in values]
    if rate == 48000:
        assert words == model["coefficient_words"]
    return dict(model, sample_rate_hz=rate, coefficient_words=words)


@contextmanager
def engine(binary, rate, policies=None, normal=False):
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:

        def step(op="block", **data):
            print(json.dumps(dict(op=op, **data)), file=p.stdin, flush=True)
            return json.loads(p.stdout.readline())

        plan = step("setup", rate=rate, policies=policies, normal=normal)
        try:
            yield plan, step
        finally:
            p.stdin.close()
            assert p.wait(timeout=10) == 0
