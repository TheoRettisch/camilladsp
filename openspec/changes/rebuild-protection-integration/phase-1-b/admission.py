"""One private S24_3_LE sink. No ALSA device calls."""

from dataclasses import replace
from hashlib import sha256
import math
import os
import signal

STRIDE = 24 * 3
MS = 1000000


class Sink:
    def __init__(self, x):
        self.x = x
        self.end = self.paid = 8192
        self.next_dsp = x.d.open_floor
        self.expected = self.pending = None
        self.frozen = None
        self.unknown = False
        self.consumed = 8192

    def stage(self, row, t):
        d = self.x.d
        block, d.candidate = d.candidate, None
        if not (
            self.frozen is None
            and d.open
            and block is not None
            and block.epoch == d.epoch()
            and block.source <= t < block.until
            and block.assessed == self.next_dsp
            and row
            and row.get("output") == "Candidate"
            and not row.get("incident")
            and "pcm" in row
            and row["state"]["end"] == d.end == block.assessed + 256
            and block.pcm == bytes.fromhex(row["pcm"])
            and len(block.pcm) == 256 * STRIDE
            and not self.expected
            and not self.pending
        ):
            self.stop()
            return None
        self.expected = replace(block, start=self.end)
        return self.expected

    def stop(self):
        self.frozen = self.end
        self.expected = self.pending = None

    def offer(self, block, t, count, backlog=0):
        d = self.x.d
        if (
            self.frozen is not None
            or not block
            or block != (self.pending or self.expected)
            or (
                not d.open
                or d.epoch() != block.epoch
                or self.unknown
                or block.start != self.paid
                or t < block.source
                or t >= block.until
                or self.consumed is None
                or backlog is None
                or self.end - self.consumed + backlog + (256 if not self.pending else 0)
                > 41 * d.rate // 1000
            )
        ):
            self.stop()
            self.x.event("denied", self.frozen, role="sink", interval=[t, t], source=t)
            return
        if self.expected:
            self.end += 256
            self.next_dsp += 256
            self.expected = None
        data = block.pcm
        if count is None:
            self.unknown = True
            self.stop()
        else:
            assert 0 < count <= len(data) // STRIDE
            self.paid += count
            self.pending = (
                replace(block, pcm=data[count * STRIDE :], start=self.paid)
                if self.paid < self.end
                else None
            )
        self.x.pcm(data)
        self.x.event(
            "offer",
            dict(
                sha256=sha256(data).hexdigest(),
                accepted=None if count is None else [block.start, self.paid],
                authorized=self.end,
                epoch=block.epoch,
                dsp_first=block.assessed,
                marker=data[37 * STRIDE : 37 * STRIDE + 3].hex(),
            ),
            role="sink",
            frames=[block.start, self.end],
            source=block.source,
            end=block.until,
            interval=[t, t],
            returned_frames=count,
            return_evidence="scripted",
        )

    def summary(self):
        self.x.event(
            "boundary",
            dict(
                frozen=self.frozen,
                authorized=self.end,
                paid=self.paid,
                unknown=self.unknown,
                ceiling=41 * self.x.rate // 1000,
            ),
            role="sink",
        )


def service(x):
    x.start()
    x.window(math.ceil(2 * x.rate / 256) + 1)
    _, row = x.decisive({"put": [[0, 37, 0.01]], "pcm": True})
    sink = Sink(x)
    sink.offer(sink.stage(row, x.now), x.now, 256)
    return sink


