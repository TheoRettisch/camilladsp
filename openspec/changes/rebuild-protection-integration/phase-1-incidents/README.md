# Assignment 4 · CamillaDSP incidents · 17 December 2026

**Keep recovery and protocol agreement open.** Both rates contained the signed peak inputs and
produced a real seven-member incident. An exact guarded comparison cleared it once. Two independent
limits remain. A power occurrence within one assessment can be invisible in the member identities.
A standalone reset can leave old audio eligible for fresh assessment and forwarding.

**First recovery blocker.** No fence links an accepted Loopback prefix to the last possible old
contribution at the guard. Before RESET require exclusion of every outstanding write and proof of
disposal through partial input, processing queues and filter state. Then require fresh proof, a new
held baseline and window, and a separate W OPEN. The minimum discriminating witness is the same
17-frame marker below, traced across all those boundaries through the first reopened candidate.

## Decision evidence

[Stimuli](inputs.json) · [independent expectations](expected.json) · [observations](observed.ndjson)
· [scores](scores.ndjson) · [wire and exchange instructions](layout.md). Lines below refer to both
NDJSON files at 44,100 Hz. Add 47 for 48,000 Hz. Each branch starts fresh. All times are synthetic
b1/n1 MONOTONIC integer ns from 1,000,000,000 unless relative to u, with zero modeled clock error.
Real scheduling, acquisition brackets and physical uncertainty are unknown. All spans are half-open.

| Question | Required and observed |
|---|---|
| Safety, lines 1–5 | All 24 lanes active. Healthy PRE_RELEASE passed unchanged. Either sign at offset 17 on either tweeter silenced the whole block. The comparison returned TRIP then REJECTED OPEN 23 before the bad meter. N = 88576 / 96256, u = 3014526077 / 3011333333. No earlier signal forwarded. |
| Attribution, 10–19 | All seven real members, primary last in canonical order. Peak and power identity unchanged on reversal. DC signs distinct at exclusive end 32768. Invalid tags, lanes, speakers, generations, assessments, sessions, order, duplication, absent primary and truncation failed local checks. Independent W interpretation remains untested for these bytes. |
| Disposition, 6–17 | Exact RESET 24 advanced 4→5 once, held, no credit. Inspection returned the identical retained result even after retrip. Omission and substitution each gave reason 4, insufficient space, lost history and collapsed peak history 5, stale consent 6. All retained the latch and reset 4. |
| Availability | Healthy digital OPEN and post-reset detector readiness observed. A real uninterrupted opening, W timing, useful music, assertion, inhibition, physical release and continued service remain unproved. |
| Work | The host executed binary64 assessment, actual FftConv, codecs and scoring. The probe copies samples and allocates for inspection. No production CPU, wake, latency, J or deadline estimate. Capacity below covers the comparison only. |
| Closure | No PCM, live ownership, hardware or service closure evidence. No clean Stop inferred. Keep standard ALSA as sole protected target and upstream threaded ALSA unchanged. No WP1, DSP 2.6, live 4.2/5/6, Backend 4B/4C, iteration 5, B-P1b, freeze or physical qualification. |

### What the detector established

