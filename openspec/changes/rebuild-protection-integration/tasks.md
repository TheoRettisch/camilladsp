# Tasks

Work in the prepared `camilladsp-protected` checkout at the pinned upstream CamillaDSP 5 beta 3 commit. Sections 2 and 9 record dependencies on [CamillaWatchdog native supervisor V3.3](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md) and other owners. Leave their boxes open until the corresponding decisions and evidence exist. The design authorizes no sibling implementation, target access, deployment or amplifier activation. Section 3 can proceed after the clean baseline independently of companion reviews and physical qualification. Reuse existing behavioral coverage and the [design](design.md) port ledger.

## 1. Establish the clean implementation baseline

- [ ] 1.1 Verify the upstream beta 3 commit `49ffe5be49fa49e1506fc081abeb7537e7a8169d`, tree and ancestry. Create an isolated worktree and transfer reviewed planning artifacts, metadata, detector notes and replay inputs. Record separate detector (`8142520`), integration (`3e53129`), LF and power (`94de654`), Buildroot (`591af6d`) and signed H4/M2 (`090855e`) references. Verify the source branches and retained images remain intact.

  [Setup record](START-HERE.md#setup-record) · Worktree, transfer, ancestry, branch and image reference checks complete. The retained image bytes remain unverified.

- [x] 1.2 Establish the unmodified v5 baseline on its native workspace/toolchain: standard ALSA and `--features threaded-alsa`, dummy/backend tests and supported precision/ordinary feature checks, workspace formatting/lint and representative v5 graph/command behavior. Reuse upstream suites (including ALSA E2E where available); record results, unavailable device tests and pre-existing failures before adding protection.
- [x] 1.3 Produce the upstream-first behavior/port ledger against design §§3 and 8, matching each prior fix to its native v5 implementation and observed coverage or concrete remaining gap. Run relevant upstream and reference regressions; record reuse-upstream/port-minimal/rewrite-protection/omit decisions with reasons and affected requirements. No old integration commit or unrelated diagnostic change is inherited wholesale; no duplicate implementation where upstream behavior is sufficient.

[Baseline and reuse decisions](standalone.md#baseline-before-rust-changes)

## 2. Agree the shared contract and authority boundaries

- [ ] 2.1 Inventory the affected v4 YAML fields/filter names, ordinary and raw WebSocket callers, pycamilladsp versions, CarControl volume/mute/readback and Buildroot toolchain/workspace dependencies. Produce a v5-native migration and verification map for the respective owners, preserving intended graph/clock/fader behavior and keeping existing pins until the matched cutover.

  [Migration inventory](migration.md) · Reconcile the managed pair, gains, clocks, FIRs and routing.

- [ ] 2.2 Agree protocol 3 with Watchdog using design §§5–7 and the
  [control boundary](../../../../CamillaWatchdog/openspec/changes/native-wp0-contract.md#L103).
  Specify private session, lanes, clocks, ABI, registration, restrictive records, descriptor
  custody, bounds and terminal retirement. Match typed operations, status, offline identity and
  command failures. Verify sole Watchdog authority, no WebSocket protection commands or polling
  fallback, and independent read-only Controller and Backend Manager cursors for inhibited checkout.
- [ ] 2.3 Obtain Watchdog companion deltas for mandatory managed admission, exact controls
  (HOLD, OBSERVE, OPEN and RESET), receipts, independent qualification, standard ALSA only and
  rejection before activation. On suspected bypass verify immediate withdrawal of both inputs,
  digital containment and independent Watchdog shutdown. Agree the
  [C4c and REV01 boundaries](design.md#backend-input-on-suspected-dsp-bypass) for one earlier
  unavoidable Loopback write, strict fallback and independent D4 vetoes. Distinguish a missed
  1 ms target from a binding acceptance cutoff. No exception for DSP output to MOTU. Map the
  retired protocol-2 cadence of 5 ms and <4.8 ms worker gate to successor failure coverage.
  Retain independent 30 ms source expiry, guard, parent, physical and command bounds.
  Inventory each emergency origin with its original timestamp, pre-existing protection and feasible
  timing interval.
- [ ] 2.4 Obtain Controller, renderer, CarControl and destination owner review of serialized
  inhibited transitions, applied Main projection, current intent, independent pending demand,
  continuous control revocation and native conditional opening. Retain both 25 ms acquisitions.
  Reconcile tagged and raw clients and verify that no producer, helper or callback takes over
  polling. Agree the deferred checkout trigger and independent reader checks with Backend Manager.
- [ ] 2.5 Record deployment owner policy for matched versions, immutable rollback bundle and independently staged H4/M2, managed-clock, six-rate and diagnostic work. Identify the exact restore artifacts, acceptance scope and separate deployment decision.
- [ ] 2.6 **Blocked**, as is Watchdog WP1. Reconcile the
  [six owner agreements](../../../../CamillaWatchdog/openspec/changes/prototype-native-output-supervision/owners.md)
  and demonstrate a credible [joint timing budget](../../../../CamillaWatchdog/openspec/changes/native-wp0-enforcement.md#timing-intersection)
  on standard ALSA at 44.1 and 48 kHz before WP1. Agree independent oracles and use isolated
  prototypes with provisional section 6 fixtures. DSP 2.6 requires measured V3.3 results for
  emergency delivery, Controller authority and integrated opening at both rates, including failure
  injection, sustained healthy operation and whole-system wakeup attribution. No production freeze
  or migration with an unresolved gate.

## 3. Rebuild the standalone signal engine

- [x] 3.1 Define configured detector plan and geometry, validated signal/destination/target resolution, bounded per-geometry preallocation and explicit technical-limit errors. Verify pure in-memory plan preparation at the reviewed legacy shapes and representative other valid rates, blocks and lane counts, including cases beyond historical restrictions where supported; reject invalid geometry/targets without hardware dependencies.
- [x] 3.2 Port shape/finite/numeric checks, peak and deterministic trip attribution; verify with existing peak, invalid coverage and shared-destination fixtures including hazards on untargeted lanes and a later eligible read of a latched fault.
- [x] 3.3 Port sustained RMS, short/long power, crest/tone and frozen policies and their audio-time histories; run adapted policy tests and reference replay for thresholds, persistence, masked/paused thermal history, accelerated short-power observation and veto, not relying on external status cadence.
- [x] 3.4 Port signed DC and tweeter LF. Validate rounded coefficients, accumulator bounds and a separate conservative settling allowance for each geometry and corner. Export it with effective integration, persistence and required frames. Reuse equality, polarity, continuity, numerical and shared-lane checks. Independently replay the 192 kHz/32-frame, 200 Hz, −20 dBFS step against −24 dBFS with one-block integration and persistence. Require veto before readiness or explicit rejection.
- [x] 3.5 Port excursion model compilation, exact coefficient/settling validation, candidate and forwarded trajectories and numerical optimizations. Reuse model fixtures and reference displacement/limit/transition tests; verify candidate/forwarded history semantics, malformed models, shared loads and subnormal arithmetic at compiled geometry.
- [x] 3.6 Extract durable fault/history state and local observation evidence (not system admission); exercise baseline, required effective frame count, transient veto generation, compatible edits, incompatible retirement, reset/new fault and mute/ramp visibility against reference behavior. Ensure observations run without RPC/owner connection.
- [x] 3.7 Reuse existing test modules for common in-memory detector replay and document parity outcomes by detector, version, geometry, decisive frame and attribution. Score `8142520` separately from the `94de654` power and LF fixes. Retain the pulse-position, terminal heat and fluctuating LF regressions. Return unresolved differences for owner review. Verify unchanged healthy candidate samples and preserved detector behavior on identical reference final candidates; record intentional interface-level differences and any unported regression. Keep v4/v5 full-graph arithmetic differences separate from this detector parity evidence. Demonstrate standalone engine operation with no real device or external service.

- [x] 3.8 Select corrected power and LF for integration. Preserve complete simultaneous trips,
  primary attribution, ordered recurrence and recovery discontinuities. Verify exact reset,
  retained powers, competing trips and fresh qualification.
- [x] 3.9 Apply verified shutdown intervals once. Separate held previews from exposure and check
  the strict recovery threshold on all power-tripped speakers with power-enabled replays.
- [x] 3.10 Transfer compatible absolute powers across rate changes and model same-boot restoration
  from complete predecessor evidence. Reject missing or incompatible history and restart settling.

[Standalone results and replay](standalone.md#detector-comparison) · Both versions match their own
references. [D03](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#camilladsp-detector-versions)
selects corrected power and LF for integration. WP1 and 2.6 remain blocked.

## 4. Require managed protection for every playback graph

- [ ] 4.1 Enforce mandatory managed admission on the resolved v5 graph. Keep runtime state outside
  the schema. Require explicit managed protection, exactly one enabled guard after all processing
  and gains, full output and target coverage, actual geometry, precision and supported capabilities.
  Reject missing, null, signal-only, duplicate, disabled, bypassed, nonfinal and under-covered
  configurations before activation. Verify initial file and standby loads, SIGHUP, full YAML/JSON
  replacement, merge patch, pointer edits, overrides, implicit restart, recovery and a fresh run
  after Stop. Test omission versus retained merge fields. Invalid edits preserve the installed
  graph, plan, identity, hold, latches and compatible histories. Verify successful retirement
  cannot authorize downgrade. Retain detector independence from deployment policy.

  [Caller and transport checks](graph-validation.md#managed-callers-and-transport) cover the
  independent inventory, file and WebSocket paths, held transitions with supplied evidence and
  no-write MOTU negotiation at both rates. Keep the
  [17 December preview](graph-validation.md#design-and-observations) as historical evidence.
  Before closing 4.1, verify the installed plan and actual device together,
  live restart and recovery, and independent retirement of output, commands and evidence under
  inhibition. No activation until the guard, evidence, writer and Watchdog controls in §§4–6
  enforce the contract together.

- [ ] 4.2 Integrate the final-candidate engine after all processing and gains. Check every lane
  before conversion, including untargeted outputs. Contain the whole block and subsequent signal
  on failure. Verify missing lanes, numerical faults, decisive hazards, actual forwarded history
  and downstream identity in memory. Discard must supply no convertible signal. Compare healthy
  admitted samples with the pinned v5 reference separately from detector parity.
- [ ] 4.3 Preserve actual per-candidate Main volume provenance atop the native v5 fader; do not replace upstream Volume/mute/ramp code unless the ledger demonstrates a missing requirement. Verify startup ceiling, ramp reversal/resize, muted level changes, Aux ceiling and admitted ordinary fade behavior using the upstream v5 fader implementation and tests first, then focused reference cases only for absent behavior or provenance.
- [ ] 4.4 Bind the prepared guard plan and identities to the existing v5 validation/impulse/transformed FIR cache and config-update boundary; reuse upstream filter, capture dependency/sidechain and reload fixes, adding only missing guarantees from the ledger. Verify installed hash/taps match, configuration updates see correct processor dependencies and invalid plans or interrupted installs leave the previous state intact.

  [Phase 1 O](phase-1-o/README.md) exercises 4.2–4.4 on the retained pair in memory. It compares
  final candidates, applied Main gains and accepted PCM with ordinary beta 3 and checks containment
  and rejected replacements. Keep these tasks open for production ownership, concurrent edits and
  installation, including the distinction between source and detector positions after Discard.

- [ ] 4.5 Reuse EnginePipeline, the four-party startup barrier, RT channels and native control
  paths. Add missing bounded servicing, installation acknowledgement, ordered edits and
  shutdown/reopen guarantees. Verify idle capture, backpressure, Stop, exit, disconnect and failed
  reopen/config races. Recheck admission before restart. Verify ordinary managed startup does
  not wait for finite checkout readers.
- [ ] 4.6 Start every run held. Verify missing, lost and replaced authority, interruption,
  held observation, exact PRE_RELEASE treatment and decisive-candidate vetoes. Extend the
  +0.01 dB and same-block regressions through OPEN. Deny readiness alone and premature NORMAL.
  Verify fresh OBSERVE and the full window after rejected OPEN, admitted mute fade and closure
  before the first unmute or reversal sample. RESET preserves compatible heat and stays held
  until fresh qualification and OPEN.

## 5. Integrate protected evidence with standard ALSA

- [ ] 5.1 Bind assessed signal or intentional containment zeros to the current DSP instance,
  device, graph, gains, frame range, stream, generations, protection history and original ends.
  Verify conversion and authorize the exact immutable PCM before any signal offer. Test rejected
  storage, missing decisions, conversion failure, lost publication, substitution, wrong ranges,
  stale generations and expiry at the actual writer boundary.
- [ ] 5.2 Adapt the upstream standard ALSA loop with minimal hooks for authorization, accepted
  prefixes and hardware consumption. Derive conservative source intervals from negotiated
  geometry. Exercise first write, partial write, EAGAIN, retry, stall, device errors, disconnect,
  XRUN and suspend. Debit 17 of 256 frames once, allow only the unchanged eligible 239 in order,
  and quarantine unknown acceptance. Verify frozen prior authorization at a later trip, independent
  limits and the combined 41 ms ceiling in design §6.
- [ ] 5.3 Reject every unsupported playback path before activation, including threaded ALSA,
  non-ALSA and ambiguous or unknown builds. Verify explicit failure without fallback on startup,
  replacement and recovery, with no change to upstream threaded ALSA source.
- [ ] 5.4 Preserve priming, pause, trimming and recovery while distinguishing synthetic padding
  from stamped zeros. Extend the independent excursion replay in design §6 with 256 zeros before
  frame 100,352 and no dropped candidate. Verify immediate retirement of dependent predictions
  and queued suffixes, exact prefixes, new baseline, full settling, fresh OBSERVE and OPEN.
  Check latch and thermal continuity across restart.
- [ ] 5.5 Report requested and negotiated capture and playback dimensions separately, backend identity and actual evidence capability. Preserve v5 `GetBufferLevel`. Verify independent measured occupancy on protected standard ALSA with rate adjustment on and off, including nonempty PCM with the estimator disabled, invalid readings and differing endpoint buffers. Check the Watchdog diagnostic consumer and show occupancy alone cannot advance consumption. Reject false hardware-ring claims on plugin paths.
- [ ] 5.6 Verify queued-sample fences on hold, graph/backend/reset changes, abandoned playback and reopen on standard ALSA, including exact accepted prefixes and truthful completed-write RMS, presence, activity and conversion evidence. A generation retirement cannot relabel stale samples as current progress.
- [ ] 5.7 Trace every signal offer and accepted prefix at 44.1 and 48 kHz on managed standard
  ALSA using authorized software devices or fixtures. Reproduce the
  [A3 controls](../../../../CamillaWatchdog/openspec/changes/native-wp0-replays.md#no-unassessed-dsp-output).
  Pass the healthy marker, contain the peak and remove lane 23 alongside the frame 37 peak.
  Show that ignoring Discard exposes the marker in the isolated control and the integrated writer
  offers none of it. Include held startup, edits, pause, stall, gap, partial writes, reset,
  restart, recovery and silence. Record actual coverage, comparison regressions and unproved
  hardware effects. No physical credit from fixtures.

## 6. Implement protocol 3 publication, controls and identity

Use the reviewed semantics from 2.2–2.4 for the prototype. Finalize production compatibility only after the feasibility decision in 2.6.

- [ ] 6.1 Define the versioned offline export of canonical prepared graph, resolved effective detector geometry/policies, algorithm identity and referenced FIR data; separate declared provenance and requested geometry from live observations. Verify canonical ordering, identity change/roundtrip and offline export without device access.
- [ ] 6.2 Define typed facts, operations, results and versioned read-only `GetProtectionStatus`
  in the v5 schema and generated documentation. Verify normal configuration, lifecycle, volume,
  mute and diagnostic reads. Distinguish invalid, absent, paused and stopped facts. Test coherent
  non-consuming snapshots and rejection of all WebSocket protection commands, including reset.
- [ ] 6.3 Bind HOLD, OBSERVE, OPEN and RESET exclusively to the current Watchdog session and
  generations. Verify authentication, epochs, queued versus terminal results, idempotency,
  invalid order, expiry at equality and bounded disposition on pause, backend retirement and
  backpressure. Reject independent reset and stale owners. No user-control or hardware effects.
- [ ] 6.4 Check owner-level races at the candidate boundary. Exercise stale OPEN, simultaneous veto, mask, unmute, expiry, generation change, immediate retrip and reset-floor handling. Verify successful OPEN selects NORMAL only on the following candidate. Retain the old-epoch settlement exception solely for eligible operations.
- [ ] 6.5 Implement bounded publication and one authenticated Watchdog session. Verify registration
  before baseline, coherent per-owner records, cross-lane watermarks, coalescing, applied Main timing,
  interruption and activity history, overflow, reader stalls, retirement, rebind and skipped-read
  trip retention. During inhibited checkout only, verify two independent read-only cursors,
  pristine frame-zero checks and one deferred start at the ALSA boundary under design §5. Reject
  early capture or priming, uncertain trigger and either reader's loss. No audio allocation or wait
  for readers during processing.
- [ ] 6.6 Implement direct emergency indication and durable restriction at each source. Carry independently advancing safe prefixes for guard and conversion. Identify the applicable PCM writer protection separately. With a native mock receiver suppress the wake and freeze the publisher together. Verify independent expiry, prior-deadline precedence, preserved first attribution and no false credit from other progress, telemetry or consumption.
- [ ] 6.7 Deliver shared positive and negative replays for the managed ABI, exact controls, versioned v5 snapshot and offline export. Verify both actual encoders and consumer decoders against independent expected results, including malformed telemetry alongside an eligible trip, protocol-2 rejection, missing capabilities and alternate backend identity.

## 7. Build and provenance, documentation and test instrumentation

- [ ] 7.1 Retain the pinned v5 workspace, minimum toolchain and reproducible release provenance.
  Verify standard ALSA, threaded rejection, useful upstream feature comparisons, diagnostic-off
  builds, archive builds and dirty development builds where supported. Report unsupported playback
  capabilities. Separate changes to upstream files from new modules and check upgrade effort
  against a later upstream revision without changing the pin.
- [ ] 7.2 Reuse upstream dummy fixtures offline and applicable end-to-end tooling. Adapt only
  the bounded feature-gated diagnostic capture and replay needed for qualification. Derive
  geometry and PCM representation from the actual stream. Verify capture is absent in feature-off
  builds, incomplete captures cannot qualify and diagnostics preserve exact samples, evidence and
  guard decisions. Keep native measurement diagnostics separate and record any port dependency.
- [ ] 7.3 Document mandatory managed graphs, held startup, Watchdog authority, v5 client migration,
  standard ALSA and unsupported-path errors. Verify examples, effective dimensions, timing,
  evidence, user controls and the distinction between offline checks and qualified playback.
  Keep physical route and approval lists out of detector constraints.

## 8. Software candidate acceptance

- [ ] 8.1 Run applicable pinned upstream comparisons, detector, integration, supervisor, backend
  and codec regressions, feature checks, workspace formatting and Clippy. At 44.1 and 48 kHz
  require valid held startup, controlled opening, useful managed playback and recovery plus
  negative controls for every forbidden entry path in 4.1, 5.3 and 6.2–6.3. Require the exact
  PCM checks in 5.7. A system that never opens fails. Record commands, failures, reused coverage,
  parity and any build or audio regressions.
- [ ] 8.2 Verify effective windows, dimensions, clock adjustment, standard ALSA evidence and
  unsupported-case rejection. Exercise historical and other supported geometries, including a
  representative higher rate, offline. Verify algorithms, speaker calibration and routing
  independently. No transfer of playback approval to another rate or geometry.
- [ ] 8.3 Review the implementation against the ownership table. Check device-free engine use,
  separation of deployment policy, isolated native IPC and minimal upstream changes. Demonstrate
  mandatory admission and exclude bypasses and independent reset. Check for duplicate upstream
  fixes, justify technical constraints and use behavioral regressions for observable guarantees.
- [ ] 8.4 Benchmark protected standard ALSA with representative load. Measure guard and conversion work, direct indication, publisher gaps, queued output, control and receipt latency, allocation and subnormal costs. Attribute wakeups across all participants, including quiet, held, failed and reconnect states. Verify no protection queries by Watchdog, emergency scan or displaced polling. Record limitations and block migration if the joint timing window is empty.
- [ ] 8.5 Deliver the rebuild software candidate and port ledger with source/algorithm/executable provenance, export/replay fixtures, required companion contract versions and acceptance matrix. Verify the reference branch and independently staged deployment plans remain intact. Mark software-ready separately from physically qualified.

## 9. External integration and deployment acceptance gates

These tasks are shared acceptance dependencies. Record linked owner outcomes, or keep them pending. Target access and physical qualification require separate authorization and the hardware owners' existing procedure. No test in sections 1–8 satisfies these gates automatically.

- [ ] 9.1 Link matched Watchdog, Controller, renderer and producer acceptance. Verify strict
  mismatch rejection, exact hold and recovery, independent expiry, continuous revocation through
  at least 500 ms of pre-grant demand, silent stalls, missed invalidations and owner replacement.
  Exercise one-use native opening with >10 ms headroom, immutable first handoff deadline, strict
  grant overlap, final PCM fencing and demand cancellation under load. Verify inhibited checkout
  separately at both rates, including silent join strictly before writer start +2 s, independent
  readers, held assessment (③), complete post-OPEN MOTU ring consumption (⑤) and seal before Stop.
- [ ] 9.2 Record the Buildroot owner matched v5 bundle with mandatory managed graphs, compatible
  clients, dependencies and toolchain, actual configured/negotiated geometry, standard ALSA build
  and capability, clock selection, immutable FIR/route/profile identities, pinned binaries and
  archives and reproducible whole-bundle rollback. Verify inhibited launch and reopen, reject
  mixed versions or wrong bindings and obtain separate image-level MOTU USB delivery proof (⑥).
- [ ] 9.3 Record separately authorized qualification at 44.1 and 48 kHz, then each later rate
  before use. Verify every PCM submission under A3, independent algorithm, calibration and routing
  checks and guarded manual replacement after incomplete assessment. On suspected bypass verify
  immediate withdrawal of both inputs, digital containment and independent shutdown. Score
  [C4c and REV01 case C](design.md#backend-input-on-suspected-dsp-bypass) separately from A3.
  Check valid prior commitment, original loss without notice, cancellation, aggregate frame
  ceilings, exact prefix, quarantine, cleanup, D4 and strict fallback. Fail timing on a missed
  1 ms execution target even if the same unavoidable write may still complete. Verify fatal
  shutdown failure blocks release through repair, verified off and full qualification. Grant
  neither failed layer protection credit. Score direct and suppressed indications, stalled
  publishers, pre-publication suspension, conservative source expiry and end-to-end guard, parent,
  physical and acknowledgement limits from V3.3 §10. Include independent inhibition, process loss,
  stall, suspend, disconnect, held RESET, startup, unmute, both rate directions and held-item
  presentation. Retain all failed and inconclusive evidence. No transfer across bindings or from
  disconnected to connected amplifiers.
- [ ] 9.4 Record approved replacement handoff and rollback demonstration under confirmed inhibit, with fresh profile and generation evidence before any release. Preserve legacy qualification, keep higher-rate/clock migration gates independent and require the separate deployment owner decision before activation or retirement of the legacy candidate. Leave the change unqualified while any required gate is absent.
