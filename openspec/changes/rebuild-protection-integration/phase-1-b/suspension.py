"""Owner suspension around the last checkpoint. Private v5 export, no sibling imports.

Survivor decisions receive only retained bytes, kernel facts and replies already
held. The child's observer lines and the trial names are used for scoring only.
"""

import errno
import fcntl
import json
import math
import os
import signal
import struct
import subprocess
import sys
from pathlib import Path
from time import monotonic_ns, sleep

sys.path.insert(0, str(Path(__file__).resolve().parent))
import disposal as D  # noqa: E402

LOW = (1 << 48) - 1
HEAD, SLOT = 64, 1 << 16
SIZE = HEAD + 2 * SLOT
SEALS = fcntl.F_SEAL_WRITE | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_SEAL
PROTECTIVE = ("power_bits", "primary", "members", "reset", "veto")


def region(size=SIZE):
    fd = os.memfd_create("retained", os.MFD_ALLOW_SEALING)
    os.ftruncate(fd, size)
    return fd


def seal(fd):
    """Kernel fact. Refused while any process keeps a writable shared mapping."""
    if fcntl.fcntl(fd, fcntl.F_GET_SEALS) & fcntl.F_SEAL_WRITE:
        return "sealed"
    try:
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, SEALS)
    except OSError as e:
        if e.errno != errno.EBUSY:
            raise
        return "busy"
    return "sealed"


def read(fd):
    return os.pread(fd, os.fstat(fd).st_size, 0)


def bits(value):
    return struct.unpack(">Q", struct.pack(">d", value))[0]


def started(word):
    """Latest reservation, or the empty binding token."""
    low = word & LOW
    return word - 1 if low and not low & 1 else word


def records(raw):
    out = []
    for i in range(2):
        base = HEAD + i * SLOT
        gen, publication, covers, length = struct.unpack_from("<4Q", raw, base)
        if gen == 0:
            continue
        entry = dict(slot=i, publication=publication, covers=covers, torn=True)
        if not gen & 1 and length <= SLOT - 32:
            try:
                entry["key"], entry["veto"], entry["snapshot"] = json.loads(
                    raw[base + 32 : base + 32 + length]
                )
                entry["torn"] = False
            except ValueError:
                pass
        out.append(entry)
    return out


def survey_one(raw, sealed, key):
    word = struct.unpack_from("<Q", raw)[0]
    entries = records(raw)
    valid = [e for e in entries if not e["torn"] and e["key"] == key]
    result = dict(
        word=word,
        final=sealed,
        torn_slots=[e["slot"] for e in entries if e["torn"]],
    )
    latest = max(valid, key=lambda e: e["publication"]) if valid else None
    if word & LOW == LOW:
        state = "exhausted"
    elif latest is None:
        state = "unreserved" if word & LOW == 0 else "missing"
    else:
        result["covers"] = latest["covers"]
        last = started(word)
        if latest["covers"] >> 48 != word >> 48:
            state = "stale-binding"
        elif latest["covers"] == last:
            state = "complete"
        elif latest["covers"] < last:
            state = "interrupted"
        else:
            state = "conflict"
    result["state"] = state
    return result, latest


def survey(chain, key):
    """Candidate survivor. `chain` holds (raw bytes, sealed) per authorized binding.

    A successor binding with no reservation and no record leaves the sealed
    predecessor record current. Anything else is decided by the latest binding.
    """
    result, latest = survey_one(*chain[-1], key)
    if result["state"] == "unreserved" and len(chain) > 1:
        before, latest = survey_one(*chain[-2], key)
        if before["state"] == "complete" and before["final"]:
            result |= dict(state="complete", via="sealed-predecessor", covers=before["covers"])
            result["source"] = len(chain) - 2
            return result, latest
    result["source"] = len(chain) - 1
    return result, latest


