"""Private launcher, read-only observer and scorer. Run from the DSP root."""

import array
import fcntl
import gzip
import json
import math
import os
import secrets
import signal
import socket
import struct
import subprocess
import time
from contextlib import contextmanager, nullcontext
from decimal import Decimal
from hashlib import sha256
from pathlib import Path

CENTRAL = Path(
    "../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1"
)
CONTRACT = CENTRAL / "implementation"
INPUT = json.loads((CONTRACT / "inputs.json").read_bytes())
PAGES = json.loads((CONTRACT / "pages.json").read_bytes())
VECTORS = json.loads((CONTRACT / "vectors.json").read_bytes())
CONTROLS = json.loads((CENTRAL / "independent-withdrawal/controls.json").read_bytes())
BASE = INPUT["origin_ns"]
OFF = INPUT["offsets_ns"]
EXE = Path("target/d-peer").resolve()
A, T = "DASSESS1", "DTRIP001"
MS = 1_000_000
DRIVER = Path("target/d-peer-driver.ndjson")


def record(**fields):
    with DRIVER.open("a") as out:
        print(compact(fields), file=out)


def compact(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False)


def pin(pid):
    proc = Path("/proc") / str(pid)
    return (
        pid,
        (proc / "stat").read_text().rsplit(")", 1)[1].split()[19],
        (proc / "exe").resolve(),
        (proc / "ns/time").stat().st_ino,
    )


def read(fd, magic, size):
    # Read at the rendezvous only. No credit for a torn or incomplete view.
    stamp = os.pread(fd, 8, 0)
    raw = os.pread(fd, size * 8, 0)
    assert stamp == raw[:8] == os.pread(fd, 8, 0)
    words = struct.unpack(f"<{size}Q", raw)
    assert words[0] and not words[0] % 2 and raw[8:16] == magic.encode()
    return words


class Peer:
    def __init__(self, hz, local, write, drop, samples):
        self.rate = hz
        self.row = INPUT["rates"][str(hz)]
        self.nonce = secrets.token_hex(16)
        self.sock, child = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        self.sock.settimeout(10)
        env = dict(os.environ, CARMILLA_TEST_FD=str(child.fileno()))
        env.pop("D_WRITE", None)
        env.pop("CARMILLA_TEST_DROP_RESUME_WAKE", None)
        if drop:
            env["CARMILLA_TEST_DROP_RESUME_WAKE"] = "1"
        if samples:
            env["D_INPUT"] = compact(samples)
        if write:
            env["D_WRITE"] = write
        mode = "exercise" if local else "endpoint"
        self.drop = drop
        self.proc = subprocess.Popen(
            [EXE, "--exact", f"protection::peer::{mode}", "--ignored", "--nocapture"],
            pass_fds=(child.fileno(),),
            env=env,
            stdout=subprocess.DEVNULL,
        )
        child.close()
        self.identity = pin(self.proc.pid)
        assert self.identity[2] == EXE and self.identity[3] == pin(os.getpid())[3]
        self.pidfd = os.pidfd_open(self.proc.pid)
        self.seq = 0
        self.at = BASE
        self.pages = {}
        self.edges = {}
        self.kept = []
        self.facts = dict(reset=4, attempt=1, generation=1, through=0)
        self.pipeline = 2

    def send(self, op, args=None, fds=(), at=None):
        if at is not None:
            assert self.at <= at
            self.at = at
        self.seq += 1
        if args and (args.get("inject") or args.get("event") or args.get("input")):
            record(
                nonce=self.nonce,
                seq=self.seq,
                at_ns=self.at,
                injection=args.get("inject"),
                event=args.get("event", args.get("op")),
                stimulus=args.get("input", args.get("data", {}).get("stimulus")),
            )
        data = compact(dict(v=1, seq=self.seq, now_ns=self.at, op=op, args=args or {})).encode()
        assert len(data) <= 4096
        ancillary = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", fds))] if fds else []
        assert self.sock.sendmsg([data], ancillary) == len(data)

    def recv(self, status="ok", count=0):
        data, ancillary, flags, _ = self.sock.recvmsg(4096, 256)
        assert not flags and data, (self.seq, self.proc.poll())
        reply = json.loads(data)
        assert (reply["v"], reply["seq"]) == (1, self.seq)
        if status:
            assert reply["status"] == status, (self.seq, status, reply)
        self.status = reply["status"]
        fds = array.array("i")
        for level, kind, payload in ancillary:
            assert (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS)
            fds.frombytes(payload)
        assert len(fds) == count
        return reply["facts"], list(fds)

    def call(self, op, args=None, fds=(), at=None, status="ok"):
        self.send(op, args, fds, at)
        return self.recv(status)[0]

    def start(self):
        self.send("init", dict(role="D", nonce=self.nonce, rate_hz=self.rate, **self.row))
        facts, files = self.recv(count=2)
        assert [p["magic"] for p in facts["pages"]] == [A, T]
        for p, fd in zip(facts["pages"], files):
            name = p["magic"]
            stat = os.fstat(fd)
            assert (str(stat.st_dev), str(stat.st_ino)) == (p["device"], p["inode"])
            assert stat.st_size == len(PAGES[name]["words"]) * 8
            assert fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE == os.O_RDONLY
            assert fcntl.fcntl(fd, fcntl.F_GET_SEALS) == 23
            self.pages[name] = fd
            edge = self.edges[name] = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
            self.call("notify", dict(magic=name, reader="W"), [edge])
        pid, start, exe, namespace = self.identity
        record(
            nonce=self.nonce,
            role="D",
            binding=self.row["binding"],
            pid=pid,
            launcher=os.getpid(),
            start_ticks=int(start),
            exe=str(exe),
            time_namespace=str(namespace),
            boot_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
            pages=facts["pages"],
            drop_resume_wake=self.drop,
        )
        assert self.page(T)[5:] == (0,) * 5
        assert self.call("ready")["state"] != 1

    def page(self, name):
        w = read(self.pages[name], name, len(PAGES[name]["words"]))
        assert w[2:5] == (int(self.row["binding"]), int(self.row["roles"]["D"]), 2)
        return w

    def job(self, start, stimulus, pause, at):
        return self.call(
            "step",
            dict(
                event="process",
                data=dict(start_frame=start, stimulus=stimulus, pause_after_reserve=pause),
            ),
            at=at,
        )

    def local(self, op, status="ok", at=None, fds=(), **kw):
        self.facts = self.call("local", dict(op=op, **kw), fds, at, status)
        return self.facts

    def control(self, op, status="ok", **kw):
        args = dict(
            owner="W",
            nonce=self.nonce,
            pipeline=self.pipeline,
            floor=self.facts["through"],
            until=self.at + 500 * MS,
            inhibited=True,
        )
        args.update({k: self.facts[k] for k in ("attempt", "generation", "reset")})
        return self.local(op, status, **(args | kw))

    def qualify(self):
        self.control("hold")
        self.control("observe")
        first = self.local("block", "denied")
        assert first["credit"] == 0 and not first["signal"] and first["held"]
        n = math.ceil(2 * self.rate / 256)
        out = self.local("quiet", blocks=n)
        assert out["required"] == out["credit"] == 256 * n and out["held"] and out["ready"]
        return out

    def open(self, stimulus="music"):
        self.qualify()
        self.control("open")
        v = self.local("block", input=stimulus)
        assert v["signal"] and not v["held"] and v["pcm"]["pending"]
        return v

    def retain(self):
        self.send("local", dict(op="retain"))
        return self.recv(count=10)[1]

    def custody(self):
        files = self.retain()
        self.kept.extend(files)
        assert len({os.fstat(fd).st_ino for fd in files}) == 10
        self.local("custody", fds=files[:8])

    def stopped(self):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            pid, code = os.waitpid(self.proc.pid, os.WNOHANG | os.WUNTRACED)
            if pid:
                assert os.WIFSTOPPED(code) and os.WSTOPSIG(code) == signal.SIGSTOP
                return
            time.sleep(0.001)
        raise TimeoutError("unreached interruption")

    def reap(self):
        self.proc.kill()
        assert self.proc.wait(timeout=3) == -signal.SIGKILL
        assert not Path(f"/proc/{self.proc.pid}").exists()


