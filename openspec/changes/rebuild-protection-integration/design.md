# Design

## Context

See [proposal](proposal.md) for the architectural motivation and scope.

Use the following source anchors (local Git objects, not proposed new release pins):

| Role | Revision | Use |
|---|---|---|
| Clean base | `2a13f1d21d3a5eeb7ea4feaa7ed2f1af6c54e2d4` | 4.1.3-derived CamillaDSP fork before the initial protection guard; includes the original capture rate measurement fix. |
| Reference | `d71554c0d69e52a0f23c4d4629c34dc927cbf3ab` | Current protection branch, read-only comparison source, including the separate diagnostics proposal. Runtime code is the preceding `8142520` revision. |
| Last native 44.1 kHz implementation change | `090855e` | Illustrates the distinction: useful rate-derived detector math and an unwanted set of rate-specific capture, PI and ALSA admission restrictions. |

The base's `src/processing.rs` runs the normal pipeline and sends its result to playback. `src/pipeline.rs` already owns ordinary volume/filter/mixer processing; its final result is the natural observation boundary. The reference adds unconditional setup through `src/config/prepared.rs` and `src/protection.rs::admission`, a processing-owner lifecycle, stamped output, direct-ALSA ring accounting, and a versioned status RPC. It also assumes a fixed 24 × 256 shape in plan, state, records and captures. These are observations, not requirements to preserve the old architecture.

The current Watchdog main `openspec/specs/camilladsp-protection-status/spec.md` requires protocol 2, mandatory final protection, local qualification/ARM, exact resets and specific progress semantics. Its acquisition child owns 5 ms cadence and a 4.8 ms worker deadline; the parent independently expires processing and consumed-playback sources at 30 ms. Its current policy also requires independent healthy startup, hardware/thermal/route checks and guarded reset before release. The Controller's main `protected-graph-transitions` and `renderer-admission` contracts require verified profile selection, confirmed inhibition before disruptive dispatch, serialized reconciliation, held music opening and independent amplifier release. Changing DSP constants alone cannot satisfy these contracts; companion spec changes and acceptance are mandatory. Existing system safety deadlines are not widened by this design.

## Goals / Non-Goals

**Goals:**

- Have a reusable, deterministically testable final-sample engine with no dependency on deployed hardware, status transport, Controller or Watchdog state.
- Maintain local protection's direct safety effect and accurate evidence, while making external release authority unmistakable.
- Keep the ordinary CamillaDSP path intact and local adaptations small enough to review and port independently.
- Derive effective detector geometry and identities consistently; let the external deployment choose the reviewed configuration.
- Provide a one-way, paired migration with a reproducible rollback and no credit from mixed software versions.

**Non-Goals:**

- New detector mathematics, relaxed thresholds, speculative broad backend/precision support or wholesale DSP platform/backend rewrite.
- A new GPIO, clock, routing, amplifier or content authority; a second Controller or Watchdog state machine in Rust; removal of the independent physical kill chain.
- A target hardware campaign, real amplifier release or migration of existing deployment artifacts as a byproduct of software implementation. Separate execution and owner authorization are required.

## Decisions

### 1. Rebuild in an isolated branch, not from the protection branch

Create an implementation worktree/branch (suggested `codex/rebuild-protection-integration`) rooted at the clean base. Transfer this reviewed OpenSpec change and minimal OpenSpec root metadata needed to work on it; do not merge the current integration history to obtain the proposal. Record the base and reference full revisions and a source/semantic trace for each port. Keep the existing branch, existing diagnostic planning work, qualification artifacts, and old package pins intact. Do not reset, rebase, prune or otherwise modify the reference branch to make the rebuild.

Use reviewable incremental commits: isolated sample engine, ordinary/guard path integration, backend evidence, interface, and cross-repository handoff. Preserve normal upstream version/options; do not mix an upgrade to upstream next5 with this safety-sensitive rewrite. Measure the new branch by what it adds to the base, not by how many lines it deletes from the old branch.