def refusal(x, v):
    sink = service(x)
    t = x.now + 6 * MS
    d = x.d
    q = dict(put=[[0, 37, 0.99 if v in ("missing", "peak") else 0.01]], pcm=True)
    if v == "stall":
        os.kill(d.child.pid, signal.SIGSTOP)
        _, status = os.waitpid(d.child.pid, os.WUNTRACED)
        assert os.WIFSTOPPED(status)
        try:
            sink.offer(sink.stage(None, t), t, None)
        finally:
            os.kill(d.child.pid, signal.SIGCONT)
    if v in ("missing", "inf", "max", "partial"):
        q["invalid"] = v
    row = d.block(t, **q)
    x.event("candidate", {k: a for k, a in row.items() if k != "pcm"}, source=t, interval=[t, t])
    stage_at = t
    if v == "lost-publication":
        # Drop the handoff entirely. Deliver the next intact block on time.
        stage_at += 6 * MS
        row = d.block(stage_at, **q)
    if v == "late-stage":
        stage_at += 30 * MS
    if v == "retired-before-stage":
        d.inc += 1
    if v in ("lost-publication", "late-stage", "retired-before-stage"):
        block = d.candidate
        x.event(
            "staging",
            dict(assessed=block.epoch, current=d.epoch(), output=row["output"], open=d.open),
            source=block.source,
            end=block.until,
            frames=[block.assessed, d.end],
            interval=[stage_at] * 2,
        )
    if v == "substituted":
        row["pcm"] = "ff" + row["pcm"][2:]
    b = sink.stage(row, stage_at)
    if v == "mutated":
        b = replace(b, pcm=b"\xff" + b.pcm[1:])
    if v == "wrong-range":
        b = replace(b, start=b.start + 1)
    if v == "stale":
        d.inc += 1
    if v == "gain":
        b = replace(b, epoch=b.epoch[:-2] + (11, "standard"))
    sink.offer(
        b,
        stage_at + (30 * MS if v == "expiry" else 0),
        256,
        {
            "unknown-depth": None,
            "excess": 41 * x.rate // 1000 - 511,
            "limit": 41 * x.rate // 1000 - 512,
        }.get(v, 0),
    )
    if v == "healthy":
        for i in range(1, 9):
            ts = t + i * 6 * MS
            sink.consumed = sink.paid - 256
            r = d.block(ts, **q)
            sink.offer(sink.stage(r, ts), ts, 256)
    else:
        later = d.block(t + 36 * MS, put=[[0, 37, 0.01]], pcm=True, held=sink.frozen is not None)
        sink.offer(sink.stage(later, t + 36 * MS), t + 36 * MS, 256)
    sink.summary()
    if v in ("missing", "inf", "max", "partial"):
        identity = [d.inc, d.binding, t, row["incident"]["primary"], "unknown-members"]
        x.local("incomplete", t + 100000, identity=identity)
        x.command(4, x.now)
        facts = dict(
            excluded=True, settled=True, history=True, disposal=True, manual=True, inhibited=True
        )
        for k, key in enumerate(facts):
            x.local("replace", x.now, identity=identity, token=k + 1, **(facts | {key: False}))
        approved = x.local("replace", x.now, identity=identity, token=101, **facts)
        x.local("replace", x.now, identity=identity, token=101, **facts)
        return approved, d.last
    x.local("gap" if sink.frozen is not None else "tick", t + 55 * MS)


def partial(x, v):
    sink = service(x)
    t = x.now + 6 * MS
    r = x.d.block(t, put=[[0, 37, 0.01]], pcm=True)
    b = sink.stage(r, t)
    sink.offer(b, t, 17 if v != "unknown" else None)
    suffix = sink.pending
    if v == "veto":
        trip = x.d.block(t + MS, put=[[0, 37, 0.99]], pcm=True)
        x.event("veto", trip, source=t + MS, interval=[t + MS] * 2)
    if v != "continuous":
        sink.stop()
        x.local("gap", t + MS)
    sink.offer(suffix, t + 2 * MS, 239)
    sink.summary()


def marker(x, v, cfg):
    # Old input, assessment and output coordinates are deliberately different.
    base = 1_000_000_000
    a, cut, ret = [base + cfg[k] for k in ("authorization", "cut", "return")]
    first, n = cfg["first"], cfg["count"]
    x.event(
        "backend",
        dict(
            debit=[first, first + n],
            discard=[first + n, first + cfg["offered"]],
            strictly_before=None,
            service_end=a + MS,
            shutdown=cut,
        ),
        role="writer",
        source=a,
        interval=[a, ret],
        end=cut,
        frames=[first, first + cfg["offered"]],
        kind="scripted",
    )
    x.simple(1, base)
    d = x.d
    for i in range(3):
        t = base + (5 + i * 6) * MS
        x.fault(t)
    x.fault(cut, put=[[0, 17, -1.0]])
    x.local("off", cut + MS)
    delay = (math.ceil(2 * x.rate / 256) + 2) * 256
    d.step("fir", delay=delay)
    queue = [[4, j, (j + 1) * 2**-16] for j in range(n)]
    length = {"queued": 0, "partial": 8, "cleared": 8}.get(v, n)
    if v in ("partial", "cleared"):
        # Replay the partial suffix later in the block, beyond the held input trace.
        for j, marker in enumerate(reversed(queue[length:])):
            marker[1] = 128 - j
    old = x.fault(cut + 6 * MS, put=queue[:length], trace=True)
    del queue[:length]
    x.event("input", dict(held=old["in4"], remaining=len(queue), delay=delay))
    if v == "unknown-owner":
        x.local("gap", x.now)
        x.consent(x.now)
        x.command(4, x.now)
        return
    if v != "retained":
        d.step("fir", delay=delay)
    if v == "cleared":
        queue.clear()
    x.event(
        "cleanup",
        dict(old_writer_excluded=True, queue=len(queue), rebuilt=v != "retained"),
        kind="scripted",
    )
    x.consent(x.now + MS)
    x.packet(d.status(x.now), x.now, "eligible")
    x.command(4, x.now)
    x.commit(x.now)
    row = x.recovery(True, queue)
    data = bytes.fromhex(row["pcm"])
    x.event(
        "first-block",
        dict(
            lane4=[
                int.from_bytes(data[i * STRIDE + 12 : i * STRIDE + 15], "little", signed=True)
                for i in range(17)
            ],
            marker=data[37 * STRIDE : 37 * STRIDE + 3].hex(),
        ),
        frames=[d.end - 256, d.end],
    )
    if v == "cleared":
        sink = Sink(x)
        sink.offer(sink.stage(row, x.now), x.now, 256)
        sink.summary()


