"""Fresh standalone histories and a separate scripted Backend crossing."""

import math
from codec import MASK, MS
from engine import engine


def recurrence(binary, i, rate):
    decay = math.exp(-256 / (rate * 0.005))
    low = 0.0105 * math.exp(-51 / (rate * 0.005))
    single = math.exp(-1 / (rate * 0.005))
    for case in ("persistent", "recurrence", "gap", "masked"):
        with engine(binary, rate, i["power"], normal=True) as (_, step):
            a = step(held=True, fill=[[0, math.sqrt(0.011 / (1 - decay))]])
            step("save")
            b = step(held=True, fill=[[0, math.sqrt((0.0105 - 0.011 * decay) / (1 - decay))]])
            if case == "gap":
                step("gap")
            if case == "masked":
                step(held=True, masked=True)
            pulse = (
                [[0, 51, math.sqrt((0.0103 - low * single) / (1 - single))]]
                if case == "recurrence"
                else []
            )
            c = step(held=True, put=pulse)
            reset = step("reset")
            yield dict(rate=rate, case=case, first=a, continued=b, after=c, reset=reset)

    # Two distinct pulse counts. The block policy reports its exclusive end for every rise.
    impulse = math.sqrt(0.0103 / (1 - single))
    second = math.sqrt(0.0103 * (1 - single**105) / (1 - single))
    for case, extra in (("one-rise", []), ("two-rises", [[0, 105, second]])):
        with engine(binary, rate, i["power"], normal=True) as (_, step):
            put = [[0, 0, impulse], *extra]
            row = step(held=True, put=put)
            yield dict(rate=rate, case=case, put=put, candidate=row)


def marked(n):
    return [[4, j, (j + 1) * 2**-16] for j in range(n)]


def crossing(binary, i, rate):
    base = i["origin_ns"]
    for case, fork in i["write_forks"].items():
        times = {
            k: base + v if v is not None else None
            for k, v in (i["write_ns"] | fork).items()
            if k not in ("invalid", "stall", "mask")
        }
        call, cut, ret = times["dispatch"], times["detection"], times["return"]
        r = dict(
            case=case,
            rate=rate,
            times=times,
            offer=[0, 256],
            actual_fence=None,
            irreversible=None,
            possible_ns=[call, ret] if call else None,
            acceptance_ns=None,
            accepted=[0, 17] if call and ret else None,
            disputed=[0, 256] if call and not ret else None,
            cancelled=[17, 256] if call and ret else ([0, 256] if not call else None),
        )
        with engine(binary, rate, normal=True) as (_, step):
            for _ in range(4):
                previous = step(put=[[0, 4, 0.02]])
            r["previous"] = previous
            if not fork.get("stall"):
                trip = step(
                    put=[[lane, 17, 1.0 if lane == 0 else 0.001] for lane in range(24)],
                    invalid=fork.get("invalid"),
                )
                r["trip"] = trip
                if call and ret:
                    r["marker"] = step(put=marked(17), trace=True)
                if "invalid" in fork:
                    step("save")
                    r["reset_probe"] = step("reset")
            else:
                times["detection"] = None
            # The input may remain buffered even when a local result is known.
            r["writer_settled_at_request"] = bool(not call or ret and ret < times["reset_request"])
            r["old_buffers_excluded"] = False
            r["assumed_authorized_end"] = previous["state"]["end"]
            r["verified_mask"] = fork.get("mask", MASK) if "trip" in r else 0
            r["required_shutdown_ns"] = cut if "trip" in r else None
            r["observed_shutdown_ns"] = None
            yield r


def history(binary, i, rate):
    # Positive control of the same offline filter, then stale-input counterexamples.
    blocks = math.ceil(2 * rate / 256) + 1
    for case in ("retained", "recreated", "queued", "partial"):
        with engine(binary, rate, normal=True) as (_, step):
            for _ in range(4):
                step(put=[[0, 4, 0.02]])
            trip = step(put=[[0, 17, -1.0]])
            step("save")
            delay = (blocks + 1) * 256
            step("fir", delay=delay)
            old = step(put=marked({"queued": 0, "partial": 8}.get(case, 17)), trace=True)
            if case != "retained":
                step("fir", delay=delay)
            reset = step("reset")
            step("observe")
            first_affected = None
            for j in range(blocks):
                late = marked(17)[{"queued": 0, "partial": 8}.get(case, 17) :]
                block = step(held=True, trace=True, put=late if j == 1 else [])
                if max(map(abs, block["in4"])) > 1e-8 and first_affected is None:
                    first_affected = block
                if j == 0:
                    baseline = block
            # Standalone unheld probe only. No authorization inferred from readiness.
            candidate = step(trace=True)
            yield dict(
                rate=rate,
                case=case,
                delay=delay,
                trip=trip,
                marker=old,
                reset=reset,
                baseline=baseline,
                first_affected=first_affected,
                ready=block,
                probe=candidate,
            )

    policies = {"peak": i["mixed"]["peak"], "s": i["mixed"]["s"], "l": i["mixed"]["l"]}
    with engine(binary, rate, policies, normal=True) as (_, step):
        step("bind")
        first = step(put=[[0, 17, 1.0]])
        step("save")
        marker = step(put=marked(17), trace=True)
        other = step(held=True, fill=[[4, 0.45]])
        denied = step("reset")
        start = i["origin_ns"] + 60 * MS
        cooled = step("cool", start=start, end=start + 100 * MS)
        stale = step("reset")
        yield dict(
            rate=rate,
            case="competing-held",
            first=first,
            marker=marker,
            other=other,
            denied=denied,
            cooled=cooled,
            stale=stale,
        )


def eligible(r):
    """Retrospective input-only policy check. No writer or W action is simulated here."""
    t = r["times"]
    trip = r.get("trip")
    if not t["dispatch"]:
        return "skipped"
    if not trip:
        return "no detection"
    if t["authorization"] >= t["detection"]:
        return "late authorization"
    if not t["return"] or t["return"] - t["authorization"] > MS:
        return "unresolved" if not t["return"] else "late return"
    if not trip["incident"]["complete"]:
        return "incomplete"
    if r["verified_mask"] != MASK or any(
        b["output"] != "Silence" or b["output_mask"] for b in (trip, r["marker"])
    ):
        return "coverage"
    if any(t.get(k, t["return"] + 1) <= t["return"] for k in ("optical", "destination")):
        return "independent veto"
    return "conditional"
