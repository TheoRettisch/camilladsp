# Phase 1 B · device-free Protocol 3 and protected output

18 December 2026 · [Scored results](capture/scores.ndjson) · [Events](capture/events.ndjson) ·
[Wire](capture/wire.ndjson.xz) · [Faults](capture/faults.ndjson) · [Rebuild](replay.sh) ·
[SHA-256](SHA256SUMS)

**Both rates agree in the isolated comparison. Keep strict withdrawal and inhibition.** At
44,100 and 48,000 Hz Watchdog (W) latched the pending primary, settled OPEN 23 and verified all
seven findings. RESET 24 applied once across held advancement. Earlier and later retrips remained
distinct in both delivery orders. No rejected signal reached the mock writer. Live hooks, integrated
A3, DSP 2.6, WP1, Backend 4B/4C, iteration 5, B-P1b, ABI freeze and qualification remain closed.

**Strongest counterexample.** All 17 old samples returned in the first reopened block through
retained FIR history, despite a correct RESET, fresh baseline and full observation. Recreating the
filter alone still admitted queued or partial old input into qualification. The smallest missing
external observation is the last possible old Loopback effect, including surviving handles, relative
to capture disposal. C must establish that bound before D can rely on a clean input and filter cut.

## Exact exchange

Read [events](capture/events.ndjson) by rate, case and variant in file order. Each row gives
the DSP producer attempt and the attempt confirmed by the Watchdog observer.
D is the scratch DSP endpoint. Its Rust probe evaluates real binary64 candidates. W is a separate
private Python process with its own catalog, reader, command builder and state machine. Only W
issues managed commands. The driver supplies samples, external observations and delivery order.
W reads the mapped primary and complete report, never the engine's diagnosis JSON. No device,
service, installed change, WebSocket control or physical output. Standard ALSA is the sole modeled
protected target. The upstream standard and threaded backends are unchanged.

In `seven/held`, HOLD 21 applied at 1001000000 ns, revision 30 → 31, floor 0. OBSERVE 22 applied
at 1004000000, revision 40 → 41. The first 256 frames earned zero credit. Both owners withheld
OPEN at 345 and 374 blocks and required 375 credited blocks for the excursion model. Every interval
below is half-open in frames. Times are integer b1/n1 MONOTONIC ns on the **scripted** clock.

| Event | 44,100 Hz | 48,000 Hz |
|---|---:|---:|
| OPEN 23 submitted, u | 3188675736 | 3011333333 |
| TRIP 1 source | 3193675736 | 3016333333 |
| W pending primary and inhibit decision | 3194175736 | 3016833333 |
| W received REJECTED 23, reason 1 | 3194675736 | 3017333333 |
| Complete report inspected without wake | 3194775736 | 3017433333 |
| Original source +20 ms end | 3213675736 | 3036333333 |
| RESET 24 submitted | 3304675736 | 3127333333 |
| D applied, still held | 3311675736 | 3134333333 |
| W received APPLIED 24 | 3312675736 | 3135333333 |
| RESET application end from power evidence | 3333675736 | 3156333333 |
| Original RESET resolution end | 3334675736 | 3157333333 |
| Fresh mock proof after assumed guard | 6312675736 | 6135333333 |
| New OBSERVE 25 applied | 6314675736 | 6137333333 |
| OPEN 26 accepted by W | 8505351472 | 8150666666 |

The real mixed plan has eight targets and six destinations. All 24 lanes of [96256,96512) were
suppressed. The table follows retained order. Each member has generation 1, polarity tag 0 and
one onset. Block decisions retain their exclusive diagnostic end. Crossing coordinates come from
ordered evaluations inside the detector. The scorer separately derives power onsets from the
constant input and effective time constant.

| Detector and policy | Speaker | Lane | Diagnostic frame 44.1 / 48 | First = latest 44.1 / 48 | Active at end |
|---|---|---:|---|---|---|
| Long n | mid_l | 2 | 96512 | 96316 / 96321 | yes |
| RMS r | sub_a | 4 | 96512 | 96512, block decision | yes |
| Short s | sub_a | 4 | 96512 | 96260 | yes |
| Long l | sub_a | 4 | 96512 | 96262 / 96263 | yes |
| Short s | sub_b | 4 | 96512 | 96260 | yes |
| Excursion x | sub_b | 4 | 96461 / 96479 | 96461 / 96479 | yes |
| **Primary peak, peak** | **tw_l** | **0** | **96263** | **96263** | **no** |

