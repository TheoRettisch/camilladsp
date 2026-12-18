"""DSP-side offline comparison only. One already authenticated W per disposable session."""

import hashlib
import struct

MS = 1_000_000
MAGIC = int.from_bytes(b"D3INC001", "little")
KINDS = {
    "peak": 1,
    "short_power": 2,
    "excursion": 3,
    "long_power": 4,
    "rms": 5,
    "signed_dc": 6,
    "frozen": 7,
    "model_domain": 8,
}
MASK = (1 << 24) - 1


def pack(*words):
    return struct.pack(f"<{len(words)}Q", *words)


def require(ok, why):
    if not ok:
        raise ValueError(why)


def member(plan, f):
    kind, speaker, lane = f["kind"], f["speaker"], f["lane"]
    site = ["excursion" if kind == "model_domain" else kind, speaker, f["policy"], lane]
    require(any(t[:4] == site for t in plan["targets"]), "unbound target")
    require(f["polarity"] in ((1, -1) if kind == "signed_dc" else (None,)), "reason")
    return (
        KINDS[kind],
        plan["speakers"].index(speaker),
        lane,
        {None: 0, 1: 1, -1: 2}[f["polarity"]],
        f["frame"],
        f["generation"],
    )


class Session:
    def __init__(self, rate, binding, plan, step):
        self.rate, self.binding, self.plan, self.step = rate, binding, plan, step
        self.hold, self.obs, self.reset, self.attempt = 30, 40, 4, 8
        self.control, self.end = 20, 0
        self.trip = self.loss = self.rx = 0
        self.seq = {True: 0, False: 0}
        self.gate = self.observing = self.ready = False
        self.pending = self.last = self.result = self.digest = self.consent = None
        self.latched = self.failed = False

    def identity(self):
        return (
            1,
            1,
            1,
            self.rate,
            2,
            3,
            self.reset,
            5,
            self.attempt,
            10,
            self.hold,
            self.obs,
            self.trip,
            self.loss,
        )

    def packet(self, kind, begin, end, until, *body, op=0):
        routine = kind in (3, 5, 6, 10)
        size = 240 + 8 * len(body)
        require(size <= (16384 if routine else 4096), "capacity")
        self.seq[routine] += 1
        return pack(
            MAGIC,
            1,
            3,
            kind,
            size,
            0,
            self.binding,
            self.rate,
            self.seq[routine],
            self.binding,
            1,
            self.loss,
            op,
            begin,
            end,
            until,
            *self.identity(),
            *body,
        )

    def receive(self, raw, now, owner="W"):
        require(owner == "W", "owner")
        if raw == self.last:
            return ("inspect", self.result)
        require(len(raw) == 312, "length")
        h = struct.unpack("<39Q", raw)
        require(h[:8] == (MAGIC, 1, 3, 1, 312, 0, self.binding, self.rate), "session")
        require(
            h[8:12] == (self.rx + 1, self.binding, 1, self.loss) and h[16:30] == self.identity(),
            "epoch",
        )
        op, sent, end, until = h[12:16]
        verb, prior, floor, resolve, consent = h[30:35]
        require(
            not self.pending and prior == self.control and op == prior + 1 and floor == self.end,
            "order",
        )
        require(
            1 <= verb <= 4
            and sent == end <= now < until
            and resolve == sent + 30 * MS
            and until == sent + (10 if verb == 3 else 30) * MS,
            "command",
        )
        require(verb == 4 or not any(raw[272:]), "reserved")
        self.pending = (verb, sent, until, floor, resolve, consent)
        self.control, self.last, self.result = op, raw, None
        self.rx += 1
        return ("queued", None)

    def finish(self, now, reason):
        verb, sent, until, floor, resolve, _ = self.pending
        self.result = self.packet(
            2,
            sent,
            now,
            resolve,
            verb,
            sent,
            until,
            2 if reason else 1,
            reason,
            now,
            floor,
            self.end,
            self.gate,
            self.observing,
            self.control,
            op=self.control,
        )
        self.pending = None
        return self.result

    def apply(self, now):
        verb, _, until, _, _, consent = self.pending
        require(verb != 3, "candidate required")
        row = None
        reason = 0
        if now >= until:
            reason = 3
        elif verb == 1:
            self.hold += 1
            self.gate = self.observing = self.ready = False
        elif verb == 2:
            require(self.hold > 30 and not self.latched and not self.gate, "held")
            self.obs += 1
            self.observing = True
            self.ready = False
            row = self.step("observe")
        else:
            if self.failed or not self.latched or not self.digest:
                reason = 5
            elif self.last[280:] != self.digest:
                reason = 4
            elif (
                not consent
                or self.consent != consent
                or self.last[128:240] != pack(*self.identity())
            ):
                reason = 6
            else:
                row = self.step("reset")
                if row["applied"]:
                    self.reset += 1
                    self.attempt += 1
                    self.latched = self.observing = self.gate = self.ready = False
                    self.digest = None
                else:
                    reason = 6
            self.consent = None
        return reason, row

    def guard(self, consent, asserted, muted, settled, history):
        self.consent = consent if asserted and muted and settled and history else None
        if not history:
            self.failed = True

    def progress(self, begin, end):
        require(self.observing and not self.latched, "not observing")
        row = self.step(held=True)
        s = row["state"]
        require(
            row["output"] == "Silence"
            and not row["output_mask"]
            and not s["veto"]
            and "incident" not in row
            and s["end"] == self.end + 256,
            "prefix",
        )
        first, self.end, self.ready = self.end, s["end"], s["ready"]
        return self.packet(
            3,
            begin,
            end,
            begin + 30 * MS,
            first,
            *([self.end] * 4),
            *([begin] * 4),
            end,
            end,
            end,
            MASK,
            1,
        ), s

    def assess(self, source, latch, **samples):
        opening = self.pending is not None and self.pending[0] == 3
        if opening:
            _, sent, until, *_ = self.pending
            require(
                sent <= latch < until
                and self.observing
                and self.ready
                and not self.latched
                and not self.failed,
                "opening",
            )
        self.first = self.end
        row = self.step(held=not opening, **samples)
        self.end = row["state"]["end"]
        if "incident" in row:
            self.gate = self.ready = False
            self.latched = True
            self.inc = row["incident"]
            self.digest = self.consent = None
            require(
                source <= latch
                and self.inc["complete"]
                and row["output"] == "Silence"
                and not row["output_mask"],
                "incomplete",
            )
            self.trip = self.inc["generation"]
            self.loss += 1
            self.source, self.latch = source, latch
            self.primary = member(self.plan, self.inc["primary"])
        elif opening:
            self.gate = row["output"] == "Candidate" and row["state"]["ready"]
        return row

    def store(self, now):
        require(now >= self.latch, "early store")
        p = self.primary
        return self.packet(
            4,
            self.source,
            now,
            self.latch + 20 * MS,
            *p[:5],
            self.first,
            self.end,
            self.first,
            MASK,
            0,
            p[5],
            self.latch,
        )

    def diagnose(self, now, capacity=16384):
        inc = self.inc
        entries = sorted(
            (member(self.plan, f) for f, _ in inc["members"]), key=lambda m: (m[1], m[0], m[3])
        )
        if (
            self.failed
            or any(a != b or a["generation"] != self.trip for a, b in inc["members"])
            or len({m[:4] for m in entries}) != len(entries)
            or self.primary not in entries
            or len(entries) > self.plan["reserve"]
            or 280 + 48 * len(entries) > min(capacity, 16384)
        ):
            self.failed = True
            return None
        body = (
            self.first,
            self.end,
            len(entries),
            inc["continuity"],
            inc["primary"]["origin"],
            *(v for m in entries for v in m),
        )
        packet = self.packet(5, self.source, now, self.latch + 30 * MS, *body)
        self.digest = hashlib.sha256(packet[48:64] + packet[72:96] + packet[128:]).digest()
        self.step("save")
        return packet
