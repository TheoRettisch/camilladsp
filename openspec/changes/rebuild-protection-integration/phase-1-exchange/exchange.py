"""Assignment 8. Run only inside the pinned, disposable export made by replay.sh."""

from collections import defaultdict
import lzma
import hashlib
import json
from pathlib import Path
import runpy
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
BASE = Path("dsp/openspec/changes/rebuild-protection-integration")
D = BASE / "phase-1-incidents"
OLD = BASE / "protocol-3"
W = Path("CamillaWatchdog/evidence/phase-1-w-protocol-2026-12-17")
OUT = Path("results")
PROBE = "target/debug/probe"

# D4 and W2 both import a module named codec. Load D4 first, then isolate the W imports.
sys.path[:0] = [str(D), str(OLD)]
import codec as dsp
from engine import engine, excursion
from protocol import readers, request, replace
from recovery import recurrence

legacy = runpy.run_path(str(OLD / "exchange.py"))
sys.modules.pop("codec")
sys.path[:2] = [str(W)]
import decoder
from fixtures import Tape

assert Path(decoder.__file__).resolve().parent == W.resolve()
assert Path(sys.modules["codec"].__file__).resolve().parent == decoder.BASE
assert Path(dsp.__file__).resolve().parent == D.resolve()


def read(path):
    return json.loads(path.read_bytes())


def lines(path):
    return map(json.loads, path.read_bytes().splitlines())


def line(row):
    return json.dumps(row, separators=(",", ":"), sort_keys=True) + "\n"


i = read(HERE / "inputs.json")
a = read(D / "inputs.json")
v = read(W / "inputs.json")
old = read(decoder.BASE / "inputs.json")
requests = (W / "requests.bin").read_bytes()
commands = defaultdict(list)
for rate, case, binding, t, offset, length in lines(W / "commands.ndjson"):
    raw = requests[offset : offset + length]
    assert len(raw) == length and raw[:8] == b"WD3FIX02"
    commands[rate, case].append((t, raw))

MS = 10**6
T = a["origin_ns"]
MAGIC = b"WD3FIX02"
SITES = ("tw_l", "tw_r", "mid_l", "mid_r", "sub_a", "sub_b")
TAGS = {"peak": 1, "short_power": 2, "excursion": 3, "signed_dc": 4, "long_power": 5, "frozen": 6}


def word(raw, offset):
    return struct.unpack_from("<Q", raw, offset)[0]


def commit(raw):
    # Independent D construction by little-endian word numbers, including source.
    words = struct.unpack(f"<{len(raw) // 8}Q", raw)
    return hashlib.sha256(
        dsp.pack(words[0], *words[6:8], *words[9:12], words[13], *words[16:])
    ).digest()


def member(plan, f, last):
    _, _, lane, tag, frame, occ = dsp.member(plan, f)
    if last and f["kind"] in ("short_power", "long_power", "signed_dc"):
        # Trial coordinate for a block statistic only. Never infer a crossing sample.
        frame -= 1
    return TAGS[f["kind"]], SITES.index(f["speaker"]), lane, tag, frame, occ


def primary(d, raw, last=True, current=None):
    det, sp, lane, tag, frame, occ = member(d.plan, current or d.inc["primary"], last)
    raw = replace(MAGIC + raw[8:], 120, d.source + 20 * MS)
    return (
        raw[:240]
        + dsp.pack(det, sp, lane, tag, frame)
        + raw[280:312]
        + dsp.pack(len(d.inc["members"]), occ, d.latch)
    )


def vector(d, raw, last=True):
    # diagnose() has checked complete single-assessment membership and saved the engine token.
    entries = sorted(member(d.plan, f, last) for f, _ in d.inc["members"])
    payload = dsp.pack(*(x for entry in entries for x in entry))
    buf = MAGIC + raw[8:264] + payload
    buf = replace(replace(buf, 32, len(buf)), 120, d.source + 30 * MS)
    d.digest = commit(buf)
    return buf


def version(raw):
    if raw[:8] != MAGIC:
        raise ValueError("version")
    return b"D3INC001" + raw[8:]


def ratio(x, limit):
    n, b = x.as_integer_ratio()
    m, c = limit.as_integer_ratio()
    return [n * c, m * b]


