# Phase 1 O · Retained Carmilla processing in memory

21 December 2026 · [Assignment](../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/implementation/O.md)
· [Tasks 4.2–4.4](../tasks.md#4-require-managed-protection-for-every-playback-graph)
· [Compact results](results.ndjson)

**Use this pair for a separate processing comparison. Keep N100-A unchanged.** Both rates
produced useful, bit-identical admitted audio through the private managed peer. All ten fault
and refusal cases per rate withheld the affected block and the next one. Two distinctions
matter for reconciliation. Discard stops the detector cursor while input advances. A conversion
or offer failure can set a restriction after the retained detector record was published.

## Replay

From the DSP root on x86-64 Linux, with the local extraction, Git history in this checkout and
`../CarmillaIPC`, cached crates, GNU tar, patch, Python 3.14.4, PyYAML 6.0.3 and Rust/Cargo 1.97.1.
The comparison ran on the WSL i3-12300 host. Compare fingerprints on an equivalent build and
CPU. FFT dispatch can differ elsewhere. Always require exact candidate parity within a pair.

```bash
set -euo pipefail
p=openspec/changes/rebuild-protection-integration/phase-1-o
python3 -B "$p/replay.py" | cmp - "$p/results.ndjson"
```

[Replay](replay.py) checks the catalog, YAML and raw bytes before building. It exports both
revisions, reads only Cargo.lock from the [retained archive](../phase-1-b/originals.tar.xz),
checks its hash, builds IPC separately and runs one ignored libtest per export and rate.
Both use `cargo rustc --frozen --lib --profile test --features serde_json/float_roundtrip`
with debug info off and distinct targets. Only the peer gets `--cfg carmilla_peer` and the
private IPC rlib. No endpoint registration. The upstream pin emits two existing DeviceIter
deprecation warnings with ALSA 0.12.2. The protected build denies warnings. The driver removes
its temporary exports, raw samples and traces. The 25 rows retain revisions, replay source hashes,
bindings, controls, counts, checksums and adverse results. No target state to restore.

The two clean builds using the local and archived copies of the same lock reproduced all 24
graph and result rows. The header records the final driver hash. Workspace formatting, Clippy
and Linux checks ran in a separate pinned export. Default, PipeWire and debug with secure
WebSocket each passed 364 engine and 48 schema tests. The one excluded test opens the ALSA
null PCM. The f32 comparison passed 361 and 48, threaded rejection passed two graph tests and
the WebSocket documentation checks passed. The retained playback comparison requires f64.

* DSP `8c2624800a6a0c052a46d225b61d11ecb9fcd2ce`, IPC `2268d29c877cdde8eb495b05993c0756568b6977`.
  [Peer delta](peer.patch) applies only to the exported test peer. It replaces the toy graph,
  adds read-only observations, injects faults and exercises the existing zero conversion while
  held and observing. [Workload](workload.rs) calls the peer's own commands, reservation,
  assessment, publication, authorization and memory offer. No runtime source change.
* Ordinary beta 3 `49ffe5be49fa49e1506fc081abeb7537e7a8169d` runs the [reference](reference.rs)
  as a child of its unmodified processing implementation. It validates the ordinary steps, reads
  its own filters with an initially empty cache, decodes signed Q31 independently and runs
  `Pipeline::process_chunk` and upstream S24_3_LE conversion. Only this offline computation
  omits the guard. It opens no devices and supplies no input or decisions to the peer.
* The [migration](../migration.md#inputs-and-comparison) uses the 13 December extraction at
  Backend HEAD `e07a33f73e24b896a7a4e83745d71b3d6d543acd`. The catalog names historical
  `591af6d` and protocol 2. Watchdog instructions at `75eb367711d64c697cf6149bb7100aab7bed7199`
  and decision register SHA-256 `cebe2ceeae848146abcf2a96508581894a8053cb6462e470ccb66a9db624ea6b`.
  Existing graph-validation and suspension work excluded.

## Processing and identity

| Hz | Original YAML | Managed input | Installed in memory | Original profile | Crossovers per block |
|---|---|---|---|---|---|
| 44,100 | 899e3937 | 2881ca0c | 5006e8b7 | 697aec9f | 7 FIR uses, 52 partitions |
| 48,000 | bd63a2db | 6d8cb7aa | 4c536647 | 22500810 | 7 LR4 uses, 14 biquads |

Prefixes identify SHA-256 values in the results. The 44.1 kHz filenames are scratch-relative
`coeffs/44100/*.raw`, hence the change from the [earlier replay](../graph-validation.md#replay-the-retained-pair).
The workload compares every validated F64_LE word against the verified copy. It transforms
`mid_hp` and `sub_lp` (4096 taps each), `mid_lp` and `tweeter_hp` (256 each) from those impulses
before startup. The 48 kHz graph has no file filters. Its order-four Linkwitz-Riley high/low
pairs cross at 80 and 3000 Hz. The counts above follow the retained channel mappings.

The installed digest covers the validated graph, filter names in the prepared cache, resolved
targets, versions and effective window. The separate scope binding includes the original and
migrated identities and FIR hashes. Neither is an approved deployment identity. GraphId is local
to one process. The healthy case is run 1. Each control has a fresh worker, run number, nonce
and history. Even a rejected FIR swap can consume a preparation ID.

* Four S32_LE lanes in 256-frame blocks. Main precedes Aux2 music gain and Aux3 duck on 0/1
  and Aux4 optical trim on 2/3. Two mixers sum 0.1 music and 0.05 optical per side, then fan out
  to high L/R on 0/1, mid L/R on 2/3 and half each to mono bass on 4. Bass gets 0.25 before
  Aux1. Other trims are unity, delays zero. All 24 S24_3_LE lanes reach the guard.
* Native binary64 processing, one processing thread, no Rayon pool, queue limit 4, nominal rate,
  no resampler or adjustment, target 768. Capture, processing, playback and supervisor use the
  existing barrier. The private playback queue has only the guard as recipient. Standard ALSA
  admission checks supplied direct playback geometry of 128/4096. No PCM handle or hardware
  observation. The protected sink alone verifies signed Q31 truncation and the high three
  little-endian bytes of every sample before authorization.
* Independent parity inventory checked against each catalog. Both require peak v1 at −0.5 dBFS
  and frozen v1 at −70 dBFS floor, 0.25 dB crest tolerance, 0.05 dB quantum and 2 s on
  tw_l/tw_r only. No required kinds for mid_l/mid_r or sub_a/sub_b sharing lane 4. Corrected
  plan, placeholder calibration ID 1. No supplemental policy, calibrated power, LF or excursion
  model, activity approval or verification of physical routing.

## Comparison

Zero-based frames. The healthy replay checks one engine result, 24-lane assessment, retained
history and conversion per block. Only admitted blocks reach the memory sink's offer. Each
initial opening's first NORMAL block is accepted in 17 and 239 frames. Other offers
complete in one step. Consumption is supplied. The caller checks publication coverage every
block and reads back the matching span and decision from the retained pages at both openings.

| Observation | 44,100 Hz | 48,000 Hz |
|---|---:|---:|
| Blocks / frames assessed through | 1,405 / 359,680 | 1,465 / 375,040 |
| Required credited frames after baseline | 88,320 | 96,000 |
| First OPEN / next NORMAL / second OPEN | 88,832 / 89,088 / 314,624 | 96,512 / 96,768 / 329,984 |
| PRE_RELEASE blocks held / admitted | 693 / 2 | 753 / 2 |
| NORMAL blocks held / admitted | 171 / 539 | 165 / 545 |
| Containment frames / admitted frames | 221,184 / 138,496 | 235,008 / 140,032 |
| Admitted frames with nonzero PCM | 106,386 | 108,697 |
| Nonzero with continuous markers, excluding impulse and decay interval | 97,531 | 99,061 |
| Maximum independent impulse error, full scale | 2.75e−18 or less | 1.03e−15 or less |
| First divergent candidate or PCM byte | none | none |

Every binary64 word must match the ordinary result exactly, including held candidates observed
only in private scratch. Compare the bound result separately against either the unchanged
candidate or all zeros. Require zero clipped samples and byte-exact PCM after packing. The
`accepted` hash includes only memory acceptances. `output.s24` interleaves those blocks with
verified containment silence. Lanes 5–23 must be zero throughout. A silent run fails.

The independent impulse calculation uses direct time-domain convolution of the two mid filters
or two Butterworth sections per LR4 in direct form I. It checks signs, sides, scales, shared
bass and offsets across 8192 frames per source. Only this alternative arithmetic gets absolute
tolerance 2⁻³⁸ full scale, allowing binary64 summation order and residual decay within 1/32768
of one packed LSB. Disposable one-bit changes failed at the intended first difference, lane 2
frame 89,125 in the 44.1 kHz reference and lane 23 frame 96,805 in the 48 kHz packed copy.

The [markers](stimulus.rs) use distinct signed bounded sequences. Relative to the first OPEN,
impulses occur 37 frames into blocks 32, 64, 96 and 128. Blocks 150–175 must pack to silence.
Music alone starts at 176, optical alone at 208, combined at 240. Only music changes seed at
block 350 frame 37. The continuous run spans the longest 4351-tap cascade.

Main starts requested at +3 dB and applied at 0. Aux1–4 ramp down, then requests of +18, +12,
+6 and +6 settle at +12, +6, 0 and 0 dB. Main ramps to −6, fades toward mute for eight blocks
and reverses. Admission closes on the first opening block. After requalification and OPEN,
the full 400 ms fade runs for 69 or 75 blocks, then HOLD, a muted change to −12 and unmute.
Aux ramps use 150 ms. Every Main gain or ramp endpoint carried through both mixers agrees with
the upstream fader. Muted and opening blocks earn zero credit. No concurrent control writes.

## Restrictions and remaining work

* Simulated W alone issues HOLD, OBSERVE and OPEN. The logical clock is the input frame offset
  divided by rate in ns. HOLD supplies a 20 s fixture lease. Commands and offers run at block
  boundaries with no elapsed work charge. Readiness alone keeps output held. OPEN checks its
  own candidate under PRE_RELEASE. The next block starts NORMAL. Supplied custody duplicates
  the page descriptors in-process. No renderer, optical conversion, actuator, live service,
  independent custodian, hardware consumption, grant, command transport or timing evidence.
* The bounded mix cannot reach the peak threshold here. Inject 0.99 on final lane 0 at offset 37.
  The decisive trip is at 88,869 / 96,549. The later trip at 89,381 / 97,061 leaves the previous
  256 accepted frames outstanding with exclusive end 89,344 / 97,024. No conversion of the
  tripping or following block. The peer serializes offers, so an outstanding software suffix
  across a new assessment remains untested.
* Remove lane 23 alongside the peak. Coverage restricts first, the completed diagnosis retains
  Peak on tw_l and Coverage, and the block is discarded. A ragged lane and a short valid span
  also discard. NaN at offset 2 and overflow on lane 23 give incomplete, zeroed blocks. No
  in-place reset eligibility. A missing peak policy and a same-size swapped FIR fail preparation
  before replacement, both while open and after a latched incomplete assessment.
* The first 44.1 kHz investigation stopped on the next reservation after Discard. Input advanced
  to 89,600 but the detector reserved 89,344 again. At 48 kHz the pair is 97,280 and 97,024.
  The replay records both positions and requires continued containment. Do not infer input
  continuity from that ticket. The old assertion used one cursor for both. The initial peer
  patch and workload had SHA-256 prefixes `e2e232fd` and `39c59436`. Reproduce with
  `missing`, `ragged` or `short` and compare `following.input` with `following.reserved`.
* A foreign pipeline on OPEN stays held. A corrupted conversion and a stale ticket at offer
  each deny acceptance. The earlier assessment record can still say Candidate with a clear
  restriction. The direct page now reports integrity loss and restoration rejects the record.
  `backlog` counts potential exposure, including the authorized but refused block for `stale`.
  Neither a candidate decision nor a history ticket proves accepted frames.

**Next proof.** Give a separate package new graph, asset, input, gain, workload and observer
identities. Replace the pilot's delayed impulse and two workers with the retained single-thread
graphs. Connect fresh W authority, observation, opening and immutable memory offers to autonomous
service. Verify useful work and exact ranges across a track change with bounded instrumentation
and a matched whole-image reference. Keep H/I/J/K requests, pages, six revisions and all limits
frozen. M and N remain the pilot dependencies.

The generator alone streams the later continuous input with bounded memory. Change music at
210 s plus 37 frames. Split warm-up and measurement by frame, even inside a block. At 44.1 kHz
the first 60 s ends 240 frames into a block. The 300 s measurement ends with 96 extra generated
frames outside scoring. At 48 kHz both cuts align. The replay fingerprints all three ranges.
To emit the exact streams for a future package, use a fresh directory.

```bash
set -eu
p=openspec/changes/rebuild-protection-integration/phase-1-o
out=$(mktemp -d)
rustc --edition 2024 -O -D warnings "$p/stimulus.rs" -o "$out/stimulus"
for rate in 44100 48000; do
    "$out/stimulus" "$rate" combined > "$out/$rate.s32"
done
```

No host timing campaign. Before scoring on the development N100, reconcile source and detector
positions, prove bounded ownership, scheduling, recovery and handback, and agree reference loads,
overhead and margins. Keep 4.1–4.6 open for production, including concurrent edits, interrupted
installation, live negotiated binding, actual gain under races, and authorized standard ALSA
submission. WP1, WD-0D, DSP 2.6, Backend 4B/4C, iteration 5, physical B-P0 and B-P1b remain blocked.
