"""Private export driver. Only the scorer gets cut labels and private events."""

import gzip
import json
import lzma
import math
import os
import signal
import struct
import sys
from collections import Counter
from contextlib import contextmanager
from decimal import Decimal, localcontext
from hashlib import sha256
from pathlib import Path
from time import monotonic_ns, sleep

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "phase-1-b"
sys.path.insert(0, str(OLD))
import suspension as S  # noqa: E402

counts = Counter()
D = S.D
W = Path("../CamillaWatchdog")
BRIEF = (
    W / "openspec/deferred/native-protection-integration-planning/phase-1/independent-withdrawal"
)
CONTROL = json.loads((BRIEF / "controls.json").read_bytes())
T, MS, Z = D.T, D.MS, D.ZERO

RATES = (44100, 48000)
START = {"boot": "b1", "namespace": "n1"}
W_FILE = W / "evidence/wd-independent-withdrawal-2026-12-20/traces.ndjson.gz"
BACKEND = W / CONTROL["sources"]["R"]["from_watchdog"]
CUTS = [
    "no-stop",
    "before-reserve",
    "reserved",
    "scan",
    "private-trip",
    "primary",
    "assessed",
    "mid-slot",
    "published",
    "before-convert",
    "converted",
    "authorized",
    "dispatched",
    "partial",
]
MASK = (1 << 64) - 1
SPAN = 50 * MS
PEAK = [[0] * 4 for _ in range(256)]
PEAK[37][0] = 2147483647
HEAT = [[1 << 29, 1 << 29, 0, 0]] * 17 + Z[17:]
MARK = [[1 << 25, -(1 << 25), 0, 0]] * 256
MIXED = [[2147483647, 0, 0, 0]] * 256
SEED = [0.008, 0.002]


def emit(rate, case, variant, *, actor="survivor", clock="ordered events", identity=None, **row):
    print(
        D.encode(
            dict(
                family="T",
                case=case,
                variant=variant,
                rate_hz=rate,
                trial=1,
                identity=identity or START,
                actor=actor,
                clock=clock,
                physical_interval_ns=None,
                release=False,
                **row,
            )
        ),
        flush=True,
    )


def original():
    with lzma.open(OLD / "capture/suspension.ndjson.xz") as f:
        rows = list(map(json.loads, f))
    for hz in RATES:
        counts = Counter()
        for r in rows:
            if r["rate_hz"] != hz:
                continue
            o = r["observer_only"]
            current = o["verdicts"]["candidate"] == "accepted-current"
            discrepancy = current and not o["boundary_equal"]["candidate"]
            counts.update([r["restore"]["result"]])
            counts["boundary"] += discrepancy
            assert current == (r["restore"]["result"] != "denied")
            emit(
                hz,
                "suspension",
                r["trial"],
                identity=dict(**START, scope=r["scope"]),
                historical={
                    k: r[k]
                    for k in (
                        "case",
                        "control",
                        "variant",
                        "attempt",
                        "outcome",
                        "retirement",
                        "existing_strict",
                        "existing_lenient",
                        "restore",
                        "observer_only",
                        "candidate",
                        "kernel",
                    )
                },
                boundary_discrepancy=discrepancy,
                disposition=r["restore"]["result"],
            )
        assert counts == {"clean": 10, "held-restriction": 11, "denied": 9, "boundary": 2}


def checksum(data):
    v = 0
    for (n,) in struct.iter_unpack("<Q", data + b"\0" * (-len(data) % 8)):
        v = (((v << 7) & MASK) | (v >> 57)) ^ n
    return v


def power(snapshot):
    return S.record_facts(dict(snapshot=snapshot, veto=False))["power_bits"]