**Alternative:** untangle the existing implementation in place, or cherry-pick all old commits then delete policy. Rejected: both carry hidden invariants and side effects into the new architecture and make the ordinary DSP regression baseline harder to establish.

### 2. Explicit ownership and dependency direction

```text
 Generic CamillaDSP configuration / native processing / volume
                       |
                 final candidate
                       v
     SignalEngine [geometry + detector plan + local history]
                       |
         Assessment / fault / observation evidence
                       v
     FinalGuard [fault latch + immediate containment
                  + optional externally owned digital hold]
                       |
             current assessed/contained chunk
                       v
     Playback adapter [submission + actual consumption facts]
                       |
              Versioned evidence / exact receipts
                       v
 CamillaWatchdog <---- requests / transition hold ---- CarmillaController
  independent safety,                               rate/graph/clock transaction,
  binding, expiry and hardware release              content, current intent
                       ^
        Buildroot/ingress provides reviewed device/clock/config bundle
```

| Concern | Decides | DSP's participation |
|---|---|---|
| Sample detector algorithm, numerical limits and effective observation window | CamillaDSP | Validate inputs, compute, contain, report. Detector coefficients/thresholds are from configured plans. |
| Mapping of physical speaker destinations and policy/route approval | Watchdog + deployment owner | Resolve supplied logical identifiers and lanes; report effective plan and declared provenance; do not certify the physical wiring. |
| Hardware/rate/clock/transport choice, including capture width/format, ALSA geometry, PI or hardware rate adjustment | Controller / Buildroot / associated ingress owner | Ordinary configuration and backend negotiation; report actual opened settings. Reject actual unsupported operations only. |
| Stream generations and exact consumed-frame evidence | CamillaDSP | Maintain factual continuity and distinguish unsupported evidence. |
| Independent deadlines, genuine startup/recovery, reset authorization, hardware checks, thermal/vehicle policy, heartbeat/fault GPIO and amplifier release | Watchdog | No decision about hardware release; report candidate and local state, execute authorized exact-state local operations. |
| Managed disrupt/restore, input/source grants, preparation and content delivery | Controller | Normal graph/device/control APIs; no knowledge of renderer items or controller milestones. |
| User volume/mute | CarControl / normal DSP gain controls | Preserve native semantics; report what was actually applied to candidate. |
| Artifact provenance and approved per-rate profiles | Buildroot/deployment + Watchdog | Export exact prepared input/algorithm identity; never locally enroll a live profile or ship a whitelist. |

Keep the signal engine dependency boundary explicit (no imports of ALSA, config device selection, socket server, host identity, status records, or external owner control). An engine test consumes input samples and a prepared detector plan directly. Backends need not import detector algorithms; a small metadata/continuity interface suffices. A dependency on a device's numeric PCM representation or on an external qualification/clock policy in the engine is a design defect, not a new supported configuration requirement.

### 3. Reuse the detector science; adapt geometry once

Reference reuse inventory:

| Reference source / commits | Port disposition |
|---|---|
| `src/protection/policy.rs`, `9a5367e`, `2449199` | Reuse RMS, short/long EWMAs, crest/frozen and signed DC logic, observation semantics and independent histories. |
| `src/protection/tweeter_lf.rs`, `f3043f8` | Reuse private measurement cascade, integration/persistence and veto logic, with actual rate/block dimensions. |
| `src/protection/excursion.rs`, `99e6216` | Reuse validated sealed model, coefficient verification, settling certificate, candidate/forwarded trajectories and limit attribution. |
| `src/protection/lifted.rs`, `50173b4`, `8a525f6`, `d70baed`, `b6883ef` | Retain numerical accuracy including gradual underflow, scaled recurrence, stationary-state and LF optimization; do not substitute approximate arithmetic for performance. |
| `src/protection.rs` candidate assessment / `src/protection/plan.rs` | Extract unconditional shape/finite/numeric checks, configured destination resolution, peak evaluation, arbitration and effective window computation; do not port deployment admission or the system lifecycle. |
| `090855e` rate-dependent changes | Port detector timing/coefficient and model-rate validation; omit the special-case geometry and capture/rate-adjust rules. |
| Reference detector, model and numerical tests and parity/split fixtures | Reuse as behavioral evidence, with hardware bindings removed from engine fixtures. Do not copy tests that only assert old deployment values. |