def visible(chain):
    """Key-independent digest of everything the survivor can read."""
    view = []
    for raw, sealed in chain:
        entries = [{k: v for k, v in e.items() if k != "key"} for e in records(raw)]
        view.append([struct.unpack_from("<Q", raw)[0], sealed, entries])
    return D.digest(view)


def keep(held, step, answer):
    if step == "fence":
        held["fence"] = answer
    elif step == "workers-gone":
        held["receipt"] = answer
    elif step == "construct":
        assert answer["held"] and not answer["stale_ticket_finished"]
        held["construct"] = answer


def record_facts(entry):
    if entry is None:
        return None
    snap = entry["snapshot"]
    loads = {bytes(load["id"]).rstrip(b"\0").decode(): load for load in snap["loads"]}
    return dict(
        power_bits={
            name: [bits(loads[name][k]["value"]) for k in ("short", "long")]
            for name in ("tw_l", "tw_r")
        },
        primary=snap["incident"]["primary"],
        members=snap["incident"]["members"],
        reset=snap["observation"]["reset"],
        veto=entry["veto"],
        boundary=snap["boundary"],
    )


def live_facts(history, veto):
    return dict(
        power_bits=history["power_bits"],
        primary=history["primary"],
        members=history["members"] or [],
        reset=history["reset"],
        veto=veto,
        boundary=history["boundary"],
    )


def same(a, b, keys=PROTECTIVE):
    return a is not None and b is not None and all(a[k] == b[k] for k in keys)


def existing(raw, held, destroyed, strict, successor):
    """Today's model: one sealed record at retirement, live reports and the reap.

    The lenient reader is an adverse control. It skips the fence report and
    ignores a construction it authorized, for which today's model keeps no record.
    """
    if not destroyed and "receipt" not in held:
        return "unresolved-alive"
    if strict and "fence" not in held:
        return "blocked-no-fence"
    if strict and successor:
        return "successor-unrecorded"
    latest = held.get("receipt") or held.get("fence") or held["retirement"]
    key, veto, snapshot = json.loads(raw)
    sealed = record_facts(dict(veto=veto, snapshot=snapshot))
    live = live_facts(latest["history"], latest["veto"])
    return "accepted" if same(sealed, live, PROTECTIVE + ("boundary",)) else "stale"


def verdict(accepted, record, private):
    if accepted:
        return "accepted-current" if same(record, private) else "accepted-stale"
    return "held-conservative" if same(record, private) else "held-needed"


def heat_direction(record, private):
    if record is None:
        return None
    pairs = [
        (r, p)
        for name in ("tw_l", "tw_r")
        for r, p in zip(record["power_bits"][name], private["power_bits"][name], strict=True)
    ]
    values = [(D.as_power(r), D.as_power(p)) for r, p in pairs]
    if all(r == p for r, p in values):
        return "equal"
    if all(r >= p for r, p in values):
        return "record-higher"
    if all(r <= p for r, p in values):
        return "record-lower"
    return "mixed"