The original DSP session reported count 0 at TRIP +312. W lost the latch and 23. The prototype
uses an immutable primary with explicit pending count. The scratch engine checks instantaneous
peak sites before block policies so the first signal finding on this plan matches the ranked
diagnosis. The primary stamp is committed before adding even the first member. W saw an uncommitted
report stamp 1 and committed primary stamp 2. Completion was deliberately withheld until after
settlement. Duplicate inspection reproduced the same digest. The same bytes verified after DSP
exit in a separate run. Owner loss still prevented consent. No scheduling or wake latency follows
from the order of these calls. The driver read the slot after assessment returned.

### Consent and heat

Early request 99 and request 100 released before verification but delivered later both failed.
Request 102 was released at u+7 ms, after report verification but before verified inhibition and
protective mute at u+15 ms. Delivery at u+15.15 ms could not authorize it retroactively.
Request 101 at u+15.2 ms bound all seven members.
Recorded unmute intent left protective mute in force. After 5 ms, sub_a long was
0.054088662171670125 / 0.050769127587996524 against 0.60 × 10^(−25/10). W withheld RESET.
After 100 ms the same estimates were 0.000004048635339727155 / 0.0000038001621017636795.
The scorer checks every retained value using normal exponential decay. D checked each enabled
estimate on every power-tripped load. W checked the unrounded pairs including mid_l short, which
did not trip. Injected equality on either companion or a missing pair blocked recovery.

Three muted previews under the assumed proof advanced D and W to 96768, 97024 and 97280. Each earned
zero credit. Only supplied drive-free intervals earned cooling, including the final 7 ms through
the last preview. The submitted floor was 97024. Application at 97280 left every power bit
represented by the probe unchanged, incremented reset 4 → 5 and attempt 8 → 9 and left credit
zero. Duplicate 24 returned the original bytes. Reusing token 101 failed. The guard input is
3 s for this fixture. Proof one ns early failed. The fresh baseline ended at 97536. The next
96000 credited frames ended at 193536. OPEN 26 assessed [193536,193792) in PRE_RELEASE.
NORMAL took effect on the following candidate. Neither action authorizes hardware or music.

The pending RESET target SHA-256 values were
`09ae59c151ab0280d66b5d69df6571c9ead0f57714d88d285395ed1c2f3357d3` and
`12a09c1cf6a54687fa60217f424da40d82d839f437a5f2d4541c2a41f1937261`, respectively.

In `seven/expired-power`, the eligible estimate at u+115 ms expired at u+145 ms. W withheld
RESET at equality. In `power-in-transit`, rereading that estimate at u+116 ms left the same end.
W submitted at u+144 ms. D returned REJECTED 3 at equality, still held at reset 4 with the
incident intact. In `qualification/expired-open`, W submitted OPEN 23 at processing age 29 ms
after all 375 credits. D rejected at age 30 ms without advancing frame 96256 or producing PCM.
Both rejections settled before their original command resolution ends.

In `qualification/early` a forced early OPEN after 345 credited blocks got REJECTED 2. OBSERVE
restarted from zero after the recovery delay. Neither 30 nor 374 fresh credits sufficed.
`lost-result` suppressed a possible APPLIED receipt. At +30 ms 23 remained unsettled and W
entered critical inhibition. The fixture did not reconcile possible physical effects or retry. Cooling, guard, independent progress, physical proof and
user controls are isolated assumptions where the case does not exercise them. In particular
this fixture cannot maintain live processing or consumption deadlines through scripted pauses.

### Retrip and recurrence

The `reset-order` cases use the separate parity plan, u = 3014526077 / 3011333333. W submitted
24 at u+7 ms with application end u+35 ms and resolution end u+37 ms. D resolved it at u+8 ms.
The raw result includes the hash of the exact original request. A new trip always needs fresh
consent.

| Variant | Independent W disposition |
|---|---|
| before | Right peak at u+7.3 ms preceded application. REJECTED 5, reset 4, both latches, actual frame 89088 / 96768. |
| result-first | Applied at 88832 / 96512. Receipt u+8.5 ms, new left peak u+9 ms. Both on attempt 9 at retrip. Reset 5 once, latch 2. |
| trip-first | Same application and source. W saw trip 2 from attempt 9 at u+11 ms while still on 8. APPLIED at u+12 ms advanced W to 9. Same result and latch. |
| shifted | Trip source u+10 ms, delivery u+12 ms. End u+30 ms. The +9 ms cases retain u+29 ms. |
| unknown-order / timeout | Equal modeled times or lost result through equality. Both restrictions retained, critical, 24 unsettled. |
| subset | W serializer negative control omitted the assessment. REJECTED 4, reset 4, latch 1. |
| gap / replacement / ordinary-mute / lost-inhibition | Injected continuity loss in transit. REJECTED 5 and no consent or release. |