Prepare a typed geometry using effective engine rate R, configured/validated full block B and final output count C. Use checked arithmetic for limits and allocate per-lane and per-destination candidate statistics, policy/history state, telemetry arrays and scratch once, outside the hot loop. Keep complete lane coverage even if some lanes have no destination-specific limits; multiple destinations may share a lane while retaining different policy state. Preserve deterministic attribution independently of container iteration order. Avoid one magic replacement maximum: use justified documented resource/representation limits and reject an unsupported combination before real-time work. A general capacity is not permission to accept unmeasured workload on target.

Time-defined holds continue to use ceil(seconds × R), rounded only at the applicable sample/block boundary. EWMA uses the actual B/R; preserve the reviewed short-power observation acceleration and strict raw-power veto, long-power behavior, DC and LF vetoes, and error handling. Block-count-defined policies remain block-based and export their effective time; model packs must match rate and verified coefficients, with settle-frame counts derived at the actual B. Generalizing dimensions requires reviewing implicit overflow/rounding bounds (signed DC accumulators, LF energy sums and model histories); maintain their numeric proof or explicitly reject combinations outside it.

Maintain separate candidate and actual forwarded histories where the reference requires them, notably for excursion. Do not treat digital hold or fabricated zeros as observable healthy candidate samples. Candidate assessment still happens while held and while latched, but output accounting describes what is actually committed to forwarding. On stream interruption invalidate consecutive windows; preserve accumulated thermal memory wherever compatible and prevent apparent cooldown from unobservable samples.

The engine reports detector outcomes and a candidate observation record: baseline/continuous healthy interval, required detector-derived frames and a durable observation/veto generation. This represents sample facts, not a startup gate. It is continuously maintained even when the external status connection is lost. Preserve the old local evidence semantics (including baseline with zero credit, veto invalidating a full window, accelerated short-power tau and the unaccelerated long-power accumulator), but do not reintroduce a release state machine around it.

Compare reference and new engine with a common sample fixture and initial state, explicit observation context and containment outcome. The old engine can serve as an oracle at equivalent admitted dimensions; at other dimensions use analytical and independent calculation checks and model invariants rather than forcing the reference's deployment geometry. Require matching decisions, decisive frames, tie-break attribution and applicable numerical semantics; where deliberate interface changes alter hold/continuity transitions, separately verify identical detector inputs and equivalent context, not accidental equality of old activation states.

**Alternative:** write a new detector suite, or keep old plan fixed and bolt dynamic input conversions around it. Rejected: first discards validated detector behavior, second conceals geometry and may alter the signal being measured.

### 4. Make final guard opt-in and integrate at the existing final boundary

Add a final-only protection configuration and an optional compiled guard bound to the actual prepared graph. For an ordinary graph, no guard is required and no protection-specific status owner or synchronization is installed. Keep stock backend and build options available; do not force global Linux/f64/ALSA constraints. For a protected graph, explicitly require that its final processor is unique, enabled and placed after all actual signal transforms, with a supported numeric representation and a playback path that guarantees local containment. Unsupported f32 or backend combinations can be rejected by the selected capability until implemented and verified, without banning ordinary builds on that platform. Preserve the same guard location/semantics for offline tests as for live processing.

At the final candidate boundary:

1. Observe actual applied Volume metadata, candidate shape and current detector context; assess all samples with the prepared engine.
2. Publish/latch the first attributable fault and invalidate any obsolete observation. Contain the complete prohibited or structurally invalid candidate, using the reference's all-output zeros or discard for an unusable shape. Keep protection independent of sockets.
3. Apply any externally requested digital hold and selected actual output branch; account for forwarded samples, including any committed excursion trajectory, before issuing the current-generation output metadata.
4. Submit only the post-guard output to a supported playback adapter. Include final assessment in measured processing load.