def exercise(Trial, rate, cfg):
    for v, x0, invalid in [
        ("healthy", 0.01, None),
        ("peak", 0.99, None),
        ("ignored", 0.99, "missing"),
    ]:
        with Trial(rate, "converter", v, 1, normal=True) as x:
            row = x.d.block(x.now, put=[[0, 37, x0]], invalid=invalid, ignore=True)
            data = bytes.fromhex(row.pop("pcm"))
            x.pcm(data)
            x.event(
                "bypass", row, marker=data[37 * STRIDE : 37 * STRIDE + 3].hex(), length=len(data)
            )
    for v in [
        "healthy",
        "peak",
        *cfg["invalid"],
        "mutated",
        "substituted",
        "wrong-range",
        "stale",
        "retired-before-stage",
        "late-stage",
        "gain",
        "expiry",
        "stall",
        "lost-publication",
        "unknown-depth",
        "excess",
        "limit",
    ]:
        with Trial(rate, "admit", v, 1) as x:
            replacement = refusal(x, v)
        if replacement:
            decision, old = replacement
            with Trial(rate, "replacement", v, 1, inc=decision["rebuild_held"]) as y:
                try:
                    y.d.receive(old, decision["guard_end"])
                except ValueError as exc:
                    y.event("old-command", str(exc))
                y.local(
                    "rebuild", decision["guard_end"] - cfg["guard_ns"], guard=decision["guard_end"]
                )
                y.local("proof", decision["guard_end"])
                y.simple(1, y.now + MS)
                y.simple(2, y.now + MS)
                y.base = y.now + MS
                y.window(math.ceil(2 * rate / 256) + 1)
                y.decisive({"put": [[0, 37, 0.01]], "pcm": True})
    for v in cfg["partial"]:
        with Trial(rate, "partial", v, 1) as x:
            partial(x, v)
    for v in ["retained", "queued", "partial", "cleared", "unknown-owner"]:
        with Trial(rate, "marker", v, 1) as x:
            marker(x, v, cfg["backend"])


def hidden(Trial, rate, cfg):
    # Independent role clocks on the original schedule. Writer effects are scripts only.
    start = 1_000_000_000
    loss, attempt, notice, end = [start + cfg[k] for k in ("hidden", "attempt", "notice", "cut")]
    for v in ("healthy", "hidden", "known", "missed-notice"):
        with Trial(rate, "hidden-loss", v, 1, normal=True) as x:
            bad = v != "healthy"
            visible = loss if v == "known" else notice if v == "hidden" else None
            first = x.d.block(
                loss,
                put=[[0, 37, 0.99 if bad else 0.01]],
                invalid="missing" if bad else None,
                pcm=True,
            )
            x.event(
                "local-cut" if bad else "healthy",
                first["output"],
                source=loss,
                interval=[loss, loss],
                frames=[0, 256],
                end=end,
                signal="pcm" in first,
            )
            for t in (attempt, notice, end):
                submit = t < end and (visible is None or t < visible)
                x.event(
                    "attempt",
                    submit,
                    role="writer",
                    source=t,
                    end=end,
                    frames=[127, 128],
                    interval=[t, t],
                    kind="scripted",
                    notice=visible,
                    strict_failure=bad and submit,
                )
                if submit and t == attempt:
                    marker = x.d.block(t, put=[[4, 0, 2**-16]], trace=True, pcm=False)
                    x.event(
                        "marker",
                        marker["output_mask"],
                        source=t,
                        interval=[t, t],
                        frames=[256, 512],
                        old=marker["in4"][0],
                        forwarded=marker["out4"][0],
                    )
