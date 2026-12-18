"""DSP side in the disposable export. No Watchdog imports."""

import fcntl
import hashlib
import json
import mmap
import os
import struct
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.append("dsp/openspec/changes/rebuild-protection-integration/phase-1-incidents")
from engine import excursion
from codec import pack, require, MS

MAGIC = int.from_bytes(b"B3TRIAL1", "little")
SIZE = 69632
INPUT = json.loads(Path(sys.path[-1], "inputs.json").read_bytes())


def plan_for(rate, binding):
    mixed = INPUT["mixed"]
    return {
        1: None,
        2: mixed | {"x": dict(mixed["x"], model=excursion(rate))},
        3: INPUT["power"],
        4: INPUT["dc"],
        5: {
            "peak": dict(mixed["peak"], targets=["tw_l", "tw_r"]),
            "s": mixed["s"],
            "l": mixed["l"],
        },
    }[binding]


@dataclass(frozen=True)
class Block:
    pcm: bytes
    epoch: tuple
    assessed: int
    source: int
    until: int
    start: int | None = None  # Output position is assigned only by the sink.


class DSP:
    def __init__(self, rate, binding, incarnation=1, normal=False):
        self.rate, self.binding, self.inc = rate, binding, incarnation
        fd = os.memfd_create("B3", os.MFD_ALLOW_SEALING | os.MFD_CLOEXEC)
        os.ftruncate(fd, SIZE)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_GROW)
        self.child = subprocess.Popen(
            ["target/debug/probe"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, pass_fds=(fd,)
        )
        self.plan = self.step(
            "setup",
            rate=rate,
            fd=fd,
            incarnation=incarnation,
            binding=binding,
            policies=plan_for(rate, binding),
            normal=normal,
        )
        require(self.plan["reserve"] <= 133, "capacity")
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, fcntl.F_SEAL_FUTURE_WRITE | fcntl.F_SEAL_SEAL)
        self.reader = os.open(f"/proc/self/fd/{fd}", os.O_RDONLY)
        os.close(fd)
        self.page = mmap.mmap(self.reader, SIZE, access=mmap.ACCESS_READ)
        self.reset, self.attempt, self.hold, self.obs = 4, 8, 30, 40
        self.end = self.trip = self.tx = self.rx = 0
        self.pending = self.last = self.result = None
        self.candidate = None
        self.guarded = False
        self.retry = False
        self.saved = None
        self.observing = self.broken = False
        self.open_floor = self.processing_until = self.power_source = None
        self.state = self.step("bind")
        self.period = 1

    @property
    def open(self):
        return self.open_floor is not None

    def epoch(self):
        return self.inc, self.binding, self.rate, 2, 3, self.reset, self.attempt, 10, "standard"

    def step(self, op="block", **kw):
        self.child.stdin.write(json.dumps(dict(op=op, **kw)).encode() + b"\n")
        self.child.stdin.flush()
        return json.loads(self.child.stdout.readline())

    def stop(self):
        if self.child.poll() is None:
            self.child.stdin.close()
            assert self.child.wait(timeout=5) == 0

    def close(self):
        self.stop()
        self.page.close()
        os.close(self.reader)

    def packet(self, kind, op, t, made, end, *body, tail=b""):
        self.tx += 1
        return (
            pack(
                MAGIC,
                1,
                3,
                kind,
                128 + 8 * len(body) + len(tail),
                0,
                self.inc,
                self.rate,
                self.tx,
                self.binding,
                self.period,
                self.trip,
                op,
                t,
                made,
                end,
                *body,
            )
            + tail
        )

    def receive(self, raw, now):
        if raw == self.last:
            return self.result
        require(len(raw) == 224, "extent")
        h = struct.unpack_from("<24Q", raw)
        v, r, a, floor, resolve, hold, obs, consent = h[16:]
        sent = h[13]
        require(
            h[:11]
            == (MAGIC, 1, 3, 1, 224, 0, self.inc, self.rate, self.rx + 1, self.binding, self.period)
            and h[12] == 21 + self.rx
            and h[14] == sent
            and sent <= now < h[15]
            and h[15] <= sent + (10 if v == 3 else 30) * MS
            and (v in (3, 4) or h[15] == resolve)
            and resolve == sent + 30 * MS,
            "binding/time",
        )
        require(
            not self.pending
            and 1 <= v <= 4
            and (r, a, hold, obs) == (self.reset, self.attempt, self.hold, self.obs)
            and (floor == self.end or v == 4 and floor < self.end)
            and (v == 4 or h[11] == self.trip and consent == 0 and not any(raw[192:])),
            "epoch",
        )
        # Pin the local evidence at submission. Later progress cannot extend this command.
        self.apply_until = h[15]
        if v == 3:
            self.apply_until = min(self.apply_until, self.processing_until or 0)
        if v == 4:
            power_end = self.power_source + 30 * MS if self.power_source is not None else 0
            self.apply_until = min(self.apply_until, power_end)
        self.pending = h
        self.rx += 1
        self.last = raw
        self.result = None

    def reports(self):
        head, restriction, loss = (
            struct.unpack_from("<Q", self.page, x)[0] for x in (128, 192, 256)
        )
        require(head == restriction == self.trip and 0 < head <= 4 and not loss, "unverified head")
        records = []
        for n in range(self.cleared + 1, head + 1):
            start = 4096 + 16384 * (n - 1)
            stamp = struct.unpack_from("<Q", self.page, start)[0]
            count, complete = struct.unpack_from("<QQ", self.page, start + 168)
            require(stamp == 2 * n and 0 < count <= 133 and complete == 1, "report")
            records.append(self.page[start : start + 192 + 80 * count])
        return b"".join(records)

    cleared = 0

    def apply(self, now, candidate=None):
        h = self.pending
        verb, r, a, floor, resolve, _, _, consent = h[16:]
        actual = self.end
        reason = 0
        row = None
        if now >= self.apply_until:
            reason = 3
        elif verb == 1:
            self.open_floor = None
            self.observing = False
            self.hold += 1
        elif verb == 2:
            if self.open or self.state.get("incident") or self.broken:
                reason = 2
            else:
                self.attempt += int(self.retry)
                self.retry = False
                self.obs += 1
                self.state = self.step("observe")
                self.step("bind")
                self.processing_until = None
                self.observing = True
        elif verb == 3:
            if not self.observing or not self.state["state"]["ready"] or self.broken:
                reason = 2
            else:
                row = self.block(now, held=False, **candidate)
                if row["output"] != "Candidate" or not row["state"]["ready"]:
                    reason = 1
        else:
            if self.trip != h[11] or self.broken or self.open or not consent or not self.guarded:
                reason = 5
            elif hashlib.sha256(pack(self.period) + self.reports()).digest() != self.last[192:]:
                reason = 4
            elif not self.state["state"]["eligible"] or not self.saved:
                reason = 6
            else:
                row = self.step("reset")
                if not row["applied"]:
                    reason = 5
                else:
                    self.guarded = False
                    self.cleared = self.trip
                    self.reset += 1
                    self.attempt += 1
                    self.saved = None
                    self.state = row
                    self.observing = False
        if verb == 3:
            self.observing = False
            self.open_floor = None if reason else actual
            if self.open:
                self.step("normal")
            elif reason in (2, 3):
                self.retry = True
                self.state = self.step("observe")
        self.pending = None
        self.result = self.packet(
            2,
            h[12],
            h[13],
            now,
            resolve,
            verb,
            reason,
            r,
            self.reset,
            self.attempt,
            floor,
            actual,
            int(not self.open),
            self.hold,
            self.obs,
            tail=hashlib.sha256(self.last).digest(),
        )
        return self.result, row

    def block(self, source, **q):
        if q.get("protective"):
            require(self.guarded and q.get("masked") and q.get("off"), "protective evidence")
        if (
            (self.open or self.observing)
            and self.processing_until is not None
            and source >= self.processing_until
        ):
            self.open_floor = None
            self.observing = False
            q["held"] = True
        epoch = self.epoch()
        row = self.step(source=source, reset=self.reset, attempt=self.attempt, **q)
        self.processing_until = source + 30 * MS
        self.power_source = source
        self.candidate = None
        if row.get("pcm") and row["output"] == "Candidate" and not q.get("ignore"):
            self.candidate = Block(
                bytes.fromhex(row["pcm"]), epoch, self.end, source, self.processing_until
            )
        self.state = row
        self.end = row["state"]["end"]
        if inc := row.get("incident"):
            self.open_floor = None
            if inc["generation"] > self.trip:
                self.trip = inc["generation"]
                self.saved = self.step("save")["incident"]
        return row

    def progress(self, t, row, mode):
        s = row["state"]
        flags = int(s["veto"]) | (2 if row["output"] != "Silence" or row["output_mask"] else 0)
        return self.packet(
            3,
            0,
            t,
            t + 300000,
            t + 30 * MS,
            self.reset,
            self.attempt,
            self.end - 256,
            self.end,
            mode,
            flags,
            0xFFFFFF,
            self.obs,
        )

    def cool(self, start, end):
        self.state = self.step("cool", start=start, end=end)
        require(self.state["cool"] == "Ok(())", "interval")
        self.power_source = end
        return self.state

    def status(self, now):
        power = self.state.get("power", {})
        pairs = []
        for name, (short, long) in sorted(power.items()):
            pairs.extend(
                [
                    self.plan["speakers"].index(name),
                    *struct.unpack("<QQ", struct.pack("<dd", short, long)),
                ]
            )
        return self.packet(
            6,
            0,
            self.power_source,
            now,
            self.power_source + 30 * MS,
            self.reset,
            self.attempt,
            self.end,
            int(self.state["state"]["eligible"]),
            len(power),
            *pairs,
        )
