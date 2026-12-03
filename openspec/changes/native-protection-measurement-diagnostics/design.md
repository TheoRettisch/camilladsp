# Design

## Context

See [proposal](proposal.md). This fork already builds only on 64-bit Linux
with f64 processing and exact Git/archive provenance (`build.rs`).
`PROTECTION_TEST_CAPTURE.md` and `src/protection/capture.rs` describe
feature-gated Start/Stop capture; `src/protection/wire.rs` dispatches the
feature-specific requests. `testdata/protection-parity.yml`,
`src/protection/lifecycle_tests.rs` and the exact sample/conversion capture
fixture already exercise real pipeline and guard paths without ALSA.

The companion Watchdog tree currently owns the source overlay
(`tools/prepare_protection_measurements.py`), Rust recorder and seal tests.
Its S3 generator and overlay even pin different revisions. Use their
behavior and tests as migration inputs, not their source hashes as a new
native constraint. The consumer proposal is
`CamillaWatchdog: decouple-s3-measurement-tooling`; the DSP producer is this
change. Their specifications define the coordinated completion gates.

## Goals / Non-Goals

**Goals:** Keep diagnostic observation compiled with the types and lifetime
boundaries it observes; provide a native prediction interface which survives
ordinary DSP revisions; provide exact, independently selectable artifact
provenance to the Watchdog.

**Non-goals:** General-purpose graph exploration, arbitrary rates/ramps,
synthetic target timing, guard-bypass fixtures, changing control or protection
protocol, production signal behavior, deployment image/configuration or
physical qualification. G6's source-specific queue-fencing experiment and
canonical capture-build contract are not migrated by inference.

## Decisions

### 1. Native observer under the existing feature

Move the general recorder into `src/protection/measurements.rs` and the two
Watchdog Rust regression files into native DSP suites. Follow existing
`cfg(any(test, feature = "protection-test-capture"))` patterns for internal
test access; exported diagnostic CLI/RPCs must be unavailable in ordinary
production binaries. No new production config flag or source overlay.

| Native owner | Responsibility |
| --- | --- |
| `protection/measurements.rs` | 1,024-slot recorder, session high-water, record/loss snapshots, owner identity |
| `protection/capture.rs` | 128-slot loss-aware sample capture, seal/drain and Stop retirement |
| `protection/wire.rs` and WebSocket dispatch | Strict feature-only RPC schema and dedicated connection scheduling |
| `protection/control.rs`, `protection.rs` | Passive enqueue, candidate assessment and command-application observations with original causal boundaries |
| `processing.rs` | Real processing-owner TID registration/retirement and pause/service/resume observations |

Reuse existing fixed copies, nonblocking producers, monotonic timestamps and
recorded control/guard identities. Register only the actual owner at processing
loop entry; use a lifetime guard to retire on all exits. Hooks must not
duplicate or reorder production decisions. Do not introduce blocking or
allocation on observation paths, including teardown: the final storage
owner must remain off the audio thread. The RPC owner snapshots before
serializing and retains existing incomplete-window semantics (a missing end
bracket never proves completion).

Retain Start/Stop capture RPC names and payload semantics; add
`SealProtectionTestCapture`, `StartProtectionMeasurements`,
`StopProtectionMeasurements`, `GetProtectionMeasurementOwner` natively.
Preserve the existing consumer-visible diagnostic fields or coordinate their
versioned replacement in the companion change. Set SCHED_OTHER/0 only on
the separate short-lived measurement WebSocket connection, preserving
affinity and ordinary production control/status scheduling. Fail the diagnostic
if demotion fails, including owner lookup. Stop/bulk serialization remains
after the observation checkpoint, not on the status connection. Feature-off
builds retain neither added state nor handlers. The alternative of keeping a
source-edit generator would preserve the very compile-time blind spot we
are removing.

### 2. Seal is a producer admission boundary, not a completion claim