class Capture:
    def __init__(self, rate, case, session):
        self.w = decoder.Session(rate, session)
        self.row = dict(rate=rate, case=case, binding=session)
        self.events = []

    def feed(self, t, k, *args):
        ok = self.w.feed(t, k, *args)
        if k in ("D", "W", "inspect"):
            args = [args[0].hex()]
        self.events.append([t, k, *args, ok])
        return ok

    def send(self, d, t, raw):
        assert self.feed(t, "W", raw)
        return d.receive(version(raw), t)

    def done(self):
        self.row["w"] = self.w.finish()
        return self.row, self.events


def first(rate):
    # Each direction has its own offline receiver. No response inferred after refusal.
    t, q = commands[rate, "probe-0--1.0"][0]
    with engine(PROBE, rate) as (plan, step):
        d = dsp.Session(rate, 1, plan, step)
        c = Capture(rate, "independent", 1)
        c.feed(t, "W", q)
        try:
            d.receive(q, t)
        except ValueError as exc:
            c.row["refusal"] = str(exc)
        c.row["rx"] = d.rx
        local = request(d, 1, t)
        c.row["d_stimulus"] = local.hex()
        d.receive(local, t)
        reason, _ = d.apply(t + MS)
        c.feed(t + 2 * MS, "D", d.finish(t + MS, reason))
        yield c.done()


def opening(w, t):
    # Use the original W builder with the later validated progress frontier.
    buf = {"W": bytearray()}
    tape = Tape(buf, w.rate, w.binding)
    tape.state.update(hold=w.hold, observation=w.obs)
    tape.seq["W", False] = w.seq["W", False]
    tape.command(w.control + 1, 3, t, w.frames)
    return decoder.envelope(bytes(buf["W"]), w.binding)