[Parity](../../../../testdata/protection-parity.yml#L218-L258) has only peak and frozen policies.
For the mixed branch the [existing simultaneous fixture](../../../../src/protection.rs#L1316-L1394)
uses the same six destinations. [Repacking](engine.py#L10-L44) uses the synthetic sub_b model's SI
values and 375 settling blocks, verifies the original 48 kHz words and regenerates all twelve at
44.1 kHz. Both passed [model admission](../../../../src/protection/excursion.rs#L18-L122). This
separate test plan requires 96000 credited frames at both rates. No member was injected.

At [96256,96512), primary peak/tw_l lane 0 at 96263. Excursion x/sub_b lane 4 at 96461 / 96479.
At 96512 the five block reasons were long n/mid_l lane 2, short s/sub_a and s/sub_b, long l/sub_a
and RMS r/sub_a on lane 4. All have origin and generation 1. This preserves the shared signal and
two distinct loads. The [probe](probe.rs#L75-L158) reads the engine after return. It cannot observe
the private instant of detection or establish real early publication during the scan.

* The assumed verified-off interval begins at u+15 ms. At 30 ms of decay, sub_a long remained
  0.004440 / 0.004167 against the strict recovery threshold of about 0.001897. At 100 ms all
  affected loads passed. Normal-tau decay checked independently. The entire power map survived
  RESET unchanged. [Engine eligibility](../../../../src/protection/recovery.rs#L65-L104) and
  [existing boundary cases](../../../../src/protection.rs#L1268-L1430) cover an enabled companion
  at equality, one representable value below, missing evidence, disabled companions, unrelated
  85% heat, a peak alone and the next crossing. Cooling and a local clear confer no release.
* [Lines 20–23](recovery.py#L8-L29) repeat the power recurrence fixture. The 110%→105% violation
  kept its identity. Clearance and a new 103% crossing within the following block changed generation
  to 2 with unchanged primary, even though final power was below 60%. A masked block or gap changed
  continuity. Only uninterrupted persistence followed by clearance accepted the saved request.
* **Multiplicity limit, lines 17 and 24–25.** Three peak rises at offsets 17, 20 and 23 left first
  and latest only. The comparison refused RESET. For short power, independent impulse responses
  locate rises at 0 versus 0 and 105. The second rise is the first lost distinction. Both incident
  projections are identical, complete and locally eligible, despite different terminal heat.
  [Power reports the block end](../../../../src/protection/policy.rs#L185-L216) and
  [generation advances once per changed assessment](../../../../src/protection/incident.rs#L242-L294).
  This does not demonstrate a stale clear across assessments. It rules out claiming one exported
  occurrence per crossing from these fields. Agree the unit with W or retain bounded rise evidence
  and loss before relying on such a claim. No RESET issued on these two power controls.

### Contained trip and old input

[Lines 26–40](recovery.py#L44-L90) fork the [scripted crossing](../../../../../CarmillaBackend/docs/b-p1a-withdrawal/README.md#L34-L40).
Only the guard runs here. Scripted validation +24.8 ms, final authorization +24.9, dispatch +24.95
or +25.05, detection +25, local return +25.1, late notice +25.2, receipt +25.3. Possible acceptance
spans dispatch through return inclusive. Known [0,17) counts once, [17,256) cancelled. No second
attempt even with ordinary withdrawal. Input-only eligibility is conditional on continuous verified
containment, isolation and inability to cancel. An avoidable call is skipped. Detection equality,
incomplete assessment, guard stall, one unverified lane, competing optical veto or destination
turnover deny the exception. Adverse returns are forced exposures to score, never permissions.
The late return misses +25.9 by 200000 ns. Suspension leaves [0,256) disputed through the +26
request. No stopped-actor timer ran. The stall never reached detection.

The actual guard returned [0,1024) as candidates in the established prefix. Freeze the assumed
authorization there. The peak at 1041 suppressed [1024,1280) and the marked [1280,1536) while
latched. Missing lane and 255 valid frames returned Discard, which requires the caller to drop
the buffer. Infinity and overflow returned Silence. All four refused local reset. Require immediate
withdrawal and shutdown at detection. Actual fence, shutdown, PCM commitment, irreversible retirement,
backlog and last physical effect remain unknown. The [41 ms maximum](../../../../../CamillaWatchdog/openspec/changes/native-wp0-enforcement.md#L17-L23)
is 1808 / 1968 frames including uncertainty. No Backend prefix enlarges it.

[Lines 41–45](recovery.py#L93-L153) deliberately bypass the unresolved external barrier to test the
standalone API. The marker is 1…17 scaled by 2⁻¹⁶ on lane 4. Loopback, partial capture and queues
are scripted placement only. The real [FIR history](../../../../src/filters/fftconv.rs#L525-L572)
and [guard return](../../../../src/protection.rs#L602-L627) are the last directly observed boundaries.

* At reset floor 1536, a fresh held baseline ended at 1792. Supplying the queued marker or its
  nine-frame remainder in [1792,2048) earned 256 detector frames despite stale content. Reject that
  credit. Recreating the filter cannot exclude upstream input.
* A synthetic direct tap plus a delayed tap at 88832 / 96512 frames retained all 17 markers
  through reset and a full healthy held window. The unheld probe returned them at 90112 / 97792.
  Recreating just the filter yielded zero matches. These are counterfactual candidates. No managed
  OPEN, live filter chain, actual stale playback or hardware effect was observed.
* A separate held power trip behind the peak retained both subwoofer obligations and cancelled
  earlier consent even after cooling. Reset stayed blocked in every unresolved write branch.

## Reproduction and limits

Branch camilladsp-protected, HEAD 1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f matches assignment 4.
Index and tracked worktree clean. Only the original untracked protocol-3 directory preceded this
return. Its manifest still hashes to c4f583bd0a121c80df0efa0340b540249523e63f837fa3df1bdae802e9c10a98.
[Source pins](sources.sha256) include the working decisions. Watchdog main advanced one commit from
e75c11d to 4f9a798f81ca46a357338eecb2b64dc856bc8373 with the handover and revised WP0 decisions.
No tracked edits there. Its two new untracked evidence directories were excluded. Backend reference
66448a2ea1db795bf600697f61b87810a076f951 matched. No other checkout changed here.

From this checkout with Python 3.14.4, Rust/Cargo 1.97.1 and the pinned local lock and cache, run

```bash
set -euo pipefail
p=openspec/changes/rebuild-protection-integration/phase-1-incidents
(cd "$p" && sha256sum -c SHA256SUMS)
out=$(mktemp -d)
python3 -B "$p/replay.py" "$out"
for f in observed.ndjson packets.ndjson.gz scores.ndjson; do cmp "$p/$f" "$out/$f"; done
```

[Replay](replay.py#L25-L94) verifies the archived bundles, exports the pinned commit, reruns the
18 focused engine cases and old comparison, then adds a scratch-only diagnostic entry point.
The first new same-boundary attempt stopped at 44.1 kHz with an opening check on pending RESET.
Later branches in that attempt were unreached. Restricting opening checks to OPEN and assessing
the competing block held before emitting the RESET result resolved it. No timeouts. Both scratch
exports reproduced all 94 scored rows and packet bytes. Scratch formatting, all-target/all-feature
workspace Clippy and workspace tests passed (361 + 48). Two existing DeviceIter warnings remain.
No changes to sample arithmetic, permanent tests, production sources or owner decisions.