Currently `Capture::begin` serves both guard and conversion writers. Split
their admission semantics under the short existing capture-session
synchronization: Seal atomically closes new guard admissions for the exact
session, including a ledger of already accepted frame ranges/epoch identities.
The ledger must cover an admitted in-flight guard before Seal can exclude
its conversion. Publish eligibility at admission, not only after a guard
finishes. Track bounded matching identity/ranges; never use a process-global
frame maximum across resets, reloads or backend changes.

A conversion already admitted or still pending for an eligible guard remains
capturable during drain. Reject/mark incomplete ambiguous, abandoned,
duplicated or cross-epoch joins; retain the existing policy for any leading
conversion boundary, without accepting it as a trailing match. Seal uses
positive session ID and a monotonic boundary receipt; wrong, reused or
missing session is an error. No waiting on the audio owner. Stop remains
the only bounded retirement/reclamation path (100 ms). It exports the loss
and record completeness information; both DSP and consumer must refuse
missing eligible conversions even with zero overflow. Keep all records within
the fixed pool and fail closed rather than enlarge the buffer.

Test the race where a guard is admitted, Seal happens, then its copy completes
and conversion arrives; also wrong/reused ID, unrelated later guard,
contention/overflow, missing conversion, reset/backend retirement and Stop
with an outstanding writer. Prefer expanding existing capture tests to
another separate simulator.

### 3. Offline same-executable evaluator

Add a feature-gated CLI branch in `src/bin.rs`, adjacent to
`--export-protection-profile`, returning before device/server setup. A
provisional spelling is `--review-protection-s3-input`. It accepts a selected
complete graph, exact periodic PCM input, method ID and requested quarter.
Use strict types, finite file/sample/frame/work bounds and structured success
or failure. Do not add a second mathematical kernel or build a separate
evaluator binary. Its output is a prediction in offline frame coordinates,
not an observed wall-clock timestamp or parent proof.

- Validate the full graph with the normal config path and resolve the effective
  pipeline, policies and ramp; refuse unsupported geometry, input format/route
  assumptions and non-destination-specific peak cases.
- Reuse `Pipeline::from_config` and actual `process_chunk` path, real main
  `Volume`, `ProcessingParameters` and `Guard` install/processing. The
  existing lifecycle fixtures demonstrate how to exercise normal local
  control qualification in-memory. Repeat and map the exact PCM into the
  selected aggregate geometry with the reviewed method's conversion semantics;
  settle input and -30 dB volume and verify healthy candidate and qualification
  with ordinary local state transitions, not forged state.
- Apply the same ordinary main-volume target of 0 dB; independently observe
  the first genuine guard trip from the actual candidate. Report actual
  reason, policy/destination, frame and offset and evidence of the entry state.
  Reject clipping, distinct earlier/competing trips or trip outside the
  requested quarter or capture window. Simulate only the bounded input and
  local frames needed for qualification and the fixed ramp/observation;
  unsupported or stalled evaluation fails rather than changing parameters.
- Use the six-destination `testdata/protection-parity.yml` as the logical
  basis of a maintained offline S3 fixture. Keep it in this repository, not
  a duplicated Watchdog config. Its synthetic destination/route identities
  are meaningful for tests only. A physical graph and MOTU catalog/feeder
  binding are independently selected bench artifacts.
- Method `s3-volume-ramp-v1`: 48 kHz, 256 frames, 24 outputs, four-channel
  aggregate with FL/FR music entering AUX0/1, existing S32_LE periodic
  F32-exact stereo format, actual 400 ms main ramp. Use the current
  250 ms opening / 170 ms capture / 30 ms drain and 128-record budget as
  feasibility constraints; scheduling and actual capture coverage are
  separately checked on target. Do not silently accept another ramp or use
  a synthetic ramp irrespective of config. Four 64-frame quarters are the
  method, not a choice of fixed DSP hashes.

The Watchdog chooses a bounded sequence of waveform candidates and consumes
native predictions to select four inputs; DSP does not own experimental
search/population policy. Native evaluation cannot independently prove its
own correctness; raw target capture and status/parent evidence remain the
consumer's authority.

### 4. Shared cross-repository interface and build handoff