A healthy unheld chunk passes unchanged. Preserve native mute/volume ramp placement, the ordinary admitted fade-out and actual applied provenance through mixer chunk replacement. Fault containment is independent of a user mute and never waits for an ordinary fade or amplifier sense. A protected live run must not silently downgrade to unprotected processing through a config reload; reject removal/bypass/nonfinal replacement or missing supported output coverage. An intentionally unprotected configuration is available as a stopped-run ordinary configuration, with protected status explicitly absent; Watchdog must reject it for a managed image.

Prepare and seal the guard plan together with the normalized graph, including actual decoded file FIR taps if used. Apply updates at a coherent processing boundary; do not publish queued-but-uninstalled configs. Preserve required local fault and compatible history across graph rebuilds, invalidate incompatible detector state explicitly under independent external hold, and report the resulting new identity/epoch. Unlike the old process-lifetime installation binding, the hardware route digest is not an immutable admission allowlist. Rate/model/routing changes must not silently assume old history or reset the external fatal latch; require stopped/inhibited retirement or a proven compatible migration. This is a generic state-integrity constraint rather than a rate or hardware whitelist.

### 5. Separate optional digital hold from detector observation and external release

Support two explicitly distinguishable modes:

- **Signal-only:** a protected graph needs no parent control owner or general startup qualification; valid, nonfaulted covered samples pass. A trip is locally contained until an exact reset. Detector observations are still available. The managed Watchdog must not accept signal-only mode as its reviewed digital-hold contract.
- **Managed digital hold:** the deployment explicitly selects it in the graph. Initialize closed before first output. The processing owner applies externally commanded HOLD/OPEN and detector observation context, not an autonomous startup/arming policy. Neither elapsed time, detector readiness, a status reader, nor an owner takeover opens the hold. Watchdog selects when to start/reset a detector observation interval, when to enter normal observation context, and when to request digital opening. A local open checks current valid observation/guard state, including required detector evidence and no current veto/trip, as integrity preconditions for that operation, not physical release approval.

Only the external owner requests digital opening. For normal managed startup, keep independent amplifier inhibition asserted, prepare observable candidates behind digital HOLD, collect current evidence and allow Watchdog to command OPEN under that inhibition when appropriate. Opening the digital hold can be needed to collect real forwarded-output/demand/proof evidence **before** physical release; its receipt is NOT an amplifier-release or content grant. The Watchdog separately applies all independent gates; Controller keeps the actual item's opening retained until current binding, output conditions and release/presentation contract permit delivery.

Local HOLD, guard fault and invalidation can always keep output contained; none can grant system release. In managed mode, installation/recovery/stream retirement and an observed Main mute→unmute opening invalidate old open permission before new candidate output can leak. An ordinary already-open safe mute fade-out continues natively but loses observable qualification credit; it grants no new open permission. Any externally commanded hold closure or trip still takes priority. Flowing candidates under hold remain observable after the actual opening ramp; muted/ramping candidates earn no healthy-interval credit. Use the applied flag on the actual chunk, not a newer control flag.

Keep a local detector context, not an emulation of the Watchdog state machine: an explicit observation attempt resets observation credit and selects the existing pre-release signal treatment; a normal context uses the standard running detector policy. Reset requires exact current-state authorization, clears only the agreed local detector memory/trip, advances the evidence floor and keeps managed output held. It does not change user volume or mute. A same-candidate hazard is evaluated before publishing an OPEN receipt or as part of the reset boundary and relatches immediately. A new owner cannot silently inherit an earlier open authorization or erase history. Any change to physical-release sequence, reset-hold policy or authorization remains in the Watchdog companion spec.

