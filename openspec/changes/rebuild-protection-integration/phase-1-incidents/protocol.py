"""Driver only. Request bytes are local stimuli. No Watchdog implementation."""

from hashlib import sha256
import struct
from codec import MS, Session, pack
from engine import engine, excursion


def request(d, verb, t, consent=0, digest=bytes(32)):
    until = t + (10 if verb == 3 else 30) * MS
    return (
        b"D3INC001"
        + pack(
            1,
            3,
            1,
            312,
            0,
            d.binding,
            d.rate,
            d.rx + 1,
            d.binding,
            1,
            d.loss,
            d.control + 1,
            t,
            t,
            until,
            *d.identity(),
            verb,
            d.control,
            d.end,
            t + 30 * MS,
            consent,
        )
        + digest
    )


def receive_vector(raw, plan, primary, session):
    # Local structural reader for the wire controls. Cross-owner import remains separate.
    if len(raw) < 280 or len(raw) % 8:
        raise ValueError("short")
    v = struct.unpack("<" + "Q" * (len(raw) // 8), raw)
    n = v[32]
    if v[30:32] != session[35:37] or v[31] - v[30] != 256:
        raise ValueError("assessment")
    if v[3:5] != (5, len(raw)) or not 1 <= n <= plan["reserve"] or len(raw) != 280 + 48 * n:
        raise ValueError("extent")
    if (
        v[:3] != session[:3]
        or v[6:8] != session[6:8]
        or v[9:12] != session[9:12]
        or v[16:30] != session[16:30]
    ):
        raise ValueError("session")
    names = {
        1: "peak",
        2: "short_power",
        3: "excursion",
        4: "long_power",
        5: "rms",
        6: "signed_dc",
        7: "frozen",
        8: "excursion",
    }
    sites = {(k, plan["speakers"].index(s), lane) for k, s, _, lane, *_ in plan["targets"]}
    keys = []
    for j in range(35, len(v), 6):
        k, s, lane, p, f, g = v[j : j + 6]
        if (names.get(k), s, lane) not in sites or p not in ((1, 2) if k == 6 else (0,)):
            raise ValueError("site")
        if g != session[28] or not (v[30] <= f < v[31] if k in (1, 3, 8) else f == v[31]):
            raise ValueError("occurrence")
        keys.append((s, k, p))
    if keys != sorted(set(keys)) or primary not in [v[i : i + 6] for i in range(35, len(v), 6)]:
        raise ValueError("order/primary")
    return sha256(pack(*v[6:8], *v[9:12], *v[16:])).digest()


def replace(raw, offset, word):
    return raw[:offset] + pack(word) + raw[offset + 8 :]


def decode(trip, raw, plan):
    h = struct.unpack("<42Q", trip)
    p = (*h[30:35], h[40])
    digest = receive_vector(raw, plan, p, h)
    bad = {
        "tag": replace(raw, 304, 0 if p[0] == 6 else 1),
        "assessment": replace(raw, 240, 7),
        "speaker": replace(raw, 288, 1),
        "lane": replace(raw, 296, 23),
        "generation": replace(raw, 320, 99),
        "session": replace(raw, 48, 99),
        "truncated": raw[:-8],
    }
    if len(raw) > 328:
        bad.update(
            reverse=raw[:280] + raw[328:] + raw[280:328],
            duplicate=raw[:328] + raw[280:328] + raw[376:],
            absent=replace(replace(raw[:-48], 32, len(raw) - 48), 256, h_count(raw) - 1),
        )
    errors = {}
    for key, packet in bad.items():
        try:
            receive_vector(packet, plan, p, h)
        except ValueError as exc:
            errors[key] = str(exc)
    return digest, errors


def h_count(raw):
    return int.from_bytes(raw[256:264], "little")


def protocol(binary, i, rate, record):
    t = i["origin_ns"]
    mixed = i["mixed"] | {"x": dict(i["mixed"]["x"], model=excursion(rate))}
    # Independent fresh actors. The driver owns branch labels and delivery times.
    runs = [("healthy", None, {})] + [
        (f"peak-{j}", None, {"put": [s]}) for j, s in enumerate(i["peaks"])
    ]
    runs += [
        ("retrip-" + str(src), None, {"put": [i["peaks"][1]]}) for src in i["retrip_source_ns"]
    ]
    runs += [(k, None, {"put": [i["peaks"][1]]}) for k in ("delayed", "same-boundary")]
    runs += [
        (k, mixed, i["mixed_samples"])
        for k in ("exact", "omit", "substitute", "overflow", "loss", "consent")
    ]
    samples = i["mixed_samples"]
    runs.append(
        (
            "inverted",
            mixed,
            dict(put=samples["put"], fill=[[lane, -v] for lane, v in samples["fill"]]),
        )
    )
    runs.append(("coalesced", None, {"put": [[0, 17, 1.0], [0, 20, -1.0], [0, 23, 1.0]]}))
    for case, policies, samples in runs:
        with engine(binary, rate, policies) as (plan, step):
            d = Session(rate, 5 if policies else 1, plan, step)

            def send(direction, when, raw):
                record(rate, case, direction, when, raw)
                return raw

            def command(verb, now, **kw):
                raw = request(d, verb, now, **kw)
                d.receive(send("W", now, raw), now)
                return raw

            for verb, offset in [(1, 0), (2, 3)]:
                now = t + offset * MS
                command(verb, now)
                reason, _ = d.apply(now + MS)
                result = d.finish(now + MS, reason)
                send("D", now + 2 * MS, result)
            if policies:
                step("bind")
            trigger = t + 6 * MS
            u = trigger
            while not d.ready:
                end = trigger + (d.end + 256) * 10**9 // rate
                packet, state = d.progress(u, end)
                send("D", end, packet)
                u = end
                if d.end > 100000:
                    raise RuntimeError("no healthy prefix")
            command(3, u)
            put = [[lane, 2, (lane + 1) * 2**-20] for lane in range(24)]
            row = d.assess(
                u + 4 * MS,
                u + 5 * MS,
                **(samples if policies else {"put": put + samples.get("put", [])}),
            )
            r = dict(case=case, rate=rate, u=u, plan=plan, prefix=state, candidate=row)
            if d.latched:
                trip = send("D", u + 5200000, d.store(u + 5100000))
            result = d.finish(u + 5 * MS, 0 if d.gate else 1)
            send("D", u + 6 * MS, result)
            if case == "healthy":
                r["next"] = step("normal")["state"]
                yield r
                continue
            if case.startswith("peak-"):
                send(
                    "D",
                    u + 6100000,
                    d.packet(10, u + 5 * MS, u + 6100000, u + 35 * MS, d.first, d.end, 0),
                )
            raw = d.diagnose(u + 6200000, 615 if case == "overflow" else 16384)
            digest = bytes(32)
            if raw:
                send("D", u + 6500000, raw)
                digest, r["invalid"] = decode(trip, raw, plan)
                r["digest"] = digest.hex()
            if case.startswith("peak-") or case == "inverted":
                yield r
                continue
            if policies:
                # Only a synthetic cooling proof is supplied. No W action is inferred.
                start = u + 15 * MS
                r["cooling"] = []
                for stop in (u + 45 * MS, u + 115 * MS):
                    r["cooling"].append(step("cool", start=start, end=stop))
                    start = stop
                submit = u + 116 * MS
            else:
                submit = u + 7 * MS
            if case in ("omit", "substitute"):
                # Remove sub_b short or change just its occurrence. Preserve the primary.
                k = next(j for j in range(280, len(raw), 48) if raw[j : j + 16] == pack(2, 3))
                alt = raw[:k] + raw[k + 48 :] if case == "omit" else replace(raw, k + 40, 2)
                if case == "omit":
                    alt = replace(replace(alt, 32, len(alt)), 256, h_count(raw) - 1)
                digest = sha256(alt[48:64] + alt[72:96] + alt[128:]).digest()
            d.guard(1, True, True, True, case != "loss")
            reset = command(4, submit, consent=2 if case == "consent" else 1, digest=digest)

            reason, r["reset"] = d.apply(submit + MS)
            if case == "same-boundary":
                r["retrip"] = d.assess(u + 7900000, u + 8 * MS, put=[[0, 9, 1.0]])
                send("D", u + 8500000, d.store(u + 8300000))

            result = d.finish(submit + MS, reason)
            delivery = submit + 2 * MS
            send("D", delivery, result)
            if not policies and case not in ("same-boundary", "coalesced"):
                source = u + (
                    i["retrip_source_ns"][0] if case == "delayed" else int(case.split("-")[1])
                )
                r["retrip"] = d.assess(source, source + 100000, put=[[0, 9, 1.0]])
                packet = d.store(source + 300000)
                delivery = u + i["retrip_delivery_ns"] + (2 * MS if case == "delayed" else 0)
                send("D", delivery, packet)
            r["inspection"] = d.receive(send("W", delivery + 1, reset), delivery + 1) == (
                "inspect",
                result,
            )
            r["after"] = step("save")
            yield r

    for sign in (1, -1):
        case = f"dc{sign}"
        with engine(binary, rate, i["dc"], normal=True) as (plan, step):
            d = Session(rate, 6, plan, step)
            for block in range(128):
                source = t + block * 256 * 10**9 // rate
                end = t + (block + 1) * 256 * 10**9 // rate
                row = d.assess(source, end, fill=[[4, sign * 0.25]])
            trip = d.store(end + 100000)
            raw = d.diagnose(end + 200000)
            record(rate, case, "D", end + 150000, trip)
            record(rate, case, "D", end + 300000, raw)
            digest, errors = decode(trip, raw, plan)
            yield dict(
                rate=rate, case=case, plan=plan, candidate=row, digest=digest.hex(), invalid=errors
            )


def readers(i, rate):
    # Final consumer probes using only already installed ends. No stopped-reader callbacks.
    t = i["origin_ns"]
    for stopped in ("C", "B"):
        ends = {"C": t + 57 * MS, "B": t + 59 * MS}
        live = "B" if stopped == "C" else "C"
        ends[live] = t + (72 if live == "B" else 70) * MS
        cut = ends[stopped]
        yield dict(
            rate=rate,
            case="reader-" + stopped,
            installed=ends,
            probes=[[now, now < min(t + 60 * MS, *ends.values())] for now in (cut - 1, cut)],
        )