class Child:
    def __init__(self, binary, fds):
        self.p = subprocess.Popen(
            [binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            pass_fds=fds,
        )
        self.pid = self.p.pid

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.p.returncode is None:
            os.kill(self.pid, signal.SIGKILL)
            os.waitpid(self.pid, 0)
            self.p.returncode = -signal.SIGKILL
        for pipe in (self.p.stdin, self.p.stdout, self.p.stderr):
            pipe.close()

    def send(self, op, **kw):
        self.p.stdin.write((D.encode(dict(op=op, **kw)) + "\n").encode())
        self.p.stdin.flush()

    def _line(self, pipe):
        signal.setitimer(signal.ITIMER_REAL, 20)
        try:
            line = pipe.readline()
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)
        if not line:
            raise RuntimeError(self.p.stderr.read().decode()[-2000:])
        return json.loads(line)

    def reply(self):
        return self._line(self.p.stdout)

    def ask(self, op, **kw):
        self.send(op, **kw)
        return self.reply()

    def observer(self):
        """Observer-only line printed just before the child stops itself."""
        line = self._line(self.p.stderr)
        _, status = os.waitpid(self.pid, os.WUNTRACED)
        assert os.WIFSTOPPED(status) and os.WSTOPSIG(status) == signal.SIGSTOP
        return line

    def tasks(self):
        names = []
        for task in Path(f"/proc/{self.pid}/task").iterdir():
            try:
                names.append((task / "comm").read_text().strip())
            except FileNotFoundError:
                pass  # Exited after listing. Cannot happen while stopped.
        return sorted(names)

    def wait_single_task(self, seconds=1):
        root = Path(f"/proc/{self.pid}/task")
        deadline = monotonic_ns() + int(seconds * 1e9)
        while len(list(root.iterdir())) > 1 and monotonic_ns() < deadline:
            sleep(0.001)
        assert self.tasks() == ["suspension"]

    def end(self, kill):
        if kill:
            os.kill(self.pid, signal.SIGKILL)
        _, status = os.waitpid(self.pid, 0)
        self.p.returncode = -signal.SIGKILL if kill else os.WEXITSTATUS(status)
        if kill:
            assert os.WIFSIGNALED(status) and os.WTERMSIG(status) == signal.SIGKILL
            wait = "SIGKILL"
        else:
            assert os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0
            wait = "exit 0"
        return dict(wait=wait, tasks_gone=not Path(f"/proc/{self.pid}").exists())


STEPS = {
    "premature": (),
    "late": ("newer",),
    "fence": ("fence",),
    "teardown": (),
    "workers-gone": ("receipt",),
    "construct": ("turnover",),
    "observe": ("requalify",),
    "exit": (),
}


def trials():
    update = ("before-reserve", "after-reserve", "after-update", "mid-publish", "after-publish")
    retire = (
        ("before-closure", "fence"),
        ("after-closure", "fence"),
        ("after-report", "fence"),
        ("before", "receipt"),
        ("after", "receipt"),
    )
    yield "trip/cooperative", "trip", [], "cooperative"
    yield "none/cooperative", "none", [], "cooperative"
    for point in update:
        yield f"trip/{point}", "trip", [[point, "newer"]], "destroyed"
    for point, label in retire:
        yield f"trip/{point}@{label}", "trip", [[point, label]], "destroyed"
    for point in ("after-reserve", "after-update", "mid-publish"):
        yield f"trip/{point}/resumed", "trip", [[point, "newer"]], "resumed"
    yield "trip/before-closure@fence/resumed", "trip", [["before-closure", "fence"]], "resumed"
    yield (
        "trip/before-reserve/resumed/after-update",
        "trip",
        [["before-reserve", "newer"], ["after-update", "newer"]],
        "resumed-destroyed",
    )
    for point in update:
        yield f"heat/{point}", "heat", [[point, "newer"]], "destroyed"
    for point in ("after-control", "after-republish"):
        yield f"interrupt/{point}", "interrupt", [[point, "newer"]], "destroyed"
    for point in ("after-update", "after-publish"):
        yield f"cool/{point}", "cool", [[point, "newer"]], "destroyed"
    for point, label in (
        ("after-rotate", "turnover"),
        ("after-control", "turnover"),
        ("after-republish", "turnover"),
        ("after-update", "requalify"),
    ):
        yield f"turnover/{point}@{label}", "none", [[point, label]], "destroyed"


