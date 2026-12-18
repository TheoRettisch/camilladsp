"""Drive one event at a time from the public schedule. Never read the peer's producer or oracle."""

from copy import copy
import json
import subprocess
from dsp import BLOCK, MS, Session, wire, require


def change(packet, offset, value):
    return packet[:offset] + wire(value) + packet[offset + 8 :]


def adverse(raw):
    return {
        "stale": change(raw, 144, 2),
        "truncated": raw[:120],
        "length": change(raw, 32, len(raw) + 8),
        "gap": change(raw, 64, 2),
        "watermark": change(raw, 88, 1),
    }


def send(d, event, requests):
    now, direction, offset, size = event
    assert direction == "W"
    packet = requests[offset : offset + size]
    req = d.command(packet, now)
    assert d.command(packet, now) == "inspect"
    return req


def retirement(d, case, history, requests, inputs):
    spec = inputs["retirement"]
    origin = inputs["origin_ns"]
    times = {key: origin + t for key, t in spec["relative_ns"].items()}
    send(d, history[0], requests)
    # The old offer is outstanding at revoke. The fixture supplies no earlier call start.
    count = spec["return_count"] if case != "retire-unknown" else None
    d.pcm(origin, times["return"], count)
    if case == "retire-xrun":
        d.callback(times["callback"])
    for t, kind, *args in history:
        if kind == "join":
            d.join(t, args)
    d.seal(times["seal"])
    issued = d.sealed
    if case == "retire-after-seal":
        d.callback(times["reconcile"] + 1)
    return dict(
        accepted=[0, d.accepted],
        disputed=[] if d.known else spec["offer"],
        resident=[768, d.accepted] if d.known else None,
        discard=[d.accepted, d.end] if d.known else None,
        joined_ns=d.joined or None,
        sealed_ns=times["seal"] if issued else None,
        seal_valid=d.sealed,
        callback_ns=d.callback_ns or None,
    )


def checkout(d, events, start, inputs):
    ready = [e for e in events if e[1] == "ready"]
    early = inputs["origin_ns"] + inputs["finite_ns"]["early"]
    assert not copy(d).trigger(early, [r for r in ready if r[0] <= early])
    assert not copy(d).trigger(start, [ready[0], ready[0]])
    assert not copy(d).trigger(start, [ready[0], ready[1][:4] + [1, ready[1][-1]]])
    assert not copy(d).trigger(d.observe_end, ready)
    primed = copy(d)
    primed.end = 1
    assert not primed.trigger(start, ready)
    require(d.trigger(start, ready), "finite start")
    assert not d.trigger(start, ready)
    return dict(readers=ready, trigger_ns=start)


def positions(stopped):
    # A separate compressed burst avoids an earlier timer winning at nominal spacing.
    readers = {"C": 0, "B": 0}
    missing = {}
    for head in range(1, 34):
        for role, position in readers.items():
            if head - 32 >= position + 1:
                missing.setdefault(role, position + 1)
            elif role != stopped:
                readers[role] = head
        if head == 32:
            assert not missing
    return dict(positions=readers, missing=missing, writer_allowed=not missing)


def markers(d, inputs):
    # Isolated final-candidate identity path with a scripted writer and ring.
    m = inputs["markers"]
    seq = list(range(m["first"], m["first"] + m["count"])) + [0] * m["zero_tail"]
    mapped = d.end
    writer = mapped - m["loopback_offset"]
    seen, pcm = [], []
    for start in range(0, len(seq), BLOCK):
        sparse = [[0, i, n / 2**20] for i, n in enumerate(seq[start : start + BLOCK])]
        obs = d.step([not d.gate, sparse, True])
        require(not obs["fault"] and obs["end"] == mapped + start + BLOCK, "marker assessment")
        seen.extend(round(x * 2**20) for x in obs["input"])
        pcm.extend(round(x * 2**20) for x in obs["rendered"])
    capacity = m["ring_capacity"]
    assert len(pcm) <= capacity

    def consumed(data, count):
        ring = [None] * capacity
        for i, value in enumerate(data, mapped):
            ring[i % capacity] = value
        return [ring[i % capacity] for i in range(mapped, mapped + count)] == seq

    return dict(
        writer=[writer, writer + len(seq)],
        input=[mapped, mapped + len(seen)],
        assessed=seen == seq,
        shifted=seen[1:] + [0] == seq,
        pcm_end=mapped + len(pcm),
        held_zero=not any(pcm),
        ring=consumed(pcm, len(pcm)),
        short=consumed(pcm, len(pcm) - 1),
        substituted=consumed([0] * len(pcm), len(pcm)),
        usb={"kind": "unavailable"},
    )


