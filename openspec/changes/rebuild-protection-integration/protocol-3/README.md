# DSP protocol 3 cross-check · 17 December 2026

**Conditional match. [Task 2.2](../tasks.md#L22) stays open.** With explicit conventions and
a chosen retrip time, the DSP reproduced all 52 Watchdog transcripts, including refusals.
The independent first encoding matched 18. A separate negative peak still loses attribution
in the Watchdog example at both rates. Keep the protocol provisional and all six agreements
open. No change to enforcement, schema, clients, transport or hardware. No WP1, DSP 2.6,
Backend 4B/4C, iteration 5, B-P1b or qualification entry.

## Two directions

The [DSP expectations](expected.json) were saved before packet comparison. The
[session](dsp.py#L33-L165) reads actual W requests. The [driver](exchange.py#L152-L279)
keeps labels, future events, injections and scoring outside that session. Each fork starts
fresh. A private copy of [W's importer](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/replay.py#L13-L39)
reads DSP bytes. No producer code, peer decisions or expected file enters DSP generation.
[Comparison](replay.py#L134-L190) reads peer observations only after capture.

| Pass | W → DSP accepted requests | DSP → W exact transcripts | Identical W observation rows |
|---|---:|---:|---:|
| Independent [first.bin](first.bin) | 86/88 | 18/52 | 24/52 |
| After reconciling field meanings, next trip injected at u + 9 ms | 88/88 | 50/52 | 50/52 |
| Also inject the next trip at u + 10 ms, [dsp.bin](dsp.bin) | 88/88 | 52/52 | 52/52 |

W supplied 44 distinct slices, 13,344 bytes. Repeated prefixes count once per fresh transcript.
Only the two RESET requests failed the first decoding. All three passes use unchanged requests.
The final DSP stream covers 1,550 distinct slices, 542,176 bytes. A match includes deliberate
bad records. Each reader must still reject them. No receipt proves amplifier or music permission.

## First differences and proposed corrections

Offsets are zero-based, 44.1 / 48 kHz, DSP file unless marked W. The provisional
[layout](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/layout.md#L9-L41)
and [ordered fields](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/fields.json)
apply throughout. All words are unsigned little-endian u64. Header 0–127, identity 128–239,
payload from 240. Total lengths include the header. Each changed packet's first differing byte
is in [receipts](receipts.ndjson). These are comparison choices for owner review.

| Record | Independent → peer convention and effect | Smallest correction |
|---|---|---|
| TRIP 328, +264 at 123040 / 394128 | Peak polarity 0 → 1. W restricts but reports `trip origin`, loses the site and leaves 23 unsettled before the bad meter. The same issue loses stored and full-lane attribution. | Specify signal sign separately from detector polarity. The [engine](../../../../src/protection.rs#L38-L47) signs only DC. For the positive replay recover the sign from the original sample before zeroing. |
| INCIDENT +288 then every 48 bytes, first complete list at 127480 / 398568 | All three entries 0 → 1. The two injected findings omit polarity. W RESET +280 at **3400 / 10072** differs from the DSP digest starting at byte zero (hex 79 → 35 / 01 → f6). DSP stays latched. | Supply explicit tags in neutral findings and hash exactly the sorted member bytes. Define the unsigned convention for power. The matched pass assumes both positive. Define a rejection reason for mismatched RESET. There is no such terminal tag here. |
| INVALIDATED 256, +96 at 123792 / 394880 | Operation 23 → 0. W flags invalidation even though it settles the actual outcomes. | Specify zero for the restrictive fact and retain correlation on each RESULT. |
| BASELINE 312, +240 at 130848 / 401936 | Threaded only 2046 → ambiguous 2047. W rejects both. | Name the two controls separately. Only standard 2045 is eligible here. |
| Finite PROGRESS 352, +104 at 132344 / 403432 | Both accepted. Previous completion instead of nominal source makes block 2 later by 195,012 / 666,667 ns and block 3 by 390,023 / 1,333,334 ns. All four 30 ms ends shift. | Keep trigger + floor(frame × 10⁹ / rate) for the source, independently of first completions at 15 and 21 ms. Use the earlier ends. |
| PCM 280, +96 at 257184 / 538832, also CALLBACK 256 | Operation 0 → 24. W rejects retirement scope and cannot reconcile the prefix. | Correlate both facts with RETIRE_STREAM 24, including a callback invalidating the seal. |
| RETIRED 416, +280 at 257648 / 539296, also +400 and +408 | After correcting scope, terminal fields still differ. No callback gave hazard 0 → return time. XRUN gave latch 1 → 0. Control 24 → 23. | Include the return as the last possible hazard unless superseded. Separate callback loss from a detector latch and retirement ID from last digital control. Preserve the XRUN veto. |
| Second TRIP, +104 at 128032 / 399120 after field corrections | Both accepted. Latch and store at u + 9 vs +10 ms also move the +20 ms end. The schedule gives the next sample but no origin. | Add a separate source event. The matched pass injects +10 ms. Never derive onset from delivery or RESET acknowledgement. |

**Additional negative control, outside the 52.** Change only lane 0 offset 17 to −1.0.
The engine again contains every lane and rejects OPEN. With the sample-sign convention the
TRIP word is 2. [W lines 148–156](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/watchdog.py#L148-L156)
require 1. W denies use but loses the trip and exact result at both rates. The next joint check
is to agree peak and power tags, then run both signs and the three-member digest with independent
latch, store and delivery times. Require the exact retained site and outcome before accepting
either sign. A private halt before storage must still report unknown cause.

## Observations

Use [WP0 operations](../../../../../CamillaWatchdog/openspec/changes/native-wp0-contract.md#digital-state-and-exact-outcomes),
[reference forks](../../../../../CamillaWatchdog/openspec/changes/native-wp0-replays.md#exact-d-and-w-examples)
and [design §§5–7](../design.md#L182-L279). All times are simulated b1/n1 MONOTONIC ns from
origin 1,000,000,000. Ranges are half-open. The host actually executed the Rust detector,
byte codecs and comparisons. No host duration is a simulated deadline measurement.

* [Session inputs](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/inputs.json#L2-L20)
  fix incarnation 1, pipeline/backend/reset 2/3/4, selection 5, attempt 8 and edit 10. ABI 1,
  protection 3, restriction 1, history 1, export 1 and ordinary v5 are separate. Bindings
  1/2/3/4 select ordinary, held finite, already-open retirement and forwarding respectively.
  The nonce pair (binding, rate) repeats across isolated forks. Real authenticated ownership,
  unique nonces, descriptor custody, build/plan hashes and measured capabilities remain open.
* [Engine adapter](candidate.rs#L6-L65) uses the corrected 24 × 256 plan, calibration 1 and
  [parity policies](../../../../testdata/protection-parity.yml#L218-L258) at both rates. The
  detector inventory after removing activity and routing metadata matched both prepared previews.
  These are final samples without upstream filters. All clocks, applied Main visibility,
  continuity, preconditions, receipts, PCM and consumption are simulated. No live gate exists.

| Hz | Two-second minimum | Whole blocks after [0,256) | Credited | u in ns | Decisive PRE_RELEASE | Peak / retrip |
|---:|---:|---:|---:|---:|---|---|
| 44100 | 88200 | 345 | 88320 | 3014526077 | [88576,88832) | 88593 / 88841 |
| 48000 | 96000 | 375 | 96000 | 3011333333 | [96256,96512) | 96273 / 96521 |

1. **Opening, rows 1–8 and 27–34.** HOLD 21 → 31, OBSERVE 22 → 41. The first block adds
   zero. Round 2 × rate up to whole blocks and add 256 for N. One fewer fails. At u + 5 ms
   OPEN 23 applies at N or rejects the entire candidate on `hf_peak/tw_l`. W admits at +6.
   NORMAL begins at N+256 only on success. The matched trip retains time and mask 0xffffff
   before telemetry fails. HOLD 24 at +4 cancels 23 and advances hold to 32. Equality at
   +10 expires without frames. A +30 receipt after the +12 expiry cannot undo possible
   forwarding or settle 23.
2. **Recovery.** The real incident has one peak. The other power and excursion members,
   eligible cooling, consent, assertion and mute are injected. A separate exact request against
   two of three entries fails. The complete comparison checks all three before invoking
   [engine reset](../../../../src/protection/recovery.rs#L87-L105) on its actual incident.
   Reset 4 → 5 once, attempt 8 → 9 held, interruption 1 → 2 on retrip. Repeating the same
   packet leaves trip 2. No power-history or service-replacement credit.
3. **Withdrawal, rows 9–18 and 35–44.** Suppress wake and freeze routine publication.
   The prior simulated expiry is u + 12 ms for both histories. W records the cut only on
   service at +12.2, 200,000 ns later ([check_time](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/watchdog.py#L43-L51)).
   An independently enforced expiry could deny on time. This trace cannot prove action during
   the gap. Mock high +12.5 and parent +12.8 miss the direct path. From latch +0.1 including
   the 0.1 ms charge the parent interval is 12.8 ms. Storage +0.3 preserves attribution.
   Before storage W knows only the loss. No physical or stopped-enforcer credit.
4. **Bad records and bounds.** Both directions deny stale incarnation, 120-byte truncation,
   declared length +8, sequence gap and unseen watermark. [Request probes](exchange.py#L127-L149)
   also deny version, owner, floor, reserved-word and time errors. Filling 32 urgent or 64
   routine slots denies enqueue. The independent 328-byte primary fits 512 before outer stamps.
   Three members need 408 separate bytes. A 4 KiB packet fits 79, while 216 need 10,632
   bytes on the 16 KiB routine lane. This comparison ceiling cannot bound the general engine
   ([1,024 destinations](../../../../camilladsp-schema/src/protection.rs#L117),
   [incident reserve](../../../../src/protection/incident.rs#L52-L67)). Agree maximum real
   membership, occurrence ordering, unknown count at first loss, overflow denial, independent
   watermarks, atomic storage, full telemetry, exact retry retention and terminal vectors.
5. **Finite, rows 19–20 and 45–46.** [Interlock and markers](exchange.py#L61-L124) use
   pristine receipts at S + 7 and 8 ms before one trigger at +9. Early, duplicate, nonzero,
   primed, expired and repeat starts fail. In a separate burst head 32 retains row 1. Head
   33 loses it for the stopped reader in either direction. The peer at 33 cannot cover it.
   Silent dispatch, applied and accepted at +35/36/38 precede the +57 cut and S + 2 s.
   With later other limits the join passes one ns before S + 2 s and fails at equality.
   No continuous finite authority, real trigger or scheduling claim.
6. **Independent marker controls.** Scale 1…512 by 2⁻²⁰ on lane 0 then append 256 zeros.
   Assume exact writer acceptance, +256 Loopback mapping and identity conversion. Held input
   [1536,2304) reaches assessment ③ and emits zeros. Shifted correlation fails. In a separate
   post-OPEN run the normal path preserves [88832,89600) / [96512,97280) through the scripted
   1,024-frame ring ⑤. One missing frame or substituted zeros fails. USB ⑥ stays unavailable.
   These controls sit outside the packet progress prefix. No verified physical silence.
7. **Retirement, rows 21–26 and 47–52.** Revoke at +1, mock clamp +2. The old call begins
   at the assumed origin. Return +3 adds [768,785) once. Discard [785,1024). Clean disposal
   of [768,785) and join +5 precede seal +6, reconciliation +7, fresh mock confirmation +8
   and one simulated Stop +9. Unknown keeps [768,1024) disputed. Missing disposal or join
   prevents seal. XRUN +4 seals with loss and denies Stop. Callback one ns after reconciliation
   invalidates quiescence. Real resource closure stays unproved in every case.

**Client conflict.** The [inventory](../migration.md#L69-L85) still contains legacy W status
polls and mutations, Controller status/mute sampling, alternative Stop and permission checks
based on snapshots. Only native W may command managed protection. Controller and Backend
Manager receive distinct read-only positions during inhibited checkout only. Preserve ordinary
tagged v5 control, including separately authorized lifecycle Stop. No managed WebSocket fallback,
delegated polling or release credit from a getter. Keep both Controller acquisitions and their
original limits. Applied gain and interruption evidence remains due.

## Reproduction and provenance

From the repository root with Python 3.14.4, Rust/Cargo 1.97.1, the existing lock and cached
dependencies. [Replay](replay.py#L18-L77) verifies a disposable Watchdog copy before executing
its external decoder. Only scratch contains build products and regenerated indexes.

```bash
set -euo pipefail
p=openspec/changes/rebuild-protection-integration/protocol-3
(cd "$p" && sha256sum -c SHA256SUMS)
out=$(mktemp -d)
python3 -B "$p/replay.py" "$out"
cmp "$p/first.bin" "$out/first/dsp.bin"
cmp "$p/dsp.bin" "$out/clock/dsp.bin"
cmp "$p/receipts.ndjson" "$out/receipts.ndjson"
python3 -B "$out/watchdog/replay.py" --dsp "$p/dsp.bin" | cmp - "$out/watchdog/observed.ndjson"
python3 -B "$out/watchdog/replay.py" --dsp "$p/first.bin" --index "$out/first/index.ndjson" |
  cmp - "$out/first/watchdog.ndjson"
```

Rows follow the original index. `dsp` and `watchdog` are the final comparison. DSP results give
ID, status, reason, commit and signed application slack. W adds admission and uses resolution
slack. `first_*`, `aligned_watchdog` and `negative` record differences from those objects.
Byte tuples give packet offset, absolute differing byte, DSP byte and reference byte. First-pass
RESET refusal removes the last two deliveries at each rate. Unindexed zero gaps preserve
offsets. Never decode those gaps as packets. The intermediate and negative streams regenerate
in scratch. All four input/output pairs are reproducible without accessing a running service.

Both branches advanced externally during the comparison. The initial unstaged DSP graph work
and untracked W example became the following commits. Neither the seven-source digest from
[graph validation](../graph-validation.md#reproduction-and-checks) nor the 14 verified W files
changed. The central working register advanced on music renewal and ordinary mute. These forks
grant no music rights. Preserve all prior failures and leave incomplete-assessment service,
stall and availability qualification open.

```text
dbd3515ba3e76b75db413af7d62a0f843878c974  DSP entry
1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f  DSP graph and replay, camilladsp-protected
75d95064e3e048259a53d05b18ced303b4ba7424  W entry
80e9cb8c40a43ade62376b520b1c5668ce13cfcd  W bundle, main
19ad5875dc2dbb80be9fc9c7c58f392921288cc201cbada210565150309a411d  seven Rust sources
ef788b87874a10ab2988ac67667259f7765db8a781f26772770766f8060e3ec2  Cargo.lock
0ea237139cec0ab6730cc8c70ace3235b4e93186063c1057d4662d6d9fbc98b8  W SHA256SUMS
0da26a3c434b5164c81408a885a171a5de1d74773f7c356671d8ac77814d8d0a  DSP expected.json before exchange
3cfeec571f33e6ad58d6a021bba1286c40d23a98ba2ead17ba7329824ef1bc0d  aligned/dsp.bin
551f5ae94191423fc1f2a55d6dd9974fb9c09f320acbe43541ec77a87d0dd0b5  negative/dsp.bin
b040344f2b5046fc75665a82155cacb61dd4868aa88ea8edd7f59e5dc3b17aeb  register, entry
0d19e5a4a9c5b878f752b704cbe60fa72f12c7f2a31c9b3041084b9167b42cfa  register, recheck
40221f042ca087bb515e7fe116caaa0840a9ae3b2199774daa74a485f8e56725  native-wp0-contract.md
a5f72f4fd7c5e03f66731d9731ca8af47b6bb83405f200e61573de6df747fc2e  development-prompts.md
```