@contextmanager
def peer(hz, local=True, write=None, drop=False, samples=None, custody=True):
    p = Peer(hz, local, write, drop, samples)
    try:
        p.start()
        if local and custody:
            p.custody()
        yield p
        if p.proc.poll() is None:
            assert pin(p.proc.pid) == p.identity
            p.call("finish")
            assert p.proc.wait(timeout=3) == 0
    finally:
        if p.proc.poll() is None:
            p.proc.kill()
            p.proc.wait()
        p.sock.close()
        for fd in [p.pidfd, *p.edges.values(), *p.pages.values(), *p.kept]:
            os.close(fd)


class Run:
    def __init__(self, hz, family, case, variant, **extra):
        self.seq = 0
        self.base = dict(
            v=1,
            rate_hz=hz,
            case=case,
            variant=variant,
            actor="D",
            binding=INPUT["rates"][str(hz)]["binding"],
            uncertainty_ns=0,
            **extra,
        )
        self.family = family
        self.base["run"] = "-".join(
            map(
                str,
                [
                    "private-D",
                    family,
                    hz,
                    case,
                    variant,
                    extra.get("write_id", ""),
                    extra.get("disposal_variant", ""),
                ],
            )
        ).rstrip("-")

    def emit(self, event, at, facts, basis="observed", origin=None):
        self.seq += 1
        print(
            compact(
                dict(
                    **self.base,
                    family=self.family,
                    seq=self.seq,
                    event=event,
                    at_ns=at,
                    origin_ns=at if origin is None else origin,
                    basis=basis,
                    facts=facts,
                )
            ),
            flush=True,
        )


def observe(p, now, pcm):
    # No stimulus, fault label, next step or transport reply reaches this
    # read-only peer. All non-D prerequisites are supplied for this comparison.
    a, t = p.page(A), p.page(T)
    complete = a[6] == 1 and a[11] == a[5] and 0 < a[9] <= a[10] <= now < a[9] + 30 * MS
    due = now >= pcm + 10 * MS
    expired = now >= pcm + 13 * MS
    veto = bool(t[8]) or a[6] == 3 or expired or (due and not complete)
    return dict(
        safe_witness=complete and not veto,
        arm_retired=veto,
        reason=t[8] or None,
        original_cut_ns=t[6] or None,
        check_ns=pcm + 10 * MS,
        writer_end_ns=pcm + 13 * MS,
        guard_end_ns=a[9] + 30 * MS if complete else None,
    )