The current `ARM_CANDIDATE_WAIT=10ms` exists to satisfy a 30 ms parent transaction limit. Do not hardcode that external deadline into this implementation. Include a bounded explicit caller-supplied monotonic validity deadline for candidate-dependent OPEN, checked before scheduling and applying, with one pending command at most, servicing cancellation/expiry even while audio is absent or playback is blocked. A command with missing, incompatible or expired clock/identity context fails, with a terminal correlated receipt. Exact deadline equality is expired. A control-only acknowledgement never fabricates candidate evidence. Watchdog owns the external receipt and progress deadlines irrespective of DSP responses; the new design must meet the existing external budgets on the candidate.

**Alternative:** let the engine automatically forward on the end of its healthy window, retaining Prearm/Armed as the activation state machine; or delete all digital containment and rely solely on GPIO. Rejected: the first preserves competing activation authority, the second weakens the final protection and contained-unmute contract. The chosen hold facility is a local actuator and evidence fence, not system approval.

### 6. Separate playback evidence from hardware admission

Use a small per-backend protected-chunk continuity/observation adapter. Retain direct ALSA as the first managed real backend because it can expose the reference's exact successful-write and ring-consumption model. Reuse the accounting portion of `src/protection/playback.rs` and the necessary stamp/flush/error handling, but derive geometry from the actual open backend and enforce only technical invariants (e.g., valid ring sizes/availability, exact current stream and contiguous frames). A capability label describes the evidence boundary, not an installation or device name whitelist. Do not claim generic PCM/plugin, file or dummy progress equals a consumed hardware ring. A backend unable to guarantee guarded sample continuity must reject protected use; a backend without hardware consumption proof may expose an explicitly weaker or unavailable evidence mode, which cannot satisfy the managed Watchdog's required capability. The initial rebuild need not implement every backend adapter.

No guard-specific condition on capture backend, device name prefix, sample format, rate adjustment, resampler, target or buffer. Standard configuration validates and negotiates those parameters. Add generic backend request/report options only where required to preserve actual transport configuration, not an approved per-rate table. Report effective capture/playback rates, channels, formats, period/buffer, target and relevant mode/capability as requested/configured versus measured/negotiated facts. A transport that negotiates a different but technically supported value is reported truthfully; a Watchdog-approved binding decides if it is acceptable. If an adapter requires a direct hardware PCM for exact consumption, establish that technical capability (or mark it unavailable) at the adapter boundary; never infer the quality of evidence solely from a device-name string, and never claim physical suitability.

Track processed, submitted and consumed frame counters independently. Conservative playback observation intervals are retained from the last eligible availability observation; reset/retirement invalidates prior evidence even if a prefix remains accepted or the socket is responsive. No synthetic progress on wait, queue acceptance, stale stamps, pause, EPIPE, ESTRPIPE or device disconnect. A local hold generation/replacement fences queued samples, dropping or replacing retired pending output according to the documented continuity rule; already accepted PCM is accounted honestly, not falsely declared inaudible. HOLD receipt states local applied gate and relevant retirement/floor, never physical inhibition. Preserve post-guard RMS, presence, activity/silence and clipping/conversion facts tied to their corresponding frame intervals; local silence threshold is configured measurement data, not an amplifier idle timer.

### 7. Version the narrow external contract rather than keep protocol-2 semantics by accident

Propose protection protocol **3** (and a versioned offline export distinct from protocol 2). Preserve a familiar read-only `GetProtectionStatus` operation where practical; its version and full required shape must be checked by consumers. No old `SetProtectionContext(Armed/Prearm)` interpretation or old reset envelope is valid in the rebuilt implementation. Illustrative operations for finalizing the shared schema are `SetProtectionObservationContext`, `SetProtectionHold` and `ResetProtection`, with explicit protocol version in all mutating requests. Final field spelling/encoding is agreed with consumers before implementation; these semantic field groups are required:

