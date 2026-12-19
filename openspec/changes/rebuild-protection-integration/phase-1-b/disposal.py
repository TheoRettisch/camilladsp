"""Device-free decision and comparison for the private v5 export. No sibling imports."""

import fcntl
import gzip
import json
import math
import os
import signal
import struct
import subprocess
import sys
from collections import defaultdict
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
from time import monotonic_ns, sleep

BACKEND = Path("../CarmillaBackend/docs/b-p1a-integrated")
KEY = "case variant rate_hz attempt outcome retirement control".split()
WORKERS = ["capture", "playback", "process-wrk-0", "process-wrk-1", "processing"]
MS = 1_000_000
T = 1000 * MS
ZERO = [[0] * 4] * 256


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"))


def digest(obj):
    return sha256(encode(obj).encode()).hexdigest()


def read_traces():
    def key(r):
        return tuple(r[k] for k in KEY)

    groups = defaultdict(list)
    with gzip.open(BACKEND / "events.jsonl.gz") as events:
        for r in map(json.loads, events):
            if r["variant"] == "inflight":
                groups[key(r)].append(r)
    with (BACKEND / "observations.jsonl").open() as observations:
        selected = [r for r in map(json.loads, observations) if r["variant"] == "inflight"]
    assert len(groups) == len(selected) == 32
    for obs in sorted(selected, key=lambda x: x["outcome"] != "prefix17"):
        rows = groups.pop(key(obs))
        yield obs, rows


def data(rows, role, event, dest=14, kind="observed"):
    return [
        r["data"]
        for r in rows
        if (r["role"], r["event"], r["destination"], r["kind"]) == (role, event, dest, kind)
    ]


def check_trace(o, rows):
    (setup,) = data(rows, "B", "constructed")
    (registration,) = data(rows, "I", "registration")
    offer = data(rows, "F", "final")[-1]["receipt"]
    sent = data(rows, "F", "dispatch")[-1]
    end = data(rows, "F", "inspect")[-1]
    scope = setup["scope"]
    assert setup["identity"][0] == o["binding"]
    assert (scope["boot"], scope["namespace"], scope["item"], scope["revision"]) == (
        "b1",
        "n1",
        "X",
        13,
    )
    assert scope["rate"] == o["rate_hz"] and scope["attempt"] == o["attempt"] == 8
    assert (
        (scope["generation"], scope["destination"]) == (o["demand"], o["destination"]) == (12, 14)
    )
    assert sent["receipt"]["dispatch"] == o["call"] == offer["attempt"]
    assert offer["authorized"] == o["authorization_ns"] < sent["now"] == o["dispatch_ns"]
    assert offer["end"] == o["grant_end_ns"] == T + 25 * MS
    assert offer["frames"] == o["offered"] == o["possible_capture"] == [256, 512]
    assert len(offer["samples"]) == 256 and digest(offer["samples"]) == o["sample_sha256"]
    source = 128 if o["case"] == "manager" else 0
    assert offer["source"] == sent["cursor"] == source and o["source"] == [source, source + 256]
    effects = data(rows, "PCM", "accept", kind="scripted")
    assert end["outstanding"] == o["outstanding"]
    if o["outcome"] == "unknown":
        assert not effects and o["outstanding"] == o["call"] and o["accepted"] is o["music"] is None
    else:
        n = 17 if o["outcome"] == "prefix17" else 256
        receipts = [
            d["receipt"] for d in data(rows, "F", "result") if d["receipt"]["attempt"] == o["call"]
        ]
        (result,) = receipts
        assert effects == [offer["samples"][:n]] and o["outstanding"] is None
        assert result["accepted"] == o["accepted"] == [256, 256 + n]
        assert result["music"] == o["music"] == [source, source + n]
        assert (end["aggregate"], end["cursor"]) == (256 + n, source + n)
        if not o["control"]:
            assert end["fence"] == o["fence"] and end["fence"][2:] == [
                source + n,
                f"Cancelled({256 - n})",
            ]
    deaths = [(r["role"], r["original_ns"]) for r in rows if r["event"] == "exit"]
    assert deaths == ([] if o["control"] else [("B" if source else "P", o["loss_ns"])])
    if not o["control"]:
        assert data(rows, "C", "service")[-1]["retired"]
        assert o["mock_fault_ns"] == o["controller_revoke_ns"] == T + 10_500_000
        if o["retirement"]:
            assert [r["rebuild"] for r in data(rows, "C", "retire")] == (
                [False, False, False, True] if o["retirement"] == "cleared" else [False, False]
            )
    assert not o["last_effect_proved"] and o["physical_off_ns"] is None
    return setup, registration, offer


