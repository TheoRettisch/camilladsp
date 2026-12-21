# Power history v3 verification

Linux x86-64, binary64 detector, 24 lanes and 256 frames per block. The
[integration handoff](../rebuild-protection-integration/START-HERE.md#power-history-v3)
describes the current plan. The [historical comparisons][replay] use explicit
`Historical` and `Corrected` plans. All 66 trace rows matched the two archived runs,
including the terminal power words. The v2 rate-switch test still trips at frame 768
in both directions, transfers the incident and refuses a stale reset.

## Device-free engine

Run `cargo test --lib protection::`. The [closed-form cases](design.md#independent-regression-calculations)
use exclusive block ends. With 0.18 FS held at either fixed rate, v3 vetoes from frame 256
and trips at 768. Both retained powers stay zero. Retirement at 256 and same-boot restore
at 512 restart the preview. The cold return still vetoes but never trips.

| Start and return rate | Cold short preview | Warm retained short | Warm retained long | Warm short preview |
| --- | ---: | ---: | ---: | ---: |
| 44,100 Hz | 0.00437677 | 0.00577507 | 0.00059271 | 0.01095221 |
| 48,000 Hz | 0.00404438 | 0.00531825 | 0.00054468 | 0.01015925 |

The warm runs carry one normal 0.32 FS block through a quiet held block at the other
rate. The 0.21 FS return trips short power on `tw_l`, lane 0, at frame 768. Neither
estimate changes during either held block.

At 48 kHz, eight 0.5 FS blocks trip at frame 2,048. After 224 ms of held silence v2
accepts reset at 0.00596474. V3 retains 0.01044231 through extended HOLD. Verified off
time of 554 ms leaves 0.00600064 and blocks reset. At 555 ms the estimate is 0.00599464.
The incident remains latched until exact reset and the new baseline stays held.

## Managed peer

Use the [peer inputs and scorer][peer] with the current sources. In the turnover case,
the final 256-frame quiet block is preempted. Check decay through the 1,792 authorized
frames and keep the conservative bound of 2,048 possible updates. Apply this correction
to the scorer in memory. Reserve the original manifest and byte comparison for the recorded
working revision. The peer uses memory endpoints, a logical clock and supplied off intervals.
These runs give no device, physical inhibition or deadline qualification.

```bash
set -eo pipefail
h=openspec/changes/rebuild-protection-integration/independent-withdrawal
mkdir -p target/review-v3
sed 's|target/d-peer|target/review-v3/d-peer|g' "$h/build-peer.sh" | bash
sed -e 's|target/d-peer|target/review-v3/d-peer|g' \
    -e 's/Decimal(frames - 17)/Decimal(body["backlog"] - 17)/' "$h/verify-peer.py" |
  python3 -B - >target/review-v3/observations.ndjson
```

The scorer passed 73 runs and 219 observations per rate. It exercised interrupted OPEN,
denied offers, 17/0/239-frame writes, reset and immediate retrip, and turnover under HOLD.
The supplied 50 ms interval compensated 2,048 possible normal updates once, with zero
cooling. A one-nanosecond shortfall and unknown coverage both failed. The two
non-contiguous range closures were expected.

Separate warm-opening checks started each speaker at 0.00999 short and 0.002 long.
At both rates the retained record reported `SeparatePower`. Preemption and corrupt conversion
on quiet OPEN and during playback left both powers unchanged in the held record with zero credit.
A marginal veto kept the increases on the driven lane and the floor on the quiet lane. A successful
quiet OPEN and the following music block matched normal speaker updates.

To capture the opening records with the same launcher, continue in the same shell.

```bash
python3 -B - "$h" >target/review-v3/opening.ndjson <<'PY'
import importlib, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
v = importlib.import_module("verify-peer")
v.EXE = Path("target/review-v3/d-peer").resolve()
v.DRIVER = Path("target/review-v3/opening-driver.ndjson")
for rate in (44100, 48000):
    for fault in ("preempt", "corrupt"):
        with v.peer(rate) as p:
            p.local("warm")
            opened = p.open("quiet")
            p.local("offer", count=256)
            denied = p.local("block", "denied", input="quiet", inject=fault)
            with v.retained(p) as files:
                body = v.snapshot(files, denied["ticket"])
            assert denied["held"] and not body["signal"] and not denied["credit"]
            assert body["saved"]["observation"]["context"] == "PreRelease"
            loads = [load for load in body["saved"]["loads"] if load["short"]]
            assert [(load["short"]["value"], load["long"]["value"]) for load in loads] == [
                (v.real(short), v.real(long)) for _, short, long, *_ in opened["power"]
            ]
    for case in ("preempt", "corrupt", "marginal", "quiet"):
        with v.peer(rate) as p:
            p.local("warm")
            p.qualify()
            p.control("open")
            stimulus = "marginal" if case == "marginal" else "quiet"
            r = p.local("block", "ok" if case == "quiet" else "denied", input=stimulus, inject=case)
            with v.retained(p) as files:
                saved = v.snapshot(files, r["ticket"])["saved"]
            print(v.compact(dict(rate=rate, case=case, revision=saved["revision"],
                                 power=r["power"], context=r["context"], signal=r["signal"],
                                 held=r["held"], credit=r["credit"])))
PY
```

SHA-256 for this run under `target/review-v3/` follows.

```text
dab551a0d093c1b1ee6aa6047c2bf47ab4a17cf1fcad37ef71e8b05a9163b166  d-peer
4b7a60fd0aabb809205b0443d0c0c0a406693661c5e5d9aacfb8f488401f149b  observations.ndjson
a018a143e2c0715aab16c37b00180e5abbe8bf5850d72ab65e0c463e59211673  opening.ndjson
```

[replay]: ../rebuild-protection-integration/standalone.md#detector-comparison
[peer]: ../rebuild-protection-integration/independent-withdrawal/peer.md#reproduce-from-working-sources