| Evidence / control group | Required semantics |
|---|---|
| Schema, capability, identity | Protocol/export schema, source build identity, process/run identity, canonical installed graph and effective detector-plan digests; explicit no-guard/signal-only/managed distinction and actual geometry. |
| Source clock and epoch | Comparable monotonic clock domain with boot/process/time domain as applicable, graph/processing/backend/reset generations, frame floor and observation/continuity generation; no serialization of local monotonic abstractions without a defined clock binding. |
| Guard observation | Final and coverage validity, actual applied mute/opening observation, current detector context, baseline/continuous qualifying evidence and required frame count, current veto, durable veto/invalidation evidence. Separately expose local hold state and actual applied control generation. No `system_ready` or `amplifier_allowed` DSP field. |
| Fault | Durable generation and latched reason, origin graph/plan attribution, destination/policy/lane/polarity/frame and occurrence source time; independent of status consumption. |
| Progress & output facts | Protected processing and selected backend's submitted/consumed measures, sequence, validity and own conservative source intervals; completed-write RMS/presence, cumulative activity/silence and conversion/clipping, each with correct validity and intervals. Actual negotiated transport comes from the owner that opened the device. |
| Control requests | Version, owner/correlation ID, exact expected process, pipeline/backend/reset, trip and control/evidence generations and any required candidate validity deadline; explicit requested operation. Context changes do not imply reset or open. |
| Receipts | Queued versus terminal applied/rejected disposition with matching ID, applied generations/floor, reason and affected local state. Older requests, expired/pending commands and incompatible clocks/epochs cannot authorize output. |

Use bounded coherent publication independent of config/diagnostic queries (avoid audio-thread waits on readers). One audio/control owner applies transactions; inactive/stopped and paused state remain observable without fabricating audio. Preserve generation fencing, replay safety, skipped-read trip visibility and current-owner acknowledgement properties rather than the exact old record layout. An exact-state command/owner ID is coordination, not authorization; preserve trusted control transport/access requirements owned by the deployment. No changes to real hardware release are encoded in this protocol.

Offline export and live identity both derive from the same prepared normalized graph and compiled plan, including resolved targets, effective dimensions/time rounding, algorithm versions and prepared FIR hashes. Define canonical serialization, version profile semantics, emit supplied routing provenance as a declaration, and separate build/executable identity. Runtime reports actual negotiated values separately; offline export is not an ALSA device probe or a qualification claim. Do not preserve historical hash values by adding special-cased geometry for only one rate. Change identity deliberately with a changed algorithm/plan/semantic graph; verify hashes across export and live for the same prepared data. Watchdog selects one offline-reviewed entry and compares actual negotiated geometry, physical route and current health independently; never enroll a live identity or fall back to another entry automatically.

The physical Watchdog API remains independently qualified; no weakening of its current cadence, two-source expiry, fatal latch, current-reset baselines, GPIO and heartbeat schedulers, or physical kill-chain timing is permitted by migration. Coordinate schema before porting UI/monitor consumers. A missing or incompatible status is a managed authorization failure, not permission for fallback to an unguarded path.

### 8. Preserve useful non-detector work selectively

Review the reference changes against the clean base using the following initial disposition; split coupled commits into minimal changes, link the regression they protect, and do not silently inherit unrelated behavior.