def discovery(hz):
    t = {k: BASE + v for k, v in OFF["discovery"].items()}
    vector = VECTORS[str(hz)]
    with peer(hz, False) as p:
        p.job(0, "quiet", False, t["last_pcm"])
        p.call(
            "step",
            dict(
                event="process",
                data=dict(start_frame=0, stimulus="quiet", pause_after_reserve=False),
            ),
            status="error",
        )
        assert p.proc.wait(timeout=3) == 0 and p.page(T)[8] == 2 and p.page(A)[6] == 3
        Run(hz, "DSP", "discovery", "stale-range").emit(
            "reject", p.at, dict(ticket=p.page(A)[5], state=p.page(A)[6], reason=p.page(T)[8])
        )
    for variant in ["direct", "lost", "later", "healthy", "unresolved", "exit"]:
        r = Run(hz, "DSP", "discovery", variant)
        drop = variant in ("lost", "later")
        with peer(hz, False, drop=drop) as p:
            quiet = p.job(0, "quiet", False, t["last_pcm"])
            assert quiet == dict(ticket=1, state=1, history_seq=1, through=256)
            assert p.page(A)[5:] == (1, 1, 0, 256, t["last_pcm"], t["last_pcm"], 1)
            assert os.eventfd_read(p.edges[A]) == 2
            before = observe(p, t["last_pcm"], t["last_pcm"])
            assert before["safe_witness"]
            busy = p.job(256, "quiet" if variant == "healthy" else "peak", True, t["reserve"])
            assert busy == dict(ticket=2, state=2, history_seq=0, through=256)
            # Vectors are independent snapshots. Our first ticket already
            # published both busy and complete, so this reservation has stamp 6.
            assert p.page(A)[0] == 6 and p.page(A)[1:] == tuple(map(int, vector[A]["words"][1:]))
            assert not any(p.page(T)[5:])
            r.emit("reserve", t["reserve"], busy)
            overlap = observe(p, t["reserve"], t["last_pcm"])
            assert not overlap["arm_retired"] and not overlap["safe_witness"]
            r.emit("overlap", t["reserve"], overlap, "derived")
            if variant == "exit":
                p.reap()
                assert p.page(A)[6] == 2 and not any(p.page(T)[5:])
                r.emit("interrupted", t["trip"], dict(reason=None, receipt=None), "unknown")
                continue
            if variant == "unresolved":
                assert p.call("service", at=t["check"]) == busy
                check = observe(p, t["check"], t["last_pcm"])
                assert check["arm_retired"] and check["reason"] is None
                r.emit("discovery", t["check"], check, "derived")
                continue
            done = p.call("step", dict(event="resume", data={}), at=t["trip"])
            w = p.page(A)
            assert w[5:] == (2, done["state"], 256, 512, t["reserve"], t["trip"], 2)
            assert done["through"] == 512 and done["state"] == (1 if variant == "healthy" else 3)
            if variant == "healthy":
                assert not any(p.page(T)[5:])
            else:
                assert os.pread(p.pages[T], 80, 0).hex() == vector[T]["hex"]
                if drop:
                    try:
                        os.eventfd_read(p.edges[T])
                    except BlockingIOError:
                        pass
                    else:
                        raise AssertionError("wake not suppressed")
                else:
                    assert os.eventfd_read(p.edges[T]) == 1
                if variant == "later":
                    p.job(512, "quiet", False, t["trip"] + MS)
                    assert os.pread(p.pages[T], 80, 0).hex() == vector[T]["hex"]
            r.emit(
                "completion",
                t["trip"],
                dict(**done, reason=p.page(T)[8] or None, frame=p.page(T)[9] or None, held=True),
            )
            service = {"lost": t["check"], "later": t["trip"] + MS}.get(variant, t["trip"])
            check = observe(p, service, t["last_pcm"])
            assert check["arm_retired"] == (variant != "healthy")
            r.emit("discovery", service, check, "derived", t["trip"])
            if variant == "healthy":
                assert observe(p, t["check"], t["last_pcm"])["safe_witness"]
                expiry = observe(p, t["expiry"], t["last_pcm"])
                assert expiry["arm_retired"] and expiry["writer_end_ns"] == t["expiry"]
                r.emit("expiry", t["expiry"], expiry, "derived", t["last_pcm"])


def snapshot(files, ticket):
    data = b""
    meta = None
    for i in range(4):
        fd = files[4 * (ticket % 2) + i]
        if not int.from_bytes(os.pread(fd, 8, 0), "little"):
            return None
        w = read(fd, "DHIST001", 512)
        if w[2:4] != (ticket, i):
            return None
        if meta is not None and meta != w[4:6]:
            return None
        meta = w[4:6]
        data += struct.pack("<506Q", *w[6:])
        if len(data) >= w[4]:
            body = json.loads(data[: w[4]])
            assert body["span"]["ticket"] == ticket
            return body


@contextmanager
def retained(p):
    files = p.retain()
    try:
        yield files
    finally:
        for fd in files:
            os.close(fd)