def pcm(samples, result):
    raw = bytes(result["pcm"])
    expected = b"".join(
        (x // 256).to_bytes(3, "little", signed=True) for frame in samples for x in frame + [0] * 20
    )
    assert len(raw) == 18432 and raw == expected
    return sha256(raw).hexdigest()


# Controller comparison. Only the supervisor supplies observations. Each authorization
# names one old transaction. Disposal evidence also names the owner that made it.
def teardown(key, ticket, facts):
    return (
        ticket == ("teardown", key)
        and facts["scope"] == key
        and facts["continuous_inhibit"]
        and facts["watchdog_hold"]
    )


def can_dispose(key, ticket, facts):
    return (
        teardown(key, ticket, facts)
        and facts["exclusive"]
        and facts["settled"]
        and facts["ingress_fenced"]
    )


def credit(key, ticket, facts):
    if not can_dispose(key, ticket, facts):
        return False
    if not all(
        facts[k]
        for k in (
            "observed_order",
            "protected",
            "commands",
            "evidence",
            "output",
            "history",
            "workers_gone",
            "owner_reconciled",
        )
    ):
        return False
    if facts["death"]:
        if not facts["old_process_gone"]:
            return False
        if facts["receipt"] is not None or facts["destruction"] != key:
            return False
    elif facts["receipt"] != key or facts["destruction"] is not None:
        return False
    last = facts["last_effect_ns"]
    if last is None or None in last or last[0] > last[1]:
        return False
    for name in ("private_ns", "external_ns"):
        window = facts[name]
        if (
            not window
            or None in window
            or not last[1] < window[0] <= window[1] <= facts["checked_ns"]
        ):
            return False
    return True


def must_replace(facts):
    return (
        facts["death"]
        or facts["owner_loss"]
        or not facts["teardown_ok"]
        or not facts["integrity"]
        or not facts["local_change"]
    )


def construct(key, ticket, facts, approval, new, fresh):
    return (
        credit(key, ticket, facts)
        and facts["approved_ns"] is not None
        and facts["checked_ns"] < facts["approved_ns"]
        and approval == ("construct-held", key, new)
        and new != key
        and (fresh or not must_replace(facts))
        and (not fresh or facts["old_process_gone"])
    )


def denials(key, ticket, facts, new, fresh):
    approval = ("construct-held", key, new)
    assert construct(key, ticket, facts, approval, new, fresh)
    assert not construct(key, ticket, facts, None, new, fresh)
    assert not construct(key, ticket, facts, ticket, new, fresh)
    assert not construct(key, ticket, facts, approval, "other", fresh)
    assert not teardown(key, approval, facts)
    cases = {
        flag: {flag: False}
        for flag in (
            "exclusive",
            "settled",
            "ingress_fenced",
            "observed_order",
            "protected",
            "continuous_inhibit",
            "watchdog_hold",
            "commands",
            "evidence",
            "output",
            "history",
            "workers_gone",
            "owner_reconciled",
        )
    }
    latest = facts["last_effect_ns"][1]
    cases.update(
        early_approval={"approved_ns": facts["checked_ns"]},
        foreign={"scope": "other"},
        missing_last={"last_effect_ns": None},
        equal={"private_ns": [latest, latest + MS]},
        overlap={"external_ns": [latest - 1, latest + MS]},
        upper_only={"private_ns": [None, latest + MS]},
        no_external={"external_ns": None},
        premature={"private_ns": [T + 13 * MS, T + 14 * MS]},
        future={"external_ns": [latest + 1, facts["checked_ns"] + 1]},
    )
    if facts["death"]:
        cases.update(
            missing_proof={"destruction": None},
            fabricated={"receipt": key},
            foreign_proof={"destruction": "other"},
        )
    else:
        cases.update(missing_receipt={"receipt": None}, foreign_receipt={"receipt": "other"})
    if fresh:
        cases["old_process"] = {"old_process_gone": False}
        assert not construct(key, ticket, facts, approval, new, False)
    else:
        cases.update(
            manager_loss={"owner_loss": True},
            failed_stop={"teardown_ok": False},
            integrity_loss={"integrity": False},
            pervasive_changes={"local_change": False},
        )
    for name, change in cases.items():
        assert not construct(key, ticket, facts | change, approval, new, fresh), name
    return sorted(cases) + ["no_approval", "teardown_as_construction", "wrong_successor"]


def timeout(*_):
    raise TimeoutError("private DSP did not reply")


class Probe:
    def __init__(self, process):
        self.p = process
        self.tasks = Path(f"/proc/{process.pid}/task")

    def worker_ids(self):
        return sorted(int(t.name) for t in self.tasks.iterdir() if int(t.name) != self.p.pid)

    def workers(self):
        return sorted((self.tasks / str(t) / "comm").read_text().strip() for t in self.worker_ids())

    def send(self, op, **kw):
        self.p.stdin.write((encode(dict(op=op, **kw)) + "\n").encode())
        self.p.stdin.flush()

    def ask(self, op, seconds=5, **kw):
        if seconds <= 0:
            raise TimeoutError("expired before request")
        signal.setitimer(signal.ITIMER_REAL, seconds)
        try:
            self.send(op, **kw)
            return json.loads(self.p.stdout.readline())
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)

    def reap(self, kill=False):
        if kill:
            self.p.kill()
        assert self.p.wait(timeout=5) == (-signal.SIGKILL if kill else 0)
        assert not self.tasks.exists() and self.p.stdout.read() == b""