def incident(rate, case, source_case, samples, mixed=False):
    binding = 5 if mixed else 1
    p = None
    if mixed:
        p = dict(a["mixed"], x=dict(a["mixed"]["x"], model=excursion(rate)))
        if case not in ("original-plan", "early-open", "original-overflow"):
            p = {k: p[k] for k in i["common_policies"]}
    c = Capture(rate, case, binding)
    w, r = c.w, c.row
    qs = commands[rate, source_case]
    r["request_source"] = source_case
    with engine(PROBE, rate, p) as (plan, step):
        d = dsp.Session(rate, binding, plan, step)
        r["plan"] = plan
        for t, q in qs[:2]:
            c.send(d, t, q)
            reason, _ = d.apply(t + MS)
            c.feed(t + 2 * MS, "D", MAGIC + d.finish(t + MS, reason)[8:])
        if mixed:
            step("bind")
        trigger = u = T + old["prefix"]["trigger_ns"]
        submitted, q = qs[2]
        while not d.ready:
            end = trigger + (d.end + 256) * 10**9 // rate
            packet, state = d.progress(u, end)
            c.feed(end, "D", MAGIC + packet[8:])
            u = end
            if case == "early-open" and u == submitted:
                c.send(d, u, q)
                r.update(prefix=state, u=u)
                try:
                    d.assess(u + 5 * MS, u + 5100000, **samples)
                except ValueError as exc:
                    r["refusal"] = str(exc)
                return c.done()
        if u != submitted:
            assert u > submitted and mixed and w.eligible()
            q = opening(w, u)
            r["reissued"] = True
        c.send(d, u, q)
        o = {k: u + x for k, x in v["offsets_ns_from_open"].items() if type(x) is int}
        r.update(prefix=state, u=u, candidate=d.assess(o["source"], o["latch"], **samples))
        if d.latched:
            raw = d.store(o["store"])
            r["native_trip"] = raw.hex()
            packet = MAGIC + raw[8:] if case == "version-only" else primary(d, raw)
            offsets = {
                "native-site": (248, word(raw, 248)),
                "signed-peak": (264, 2),
                "wrong-lane": (256, 1),
                "wrong-occurrence": (320, 2),
                "overflow": (312, 134),
                "unknown-count": (312, 0),
                "latch-end": (120, d.latch + 20 * MS),
            }
            if case in offsets:
                packet = replace(packet, *offsets[case])
            c.feed(o["delivery"], "D", packet)
        reply = d.finish(o["latch"], 0 if d.gate else 1)
        c.feed(o["result"], "D", MAGIC + reply[8:])
        if not d.latched:
            r["next"] = step("normal")
            return c.done()
        if case.startswith("meter-"):
            r["before_meter"] = dict(
                results=list(w.out["results"]), pending=list(w.pending), latch=w.trip
            )
            meter = d.packet(10, d.source, o["result"], d.source + 30 * MS, d.first, d.end, 0)
            c.feed(o["result"], "D", MAGIC + meter[8:])
            return c.done()
        raw = d.diagnose(o["incident"], 615 if case == "original-overflow" else 16384)
        if not raw:
            r["diagnosis"] = "withheld"
            c.feed(o["consent"], "consent", *v["consent"])
            r["eligible"] = w.eligible_reset()
            return c.done()
        r.update(native_vector=raw.hex(), native_digest=d.digest.hex())
        if case in ("version-only", "original-plan"):
            c.feed(o["incident"], "D", MAGIC + raw[8:])
            return c.done()
        buf = vector(d, raw, case != "exclusive-end")
        r["commitment"] = d.digest.hex()
        alt = buf
        if case in ("partial", "omit"):
            alt = replace(replace(buf[:-48], 32, len(buf) - 48), 256, word(buf, 256) - 1)
        elif case in ("substitute", "native-context"):
            alt = replace(buf, len(buf) - 8, 2)
        elif case == "no-primary":
            alt = replace(replace(buf, 272, 1), 280, 1)
        elif case == "order":
            alt = buf[:264] + buf[312:] + buf[264:312]
        elif case == "duplicate":
            alt = buf[:-48] + buf[-96:-48]
        elif case == "foreign":
            alt = replace(buf, 48, 1)
        elif case == "signed-power":
            alt = replace(buf, 264 + 48 + 24, 1)
        elif case == "truncated":
            alt = buf[:-8]
        c.feed(o["incident"], "D", buf if case in ("omit", "substitute", "native-context") else alt)
        if w.out["errors"]:
            return c.done()
        consent = v["consent"].copy()
        if case == "stale-consent":
            consent[1] += 1
        c.feed(o["consent"], "consent", *consent)
        submit = o["review"]
        if mixed:
            start, mid, stop = [u + x for x in i["cool_offsets_ns"]]
            if case in ("persistent", "recurrence", "gap"):
                # Detector events are a local projection, not a PROGRESS or a new W floor.
                r["held"] = []
                first = d.inc
                for level in [0.4, 0.0, 0.4] if case == "recurrence" else [0.4]:
                    held = step(held=True, fill=[[2, level]])
                    r["held"].append(held)
                    d.end = held["state"]["end"]
                    changed = held["incident"]["generation"] != first["generation"]
                    status = (
                        "recurrence"
                        if changed
                        else "cleared"
                        if held["power"]["mid_l"][0] < 0.1
                        else "persistent"
                    )
                    c.feed(o["consent"] + len(r["held"]) * 6000000, "detector", status, w.trip)
                if case == "gap":
                    lost = step("gap")
                    r["held"].append(lost)
                    if lost["incident"]["continuity"] != first["continuity"]:
                        c.feed(u + 13000000, "detector", "gap", w.trip)
                start, mid, stop = start + 20000000, mid + 20000000, stop + 20000000
            r["cooling"] = []
            for begin, end in ((start, mid), (mid, stop)):
                cooled = step("cool", start=begin, end=end)
                short, long = cooled["power"]["mid_l"]
                estimates = [[2, ratio(short, 0.1), ratio(long, 0.01)]]
                if case == "missing-history":
                    estimates = []
                c.feed(end, "estimates", *estimates)
                r["cooling"].append([cooled, w.eligible_reset()])
            submit = stop + i["review_after_cool_ns"]
            if case in ("threshold", "below", "short-equal"):
                power = json.loads(json.dumps(i["comparison_power"]))
                if case == "below":
                    power[0][2][0] -= 1
                if case == "short-equal":
                    power[0][1:] = [[60, 100], [59, 100]]
                c.feed(submit - 1, "estimates", *power)
        c.feed(submit, "estimates")
        r["eligible"] = w.eligible_reset()
        if not r["eligible"]:
            return c.done()
        reset = w.request_reset(submit)
        r["generated"] = reset.hex()
        if case in ("omit", "substitute", "native-context"):
            r["alternate"] = alt.hex()
            reset = reset[:280] + commit(alt)
        if case == "archived-target":
            # Challenge only the digest with the genuine target from W's different synthetic incident.
            reset = reset[:280] + qs[3][1][280:]
        if case == "native-digest":
            d.digest = bytes.fromhex(r["native_digest"])
        if case == "wire-consent":
            reset = replace(reset, 272, 2)
        d.guard(1, True, True, True, True)
        try:
            c.send(d, submit, reset)
        except ValueError as exc:
            if "held" not in r:
                raise
            r["refusal"] = str(exc)
            return c.done()
        if case == "before-apply":
            r["competing"] = d.assess(submit + 400000, submit + 500000, put=[i["retrip"]])
            _, latest = d.inc["members"][0]
            c.feed(submit + 900000, "D", primary(d, d.store(submit + 700000), current=latest))
        reason, r["application"] = d.apply(submit + MS)
        if case == "competing":
            r["competing"] = d.assess(u + i["competing_source_ns"], submit + MS, put=[i["retrip"]])
            c.feed(submit + 1500000, "D", primary(d, d.store(submit + 1300000)))

        def response(native):
            packet = MAGIC + native[8:]
            if word(native, 264) == 2 and case != "native-context":
                # Proposed W convention for the context bit of a refused reset.
                packet = replace(packet, 312, 0)
            return packet

        r["native_result"] = d.finish(submit + MS, reason).hex()
        result = response(d.result)
        delivery = submit + 2 * MS
        c.feed(delivery, "D", result)
        if case in ("retrip-9", "retrip-10", "receipt-shift"):
            source = u + v["offsets_ns_from_open"]["retrip_sources"][int(case == "retrip-10")]
            delivery = o["retrip_delivery"] + (MS if case == "receipt-shift" else 0)
            r["retrip"] = d.assess(source, source + 100000, put=[i["retrip"]])
            c.feed(delivery, "D", primary(d, d.store(source + 300000)))
        mode, retained = d.receive(version(reset), delivery + 1)
        r["inspection"] = mode
        c.feed(delivery + 1, "inspect", response(retained))
        r["after"] = step("save")
        return c.done()