def cuts(hz):
    hidden = []
    for site, op, stimulus in [
        ("before", "block", "peak"),
        ("scan", "block", "quiet"),
        ("private", "block", "peak"),
        ("primary", "block", "pair"),
        ("publication", "block", "quiet"),
        ("publication", "block", "pair"),
        ("publication", "preview", "quiet"),
        ("publication", "cool", "quiet"),
        ("converted", "block", "music"),
        ("authorized", "block", "music"),
        ("dispatch", "offer", "music"),
    ]:
        r = Run(hz, "DSP", "interruption", f"{site}-{op}-{stimulus}")
        with peer(hz) as p:
            if site in ("converted", "authorized", "dispatch"):
                p.qualify()
                p.at = BASE + MS
                p.control("open")
                if site == "dispatch":
                    p.local("block", input=stimulus)
            else:
                p.control("hold")
                p.local("block", "denied")
            with retained(p) as files:
                prev = p.page(A)
                stamp = prev[5]
                prior = snapshot(files, stamp)
                assert prior["scope"]["nonce"] == p.nonce
                p.send(
                    "local",
                    dict(
                        op=op, inject=site, input=stimulus, start=BASE, end=BASE + 8 * MS, count=17
                    ),
                    at=BASE + 10 * MS,
                )
                p.stopped()
                w, t = p.page(A), p.page(T)
                if site == "before":
                    assert w == prev
                elif site in ("converted", "authorized", "dispatch"):
                    assert w[6] == 1 and w[11] == w[5] and snapshot(files, w[5])["signal"]
                else:
                    assert w[6] == 2 and w[10:] == (0, 0) and w[5] == stamp + 1
                    assert snapshot(files, w[5]) is None
                assert snapshot(files, stamp) == prior
                if site == "primary" or (site == "publication" and stimulus == "pair"):
                    assert t[6:] == (p.at, p.at, 1, 293)
                else:
                    assert not any(t[5:])
                r.emit(
                    "interruption",
                    p.at,
                    dict(
                        ticket=w[5],
                        state=w[6],
                        history_seq=w[11],
                        reason=t[8] or None,
                        prior_covered=True,
                        accepted_frames=None,
                    ),
                )
                if site in ("scan", "private"):
                    hidden.append((w, t))
                    signal.pidfd_send_signal(p.pidfd, signal.SIGCONT)
                    done, _ = p.recv("denied")
                    assert bool(done["members"]) == (site == "private")
                    assert done["pcm"]["conversions"] == 0
                    r.emit(
                        "resume",
                        BASE + 18 * MS + 50000,
                        dict(
                            arm_retired=True,
                            unnecessary_interruption=not done["members"],
                            reason_before_resume=None,
                            writer_end_ns=BASE + 21 * MS,
                            source_end_ns=BASE + 38 * MS,
                        ),
                        "derived",
                        BASE + 18 * MS,
                    )
                else:
                    p.reap()
                    assert w == p.page(A) and t == p.page(T)
                    assert snapshot(files, stamp) == prior
    assert hidden[0] == hidden[1]


def signal_cases(hz):
    with peer(hz, custody=False) as p:
        p.qualify()
        with retained(p) as files:
            p.local("custody", "denied", fds=files[1:9])
        p.control("open", "denied")
        v = p.local("block", "denied", input="music")
        assert v["held"] and not v["pcm"]["conversions"]
        Run(hz, "DSP", "opening", "foreign-custody").emit(
            "held", p.at, dict(held=True, conversions=0)
        )
    for fault in [
        "missing",
        "short",
        "nonfinite",
        "numeric",
        "peak",
        "marginal",
        "loss",
        "swap",
        "padding",
        "corrupt",
    ]:
        r = Run(hz, "DSP", "opening", fault)
        with peer(hz) as p:
            p.qualify()
            p.control("open")
            stim = {"missing": "peak", "peak": "pair", "marginal": "marginal"}.get(fault, "music")
            v = p.local("block", "denied", input=stim, inject=fault)
            m = {m[0] for m in v["members"]}
            assert v["held"] and v["pcm"]["authorized_end"] is None
            if fault != "corrupt":
                assert not v["pcm"]["conversions"]
            if fault in ("missing", "short", "nonfinite", "numeric"):
                assert not v["complete"]
                assert {
                    "missing": {"peak", "coverage"},
                    "short": {"coverage"},
                    "nonfinite": {"nonfinite"},
                    "numeric": {"numeric"},
                }[fault] <= m
                p.local("save")
                p.control("reset", "denied")
            if fault == "marginal":
                assert v["veto"] and not m
            if fault == "peak":
                assert [z[1] for z in v["members"]] == ["tw_l", "tw_r"]
            assert p.page(T)[8]
            r.emit(
                "reject",
                p.at,
                dict(
                    members=v["members"],
                    held=True,
                    conversions=v["pcm"]["conversions"],
                    reason=p.page(T)[8],
                    authorized_end=None,
                ),
            )
    with peer(hz) as p:
        p.control("hold")
        p.local("block", "denied", input="pair")
        first = p.page(T)
        p.local("save")
        v = p.local("block", "denied", input="twice")
        assert v["members"][0][3:] == [37, 311, 3] and len(v["members"]) == 2
        assert p.control("reset", "denied")["reset"] == 4
        p.local("save")
        p.local("block", "denied")
        assert p.control("reset")["reset"] == 5
        v = p.local("block", "denied", input="peak")
        assert v["members"][0][3] == 805 and v["held"] and p.page(T) == first
        assert p.control("reset", "denied")["reset"] == 5
        with retained(p) as files:
            journal = snapshot(files, v["ticket"])["changes"]
            assert [x["Reset"]["applied"] for x in journal if "Reset" in x] == [False, True]
            assert [x["Crossing"]["occurrences"] for x in journal if "Crossing" in x] == [
                1,
                1,
                3,
                1,
            ]
        Run(hz, "DSP", "incident", "reset").emit(
            "retrip", p.at, dict(first_frame=first[9], retrip_frame=805, reset=5, held=True)
        )
    with peer(hz) as p:
        p.qualify()
        p.control("open", until=p.at + 10 * MS)
        v = p.local("block", "denied", at=p.at + 10 * MS, input="music")
        assert v["held"] and v["pcm"]["conversions"] == 0
        p.control("open", "denied")
        p.control("observe")
        v = p.local("block", "denied")
        assert v["credit"] == 0 and not v["ready"]
        p.control("open", "denied")
        p.control("hold", "denied", owner="foreign")
        Run(hz, "DSP", "opening", "expired").emit("held", p.at, dict(credit=0, held=True))


