# Reading the B prototype

[Replay driver](run.py) · [D codec](dsp.py) · [Rust publisher](capture.rs) ·
[Engine and probe patch](engine.patch) · [W companion addition](endpoint.py) ·
[Admission](admission.py) · [Fault injection](faults.py) · [Expectations](expected.json) ·
[Independent comparison](score.py)

## Inputs and ownership

Extract [originals](originals.tar.xz) under a clean DSP export to recover the exact ignored
Cargo.lock and the untracked protocol-3, phase-1-incidents and phase-1-exchange directories.
[Replay](replay.sh) exports the pinned Watchdog tree independently and installs endpoint.py
only beside its scratch decoder. It verifies all five inner manifests and the selected current
[source hashes](sources.sha256). The previous reference runner supplies its own expectations
after historical captures. New actors never import the new scorer or expected file.

The [driver inputs](inputs.json) extend the archived DSP incident inputs and W protocol inputs.
Binding 1 uses the parity profile, 2 the original mixed plan, 3 short power only, 4 signed DC
and 5 two tweeters plus sub power. W derives its own catalog and windows, checks versioned sites,
lane, effective frames and required window before entry. The catalogs assume the approved
thresholds and calibration for these fixture names. No signed live identity, real principal,
executable authentication or physical proof is inferred. Incarnation 1 and boot b1/n1 are
scoped to one private trial. Replacement uses incarnation 2. Initial pipeline, backend, reset,
owner, attempt, policy and edit are 2, 3, 4, 7, 8, 9 and 10. The private pipe pair fixes the
single W peer. Session, owner and plan authentication still need native review.

## Reading the artifacts

* [Events](capture/events.ndjson) has role, binding [plan, incarnation, pipeline, backend],
  original case, variant, rate, event and disposition. Group by rate, case and variant.
  On events and wire rows, `producer_attempt` follows D at application and `observer_attempt`
  follows W on accepted receipt. A snapshot is W's last known state. Raw engine reset 0 → 1
  is mapped to session 4 → 5. W credit counts only eligible OBSERVE blocks, independently of
  local NORMAL observations. In the scripts `off` means continuous independent inhibition,
  confirmed protective mute and settled prerequisites supplied by the fixture. The explicit
  cooling intervals alone supply decay credit. `proof` means a scripted fresh proof input.
* Each observed decision came from the running actor. All event times and observation brackets
  are modeled integer ns, with zero modeled uncertainty. Delivery times, short store brackets,
  external facts, return counts, SIGSTOP scheduling point and negative conditions are inputs.
  A null field has no such observation. The actual Loopback acceptance instant is unknown within
  the inclusive call bracket. Do not combine scripted times and host timings. The marker case
  supplies an original input range, independent DSP spans and an output cursor starting at 8192.
  The hidden-loss rows are isolated opportunities at the same cursor. The actor sees no script
  verdict. Its guard sees only the samples and injected shape.
* `xz -dc capture/wire.ndjson.xz` yields JSON lines. Each numbered W exchange has a stimulus
  and a reply. For command events the W reply is the request hex or denial. For packet events
  `stimulus.raw` is D hex. The W reply gives its independent interpretation. Inspect `lost`
  for deliberately undelivered results, `retained` for captured shared records after W reads
  and `pcm` for each converter control or sink offer in order. The latter two are recorder
  copies. No second full incident travels to W. Raw primary bytes including stamps are in the
  trip event. `inject` forces the early command or a deliberately incomplete serializer control.
  The scorer joins TRIP and RESULT to events in order and checks retained digests and primary
  stamps. In `trip-first` it also substitutes attempt 8 separately for the retrip producer
  and the accepted RESET observer. Both substitutions must fail the comparison.
* [44.1 kHz](capture/44100.page) and [48 kHz](capture/48000.page) retain the entire memory
  image of the first mixed incident. [Faults](capture/faults.ndjson) uses separate private
  copies seeded with the matching primary and frontier to isolate decoder failures. The
  supplied record prefix and head or altered power packet are hex and integers. The nine-site
  extent and 128-onset controls are constructed, with no assertion of physical reachability.
  A duplicate member, bad site, wrong generation or time, count, checksum, stamp, head or
  independent extent conflict must prevent verification. A coordinated false producer can
  defeat self-consistency checks. These are corruption controls only.

## Provisional byte layout

Words are little-endian u64. No native struct padding. The transport wraps raw bytes in hex
on private pipes. [W](endpoint.py) uses the pinned W decoder's word writer and checks. It
imports no D implementation. D uses the previous DSP packing helpers. The two sides agree
on the following experimental subset. Sequence space is per direction. Each ordinary command
has one terminal result. Absence, wrong echo, wrong order or equality at resolution is critical.

