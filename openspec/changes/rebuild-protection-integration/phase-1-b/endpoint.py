"""Scratch Watchdog endpoint. Installed alongside the pinned independent decoder."""

import hashlib
import json
import math
import mmap
import os
import struct
import sys
from decoder import require, words, MS

MAGIC = b"B3TRIAL1"
AREA = b"B3RETAIN"
MASK = (1 << 64) - 1
SPEAKERS = ["mid_l", "mid_r", "sub_a", "sub_b", "tw_l", "tw_r"]
LANES = [2, 3, 4, 4, 0, 1]
REASON = {
    "peak": 1,
    "rms": 4,
    "short_power": 5,
    "long_power": 6,
    "frozen": 8,
    "signed_dc": 10,
    "excursion": 13,
}


def catalog(rate, b):
    frozen = math.ceil(2 * rate / 256) * 256

    def short(tau):
        return math.ceil(2 * tau * rate / 256) * 256

    return {
        1: [
            ("frozen", 4, "hf_freeze", 1, frozen),
            ("peak", 4, "hf_peak", 1, 0),
            ("frozen", 5, "hf_freeze", 1, frozen),
            ("peak", 5, "hf_peak", 1, 0),
        ],
        2: [
            ("peak", 4, "peak", 1, 0),
            ("rms", 2, "r", 1, 256),
            ("short_power", 2, "s", 2, short(0.005)),
            ("short_power", 3, "s", 2, short(0.005)),
            ("long_power", 2, "l", 2, 0),
            ("excursion", 3, "x", 1, 375 * 256),
            ("short_power", 0, "m", 2, short(0.002)),
            ("long_power", 0, "n", 2, 0),
        ],
        3: [("short_power", 4, "s", 2, short(0.005))],
        4: [("signed_dc", 2, "d", 1, 3 * 64 * 256)],
        5: [
            ("peak", 4, "peak", 1, 0),
            ("peak", 5, "peak", 1, 0),
            ("short_power", 2, "s", 2, short(0.005)),
            ("short_power", 3, "s", 2, short(0.005)),
            ("long_power", 2, "l", 2, 0),
        ],
    }[b]