def incidents(rate):
    mark = [[j, *v["mark_each_lane"]] for j in range(24)]
    for probe in v["probes"]:
        lane, _, value = probe
        key = f"probe-{lane}-{value}"
        samples = dict(put=mark + [probe])
        yield incident(rate, key, key, samples)
        if abs(value) == 1:
            yield incident(rate, "meter-" + key, key, samples)
    yield incident(
        rate, "coalesced", "probe-0-1.0", dict(put=[[0, 17, 1.0], [0, 20, -1.0], [0, 23, 1.0]])
    )
    for name in (
        "native-site",
        "before-apply",
        "signed-peak",
        "wrong-lane",
        "wrong-occurrence",
        "latch-end",
        "unknown-count",
        "native-digest",
        "wire-consent",
        "stale-consent",
        "competing",
        "retrip-9",
        "retrip-10",
        "receipt-shift",
    ):
        key = name if name in v["site_forks"] else "probe-0-1.0"
        yield incident(rate, name, key, dict(put=mark + [v["probes"][1]]))
    if rate == 44100:
        yield incident(rate, "early-open", "complete", a["mixed_samples"], True)
    for name in ("original-plan", "original-overflow"):
        yield incident(rate, name, "complete", a["mixed_samples"], True)
    for name in (
        "exclusive-end",
        "archived-target",
        "complete",
        "native-context",
        "omit",
        "substitute",
        "partial",
        "order",
        "duplicate",
        "no-primary",
        "overflow",
        "signed-power",
        "foreign",
        "truncated",
        "threshold",
        "short-equal",
        "below",
        "missing-history",
        "persistent",
        "recurrence",
        "gap",
        "secondary-primary",
        "inverted",
    ):
        samples = i["mixed"]
        if name in ("persistent", "recurrence", "gap"):
            samples = dict(fill=[[2, 0.4]])
        if name == "secondary-primary":
            samples = dict(samples, put=[])
        if name == "inverted":
            samples = dict(samples, fill=[[lane, -value] for lane, value in samples["fill"]])
        key = name if name in v["mixed_forks"] else "complete"
        yield incident(rate, name, key, samples, True)