In `successive/three` one manual request covered left, right and three later power findings.
In `power/persistent` an uninterrupted 110% → 105% violation kept consent. Clearance and a new
crossing at 563 in [512,768) cancelled it despite a cool terminal value. A missing update also
cancelled. Pulses at 0 versus 0 and 105 gave counts 1 and 2, both inactive. Peak 17, 20, 23
gave first 17, last 23, count 3, inactive. Positive and negative tweeter peaks had identical
digests per lane. Signed DC at sub_a used tags 1 and 2 at 32768. The two DC histories test
attribution under HOLD. No DC hardware release was attempted.

In `peak/cross-block` the peak at 255 continued at 256, cleared at 257 and rose at 258. W
verified diagnostic frame 256 with one fresh onset at 258, retained both latches and cancelled
the earlier consent. A forged continuation without prior active evidence failed verification.
W also rejected two altered reports with valid checksums and denied fresh consent. One counted
256 again as a fresh onset. The other claimed a final onset at 511 and an inactive end.

In `excursion/domain-prefix` lane 4 changed from 0.45 to −0.5 with 0.6 at frame 256. That
sample exceeded the model domain, so travel evaluation resumed at 257. W verified diagnostic
frame 257 and one fresh travel onset at 444 / 461.

## Output boundary and recovery

[Admission](admission.py) calls the real S24_3_LE converter in the scratch probe. Each positive
offer includes raw immutable bytes in the wire archive, their SHA-256, source, epoch, DSP start,
output span and scripted return. The negative caller intentionally ignored Discard. With frame 37
on lane 0 the controls gave healthy 0.01 → `ae4701`, peak 0.99 → `000000`, and the same peak
with lane 23 missing → **`51b87e`**. All three converted 18432 bytes without clipping. Discard left
0.99 in rejected storage. The guarded caller offered none of that block.

* Ten healthy blocks [8192,10752) were byte-identical to ordinary conversion. Zero false stops
  in this short run. Peak, missing lane, infinity, numerical overflow, 255 frames, SIGSTOP of
  the private probe before assessment, lost publication, substituted or changed PCM, wrong range,
  gain, retired incarnation, unknown depth, excess and expiry at equality all froze at 8448.
  The modeled ceiling was 1808 / 1968 frames. Real USB, ALSA and device backlog remain unknown.
* The sink rejected PCM from an incarnation retired before staging and PCM staged exactly
  30 ms after assessment. In `lost-publication` the driver dropped one handoff. The sink received
  the next healthy block 6 ms later with the DSP gate open. Its DSP range skipped 256 frames,
  so the sink froze the output boundary at 8448.
* PCM authorization [8448,8704) with accepted [8448,8465) allowed exactly [8465,8704) on intact
  continuity. XRUN, suspend, inserted padding, replacement and veto withheld the suffix. Unknown
  extent quarantined the whole offer. No withdrawal moved the prior authorized end backwards.
* Incomplete candidates kept known and unknown diagnoses separate. Ordinary RESET was denied.
  Each missing replacement predicate failed. One explicit request under assumed exclusion,
  settlement, history, disposal and inhibition started a new held incarnation. Replays failed.
  Fresh proof and a full observation preceded a new digital OPEN. These parity profiles have
  no power policies. This models the replacement decision only. No actual Controller/Manager
  handoff, power-enabled crash transfer, isolated report loss classification or electrical proof.
* `hidden-loss` separates 24 ms loss, 24.5 ms opportunity, 24.8 ms notice and 25 ms expiry.
  The scripted unaware writer sees the healthy twin. The latched engine excluded its marker.
  The missed-notice and known branches distinguish visibility from authority. The model grants
  no upstream exception. These decisions do not measure writer action.
* `marker` uses authorization 1024900000, cut 1025000000 and return 1025100000 ns. Debit input
  [256,273) once and discard [273,512). The 0.2 ms return interval straddles the cut. The
  1 ms service limit supplies no grace. The strict acceptance check remains **unproved**.
  The old marker reached held DSP [1024,1280). A real delayed FftConv returned all 17 markers
  on lane 4 at DSP [89856,90112) / [97536,97792). Queue and partial controls contaminated
  qualification by 17/65536 even with rebuilt FIR. Both `partial` and `cleared` started cleanup
  with eight markers in FIR history and nine still queued. The partial suffix reached offsets
  120–128 in the first credited block. The probe measured all 256 lane 4 samples per block.
  Rebuilding the FIR and clearing the queue left zero old markers through qualification and
  the first block. The entire mock offer [8192,8448) matched healthy conversion with the fresh
  lane 0 marker. An unresolved owner blocked RESET. No cursor was inferred from another.