def unpack(raw):
    return struct.unpack("<%dQ" % (len(raw) // 8), raw)


def members(v):
    return [v[j : j + 10] for j in range(23, len(v) - 1, 10)]


class Owner:
    def __init__(self, fd, rate, binding, inc, plan, backend="standard", capacity=69632):
        self.rate, self.b, self.inc = rate, binding, inc
        cfg = catalog(rate, binding)
        self.window = max(x[-1] for x in cfg)
        targets = [[k, SPEAKERS[s], p, LANES[s], v, f] for k, s, p, v, f in cfg]
        require(
            backend == "standard"
            and sorted(targets) == sorted(plan["targets"])
            and self.window == plan["required"]
            and plan["speakers"] == SPEAKERS,
            "catalog",
        )
        self.sites = {(REASON[k], s) for k, s, *_ in cfg}
        if (10, 2) in self.sites:
            self.sites.add((11, 2))
        if (13, 3) in self.sites:
            self.sites.add((14, 3))
        require(
            capacity == os.fstat(fd).st_size == 69632
            and plan["reserve"] == 133
            and 192 + 80 * plan["reserve"] <= 16384,
            "capacity",
        )
        try:
            mmap.mmap(fd, capacity, access=mmap.ACCESS_WRITE)
        except PermissionError:
            pass
        else:
            raise ValueError("writable")
        self.mem = mmap.mmap(fd, capacity, access=mmap.ACCESS_READ)
        require(
            self.mem[:72] == AREA + words([1, capacity, 16384, 4, 1, inc, binding, rate]), "page"
        )
        self.hold, self.obs, self.reset, self.attempt = 30, 40, 4, 8
        self.period = 1
        self.tx = self.rx = self.frame = self.credit = self.n = self.cleared = 0
        self.pending = self.consent = self.verified = self.proof = self.guard = self.last_source = (
            None
        )
        self.off_since = self.cool_until = None
        self.retry = False
        self.open = self.critical = self.observing = self.baseline = False
        self.used = set()
        self.primary = {}
        self.reports = {}
        self.done = {}
        self.affected = set()
        self.after = None

    def head(self):
        return tuple(struct.unpack_from("<Q", self.mem, i)[0] for i in (128, 192, 256))

    def current(self):
        return (
            not self.critical
            and self.n > self.cleared
            and self.verified is not None
            and self.head() == (self.n, self.n, 0)
            and self.off_since is not None
        )

    def target(self):
        digest = hashlib.sha256(words([self.period]))
        for i in range(self.cleared + 1, self.n + 1):
            digest.update(self.reports[i])
        return digest.digest()

    def site(self, key, lo, hi, n):
        detector, sp, lane, tag, frame, generation = key
        require((detector, sp) in self.sites and LANES[sp] == lane, "site")
        require(tag == {10: 1, 11: 2}.get(detector, 0) and generation == n, "identity")
        require(lo <= frame < hi if detector in (1, 13, 14) else frame == hi, "diagnostic")

    def trip(self, t):
        self.open = self.observing = False
        self.consent = self.verified = None
        self.credit = 0
        self.cool_until = None
        n = self.n + 1
        pos = 4096 + (n - 1) * 16384
        require(self.head()[1:] == (n, 0) and n <= 4, "loss")
        raw = self.mem[pos + 8 : pos + 168]
        h = unpack(raw)
        require(
            h[0] == 2 * n
            and raw[8:16] == AREA
            and h[2:7] == (self.inc, self.b, self.rate, 2, 3)
            and h[9:12] == (n, self.frame, self.frame + 256)
            and h[13] == MASK,
            "primary",
        )
        source = h[12]
        require(source <= t and (not self.primary or source > self.primary[n - 1][12]), "clock")
        if h[7:9] != (self.reset, self.attempt):
            # A later restriction can arrive over shared memory before the earlier RESULT.
            q = self.pending
            require(
                q
                and q[16] == 4
                and h[7:9] == (self.reset + 1, self.attempt + 1)
                and self.after is None
                and source > q[13],
                "order",
            )
            self.after = (source, n)
        self.site(h[14:], self.frame, self.frame + 256, n)
        self.n = n
        self.primary[n] = h
        self.frame += 256
        require(t < source + 20 * MS, "trip overdue")
        return {
            "primary": h[14:],
            "pending_count": True,
            "end": source + 20 * MS,
            "inhibited": True,
        }

    def active_end(self, n, site):
        # A site can persist through intervening blocks without another report.
        for i in range(n - 1, self.cleared, -1):
            if self.primary[i][7:9] != self.primary[n][7:9]:
                break
            for row in members(unpack(self.reports[i])):
                if row[:4] == site:
                    return self.primary[i][11] if row[9] else None
        return None

    def domain_prefix(self, n, rows, travel, lo):
        # Travel skips out-of-domain samples. The domain violation may itself persist.
        site = (14, *travel[1:4])
        domain = next((r for r in rows if r[:4] == site), None)
        if domain is None:
            return self.active_end(n, site) is not None
        if domain[4] != lo:
            return False
        # A domain recurrence needs an in-domain evaluation before its first new rise.
        if domain[6] != lo:
            return domain[6] > travel[4]
        return not domain[9] if domain[8] == 1 else domain[7] > travel[4]

    def verify(self, raw, n):
        require(192 <= len(raw) <= 10832, "extent")
        v = unpack(raw)
        require(v[0] == 2 * n and v[1:21] == self.primary[n], "join")
        size = v[21]
        require(
            1 <= size <= len(self.sites) and v[22] == 1 and len(v) == 24 + size * 10, "membership"
        )
        check = 14695981039346656037
        for word in v[2:-1]:
            check = ((check ^ word) * 1099511628211) & MASK
        require(check == v[-1], "checksum")
        rows = members(v)
        keys = [(r[1], r[0]) for r in rows]
        require(keys == sorted(set(keys)) and v[15:21] in [r[:6] for r in rows], "order/primary")
        lo, hi = v[11:13]
        for r in rows:
            self.site(r[:6], lo, hi, n)
            first, last, count, active = r[6:]
            require(
                active <= 1
                and 1 <= count <= 128
                and lo <= first <= last <= hi
                and (count == 1) == (first == last)
                and last - first >= 2 * (count - 1),
                "crossing",
            )
            if r[0] in (4, 8, 10, 11):
                require(first == last == hi and active, "window")
            else:
                require(last < hi, "sample")
                if r[0] in (1, 13, 14):
                    previous = self.active_end(n, r[:4])
                    require(active or last < hi - 1, "terminal")
                    # An adjacent active sample cannot clear and rise at the boundary.
                    require(first != lo or previous != lo, "persistence")
                    if first != r[4]:
                        require(previous is not None and first >= r[4] + 2, "sample")
                        require(
                            r[4] == lo or (r[0] == 13 and self.domain_prefix(n, rows, r, lo)),
                            "sample",
                        )
        return rows

    def inspect(self, t):
        require(self.head() == (self.n, self.n, 0) and self.n > self.cleared, "not committed")
        results = []
        for n in range(self.cleared + 1, self.n + 1):
            pos = 4096 + 16384 * (n - 1)
            require(struct.unpack_from("<Q", self.mem, pos)[0] == 2 * n, "stamp")
            length = struct.unpack_from("<Q", self.mem, pos + 168)[0]
            require(
                length <= 133 and length == struct.unpack_from("<Q", self.mem, 320 + 8 * n)[0],
                "length",
            )
            raw = self.mem[pos : pos + 192 + 80 * length]
            rows = self.verify(raw, n)
            require(
                struct.unpack_from("<Q", self.mem, pos)[0] == 2 * n
                and self.reports.get(n, raw) == raw,
                "torn/contradiction",
            )
            self.reports[n] = raw
            self.affected.update(r[1] for r in rows if r[0] in (5, 6))
            results.append(rows)
        require(self.head() == (self.n, self.n, 0), "superseded")
        if self.verified is None:
            self.verified = t
        return {"members": results, "digest": self.target().hex()}

    def request(self, t, verb, inject=False):
        if self.pending or self.critical or (verb != 1 and self.hold == 30):
            return None
        digest = bytes(32)
        token = 0
        apply_until = t + 30 * MS
        if verb == 2:
            if self.n != self.cleared or self.open or (self.guard and not self.proof):
                return None
        if verb == 3:
            if self.last_source is None or t >= self.last_source + 30 * MS:
                return None
            if not inject and (not self.observing or self.credit < self.window):
                return None
            apply_until = min(t + 10 * MS, self.last_source + 30 * MS)
        if verb == 4:
            if not self.current() or not self.consent or self.cool_until is None:
                return None
            if t >= self.cool_until:
                self.consent = None
                return None
            apply_until = min(apply_until, self.cool_until)
            self.inspect(t)
            token, digest = self.consent
            require(digest == self.target(), "consent")
            if inject:
                # Negative serializer control. Leave the last assessment out.
                digest = hashlib.sha256(
                    words([self.period])
                    + b"".join(self.reports[i] for i in range(self.cleared + 1, self.n))
                ).digest()
            self.consent = None
        self.tx += 1
        raw = (
            MAGIC
            + words(
                [
                    1,
                    3,
                    1,
                    224,
                    0,
                    self.inc,
                    self.rate,
                    self.tx,
                    self.b,
                    self.period,
                    self.n,
                    20 + self.tx,
                    t,
                    t,
                    apply_until,
                    verb,
                    self.reset,
                    self.attempt,
                    self.frame,
                    t + 30 * MS,
                    self.hold,
                    self.obs,
                    token,
                ]
            )
            + digest
        )
        self.pending = unpack(raw)
        return raw.hex()

    def receive(self, t, hexdata):
        raw = bytes.fromhex(hexdata)
        h = unpack(raw)
        kind = h[3]
        require(
            raw[:8] == MAGIC
            and h[1:3] == (1, 3)
            and h[4:11] == (len(raw), 0, self.inc, self.rate, self.rx + 1, self.b, self.period)
            and h[13] <= h[14] <= t < h[15],
            "envelope/time",
        )
        self.rx += 1
        if kind == 2:
            q = self.pending
            require(
                q
                and h[12:14] == q[12:14]
                and h[15] == q[20]
                and len(h) == 30
                and raw[208:] == hashlib.sha256(words(q)).digest(),
                "correlation",
            )
            verb, reason, prior, reset, attempt, floor, actual, held, hold, obs = h[16:26]
            require(
                (verb, prior, floor) == (q[16], self.reset, q[19])
                and reason in range(7)
                and (reason or h[14] < q[15])
                and held == int(verb != 3 or reason != 0),
                "effect",
            )
            advance = int(verb == 4 and not reason)
            require(
                (hold, obs, reset, attempt)
                == (
                    self.hold + int(verb == 1 and not reason),
                    self.obs + int(verb == 2 and not reason),
                    prior + advance,
                    self.attempt + advance + int(verb == 2 and self.retry and not reason),
                ),
                "revision",
            )
            if self.after:
                source, n = self.after
                require(
                    advance and h[14] < source and h[11] + 1 == n and actual + 256 == self.frame,
                    "order",
                )
                self.after = None
            else:
                require(
                    h[11] == self.n and actual == (floor if verb == 3 else self.frame), "frontier"
                )
            if advance:
                require(
                    q[11] == h[11]
                    and actual >= floor
                    and (
                        self.n == h[11] + 1
                        or (self.cool_until is not None and h[14] < self.cool_until)
                    ),
                    "reset",
                )
                self.cleared = h[11]
                self.guard = t + self.guard_ns
                self.proof = self.consent = None
                self.affected = {
                    r[1]
                    for i in range(self.cleared + 1, self.n + 1)
                    if i in self.reports
                    for r in self.verify(self.reports[i], i)
                    if r[0] in (5, 6)
                }
                self.cool_until = None
            self.reset, self.attempt, self.hold, self.obs = reset, attempt, hold, obs
            self.retry = verb == 3 and reason in (2, 3)
            self.open = not held
            self.observing = verb == 2 and not reason
            if self.open:
                require(
                    self.n == self.cleared
                    and self.credit >= self.window
                    and t < self.last_source + 30 * MS,
                    "opening",
                )
                self.frame += 256
                self.off_since = None
            self.credit = 0
            self.baseline = False
            self.last_source = None
            self.pending = None
            self.done[h[12]] = hexdata
            return {
                "op": h[12],
                "reason": reason,
                "reset": reset,
                "attempt": attempt,
                "held": held,
                "floor": floor,
                "actual": actual,
                "outstanding": self.n - self.cleared,
            }
        require(
            h[11] == self.n
            and h[12] == 0
            and h[15] == h[13] + 30 * MS
            and h[16:18] == (self.reset, self.attempt),
            "status epoch",
        )
        if kind == 3:
            start, end, mode, flags, mask, obs = h[18:]
            require(
                (start, end, flags, mask, obs)
                == (self.frame, self.frame + 256, 0, 0xFFFFFF, self.obs),
                "coverage",
            )
            if self.observing:
                require(
                    mode == 1
                    and (
                        self.last_source is None
                        or self.last_source < h[13]
                        and t < self.last_source + 30 * MS
                    ),
                    "progress",
                )
                if self.baseline:
                    self.credit += 256
                self.baseline = True
                self.last_source = h[13]
            else:
                require(
                    mode in (2, 3) and not self.open and (mode != 3 or self.off_since is not None),
                    "hold",
                )
                self.cool_until = None
            self.frame = end
            return {"end": end, "credit": self.credit}
        require(
            kind == 6
            and h[18] == self.frame
            and len(h) == 21 + 3 * h[20]
            and self.off_since is not None,
            "power",
        )
        powers = {
            h[j]: struct.unpack("<dd", raw[j * 8 + 8 : j * 8 + 24]) for j in range(21, len(h), 3)
        }
        limits = {
            (s, 0 if k == "short_power" else 1): 10
            ** ({"s": -20, "l": -25, "m": -10, "n": -20}[p] / 10)
            for k, s, p, *_ in catalog(self.rate, self.b)
            if k.endswith("_power")
        }
        require(
            len(powers) == h[20]
            and set(powers) == {s for s, _ in limits}
            and all(math.isfinite(v) and v >= 0 for pair in powers.values() for v in pair),
            "estimates",
        )
        eligible = h[19] == 1 and all(
            powers[s][j] < 0.60 * limit for (s, j), limit in limits.items() if s in self.affected
        )
        self.cool_until = h[15] if eligible else None
        return eligible

    def feed(self, event, t, **data):
        if self.pending and t >= self.pending[20] and event != "snapshot":
            raise ValueError("unsettled")
        if event == "command":
            return self.request(t, **data)
        if event == "packet":
            return self.receive(t, data["raw"])
        if event == "trip":
            return self.trip(t)
        if event == "ready":
            return self.inspect(t)
        if event == "off":
            if self.off_since is None:
                self.off_since = t
        elif event == "manual":
            token = data["token"]
            if token in self.used:
                return False
            self.used.add(token)
            if not self.current() or self.consent:
                return False
            if not max(self.verified, self.off_since) < data["release"] <= t:
                return False
            self.inspect(t)
            self.consent = (token, self.target())
            return True
        elif event == "incomplete":
            self.open = self.observing = False
            self.consent = None
            self.incomplete = data["identity"]
            self.critical = True
        elif event == "replace":
            if data["identity"] != self.incomplete or data["token"] in self.used:
                return False
            self.used.add(data["token"])
            if not all(
                data[k]
                for k in ("excluded", "settled", "history", "disposal", "manual", "inhibited")
            ):
                return False
            self.incomplete = None
            return {
                "rebuild_held": self.inc + 1,
                "guard_end": t + self.guard_ns,
                "known": data["identity"],
            }
        elif event == "rebuild":
            require(self.inc > 1 and data["guard"] == t + self.guard_ns, "replacement")
            self.guard = data["guard"]
        elif event == "proof":
            if not self.guard or t < self.guard or self.n != self.cleared or self.critical:
                return False
            self.proof = t
            return True
        elif event == "duplicate":
            return self.done.get(data["op"]) == data["raw"]
        elif event in ("gap", "replacement", "ordinary-mute", "lost-inhibition", "missing-update"):
            raise ValueError(event)
        elif event == "snapshot":
            return dict(
                reset=self.reset,
                attempt=self.attempt,
                frame=self.frame,
                credit=self.credit,
                latched=list(range(self.cleared + 1, self.n + 1)),
                consent=bool(self.consent),
                critical=self.critical,
                unsettled=self.pending and self.pending[12],
                open=self.open,
                guard=self.guard,
                proof=self.proof,
                hardware=False,
            )
        elif event == "unmute-intent":
            return {"remembered": True, "muted": self.off_since is not None}
        elif event != "tick":
            raise ValueError("unknown")


if __name__ == "__main__":
    fd = int(sys.argv[1])
    for line in sys.stdin:
        q = json.loads(line)
        try:
            if q["event"] == "setup":
                owner = Owner(fd, **q["setup"])
                owner.guard_ns = q["guard"]
                answer = {"window": owner.window, "read_only": True}
            else:
                answer = owner.feed(**q)
        except ValueError as exc:
            if q["event"] != "setup":
                owner.critical = True
                owner.open = False
                owner.consent = None
            answer = {"denied": str(exc)}
        print(json.dumps(answer), flush=True)