| Reference work | Initial disposition |
|---|---|
| `0d44164`, `62a9bd4`, `8142520`, applicable parts of `01dfc27` | Port verified Volume/mute/ramp fixes and coverage for normal gain trajectories. Preserve configured fader ceilings, never derive a hardware-specific volume ceiling. |
| `b80681b`, `4082e4c` | Port prepared FIR tap binding, capture dependency/sidechain and graph-kind correctness as required for truthful local identity and ordinary config safety. |
| `0e4305c`, `3997d25`, `aab0b3e`, `68eadef`, `a1a3764`, `4d1ea8b`, `517d41a` | Reuse relevant bounded owner servicing, installed-state configuration provenance, ordered patch application and clean supervisor/startup/disconnect/shutdown fixes without fixed admission or old lifecycle. Do not port the blanket dirty-worktree build guard from `68eadef`. |
| `c20b2a1`, `916b965`, relevant parts of `68eadef`/ `517d41a` | Port necessary backend failure/recovery and exact continuity, using configured values. Ordinary buffering remains upstream/generic; queued-audio restart delay fixes need their own baseline checks. |
| `3624098`, `d2c63b0` | Preserve only the needed control/status scheduling and avoidance of copying policy state in audio work; measure against real-time requirements. |
| `584bfe9`, `33fd489`, `a8518fc`, `beac3e9` | Reuse coherent evidence, sealed prepared-graph idea and source/algorithm identity, not mandatory guard or fixed protocol record layouts. |
| `5be7df1`, `e875c68` and archive/clean-build restrictions | Keep reproducible production packaging and qualified f64/platform constraints scoped to the selected guard/evidence backend. Restore ordinary upstream build/CI behavior; do not impose Buildroot's OS/toolchain or clean-tree policy on all consumers. Release provenance is enforced by the packaging gate. |
| `a9d5613` and active diagnostics proposal | Port only bounded feature-gated capture/replay needed for comparison and replacement qualification; parameterize dimensions/PCM representation. Existing `native-protection-measurement-diagnostics` stays separate; document any future forward-port dependency explicitly. |

The old source branch is evidence for known behavior and defects, not the definition of all new functionality. Build and test the clean base first, then rerun relevant existing tests as changes land. Prefer reuse or extension of behavior-focused tests over redundant tests of literal defaults. Record reasons for any reference regression not carried forward (obsolete lifecycle, equivalent new coverage, or specifically excluded feature). Required qualification gates are independent of that test-coverage decision.

## Risks / Trade-offs

- **Detector parity mistaken for system safety parity** → Keep algorithm and integrated deployment comparisons separate. Require exact attribution/coverage, sample evidence, independent system expiry and physical timing on the rebuilt matched candidate.
- **Removing fixed geometry accidentally broadens unsupported runtime capability** → Explicit technical capacity/capability validation, no unbounded allocation, reject unsupported backend/representation/size combinations, report actual geometry. Generated high-rate test cases prove software parameterization only.
- **Watchdog misses a short veto between polls** → Cumulative interval/monotonic generation evidence and persistent trip; no reliance on a polled transient boolean or on receipt time.
- **Contained opening and native mute change semantics** → Preserve actual-volume provenance and known muted/ramp/held-qualification regressions; test the first opening sample, concurrent stale OPEN, post-hold current evidence, and same-boundary reset/retrip. Require explicit external agreement on the changed digital opening protocol.
- **Graph identity changes while the old thermal/fault history is interpreted under another plan** → Separate observation/state compatibility from package approval. Preserve origin and compatible history, hold and explicitly retire incompatible state; require fresh external recovery.
- **A stale playback tail survives local digital closure** → Generation fencing, exact already-submitted accounting and independent physical inhibition; no assertion that digital zeroing/flush proves analogue silence or amplifier safety.
- **Optional protection makes a managed graph accidentally ordinary** → Reject live guard downgrade; offline and live Watchdog profile checks require the managed mode, actual final coverage and exact capability before any release. Controller holds content, Buildroot launch policy enforces the reviewed bundle.
- **Rewrite becomes a second giant fork** → Small commits, source/port log and dependency boundary review; no cross-repository scheduling, hardware or approval tables in detector code; new external responsibilities require an explicit architectural change.
- **Mandatory direct ALSA evidence and portable detection are confused** → Distinguish engine, containment and consumption capabilities; use simulated backend for testing and qualify real adapter separately.
- **Version mismatch or rollback under partial deployment** → Matched bundle install and rollback under confirmed inhibition, strict version negotiation and invalidation of old evidence/grants; no transparent dual-protocol fallback.

## Migration Plan