def pcm_cases(hz):
    for variant in [
        "prefix",
        "stale",
        "gain",
        "range",
        "substitute",
        "lost-suffix",
        "expired",
        "unknown",
        "hold",
    ]:
        r = Run(hz, "DSP", "pcm", variant)
        with peer(hz) as p:
            o = p.open()
            start = o["through"] - 256
            v = p.local("offer", count=17)
            assert v["pcm"]["accepted"] == 17 and v["pcm"]["nonzero"] == 68
            assert v["pcm"]["first"] == [0, 0, 2, 0, 0, 255, 0, 128, 0, 0, 192, 255]
            assert p.local("offer", count=0)["pcm"]["accepted"] == 17
            if variant == "hold":
                p.control("hold")
            kw = {"count": 239, "inject": variant}
            if variant == "range":
                kw["from"] = start
            if variant == "unknown":
                kw["count"] = None
            if variant == "expired":
                kw["at"] = p.at + 30 * MS
            ok = variant == "prefix"
            v = p.local("offer", "ok" if ok else "denied", **kw)
            pcm = v["pcm"]
            assert pcm["accepted"] == (256 if ok else 17) and not pcm["pending"]
            assert pcm["unknown"] == (variant == "unknown")
            assert v["held"] != ok
            if ok:
                assert pcm["nonzero"] == 1024
                p.local("block", input="marker")
                assert p.local("offer", count=256)["pcm"]["marker"][6:9] == [0, 0, 1]
                trip = p.local("block", "denied", input="peak")
                assert trip["pcm"]["authorized_end"] == start + 512
                assert trip["pcm"]["conversions"] == 2
            else:
                p.local("offer", "denied", count=239)
            r.emit(
                "prefix",
                p.at,
                dict(
                    start=start,
                    confirmed_prefix=pcm["accepted"],
                    accepted_frames=None if pcm["unknown"] else pcm["accepted"],
                    conversions=pcm["conversions"],
                    authorized_end=pcm["authorized_end"],
                    unknown=pcm["unknown"],
                    held=v["held"],
                ),
            )
    with peer(hz) as p:
        p.open()
        p.local("offer", count=256)
        fade = p.local("block", input="music", mute=True)
        assert fade["main"] == "Muted" and fade["gain"][0] == 2 and fade["state"] == 3
        assert p.local("offer", count=256)["pcm"]["nonzero"] > 0
        silent = p.local("block", "denied", input="music", mute=False)
        assert silent["main"] == "Opening" and silent["held"] and silent["pcm"]["conversions"] == 2
        Run(hz, "DSP", "pcm", "fade").emit("reversal", p.at, dict(gain=fade["gain"], held=True))


def originals():
    backend = Path("../CarmillaBackend/docs")
    raw = (backend / "b-p1a-retirement/writer.jsonl").read_bytes()
    assert sha256(raw).hexdigest() == CONTROLS["sources"]["R"]["content_sha256"]
    keys = CONTROLS["R_columns"]
    expected = set(map(tuple, CONTROLS["R_unknown"]))
    offers = {}
    with gzip.open(backend / "b-p1a-integrated/events.jsonl.gz") as events:
        for e in map(json.loads, events):
            if (e["role"], e["event"], e["kind"], e["variant"], e["outcome"]) != (
                "F",
                "final",
                "observed",
                "inflight",
                "unknown",
            ):
                continue
            offer = e["data"]["receipt"]
            if offer["frames"] == [256, 512]:
                k = tuple(e[x] for x in keys[:-1])
                assert k not in offers
                offers[k] = offer
    for o in map(json.loads, raw.splitlines()):
        key = tuple(o[x] for x in keys)
        if key not in expected:
            continue
        expected.remove(key)
        offer = offers.pop(key[:-1])
        fields = "scope binding identity registration writer_attempt aggregate source sample_sha256 authorization_ns".split()
        assert sha256(compact({k: o[k] for k in fields}).encode()).hexdigest() == o["write_id"]
        assert o["scope"] == INPUT["rates"][str(o["rate_hz"])]["scope"]
        assert sha256(compact(offer["samples"]).encode()).hexdigest() == o["sample_sha256"]
        assert o["aggregate"] == o["possible_capture"] == offer["frames"] == [256, 512]
        assert o["writer_attempt"] == offer["attempt"] == (4 if o["case"] == "manager" else 3)
        assert o["source"] == [offer["source"], offer["source"] + 256]
        assert o["accepted"] is o["music"] is o["local_return_ns"] is None
        assert o["authorization_ns"] == BASE + OFF["retire"]["authorized"]
        assert o["dispatch_ns"] == BASE + OFF["retire"]["dispatch"]
        yield o, offer["samples"]
    assert not expected and not offers


def real(bits):
    return struct.unpack("<d", struct.pack("<Q", bits))[0]


def exposure(hz, body):
    # Independent bound for *this* pulse and all possible stopping prefixes.
    # For 17 samples the estimate increases monotonically, then it decays.
    # Compare each stored binary64 result with the exact worst stopping state.
    frames = body["normal_frames"]
    assert frames == 2048 and body["backlog"] == 1792 <= 41 * hz // 1000
    loads = [load for load in body["saved"]["loads"] if load["short"]]
    assert len(loads) == 2
    for load in loads:
        for key, tau in [("short", Decimal("0.1")), ("long", Decimal("1"))]:
            peak = Decimal("0.0625") * (1 - (-Decimal(17) / (hz * tau)).exp())
            expected = peak * (-Decimal(frames - 17) / (hz * tau)).exp()
            actual = Decimal.from_float(load[key]["value"])
            assert peak * (-Decimal("0.05") / tau).exp() < actual < peak
            assert abs(expected - actual) < expected * Decimal("1e-12")
    return (frames * 1_000_000_000 + hz - 1) // hz


def prehistory(p):
    p.open("quiet")
    p.local("offer", count=256)
    p.local("consumed")
    for n in range(7):
        p.local("block", input="quiet" if n else "pulse")
        for count in [256] if n else [17, 0, 239]:
            p.local("offer", count=count)
    v = p.local("block", "denied", inject="preempt")
    assert v["held"] and v["updates"] == 2048 and v["backlog"] == 1792
    assert v["through"] == v["pcm"]["authorized_end"] + 256


