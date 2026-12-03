# Spec Delta

## Purpose

Maintain bounded test-only DSP diagnostics and native offline S3 predictions
independently of DSP revisions, without changing the production protection
contract or conferring physical qualification.

## ADDED Requirements

### Requirement: Native measurement functionality is compile-time isolated

The existing protection-test-capture feature SHALL provide supported,
versioned native sample capture, sealing, owner measurements and offline S3
evaluation. An ordinary feature-off build SHALL contain no diagnostic storage
or hooks, SHALL reject all sample/owner diagnostic RPCs and SHALL reject the
offline evaluator command. Neither build SHALL change guard, control,
processing, playback, status, admission or production protection policy
because measurement is available or active. There SHALL be no runtime switch
to enable instrumentation in production or to bypass protection.

Diagnostic RPC handling SHALL use its own connection thread, with
SCHED_OTHER/0 established before capture/measurement allocation, processing,
serialization, socket send and destruction. Failure to establish this policy
SHALL reject the diagnostic operation. Existing affinity and ordinary
production status/control and audio owner scheduling SHALL remain unchanged.
Producers SHALL perform only bounded, nonblocking observation; they SHALL
NOT allocate, serialize, do file/socket I/O or block on diagnostic work.

#### Scenario: Diagnostic commands on an ordinary executable

- **WHEN** sample capture, sealing, owner measurement or offline input evaluation is requested from a feature-off executable
- **THEN** it rejects the request and provides no diagnostic storage, handler or alternate production path

#### Scenario: Diagnostic connection policy cannot be established

- **WHEN** an observer request cannot establish the required diagnostic scheduling policy
- **THEN** it returns an error without changing the production status/control or audio owners' scheduling

### Requirement: Native bounded owner observation preserves causal evidence

The feature SHALL expose StartProtectionMeasurements, StopProtectionMeasurements
and GetProtectionMeasurementOwner, preserving the existing general
owner-observation semantics for paused-control and other supported cases.
Start/Stop SHALL use positive strictly increasing process-local measurement IDs,
reject wrong/reused IDs or overlapping sessions, and report incomplete sessions
rather than silently discard them. The owner recorder SHALL have 1,024 fixed
event slots, nonblocking fixed-size producer copies and explicit loss for
exhaustion, contention, clock failure or incomplete causal observations.
Stop SHALL export bounded records and loss/coverage metadata outside producers.

Observation SHALL retain causal enqueue and application brackets, pause,
paused control service, candidate-assessment and resume boundaries, exact
command/expected-state and guard qualification/active/veto/trip/frame/epoch
identities where actually available. It SHALL distinguish queued from applied,
running candidate-bound from control-only application, and an incomplete
bracket from a completed operation. No observer SHALL change command or
qualification semantics. GetProtectionMeasurementOwner SHALL report the
actual registered processing-owner TID and source identity, retire registration
when that loop exits, and refuse to invent a live owner. Replies SHALL bind
schema/capabilities, fork revision, process, boot and time namespace and
CLOCK_MONOTONIC evidence as applicable.

#### Scenario: Paused control with a pending command

- **WHEN** a command is enqueued, the actual processing loop pauses, and the owner applies or rejects it while paused
- **THEN** the recorder preserves the ordered, attributable boundaries and exact observed state; enqueue acknowledgement alone cannot prove application

#### Scenario: Recorder overflow or truncated operation

- **WHEN** observations exceed capacity, a copy is contended, an operation spans the window boundary or its causal completion is absent
- **THEN** the reply exposes loss or incompleteness and cannot certify the missing evidence

#### Scenario: Processing owner exits

- **WHEN** the registered processing loop retires
- **THEN** owner lookup no longer reports that TID as a live registered owner, even if a thread identifier is later reused

### Requirement: Sample capture sealing preserves eligible trailing conversions

The feature SHALL preserve the existing 128-record preallocated sample capture
pool, exact candidate/forwarded binary64 samples, exact interleaved converted
PCM and clipped counts, frame/epoch/trip/process identity and existing
timestamp meanings. SealProtectionTestCapture SHALL use the active
positive capture ID, reject wrong/reused IDs, atomically close admission of new
guard records without stopping processing or changing guard/output behavior,
and return a matching seal boundary/receipt. Guard records already admitted at
seal SHALL either be fully accounted for or make the result incomplete.
Eligible trailing conversions for all retained guards, including admitted
in-flight guards, SHALL continue to be collected through the last eligible
frame in the matching epoch. A conversion from a retired epoch SHALL NOT
complete another epoch's record.