## Historical return and open decisions

[Originals](originals.tar.xz) include the ignored lockfile and the three untracked local evidence
directories verbatim. Rebuild compares the old engine exchanges, 153 paired captures and 116
synthetic W transcripts before applying either prototype change. First mismatch remains byte 0,
WD3FIX02 versus D3INC001. Version alignment alone lost count and 23. Original diagnosis 616
versus 600 bytes failed. The reduced four-member exchange succeeded only on its different plan.
The original 44.1 kHz early OPEN left 23 pending and the sample unreached. Held advancement and
retrip before receipt left 24 pending. Original 88-request, 52-transcript accepted/byte/observation
counts remain 86/18/24, 88/50/50 and 88/52/52. All missed and unreached cases remain in
`$out/results` and the archived `phase-1-exchange/results`, including the 0.2 ms late service and
0.5 ms late mock assertion after wake loss. No retrospective pass.

Finite controls retain separate reader cuts +57/+59 ms, row 33 overwrite, both pristine READYs
before deferred trigger, held ③, complete post-OPEN scripted ring consumption ⑤, silent join
strictly before S+2 s with other rights and seal before simulated Stop. Only retire-clean allowed
Stop. USB ⑥ remains separate and unobserved.

The signal guard and mock writer share a process chain. A common defect or unavailable detector
cannot certify its own independence. No host schedule, receipt or checksum proves original timing,
every route, physical shutdown or old-writer exclusion. For isolated signal trips local suppression
was observed. For incomplete assessment only the mock boundary and manual replacement decision
were exercised. For stalled, disputed or overlapping failures independent cutoff is missing.
For each cause maintain strict withdrawal, start independent inhibition and quarantine uncertain
effects until all five conditions are established.

* D/W still owe authentication, immutable profile and clock binding, exact final priority when the
  first indication and ranked diagnosis differ, retained custody, atomic read and wake timing,
  real guard duration, cooling and live deadline tests. A simultaneous invalid shape can be
  recorded before the later ranked peak. The ordinary report path cannot clear that incomplete
  event. Keep manual replacement separate. Repeat the marker across all live conversion, retry,
  padding, consumption and retirement paths before qualifying A3.
* D, W, Controller and Backend owe the finite reader and retirement join, exclusive replacement,
  pre-existing expiry and real consumption. A owns direct authorization. C owes acceptance,
  capture visibility, surviving writer and disposal bounds. Controller and CarControl own fresh
  Play, controls and revocation. No recovered intent supplies a grant.
* [Migration](../migration.md) remains open for paired v4/v5 graph arithmetic, FIR assets and
  clocks, tagged ordinary and raw clients, faders, readback, packaging and rollback. Image and
  hardware owners owe matched toolchain and pins, USB, feedback, runoff, inhibit and disconnected
  qualification. All owners still owe independent oracles, work budgets and joint timing.
  No change to deployment or any task checkbox.

## Reproduce

From the DSP root on Linux x86-64 with cached crates, Python 3.14.4, rustc and Cargo 1.97.1,
Git, patch and xz. [Layout and scope](layout.md) describes raw fields and the cost measurement.
The [source hashes](sources.sha256) are relative to the scratch export before patching.

~~~bash
cd /home/ozie/carmilla/camilladsp-protected
p=openspec/changes/rebuild-protection-integration/phase-1-b
(cd "$p" && sha256sum --quiet -c SHA256SUMS)
out=$(mktemp -d)
bash "$p/replay.sh" "$out"
(cd "$out" && python3 -B "$OLDPWD/$p/score.py")
~~~

DSP `1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f` matched handover. Index and tracked files clean
at entry. Watchdog `fda9ba496060f65ed801b11d5d0625eca7e643e6` clean, one planning commit after
cc7b025. The four changed central document hashes in the older exchange match badb587. Current
rules govern only the new cases. IPC 78b727a, Controller 3cf1a8b, Backend 66448a2, Buildroot
91eb667 and alsaPatch 77f13ae matched handover. IPC phase1, Controller authority evidence and
scripts, Backend combined and writer evidence were untracked and unused. No companion edits.
