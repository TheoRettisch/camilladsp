# Design

## Context

At `4f8f449`, [policy assessment](../../../src/protection/policy.rs) can use the same accumulator
for the candidate and the speaker. Even with a separate preview, ordinary processing selects the
pre-release step for retained short power. [Reset and snapshots](../../../src/protection/recovery.rs)
read that retained value. Verified-off decay already uses the normal constants.

The [managed peer](../../../src/protection/peer.rs) exercises separate histories and restores an
exposure floor on rejection. Its delivery branch is private to the peer build. Use the same rules
in the public engine, following the [pre-arm decision][decision] and the [v3 requirements][spec].

## Goals / Non-Goals

Keep one bounded binary64 scan for each enabled power policy. Preserve the existing numerical
checks, incident ordering, observation windows and release authority. This change introduces no
clock, hardware assumption, recovery timer or configuration switch.

## Decisions

### Select power history independently of LF

Add a plan revision for v3. Map each target to its own algorithm version in
[plan compilation](../../../src/protection/plan.rs). Both power policies change how they retain
held exposure, even though long power keeps its normal time constant. Use the corrected v2 LF
calculation for the new revision. A single version number for all three policies would incorrectly
signal an LF change.

Keep `Historical` and `Corrected` available for explicit v1 and v2 replay. Preserve the
[original comparisons and recovery results][replays] at their recorded revisions. The v3
selection supersedes the integration design's v2 selection for power alone. It retains the
`94de654` sample-wise maxima, terminal carry and averaged LF windows.

### Keep two histories per speaker

Reuse the preallocated candidate and retained fields. Seed a missing candidate from the retained
pair before the first sample. Carry both across uninterrupted observation attempts, vetoes,
compatible edits and the transition to normal operation. Re-seeding on every block would hide
accumulated preview hazards. A slower falling coefficient on a shared estimate would still charge
undelivered audio and grant cooling during HOLD.

For each sample, check both trajectories together, including the incoming values before the first
update. Feed the ordered crossings into the existing incident logic and retain terminal values.
Use the reviewed stable arithmetic for the recurrence with decay `exp(−1 / (rate × τ))`.

| Assessment | Candidate | Retained speaker exposure |
| --- | --- | --- |
| Observable HOLD | Assess the real samples | Keep both powers unchanged |
| Masking, uncertain drive or invalid proof | No clearance | Increase only, at normal constants |
| Verified-off preview | Detect without qualification | Apply verified time once at normal constants |
| Decisive OPEN | Pre-release checks throughout | Account for possible drive once at normal constants |
| Observable playback | Normal constants | Account for the block once at normal constants |

Use the same delivery decisions for the public and managed paths. A request to forward can fail
after the scan. Preserve the incoming exposure floor on rejection, including a veto or lost
authority, and keep conservative increases and every trip. Never replay a block to account for
an accepted prefix or retry. Only successful OPEN selects NORMAL for the following candidate.

### Separate observation continuity from recovery

On interruption, exact reset or inhibited replacement, retire the continuous preview. Transfer
compatible retained values without gap credit, restart observation and check the incoming values
against the current limits before any reduction. Preserve incident identity and stale-request
rejection across replacement. Reset keeps every speaker's exposure and leaves output held.

Keep verified intervals bound to the recovery source, attempt, completed prefix and prior credited
end. Check valid previews and no-frame cooling independently. A failed proof cannot erase earlier
candidate history. The existing compensation interval for interrupted playback gives no additional
cooling.

## Independent regression calculations

Use `E(t) = q + (E₀ − q) exp(−t / τ)` for a constant squared input `q`. All examples use
256-frame blocks, a short limit of 0.01 and real candidate samples before containment.

- **Early reset.** At 48 kHz and τ = 1 s, eight normal blocks at 0.5 FS reach 0.0104423132.
  After switching to pre-release, 42 quiet held blocks (224 ms) reduce the v2 value to
  0.0059647440. V3 retains the trip value through those blocks and extended HOLD. With verified
  off time only, 554 ms leaves 0.0060006400 and one further millisecond gives 0.0059946424.
  Equality at 0.006 still blocks. Starting exactly at the limit would give about 511 ms.
- **Cold return.** The [rate-switch test](../../../src/protection.rs) uses 0.18 FS and τ = 100 ms.
  At 40 ms candidate tau, carrying all three blocks across 44.1 → 48 → 44.1 kHz gives
  0.01118782, and the reverse gives 0.01093622. This explains the v2 trip at frame 768. With
  fresh previews at both boundaries, each v3 preview stays below 0.00438. Every block still
  vetoes and neither speaker estimate rises. At either fixed rate with uninterrupted history
  the candidate still crosses in the third block.
- **Warm return.** Use the same short policy with long τ = 1 s and limit −25 dBFS. Process one
  normal unheld block at 0.32 FS. Retire under inhibition, assess one quiet held pre-release
  block at the other rate, then restore at the original rate. A held 0.21 FS return block
  seeded from the retained short estimate reaches 0.01095221 at 44.1 kHz or 0.01015925 at
  48 kHz. From zero both stay below 0.006. Check both transferred estimates and the new trip
  independently of the raw veto.

## Risks / Trade-offs

- **Lost crossings during separation** → Exercise candidate-only and exposure-only crossings,
  including a pulse that ends below the limit, and preserve same-block recurrence.
- **Extra audio-path work** → Reuse the sample scan and fixed-size state. Check both sample
  builds and the existing managed peer at both rates without allocating or locking per block.
- **Understated legacy heat** → An old terminal value cannot establish a v3 starting value.
  Reject incompatible records even if the configured time constants match.

## Migration Plan

Bind the selected revision to plan compatibility, exported target versions, snapshots and worker
recovery. Reconcile power-enabled consumers under inhibition before use. A failed transfer leaves
the current graph intact where possible. After retirement, missing or incompatible history keeps
output inhibited. Rollback requires a matched approved revision and compatible history. Preserve
the original replay inputs and results separately from v3 observations.

[decision]: ../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#pre-arm-assessment-and-retained-speaker-history
[spec]: specs/protection-signal-engine/spec.md
[replays]: ../rebuild-protection-integration/standalone.md#detector-comparison
