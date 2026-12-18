"""Inject faults into private copies after capture. No engine result is manufactured."""

import json
import lzma
import os
from pathlib import Path
import struct
import sys

sys.path.insert(0, "CamillaWatchdog/evidence/phase-1-w-protocol-2026-12-17")
from endpoint import Owner

ROOT = Path("capture")
cfg = json.loads(Path(__file__).with_name("inputs.json").read_bytes())
wire = [
    r
    for r in map(json.loads, lzma.open(ROOT / "wire.ndjson.xz"))
    if r["case"] == "seven" and r["variant"] == "held"
]


def inject(data, kind):
    v = list(struct.unpack_from("<94Q", data, 4096))
    if kind == "missing":
        struct.pack_into("<Q", data, 128, 0)
    elif kind == "superseded":
        struct.pack_into("<Q", data, 192, 2)
    elif kind == "torn":
        v[0] = 1
    elif kind == "corrupt":
        v[-1] ^= 1
    elif kind == "wrong-site":
        v[24] = 1
    elif kind == "wrong-lane":
        v[25] = 4
    elif kind == "bad-tag":
        v[26] = 1
    elif kind == "count-overflow":
        v[31] = 129
    elif kind == "bad-latest":
        v[30] += 1
    elif kind == "false-continuation":
        # Claim excursion at block start before its onset, with no prior incident.
        v[77] = v[11]
    elif kind == "wrong-assessment":
        v[11] += 256
    elif kind == "wrong-owner":
        v[3] += 1
    elif kind == "absent-primary":
        v[87] += 1
    elif kind == "omit":
        del v[33:43]
        v[21] -= 1
    elif kind == "duplicate":
        v[33:43] = v[23:33]
    elif kind == "full":
        # Synthetic extent control. Add the two remaining defined detector sites.
        low = v[11]
        v[23:23] = [5, 0, 2, 0, low + 256, 1, low, low + 254, 128, 0]
        v[-11:-11] = [14, 3, 4, 0, low, 1, low, low + 254, 128, 0]
        v[21] = 9
        struct.pack_into("<Q", data, 328, 9)
    else:
        raise ValueError(kind)
    if kind != "corrupt":
        n = 0xCBF29CE484222325
        for word in v[2:-1]:
            n = ((n ^ word) * 1099511628211) % (2**64)
        v[-1] = n
    struct.pack_into("<%dQ" % len(v), data, 4096, *v)


def replay(rate):
    stream = [r["stimulus"] for r in wire if r["rate"] == rate and "stimulus" in r]
    original = bytearray((ROOT / f"{rate}.page").read_bytes())
    for name in cfg["report_faults"] + [
        "full",
        "equal-short",
        "equal-long",
        "missing-power",
        "below",
    ]:
        fd = os.memfd_create("copy", os.MFD_ALLOW_SEALING)
        os.write(fd, original)
        os.ftruncate(fd, len(original))
        reader = os.open(f"/proc/self/fd/{fd}", os.O_RDONLY)
        actor = Owner(reader, **stream[0]["setup"])
        actor.guard_ns = stream[0]["guard"]
        os.close(reader)
        actor.frame = 96256
        actor.obs = 41
        primary = next(q for q in stream if q["event"] == "trip")
        actor.feed(**primary)
        t = primary["t"] + 600000
        if name in cfg["report_faults"] + ["full"]:
            clone = original.copy()
            inject(clone, name)
            os.pwrite(fd, clone, 0)
            try:
                reply = actor.inspect(t)
            except ValueError as exc:
                reply = str(exc)
            kind = "report"
        else:
            actor.inspect(t)
            actor.feed("off", t)
            packet = bytearray.fromhex(
                next(q["raw"] for q in stream if q["event"] == "packet" and q["raw"][48:50] == "06")
            )
            # The first eligible mid_l long came with a non-tripped short companion.
            struct.pack_into("<QQ", packet, 18 * 8, actor.frame, 1)
            struct.pack_into("<Q", packet, 64, 1)
            for i, limit in enumerate((0.1, 0.01)):
                power = (0.60 if name == ("equal-short", "equal-long")[i] else 0.59) * limit
                struct.pack_into("<d", packet, 176 + i * 8, power)
            struct.pack_into("<ddd", packet, 200, 0.0, 0.0, 0.0)
            struct.pack_into("<Q", packet, 216, 3)
            struct.pack_into("<dd", packet, 224, 0.0, 0.0)
            if name == "missing-power":
                del packet[168:192]
                struct.pack_into("<Q", packet, 32, len(packet))
                struct.pack_into("<Q", packet, 160, 2)
            t = struct.unpack_from("<Q", packet, 104)[0]
            try:
                reply = actor.receive(t, packet.hex())
            except ValueError as exc:
                reply = str(exc)
            kind = "power"
        os.close(fd)
        actor.mem.close()
        print(
            json.dumps(
                dict(
                    case=kind,
                    variant=name,
                    rate=rate,
                    role="W",
                    binding=[2, 1, 2, 3],
                    producer_attempt=struct.unpack_from("<Q", original, 4096 + 9 * 8)[0],
                    observer_attempt=actor.attempt,
                    event="inspect",
                    disposition=reply,
                    source_ns=primary["t"] - 500000 if kind == "report" else t,
                    observed_ns=[t, t],
                    original_end_ns=primary["t"] + 19500000 if kind == "report" else t + 30000000,
                    frames=[96256, 96512],
                    evidence="injected",
                    input=packet.hex() if kind == "power" else clone[4096:5008].hex(),
                    head=None
                    if kind == "power"
                    else [struct.unpack_from("<Q", clone, j)[0] for j in (128, 192, 256, 328)],
                ),
                separators=(",", ":"),
            )
        )


for rate in cfg["rates"]:
    replay(rate)