def reconstruct(p, old, files, args, now, run, history):
    # A missing decision and a mismatched boundary must independently fail.
    p.local("construct", "denied", at=now, fds=files, **args)
    accepted = dict(args, approved=True, transaction=7, destination=15, external_disposed=True)
    p.local("construct", "denied", fds=files, **(accepted | dict(ticket=args["ticket"] - 1)))
    new = p.local("construct", fds=files, **accepted)
    p.pipeline = 3
    p.custody()
    restrictions = history["restrictions"]
    assert new["held"] and not new["credit"] and not new["ready"]
    assert [a[:3] for a in new["power"]] == [a[:3] for a in old["power"]]
    assert new["members"] == old["members"] and new["veto"] == old["veto"]
    with retained(p) as fresh:
        record = snapshot(fresh, new["ticket"])
        assert record["scope"]["pipeline"] == 3
        assert read(fresh[8], A, 12)[4] == 3
        old_trip = read(files[9], T, 10)
        new_trip = read(fresh[9], T, 10)
        if restrictions:
            assert new_trip[6] == old_trip[6] and new_trip[8:] == old_trip[8:]
        assert record["boundary"]["credited_end"] == dict(secs=1, nanos=72 * MS)
    run.emit(
        "history",
        now,
        dict(
            history,
            compensated_ns=50 * MS,
            thermal_eligible=True,
            held=new["held"],
            successor_pipeline=3,
            successor_history_seq=new["history_seq"],
        ),
        origin=args["off"]["verified_from_ns"],
    )
    for start in (BASE + 22 * MS, BASE + 72 * MS - 1):
        dup = p.local("cool", "denied", start=start, end=start + 50 * MS)
        assert dup["power"] == new["power"]
    p.control("open", "denied")
    p.control("observe", "denied", pipeline=2)
    if restrictions:
        p.control("hold")
        p.control("observe", "denied")
        marker = None
    else:
        ready = p.qualify()
        assert ready["clean"] and ready["held"]
        p.control("open")
        assert p.local("block")["clean"]
        assert p.local("offer", count=256)["pcm"]["nonzero"] == 0
        p.local("block", input="marker")
        marker = p.local("offer", count=256)["pcm"]
        assert marker["marker"] == [0] * 8 + [1, 0, 0, 0] and marker["nonzero"] == 1
    run.emit(
        "reopen",
        now,
        dict(
            pipeline=3,
            predecessor_ticket=args["ticket"],
            held=new["held"],
            credit=new["credit"],
            preserved_heat=True,
            restrictions=restrictions,
            marker_nonzero=marker and marker["nonzero"],
            new_play=False,
        ),
    )
    if run.base["disposal_variant"] == "turnover":
        with retained(p) as successor:
            old_ticket = args["ticket"]
            previous = read(successor[8], A, 12)[11]
            p.send("local", dict(op="block", inject="publication"))
            p.stopped()
            p.reap()
            busy = read(successor[8], A, 12)
            assert busy[4:7] == (3, previous + 1, 2) and busy[11] == 0
            assert snapshot(successor, previous) and snapshot(successor, previous + 1) is None
            assert read(files[8], A, 12)[11] == old_ticket and snapshot(files, old_ticket)
            run.emit(
                "interruption",
                now,
                dict(
                    pipeline=3,
                    ticket=busy[5],
                    history_seq=0,
                    previous_history_seq=previous,
                    receipt=None,
                    held=True,
                    reason=None,
                ),
            )


