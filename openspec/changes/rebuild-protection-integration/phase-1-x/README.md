# X · Autonomous protected workload

**21 December 2026.** Both rates delivered useful, byte-matched PCM in a single short launch of
each profile. Native Watchdog opened the real protected graph before the supplied settled session.
The coordinating driver slept through service. The first combined attempt at **each** rate expired
during held observation. The [attempts](attempts.ndjson) include all 112 clean-build launches and
ten earlier development launches. These are demonstrations on a WSL2 host, with no availability,
timing or qualification result. The N100-A pilot and its verdicts stand unchanged.

## Reproduce from camilladsp-protected

Use the local sibling checkouts, Git objects and offline Cargo caches required by
[O](../phase-1-o/README.md) and [J/K](../../../../../CamillaWatchdog/evidence/phase-1-jk-2026-12-21/README.md).
Keep the extracted Backend catalog and FIR files at O's paths. Use host Python with PyYAML for
the comparison and the existing Buildroot host Python in [replay.py](replay.py) for supervision.
Use Linux with pidfds and the same Rust toolchain as the [manifest](manifest.json). Start with an
empty private directory. No device, service or scheduler setup.

```bash
set -eu
x=openspec/changes/rebuild-protection-integration/phase-1-x
work=$(mktemp -d /tmp/phase-1-x.XXXXXXXX)
export CARGO_NET_OFFLINE=true
for stage in baseline build logical project reference review; do
  python3 -B "$x/replay.py" "$work" "$stage"
done
python3 -B "$x/replay.py" "$work" launch
python3 -B "$x/replay.py" "$work" check
```

* `baseline` requires O at `defbb83528747e7f1952cd09d503fff314c547f6`. All 25 rows matched,
  including the ordinary v5 comparisons, installed graphs, gains, impulse checks and ten adverse
  cases per rate. It also runs the independent historical J/K replay. The six warm-up stops,
  one of four earlier host completions and six of eight joined completions remained as recorded,
  including the joined W unstable assessment and C retirement.
* `build` verifies the six sparse exports, frozen join, H host tree, O overlay and final X tree
  before using the unchanged host builder. The manifest binds both sets of graph and asset hashes,
  tools, role deltas, build, binaries, observers and requests. The complete X source tree hashes to
  `503240f52d2dd5bd442776259fe111bf16abb2ac7db248085df1886b4a7f56e7` using sorted JSON of
  relative path to SHA-256, excluding Git metadata. Executable hashes can depend on build paths.
* `logical` runs J's 66 reader and pulse controls on separate control builds and the two unsolicited
  ticket checks below. `project` streams the long input. `reference` runs four short ordinary
  comparisons in isolation. `review` reconstructs all archived X audio prefixes, including retired
  music, without launching participants. It cannot reconstruct old process interleavings.
* `launch` makes **one** fresh launch per selected case, retaining requests, roles, logs and
  summaries under `$work/attempts`. `check` replays every available attempt, including misses,
  and fails if a selected order was never reached. For example, append `48000-combined` or
  `44100-demand 48000-missed` to either command. A new launch has a fresh nonce and no prior
  credit. Do not combine intervals. A zero launcher exit alone establishes nothing.

## First obstruction and private changes

H's autonomous D requires HOLD on every block and has no command receiver. Simply attaching O's
worker also fails. HOLD publishes ticket 1 for [0,0), state 3. W expects 256 frames and consecutive
tickets. Omitting that ticket leaves a gap at ticket 2. Sending it unsolicited to the native reader
still gave `assessment discontinuity` and inhibition at both rates. There is no need to grant
playback to collect observation.

[roles.patch](roles.patch) applies only to the private J/K host export after O's peer patch and
workload. The following changes use the existing participant processes.

* **Buildroot** accepts a distinct `phase-1-x` plan and adds a one-way W to D socket. W and D start
  early by the duration of ceil(2 × rate / 256) + 4 blocks, rounded up to ns, plus 3 ms for setup.
  All barrier endpoints close before that start. The driver makes one blocking pidfd select until
  stop or first exit. It cannot renew, approve, feed blocks or read traces during service.
* **Watchdog** supplies the shared marker function and early start in its private timing library.
  [Opening](opening.rs) alone issues HOLD, OBSERVE and OPEN, with 10 ms command bounds and the
  earlier of O's 20 s fixture lease and launch stop. Only the exact solicited HOLD and OBSERVE
  setup tickets can complete empty at the bound floor. W acknowledges them separately, clears
  safe credit and checks each following contiguous assessment, guard, conversion and scripted
  progress record. D's private packet grows from 48 to 128 bytes to carry the observation and
  acceptance facts. Assessment and direct restriction remain separate pages. A cut withdraws D
  and retains H's mock assertion, P acknowledgement and terminal shutdown path.
