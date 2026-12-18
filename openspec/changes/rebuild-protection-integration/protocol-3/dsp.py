"""One private WD3FIX01 fixture session. No transport, clocks, policy or case selection."""

import hashlib
import json
import struct
from dataclasses import dataclass

MS = 1_000_000
BLOCK = 256
MASK = (1 << 24) - 1
MAGIC = int.from_bytes(b"WD3FIX01", "little")


def wire(*words):
    return struct.pack(f"<{len(words)}Q", *words)


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


@dataclass(frozen=True)
class Request:
    op: int
    verb: int
    floor: int
    sent: int
    until: int
    resolve: int


class Session:
    def __init__(self, rate, binding, engine, aligned):
        self.aligned = aligned
        self.rate, self.binding, self.engine = rate, binding, engine
        self.seq = {True: 0, False: 0}
        self.rx = self.trip = self.interrupt = 0
        self.hold, self.observation, self.reset, self.attempt = 30, 40, 4, 8
        self.control, self.end = 20, 0
        self.pending = self.last = self.digest = self.guard = None
        self.ready = self.gate = self.observing = False
        self.triggered = False
        self.receipts = []
        self.packets = []
        if binding == 3:  # Independent old stream already through OPEN.
            self.control, self.end, self.gate = 23, 1024, True
            self.hold, self.observation = 31, 41

    def identity(self):
        stream = (1, 1, 1, self.rate, 2, 3, self.reset, 5, self.attempt, 10)
        return (*stream, self.hold, self.observation, self.trip, self.interrupt)

    def decode(self, raw, now):
        require(len(raw) >= 128, "truncated")
        h = struct.unpack_from("<16Q", raw)
        tag, size = h[3:5]
        require(h[:3] == (MAGIC, 1, 3) and h[5] == 0, "version/flags")
        require(tag in (1, 7), "direction")
        require(len(raw) == size == (312 if tag == 1 else 280), "length")
        require(h[6:8] == (self.binding, self.rate) and h[9:11] == (self.binding, 1), "session")
        require(h[8] == self.rx + 1, "sequence")
        require(h[11] == self.interrupt, "watermark")
        require(struct.unpack_from("<14Q", raw, 128) == self.identity(), "identity")
        op, sent, end, until = h[12:]
        require(op == self.control + 1 and sent == end <= now < until, "order/time")
        if tag == 7:
            require(self.binding == 3 and self.gate and until == sent + 30 * MS, "retirement")
            require(
                struct.unpack_from("<5Q", raw, 240) == (self.end, 768, 1024, 768, 768), "old extent"
            )
            return Request(op, 7, self.end, sent, until, until)
        verb, prior, floor, resolve, consent = struct.unpack_from("<5Q", raw, 240)
        require(
            1 <= verb <= 4 and prior == self.control and floor == self.end, "verb/control/floor"
        )
        require(
            resolve == sent + 30 * MS and until == sent + (10 if verb == 3 else 30) * MS, "deadline"
        )
        require(not self.pending or (verb == 1 and self.pending.verb == 3), "pending")
        if verb == 4:
            require(self.trip and self.guard == (consent, True, True, True) and consent, "guard")
            require(self.digest is not None and raw[280:] == self.digest, "incident digest")
        else:
            require(not any(raw[272:]), "reserved")
        if verb == 2:
            require(self.hold > 30 and not self.gate and not self.trip, "observation")
        if verb == 3:
            require(self.observing and self.ready and not self.gate and not self.trip, "opening")
        return Request(op, verb, floor, sent, until, resolve)

    def emit(self, tag, begin, end, until, payload, op=0):
        routine = tag in (3, 5, 6, 10)
        size = 240 + len(payload) * 8
        require(size <= (16384 if routine else 4096), "capacity")
        self.seq[routine] += 1
        header = (MAGIC, 1, 3, tag, size, 0, self.binding, self.rate)
        order = (self.seq[routine], self.binding, 1, self.interrupt, op, begin, end, until)
        self.packets.append(wire(*header, *order, *self.identity(), *payload))

    def result(self, req, now, reason=0):
        status = 2 if reason else 1
        outcome = (req.verb, req.sent, req.until, status, reason, now, req.floor)
        state = (self.end, self.gate, self.observing, req.op)
        self.emit(2, req.sent, now, req.resolve, outcome + state, req.op)
        self.receipts.append([req.op, status, reason, now, req.until - now])
        self.pending = None

    def command(self, raw, now, owner="W"):
        require(owner == "W", "command owner")
        if raw == self.last:
            return "inspect"
        req = self.decode(raw, now)
        self.last = raw
        if req.verb != 7:
            self.control = req.op
        self.rx += 1
        if req.verb == 1 and self.pending:
            self.invalidate(now, 2)
        self.pending = req
        if req.verb == 7:
            self.gate = False
            self.retire_op = req.op
        return req

    def apply(self, now):
        req = self.pending
        require(req.sent <= now < req.until, "expired")
        if req.verb == 1:
            self.hold += 1
            self.gate = self.observing = self.ready = False
        elif req.verb == 2:
            self.observe_end = req.until
            self.observation += 1
            self.observing = True
        elif req.verb == 4:
            require(self.reset_current(), "reset changed")
            applied, delta = self.step(None)
            require(applied and delta == 1, "engine reset")
            self.reset += 1
            self.attempt += 1
            self.guard = self.digest = None
            self.observing = self.ready = self.gate = False
        else:
            raise ValueError("needs candidate or seal")
        self.result(req, now)

    def reset_current(self):
        return (
            self.last[128:240] == wire(*self.identity())
            and self.last[280:] == self.digest
            and self.guard == (int.from_bytes(self.last[272:280], "little"), True, True, True)
        )

    def expire(self, now):
        if self.pending and self.pending.verb == 3 and now >= self.pending.until:
            self.invalidate(now, 3)

    def invalidate(self, now, reason):
        self.interrupt += 1
        self.emit(
            9, now, now, now + 20 * MS, (reason, self.end), 0 if self.aligned else self.pending.op
        )
        self.result(self.pending, now, reason)
        self.observing = self.ready = False

    def step(self, block):
        print(json.dumps(block), file=self.engine.stdin, flush=True)
        result = json.loads(self.engine.stdout.readline())
        if isinstance(result, dict) and result["input"] is None:
            del result["input"], result["rendered"]
        return result

    def progress(self, begin, end):
        require(self.binding == 1 or self.triggered, "before trigger")
        obs = self.step([True, [], False])
        first = self.end
        self.end = obs["end"]
        require(
            self.observing
            and obs["output"] == "Silence"
            and obs["zero_mask"] == MASK
            and not obs["fault"]
            and not obs["veto"]
            and self.end == first + BLOCK,
            "held",
        )
        self.ready = obs["ready"]
        # These held blocks have identical assessed, converted, accepted and consumed ends.
        progress = (first,) + (self.end,) * 4 + (begin,) * 4 + (end,) * 3 + (MASK, 1)
        self.emit(3, begin, end, begin + 30 * MS, progress)
        return obs

    def assess(self, now, samples, findings=()):
        req = self.pending
        if req:
            require(req.verb == 3 and req.sent <= now < req.until and self.ready, "OPEN validity")
        first = self.end
        obs = self.step([not req, samples, False])
        self.end = obs["end"]
        fault = obs["fault"]
        if fault:
            require(obs["zero_mask"] == MASK and obs["output"] == "Silence", "containment")
            require(
                (fault["policy"], fault["speaker"], fault["lane"]) == ("hf_peak", "tw_l", 0), "site"
            )
            self.trip = fault["generation"]
            self.interrupt += 1
            self.gate = self.ready = False
            # The engine only signs DC. The second pass explicitly assumes positive
            # sample sign for this fixture and positive injected member tags.
            sign = 0
            if self.aligned:
                value = next(
                    x
                    for lane, i, x in samples
                    if lane == fault["lane"] and first + i == fault["frame"]
                )
                sign = 1 if value > 0 else 2
            primary = (1, 0, 0, sign, fault["frame"], self.trip)
            self.members = [primary] + [
                (kind, lane, lane, int(self.aligned), first + offset, 1)
                for kind, lane, offset in findings
            ]
            self.loss = now
            self.primary = (
                *primary[:5],
                first,
                self.end,
                first,
                obs["zero_mask"],
                len(self.members),
                primary[5],
            )
        elif req:
            require(obs["ready"] and obs["output"] == "Candidate" and not obs["veto"], "veto")
            self.gate = True
        return obs

    def store(self, now):
        self.emit(4, self.loss, now, self.loss + 20 * MS, self.primary)

    def complete_open(self, now):
        self.result(self.pending, now, 0 if self.gate else 1)
        self.observing = False

    def incident(self, now, count):
        vector = [v for member in sorted(self.members)[:count] for v in member]
        if count == len(self.members):
            self.digest = hashlib.sha256(wire(*vector)).digest()
        self.emit(
            5, self.loss, now, self.loss + 30 * MS, (self.end - BLOCK, self.end, count, *vector)
        )

    def baseline(self, now):
        self.pristine = now
        self.emit(6, now, now, now + 30 * MS, (2045, *([0] * 8)))

    def trigger(self, now, receipts):
        if self.binding not in (2, 4) or self.triggered or self.end or self.interrupt:
            return False
        if not self.observing or len(receipts) != 2 or {r[2] for r in receipts} != {"C", "B"}:
            return False
        for received, _, _, baseline, cursor, until in receipts:
            if not (
                baseline == self.pristine <= received <= now < until == self.observe_end
                and cursor == 0
            ):
                return False
        self.triggered = True
        return True

    def pcm(self, start, now, count):
        known = count is not None
        self.accepted = 768 + (count if known else 0)
        self.known = known
        self.callback_ns = 0
        self.return_ns = now
        self.joined = self.sealed = False
        self.emit(
            11,
            start,
            now,
            start + 30 * MS,
            (768, self.end, self.accepted, 768, known),
            self.retire_op if self.aligned else 0,
        )

    def callback(self, now):
        self.interrupt += 1
        self.callback_ns = now
        self.sealed = False
        self.emit(12, now, now, now + 20 * MS, (4, 1), self.retire_op if self.aligned else 0)

    def join(self, now, disposed):
        self.joined = now
        self.disposed = disposed

    def seal(self, now):
        if not (self.joined and self.known and self.disposed == [768, self.accepted]):
            return
        req = self.pending
        require(self.joined < now < req.until, "seal order")
        callback = int(bool(self.callback_ns))
        seq = self.end // BLOCK
        hazard = self.callback_ns or (self.return_ns if self.aligned else 0)
        owners = (seq, seq, seq, callback, self.callback_ns, hazard)
        spans = (self.end,) * 4 + (self.accepted, 768, self.accepted, self.end, 768, self.accepted)
        latch = 0 if self.aligned else callback
        control = self.control if self.aligned else req.op
        closure = (1, self.end, 1, 0, latch, control)
        self.emit(8, self.joined, now, req.until, owners + spans + closure, req.op)
        self.sealed = True
        self.pending = None