Stop SHALL retain the existing bounded 100 ms writer retirement contract,
reclaim only after writers retire, and refuse a new Start while unfinished
storage remains. Exhaustion, contention, abandoned writers/records, incomplete
or mismatched guard/conversion joins and missing trailing conversion SHALL
invalidate evidence even if other capture counters report no loss. Seal
SHALL NOT discard evidence, increase pool capacity or pretend capture is
complete merely because recording stopped.

#### Scenario: Seal races an admitted guard and its conversion

- **WHEN** a guard record admitted before sealing completes and its eligible conversion arrives during drain
- **THEN** both are retained and attributed to the same capture/epoch or the result is explicitly incomplete; later unrelated guards do not enter the sealed session

#### Scenario: Epoch retirement or stop before drain completes

- **WHEN** an epoch changes, a trailing conversion never arrives, or a writer cannot retire within Stop's bound
- **THEN** incomplete evidence is rejected, with no cross-epoch join or premature pool reclamation

### Requirement: Native offline S3 evaluator uses real protection behavior

The feature SHALL offer a bounded, versioned, offline S3 input evaluation
command on the same executable selected for target observation. It SHALL load
the supplied complete graph using ordinary configuration validation, process
the supplied exact candidate PCM via the actual pipeline, main Volume behavior
and guard under a locally exercised normal healthy-entry/qualification state,
and apply the ordinary main-volume transition. It SHALL report the first
genuine protection trip with its destination/policy/type and frame/chunk
location and relevant candidate and eligibility observations. It SHALL NOT
replace guard/pipeline/filter math with a separate prediction model, override
production policy, manufacture a trip, open audio devices, start a server,
access GPIO or modify installed configuration.

The initial method, s3-volume-ramp-v1, SHALL admit only supported graph
properties: 48 kHz, 256-frame chunks, 24 output channels, four-channel
aggregate capture geometry, destination-specific peak trip, ordinary -30 to
0 dB main-volume transition and the actual 400 ms ramp. The evaluated input
and first trip SHALL be compatible with the 250 ms opening, 170 ms observation
and 30 ms conversion-drain schedule and 128-record pool, and a requested one
of four 64-frame quarters. A DSP-owned diagnostic fixture SHALL derive from
the six-destination parity graph; its synthetic route SHALL NOT serve as a
physical MOTU binding. The evaluator SHALL check graph properties rather than
a fixed DSP revision or permitted graph fingerprint.

The report SHALL be bounded and machine-readable, carry the supported report
and method versions, selected fork/build identity, graph/profile and exact
PCM identity, applicable geometry/ramp, entry qualification observations,
first-trip detail, requested and predicted quarter, and an explicit
supported/infeasible/error result. Invalid configuration/PCM, unsupported
properties, missing healthy entry, wrong/absent/competing trip, incomplete
evaluation or finite-budget exhaustion SHALL return no eligible prediction.
Offline success SHALL grant no target timing, physical release, protection
correctness proof or deployment credit.

#### Scenario: Compatible graph and revised DSP implementation

- **WHEN** a valid selected graph and PCM are evaluated by a later feature-on executable implementing the same diagnostic method
- **THEN** prediction reflects that executable's actual pipeline, Volume and guard, with the exact revision and graph/input identity in the report

#### Scenario: Unsupported evaluation request

- **WHEN** the graph, ramp, input, qualification or first-trip location is unsupported or infeasible under the fixed method and evaluation budget
- **THEN** no eligible prediction is emitted, no device/server is started and no configuration or policy is changed to manufacture feasibility

### Requirement: Native observer build identity is independently verifiable

A native observer and corresponding production executable SHALL be buildable
from the same clean selected Git revision or explicitly identified source
archive, with the same dependency lock, target/toolchain/build options except
the test feature and necessary output location. Existing build provenance
validation SHALL remain enforced, including rejection of dirty Git sources
and unidentifiable archives. Diagnostic capability and report schema versions
SHALL be discoverable from the selected feature-on artifact independently of
a source overlay. Both executables SHALL support ordinary offline protection
profile export for the same selected graph and SHALL agree on all production
protection-contract fields.

The paired build record SHALL identify exact source provenance, dependency
and build settings and both executable byte identities, and reference the
export identities. Native diagnostic code SHALL be part of the recorded source;
no external patch or dummy patch hash SHALL be required. Changes in source or
binary identity SHALL produce new measurement provenance rather than require
changes to a globally pinned diagnostic tool. Feature-on artifacts SHALL
remain distinct non-production measurement artifacts.

#### Scenario: Paired profiles differ or revision is unproven

- **WHEN** one build has different provenance/settings beyond the diagnostic feature, missing identity, or a differing production-contract export
- **THEN** the pair is ineligible for a reviewed native measurement binding
