"""Private event driver. Only stimuli, peer bytes and modeled clocks enter the actors."""

import json
import lzma
import math
import resource
import struct
import subprocess
import sys
import time
from pathlib import Path
from dsp import DSP, INPUT, MS

HERE = Path(__file__).parent
CFG = json.loads((HERE / "inputs.json").read_bytes())
PEER = Path("CamillaWatchdog/evidence/phase-1-w-protocol-2026-12-17")
W = json.loads((PEER / "inputs.json").read_bytes())
T = CFG["origin"]
RESULTS = Path("capture")
RESULTS.mkdir(exist_ok=True)
raw = lzma.open(RESULTS / "wire.ndjson.xz", "wt", preset=1)
rows = (RESULTS / "events.ndjson").open("w")
cost = (RESULTS / "cost.ndjson").open("w")


def emit(out, data):
    print(json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False), file=out)


class Trial:
    def __init__(self, rate, case, variant, b=2, inc=1, normal=False, alter=None):
        self.rate = rate
        self.trial = dict(rate=rate, case=case, variant=variant, binding=[b, inc, 2, 3])
        self.observer_attempt = INPUT["stream"]["attempt"]
        self.d = DSP(rate, b, inc, normal)
        self.w = subprocess.Popen(
            [sys.executable, "-B", PEER / "endpoint.py", str(self.d.reader)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            pass_fds=(self.d.reader,),
        )
        self.now = T
        self.index = 0
        self.durations = []
        setup = dict(rate=rate, binding=b, inc=inc, plan=self.d.plan)
        if alter:
            alter(setup)
        self.setup = self.call("setup", T, setup=setup, guard=CFG["guard_ns"])
        self.event("binding", self.setup, role="W")
        self.base = None

    @property
    def key(self):
        return dict(
            self.trial, producer_attempt=self.d.attempt, observer_attempt=self.observer_attempt
        )

    def pcm(self, data):
        emit(raw, dict(self.key, pcm=data.hex()))

    def event(
        self,
        event,
        disposition,
        role="D",
        source=None,
        end=None,
        frames=None,
        kind="observed",
        interval=None,
        **extra,
    ):
        emit(
            rows,
            dict(
                self.key,
                event=event,
                role=role,
                source_ns=source,
                observed_ns=interval or [self.now, self.now],
                original_end_ns=end,
                frames=frames,
                disposition=disposition,
                evidence=kind,
                **extra,
            ),
        )

    def call(self, event, t, **data):
        assert t >= self.now, (self.key, event, self.now, t)
        self.now = t
        q = dict(event=event, t=t, **data)
        self.w.stdin.write(json.dumps(q).encode() + b"\n")
        self.w.stdin.flush()
        out = json.loads(self.w.stdout.readline())
        if event == "packet" and isinstance(out, dict) and "attempt" in out:
            self.observer_attempt = out["attempt"]
        self.index += 1
        emit(raw, dict(self.key, seq=self.index, stimulus=q, reply=out))
        return out

    def local(self, event, t, **data):
        if event == "off":
            self.d.guarded = True
        answer = self.call(event, t, **data)
        self.event(event, answer, role="W", source=t, inputs=data)
        return answer

    def close(self):
        if "denied" not in self.setup:
            self.local("snapshot", self.now)
        self.w.stdin.close()
        assert self.w.wait(timeout=5) == 0
        self.d.close()
        if self.durations:
            emit(
                cost,
                dict(
                    self.key,
                    calls=len(self.durations),
                    max_ns=max(self.durations),
                    sum_ns=sum(self.durations),
                ),
            )

    def __enter__(self):
        return self

    def __exit__(self, typ, *_):
        if not typ:
            self.close()
        else:
            self.w.kill()
            self.d.stop()

    def command(self, v, t, inject=False):
        request = self.call("command", t, verb=v, inject=inject)
        raw_request = bytes.fromhex(request) if isinstance(request, str) else None
        self.event(
            "request",
            v if isinstance(request, str) else request,
            role="W",
            source=t,
            verb=v,
            end=t + 30 * MS,
            application_end_ns=struct.unpack_from("<Q", raw_request, 120)[0]
            if raw_request
            else None,
        )
        if raw_request:
            self.d.receive(raw_request, t)
        return request

    def packet(self, packet, t, event="result", quiet=False):
        reply = self.call("packet", t, raw=packet.hex())
        if not quiet:
            source, commit, end = struct.unpack_from("<3Q", packet, 104)
            self.event(event, reply, role="W", source=source, end=end, commit_ns=commit)
        return reply

    def simple(self, v, t):
        self.command(v, t)
        reply, _ = self.d.apply(t + MS)
        self.packet(reply, t + 2 * MS)

    def start(self):
        self.simple(1, T)
        self.simple(2, T + 3 * MS)
        self.base = T + 6 * MS

    def window(self, count, trace=False, old=None):
        first = self.d.end
        peak = 0
        for i in range(count):
            t = self.base + (i * 256 * 10**9) // self.rate
            end = self.base + ((i + 1) * 256 * 10**9) // self.rate
            q = {"held": True, "qualification": trace}
            if old and i == 1:
                q["put"] = old
            row = self.d.block(t, **q)
            if trace:
                peak = max(peak, row["peak4"])
            response = self.packet(self.d.progress(t, row, 1), end, quiet=True)
            if "denied" in response:
                raise RuntimeError(response)
            if i in (0, 30, 345, 374, count - 1):
                self.event(
                    "window",
                    response,
                    role="W",
                    source=t,
                    end=t + 30 * MS,
                    frames=[first + 256 * i, first + 256 * (i + 1)],
                    detector=row["state"],
                )
            if i in (345, 374) and i < count - 1 and self.d.binding == 2:
                self.command(3, end)
        if trace:
            self.event("qualification-marker", peak, frames=[first, self.d.end])
        return end

    def trip(self, source, received=None):
        n = self.d.trip
        reply = self.call("trip", received or source + 500000)
        pos = 4096 + 16384 * (n - 1)
        self.event(
            "trip",
            reply,
            role="W",
            source=source,
            end=source + 20 * MS,
            frames=[self.d.end - 256, self.d.end],
            stamp=self.d.page[pos : pos + 168].hex(),
            generation=n,
        )
        return reply

    def ready(self, t, wake="ready"):
        result = self.call("ready", t)
        self.event(wake, result, role="W", source=t)
        if "denied" not in result:
            emit(raw, dict(self.key, seq=self.index, retained=self.d.reports().hex()))
        return result

    def decisive(self, samples, delay=False, drop=False):
        u = self.now
        self.command(3, u)
        source = u + 5 * MS
        begin = time.monotonic_ns()
        packet, row = self.d.apply(source, dict(samples, defer=delay))
        self.durations.append(time.monotonic_ns() - begin)
        self.event(
            "assessment",
            {k: v for k, v in row.items() if k != "pcm"},
            source=source,
            frames=[self.d.end - 256, self.d.end],
            interval=[source, source + 300000],
        )
        if self.d.trip > self.d.cleared:
            self.trip(source)
        if not drop:
            self.packet(packet, u + 6 * MS)
        else:
            emit(raw, dict(self.key, lost=packet.hex()))
            self.local("tick", u + 30 * MS)
        return u, row

    def fault(self, source, **data):
        before = self.d.trip
        begin = time.monotonic_ns()
        row = self.d.block(source, held=True, **data)
        self.durations.append(time.monotonic_ns() - begin)
        self.event(
            "assessment",
            {k: v for k, v in row.items() if k != "pcm"},
            source=source,
            frames=[self.d.end - 256, self.d.end],
            interval=[source, source + 300000],
        )
        if self.d.trip > before:
            self.trip(source)
            self.ready(source + 600000)
        else:
            self.packet(
                self.d.progress(source, row, 3 if data.get("masked") else 2),
                source + 500000,
                "held",
            )
        return row

    def consent(self, t, token=101, release=None):
        return self.local("manual", t, release=release or t, token=token)

    def cool(self, start, end):
        row = self.d.cool(start, end)
        self.event("cool", row, source=start, interval=[start, end], kind="observed")
        self.packet(self.d.status(end), end, "eligible")

    def commit(self, t, advance=MS, delivery=None, duplicate=True, candidate=None):
        request = self.d.last
        reply, row = self.d.apply(t + advance, candidate)
        self.event(
            "application",
            row,
            source=t + advance,
            interval=[t + advance, t + advance],
            local_state=self.d.state["state"],
            open=self.d.open,
            candidate_pcm=self.d.candidate is not None,
        )
        self.packet(reply, delivery or t + advance + MS)
        if duplicate:
            copy = self.d.receive(request, self.now)
            self.local("duplicate", self.now, op=self.d.rx + 20, raw=copy.hex())

    def recovery(self, trace=False, old=None):
        guard = self.now + CFG["guard_ns"]
        self.local("proof", guard - 1)
        self.command(2, guard - 1)
        self.local("proof", guard)
        self.simple(2, guard + MS)
        self.base = guard + 4 * MS
        self.window(self.d.plan["required"] // 256 + 1, trace, old)
        _, row = self.decisive({"put": [[0, 37, 0.01]], "pcm": True})
        return row


def seven(rate, variant):
    with Trial(rate, "seven", variant) as x:
        x.start()
        x.window(376)
        u, _ = x.decisive(INPUT["mixed_samples"], delay=True)
        x.consent(u + 6050000, 99)
        x.d.step("publish")
        x.ready(u + 6100000, "lost-wake-inspection")
        if variant == "held":
            (RESULTS / f"{rate}.page").write_bytes(x.d.page[:])
        x.ready(u + 6150000, "duplicate-ready")
        off = u + CFG["off_start_ns"]
        x.local("off", off)
        x.consent(off + 100000, 100, release=u + 6050000)
        x.consent(off + 150000, 102, release=u + 7 * MS)
        x.consent(off + 200000)
        x.local("unmute-intent", off + 300000)
        x.cool(off, off + 5 * MS)
        x.command(4, x.now)
        for i in range(2):
            t = off + (5 + 6 * i) * MS
            x.fault(t + 6 * MS, off=[t, t + 6 * MS], masked=True, protective=True)
        x.cool(off + 17 * MS, off + 100 * MS)
        if variant != "held":
            t = x.now + (30 if variant == "expired-power" else 29) * MS
            if variant == "power-in-transit":
                # Reading the same estimate later must not move its original end.
                x.packet(x.d.status(x.now + MS), x.now + MS, "eligible")
            if x.command(4, t):
                x.commit(t)
            return
        t = x.now + MS
        x.command(4, t)
        x.fault(t + 6 * MS, off=[off + 100 * MS, t + 6 * MS], masked=True, protective=True)
        x.packet(x.d.status(x.now), x.now, "eligible")
        x.commit(t, 7 * MS)
        x.consent(x.now, 101)
        x.recovery()
        x.event("next", x.d.block(x.now + 5 * MS, put=[[0, 37, 0.01]]))


def mixed(rate):
    for variant in ("held", "expired-power", "power-in-transit"):
        seven(rate, variant)

    with Trial(rate, "seven", "after-exit") as x:
        x.start()
        x.window(376)
        u, _ = x.decisive(INPUT["mixed_samples"])
        x.d.stop()
        x.ready(u + 7 * MS, "post-exit")
        x.local("replacement", x.now)
        x.consent(x.now)

    for variant in ["early", "lost-result", "expired-open"]:
        with Trial(rate, "qualification", variant) as x:
            x.start()
            if variant == "expired-open":
                x.window(376)
                last = x.base + 375 * 256 * 10**9 // rate
                x.command(3, last + 29 * MS)
                x.commit(x.now, candidate={"put": [[0, 37, 0.01]], "pcm": True})
            elif variant == "lost-result":
                x.window(376)
                x.decisive({}, drop=True)
                x.command(3, x.now)
            else:
                x.window(346)
                x.command(3, x.now, inject=True)
                x.commit(x.now, duplicate=False)
                x.simple(2, x.now + 501 * MS)
                x.base = x.now + MS
                x.window(376)
                x.decisive({"put": [[0, 17, 0.01]]})


def race(rate):
    for variant in [
        "before",
        "trip-first",
        "result-first",
        "shifted",
        "unknown-order",
        "timeout",
        "subset",
        "gap",
        "replacement",
        "ordinary-mute",
        "lost-inhibition",
    ]:
        with Trial(rate, "reset-order", variant, 1) as x:
            x.start()
            x.window(math.ceil(2 * rate / 256) + 1)
            u, _ = x.decisive({"put": [[0, 17, -1.0]]})
            x.ready(u + 6100000)
            x.local("off", u + 6150000)
            x.consent(u + 6200000)
            x.packet(x.d.status(u + 6300000), u + 6300000, "eligible")
            t = u + 7 * MS
            x.command(4, t, inject=variant == "subset")
            if variant in ("gap", "replacement", "ordinary-mute", "lost-inhibition"):
                x.local(variant, t + 100000)
                x.d.broken = True
                x.d.step("gap")
                x.commit(t)
                continue
            if variant == "before":
                x.fault(u + 7300000, put=[[1, 9, 1.0]])
                x.commit(t)
            elif variant == "subset":
                x.commit(t)
            else:
                reply, row = x.d.apply(u + 8 * MS)
                x.event("application", row, source=u + 8 * MS, interval=[u + 8 * MS] * 2)
                if variant == "result-first":
                    x.packet(reply, u + 8500000)
                source = u + ({"unknown-order": 8, "shifted": 10}.get(variant, 9)) * MS
                x.event(
                    "retrip",
                    x.d.block(source, held=True, put=[[0, 9, 1.0]]),
                    source=source,
                    interval=[source, source + 300000],
                )
                x.trip(source, u + (12 if variant == "shifted" else 11) * MS)
                if variant == "timeout":
                    emit(raw, dict(x.key, lost=reply.hex()))
                    x.local("tick", t + 30 * MS)
                    continue
                if variant != "result-first":
                    x.packet(reply, u + 12 * MS)
                if variant == "unknown-order":
                    continue
                x.ready(u + 13 * MS)
                x.local("duplicate", x.now, op=24, raw=x.d.receive(x.d.last, x.now).hex())
            x.command(4, x.now)
            x.consent(x.now + 1, 102)

    with Trial(rate, "successive", "three", 5) as x:
        x.simple(1, T)
        for i, samples in enumerate(
            [{"put": [[0, 17, 1.0]]}, {"put": [[1, 17, -1.0]]}, {"fill": [[4, 0.45]]}]
        ):
            x.fault(T + (5 + 6 * i) * MS, **samples)
        x.local("off", T + 20 * MS)
        x.consent(T + 21 * MS)
        x.cool(T + 20 * MS, T + 120 * MS)
        x.command(4, x.now)
        x.commit(x.now)


def occurrences(rate):
    gain = 1 - math.exp(-1 / (rate * 0.005))
    keep = (1 - gain) ** 256
    for v in ("one", "two", "persistent", "recurrence", "missing-update"):
        with Trial(rate, "power", v, 3, normal=True) as x:
            x.simple(1, T)
            t = T + 6 * MS
            if v in ("one", "two"):
                put = [[0, 0, math.sqrt(0.0103 / gain)]]
                if v == "two":
                    put.append([0, 105, math.sqrt(0.0103 * (1 - (1 - gain) ** 105) / gain)])
                x.fault(t, put=put)
                continue
            x.fault(t, fill=[[0, math.sqrt(0.011 / (1 - keep))]])
            x.local("off", t + MS)
            x.consent(t + 2 * MS)
            x.fault(t + 6 * MS, fill=[[0, math.sqrt((0.0105 - 0.011 * keep) / (1 - keep))]])
            if v == "missing-update":
                x.local(v, t + 7 * MS)
                continue
            pulse = math.sqrt((0.0103 - 0.0105 * (1 - gain) ** 52) / gain)
            x.fault(t + 12 * MS, put=[[0, 51, pulse]] if v == "recurrence" else [])
            x.packet(x.d.status(x.now), x.now, "eligible")
            if x.command(4, x.now):
                x.commit(x.now)
    for sign in (-1, 1):
        with Trial(rate, "dc", str(sign), 4, normal=True) as x:
            x.simple(1, T)
            for i in range(128):
                x.fault(T + (5 + 6 * i) * MS, fill=[[4, sign * 0.25]])
    with Trial(rate, "excursion", "domain-prefix", 2) as x:
        x.simple(1, T)
        x.fault(T + 6 * MS, fill=[[4, 0.45]])
        x.fault(T + 12 * MS, fill=[[4, -0.5]], put=[[4, 0, 0.6]])
    with Trial(rate, "peak", "cross-block", 1) as x:
        x.simple(1, T)
        x.fault(T + 6 * MS, put=[[0, 255, 1.0]])
        x.local("off", T + 7 * MS)
        x.consent(T + 8 * MS)
        x.fault(T + 12 * MS, put=[[0, 0, 1.0], [0, 2, 1.0]])
    with Trial(rate, "peak", "three", 1) as x:
        x.simple(1, T)
        x.fault(T + 6 * MS, put=[[0, j, 1.0] for j in (17, 20, 23)])
        for i in range(2, 6):
            source = T + 6 * i * MS
            x.d.block(source, held=True, put=[[0, 17, -1.0]])
            x.trip(source)
            if i < 5:
                x.ready(source + 600000)
        x.event(
            "capacity",
            dict(
                head=struct.unpack_from("<Q", x.d.page, 128)[0],
                loss=struct.unpack_from("<Q", x.d.page, 256)[0],
                first=x.d.page[4096 : 4096 + 272].hex(),
            ),
        )
        x.consent(x.now)
    for lane, offset, sample in W["probes"]:
        with Trial(rate, "signed", f"{lane}-{sample}", 1) as x:
            x.start()
            x.window(math.ceil(2 * rate / 256) + 1)
            u, row = x.decisive(
                {"put": [[j, *W["mark_each_lane"]] for j in range(24)] + [[lane, offset, sample]]}
            )
            if "incident" in row:
                x.ready(u + 6100000)


def admission(rate):
    for v, alter in [
        ("threaded", lambda s: s.update(backend="threaded")),
        ("undersized", lambda s: s.update(capacity=4096)),
        ("window", lambda s: s["plan"].update(required=88320)),
        ("definition", lambda s: s["plan"]["targets"].pop()),
        ("site", lambda s: s["plan"]["targets"][0].__setitem__(1, "tw_l")),
    ]:
        with Trial(rate, "admission", v, alter=alter):
            pass


if __name__ == "__main__":
    for r in CFG["rates"]:
        mixed(r)
        race(r)
        occurrences(r)
        admission(r)
        import admission as sink

        sink.exercise(Trial, r, CFG)
        sink.hidden(Trial, r, CFG["backend"])
    raw.close()
    rows.close()
    for label, who in (("driver", resource.RUSAGE_SELF), ("children", resource.RUSAGE_CHILDREN)):
        use = resource.getrusage(who)
        emit(
            cost,
            dict(
                role=label,
                user_s=use.ru_utime,
                system_s=use.ru_stime,
                voluntary_switches=use.ru_nvcsw,
                involuntary_switches=use.ru_nivcsw,
            ),
        )
    cost.close()