@contextmanager
def process(fd, fixture=""):
    env = os.environ.copy()
    for name in ("PARK_PROCESSING", "DETACH_PROCESSING", "PARK_POOL"):
        env.pop(name, None)
    if fixture in ("detached", "stall"):
        env["PARK_PROCESSING"] = "1"
    if fixture == "detached":
        env["DETACH_PROCESSING"] = "1"
    if fixture == "pool-stall":
        env["PARK_POOL"] = "1"
    with subprocess.Popen(
        [sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, pass_fds=(fd,), env=env
    ) as p:
        try:
            yield Probe(p)
        finally:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=5)


def seal(fd, key, history, veto):
    fcntl.fcntl(
        fd,
        fcntl.F_ADD_SEALS,
        fcntl.F_SEAL_WRITE | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_SEAL,
    )
    raw = os.pread(fd, os.fstat(fd).st_size, 0)
    identity, saved_veto, snapshot = json.loads(raw)
    assert identity == key and snapshot["boundary"] == history["boundary"]
    assert saved_veto == veto
    observation = snapshot["observation"]
    assert all(observation[k] == history[k] for k in ("end", "reset", "origin"))
    assert observation["baseline_end"] is None
    incident = snapshot["incident"]
    assert incident["complete"] and incident["generation"] == history["fault_generation"]
    assert incident["continuity"] == history["continuity"]
    assert incident["primary"] == history["primary"] and incident["members"] == (
        history["members"] or []
    )
    assert len(snapshot["loads"]) == snapshot["load_count"] == 6
    assert all(load["boundary"] == history["boundary"] for load in snapshot["loads"])
    # Compare actual serialized values and load identity with the in-memory report.
    loads = {bytes(load["id"]).rstrip(b"\0").decode(): load for load in snapshot["loads"]}
    assert set(history["power_bits"]) == {"tw_l", "tw_r"}
    for lane, name in enumerate(("tw_l", "tw_r")):
        load = loads[name]
        assert load["signal"]["lane"] == lane
        powers = [load[k]["value"] for k in ("short", "long")]
        assert min(powers) > 0 and powers == list(map(as_power, history["power_bits"][name]))
    return sha256(raw).hexdigest()