def request_controls(rate, raw, now):
    probes = adverse(raw) | {
        "abi": change(raw, 8, 2),
        "protocol": change(raw, 16, 2),
        "layout": change(raw, 136, 2),
        "floor": change(raw, 256, 1),
        "unused": change(raw, 280, 1),
        "owner": raw,
        "expired": raw,
    }
    denied = {}
    for key, packet in probes.items():
        d = Session(rate, 1, None, False)
        try:
            d.command(
                packet, now + (30 * MS if key == "expired" else 0), "C" if key == "owner" else "W"
            )
        except ValueError as err:
            denied[key] = str(err)
            assert not d.rx and not d.gate
        else:
            raise AssertionError(key)
    return denied


def drive(d, case, history, requests, inputs, retrip, reset_probe):
    origin = inputs["origin_ns"]
    if d.binding == 3:
        return retirement(d, case, history, requests, inputs)
    if len(history) == 1:
        d.baseline(origin)
        base = d.packets.pop()
        d.packets.append(
            (adverse(base) | {"threaded": change(base, 240, 2047 if d.aligned else 2046)})[case]
        )
        return {}
    commands = iter(row for row in history if row[1] == "W")
    finite = d.binding in (2, 4)
    f = inputs["finite_ns"]
    for name, op, _, apply, _ in inputs["commands_ns"]:
        req = send(d, next(commands), requests)
        assert req.op == op
        d.apply(origin + (f[name.lower()] if finite else apply))
    if finite:
        d.baseline(origin + f["observe"])
    start = origin + (f["trigger"] if finite else inputs["prefix"]["trigger_ns"])
    checkout_info = checkout(d, history, start, inputs) if finite else {}
    u = start
    blocks = 0
    while not d.ready:
        require(blocks < len(history), "window never ready")
        begin = start + blocks * BLOCK * 1_000_000_000 // d.rate if d.aligned else u
        blocks += 1
        u = start + blocks * BLOCK * 1_000_000_000 // d.rate
        if finite and blocks <= 2:
            u = origin + f["blocks"][blocks - 1]
        obs = d.progress(begin, u)
        if case == "short" and obs["credit"] + BLOCK >= obs["required"]:
            break
        if case == "finite" and blocks == 6:
            break
    out = dict(
        u_ns=u,
        baseline=obs["baseline"],
        floor=d.end,
        credit=obs["credit"],
        plan=obs["required"],
        ready=d.ready,
        **checkout_info,
    )
    if case == "normal":
        out["denied"] = request_controls(
            d.rate, requests[history[0][2] : history[0][2] + 312], origin
        )
    if case == "finite":
        out["gaps"] = [positions(role) for role in ("C", "B")]
        out["markers"] = markers(d, inputs)
        cut = min(*f["limits"], f["E"])
        boundary = f["S"] + 2_000 * MS
        out["join"] = dict(
            frozen_ns=origin + cut,
            dispatch_ns=origin + f["dispatch"],
            applied_ns=origin + f["applied"],
            accepted_ns=origin + f["accepted"],
            slack_ns=min(boundary, cut) - f["accepted"],
        )
        out["join_probes"] = [
            t < min(limit, boundary)
            for t, limit in ((boundary - 1, f["E"]), (boundary, f["E"]), (cut, cut))
        ]
    if case in ("short", "finite"):
        return out
    peak = inputs["sparse_candidate"]
    if case in ("stored", "private", "urgent-full", "routine-full"):
        loss = inputs["loss_ns"]
        frozen = case in ("stored", "private")
        latch = u + (loss["latch"] if frozen else 0)
        out["local"] = d.assess(latch, peak)
        if case != "private":
            d.store(u + (loss["store"] if frozen else 0))
        return out

    opened = send(d, next(commands), requests)
    assert opened.sent == u
    timing = inputs["open_relative_ns"]
    if case == "cancel":
        fence = send(d, next(commands), requests)
        d.apply(fence.sent)
    elif case == "equality":
        d.expire(u + timing["at_end"])
    else:
        now = u + timing["candidate"]
        multi = case in ("partial", "reset+retrip")
        out["candidate"] = d.assess(
            now,
            peak if multi or case == "peak+bad-meter" else [],
            inputs["other_incident_inputs"] if multi else [],
        )
        if d.trip:
            d.store(now)
        d.complete_open(now)
        if case == "forward":
            out["markers"] = markers(d, inputs)
        if case == "peak+bad-meter":
            d.emit(10, now, u + timing["receipt"], now + 30 * MS, (d.end - BLOCK, d.end, 0))
        if multi:
            d.incident(u + timing["receipt"], len(d.members) - int(case == "partial"))
            out["digest"] = d.digest.hex() if d.digest else None
        if case == "partial":
            # A separate attempted reset with every other prerequisite present.
            probe = copy(d)
            probe.guard = (1, True, True, True)
            try:
                send(probe, reset_probe, requests)
            except ValueError as err:
                out["partial_reset"] = str(err)
            else:
                raise AssertionError("partial RESET admitted")
        if case == "reset+retrip":
            g = inputs["recovery"]
            d.guard = (g["consent"], g["asserted"], g["muted"], g["all_eligible"])
            try:
                send(d, next(commands), requests)
            except ValueError as err:
                out["refused"] = str(err)
                return out
            d.apply(u + g["apply_ns"])
            now = u + retrip
            out["next"] = d.assess(now, [g["next_candidate"]])
            d.store(now)
            assert d.command(d.last, now) == "inspect" and d.trip == 2
    return out