| Words | Contents |
|---|---|
| 0–15 | B3TRIAL1, layout 1, protection 3, kind, byte length, zero, incarnation, rate, sequence, binding, inhibition period, restriction, operation, source, produced, exclusive end |
| COMMAND 1 | Verb 1 HOLD, 2 OBSERVE, 3 OPEN or 4 RESET, reset, attempt, requested floor, resolve end, hold revision, observation revision, token, 32-byte target digest |
| RESULT 2 | Verb, reason, old reset, new reset, attempt, requested floor, actual boundary, held, hold and observation revisions, SHA-256 of exact command |
| PROGRESS 3 | Reset, attempt, first, exclusive end, mode (observe, held or verified protective mute), veto/invalid flags, lane mask, observation revision |
| POWER 6 | Reset, attempt, frame, engine eligibility, pair count, then speaker and binary64 short and long estimates per load |

Reason 0 means APPLIED. Rejections distinguish trip 1, unavailable 2, expired 3, wrong set 4,
competition or broken prerequisites 5 and ineligible 6. W checks receipt before submission +30 ms.
Word 15 caps OPEN application at the earlier of submission +10 ms and the last qualifying
processing source +30 ms. RESET application ends at the earlier of submission +30 ms and
the eligible power source +30 ms. D independently limits both at command acceptance. Later
progress or another reading cannot extend the command. Word 20 retains the resolution end.
Trip expiry stays at the original source +20 ms. D and W hash
the inhibition period followed by every outstanding committed report in order, from stamp through
checksum. The digest excludes later held position. W checks those intervening spans independently
and D compares the saved engine incident again at the actual boundary.

The 69632-byte memfd has one 4096-byte header and four 16384-byte append-only slots. Size is
sealed before Rust maps it. The launcher seals future writes, passes a read-only descriptor to W
and retains only read access. W tries and fails to map writable. Rust initializes all cells and
uses sequentially consistent atomic words. W reads a stable image between stamp checks and
rechecks the head. Observation is serialized in this prototype. The Python reader supplies no
proof of native concurrent atomic ordering. There is no reuse, rollover, wait for a reader,
per-block report or worker queue on the detector path.

* Header words 0–8 give B3RETAIN, version, extent, stride, capacity, producer, incarnation,
  binding and rate. Words 16, 24 and 32 are committed head, newest restriction and sticky loss.
  Word 40+n holds the separately committed extent in members. A fifth report sets loss without
  overwriting the first four. The signal slot is independent of report completion within its row.
* Slot n starts at byte 4096 + (n−1) × 16384. Word 0 changes from 2n−1 to 2n at commit. Word 1
  independently publishes 2n for the primary. Words 2–14 give magic, incarnation, binding, rate,
  pipeline, backend, reset, attempt, generation, first frame, end, source and UINT64_MAX pending.
  Words 15–20 give reason, speaker, lane, polarity, diagnostic frame and generation. Words 21–22
  are final count and complete flag. Entries start at word 23 in speaker then reason order.
* Each entry contains the six primary fields then first onset, latest onset, count and active
  flag. For peak, excursion and model domain the diagnostic identifies the first hit. A hit
  continuing from the preceding sample cannot count as a fresh onset. A final-sample onset
  must end active. A diagnostic before the first onset needs an earlier active report for the
  same site, reset and attempt, plus room for clearance and a new rise. It must start the block
  unless a model-domain violation skipped the initial travel evaluations.
  Signed DC uses 10/1 and 11/2 for reason/tag. The other signal reasons use tag 0.
  Speaker order is mid_l, mid_r, sub_a, sub_b, tw_l, tw_r. A final word folds words 2 through
  the last member with XOR and multiply modulo 2^64. Seven entries take 752 bytes, nine take 912,
  and the full 133-entry reserve takes 10832. The 256-sample fixture caps onsets at 128.
  Any unsupported count denies recovery. Candidate-level occurrence summaries do not encode
  every intermediate sample or every later clearance. A complete current report and the live
  restrictions are both required.

## Work and checks

The retained [probe identity](capture/binary.sha256) and [work samples](capture/cost.ndjson)
belong to the replay with 81 scenarios and 22 injected checks per rate. Rebuilds record their
own. Host measurements cover debug probe calls, JSON serialization, copies, scheduling and
occasional FIR work. For the 364 selected calls per rate the maxima were 7516897 / 6459184 ns.
These include very different paths. The driver used 3.861721 user and 1.388286 system seconds.
Its children used 25.399722 and 2.828354. Voluntary/involuntary switches were 90709/9 and
90019/149 respectively. Wake attribution, worst-case scheduling, urgent capacity under bursts,
independent expiry, continuous actuator service and physical uncertainty remain unmeasured.

On the original unmodified export, workspace formatting, all-target all-feature Clippy and
tests completed, 361 engine and 48 schema tests. Formatting check passed. The separate
`cargo clippy --workspace -- -D warnings` stopped at two existing DeviceIter deprecations
in src/alsa_backend/utils.rs lines 20 and 105. Later CI variants were not run. No production
sample math, feature, schema or ALSA path changed. The patched export passed
`cargo test --frozen --lib protection::` (39 tests). Ruff passed on the six Python files.
A fresh scratch rebuild compared the deterministic artifacts byte-for-byte, including the
paired historical results. Binary identity and host cost are deliberately run-specific.