def inspect(raw, key, binding, rate, slow, sealed):
    """No observer data or command history. Stable copies at rendezvous or after exclusion."""
    word, primary, auth, offer, accepted, revoked, watermark = struct.unpack_from("<7Q", raw)
    current = S.started(word)
    view = dict(
        word=word,
        primary=primary or None,
        authorized=auth or None,
        offered_end=offer or None,
        accepted_end=accepted or None,
        revoked=bool(revoked),
        sealed=sealed,
        state="invalid",
        safe_completion=False,
    )
    if word >> 48 != binding or word & S.LOW == S.LOW or accepted > offer:
        return view, None
    records = {}
    torn = []
    for base in (S.HEAD, S.HEAD + S.SLOT):
        seq, index, token, n, check = struct.unpack_from("<5Q", raw, base)
        if seq == 0:
            continue
        if seq % 2:
            torn.append(seq)
            continue
        if not (seq == 2 * index and n <= S.SLOT - 40 and token == (binding << 48) + seq - 1):
            return view, None
        body = raw[base + 40 : base + 40 + n]
        if checksum(body) != check:
            return view, None
        k, t, first, candidate, veto, preview, snap = json.loads(body)
        if k != key or token != t or token in records:
            return view, None
        b = snap["boundary"]
        inc = snap["incident"]
        obs = snap["observation"]
        if (
            b["rate"] != rate
            or inc["engine"] != b["engine"]
            or snap["revision"] != "Corrected"
            or snap["calibration"] != 1
            or snap["load_count"] != len(snap["loads"])
            or len(snap["loads"]) != 6
            or any(load["boundary"] != b for load in snap["loads"])
            or obs["end"] - first not in (0, 256)
            or bool(inc["members"]) != bool(inc["primary"])
        ):
            return view, None
        for lane, load in enumerate(snap["loads"][-2:]):
            if (
                load["signal"]["lane"] != lane
                or bytes(load["id"]).rstrip(b"\0") != [b"tw_l", b"tw_r"][lane]
                or load["source"] != ["high_l", "high_r"][lane]
            ):
                return view, None
            for field, tau, db in [
                ("short", 0.1 if slow else 0.005, -20),
                ("long", 1 if slow else 0.01, -25),
            ]:
                saved = load[field]
                if (
                    not saved
                    or saved["tau"] != tau
                    or saved["limit"] != 10 ** (db / 10)
                    or not 0 <= saved["value"] < math.inf
                ):
                    return view, None
        records[token] = (
            snap,
            dict(
                covers=token,
                span=[first, obs["end"]],
                power_bits=power(snap),
                assessment_bits=preview,
                context=obs["context"],
                baseline=obs["baseline_end"],
                candidate=candidate,
                veto=veto,
                reset=obs["reset"],
                boundary=b,
                complete=inc["complete"],
                incident=[m["first"]["reason"] for m in inc["members"]],
                incident_sha256=D.digest(inc),
                record_sha256=sha256(body).hexdigest(),
            ),
        )
    if not records:
        return view, None
    last = max(records)
    snap, summary = records[last]
    if (
        watermark != last
        or (auth and (auth >> 48 != binding or auth > last))
        or offer > summary["span"][1]
        or current - last not in (0, 2)
        or (torn and (current == last or torn != [current & S.LOW]))
        or (current != last and not word % 2)
    ):
        return view, None
    if current == last and primary and not summary["incident"] and not summary["reset"]:
        return view, None
    if len(records) == 2:
        older = min(records)
        if last - older != 2 or records[older][1]["span"][1] != summary["span"][0]:
            return view, None
    view.update(summary, state="matched" if current == last else "uncovered", torn=bool(torn))
    view["safe_completion"] = not (
        word % 2 or revoked or primary or summary["veto"] or summary["incident"]
    )
    return view, snap


@contextmanager
def worker(hz, *, binding=1, seed=SEED, slow=False, prior=None, span=None):
    page = S.region()
    reader, writer = os.pipe()
    key = D.digest(
        [START, "memory-4x24", hz, slow, binding, "calibration-1", "gain-0", "stream", binding]
    )
    previous = os.environ.pop("LONG_FIXTURE", None)
    if slow:
        os.environ["LONG_FIXTURE"] = "1"
    try:
        with S.Child(sys.argv[2], [reader, page]) as c:
            c.page, c.writer, c.hz, c.binding, c.key, c.slow = page, writer, hz, binding, key, slow
            c.identity = dict(**START, stream=binding, binding=binding, scope=key)
            c.trial = counts[hz] = counts[hz] + 1
            c.cut = 0
            c.reported = False
            kwargs = {}
            if prior:
                v, snap = prior
                assert v["sealed"] and v["complete"]
                assert v["state"] == "matched" or (
                    v["state"] == "uncovered" and span and not v["primary"]
                )
                kwargs = dict(
                    saved=snap,
                    boundary=v["boundary"],
                    veto=v["veto"] or v["state"] == "uncovered",
                    compensate=span,
                )
            c.initial = c.ask(
                "new",
                rate=hz,
                binding=binding,
                key=key,
                seed=seed,
                fds=dict(page=page, resume=reader),
                **kwargs,
            )
            assert c.initial["held"]["credit"] == 0
            if prior:
                for name in ("prior", "held"):
                    h = c.initial[name]
                    assert h["power_bits"] == v["power_bits"] and h["reset"] == v["reset"]
                    assert h["members"] == (snap["incident"]["members"] or None)
                    assert h["primary"] == snap["incident"]["primary"]
            yield c
            if c.p.returncode is None:
                c.send("exit")
                assert c.end(False)["tasks_gone"]
    finally:
        for fd in page, reader, writer:
            os.close(fd)
        os.environ.pop("LONG_FIXTURE", None)
        if previous is not None:
            os.environ["LONG_FIXTURE"] = previous


def read(c, **change):
    start = monotonic_ns()
    sealed = S.seal(c.page) == "sealed"
    busy = not sealed
    if not sealed and c.p.returncode is not None:
        until = monotonic_ns() + 1000 * MS
        while not sealed and monotonic_ns() < until:
            sleep(0.001)
            sealed = S.seal(c.page) == "sealed"
    if c.p.returncode is not None and not change and not c.reported:
        c.reported = True
        measured(
            dict(
                family="T",
                case="seal",
                variant=CUTS[c.cut],
                rate_hz=c.hz,
                trial=c.trial,
                actor="survivor",
                clock="host MONOTONIC",
                identity=c.identity,
                first_busy=busy,
                elapsed_ns=monotonic_ns() - start,
                sealed=sealed,
            )
        )
    assert sealed == (c.p.returncode is not None)
    a = S.read(c.page)
    assert a == S.read(c.page)
    args = dict(raw=a, key=c.key, binding=c.binding, rate=c.hz, slow=c.slow, sealed=sealed)
    return inspect(**(args | change))


def step(
    c, action, frames=Z, *, repeat=1, cut=0, returns=(256,), off=(0, 0), missing=False, swap=False
):
    c.send(
        "step",
        step=dict(action=action, off=off, inject=dict(cut=cut, missing=missing)),
        frames=frames,
        repeat=repeat,
        returns=returns,
        swap=swap,
    )
    if cut:
        c.cut = cut
        mark = c._line(c.p.stderr)
        assert mark == dict(cut=cut, thread="processing" if cut <= 8 else "main")
        assert len(c.tasks()) == 6
        return read(c)
    return done(c)