* **CamillaDSP** uses [playback.rs](playback.rs) and [O's worker](../phase-1-o/workload.rs).
  It checks W, nonce, pipeline, reset, attempt, generation, floor and expiry. It rechecks deadlines
  through conversion and offers the exact immutable suffix to O's memory sink. The first admitted
  block is accepted in 17 and 239 frames. Keep that block outstanding through the next decision.
  Scripted drain retires completed offers and is reflected in the next reservation. There is no
  physical progress or independent custody. D duplicates its own history descriptors.
* **Backend** stops F before seeding the pipe on early shutdown. M produces the marked prepared
  pairs, B relays and F validates and writes actual bytes. Controller's native worker and renewal,
  mock Python and IPC sources are unchanged. C alone grants. The two 5 ms acquisitions retain
  their own +25 ms ends. First acceptance retains the 4 ms example budget from first commitment.
  Renderer and demand challenges remain independent at 50 ms, each with its original +300 ms end.
  Backend progress +10 ms, DSP discovery +10 ms, PCM +13 ms, assessment +30 ms and pulse limits
  remain separate. No extra polling, catch-up or replacement progress.

The first capture is scripted under inhibition. It uses O's short four-lane input through the
decisive and following blocks, even for the later music-only profile. HOLD covers [0,256).
OBSERVE records ticket 4 at 512 with zero credit. W checks every subsequent PRE_RELEASE block
while held and checks the decisive block under that same treatment. The next block is NORMAL.
Only then may H use its supplied settlement. The renderer item, optical support, two source
acquisitions, device clock, route, prior pulse, mock GPIO, inhibition and amplifier state depend
on fixture facts. No real receiver, USB, PCM handle, amplifier, Python hardware check or
independent ARM_OUTPUT was exercised. In-flight work at withdrawal can finish.

## Continuous host results

Each row spans one startup, one 90 ms warm-up and one 720 ms measurement. Frames are zero-based
with exclusive ends. Four signed S32_LE lanes enter the single-thread engine in blocks of 256.
The original 44.1 kHz graph uses seven FIR applications and 52 partitions. At 48 kHz seven LR4
applications use 14 biquads. The final guard covers all 24 S24_3_LE lanes. Lanes 5–23 stayed zero.

| Hz | Profile and nonce prefix | Held zeros | Accepted | Nonzero | Measured music | Measured optical |
|---:|---|---:|---:|---:|---:|---:|
| 44,100 | combined 6c90146a | 88,832 | 36,608 | 36,608 | 31,752 | 31,752 |
| 44,100 | music c201644a | 88,832 | 36,608 | 36,604 | 31,752 | 0 |
| 48,000 | combined e7e6fc6b | 96,512 | 39,680 | 39,680 | 34,560 | 34,560 |
| 48,000 | music 7fe84963 | 96,512 | 39,680 | 39,680 | 34,560 | 0 |

* Credited frames were 88,320 / 96,000. OPEN starts at 88,832 / 96,512 and NORMAL at
  89,088 / 96,768. D processed through 125,440 / 136,192. Accepted includes those two blocks and
  F's quiet 256-frame bootstrap. None of the three earns source credit. Each launch completed
  15 renderer and 15 demand renewals, 14 each during measurement, and 16 witnessed pulses.
* The scheduled aggregate through warm-up and rounded tail spans 35,840 / 38,912 frames. Play
  is due at +30 ms. Music joins at 1,536, reaching 34,304 / 37,376. Only the music marker changes
  at source frame 16,421, offset 37 within its block. Optical continues from aggregate frame zero
  in combined. This models one track transition inside the prepared stream. Item selection,
  decoding and a new Controller request for a second item remain outside X.
* [compare.py](compare.py) reconstructs the signed pairs independently, inserts the original
  prelude and quiet block, and runs O's ordinary v5 pipeline with continuous filter history.
  Main starts requested at +3 dB and applied at 0. Shift O's ordered changes at blocks 272, 304
  and 368 relative to OPEN forward by 256 blocks to 16, 48 and 112. Aux requests ramp down, then
  up through their clamps. The downward Main ramp starts before the end. O separately covers
  mute, reversal and requalification. No concurrent control writes.
* Apply the independently derived opening frame to ordinary packed bytes. Compare exact zeros
  before it and the original bytes after it, including latency, intentional zeros and residual
  decay. Exclude the unsubmitted fault block. No input, candidate, Main gain or PCM digest
  differed. Four completely zero frames after admission at 44.1 kHz music are also zero in v5.
  In a disposable copy a changed byte on lane 2 at OPEN +37 failed the 44.1 kHz comparison.
  A changed ordinary byte immediately before the 48 kHz opening was correctly excluded.
  A digest mismatch identifies the stream and prefix, requiring a focused replay to locate a byte.

## Restrictions and retained failures

| Control | 44,100 Hz | 48,000 Hz | Required observation |
|---|---:|---:|---|
| decisive | 88,869 | 96,549 | Lane 0 peak at +37, no signal accepted |
| peak / missed | 89,125 | 96,805 | Peak after 256 accepted, no new conversion |
| missing | 89,088 | 96,768 | Detector end after discard with lane 23 absent and peak retained |
| corrupt | 89,088 | 96,768 | Prior authorization end after conversion refusal |
| stale | 89,344 | 97,024 | Authorized end including the refused offer |

All later injections consume input through 89,344 / 97,024. The first 256 frames remain accepted
and outstanding. Stale leaves 512 potentially exposed, including 256 never accepted. For corrupt
and stale, the published assessment still records Candidate with a clear restriction. The newer
direct integrity restriction wins. W retained D's exact ticket and effective cut. For missed,
there was no wake hint. W admitted the trip 4,553,962 / 4,828,078 ns after the direct cut, before
the prior guard limit. These are individual host observations.

* F's partial control preserved [0,17) and [17,256), one duplicate and continuous optical.
  All 715 / 720 W service observations before the source window showed inhibition and
  revision zero, including observations after the OPEN receipt.
  A stalled publisher expired exactly at the last confirmed lower bound +10 ms. With C's
  assertion withheld, demand expired at issue +300 ms with one terminal revision. Music ended
  at source 13,056 / 14,336. Measured music was 10,623 / 11,552 and optical 15,876 / 17,280.
  The reference silences music from F's exact retired cursor and keeps optical and filter state.
  The earlier 48 kHz demand attempt 009 also retired music but later cut on unresolved progress.
* The first combined attempts accepted zero. At 44.1 kHz W had credited 42,752 frames when
  guard expired at 31575565529134 ns. Assertion was requested at 31575579456548. At 48 kHz
  the corresponding values were 38,656, 31615161756822 and 31615170944931. D had already
  processed 44,544 / 40,192 held frames by shutdown. No later read moves those cuts.
* Of 29 / 83 launches, 12 per rate reached their named order, including expected refusals and
  invalid overflow. The remaining 17 / 71 are misses. W recorded unstable assessment on 2 / 36
  misses. Other early cuts include changed assessment evidence, missed pulse submission and
  lost progress. Music attempts 001 / 014 completed H's audio window without the final pulse
  witness. X gives neither credit for the full exchange.
* Summary mode keeps bounded counts, maxima, first failure and six running SHA-256 streams.
  Detail is capped at 4,096 per role. The overflow control gives F two slots. It lost 903 / 958
  records in the two reached cases. All ten overflow launches were invalid, losing 1,899 records
  in total. Other final launches lost none. Trace export occurs after service.

Development launch 1 reused a cached held-only D, which refused the new channel before service.
Rebuilding exposed two independently linked serde_json types. Only setup and shutdown bridge
them as JSON. In 3 and 5 F tried to seed after an early cut and hit a broken pipe. Those three
launches lack complete reap evidence. Development 9 completed at 48 kHz. All ten are excluded
from X results. The final build used fresh targets. Every final launch recorded reap. There was
no target state to restore.

The compact records use absolute CLOCK_MONOTONIC ns. `first` is the first reporting role, reason
and time. `cut` is W's effective time and cause. `progress` holds the previous progress end,
assertion request, mock high and music cut. `counts` gives measured renderer and demand renewals,
music and optical frames. `demand` records issue, intent observation, check, acceptance and expiry.
`renderer` records the last issue, acceptance and intent's renderer limit. `inhibited` gives
count, first and last time. `prefix` gives F's two source cursors. `attempts` counts attempted detail
records. `high_us` gives the largest recorded span per owner in whole microseconds.
`artifacts` binds the sorted original path and hash index. `ranges` binds the six hashes in
manifest order on misses. Development and raw traces are outside closed replay. Build-time
and later comparison script hashes differ because the final check also requires the last pulse
witness and compares interrupted prefixes. The participant tree is identical across final launches.

## Logical stream and remaining proof

[Projection](playback.rs) streams O's combined generator once per rate, independently checks
every marker and runs the graph, guard, history and verified held conversion on full blocks.
Only the range hashes and frame counts split at the two cuts. Music changes at 210 s +37 frames.

| Hz | Change | Warm-up | Measured | Generated tail | Blocks | Assessed through |
|---:|---:|---:|---:|---:|---:|---:|
| 44,100 | 9,261,037 | 2,646,000 | 13,230,000 | 96 | 62,016 | 15,876,096 |
| 48,000 | 10,080,037 | 2,880,000 | 14,400,000 | 0 | 67,500 | 17,280,000 |

At 44.1 kHz warm-up ends 240 frames into a block. All three ranges matched O. This uses a logical
clock, no OPEN, no autonomous long-session authority and no elapsed-time credit. The next proof
needs continuous W authority beyond the fixture cap and independently paced sources through the
whole interval and retirement.

The [N100 comparison](../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/n100-timing.md)
requires separate authorization and a bare-metal development boot. A runnable pre-round image
doing the same protected work is still missing. Match image inputs, userspace, installed graphs,
assets, gains, sources, cuts, placements, IRQs, temperature, observer, subscriptions and actual
device work. Establish variation with three loaded 300 s combined reference repeats. Agree loads,
repeatability, CPU, wake and queue ceilings and margins before scoring. Alternate fresh matched
pairs unloaded and with the specified three workers. Require complete traces, per-thread
schedstat, CPU PSI, IRQs, XRUNs, useful frames and missed releases. Measure observer cost
separately. Keep component-only results separate from whole-image totals.

WP1, WD-0D, DSP 2.6, Backend 4B/4C, iteration 5, physical B-P0 and B-P1b remain blocked.