1. **Preserve and establish baseline:** Record clean-base and reference identities, reproduce applicable base build/tests, preserve existing package pins and qualification evidence. Create the new worktree only at implementation time, port only the reviewed planning artifacts. No deployment or source branch mutation.
2. **Engine and integration:** Complete device-free detector parity, generic geometry, optional guard, managed gate, ordinary regression and backend evidence suites. Preserve explicitly documented engineering support limits. Add bounded replay fixtures without target activation. Determine protocol field schema together with Watchdog/Controller before binding implementation.
3. **Companion contracts:** The following are required owner handoffs, not files edited by this DSP change.

   | Owner / current artifact | Required delta |
   |---|---|
   | CamillaWatchdog `openspec/specs/camilladsp-protection-status/spec.md`, related safety-gating, monitoring and profile selection | Replace protocol-2 local activation requirement with managed HOLD/OPEN plus local detector evidence. Independently qualify observation, exact reset and external hold, fresh processing and playback expiry, hardware/thermal/route decisions, GPIO and system release. Update strict parser, acquisition child, offline catalog and fixture/replay tooling; reject missing current required capability or protocol. |
   | CamillaWatchdog active `reselect-watchdog-profile-under-hold` and `decouple-s3-measurement-tooling` | Preserve current release/profile reselection and diagnostic requirements; revise only their affected compatibility/evidence dependencies in separate companion proposals. Keep protocol-2 evidence scoped to the old candidate. |
   | CarmillaController `openspec/specs/protected-graph-transitions/spec.md` / `renderer-admission`; `admit-protected-44100-playback` and `qualify-six-rate-protected-transitions` | Consume Watchdog-owned current binding/release verdict and versioned actual DSP facts, not the DSP's former activation state. Keep transaction inhibit, serialized reconciliation, held item opening and rate/link/intent fencing. No controller command can grant physical release or authorize detector reset by itself. |
   | CarmillaDSP-Buildroot `integrate-source-clocked-destination-rebuild`, `migrate-managed-motu-hardware-clock` and `add-native-rate-playback` | Provide matched version-pinned image, graph, effective protection, actual expected geometry, FIRs, routing/clock and executable/package hashes. Re-review actual direct ALSA evidence and launch/open timing for hardware clock without adding DSP allowlists. Preserve staged original H4/M2 then managed-clock then six-rate milestones; avoid circular qualification dependencies. |
   | CarControl / audioGuard / physical owners as needed | Preserve user mute/ramp and guard optical acceptance; agree the managed contained observation/unmute request/receipt sequence, without transferring these owners' functions to the detector. |

4. **Software acceptance and matched image:** Require strict new parser/control replay, actual vs requested geometry/identity checks, malformed/stale/mixed-version rejection, stopped/blocked owner controls, real ALSA adapter verification, candidate/source continuity, timed status budgets and controller transaction/held-opening compatibility. Keep those checks distinct from independent physical proof. Reproduce production/diagnostic build provenance and maintain an explicitly selected complete rollback bundle.
5. **Target qualification, separately authorized:** The replacement candidate needs applicable direct-ALSA loaded guard/source-progress timing, hardware inhibition/kill-chain, startup/unmute, pause/reset, fault recovery, process loss/disconnect, profile mismatch, native rate transition and held opening evidence. Initial target profiles are the existing reviewed 48/44.1 kHz configurations as selected by their separate milestones; geometry/clock choices are supplied by those owners, not this detector. General software tests at different rates/widths or with rate adjustment disabled do not grant target qualification. Current strict Watchdog deadlines and qualification scope limitations remain until their owner explicitly reviews them. Follow existing disconnected-amplifier bench safety and separate connected-amplifier/deployment owner decision; no physical test is authorized by this proposal.
6. **Cutover/rollback:** Only install and select the reviewed matched DSP/Watchdog/Controller/config/assets with confirmed independent inhibition. Reject mixed old/new versions, stale identities and revoked transaction/qualification state. Fresh independent verification is required before release. If any gate fails, retain inhibition; restore the whole approved previous bundle (not a single binary), retire old grants and re-run its required verification. Do not destroy prior artifacts or reinterpret their evidence as rebuilt qualification. Coordinate retirement of the old integration only after accepted replacement, retained reproducibility and separate deployment authorization.