Publish a native diagnostic capability and report schema (initial versions 1)
with explicit version and method identifiers. The exact names of CLI options
and JSON fields can be finalized before implementation; the following content
and validation are the stable contract for the companion design:

| Producer artifact | Required content |
| --- | --- |
| Native capability description | diagnostic schema(s), supported RPCs and observation schemas, capture capacities/seal semantics, evaluator method/report version, fork and executable binding |
| Per-PCM native report | schema/method/result, source fork and executable identity binding, supplied graph artifact and exported graph/profile identity, PCM digest/format/size, resolved dimensions/ramp and entry volume, qualification/healthy-entry outcome, requested quarter, observed-in-evaluator first trip kind/policy/destination/frame/offset and eligibility/error |
| Paired build provenance | clean source/archive identity and full fork revision, lockfile/source provenance hashes, target/toolchain/build options, feature set for each executable, exact executable hashes, matching ordinary profile-export identities |
| Fixture and interface docs | supported method/geometry, input/CLI/report contract and test-only scope; no physical identity enrollment |

The consumer freezes these exact bytes and validates consistency to its
independently supplied candidate digest. No version inference from Git SHAs,
missing-capability fallback or deriving trust from a live status reply.
Where a report cannot self-report its executable hash, the invoking
preparation owner measures and binds the exact file it executes and retains
the raw report; it may not substitute another executable or claim verified
provenance just from a self-reported revision. A target binary unable to run
on the preparation host must be evaluated in a compatible device-free
environment using those same bytes, otherwise preparation is unsupported.

Use existing `build.rs` source checks and locked builds from a clean selected
Git revision (or identified archive). Same lock, toolchain, target, flags and
features except the test feature; keep outputs separate. Use both binaries'
`--export-protection-profile` against the selected graph and compare complete
production-contract content, allowing only documented non-policy diagnostic
metadata differences. Record identities rather than pinning a constantly
updated S3 commit in source. No dummy patch hash. The separate canonical
capture-build qualification contract is explicitly outside this migration.

## Risks / Trade-offs

- [Observer races conceal loss] → explicit seal-admission/epoch ledger and
  native race/retirement tests; any incomplete copy or join invalidates evidence.
- [Recording changes real-time behavior] → compile-time exclusion, fixed
  record bounds and separate scheduling; measure actual overhead in any
  claimed target population, never subtract it.
- [Offline results are mistaken for target facts] → method-specific prediction
  schema and explicit non-qualification; Watchdog independently reviews
  captured output and normal healthy-start receipts.
- [Build from dirty sources or half-migrated interfaces] → existing provenance
  checker remains intact, paired clean builds with export equality and consumer
  cross-artifact tests precede cutover.
- [Graph policy or native ramp evolves outside the method] → unsupported or
  no feasible prediction, not policy changes. Extending methods is separate.

## Migration Plan

1. Agree the native schema and capability/report/build handshake with
   `CamillaWatchdog: decouple-s3-measurement-tooling`; integrate owner
   recorder, sealing and migrated Rust regressions in this tree first.
   The consumer keeps original maintainers/observations until the producer
   contract is available; do not refresh the external source pins.
2. Add offline evaluator and DSP-owned fixture. Verify native feature-off/on
   suites, actual guard/Volume behavior, paired build provenance and
   production export equality. Supply the feature-enabled executable and
   associated artifacts to the companion change for offline integration.
3. Watchdog consumes these contracts, migrates general owner consumers,
   stages candidate bindings and verifies replay and refusal paths. Only
   after successful cross-repo integration does it delete the general
   overlay generator and duplicated Rust regressions. Keep G6 separately
   source-gated and preserve historical tooling/evidence under its original
   identities. Do not change the canonical capture-build record.
4. New physical S3 readiness is conditional on independently reviewed live
   graph/catalog and route/image artifacts. A new commit does not require a
   population; new population and final-stack claims have their existing
   separate measurement and deployment gates.

Rollback during integration means using the original tool/build/evidence
pair for its original scope or disabling the unsupported diagnostic on
new builds; never treating one side of the old/new contract as interchangeable.
No production installation is part of this change.