def exchange(bundle, engine, out, aligned, retrip, negative=False):
    inputs = json.loads((bundle / "inputs.json").read_text())
    requests = (bundle / "requests.bin").read_bytes()
    packets = {}
    local, index = [], []
    histories = list(map(json.loads, (bundle / "index.ndjson").read_text().splitlines()))
    reset_probe = {
        rate: next(e for e in reversed(events) if e[1] == "W")
        for rate, case, _, events in histories
        if case == "reset+retrip"
    }
    if negative:
        # Supplemental comparison only. Keep the original bundle untouched.
        inputs["sparse_candidate"][0][2] = -1.0
        histories = [row for row in histories if row[1] == "peak+bad-meter"]
    for rate, case, binding, events in histories:
        with subprocess.Popen(
            [engine, str(rate)], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as child:
            d = Session(rate, binding, child, aligned)
            result = drive(d, case, events, requests, inputs, retrip, reset_probe[rate])
        require(child.returncode == 0, "engine")
        local.append(
            dict(
                rate_hz=rate,
                case=case,
                binding=binding,
                rx=d.rx,
                results=d.receipts,
                gate=d.gate,
                trip=d.trip,
                reset=d.reset,
                interruption=d.interrupt,
                **result,
            )
        )
        # The public index only supplies file slots and delivery times, never payloads.
        slices = [event for event in events if event[1] == "D"]
        if result.get("refused"):
            events = events[:-2]
            slices = slices[:-2]
        for (_, _, offset, size), packet in zip(slices, d.packets, strict=True):
            require(
                len(packet) == size and packets.setdefault(offset, packet) == packet,
                "slice conflict",
            )
        index.append([rate, case, binding, events])
    stream = bytearray()
    for offset, packet in sorted(packets.items()):
        require(offset >= len(stream), "overlap")
        stream.extend(bytes(offset - len(stream)))
        stream.extend(packet)
    (out / "dsp.bin").write_bytes(stream)
    for name, rows in [("local", local), ("index", index)]:
        (out / (name + ".ndjson")).write_text(
            "".join(json.dumps(r, separators=(",", ":")) + "\n" for r in rows)
        )