def qualification(window, record, rate):
    required = ((2 * rate + 255) // 256) * 256
    assert window["required"] == window["credited"] == required and window["attempt"] == 9
    start = record["snapshot"]["observation"]["end"]
    assert window["start"] == start == window["baseline_end"] - 256
    facts = record_facts(record)
    for load, before in facts["power_bits"].items():
        after = window["baseline_power_bits"][load]
        for b, a, tau in zip(before, after, (0.005 / 2.5, 0.010), strict=True):
            expected = D.as_power(b) * math.exp(-256 / (rate * tau))
            assert math.isclose(D.as_power(a), expected, rel_tol=1e-13)
    return required


def restore(rate, key, source, result, record):
    """Fresh replacement. Only the survivor's decision selects the token."""
    new = region()
    out = {}
    try:
        with Child(sys.argv[1], [source, new]) as c:
            c.send("fresh", key=key, rate=rate, fds={"old": source, "new": new})
            boundary = record["snapshot"]["boundary"] if record else None
            if result["state"] == "complete":
                binding = (result["word"] >> 48) + 1
                held = c.ask(
                    "restore",
                    token=result["covers"],
                    boundary=boundary,
                    construct=True,
                    binding=binding,
                )
                assert held["held"] and held["covers"] == binding << 48
                live = live_facts(held["history"], held["veto"])
                out["retained"] = same(record_facts(record), live)
                out["engine_id"] = [boundary["engine"], held["history"]["boundary"]["engine"]]
                if held["veto"] or held["history"]["primary"]:
                    c.send("exit")
                    out["result"] = "held-restriction"
                else:
                    out["qualified_frames"] = qualification(c.ask("observe"), record, rate)
                    c.send("exit")
                    out["result"] = "clean"
            else:
                if record is None:
                    out["word_checked"] = "no-record"
                else:
                    checked = c.ask("restore", token=started(result["word"]), boundary=boundary)
                    out["word_checked"] = "denied" if checked == {"denied": True} else "restorable"
                    blind = c.ask("restore", token=record["covers"], boundary=boundary)
                    out["word_blind"] = "restorable" if blind.get("restorable") else "denied"
                c.send("exit")
                out["result"] = "denied"
            assert c.end(kill=False)["tasks_gone"]
    finally:
        os.close(new)
    return out


def trial(o, rows, name, variant, cuts, continuation):
    setup, registration, offer = D.check_trace(o, rows)
    samples = offer["samples"]
    fixture = "suspension:" + name
    key = D.digest([setup, registration, offer, fixture, {k: o[k] for k in D.KEY}])
    row = {k: o[k] for k in D.KEY} | dict(
        fixture="suspension", trial=name, variant=variant, cuts=cuts, continuation=continuation
    )
    row["scope"] = key
    n, e, s = region(), os.memfd_create("existing", os.MFD_ALLOW_SEALING), region()
    regions = [n]
    pending = [tuple(c) for c in cuts]
    turnover = any(label in ("turnover", "requalify") for _, label in pending)
    steps = [st for st in STEPS if turnover or st not in ("construct", "observe")]
    held, stops, successor = {}, [], False
    try:
        with Child(sys.argv[1], [n, e, s]) as c:
            held["retirement"] = c.ask(
                "old",
                key=key,
                rate=o["rate_hz"],
                fds={"n": n, "e": e, "s": s},
                frames=samples,
                variant=variant,
                cuts=cuts,
            )
            assert seal(e) == "sealed"
            killed = False
            for step in steps:
                if step == "workers-gone":
                    c.wait_single_task()
                kw = dict(key=key)
                if step == "construct":
                    kw |= dict(hold=True, binding=2)
                    regions.append(s)
                    successor = True
                c.send(step, **kw)
                while pending and pending[0][1] in STEPS[step]:
                    observed = c.observer()
                    assert tuple(observed["cut"]) == pending.pop(0)
                    # Survivor view during the stop. Never final while mapped.
                    kernel = dict(tasks=c.tasks(), seals=[seal(fd) for fd in regions])
                    chain = [
                        (read(fd), st == "sealed")
                        for fd, st in zip(regions, kernel["seals"], strict=True)
                    ]
                    provisional, _ = survey(chain, key)
                    provisional["visible"] = visible(chain)
                    stops.append(dict(observer_only=observed, kernel=kernel, survivor=provisional))
                    if continuation == "destroyed" or (
                        continuation == "resumed-destroyed" and not pending
                    ):
                        killed = True
                        break
                    os.kill(c.pid, signal.SIGCONT)
                if killed:
                    break
                if step == "exit":
                    break
                keep(held, step, c.reply())
            final = c.end(kill=killed)
            if killed:
                # A reply written before the stop was delivered. Nothing later.
                line = c.p.stdout.readline()
                if line:
                    keep(held, step, json.loads(line))
        assert not pending
        final["seals"] = [seal(fd) for fd in regions]
        chain = [(read(fd), st == "sealed") for fd, st in zip(regions, final["seals"], strict=True)]
        result, latest = survey(chain, key)
        result["visible"] = visible(chain)
        assert result["final"] == final["tasks_gone"] == True  # noqa: E712
        row["kernel"] = final
        row["stops"] = stops
        row["held_replies"] = sorted(held)
        row["candidate"] = result
        # Observer-only truth: the last private state the process could reach.
        if killed:
            last = stops[-1]["observer_only"]
            private = live_facts(last["private"], last["veto"])
        else:
            receipt = held["receipt"]
            private = live_facts(receipt["history"], receipt["veto"])
        if "receipt" in held:
            # The receipt names the original binding's record.
            receipt = held["receipt"]
            original, record = survey_one(*chain[0], key)
            row["receipt_consistent"] = dict(
                covers=receipt["covers"] == original.get("covers"),
                history=same(
                    record_facts(record),
                    live_facts(receipt["history"], receipt["veto"]),
                    PROTECTIVE + ("boundary",),
                ),
            )
        # Negative control: the latest intact record of the latest binding that has one.
        blind = None
        for raw, _ in reversed(chain):
            intact = [x for x in records(raw) if not x["torn"] and x["key"] == key]
            if intact:
                blind = max(intact, key=lambda x: x["publication"])
                break
        existing_raw = read(e)
        accepted = dict(
            candidate=(result["state"] == "complete", record_facts(latest)),
            word_blind=(blind is not None, record_facts(blind)),
        )
        for strict, label in ((True, "existing_strict"), (False, "existing_lenient")):
            state = existing(existing_raw, held, killed, strict, successor)
            row[label] = state
            _, veto, snapshot = json.loads(existing_raw)
            accepted[label] = (
                state == "accepted",
                record_facts(dict(veto=veto, snapshot=snapshot)),
            )
        row["word_blind"] = "accepted" if blind is not None else "no-record"
        row["observer_only"] = dict(
            private_boundary=private["boundary"],
            private_primary=private["primary"] is not None,
            verdicts={k: verdict(a, r, private) for k, (a, r) in accepted.items()},
            heat={k: heat_direction(r, private) for k, (_, r) in accepted.items()},
            boundary_equal={
                k: r is not None and r["boundary"] == private["boundary"]
                for k, (_, r) in accepted.items()
            },
        )
        row["restore"] = restore(o["rate_hz"], key, regions[result["source"]], result, latest)
    finally:
        for fd in (n, e, s):
            os.close(fd)
    return row


def main():
    if not __debug__:
        raise RuntimeError("comparison requires assertions")
    signal.signal(signal.SIGALRM, D.timeout)
    bases = []
    for o, rows in D.read_traces():
        if (o["case"], o["control"], o["retirement"], o["outcome"]) == (
            "manager",
            True,
            "cleared",
            "prefix17",
        ):
            bases.append((o, rows))
    assert sorted(o["rate_hz"] for o, _ in bases) == [44100, 48000]
    for o, rows in sorted(bases, key=lambda b: b[0]["rate_hz"]):
        for name, variant, cuts, continuation in trials():
            try:
                row = trial(o, rows, name, variant, cuts, continuation)
            except Exception:
                print(o["rate_hz"], name, file=sys.stderr)
                raise
            print(D.encode(row), flush=True)


if __name__ == "__main__":
    main()