def done(c):
    result = c.reply()
    times = result.pop("times")
    view, snap = read(c)
    assert view["state"] == "matched" and result["token"] == view["covers"]
    if result["pcm"]:
        assert view["candidate"] and result["token"] == view["authorized"]
    return view, snap, result, times


def resume(c):
    os.pwrite(c.page, struct.pack("<Q", 1), 40)
    os.write(c.writer, b".")
    return done(c)


def kill(c, view):
    assert c.end(True)["tasks_gone"]
    final = read(c)
    assert final[0] == view | dict(sealed=True)
    return final


def qualify(c):
    blocks = math.ceil(2 * c.hz / 256)
    v, _, r, _ = step(c, "Observe", repeat=blocks + 1)
    assert v["baseline"] == 256 and v["span"][1] - v["baseline"] == blocks * 256
    assert v["safe_completion"] and r["output"] == "Silence" and not v["authorized"]
    return v


def opened(c):
    qualify(c)
    v, _, r, _ = step(c, "Open", MARK)
    assert r["pcm"]["accepted"] == 256 and v["context"] == "PreRelease"
    assert r["pcm"]["first"] == [0, 0, 2, 0, 0, 254]
    return v


def cuts(hz):
    # Private injection never participates in the reader's decision.
    twins = []
    for i in range(1, 14):
        with worker(hz) as c:
            prior = opened(c)
            v, _ = step(c, "Play", MIXED if i in (4, 5) else MARK, cut=i, returns=[17, 239])
            final = kill(c, v)
            v, snap = final
            assert v["state"] == ("uncovered" if 2 <= i <= 7 else "matched")
            assert (v["authorized"] == prior["authorized"]) == (i < 11)
            assert bool(v["primary"]) == (i == 5)
            if i < 8:
                assert prior["record_sha256"] == v["record_sha256"]
            if i in (3, 4):
                twins.append(v)
            begin = prior["span"][1]
            assert v["accepted_end"] == begin + (17 if i == 13 else 0)
            assert v["offered_end"] == begin + (256 if i >= 12 else 0)
            emit(
                hz,
                "loss",
                CUTS[i],
                identity=c.identity,
                private_event=CUTS[i],
                first_knowledge="shared page at pause",
                service="after SIGKILL and reap",
                worker="processing" if i <= 8 else "memory sink",
                busy_before_reap=True,
                retained=v,
                previous=prior["covers"],
                uncertainty_ns=None,
                possible_accepted=[0, 256] if i == 12 else [17, 17] if i == 13 else [0, 0],
                last_possible_effect_ns=None,
                disposition="hold, pending primary" if v["primary"] else "hold, unsettled",
            )
            if i == 13:
                with worker(hz, binding=2, prior=final) as successor:
                    # Same numeric engine ID, no old permission, no normal output.
                    startup = successor.initial["held"]
                    assert startup["boundary"]["engine"] == v["boundary"]["engine"]
                    old, _, r, _ = step(successor, "Play", MARK)
                    assert not old["authorized"] and r["output"] == "Silence"
                    assert read(c, binding=2)[1] is None
                    late, _ = step(successor, "Observe", cut=7)
                    after, _ = kill(successor, late)
                    assert after["state"] == "uncovered" and after["torn"]
                    assert read(c) == final
                    emit(
                        hz,
                        "turnover",
                        "partial then torn",
                        identity=successor.identity,
                        predecessor=c.identity,
                        predecessor_token=v["covers"],
                        startup=startup,
                        retained=after,
                        disposition="hold both",
                    )
    assert twins[0] == twins[1]
    with worker(hz) as c:
        prior = opened(c)
        torn, _ = step(c, "Play", MIXED, cut=7)
        torn, _ = kill(c, torn)
        assert torn["primary"] and torn["state"] == "uncovered" and torn["torn"]
        assert torn["authorized"] == prior["covers"] and not torn["safe_completion"]
        emit(
            hz,
            "loss",
            "trip mid-slot",
            identity=c.identity,
            retained=torn,
            disposition="hold, primary without complete diagnosis",
        )
    # The independent one-shot sees unresolved work. Neither healthy nor
    # adverse resumption may restore the arm. Resume privately before exclusion.
    for i, frames in [(3, MARK), (4, MIXED), (8, MARK), (11, MARK), (13, MARK)]:
        with worker(hz) as c:
            prior = opened(c)
            v, _ = step(c, "Play", frames, cut=i, returns=[17, 239])
            if i in (3, 4):
                assert v["state"] == "uncovered" and not v["primary"]
            end, _, r, _ = resume(c)
            assert end["revoked"] and not end["safe_completion"]
            if i == 4:
                assert end["incident"] == ["Peak", "ShortPower", "LongPower"]
                assert end["primary"] and not r["pcm"]
            assert end["accepted_end"] == prior["span"][1] + (17 if i == 13 else 0)
            assert not r["pcm"] or not r["pcm"]["offers"][-1]
            supplied = (
                dict(
                    origin_ns=T,
                    service_ns=T + 10 * MS,
                    pcm_expiry_ns=T + 13 * MS,
                    guard_end_ns=T + 30 * MS,
                    conversion_end_ns=T + 30 * MS,
                    uncertainty_ns=0,
                )
                if i in (3, 4)
                else None
            )
            emit(
                hz,
                "resume",
                CUTS[i],
                identity=c.identity,
                first_knowledge=v,
                scripted_service=supplied,
                delivery="retire bit before resume",
                after=end,
                attempt=r,
                disposition="healthy interruption" if frames == MARK else "trip held",
            )

    for label, returns in [
        ("exact", [17, 0, 239, 256]),
        ("unknown", [17, None, 239]),
        ("substituted", [256]),
        ("missing lane 23", [256]),
    ]:
        with worker(hz) as c:
            opened(c)
            missing = label.startswith("missing")
            v, _, r, _ = step(
                c,
                "Play",
                PEAK if missing else MARK,
                missing=missing,
                returns=returns,
                swap=label == "substituted",
            )
            if missing:
                assert not v["complete"] and set(v["incident"]) == {"Peak", "Coverage"}
                assert r["output"] == "Discard" and not r["pcm"]
            elif label == "substituted":
                assert v["revoked"] and not r["pcm"]
            elif label == "exact":
                assert (
                    r["pcm"]["offers"] == [True, True, True, False] and r["pcm"]["accepted"] == 256
                )
            else:
                assert r["pcm"]["offers"] == [True, True, False] and r["pcm"]["accepted"] == 17
            if label != "exact":
                assert not step(c, "Play", MARK)[2]["pcm"]
            emit(
                hz,
                "sink",
                label,
                identity=c.identity,
                retained=v,
                scripted_returns=returns,
                attempt=r,
                disposition="exact suffix once" if label == "exact" else "held",
            )
    # Damage *after* intact publication is not a private non-publication.
    for i in (10, 13):
        with worker(hz) as c:
            opened(c)
            v, _ = step(c, "Play", MARK, cut=i, returns=[17, 239])
            assert read(c, key="foreign")[1] is None
            # A reservation advanced twice or an unmatched primary must
            # defeat an otherwise parseable publication after exclusion.
            raw = bytearray(S.read(c.page))
            struct.pack_into("<Q", raw, 0, v["covers"] + 4)
            assert read(c, raw=raw)[1] is None
            struct.pack_into("<2Q", raw, 0, v["word"], 1)
            assert read(c, raw=raw)[1] is None
            slot = S.HEAD + ((v["covers"] // 2) % 2) * S.SLOT
            os.pwrite(c.page, b"!", slot + 40)
            assert read(c)[0]["state"] == "invalid"
            os.write(c.writer, b".")
            r = c.reply()
            r.pop("times")
            if i == 10:
                assert not r["pcm"]
            else:
                assert r["pcm"]["offers"] == [True, False]
            assert c.end(True)["tasks_gone"]
            damaged, snap = read(c)
            assert damaged["sealed"] and not snap
            emit(
                hz,
                "corruption",
                CUTS[i],
                identity=c.identity,
                before=v,
                attempt=r,
                after=damaged,
                disposition="hold, no rollback",
            )


def check_power(bits, expected):
    for b, x in zip(bits, expected, strict=True):
        assert math.isclose(D.as_power(b), x, rel_tol=2e-12, abs_tol=1e-300), (D.as_power(b), x)


def prearm(hz):
    with worker(hz, slow=True) as c:
        v, _, _, _ = step(c, "Observe", repeat=12)
        seed = list(map(S.bits, SEED))
        assert v["power_bits"]["tw_l"] == seed
        check_power(
            v["assessment_bits"][0],
            [x * math.exp(-12 * 256 / hz / t) for x, t in zip(SEED, (0.04, 1))],
        )
        masked = step(c, "Masked")[0]
        assert masked["power_bits"] == v["power_bits"] and not masked["baseline"]
        emit(
            hz,
            "held",
            "12 quiet then masked",
            identity=c.identity,
            retained=v,
            masked=masked,
            accelerated_equivalent_ns=math.ceil(12 * 256 * 2_500_000_000 / hz),
            disposition="no cooling",
        )
    for action, off in [("Preview", [0, 6 * MS]), ("Preview", [0, 1]), ("Cool", [0, 6 * MS])]:
        for cut in (7, 0):
            with worker(hz, slow=True) as c:
                prior = step(c, "Observe")[0]
                res = step(c, action, off=off, cut=cut)
                if cut:
                    v = kill(c, res[0])[0]
                    assert v["power_bits"] == prior["power_bits"] and v["state"] == "uncovered"
                else:
                    v, _, r, _ = res
                    assert (
                        r["verified"] == (off[1] > 1) and not v["baseline"] and not v["authorized"]
                    )
                    seconds = 0.006 if r["verified"] else 0
                    check_power(
                        v["power_bits"]["tw_l"],
                        [x * math.exp(-seconds / t) for x, t in zip(SEED, (0.1, 1))],
                    )
                emit(
                    hz,
                    action,
                    f"{off[1]}-{CUTS[cut]}",
                    identity=c.identity,
                    supplied_off_ns=off,
                    retained=v,
                    disposition="held",
                )
    with worker(hz, slow=True) as c:
        v = step(c, "Preview", MIXED, off=[0, 6 * MS])[0]
        assert v["primary"] and v["veto"] and not v["baseline"]
        emit(hz, "Preview", "hot", identity=c.identity, retained=v, disposition="held")
    # Same pre-release window through the decisive candidate. Rebuilds
    # only receive the sealed snapshot and the supervisor's hold.
    for label, slow, seed, frames in [
        ("raw +0.01 dB", True, SEED, [[round(2**31 * 10 ** (-19.99 / 20)), 0, 0, 0]] * 256),
        ("candidate only", False, [0, 0], [[3 << 29, 0, 0, 0]] * 2 + Z[2:]),
        ("retained only", False, [0.0095, 0.001], [[1 << 30, 0, 0, 0]] + Z[1:]),
        ("mixed", False, SEED, MIXED),
    ]:
        with worker(hz, slow=slow, seed=seed) as c:
            window = qualify(c)
            v, _, r, _ = step(c, "Open", frames)
            assert not r["pcm"] and not v["baseline"] and not v["authorized"]
            if label == "raw +0.01 dB":
                assert v["veto"] and not v["incident"]
            if "only" in label:
                assert v["incident"] == ["ShortPower"]
                count, x = (2, 0.75) if label == "candidate only" else (1, 0.5)
                checks = []
                for b, t in [
                    (window["assessment_bits"][0][0], 0.002),
                    (window["power_bits"]["tw_l"][0], 0.005),
                ]:
                    checks.append(
                        x * x + (D.as_power(b) - x * x) * math.exp(-count / (hz * t)) >= 0.01
                    )
                assert checks == [label == "candidate only", label == "retained only"]
            if label == "mixed":
                assert v["incident"] == ["Peak", "ShortPower", "LongPower"]
            old = kill(c, v)
            with worker(hz, binding=2, prior=old, slow=slow) as new:
                after, _, r, _ = step(new, "Open", MARK)
                assert (
                    not r["pcm"]
                    and after["veto"] == v["veto"]
                    and after["incident"] == v["incident"]
                )
                emit(
                    hz,
                    "rejected OPEN",
                    label,
                    identity=c.identity,
                    window=window,
                    retained=v,
                    successor=after,
                    disposition="held",
                )
    with worker(hz, slow=True) as c:
        window = qualify(c)
        opening = step(c, "Open", MARK)[0]
        normal = step(c, "Play", MARK)[0]
        assert opening["context"] == "PreRelease" and normal["context"] == "Normal"
        for i, v in enumerate([opening, normal], 1):
            check_power(
                v["power_bits"]["tw_l"],
                [
                    2**-12 + (x - 2**-12) * math.exp(-i * 256 / hz / t)
                    for x, t in zip(SEED, (0.1, 1))
                ],
            )
            check_power(
                v["assessment_bits"][0],
                [
                    2**-12 + (D.as_power(b) - 2**-12) * math.exp(-256 / hz / t)
                    for b, t in zip(
                        (window if i == 1 else opening)["assessment_bits"][0],
                        (0.04 if i == 1 else 0.1, 1),
                    )
                ],
            )
        emit(
            hz,
            "OPEN",
            "uninterrupted",
            identity=c.identity,
            window=window,
            opening=opening,
            normal=normal,
            disposition="scripted signal",
        )
    for i in (7, 8, 11):
        with worker(hz, slow=True) as c:
            window = qualify(c)
            v, _ = step(c, "Open", MARK, cut=i)
            v, _ = kill(c, v)
            assert v["power_bits"] == (window if i == 7 else opening)["power_bits"]
            assert (v["authorized"] == v["covers"]) == (i == 11)
            emit(
                hz,
                "OPEN",
                CUTS[i],
                identity=c.identity,
                retained=v,
                prior=window,
                disposition="hold, unresolved opening",
            )
    with worker(hz) as c:
        opened(c)
        trip = step(c, "Play", MIXED)[0]
        denied = step(c, "Reset")[2]
        assert not denied["verified"]
        cooled = step(c, "Cool", off=[0, 100 * MS])[0]
        assert cooled["incident"] == trip["incident"] and cooled["power_bits"] != trip["power_bits"]
        reset, _, r, _ = step(c, "Reset")
        assert r["verified"] and reset["reset"] == 1 and not reset["incident"]
        assert reset["power_bits"] == cooled["power_bits"] and not reset["baseline"]
        retrip = step(c, "Observe", MIXED)[0]
        assert retrip["incident"] == trip["incident"] and not retrip["safe_completion"]
        emit(
            hz,
            "RESET",
            "guarded then retrip",
            identity=c.identity,
            trip=trip,
            denied=denied,
            cooled=cooled,
            reset=reset,
            retrip=retrip,
            disposition="held",
        )


def stop_envelope(hz, n, bits):
    # Independent zero-origin fixture, x^2=1/16 for exactly the first
    # 17 normal frames. Check every possible prefix with decimal arithmetic.
    proof = []
    with localcontext() as ctx:
        ctx.prec = 60
        for bit, tau in zip(bits, (5, 10), strict=True):
            step_decay = (-Decimal(1000) / (hz * tau)).exp()
            off = (-Decimal(50) / tau).exp()
            at = peak = Decimal(0)
            for i in range(n):
                at = at * step_decay + ((1 - step_decay) / 16 if i < 17 else 0)
                peak = max(peak, at)
            saved = Decimal.from_float(D.as_power(bit))
            # Compare the worst verified-off result with the actual retained
            # binary64 value. Leave generous headroom for this fixture.
            assert abs(saved - at) < at * Decimal("1e-12")
            assert saved > peak * off * Decimal("1.000000000001")
            proof.append(
                dict(
                    tau_ms=tau,
                    peak=float(peak),
                    peak_after_50ms=float(peak * off),
                    saved=float(saved),
                    positions=n + 1,
                )
            )
    return proof


def eligible(view, off, update_ns, proof, last_drive_ns, ordered):
    if (
        not view["sealed"]
        or last_drive_ns is None
        or not ordered
        or view["state"] == "invalid"
        or view.get("context") != "Normal"
        or not proof
        or update_ns is None
        or update_ns > SPAN
        or not off
        or off[0] < last_drive_ns
        or off[1] - off[0] < SPAN
    ):
        return False
    return True


def intervals(hz):
    with gzip.open(W_FILE) as records:
        wd = [r for r in map(json.loads, records) if r["family"] == "T" and r["rate_hz"] == hz]
    assert len(wd) == 6
    full = next(r for r in wd if r["case"] == "full")["verified_model_interval_ns"]
    assert full == [1029950000, 1079950000]
    for cut in (8, 7):
        with worker(hz, seed=[0.0, 0.0]) as c:
            qualify(c)
            base = step(c, "Open")[0]["accepted_end"]
            first = step(c, "Play", HEAT, returns=[17, 0, 239])[0]
            prev = step(c, "Play", repeat=6)[0]
            v, _ = step(c, "Play", cut=cut)
            prior = kill(c, v)
            v, _ = prior
            backlog = v["accepted_end"] - base
            n = v["span"][1] - base
            ahead = n - backlog
            assert backlog == 7 * 256 and ahead == (256 if cut == 8 else 0)
            assert v["authorized"] == prev["covers"] and v["state"] == (
                "matched" if ahead else "uncovered"
            )
            assert v["power_bits"]["tw_l"] == v["power_bits"]["tw_r"]
            proof = stop_envelope(hz, n, v["power_bits"]["tw_l"])
            duration = (n * 1_000_000_000 + hz - 1) // hz
            info = dict(
                earliest_stop=base,
                authorized_backlog_frames=backlog,
                backlog_limit_frames=hz * 41 // 1000,
                publication_lead_frames=ahead,
                updates=n,
                update_duration_ns=duration,
                first_block_bits=first["power_bits"],
                retained=v,
                independent_stops=proof,
                physical_proof=False,
            )
            assert backlog <= info["backlog_limit_frames"] and duration < SPAN
            for source in wd:
                name = source["case"]
                off = source["verified_model_interval_ns"]
                assert (
                    source["retirement_binding"] is None and source["physical_interval_ns"] is None
                )
                if off:
                    assert (
                        off[0] == 1029950000
                        and off[1] - off[0] == source["verified_model_duration_ns"]
                    )
                facts = source["supplied"]
                last = None
                if (
                    facts["continuous"]
                    and facts["excluded"]
                    and facts["runoff"] is not None
                    and facts["observed"] is not None
                ):
                    last = facts["observed"] + facts["runoff"] + source["start_error_ns"]
                    assert off[1] == facts["coverage_end"] - source["end_error_ns"]
                ok = eligible(v, off, duration, proof, last, True)
                assert ok == (name == "full")
                applied = None
                if ok:
                    with worker(hz, binding=2, prior=prior, span=off) as new:
                        applied = new.initial["compensation"]
                        assert applied == {"applied": True, "cooling": False, "duplicate": False}
                        assert new.initial["held"]["boundary"]["credited_end"] == {
                            "secs": 1,
                            "nanos": 79950000,
                        }
                        # A wholly additional supplied millisecond only.
                        cooled = step(new, "Cool", off=[off[1], off[1] + MS])[0]
                        check_power(
                            cooled["power_bits"]["tw_l"],
                            [x["saved"] * math.exp(-1 / x["tau_ms"]) for x in proof],
                        )
                        # A successor inherits the consumed end, even with a
                        # different recovery ID. Delayed proof cannot cool twice.
                        credited = kill(new, cooled)
                        with worker(hz, binding=3, prior=credited, span=off) as again:
                            late = again.initial["compensation"]
                            assert not any(late.values())
                        applied = applied | dict(
                            after_turnover=late,
                            after_extra_ms=cooled["power_bits"],
                            unchanged=new.initial["held"]["power_bits"],
                        )
                emit(
                    hz,
                    name,
                    CUTS[cut],
                    identity=c.identity,
                    clock="logical_ns",
                    supplied_watchdog=source,
                    last_possible_drive_ns=last,
                    compensation=applied,
                    assessment_current=bool(ahead),
                    thermal_eligible=ok,
                    **info,
                    disposition="thermal prerequisite only" if ok else "hold",
                )
            if not ahead:
                continue
            for label, extra, off, numeric, excluded, ordered in [
                ("below", SPAN - duration - 1, full, proof, True, True),
                ("equal", SPAN - duration, full, proof, True, True),
                ("over", SPAN - duration + 1, full, proof, True, True),
                ("off+1", 0, [full[0], full[1] + 1], proof, True, True),
                ("later drive", 0, full, proof, False, True),
                ("early start", 0, [t - 1 for t in full], proof, True, True),
                ("reordered", 0, full, proof, True, False),
                ("missing estimate", 0, full, None, True, True),
            ]:
                ok = eligible(
                    v, off, duration + extra, numeric, full[0] if excluded else None, ordered
                )
                assert ok == (label in ("below", "equal", "off+1"))
                emit(
                    hz,
                    "bound",
                    label,
                    identity=c.identity,
                    clock="logical_ns",
                    interval_ns=off,
                    supplied_update_uncertainty_ns=extra,
                    duration_ns=duration,
                    upper_ns=duration + extra,
                    thermal_eligible=ok,
                    ordered=ordered,
                    excluded=excluded,
                    numerical_proof=bool(numeric),
                    disposition="thermal prerequisite only" if ok else "hold",
                )
    # A quiet, positive incoming load below normal binary64 range cannot
    # use the qualification of the 17-frame pulse. No blanket epsilon.
    with worker(hz, seed=[1e-320, 1e-320]) as c:
        qualify(c)
        step(c, "Open")
        v, _ = step(c, "Play", cut=8)
        v, _ = kill(c, v)
        assert all(D.as_power(x) < sys.float_info.min for x in v["power_bits"]["tw_l"])
        assert not eligible(v, full, SPAN, None, full[0], True)
        emit(
            hz,
            "bound",
            "subnormal",
            identity=c.identity,
            retained=v,
            thermal_eligible=False,
            disposition="hold, no numerical certificate",
        )


def retirement(o, frames, label, host):
    """New conditional branch. No acknowledgement or cursor for the Backend call."""
    hz = o["rate_hz"]
    key = o["write_id"]
    ticket = ("teardown", key)
    new = D.digest([key, "successor", 15])
    trip = label in ("trip", "dead-trip")
    death = label == "dead-trip"
    owner = 2 if o["loss_ns"] and o["case"] == "python" else 1
    facts = dict(
        scope=key,
        death=False,
        watchdog_hold=True,
        continuous_inhibit=True,
        exclusive=False,
        settled=False,
        ingress_fenced=False,
        receipt=None,
        destruction=None,
        history=False,
        owner_reconciled=True,
        protected=True,
        integrity=True,
        local_change=True,
        output=True,
        commands=True,
        evidence=True,
        teardown_ok=False,
        owner_loss=bool(o["loss_ns"]),
        last_effect_ns=[T + 16 * MS, T + 17 * MS],
        private_ns=[T + 18 * MS, T + 19 * MS],
        external_ns=None,
        checked_ns=T + 21 * MS,
        approved_ns=None,
    )
    row = dict(rate_hz=hz, denied=[], teardown_ns=T + 12 * MS, retirement_model=facts)
    assert D.teardown(key, ticket, facts) and not D.can_dispose(key, ticket, facts)
    restrictions = []
    if label == "independent-veto":
        restrictions.append("watchdog-veto")
    fd = os.memfd_create("private-stop", os.MFD_ALLOW_SEALING)

    def rebuild(d):
        assert D.construct(key, ticket, facts, approval, new, fresh)
        result = d.ask(
            "construct",
            key=key,
            successor=new,
            owner=owner,
            hold=True,
            boundary=history["boundary"],
            veto=bool(restrictions),
        )
        assert result["held"] and d.workers() == D.WORKERS
        D.retained(history, result["history"])
        row["successor"] = result["history"]
        assert d.ask("open", key=new, owner=owner) == {"denied": True}
        assert d.ask("observe", key=key, owner=owner) == {"denied": True}
        if restrictions:
            assert d.ask("observe", key=new, owner=owner) == {"denied": True}
            d.send("exit")
        else:
            # Supplied later observation and release commands check markers only.
            w = d.ask("observe", key=new, owner=owner)
            assert w["baseline_power_bits"] == history["power_bits"]
            assert w["credited"] == w["required"] == math.ceil(2 * hz / 256) * 256
            row["window"] = w
            row["opening_sha256"] = D.pcm(Z, d.ask("open", key=new, owner=owner))
            marker = Z[:37] + [[0, 0, 1 << 24, 0]] + Z[38:]
            row["diagnostic_sha256"] = D.pcm(marker, d.ask("grant", key=new, frames=marker))
        d.reap()

    try:
        with D.process(fd) as old:
            report = old.ask(
                "old",
                key=key,
                rate=hz,
                fd=fd,
                frames=frames,
                healthy=False,
                trip=trip,
                retain=False,
            )
            history = row["history"] = report["history"]
            assert report["held_bytes"] == 18432
            assert old.workers() == D.WORKERS
            row["sealed"] = D.seal(fd, key, history, report["veto"])
            if history["primary"]:
                restrictions.append("incident")
            if report["veto"]:
                restrictions.append("detector-veto")
            assert trip == bool(history["primary"]) == report["veto"]
            start = monotonic_ns()
            assert old.ask("premature", key=key) == dict(partial=0)
            host["premature_flush_ns"] = [start, monotonic_ns()]
            start = monotonic_ns()
            late = old.ask("late", newer=False)
            host["late_input_ns"] = [start, monotonic_ns()]
            assert late["late"] == frames[17:] and late["queued"] == 4
            row["after_premature_flush"] = dict(queued_blocks=4, late_frames=239, credited=False)
            # Supplied termination, reap, no pending operation, alias, relaunch
            # or live PCM. Only future effects are settled. Count stays null.
            facts.update(exclusive=True, settled=True)
            assert not D.can_dispose(key, ticket, facts)
            start = monotonic_ns()
            fence = old.ask("fence", key=key)
            host["fence_ns"] = [start, monotonic_ns()]
            row["fence_history"] = fence["history"]
            facts["ingress_fenced"] = fence["fenced"] == key
            assert D.can_dispose(key, ticket, facts)
            assert D.dispose(old, key, "death" if death else "live", facts, row, host)
            facts["history"] = (
                history == fence["history"] and sha256(S.read(fd)).hexdigest() == row["sealed"]
            )
            if death:
                assert old.p.returncode == -signal.SIGKILL and facts["receipt"] is None
                facts["destruction"] = key
            assert not D.credit(key, ticket, facts)
            facts["external_ns"] = [T + 19 * MS, T + 20 * MS]
            assert D.credit(key, ticket, facts)
            fresh = D.must_replace(facts)
            approval = ("construct-held", key, new)
            assert not D.construct(key, ticket, facts, approval, new, fresh)
            facts["approved_ns"] = T + 22 * MS
            row["denied"] = D.denials(key, ticket, facts, new, fresh)
            row.update(
                restrictions=restrictions,
                fresh=fresh,
                construction="held",
                release=False,
                retry=False,
                new_play_required=True,
                thermal_interval=None,
                history_count=o["accepted"],
                last_effect_proved=False,
            )
            if not fresh:
                rebuild(old)
        if fresh:
            with D.process(fd) as replacement:
                replacement.send("fresh", key=key, rate=hz, fd=fd)
                rebuild(replacement)
        return row
    finally:
        os.close(fd)


def r_cases():
    def key(r):
        return tuple(r[k] for k in D.KEY)

    raw = BACKEND.read_bytes()
    assert sha256(raw).hexdigest() == CONTROL["sources"]["R"]["content_sha256"]
    writer = {key(r): r for r in map(json.loads, raw.splitlines()) if r["variant"] == "inflight"}
    with lzma.open(OLD / "capture/disposal.ndjson.xz") as f:
        past = {key(r): r for r in map(json.loads, f) if r["fixture"] == "backend"}
    assert len(writer) == len(past) == 32
    unknown = set(map(tuple, CONTROL["R_unknown"]))
    for obs, rows in D.read_traces():
        setup, reg, offer = D.check_trace(obs, rows)
        a = writer.pop(key(obs))
        historical = past.pop(key(obs))
        assert a["historical"] == obs and all(historical[k] == v for k, v in obs.items())
        scope = dict(
            scope=setup["scope"],
            binding=obs["binding"],
            identity=setup["identity"],
            registration=reg,
            writer_attempt=offer["attempt"],
            aggregate=offer["frames"],
            source=obs["source"],
            sample_sha256=obs["sample_sha256"],
            authorization_ns=offer["authorized"],
        )
        assert a["write_id"] == D.digest(scope)
        base = {
            k: a[k]
            for k in CONTROL["R_columns"]
            + [
                "clock",
                "identity",
                "authority",
                "first_notice_ns",
                "writer_cut",
                "historical",
                "scripted_e_input",
                "logical_uncertainty_ns",
                "observed_last_effect_ns",
            ]
        }
        base.update(
            family="R",
            actor="DSP disposal",
            trial=1,
            release=False,
            original_result=historical["result"],
            candidate_scope=historical["scope"],
            thermal_binding=None,
        )
        print(
            D.encode(base | dict(disposal_variant="historical", disposition=historical["result"]))
        )
        if obs["outcome"] != "unknown":
            continue
        unknown.remove(tuple(a[k] for k in CONTROL["R_columns"]))
        assert a["outstanding"] and a["accepted"] is None and historical["result"] == "quarantined"
        labels = ["conditional"]
        if a["control"] and a["case"] == "manager":
            labels += ["trip", "dead-trip", "independent-veto"]
        for label in labels:
            host = dict(
                family="R",
                actor="DSP disposal",
                trial=1,
                clock="host MONOTONIC",
                identity=a["identity"],
                disposal_variant=label,
                **{k: a[k] for k in CONTROL["R_columns"]},
            )
            result = retirement(a, offer["samples"], label, host)
            measured(host)
            print(
                D.encode(
                    base
                    | dict(
                        disposal_variant=label,
                        comparison=result,
                        disposition="held-veto"
                        if result["restrictions"]
                        else "clean under supplied conditions",
                    )
                )
            )
    assert not unknown and not past and not writer


def measured(r):
    print(D.encode(r), file=host_file, flush=True)


def overhead(hz):
    with worker(hz, seed=[0.0, 0.0]) as c:
        opened(c)
        # A constant cost stimulus itself trips the frozen-signal policy.
        frozen = step(c, "Play", MARK, repeat=math.ceil(2 * hz / 256) + 1)[0]
        assert frozen["incident"] == ["DcFrozen", "DcFrozen"] and not frozen["safe_completion"]
        emit(
            hz, "cost control", "constant", identity=c.identity, retained=frozen, disposition="held"
        )
    with worker(hz, seed=[0.0, 0.0]) as c:
        opened(c)
        # Compare detector and marginal publication on the same blocks.
        paced = MARK[:128] + Z[128:]
        step(c, "Play", paced, repeat=32)
        v, _, r, times = step(c, "Play", paced, repeat=1024)
        assert v["safe_completion"] and r["alloc"] == 0
        trip, _, failure, one = step(c, "Play", MIXED)
        assert trip["incident"] and failure["alloc"] == 0
        for label, result, values in [("normal", r, times), ("trip", failure, one)]:
            measures = {}
            for name, col in zip(
                ["assessment_ns", "publication_ns", "scripted_sink_ns"], zip(*values), strict=True
            ):
                x = sorted(col)
                measures[name] = dict(
                    median=x[len(x) // 2], p99=x[math.ceil(0.99 * len(x)) - 1], max=x[-1]
                )
            measured(
                dict(
                    family="T",
                    case="cost",
                    variant=label,
                    rate_hz=hz,
                    trial=c.trial,
                    actor="processing and memory sink",
                    identity=c.identity,
                    clock="host Instant",
                    unit="ns",
                    count=len(values),
                    bytes_last=result["bytes"],
                    alloc_or_free=0,
                    chunk_ns=256 * 1_000_000_000 // hz,
                    publish_over_ms=sum(x[1] > MS for x in values),
                    **measures,
                )
            )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("requires assertions")
    signal.signal(signal.SIGALRM, D.timeout)
    with Path(sys.argv[3]).open("x") as host_file:
        original()
        for hz in RATES:
            cuts(hz)
            prearm(hz)
            intervals(hz)
            overhead(hz)
        r_cases()