def as_power(bits):
    return struct.unpack(">d", bits.to_bytes(8, "big"))[0]


def retained(old, now):
    assert now["credit"] == 0
    for name in ("power_bits", "primary", "members", "reset", "end", "fault_generation"):
        assert old[name] == now[name], name
    assert now["continuity"] > old["continuity"]
    assert old["boundary"]["credited_end"] == now["boundary"]["credited_end"]


def music_allowed(
    automatic, play, grant, *, same_services=True, position=True, intent=True, previous=0, elapsed=0
):
    if not grant:
        return False
    if not automatic:
        return play
    return same_services and position and intent and previous < 2 and elapsed < 10_000 * MS


def reopen(d, key, new, facts, row, host, frames, owner):
    history = row["history"]
    args = dict(
        key=key,
        successor=new,
        owner=owner,
        hold=True,
        boundary=history["boundary"],
        veto=bool(row["restrictions"]),
    )
    assert d.ask("observe", key=key, owner=owner) == {"denied": True}
    assert d.ask("construct", **(args | {"hold": False})) == {"denied": True}
    assert d.ask("construct", **(args | {"key": "foreign"})) == {"denied": True}
    if not must_replace(facts):
        stale = history["boundary"] | {"sequence": history["boundary"]["sequence"] - 1}
        assert d.ask("construct", **(args | {"boundary": stale})) == {"denied": True}
        row["denied"].append("stale_live_boundary")
    start = monotonic_ns()
    host["construct_start_ns"] = start
    assert host["private_disposal_ns"][1] < host["construct_approval_ns"] < start
    opened = d.ask("construct", **args)
    assert opened["held"] and d.workers() == WORKERS
    host["successor_tids"] = d.worker_ids()
    host["construct_ns"] = monotonic_ns() - start
    retained(history, opened["history"])
    assert opened["history"]["origin"] == history["origin"] + 1
    row["successor_history"] = opened["history"]
    assert d.ask("open", key=new, owner=owner) == {"denied": True}
    assert d.ask("observe", key=key, owner=owner) == {"denied": True}
    assert d.ask("construct", **args) == {"denied": True}
    assert d.ask("observe", key=new, owner=3 - owner) == {"denied": True}
    if row["restrictions"]:
        assert d.ask("observe", key=new, owner=owner) == {"denied": True}
        d.send("exit")
        d.reap()
        return "held-veto"
    # Scripted Watchdog. HOLD consumes no attempt. Only OBSERVE advances 8 -> 9.
    window = d.ask("observe", key=new, owner=owner)
    required = ((2 * row["rate_hz"] + 255) // 256) * 256
    assert window["required"] == window["credited"] == required
    assert window["start"] == history["end"] == window["baseline_end"] - 256
    assert window["end"] == window["baseline_end"] + required and window["attempt"] == 9
    # Independent closed-form result for the first observable block of zeros.
    # No time spent stopped belongs in either exponent.
    for load, before in history["power_bits"].items():
        after = window["baseline_power_bits"][load]
        for b, a, tau in zip(before, after, (0.005 / 2.5, 0.010), strict=True):
            expected = as_power(b) * math.exp(-256 / (row["rate_hz"] * tau))
            assert math.isclose(as_power(a), expected, rel_tol=1e-13)
    assert d.ask("open", key=key, owner=owner) == {"denied": True}
    row["window"] = window
    row["opening_sha256"] = pcm(ZERO, d.ask("open", key=new, owner=owner))
    host["construct_to_open_ns"] = monotonic_ns() - start
    # Fresh release and grant are supplied here, never inferred from readiness.
    automatic = not must_replace(facts)
    if automatic:
        assert row["case"] == "manager" and row["control"] and row["source"] == [128, 384]
        for loss in (
            {"position": False},
            {"intent": False},
            {"same_services": False},
            {"previous": 2},
            {"elapsed": 10_000 * MS},
        ):
            assert not music_allowed(True, False, True, **loss)
        row["skip_to"] = row["source"][1]
    else:
        assert not music_allowed(False, False, True)
        assert not music_allowed(True, False, True, same_services=False)
    assert not music_allowed(automatic, not automatic, False)
    assert music_allowed(automatic, not automatic, True)
    row["new_play"] = not automatic
    row["first_signal_sha256"] = pcm(frames, d.ask("grant", key=new, frames=frames))
    host["construct_to_signal_ns"] = monotonic_ns() - start
    d.reap()
    return "clean"


def dispose(old, key, fixture, facts, row, host):
    """The one-second host budget covers Stop, the census and the disposal report."""
    start = monotonic_ns()
    deadline = start + 1000 * MS
    if fixture in ("death", "dead-trip", "stale-death"):
        old.reap(kill=True)
    else:
        response = old.ask("teardown", key=key, seconds=1)
        if fixture == "detached":
            row["workers_after_stop"] = old.workers()
            assert "processing" in row["workers_after_stop"] and not response["config_closed"]
            old.send("exit")
            old.reap()
            return False
        if fixture == "stall":
            assert response == {"parked": "processing"}
        else:
            assert response == {"joined": True}
            host["joined_ns"] = monotonic_ns()
        # The device and processing joins alone cannot account for asynchronous
        # pool exit. A timed-out process never gets the workers-gone message.
        while old.worker_ids() and monotonic_ns() < deadline:
            sleep(0.001)
        remaining = old.worker_ids()
        if remaining:
            assert fixture in ("stall", "pool-stall")
            assert set(remaining) <= set(host["old_tids"])
            row["stalled_workers"] = old.workers()
            if fixture == "pool-stall":
                assert row["stalled_workers"] == ["process-wrk-0"]
            else:
                assert "processing" in row["stalled_workers"]
            host["stalled_tids"] = remaining
            old.reap(kill=True)
        else:
            assert fixture not in ("stall", "pool-stall") and not old.workers()
            host["workers_gone_ns"] = monotonic_ns()
            receipt = old.ask("workers-gone", key=key, seconds=(deadline - monotonic_ns()) / 1e9)
            host["receipt_ns"] = monotonic_ns()
            assert host["receipt_ns"] <= deadline
            assert receipt["receipt"] == key
            assert receipt["partial_frames"] == 239 and receipt["pending_bytes"] == 18432
            assert receipt["discarded_blocks"] == row["after_premature_flush"]["queued_blocks"]
            assert receipt["spectrum_rings_retired"]
            assert all(
                receipt[name] for name in ("command_closed", "callback_closed", "config_closed")
            )
            assert receipt["history"] == row["history"] == row["fence_history"]
            facts["receipt"] = receipt.pop("receipt")
            facts["teardown_ok"] = True
            row["stop"] = receipt
            assert old.ask("observe", key=key) == {"denied": True}
            assert old.ask("teardown", key=key) == {"denied": True}
            assert not old.workers()
            if must_replace(facts):
                old.send("exit")
                old.reap()
    end = monotonic_ns()
    host["private_disposal_ns"] = [start, end]
    host["retire_ns"] = end - start
    facts["old_process_gone"] = old.p.returncode is not None
    facts["death"] = old.p.returncode == -signal.SIGKILL
    facts["workers_gone"] = facts["old_process_gone"] or not old.worker_ids()
    facts["observed_order"] = (
        host["premature_flush_ns"][1]
        < host["late_input_ns"][0]
        <= host["late_input_ns"][1]
        < host["fence_ns"][0]
        <= host["fence_ns"][1]
        < start
        <= end
    )
    assert facts["observed_order"]
    return True


def exercise(o, rows, fixture, fd, row, host):
    setup, registration, offer = check_trace(o, rows)
    base = fixture == "backend"
    healthy = base and o["control"] and o["outcome"] != "unknown"
    samples = offer["samples"]
    if healthy and o["outcome"] == "prefix17" or fixture == "retain-prefix":
        samples = samples[:17] + ZERO[17:]
    if fixture in ("suffix", "retain-suffix"):
        samples = ZERO[:17] + samples[17:]
    row["input_sha256"] = digest(samples)

    # Include the exact call, immutable samples, scope and registered owners. Synthetic
    # forks use distinct private operation identities without rewriting Backend keys.
    def identity(graph=setup, owners=registration, write=offer):
        return digest([graph, owners, write, fixture, {k: o[k] for k in KEY}])

    key = identity()
    row["scope"] = key
    with process(fd, fixture) as old:
        report = old.ask(
            "old",
            key=key,
            rate=o["rate_hz"],
            fd=fd,
            frames=samples,
            healthy=healthy,
            trip=fixture in ("trip", "dead-trip"),
            retain=fixture in ("retain-prefix", "retain-suffix"),
        )
        if healthy:
            row["healthy_pcm_sha256"] = pcm(samples, report)
            old.reap()
            return "healthy"
        if fixture in ("retain-prefix", "retain-suffix"):
            assert report["echo"] == samples
            row["echo_frames"] = sum(any(f) for f in report["echo"])
            row["delay_frames"] = 1024
            old.reap()
            return "old-samples-detected"
        row["workers_before"] = old.workers()
        assert row["workers_before"] == WORKERS and report["held_bytes"] == 18432
        row["held_bytes"] = report["held_bytes"]
        history = row["history"] = report["history"]
        assert history["credit"] == 0
        row["checkpoint_sha256"] = seal(fd, key, history, report["veto"])
        if base and o["retirement"] != "cleared":
            # No exclusion or final effect proof. End the disposable trial without credit.
            old.reap(kill=True)
            return "quarantined" if o["outstanding"] else "blocked"

        # No information from Backend grants these conditions. Even A's positive
        # fixture has no sufficiently bounded interval. Start a separate comparison.
        assert o["outcome"] == "prefix17" and o["retirement"] == "cleared"
        if base:
            supplied = data(rows, "C", "retire", kind="scripted")[-1][0]
            assert supplied["no_pending_call"] and supplied["exclusive_closure"]
            assert data(rows, "F", "reap") == [0]
        vetoes = []
        if fixture in ("trip", "dead-trip"):
            assert report["veto"] and {
                member["first"]["reason"] for member in history["members"]
            } == {"Peak", "ShortPower", "LongPower"}
        if history["primary"]:
            vetoes.append("incident")
        if report["veto"]:
            vetoes.append("detector-veto")
        if fixture == "veto":
            vetoes.append("watchdog-veto")
        row["restrictions"] = vetoes
        row["cause"] = o["case"] + "-loss" if base else "isolated-write"
        row["watchdog"] = owner = 2 if base and o["case"] == "python" else 1
        facts = row["injected_comparison"] = dict(
            scope=key,
            continuous_inhibit=True,
            watchdog_hold=True,
            exclusive=False,
            ingress_fenced=False,
            observed_order=False,
            settled=o["outstanding"] is None,
            protected=True,
            owner_reconciled=True,
            output=True,
            commands=True,
            evidence=True,
            history=False,
            workers_gone=False,
            last_effect_ns=[T + 16 * MS, T + 17 * MS],
            private_ns=[T + 18 * MS, T + 19 * MS],
            external_ns=None,
            death=False,
            destruction=None,
            receipt=None,
            old_process_gone=False,
            owner_loss=base,
            teardown_ok=False,
            integrity=True,
            local_change=True,
            checked_ns=T + 21 * MS,
            approved_ns=None,
        )
        ticket = ("teardown", key)
        assert teardown(key, ticket, facts)
        for field in ("boot", "operation", "destination", "rate"):
            other = identity(graph=setup | {"scope": setup["scope"] | {field: None}})
            assert not teardown(key, ("teardown", other), facts)
        assert not teardown(key, ("teardown", identity(owners={})), facts)
        assert not teardown(key, ("teardown", identity(write=offer | {"attempt": 0})), facts)
        assert not teardown(key, ticket, facts | {"continuous_inhibit": False})
        assert not credit(key, ticket, facts)
        row["teardown_ns"] = T + 12 * MS
        host["old_tids"] = old.worker_ids()
        start = monotonic_ns()
        assert old.ask("premature", key=key) == {"partial": 0}
        host["premature_flush_ns"] = [start, monotonic_ns()]
        if fixture == "retain-partial":
            leaked = old.ask("late", drain=True)["leaked"]
            assert leaked == samples[17:] + ZERO[:17]
            row["partial_leaked_frames"] = sum(any(f) for f in leaked)
            old.reap()
            return "old-samples-detected"
        start = monotonic_ns()
        late = old.ask("late", newer=fixture == "stale-death")
        host["late_input_ns"] = [start, monotonic_ns()]
        assert late["late"] == samples[17:] and late["queued"] == 4
        row["after_premature_flush"] = dict(
            flush_ns=[T + 13 * MS, T + 14 * MS],
            late_frames=len(late["late"]),
            queued_blocks=late["queued"],
            credited=False,
        )
        assert not can_dispose(key, ticket, facts)
        # Exclusive destination closure is external. Callback exclusion is
        # separately observed in the private capture thread.
        facts["exclusive"] = True
        assert not can_dispose(key, ticket, facts)
        start = monotonic_ns()
        fence = old.ask("fence", key=key)
        host["fence_ns"] = [start, monotonic_ns()]
        facts["ingress_fenced"] = fence["fenced"] == key
        row["fence_history"] = fence["history"]
        assert can_dispose(key, ticket, facts)
        assert not can_dispose(key, ticket, facts | {"exclusive": False})
        assert not can_dispose(key, ticket, facts | {"settled": False})
        assert old.ask(
            "construct",
            key=key,
            hold=True,
            owner=owner,
            successor="early",
            boundary=history["boundary"],
            veto=False,
        ) == {"denied": True}
        assert old.ask("teardown", key="other") == {"denied": True}
        if not dispose(old, key, fixture, facts, row, host):
            return "stop-returned-with-processing-alive"
        start = host["private_disposal_ns"][0]
        # Re-read the parent's sealed record after termination. A later
        # completed assessment makes even a well-formed old record stale.
        raw = os.pread(fd, os.fstat(fd).st_size, 0)
        facts["history"] = (
            sha256(raw).hexdigest() == row["checkpoint_sha256"] and history == fence["history"]
        )
        facts["external_ns"] = [T + 19 * MS, T + 20 * MS]
        if facts["death"]:
            assert not credit(key, ticket, facts) and old.p.returncode == -signal.SIGKILL
            # The observer owns the exact child and verified its reap. No other
            # process shares the private DSP heap. Device closure remains separate.
            facts["destruction"] = key
        if fixture == "stale-death":
            latest = fence["history"]
            assert (
                latest["end"] == history["end"] + 256
                and latest["primary"]
                and latest["veto"]
                and not history["primary"]
            )
            row["restrictions"] = ["incident", "detector-veto", "stale-checkpoint"]
            assert not facts["history"] and not credit(key, ticket, facts)
            # Even an otherwise timely approval cannot make this record current.
            assert not construct(
                key,
                ticket,
                facts | {"approved_ns": T + 22 * MS},
                ("construct-held", key, "new"),
                "new",
                True,
            )
            return "blocked-stale-checkpoint"
        assert credit(key, ticket, facts)
        fresh = must_replace(facts)
        row["lifetime"] = "fresh" if fresh else "same-process"
        if base:
            (successor,) = data(rows, "B", "constructed", 15)
            (pids,) = data(rows, "I", "registration", 15)
            assert all(registration["pids"][k] != pids["pids"][k] for k in ("B", "F"))
            if o["case"] == "python":
                assert all(registration["pids"][k] != pids["pids"][k] for k in ("P", "W"))
            assert data(rows, "C", "play", 15)[0]["ok"]
            assert data(rows, "P", "qualify", 15)[0]["qualified"]
            frames = data(rows, "F", "final", 15)[-1]["receipt"]["samples"]
        else:
            successor = dict(destination=15, demand=13, operation=2, pipeline=3, backend=4)
            # Distinct diagnostic pulse after the assumed new grant.
            frames = [[0, 0, 0, 0] for _ in range(256)]
            frames[37][0] = 1 << 24
        new = digest([key, successor, owner, 9])
        assert not construct(key, ticket, facts, ("construct-held", key, new), new, fresh)
        facts["approved_ns"] = T + 22 * MS
        host["construct_approval_ns"] = monotonic_ns()
        row["denied"] = denials(key, ticket, facts, new, fresh)
        row["successor"] = new
        row["construct_held_ns"] = facts["approved_ns"]
        row["commands_denied"] = [
            "wrong-key",
            "unheld",
            "observe-before-construct",
            "open-before-observe",
            "old-observe",
            "old-watchdog",
            "duplicate-construct",
        ]
        assert construct(key, ticket, facts, ("construct-held", key, new), new, fresh)
        if fixture == "death":
            # Use the real restore check with the same sealed record and a stale boundary.
            with process(fd) as rejected:
                rejected.send("fresh", key=key, rate=o["rate_hz"], fd=fd)
                boundary = history["boundary"].copy()
                boundary["sequence"] -= 1
                assert rejected.ask(
                    "construct",
                    key=key,
                    successor=new,
                    hold=True,
                    owner=owner,
                    boundary=boundary,
                    veto=False,
                ) == {"denied": True}
                rejected.reap()
                row["denied"].append("stale_restore_boundary")
        if not fresh:
            result = reopen(old, key, new, facts, row, host, frames, owner)
            host["through_successor_exit_ns"] = monotonic_ns() - start
            return result
        with process(fd) as replacement:
            assert replacement.p.pid != old.p.pid
            replacement.send("fresh", key=key, rate=o["rate_hz"], fd=fd)
            result = reopen(replacement, key, new, facts, row, host, frames, owner)
            host["through_successor_exit_ns"] = monotonic_ns() - start
            return result


def fixtures(o):
    yield "backend"
    if o["control"] and o["retirement"] == "cleared":
        yield from ("retain-prefix", "retain-suffix")
        if o["case"] == "manager":
            yield from (
                "isolated",
                "suffix",
                "retain-partial",
                "trip",
                "veto",
                "death",
                "dead-trip",
                "stale-death",
                "detached",
                "stall",
                "pool-stall",
            )


def main():
    if not __debug__:
        raise RuntimeError("comparison requires assertions")
    signal.signal(signal.SIGALRM, timeout)
    with Path(sys.argv[2]).open("x") as timing:
        for o, rows in read_traces():
            for fixture in fixtures(o):
                row = o | dict(fixture=fixture)
                host = {k: row[k] for k in KEY + ["fixture"]}
                fd = os.memfd_create("retained", os.MFD_ALLOW_SEALING)
                try:
                    row["result"] = exercise(o, rows, fixture, fd, row, host)
                except Exception:
                    print(host, file=sys.stderr)
                    raise
                finally:
                    os.close(fd)
                if "retire_ns" in host:
                    print(encode(host), file=timing)
                print(encode(row), flush=True)


if __name__ == "__main__":
    main()