def retirement(o, samples, variant):
    hz = o["rate_hz"]
    write = o["write_id"]
    keys = {k: o[k] for k in CONTROLS["R_columns"] if k not in ("case", "variant", "rate_hz")}
    run = Run(hz, "R", o["case"], o["variant"], disposal_variant=variant, **keys)
    t = {
        k: ([BASE + x for x in v] if isinstance(v, list) else BASE + v)
        for k, v in OFF["retire"].items()
    }
    times = OFF["thermal"]
    begin, end = t["private_dispose"]
    death = variant in ("death", "death-trip", "death-busy")
    fresh = death or (not o["control"] and o["case"] == "manager")
    notice = o["first_notice_ns"]["W"]
    run.emit(
        "disputed",
        o["dispatch_ns"],
        dict(
            writer_attempt=o["writer_attempt"],
            aggregate=o["aggregate"],
            source=o["source"],
            possible_capture=o["possible_capture"],
            sample_sha256=o["sample_sha256"],
            authorized_ns=o["authorization_ns"],
            dispatch_ns=o["dispatch_ns"],
            accepted_frames=None,
            grant_end_ns=o["grant_end_ns"],
            progress_end_ns=o["historical"]["stall_end_at_auth_ns"],
            transaction=6,
            destination=14,
            incarnation=o["scope"]["incarnation"],
            registration=o["registration"]["pids"],
            last_effect_proved=False,
            original_verdict=o["historical"]["verdict"],
        ),
        "scripted",
        o["authorization_ns"],
    )
    with peer(hz, write=write, samples=samples) as p:
        prehistory(p)
        p.at = notice
        p.control("hold")
        if variant in ("trip", "death-trip"):
            p.local("block", "denied", input="pair")
        elif variant == "veto":
            p.control("observe")
            p.local("block", "denied", input="marginal")
        # A possible capture is deliberately placed in private stores only.
        # It cannot establish a writer result or a debit.
        p.local("block", "denied", input="old")
        last = p.local("backlog", input="old")
        effect = begin if variant == "equal" else t["last_old_effect_hi"]
        if variant == "late":
            effect = begin + 1
        proof = dict(
            write_id=write,
            inhibited=True,
            teardown=True,
            reap=None if variant == "missing" else t["reap"],
            exclude=t["exclude"],
            quiescent=t["quiescent"],
            last_effect=effect,
        )
        run.emit(
            "supplied",
            begin,
            dict(
                notice_ns=notice,
                controller_notice_ns=(
                    BASE + 11_100_000 if o["control"] else o["first_notice_ns"]["C"]
                ),
                owner_exit_ns=o["loss_ns"],
                off_lo_ns=t["off_lo"],
                off_hi_ns=t["off_hi"],
                teardown_ns=t["teardown"],
                reap_ns=proof["reap"],
                excluded_hi_ns=proof["exclude"],
                quiescent_hi_ns=proof["quiescent"],
                last_old_effect_hi_ns=effect,
                inhibited=True,
                external_disposal=t["external_dispose"],
                closure_ns=None if variant in ("missing", "equal", "late") else t["closure"],
                retired_ns=None if variant in ("missing", "equal", "late") else t["retired"],
                supervised=True,
            ),
            "scripted",
            notice,
        )
        with retained(p) as files:
            if variant == "death-busy":
                # The last completed ticket is intact. Only the original live
                # assessment reveals the interrupted successor to the new D.
                prior = p.page(A)
                p.send("local", dict(op="dispose", inject="publication", **proof), at=begin)
                p.stopped()
                assert p.page(A)[5:7] == (prior[5] + 1, 2) and p.page(A)[11] == 0
            if death:
                p.reap()
                run.emit("destruction", begin, dict(receipt=None, exit_confirmed=True))
            elif variant in ("missing", "equal", "late"):
                p.local("dispose", "denied", at=begin, **proof)
                run.emit("blocked", begin, dict(receipt=None, construction=False, reason=variant))
                return
            else:
                last = p.local("dispose", at=begin, **proof)
                assert last["result"] == {"discarded": 4, "partial": 239}
            w = prior if variant == "death-busy" else p.page(A)
            assert w[5] == w[11] == last["ticket"] and w[6] == (
                1 if variant in ("death", "death-busy") else 3
            )
            body = snapshot(files, w[5])
            assert body["scope"]["write_id"] == write and body["scope"]["nonce"] == p.nonce
            assert body["boundary"] == body["saved"]["boundary"]
            assert body["through"] == last["through"] and body["disposed"] != death
            restrictions = []
            if last["members"]:
                restrictions.append("incident")
            if last["veto"]:
                restrictions.append("veto")
            assert bool(restrictions) == (variant in ("trip", "death-trip", "veto"))
            if not death:
                run.emit(
                    "dispose",
                    end,
                    dict(
                        side="private",
                        begin_ns=begin,
                        end_ns=end,
                        verified_ns=end,
                        pipeline=2,
                        history_seq=w[11],
                        restrictions=restrictions,
                        **last["result"],
                    ),
                    origin=begin,
                )
            upper = exposure(hz, body)
            assert upper == last["uncertain_updates_ns"]
            history = dict(
                pipeline=2,
                ticket=w[5],
                history_seq=w[11],
                through=last["through"],
                uncertain_updates_ns=upper,
                compensated_ns=0,
                held=last["held"],
                restrictions=restrictions,
                power_bits=[x[:3] for x in last["power"]],
                normal_frames=body["normal_frames"],
                authorized_frames=body["backlog"],
            )
            if variant == "death-busy":
                history.update(
                    ticket=p.page(A)[5],
                    history_seq=0,
                    previous_history_seq=w[11],
                    held=None,
                    uncertain_updates_ns=None,
                )
            run.emit("history", end, history, origin=body["span"]["begin"])
            run.family = "T"
            key = variant if variant in ("short", "unknown") else "full"
            until = times["through_" + key]
            off = dict(
                write_id=write,
                pipeline=2,
                history_seq=w[11],
                through=body["through"],
                verified_from_ns=BASE + times["verified_from"],
                last_drive_hi_ns=BASE + times["last_drive_hi"],
                verified_through_ns=BASE + until if until else None,
                continuous=until is not None,
            )
            now = BASE + times["through_full"]
            run.emit("bounds", now, off, "scripted", off["verified_from_ns"])
            args = dict(
                write_id=write,
                nonce=p.nonce,
                ticket=w[5],
                through=body["through"],
                off=off,
                transaction_old=6,
                destination_old=14,
                excluded=True,
                destruction=death,
                uncertainty_ns=0,
                ordered=True,
                numerical=True,
                unresolved=False,
                inhibited=True,
            )
            if fresh and not death and until == times["through_full"]:
                p.call("finish")
                assert p.proc.wait(timeout=3) == 0
            with peer(hz, write=write) if p.proc.poll() is not None else nullcontext(p) as q:
                passed = key == "full" and variant != "death-busy"
                q.local("thermal", "ok" if passed else "denied", at=now, fds=files, **args)
                if not passed:
                    run.emit("history", now, dict(history, thermal_eligible=False))
                    return
                if variant == "joined" and o["case"] == "manager" and o["control"]:
                    for delta in (-1, 0, 1):
                        q.local(
                            "thermal",
                            "denied" if delta > 0 else "ok",
                            fds=files,
                            **(args | dict(uncertainty_ns=50 * MS - upper + delta)),
                        )
                    for bad in [
                        dict(unresolved=True),
                        dict(ordered=False),
                        dict(numerical=False),
                        dict(off=off | dict(history_seq=w[5] - 1)),
                        dict(off=off | dict(write_id="0" * 64)),
                        dict(off=off | dict(pipeline=3)),
                        dict(off=off | dict(continuous=False)),
                        dict(off=off | dict(last_drive_hi_ns=off["verified_from_ns"] + 1)),
                    ]:
                        q.local("thermal", "denied", fds=files, **(args | bad))
                run.emit(
                    "construction_input",
                    t["construct_probe"],
                    dict(
                        transaction=7,
                        destination=15,
                        approved=True,
                        under_hold=True,
                        lifetime="fresh" if fresh else "same",
                        external_disposed=True,
                        watchdog_replaced=not o["control"] and o["case"] == "python",
                    ),
                    "scripted",
                )
                reconstruct(q, last, files, args, t["construct_probe"], run, history)