def controls(rate):
    # Reuse D's finite, emergency and retirement driver with actual W2 requests.
    for hz, case, binding, schedule in lines(decoder.BASE / "index.ndjson"):
        if hz != rate or case not in v["controls"]:
            continue
        buf = bytearray()
        qs = iter(commands[rate, case])
        for e in schedule:
            if e[1] == "W":
                t, q = next(qs)
                assert t == e[0] and len(q) == e[3]
                e[2] = len(buf)
                buf.extend(b"WD3FIX01" + q[8:])
        assert next(qs, None) is None
        with subprocess.Popen(
            ["./candidate", str(rate)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        ) as child:
            d = legacy["Session"](rate, binding, child, True)
            facts = legacy["drive"](d, case, schedule, bytes(buf), old, None, None)
        assert not child.returncode
        variants = {
            "cancel": ["cancel-foreign"],
            "finite": ["missing-C", "missing-B", "redated"],
            "retire-clean": ["hazard-zero", "control-24", "retire-clean-foreign"],
            "retire-xrun": ["retire-xrun-foreign"],
            "threaded": ["threaded-only"],
        }
        for name in [case, *variants.get(case, [])]:
            c = Capture(rate, name, binding)
            c.row.update(d=facts, rx=d.rx)
            packets = iter(d.packets)
            qs = iter(commands[rate, name])
            for t, k, *args in schedule:
                if k == "W":
                    when, q = next(qs)
                    assert when == t and q[8:] == buf[args[0] + 8 : args[0] + args[1]]
                    c.feed(t, k, q)
                elif k == "D":
                    raw = MAGIC + next(packets)[8:]
                    kind = word(raw, 24)
                    if kind == 4:
                        raw = replace(replace(raw, 32, 336), 264, 0) + raw[104:112]
                    changes = {
                        "cancel-foreign": (9, 96, 23),
                        "retire-clean-foreign": (11, 96, 0),
                        "retire-xrun-foreign": (8, 400, 1),
                        "hazard-zero": (8, 280, 0),
                        "control-24": (8, 408, 24),
                        "threaded-only": (6, 240, 2046),
                    }
                    if name in changes and changes[name][0] == kind:
                        raw = replace(raw, *changes[name][1:])
                    if name == "redated" and kind == 3 and word(raw, 240) == 256:
                        for off in (104, 280, 288, 296, 304):
                            raw = replace(raw, off, T + old["finite_ns"]["blocks"][0])
                    c.feed(t, k, raw)
                elif k == "ready" and name == "missing-" + args[0]:
                    continue
                else:
                    c.feed(t, k, *args)
            assert next(packets, None) is None and next(qs, None) is None
            yield c.done()


def dc(rate):
    # Isolated signed-DC plans have no managed prefix. Check parser/site only.
    for speaker, binding in (("sub_a", 6), (i["dc_site"], 5)):
        for sign in (1, -1):
            p = {"d": dict(a["dc"]["d"], targets=[speaker])}
            with engine(PROBE, rate, p, normal=True) as (plan, step):
                d = dsp.Session(rate, binding, plan, step)
                lane = plan["targets"][0][3]
                for n in range(128):
                    end = T + (n + 1) * 256 * 10**9 // rate
                    row = d.assess(T + n * 256 * 10**9 // rate, end, fill=[[lane, sign * 0.25]])
                raw = d.store(end + 100000)
                full = d.diagnose(end + 200000)
                r = dict(
                    rate=rate,
                    case=f"dc-{speaker}-{sign}",
                    candidate=row,
                    plan=plan,
                    native_trip=raw.hex(),
                    native_vector=full.hex(),
                )
                for key, packet in (
                    ("end", primary(d, raw, False)),
                    ("last", primary(d, raw)),
                    ("unsigned", replace(primary(d, raw), 264, 0)),
                    ("list", vector(d, full)),
                ):
                    try:
                        parsed, _ = decoder.parse(packet, "D", rate, binding)
                        members = parsed.get("entries") or [
                            tuple(parsed[k] for k in decoder.MEMBER)
                        ]
                        for m in members:
                            decoder.valid_site(m, binding)
                        outcome = members
                    except ValueError as exc:
                        outcome = str(exc)
                    r[key] = [packet.hex(), outcome]
                yield r


def save(name, rows):
    # Separate packet bytes and receiver outcomes. Compress repeating prefixes losslessly.
    with (
        (OUT / (name + ".ndjson")).open("w") as obs,
        lzma.open(OUT / (name + ".wire.xz"), "wb", preset=2) as wire,
    ):
        for r, events in rows:
            obs.write(line(r))
            wire.write(line([r["rate"], r["case"], events]).encode())


def attempts():
    for rate in v["rates"]:
        yield from first(rate)
    for rate in v["rates"]:
        yield incident(
            rate,
            "version-only",
            "probe-0--1.0",
            dict(put=[[j, *v["mark_each_lane"]] for j in range(24)] + [v["probes"][2]]),
        )


save("first", attempts())
save("revised", (row for rate in v["rates"] for row in incidents(rate)))
save("controls", (row for rate in v["rates"] for row in controls(rate)))
with (OUT / "local.ndjson").open("w") as f:
    for rate in v["rates"]:
        for rows in (dc(rate), recurrence(PROBE, a, rate), readers(a, rate)):
            for row in rows:
                f.write(line(row))
