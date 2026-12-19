# Design

## Context

See [proposal](proposal.md) for the architectural motivation and scope.

Keep the comparison sources, build inputs and recovery image distinct. The following references are fixed at this review.

| Role | Revision | Use |
|---|---|---|
| Clean implementation base | [`49ffe5be49fa49e1506fc081abeb7537e7a8169d`](https://github.com/HEnquist/camilladsp/commit/49ffe5be49fa49e1506fc081abeb7537e7a8169d) | Upstream `v5.0.0-beta.3`, tree `828a5b8023d36707a10beb0ecd5977235150bbff`. The [setup record](START-HERE.md#setup-record) traces the earlier planning pin. |
| v5 release comparison | `1ea8b9c5518bf9df7ae612d3b51bd791ceb46269` | Upstream v5.0.0-beta.2 tag, not the implementation base. |
| Historical fork base | `2a13f1d21d3a5eeb7ea4feaa7ed2f1af6c54e2d4` | Original v4.1.3-derived fork used only to identify prior changes. |
| Detector comparison | `81425208e5cd569535fd8bfb18e988b83e44a67b` | Runtime behind the original `d71554c0d69e52a0f23c4d4629c34dc927cbf3ab` planning snapshot. Replay identical final samples at matching geometry and context. |
| Later detector fixes | `94de654a8f50f1d1754f036f83450421b8317ff4` | [Version 2 power and tweeter LF](references/PROTECTION_DETECTORS.md). Score separately from the historical replay. |
| Integration reference | `3e53129d1a16e15fb2e3a2743070f10a8d230001` | Includes hardware-clocked 44.1 kHz and separate capture/playback buffer validation. Retain the fixes and regression evidence without importing the deployment allowlist. |
| Package pin at review | `591af6d6546d4ec18bd4c331f66bfc4f0631bde5` | CarmillaDSP-Buildroot `a1aa4c5d464ba31507467e2c7eac6c771fba5190:package/camilladsp/camilladsp.mk` line 23. A recipe alone cannot identify an installed image. |
| Signed H4/M2 reference and scoped handback | DSP `090855e0617037436dc45434373e141cde662886` | [Slot B geometry](/home/ozie/carmilla/CarmillaDSP-Buildroot/openspec/changes/migrate-managed-motu-hardware-clock/geometry-review.md) and [signed artifact identities](/home/ozie/carmilla/CarmillaDSP-Buildroot/docs/evidence/profile-reselection-image/joint-h4-m2-2026-12-09/README.md). Historical two-rate disconnected scope only. |

For that handback, RAUC bundle SHA-256 `bbd085f599f22053e5b9ca1ed767f8c9e771edf864575bf4af3cf23f45de1356` binds signed root `4382f0be2fcb501e767a65e399e5c549344340709a4a63dcbf6ca420c6ba180e`. Preserve its inventory, verified assets, slot history and [owner acceptance scope](/home/ozie/carmilla/CarmillaDSP-Buildroot/openspec/changes/migrate-managed-motu-hardware-clock/tasks.md). Distinguish the historical Slot A fallback from that baseline. For each cutover the deployment owner must identify and approve the complete recoverable bundle for that binding, verify its bytes and demonstrate restoration under confirmed inhibition. No source revision or earlier bench acceptance confers that approval.

The selected v5 base has `src/engine_pipeline.rs` supervising capture/processing/playback, upstream `src/fader` and `src/pipeline.rs` for ordinary gain and processing, and a separate `camilladsp-schema` crate for configuration and typed WebSocket protocol. Its final processing result is the natural observation boundary. Both `src/alsa_backend/device.rs` (standard ALSA) and `src/alsa_backend/threaded_device.rs` (optional threaded ALSA) are upstream device implementations. The pinned [detailed v5 changelog](../../../CHANGELOG_5.0_details.md) documents upstream FIR preparation, DSP performance, mute/volume and ALSA recovery improvements; the post-beta.2 fixes also include buffered restart and RT-channel improvements. These are the starting implementations, not features to recreate from our v4 fork. The integration reference adds unconditional setup through `3e53129:src/config/prepared.rs` and `admission` in `3e53129:src/protection.rs`, a processing-owner lifecycle, stamped output, direct-ALSA ring accounting, and a versioned status RPC. It also assumes a fixed 24 × 256 shape in plan, state, records and captures. These are observations, not requirements to preserve the old architecture.

The current Watchdog main `openspec/specs/camilladsp-protection-status/spec.md` requires protocol 2, mandatory final protection, local qualification/ARM, exact resets and specific progress semantics. Its acquisition child owns 5 ms cadence and a 4.8 ms worker deadline; the parent independently expires processing and consumed-playback sources at 30 ms. Its current policy also requires independent healthy startup, hardware/thermal/route checks and guarded reset before release. The Controller's main `protected-graph-transitions` and `renderer-admission` contracts require verified profile selection, confirmed inhibition before disruptive dispatch, serialized reconciliation, held music opening and independent amplifier release. Changing DSP constants alone cannot satisfy these contracts; companion spec changes and acceptance are mandatory. Existing system safety deadlines are not widened by this design.

Use [V3.3](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md)
with the 19 December [Carmilla scope](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#scope-of-the-protected-camilladsp-fork)
and [control boundary](../../../../CamillaWatchdog/openspec/changes/native-wp0-contract.md#L103).
These supersede the earlier opt-in, independent reset and stopped-run downgrade provisions.
Protocol 2 cadence and worker deadlines still bind their original image. Retire that transport only
through reviewed companion deltas demonstrating direct trip delivery, independent expiry and
equivalent failure coverage. This plan confers no qualification.

## Goals / Non-Goals

**Goals:**

- Have a reusable, deterministically testable final-sample engine with no dependency on deployed hardware, status transport, Controller or Watchdog state.
- Maintain local protection's direct safety effect and accurate evidence, while making external release authority unmistakable.
- Keep upstream fixes easy to adopt. Reuse v5 processing, faders, startup barrier and standard ALSA
  with small, separately reviewable changes. Leave threaded ALSA source untouched.
- Admit one playback path for Carmilla startup, inhibited checkout and recovery. Reject unsupported
  builds and backends outside the detector before activation.
- Derive effective detector geometry and identities consistently; let the external deployment choose the reviewed configuration.
- Provide a one-way, paired migration with a reproducible rollback and no credit from mixed software versions.

**Non-Goals:**

- New detector mathematics, relaxed thresholds, speculative support beyond standard ALSA for protection or the declared precision, wholesale DSP/platform/backend rewrite, or an unreviewed future upstream upgrade.
- Duplicating the Watchdog or Controller state machine in CamillaDSP, assigning physical release to the DSP, or removing the independent kill chain.
- A target hardware campaign, real amplifier release or migration of existing deployment artifacts as a byproduct of software implementation. Separate execution and owner authorization are required.

## Decisions

### 1. Rebuild in an isolated branch, not from the protection branch

Use the existing `camilladsp-protected` branch at the exact beta 3 pin above. Verify the untouched upstream source before baselining. Trace each port to its reference revision and behavior. Preserve the reference branch, diagnostic planning, qualification artifacts and package pins. Keep the fork history separate.

Separate the detector, managed admission and guard, ALSA evidence, interface and owner handoff
into reviewable changes. Retain the pinned workspace, native APIs and both original ALSA baselines
for comparison. Document failures. Review parity, compatibility and qualification implications
before changing the pin. Compare upstream edits separately from new protection modules.

**Alternatives:** untangle the existing integration, reimplement on v4.1.3, or pin the older beta.2 tag. The first carries unwanted assumptions forward; the v4 base would require a second integration migration later. The beta.2 tag lacks relevant subsequent upstream improvements (e.g. [threaded resume #569](https://github.com/HEnquist/camilladsp/pull/569), [backlog recovery #573](https://github.com/HEnquist/camilladsp/pull/573) and [fader fixes #593](https://github.com/HEnquist/camilladsp/pull/593)). The newer pinned source is a deliberate engineering choice; it remains pre-release software and must pass a clean baseline and complete replacement qualification.

### 2. Explicit ownership and dependency direction

```text
 Validated managed graph / native v5 processing and volume
                       |
                 final candidate
                       v
     SignalEngine [geometry + detector plan + local history]
                       |
         Assessment / fault / observation evidence
                       v
     FinalGuard [fault latch + immediate containment
                  + Watchdog-controlled digital hold]
                       |
             assessed signal or contained zeros
                       v
     Standard ALSA [verify conversion, authorize immutable PCM,
                    submit and observe actual consumption]
                       |
       Pushed protocol 3 facts + exact receipts
                       v
 CamillaWatchdog <---- requests / transition hold ---- CarmillaController
  independent safety,                               rate/graph/clock transaction,
  binding, expiry and hardware release              content, current intent
                       ^
        Buildroot/ingress provides reviewed device/clock/config bundle
```

Guard, conversion and relevant PCM owners also have a direct emergency path to the native supervisor that bypasses the routine publisher. The native supervisor enforces deadlines, owns fault GPIO and conveys the sole Watchdog policy owner's exact DSP requests. Watchdog Python owns binding approval, reset authorization, proof, qualification and heartbeat. The Controller sees a restricted, revocable projection. Its own native admission component and the PCM writer never get a DSP command channel.

| Concern | Decides | DSP's participation |
|---|---|---|
| Sample detector algorithm, numerical limits and effective observation window | CamillaDSP | Validate inputs, compute, contain, report. Detector coefficients/thresholds are from configured plans. |
| Mapping of physical speaker destinations and policy/route approval | Watchdog + deployment owner | Resolve supplied logical identifiers and lanes; report effective plan and declared provenance; do not certify the physical wiring. |
| Capture, rate, clock, transport, ALSA geometry and rate adjustment | Controller / Buildroot / associated ingress owner | Validate and negotiate the selected configuration. Report actual settings. Enforce standard ALSA playback outside the detector. |
| Stream generations and exact consumed-frame evidence | CamillaDSP | Maintain factual continuity and distinguish unsupported evidence. |
| Independent deadlines, genuine startup/recovery, reset authorization, hardware checks, thermal/vehicle policy, heartbeat/fault GPIO and amplifier release | Watchdog | No decision about hardware release; report candidate and local state, execute authorized exact-state local operations. |
| Managed disrupt/restore, input/source grants, preparation and content delivery | Controller | Normal graph/device/control APIs; no knowledge of renderer items or controller milestones. |
| User volume/mute | CarControl / normal DSP gain controls | Preserve native semantics; report what was actually applied to candidate. |
| Artifact provenance and approved per-rate profiles | Buildroot/deployment + Watchdog | Export exact prepared input/algorithm identity; never locally enroll a live profile or ship a whitelist. |

Keep the signal engine dependency boundary explicit (no imports of ALSA, config device selection, socket server, host identity, status records, or external owner control). An engine test consumes input samples and a prepared detector plan directly. Backends need not import detector algorithms; a small metadata/continuity interface suffices. A dependency on a device's numeric PCM representation or on an external qualification/clock policy in the engine is a design defect, not a new supported configuration requirement.

### 3. Preserve the detector algorithms at the effective geometry

Use `8142520` for the historical paths below. Retrieve them with [Git from this checkout](START-HERE.md#setup-record).
Replay the same samples, history, observation context and forwarding decisions against each version.
At `8142520` power updates once per block and LF requires consecutive window crossings.
At `94de654` short and long power use sample-wise maxima and carry terminal heat. Tweeter LF
averages the last H complete window powers. These three policies move from version 1 to 2 in
`94de654:src/protection/plan.rs`. Compare a pulse moved within the block and sustained LF with
fluctuating window energy. [D03](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#camilladsp-detector-versions)
selects version 2 for integration. Keep version 1 for comparison and claim parity within each
revision only. This selection enables no additional policies.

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

Time-defined holds continue to use ceil(seconds × R), rounded only at the applicable sample/block boundary. For power use B/R per update in version 1 and 1/R in version 2. In both versions, preserve the reviewed short-power observation acceleration and strict raw-power veto, long-power behavior, DC and LF vetoes, and error handling. Block-count-defined policies remain block-based and export their effective time; model packs must match rate and verified coefficients, with settle-frame counts derived at the actual B. Generalizing dimensions requires reviewing implicit overflow/rounding bounds (signed DC accumulators, LF energy sums and model histories); maintain their numeric proof or explicitly reject combinations outside it.

**LF settling.** Separate the measurement filter's internal settling allowance from the configured integration and persistence counts. For each admitted rate, block length, actual measurement corner and coefficient precision, validate a conservative settling time in frames against the rounded cascade and numerical error budget. Use a reviewed tail bound and independent step/impulse replay, including the slowest admitted response. Round up to full blocks S. Reject unsupported, unstable, unbounded or overflowing cases. The historical eight blocks require the same justification at the reviewed shapes. Never assume eight at a new geometry.

After the zero-credit baseline, include `B × (S + energy_blocks + hold_blocks − 1)` frames in the maximum required observation window. Export S, effective frames, corner, coefficients or their identity and algorithm version for independent Watchdog compilation. Start filtering and detecting immediately. Settling delays healthy evidence only. Restart the filter and continuity-dependent windows on interruption. At 192 kHz, B = 32, a 200 Hz measurement corner, one block each of integration and persistence and a −24 dBFS limit, an independent −20 dBFS step first reaches the threshold at block 17. A fixed eight-block allowance could admit at block 10 including baseline. Require a veto before readiness or explicit rejection of this geometry.

Maintain separate candidate and actual forwarded histories where the reference requires them, notably for excursion. Do not treat digital hold or fabricated zeros as observable healthy candidate samples. Candidate assessment still happens while held and while latched, but output accounting describes what is actually committed to forwarding. On stream interruption invalidate consecutive windows; preserve accumulated thermal memory wherever compatible and prevent apparent cooldown from unobservable samples.

The engine reports detector outcomes and a candidate observation record: baseline/continuous healthy interval, required detector-derived frames and a durable observation/veto generation. This represents sample facts, not a startup gate. It is continuously maintained even when the external status connection is lost. Preserve the old local evidence semantics (including baseline with zero credit, veto invalidating a full window, accelerated short-power tau and the unaccelerated long-power accumulator), but do not reintroduce a release state machine around it.

Compare reference and new engine with a common sample fixture and initial state, explicit observation context and containment outcome. The old engine can serve as an oracle at equivalent admitted dimensions and identical final-candidate samples; v5 upstream fader, FIR and biquad arithmetic changes can alter whole-graph samples, so compare that separately against unguarded v5 and the reviewed deployed graph, not by assuming v4 and v5 full-graph outputs are bit-identical. Preserve the reference detector arithmetic explicitly (including measurement-only filter recurrence) when v5 helpers differ, or demonstrate equivalence. At other dimensions use analytical and independent calculation checks and model invariants rather than forcing the reference's deployment geometry. Require matching decisions, decisive frames, tie-break attribution and applicable numerical semantics; where deliberate interface changes alter hold/continuity transitions, separately verify identical detector inputs and equivalent context, not accidental equality of old activation states.

**Alternative:** write a new detector suite, or keep old plan fixed and bolt dynamic input conversions around it. Rejected: first discards validated detector behavior, second conceals geometry and may alter the signal being measured.

#### Speaker recovery

Follow the [central decisions](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#speaker-power-history-across-rate-changes)
and [exact outcomes](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-wp0-contract.md#digital-state-and-exact-outcomes).
Inhibit on the first sufficient finding. Retain the primary diagnostic and bounded membership by
detector and destination, including shared lanes. Group new occurrences by assessment. Preserve
ordered clear-to-trip edges within a block and invalidate stale acknowledgements even if the primary
and final values stay unchanged. Masking and gaps invalidate recovery continuity without proving
clearance. An incomplete assessment retains all known faults and unknowns. Refuse in-place RESET.
Allow only [guarded manual replacement](../../../../CamillaWatchdog/openspec/changes/native-wp0-contract.md#dsp-incident-and-power-history)
after verified independent inhibition, exclusion of unassessed output, settlement of outstanding
effects and power reconciliation. Keep every applicable latch and start held with fresh proof.

Watchdog alone keeps one pending manual request. Cancel on any new fault, loss of recovery
continuity or service replacement. No DSP RESET runs while waiting for cooling. Once eligible,
recheck all prerequisites and submit one exact RESET with its ordinary deadline. Preserve every
compatible power estimate. For a complete assessment, require both enabled estimates strictly
below 0.60 times their respective linear limits on each power-tripped speaker. A raw veto alone
adds no cooling wait. In guarded replacement apply the same margin wherever a power trip cannot
be excluded.

Watchdog supplies continuously verified absence of drive after measured runoff. Bind each interval
to its source, attempt, prior credited end and completed exposure prefix. Apply normal exponential
decay once. Keep checking real held previews independently, with no qualification credit.
Ordinary masking permits only increases.

Transfer absolute power only for identical speakers, calibrated scales, mappings, algorithms and
time constants. Recompile for the new rate and check the incoming value against the new limit.
Restart settling after retirement. Same-boot restoration needs a complete latest predecessor record
including the original rate and limits. Real shared memory, crash publication ordering, independent
exclusion of unverified output and physical runoff and cooling qualification remain separate
obligations.

### 4. Require the final guard on every executable path

Keep generic v5 parsing, device-free plan compilation and replay separate from permission to run.
The [offline preview](graph-validation.md#design-and-observations) accepted absent protection,
defaulted to `SignalOnly` and admitted weaker graphs after Stop. Those results describe the earlier
model. They confer no executable rights. Keep public validation in `camilladsp-schema` and prepared
runtime state in the engine. A runnable graph always owns a validated managed plan. This removes
mode selection, optional guard dispatch, downgrade transitions and parallel recovery paths.

Use one admission check for initial file and standby loads, SIGHUP, full YAML/JSON replacement,
merge patch, pointer replacement, implicit restart, recovery and a new run after Stop. Resolve edits
against the installed graph, including defaults, overrides and substitutions. An untouched field
in a merge retains its value. Reject missing or null protection or managed settings, signal-only
requests and disabled, duplicate, bypassed or misplaced guards. Require exactly one enabled guard
after all processing and gains, full output width and required target coverage. Check the effective
geometry, precision, capacity, actual build, backend and negotiated capabilities before activation.
Reject unsupported combinations, including unverified f32 playback, without fallback.

Reject invalid edits before replacing a valid graph or triggering a restart. Preserve installed
identity, gate, pending commands and histories subject to independent expiry and faults. After Stop,
require verified retirement of output, commands and evidence under inhibition before a new run.
Recheck admission from scratch and start held without inherited opening rights. If a reopen fails,
stay held or stopped.

At each final candidate boundary carry out these steps in order.

1. Apply restrictive fences and eligible RESET or OBSERVE. Bind actual Main gain, mute and ramp
   metadata through mixer replacement. Assess the full final shape and samples under §5, including
   every lane without a configured target and all 24 outputs in the initial pair.
2. Latch and publish the first attributable fault. Preserve concurrent findings and any incomplete
   diagnosis. Contain the whole block and subsequent signal locally on failure. Use all-lane zeros
   or discard unusable shapes. A discard supplies no buffer to conversion. Take the direct path
   in §7 without waiting for publication, a mute, a fade or amplifier sense.
3. Resolve pending OPEN against that assessment. Preserve native samples and admitted fade timing
   for healthy open output. Commit the selected forwarded history and generation-bound span once.
   Keep intentional containment zeros distinct from rejected storage and backend padding.
4. Hand only the assessed result to standard ALSA for verified conversion and final PCM authorization
   under §6. Include the assessment in measured processing load. A gap fences dependent predictions.

Prepare and seal the guard plan together with the normalized v5 graph, including actual decoded file FIR taps if used. Reuse upstream impulses/coefficients cached during validation and prepared by `EnginePipeline` outside real-time work; add only the necessary identity binding and installation acknowledgement rather than rebuilding the old v4 preparation pipeline. Apply updates at a coherent processing boundary; do not publish queued-but-uninstalled configs. Preserve required local fault and compatible history across graph rebuilds, invalidate incompatible detector state explicitly under independent external hold, and report the resulting new identity/epoch. Unlike the old process-lifetime installation binding, the hardware route digest is not an immutable admission allowlist. Rate/model/routing changes must not silently assume old history or reset the external fatal latch; require stopped/inhibited retirement or a proven compatible migration. This is a generic state-integrity constraint rather than a rate or hardware whitelist.

### 5. Separate managed digital hold from detector observation and external release

Initialize the gate closed before the first candidate on every run. Only Watchdog issues the four
operations below through the current authenticated protocol 3 session. Check the bound owner,
process, installed graph, stream, generations and original validity at application. Absent, stale
or lost authority keeps or returns output to hold. The device-free engine can evaluate eligibility
and exercise recovery in tests. It provides no independent playback or runtime reset path.

| Operation | Preconditions and effect at the DSP |
| --- | --- |
| `HOLD` | Close, fence outstanding OPEN and retired output, report the applied hold revision and frame floor. Establish or replace ownership only while closed, even with a retained fault. Leave the original latch and compatible history intact. |
| `OBSERVE` | Start an exact attempt while held. Bind the owner, hold, graph, backend, reset, fault and observation generations. Select `PRE_RELEASE`, reset observation credit and record the first observable baseline with zero credit. Changing the attempt invalidates earlier requests. |
| `OPEN` | Consume one current, uninterrupted `PRE_RELEASE` interval meeting the independently checked detector window. Assess the entire decisive candidate under that same treatment, including the first forwarded excursion preview. Recheck all generations, current observability, coverage, veto, fault and deadline before committing the gate and exact result together. Only success can forward that candidate. `NORMAL` starts with the **next** candidate. |
| `RESET` | Revalidate the complete acknowledged incident and cooling eligibility. Clear only that set and restart continuity-dependent histories, preserving all speaker powers. Advance reset generation and frame floor, invalidate the old attempt and stay held. Assess any simultaneous candidate after reset and expose any retrip before healthy evidence. Leave user controls unchanged. |

There is no independently selectable `NORMAL` command. Reject a premature switch, a stale attempt or normal-context credit. Keep accelerated short-power charging, its strict raw-power veto, signed DC and tweeter LF vetoes active through OPEN. Pair short tau divided by 2.5 with the twice-normal-tau observation term. The long-term accumulator retains its own unaccelerated behavior and contributes no startup timer. A veto, even for one block, restarts the full window and advances durable invalidation evidence. A failed OPEN stays closed and requires a fresh attempt. Reuse the marginal overload and same-chunk regressions in `8142520:src/protection/policy.rs` including sustained +0.01 dB above the short limit.

Main-muted and opening-ramp candidates earn no credit. Preserve a safe fade-out only on an already admitted opening in the same context. An unmute or ramp reversal closes the gate **before** its first opening sample. A newly masked first receipt cannot confer admission. On owner or session loss, incompatible change, trip or stream interruption, close, invalidate outstanding opening authority, fence dependent samples and report the restriction. A new owner never inherits opening rights.

Watchdog obtains HOLD and OBSERVE under independent inhibition, checks the entire current interval
and authorizes OPEN while still inhibited. RESET leaves the gate held until fresh observation and a
new valid OPEN. Real forwarded output can supply output-dependent demand or meter evidence. Python
requires full independent startup, proof, hardware, thermal, route and current source checks before
a distinct `ARM_OUTPUT`. Controller retains the item until settled release and a current grant.
CarControl can verify permission and restore actual unmute behind HOLD without a playback lease.
Observation requires neither a grant nor amplifier release.

Serialize exact commands. Keep at most one pending OPEN, with a caller-supplied absolute monotonic deadline checked at enqueue, scheduling and commit. Equality expires. A restrictive fence preempts a pending OPEN and preserves its terminal rejection. Resolve cancellation or expiry and service HOLD, OBSERVE and RESET during pause or backpressure without inventing frames. On the V3.3 binding Watchdog caps the candidate wait at 10 ms and requires end-to-end resolution strictly before 30 ms from original submission, including terminal admission and any required assertion barrier. Preserve earlier enclosing deadlines across steps. Keep policy durations outside the generic engine. The DSP can reject a command but cannot extend it. An ambiguous outcome leaves external inhibition in force.

A free-standing context switch could bypass the decisive veto. Autonomous opening on readiness would also let a detector decide activation. Coupling the change to successful OPEN leaves that decision with the external owner.

#### Inhibited checkout

Preserve normal managed startup and the upstream four-party barrier. For the two
[finite trials](../../../../CamillaWatchdog/openspec/changes/native-wp0-contract.md#finite-start)
only, isolate a one-time wait at the standard ALSA start points. Keep MOTU timing capture separate.
Service Watchdog commands while deferring signal capture and playback priming. With HOLD and
OBSERVE applied, Controller and Backend Manager independently verify the same pristine attempt
from frame zero via separate read-only cursors, notifications and expiry. Watchdog checks both
and continued inhibition. Backend Manager executes the Controller-reserved start once. Recheck
at the trigger, record the first frame and run independently of both readers. Reject early activity,
uncertain start, missing history or loss of either reader. This adds no protection command.

Keep physical inhibition throughout, without ARM_OUTPUT or music grants. Preserve silent join
strictly before writer start +2 s and every earlier limit. Trace held assessment (③) through
the final candidate separately from an entire post-OPEN sequence through converted PCM, accepted
prefixes and MOTU ring consumption (⑤). Require seal and reconciliation before Stop. USB delivery
(⑥) remains a separate Buildroot proof.

### 6. Separate playback evidence from hardware admission

Follow the [D05 decision](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#playback-continuity-under-load)
for both initial rates and any later qualification. Standard ALSA keeps conversion and the hardware
write in one loop. Use its upstream device loop and add only the hooks needed to check current
guarded spans and observe accepted writes and consumption at the negotiated geometry.
Reuse the accounting concepts from `3e53129:src/protection/playback.rs`.

Reject threaded, ambiguous, unknown and non-ALSA playback before activation without fallback.
Keep both upstream build results and failures as comparison evidence only.

#### Final PCM authorization

Apply [A3](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#no-unassessed-dsp-output)
in the existing standard ALSA loop. Watchdog OPEN permits digital forwarding. CamillaDSP alone
authorizes each exact signal span after complete assessment and verified conversion. Bind the
immutable bytes across all lanes to the DSP instance, device, stream, installed graph, applied
gains, frame range, uninterrupted protection history, generations and original ends. At every
offer, including retry and recovery, check identity, ordering, remaining extent and applicable
limits. No raw chunk, missing decision, failed conversion, lost handoff, substituted bytes or
retired range can supply signal. Do not recover rejected storage by inspecting its contents.
Trace verified containment zeros separately. On actual or suspected bypass immediately withdraw
both inputs, contain digitally and start independent Watchdog shutdown. End any contained-trip
input allowance. No exception permits unassessed DSP output to MOTU. Only Watchdog commands HOLD,
OBSERVE, OPEN and RESET. RESET leaves output held.

For an isolated later signal trip freeze the exclusive end of the contiguous PCM finally authorized
strictly before detection. Exclude the whole tripping block and later signal. Under
[D05](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#completing-a-partial-pcm-write)
only an unchanged earlier remainder can complete once in order with history intact. Individual write
expiry alone need not discard that remainder. Never extend any independent limit, delay shutdown,
assume unknown acceptance was zero or renew permission. If order or extent is uncertain, withhold
disputed frames and reconcile in-flight effects. Bound outstanding software, in-flight, ALSA, USB
and device frames together, including uncertainty, to
[41 ms of nominal audio](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#combined-buffered-audio).
Withhold further offers if the bound is unproved.

#### Backend input on suspected DSP bypass

These are system requirements for Backend to Loopback. They grant no DSP submission rights.
Under provisional [C4c](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#loss-of-dsp-protection-integrity),
independently verify timely physical shutdown by Watchdog without trusting the disputed DSP.
During established, qualified playback only, one unavoidable immutable aggregate write across both
inputs may complete if validly and finally authorized strictly before the original loss. Cancel
avoidable work. Forbid new commitments from that instant even without notice. No retry, renewal,
opening, release or qualification credit.

Keep all earlier limits and independent vetoes. A concurrent
[optical D4](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#optical-write-already-in-flight)
loss requires its own proof, including effective DSP speaker protection on every affected output.
Neither C4c nor REV01 case C supplies that proof. Limit the whole offer to the eligible prefix and the
[aggregate ceiling](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#backend-write-limits)
of 256 frames at 44.1/48 kHz, 512 at 88.2/96 kHz or 1,024 at 176.4/192 kHz. Score the provisional
1 ms execution and qualification target from final authorization through known local PCM return,
including suspension and measurement uncertainty. A miss always fails timing. It alone does not
bar unavoidable completion of that same write on the same exclusive destination. Every independent
cutoff still applies. If the result remains unknown at 1 ms, immediately block further use,
quarantine the outstanding range and begin containment without waiting for a reply.

For [REV01 case C](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#loss-of-both-amplifier-shutdown-paths)
only, if independently qualified DSP protection and both qualified amplifier shutdown paths
actually fail after valid commitment, the owner accepts possible speaker damage from this
combination. At most that same unavoidable write may complete. Credit neither layer. Continue
fault assertion and heartbeat suppression. Record exposure and missed deadlines. Failed shutdown
is fatal. Keep release blocked until the defect is resolved, remote off verified, required resets
and electrical proof completed and the system fully requalified. Defer hardware changes to REV02.

Unverified shutdown alone cannot establish case C. Missing initial qualification, invalid or
uncertain authorization, earlier hidden loss or an uncovered veto requires proven acceptance
strictly before the cut or independent exclusion. Count each accepted prefix once and quarantine
unknown effects. Before recovery exclude delayed writes and clear residual Loopback data, partial
capture, queues and affected filter history under inhibition. Preserve latches and compatible heat.
Restore verified protection and repeat full qualification.

#### Write and consumption evidence

At the **actual PCM write/observation boundary** of standard ALSA track successful accepted hardware frames, and conservatively derive hardware consumption from actual ring availability and submitted ranges. Distinguish all device frames from the mapped guarded frame intervals: upstream priming, pause/stall silence, backlog trimming/drops and unguarded padding have no current candidate stamp. Detector-contained zeros from a valid stamped candidate remain eligible guarded samples; backend-generated silence must never advance guarded progress or qualifying evidence. Partial writes must count their accepted prefix once; any dropped guarded range or ambiguous continuity invalidates and retires its evidence rather than compressing or relabeling the protected source frame timeline. Retain actual prefix accounting after XRUN/suspension/disconnect; an old queued suffix/remainder must not reach a fresh stream or restore its evidence. Never count enqueue, conversion, software-ring consumption or buffer-estimator updates as hardware consumption.

**Silence inserted between candidates is a discontinuity.** Padding can change the modeled signal even if no candidate is dropped. A frame counter alone misses the change in excitation. Priming before the first protected span earns no credit. After the stream begins, the standard ALSA writer must retire the generation before inserting padding or allowing any affected suffix to resume. On an unexpected gap, revoke at detection. Publish the restriction directly, close managed output, invalidate the old observation and both affected excursion trajectories, and fence all work in flight at the final write, including queued spans and partial remainders. Do not rely on notification reaching processing before its next enqueue.

Count an accepted prefix once under its original identity. If the boundary, residual queued output
or history after interruption cannot be bounded, stop forwarding. Preserve trips and compatible
thermal memory. Establish a new frame floor, fresh OBSERVE, zero-credit baseline and full validated
settling interval with observable candidates and contained output. Check the first forwarding
transition against actual history. Resumption requires a fresh OPEN and independent system
qualification for release. Intentional stamped containment zeros advance forwarded history with
zeros without creating a discontinuity.

Use the [synthetic model](../../../testdata/excursion-model.json) and independent scalar recurrence from `8142520:src/protection/excursion_tests.rs`. At 48 kHz, ramp an 80 Hz cosine linearly from zero to 0.99 FS over 48,000 frames. Insert 256 zeros before candidate frame 100,352 without changing the source index. Over 131,072 source frames the continuous peak is about 1.794 mm and the interrupted replay reaches 2.193 mm against a 2.1 mm limit. The stale suffix must never play on the old assessment. This synthetic digital check cannot establish a physical excursion envelope. The [separate terminal-excitation review](/home/ozie/carmilla/CamillaWatchdog/openspec/specs/tweeter-protection/spec.md#requirement-destination-specific-excursion-estimate) still covers every enable phase, buffered tail, cutoff, residual motion, model error and ring-down.

A capability label describes the evidence boundary, not an installation or device-name whitelist. Report the actual build and evidence capability separately. Only standard ALSA is eligible for protected playback. Do not claim generic PCM/plugin, file or dummy progress equals consumed hardware-ring proof. A backend unable to guarantee guarded sample continuity must reject protected use; a weaker/unsupported consumption capability must be explicitly distinguishable and cannot satisfy an external requirement for actual hardware consumption.

No guard-specific condition on capture backend, device name prefix, sample format, rate adjustment, resampler, target or buffer. Standard configuration validates and negotiates those parameters. Add generic backend request/report options only where required to describe actual transport configuration, not an approved per-rate table. Report effective capture/playback rates, channels, formats, period/buffer, target and actual implementation/evidence capability as requested/configured versus measured/negotiated facts. A transport that negotiates a different but technically supported value is reported truthfully; a Watchdog-approved binding decides if it is acceptable. If the standard ALSA adapter requires a direct hardware PCM for exact consumption, establish that technical capability (or mark it unavailable) at the adapter boundary; never infer the quality of evidence solely from a device-name string, and never claim physical suitability.

**Buffer diagnostics.** Preserve [v5 `GetBufferLevel` semantics](../../../camilladsp-schema/src/protocol.rs#L519-L523), including zero with adjustment disabled. Publish a distinct measured playback occupancy in protocol 3 for protected standard ALSA with adjustment on or off. Identify the measurement boundary, units in frames, negotiated capacity, source interval, aggregation window, backend generation and validity. Separate PCM occupancy from any software ring or retained remainder. Verify the reference average playback delay in `3e53129:src/alsa_backend/device.rs` (lines 735–759) against the value used by Watchdog. Preserve reviewed diagnostic bounds, current-reset baselines and sustained windows. A missing, stale or incompatible required measurement withholds readiness. An optional unavailable value stays unknown. Neither a real empty buffer nor a disabled-estimator zero proves consumption.

Track processed, submitted and consumed frame counters independently. Conservative playback observation intervals are retained from the last eligible availability observation; reset/retirement invalidates prior evidence even if a prefix remains accepted or the socket is responsive. No synthetic progress on wait, queue acceptance, stale stamps, pause, EPIPE, ESTRPIPE or device disconnect. A local hold generation/replacement fences queued samples, dropping or replacing retired pending output according to the documented continuity rule; already accepted PCM is accounted honestly, not falsely declared inaudible. HOLD receipt states local applied gate and relevant retirement/floor, never physical inhibition. Preserve post-guard RMS, presence, activity/silence and clipping/conversion facts tied to their corresponding frame intervals; local silence threshold is configured measurement data, not an amplifier idle timer.

At 44.1 and 48 kHz verify valid managed playback and the
[negative controls](../../../../CamillaWatchdog/openspec/changes/native-wp0-replays.md#no-unassessed-dsp-output)
at the writer. Compare healthy samples with pinned upstream conversion. Require explicit threaded
and unsupported backend rejection. Keep target load and approval of the actual binding separate.

### 7. Bind protocol 3 to the native supervisor

Use one protection schema version **3**, separate from the upstream v5 API, the native transport ABI and the offline export version. Define typed operations, evidence and results once alongside `camilladsp-schema`. Keep runtime state, Linux descriptors and publisher work outside the schema and detector. Reject mismatched versions, missing required capabilities and protocol-2 activation or reset envelopes.

| Interface | Role |
|---|---|
| Native v5 tagged WebSocket | Configuration subject to admission, lifecycle, volume and mute, plus a bounded non-consuming `GetProtectionStatus` snapshot for diagnostics and explicit consumer checks such as CarControl recovery. Reject every protection command, including RESET. No release credit from a snapshot. |
| Managed protocol 3 | One authenticated private `AF_UNIX/SOCK_SEQPACKET` session between DSP and native Watchdog, with separate bounded routine and urgent/control lanes. Only this session carries managed HOLD, OBSERVE, OPEN and RESET, exact results and ordered safety evidence. One command owner, one execution path. |
| Direct emergency path in that session | Per-source preallocated restrictive record readable by the actuator and a dedicated nonblocking `eventfd` wake from the detecting owner. A wake can only restrict. It has no command, acknowledgement or reset authority. |

WebSocket polling couples detection to request and scheduling delay. A push stream alone would still leave a stalled publisher on the critical path. No production Watchdog or delegated protection-status query is permitted, including setup, reconnection, stopped audio, reset and recovery. No fallback to a snapshot, legacy reader or second command transport. Replace the Controller's separate applied-mute sampling for this binding with source-stamped Main observations from the actual DSP candidate, projected by native Watchdog with the original age and revocation history.

| Evidence / control group | Required semantics |
|---|---|
| Schema, capability, identity | Protocol/export schema, build and process/run identity, canonical installed graph and effective plan digests, actual geometry, ALSA variant and evidence capability. Identify live managed state explicitly. Absent, stopped, invalid or foreign standalone reports cannot establish a current binding. |
| Source clock and epoch | Comparable monotonic clock domain with boot/process/time domain as applicable, graph/processing/backend/reset generations, frame floor and observation/continuity generation; no serialization of local monotonic abstractions without a defined clock binding. |
| Guard observation | Actual applied Main state and ramp, source time, coverage, attempt, context, zero-credit baseline, continuous observable interval, required frames, veto and durable interruption generation. Separately expose hold state and applied revision. No DSP release verdict. |
| Fault | Complete incident membership, recovery continuity, occurrence generations and primary reason, origin graph/plan attribution, destination/policy/lane/polarity/frame and occurrence source time; independent of status consumption. |
| Progress and output | Separate assessed, contained, forwarded, converted, authorized, submitted, accepted and hardware-consumed ranges, counters, intervals and validity. Preserve completed-write RMS, presence, cumulative activity, silence, clipping, occupancy and their source boundaries. Include each emergency owner’s contiguous safe completion and restrictive watermark. |
| Control requests | Version, authenticated session, owner, ID, operation, expected process, pipeline, backend, reset, trip, control, attempt, hold and observation revisions, frame floor and absolute validity. Bind the selected external profile through the session without adding policy to the DSP. |
| Receipts | Queued versus terminal applied/rejected disposition with matching ID, applied generations/floor, reason and affected local state. Older requests, expired/pending commands and incompatible clocks/epochs cannot authorize output. |

#### Publication and failure handling

1. Register while inhibited. Verify peer credentials, process lifetime, boot, monotonic clock and time namespace, binding, versions, descriptor access and owner set. Register notifications before taking `BASELINE`. Reconcile retained trips, pending commands and intervening generations before using fresh progress. A new process or lost session requires a fresh inhibited bind.
2. At the actual source, publish a bounded owner record before waking a non-audio publisher. It copies consistent records, rechecks generations before sleeping and performs encoding. No allocation, serialization, blocking, retry loops or consumer waits on the audio path. Use explicit acquire/release ordering. A partial restrictive record blocks. At an emergency contain locally, reserve the restrictive generation, publish the durable origin and wake the actuator directly. Failure or saturation stays restrictive. The actuator cuts before decoding and reconciles the first eligible trip even if unrelated telemetry is malformed.
3. Push `PROGRESS` only on genuine work. Preserve `TRIP`, `INVALIDATED`, `STATE_CHANGE`, exact `CONTROL_RESULT` and terminal `RETIRED` in the same session. Order across lanes by sequence, required restrictive watermark and continuity generation. Coalesce only provably uninterrupted positives, preserving intervening activity, floors and conservative times. No coalescing over a veto, lost prefix, mute edge, expiry, command outcome or retirement. A gap, stale identity, unknown ordering, exhausted capacity or channel loss blocks admission. Never wait for a future positive to resolve a possible restriction.
4. Distinguish queued from applied or rejected. Reconcile identical retries without re-execution. Reject conflicts and stale generations. An applied HOLD or OBSERVE, or RESET with exactly one reset increment, can settle after backend-only retirement solely for its old epoch under the original receipt deadline and completed assertion barrier. It grants no credit on the successor. OPEN has no such exception. Settle eligible restrictions and pending outcomes through the terminal watermark before retiring a planned stream. Never clear a latch on read, acknowledgement, retirement or reconnect.
5. Freeze record bounds, descriptor layout, cross-lane ordering rules, failure classes, clocks, transaction examples and replay oracles jointly before production implementation. Keep command handling bounded and awake for real requests and expiries while audio is paused. No periodic status traffic, unchanged-state checks or Python wake per block.

#### Independent deadlines

Guard and conversion each attest their own contiguous prefix of completed safe work with the original conservative boundary and restriction generation. A trip, incomplete decision or gap blocks further positive credit across that point. Native Watchdog must already enforce each `covered_i + H_i` before a hazard can strand its owner. Only a genuinely advancing safe completion admitted strictly before the prior deadline may extend it. Expire first at equality. Loss of the direct indication together with a frozen publisher must still force assertion and parent reconciliation. For each additional emergency origin, including the standard ALSA writer, require a separately qualified completion boundary or independent protection already in force at first detection. Reject an uncovered binding.

Watchdog independently expires guarded processing, hardware consumption, conversion and required post-guard telemetry at 30 ms from their respective conservative source times. Hardware consumption may date from the preceding availability observation. Never use that timestamp as the short emergency clock, or count unrelated traffic, receipt time or device polling as progress. The DSP supplies facts and enforces the caller's command validity.

For each H, demonstrate a legitimate completion-to-next-admission gap plus margin below H, and a lost-wake path inside both the strict 14 ms responsive-parent and 20 ms physical bounds with all charges. At the Controller's native opening commit, every applicable horizon must still have strictly more than 10 ms left. Use the complete V3.3 §10 gate, including guard publication ≤1 ms, combined J ≤3.2 ms, comparable onset-to-guard ≤8 ms, onset-to-evidence <30 ms and total <50 ms. No nominal H, common cutoff for all owners or historical polling result proves feasibility. An empty interval blocks the binding.

#### Identity and client migration

Offline export and live identity derive from the same prepared normalized graph and compiled plan, including resolved targets, effective dimensions, timing, algorithm versions and prepared FIR hashes. Define canonical serialization, version profile semantics, report declared routing provenance and separate executable identity. Only runtime reports negotiated facts. A changed algorithm, plan or semantic graph changes the digest. Verify identical hashes for the same prepared data without special cases to preserve historical values. Watchdog selects one offline-reviewed entry and compares actual geometry, physical route and current health independently. Never enroll a live identity or fall back to another entry automatically.

Keep ordinary v5 tagged commands, replies, documentation and generated JSON schema in the upstream API. Migrate ordinary and raw callers, packaged pycamilladsp versions and YAML fields, filters and time units. Verify intended fader, clock, mixer and FIR behavior, access restrictions and unaffected consumers. Pin the distinct managed ABI, emergency records and diagnostics alongside the offline catalog. Missing current evidence or a mixed image denies managed operation.

### 8. Upstream-first: keep existing fixes, port only demonstrable gaps

Create a behavior/port ledger against the pinned v5 baseline before modifying the corresponding upstream code. For each old reference fix, record the concrete regression or contract, its upstream replacement (or an observed gap), existing tests and focused verification. If upstream satisfies the necessary behavior, retain the upstream implementation and applicable tests without copying the old patch. If it does not, first extend the relevant upstream test or add the minimal behavior regression and implement the smallest compatible fix; separate ordinary bug fixes from protection-specific integration. Never use a commit subject alone as proof of equivalence.

| Reference work | Upstream-first disposition at the pin |
|---|---|
| `0d44164`, `62a9bd4`, `8142520`, applicable parts of `01dfc27` (Volume/mute) | Prefer native v5 fader architecture and post-beta.2 [#593](https://github.com/HEnquist/camilladsp/pull/593) fixes/tests for muted edits, limits and ramps. Verify startup/first-sample ceiling, Main/Aux, interrupted/reshaped ramps and actual applied candidate metadata; add only missing regression behavior/provenance. Do not port the old Volume implementation. |
| `b80681b`, `4082e4c` (FIR/capture dependencies/config validation) | Upstream [#527](https://github.com/HEnquist/camilladsp/pull/527) reuses validated FIR taps and [#554](https://github.com/HEnquist/camilladsp/pull/554) retains processor channels before the first mixer; use v5 schema validation, impulse/cache and config diff paths. Check decoded-tap identity, capture-mask changes and processor-kind reload independently; add only missing protected identity or lifecycle guarantees. |
| `3624098`, `d2c63b0` (RT preparation/performance) | Prefer v5 supervisor-side transformed FIR preparation, reusable/cache paths, native RT queues, performance optimizations and dummy/backend benches rather than porting yield workarounds or copying policy maps. Verify status/control timing, actual sample semantics and only add needed protection preallocation/owner work. |
| `c20b2a1`, `916b965`, relevant parts of `68eadef`/ `517d41a` (ALSA recovery) | Reuse upstream standard ALSA recovery, priming and backlog handling ([#557](https://github.com/HEnquist/camilladsp/pull/557), [#560](https://github.com/HEnquist/camilladsp/pull/560), [#562](https://github.com/HEnquist/camilladsp/pull/562), [#569](https://github.com/HEnquist/camilladsp/pull/569), [#573](https://github.com/HEnquist/camilladsp/pull/573), [#586](https://github.com/HEnquist/camilladsp/pull/586)). Keep native clock/rate-adjust and buffer policy. Verify managed recovery, end-of-stream drain, cancellation, generation fences, provenance and exact write/consumption evidence. Leave threaded code untouched. |
| `0e4305c`, `3997d25`, `aab0b3e`, `68eadef`, `a1a3764`, `4d1ea8b`, `517d41a` (owner/config/stop) | Start from v5 `EnginePipeline`, engine and WebSocket config submission/validation, shutdown and RT-channel architecture. Verify ordered edits, installed-not-queued identity, owner servicing during idle/backpressure and stop/disconnect/failed reopen; port the missing guarantees only, never the v4 supervisor or old activation machine. Upstream's lifecycle/queue changes are not by themselves proof of all these contracts. |
| `584bfe9`, `33fd489`, `a8518fc`, `beac3e9` (identity/evidence) | Reuse relevant protection-specific canonical identity, coherent non-consuming evidence, exact epoch/receipt and sealed-plan concepts atop v5 prepared config and typed schema. Require final guard admission without the v4 custom parser or fixed layout. |
| `5be7df1`, `e875c68` and archive/clean-build restrictions | Retain the pinned v5 workspace, Rust minimum (1.95), dependencies and reproducible packaging. Keep useful feature, dummy and build comparisons. Test threaded rejection. Do not port blanket platform, pin or clean-tree restrictions. |
| `a9d5613` and active diagnostics proposal | Reuse native v5 dummy backend, upstream end-to-end harness and relevant reference evidence tests. Port only the bounded feature-gated protection capture/replay capability needed for replacement qualification, parameterized by actual dimensions/PCM representation. Existing `native-protection-measurement-diagnostics` stays separate; document any future forward-port dependency explicitly. |

Retain upstream tests where sufficient. Use reference tests for uncovered behavior and document
exclusions. Keep the unmodified upstream baseline and device-free comparisons separate from
managed playback acceptance. Distinguish v5 waveform changes from detector regressions. Check
upgrade effort against a later upstream revision once a patch exists, without changing the pin.
Record conflicts in existing files separately from new modules. Revisit any design requiring a
copied backend or large rewrite. Qualification gates remain independent.

## Risks / Trade-offs

- **Detector parity mistaken for system safety parity** → Keep algorithm and integrated deployment comparisons separate. Require exact attribution/coverage, sample evidence, independent system expiry and physical timing on the rebuilt matched candidate.
- **Removing fixed geometry accidentally broadens unsupported runtime capability** → Explicit technical capacity/capability validation, no unbounded allocation, reject unsupported backend/representation/size combinations, report actual geometry. Generated high-rate test cases prove software parameterization only.
- **A veto is hidden by a newer healthy publication** → Preserve restrictive watermarks, first origin and interruption times. Expire the original authority before accepting later evidence.
- **Contained opening and native mute change semantics** → Preserve actual-volume provenance and known muted/ramp/held-qualification regressions; test the first opening sample, concurrent stale OPEN, post-hold current evidence, and same-boundary reset/retrip. Require explicit external agreement on the changed digital opening protocol.
- **Graph identity changes while the old thermal/fault history is interpreted under another plan** → Separate observation/state compatibility from package approval. Preserve origin and compatible history, hold and explicitly retire incompatible state; require fresh external recovery.
- **A stale playback tail survives local digital closure** → Generation fencing, exact already-submitted accounting and independent physical inhibition; no assertion that digital zeroing/flush proves analogue silence or amplifier safety.
- **A graph silently loses its hold** → Recheck every executable entry, including Stop followed
  by a fresh run. Require managed coverage and exact capability in the Watchdog binding, Controller
  admission and Buildroot launch policy.
- **Rewrite becomes a second giant fork** → Small commits, source/port log and dependency boundary review; no cross-repository scheduling, hardware or approval tables in detector code; new external responsibilities require an explicit architectural change.
- **Queue activity, synthetic silence or dropped spans inflate hardware progress** → Preserve exact accepted prefixes and count only current guarded consumption on standard ALSA. Reject protected playback on other paths.
- **v5 pre-release behavior and breaking APIs create regressions** → Establish the exact pinned baseline and use its native schema, graph preparation, ordinary WebSocket commands and E2E tests; migrate and verify all affected clients/graphs/packages with matching versions before deployment. Do not copy v4 implementations to conceal incompatibility.
- **Version mismatch or rollback under partial deployment** → Matched bundle install and rollback under confirmed inhibition, strict version negotiation and invalidation of old evidence/grants; no transparent dual-protocol fallback.

## Migration Plan

1. **Preserve the baseline.** Keep both upstream ALSA builds and available v5 ordinary, dummy
   and end-to-end results for comparison. Retain the pinned source, package and qualification
   references, prepared worktree and reviewed replay inputs.
2. **Engine and integration.** Retain device-free parity and generic geometry. Start with mandatory
   admission and rejection controls. Bind final assessment and hold to the prepared graph and
   standard ALSA writer. Agree protocol semantics with Watchdog and consumers before binding
   implementation. Keep playback unavailable until all enforcement is in place.
3. **Companion contracts:** The following are required owner handoffs, not files edited by this DSP change.

   | Owner / current artifact | Required delta |
   |---|---|
   | CamillaWatchdog V3.3, `camilladsp-protection-status`, safety gating, timing and supervision | Replace protocol-2 local activation and the acquisition child with §7. Independently validate the detector window, actual transport, applied Main and buffer facts. Preserve original assertion, command, proof, heartbeat, physical and recovery guarantees. Require independent pre-existing protection for asynchronous vetoes, including before any producer can arm a fallback. |
   | CamillaWatchdog active `reselect-watchdog-profile-under-hold` and `decouple-s3-measurement-tooling` | Preserve current release/profile reselection and diagnostic requirements; revise only their affected compatibility/evidence dependencies in separate companion proposals. Keep protocol-2 evidence scoped to the old candidate. |
   | CarmillaController `protected-graph-transitions`, `renderer-admission`, `admit-protected-44100-playback` and `qualify-six-rate-protected-transitions` | Keep serialized inhibited transitions, exact binding, demand and item position. Use restricted native projections. Require a reviewed replacement for literal 25 ms local acquisition, with continuous revocation from pre-grant demand through final PCM. Python preauthorizes a bounded single-use opening. Native commits only with simultaneous headroom and settled release. Preserve immutable opening expiry, strict overlap and a writer check on every handoff. |
   | CarmillaDSP-Buildroot `integrate-source-clocked-destination-rebuild`, `migrate-managed-motu-hardware-clock` and `add-native-rate-playback` | Provide matched version-pinned image, v5-native graph/assets, effective protection, actual expected geometry, verified standard ALSA build, FIRs, routing/clock and executable/package hashes. Align the v5 workspace, dependencies, toolchain and client packages; re-review actual backend hardware-ring evidence and launch/open timing for hardware clock without adding DSP allowlists. Preserve staged original H4/M2 then managed-clock then six-rate milestones; avoid circular qualification dependencies. |
   | CarControl, optical destination owner, audioGuard and physical owners | Preserve user intent, native ramps, independent recovery checks and optical acceptance. Migrate ordinary v5 controls and protocol 3 readback. Publish revocable intent and optical readiness from the authoritative commit paths. Preserve the 3 s desired, 1 s applied Main and applicable 500 ms optical caps and every earlier expiry. A stale, missed or interrupted update must fence demand and PCM independently of Python. |

4. **Feasibility before production migration.** Require the three V3.3 prototypes for emergency delivery, continuously revocable controls and integrated native opening. At 48 and 44.1 kHz replay suppressed notification with a stalled publisher, quiet playback, digital silence, startup, at least 500 ms of pending demand without a grant, recovery, missed invalidation, wedged owners and first handoff at expiry. Use standard ALSA for protected trials. Count wakeups and their causes across producers, consumers and helpers. No relocated polling, fabricated progress, automatic renewal or lost safety bound. Literal 25 ms local acquisition still governs the current Controller. A successor requires owner-reviewed failure-by-failure equivalence, including independent expiry on silent stalls and immediate cancellation of affected demand. An unavailable or unproven replacement blocks migration. Keep device-free work independent.

   **Software acceptance and matched image.** Verify managed playback at both initial rates,
   every entry path, exact PCM through partial returns, actual versus requested identity, malformed,
   stale and mixed-version rejection, paused or blocked owner handling, backend evidence, ordinary
   v5 controls and independent consumer behavior. Verify algorithms, speaker calibration and routing
   independently. Pin production and diagnostic builds separately.
5. **Target qualification.** Independently qualify every actual standard ALSA binding. Start with
   the reviewed 44.1 and 48 kHz profiles at their respective milestones. Each later rate requires
   separate qualification. Verify loaded guard and progress timing, hardware inhibition, kill chain,
   startup, unmute, pause, reset, fault recovery, process loss, disconnect, profile mismatch, rate
   transitions and held opening. Apply every agreed transport, hazard and recovery bound to that
   candidate. Keep disconnected-amplifier bench safety and separate approval for connected
   amplifiers and deployment. This plan authorizes no physical tests.
6. **Cutover/rollback:** Only install and select the reviewed matched DSP/Watchdog/Controller/config/assets with confirmed independent inhibition. Reject mixed old/new versions, stale identities and revoked transaction/qualification state. Fresh independent verification is required before release. If any gate fails, retain inhibition; restore the whole approved previous bundle (not a single binary), retire old grants and re-run its required verification. Do not destroy prior artifacts or reinterpret their evidence as rebuilt qualification. Coordinate retirement of the old integration only after accepted replacement, retained reproducibility and separate deployment authorization.