def split_power(hz):
    # The normal exposure on the left load crosses only when the incoming
    # estimate survives all held blocks. A separate pulse crosses only the
    # accelerated estimate. Both conditions must prevent the opening.
    for stimulus in ("single", "accelerated", "hot"):
        with peer(hz) as p:
            if stimulus == "single":
                p.local("warm")
            ready = p.qualify()
            if stimulus == "single":
                assert real(ready["power"][0][1]) == 0.00999
                assert real(ready["power"][0][3]) < 1e-10
            p.control("open")
            o = p.local("block", "denied", input=stimulus)
            assert o["held"] and not o["pcm"]["conversions"]
            assert o["members"][0][:3] == ["short_power", "tw_l", 0]
            if stimulus == "single":
                assert (
                    0.00999 * math.exp(-1 / (0.1 * hz)) + 0.25 * (-math.expm1(-1 / (0.1 * hz)))
                    > 0.01
                )
                assert real(o["power"][0][3]) < 0.01 and not o["veto"]
            elif stimulus == "accelerated":
                assert (
                    0.25 * (-math.expm1(-80 / (0.04 * hz)))
                    > 0.01
                    > 0.25 * (-math.expm1(-80 / (0.1 * hz)))
                )
                assert real(o["power"][0][1]) < 0.01
            else:
                p.local("save")
                p.control("reset", "denied")
                cool = p.local(
                    "cool", at=BASE + 200 * MS, start=BASE + 10 * MS, end=BASE + 200 * MS
                )
                assert cool["state"] == 3 and not cool["credit"]
                for pos, tau in [(1, 0.1), (2, 1.0)]:
                    assert math.isclose(
                        real(cool["power"][0][pos]),
                        real(o["power"][0][pos]) * math.exp(-0.19 / tau),
                        rel_tol=1e-13,
                    )
                p.local("save")
                reset = p.control("reset")
                assert reset["reset"] == 5 and reset["held"] and not reset["credit"]
                assert reset["power"][0][:3] == cool["power"][0][:3]
            Run(hz, "DSP", "power", stimulus).emit(
                "veto",
                BASE,
                dict(members=o["members"], raw=o["veto"], power_bits=o["power"], held=o["held"]),
            )
    with peer(hz) as p:
        p.control("hold")
        v = p.local(
            "preview", "denied", input="music", at=BASE + 8 * MS, start=BASE, end=BASE + 8 * MS
        )
        assert (
            v["power"][0][1] == 0 and v["power"][0][3] > 0 and not v["credit"] and v["state"] == 3
        )
        v = p.local("preview", "denied", input="music", start=BASE, end=BASE + 8 * MS)
        assert v["veto"] and v["power"][0][1] > 0 and p.page(T)[8] == 2
        Run(hz, "DSP", "power", "preview").emit("overlap", p.at, dict(held=True, state=v["state"]))
    with peer(hz) as p:
        p.open("pulse")
        with retained(p) as files:
            body = snapshot(files, p.facts["ticket"])
            assert body["decision"]["context"] == "PreRelease"
            assert body["saved"]["observation"]["context"] == "Normal"
            for load, estimate in zip(body["saved"]["loads"], body["candidate"], strict=True):
                if load["short"]:
                    assert estimate == p.facts["power"][0][3:5]
        for idx, tau in [(1, 0.1), (2, 1.0), (3, 0.04), (4, 1.0)]:
            expected = 0.0625 * (-math.expm1(-17 / (hz * tau))) * math.exp(-239 / (hz * tau))
            assert math.isclose(real(p.facts["power"][0][idx]), expected, rel_tol=1e-12)
        p.local("offer", count=256)
        for delay in range(1, 7):
            p.local("block")
            pcm = p.local("offer", count=256)["pcm"]
            if delay == 4:
                # The unit impulse returns the original +/- 1/4 at Q23 scale.
                assert pcm["echo"] == [0, 0, 32, 0, 0, 224] and pcm["nonzero"] == 34
            else:
                assert pcm["nonzero"] == 0
        last = p.local("block", "denied")
        assert last["held"] and last["backlog"] == 1792 and last["updates"] == 2048
        assert p.page(T)[8] == 2
        Run(hz, "DSP", "pcm", "ceiling").emit(
            "refusal",
            p.at,
            dict(authorized_frames=1792, attempted_frames=2048, ceiling=41 * hz // 1000),
        )


def main():
    if not __debug__:
        raise RuntimeError("verification requires assertions")
    DRIVER.write_text("")
    record(
        binary_sha256=sha256(EXE.read_bytes()).hexdigest(), launcher=str(Path(__file__).resolve())
    )
    for hz in (44100, 48000):
        discovery(hz)
        cuts(hz)
        signal_cases(hz)
        pcm_cases(hz)
        split_power(hz)
    for o, samples in originals():
        for variant in ["joined", "short", "unknown", "missing", "equal"]:
            retirement(o, samples, variant)
        if o["control"] and o["case"] == "manager":
            for variant in [
                "late",
                "death",
                "trip",
                "death-trip",
                "death-busy",
                "veto",
                "turnover",
            ]:
                retirement(o, samples, variant)


if __name__ == "__main__":
    main()
