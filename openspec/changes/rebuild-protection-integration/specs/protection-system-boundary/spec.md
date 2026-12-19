# Spec Delta

## Purpose

Define a narrow, versioned protection evidence and control boundary with independent external authority, explicit compatibility and qualification rules for transitioning from the previous integrated fork.

## ADDED Requirements

### Requirement: External owners retain exclusive system responsibilities

CamillaDSP SHALL detect and contain hazards and report local facts. Watchdog SHALL own binding approval, deadlines, qualification, reset authorization, hardware, thermal checks, inhibition and release. Controller SHALL own serialized managed transitions under confirmed inhibition and content admission. Buildroot and ingress owners SHALL supply approved assets, devices and clocks. CarControl SHALL retain user intent and recovery permissions.

#### Scenario: Hardware or clock migration
- **WHEN** an externally reviewed deployment changes its supported clock/PCM geometry while preserving valid detector configuration
- **THEN** Watchdog and Controller can change their selected profiles and deployment inputs without a new detector-specific allowlist or safety policy in CamillaDSP

#### Scenario: Controller requests recovery
- **WHEN** Controller requests a new rate or resumes a content session
- **THEN** it cannot independently release the amplifier, clear the Watchdog latch or treat DSP detector readiness as a content grant

### Requirement: Truthful versioned evidence and exported identity

The DSP SHALL expose bounded, non-consuming status and versioned offline export from the same
canonical installed or prepared graph, detector plan, resolved geometry, algorithm versions and FIR
inputs. Separate executable provenance and declared configuration from process, managed state,
actual geometry, backend build, negotiated transport and evidence capability. Absent, stopped,
invalid or incompatible states SHALL NOT imply current managed playback or approval.

#### Scenario: Export and corresponding installed graph
- **WHEN** a graph and its assets are prepared offline and installed unchanged
- **THEN** offline and live semantic identities agree and status separately reports actual negotiated hardware facts without inventing them offline

#### Scenario: Source or identity changes despite a responsive status connection
- **WHEN** progress is stale, a generation retires, the selected backend lacks consumed-frame evidence or a live graph differs from the offline entry
- **THEN** the facts expose that distinction and do not assert deployment approval or produce replacement healthy evidence

### Requirement: Managed protocol 3 has one live authority

One authenticated local protocol 3 session SHALL carry pushed evidence, managed controls and correlated results between DSP and native Watchdog. It SHALL bind versions, process lifetimes, boot, monotonic clock domain, profile, stream and generations. Register before baseline and reconcile restrictive state before admission. Production Watchdog SHALL NOT request protection snapshots or use a polling fallback in any state.

#### Scenario: Trip during subscription or reconnect
- **WHEN** a trip precedes or overlaps the initial baseline, including after a missed wake
- **THEN** the new session reconciles the latched origin under inhibition and receives no inherited release credit

#### Scenario: Managed owner lost
- **WHEN** the session closes, a peer changes identity or a required channel becomes unusable
- **THEN** managed forwarding and release authority are withdrawn, with fresh inhibited binding required before reopening
- **AND** a responsive WebSocket, second owner or stored snapshot cannot replace the session

### Requirement: Inhibited checkout retains the same protection boundary

Both finite checkout trials SHALL require managed standard ALSA, continuous independent physical
inhibition and no music grant. Only during these trials may Controller and Backend Manager each
read bounded DSP history independently from frame zero. Neither may command protection, grant
release, block audio or substitute for the other. Loss of either reader's required evidence SHALL
stop checkout writes.

#### Scenario: Deferred checkout start
- **WHEN** DSP has applied Watchdog HOLD and OBSERVE and Watchdog verifies both readers saw
  the same pristine attempt before DSP signal capture or playback priming
- **THEN** Backend Manager can execute the Controller-reserved start once, subject to DSP recheck
  at the trigger, with no additional protection command or opening authority

#### Scenario: Assessment and forwarding are scored separately
- **WHEN** checkout traces numbered input while held and a separate complete sequence after
  Watchdog OPEN
- **THEN** held assessment covers real input through the final guard, including the zero tail
- **AND** forwarding requires matching converted bytes, accepted prefixes and actual MOTU ring
  consumption through the last frame, with separate USB delivery proof for system qualification

### Requirement: Evidence preserves order and interruptions

The DSP SHALL push original intervals, epochs, floors, counters, coverage, observation, applied Main, conversion, forwarded telemetry, occupancy, activity and restrictive generations. Only uninterrupted positive progress with provable coverage may coalesce. A missing predecessor, unresolved restriction, overflow or lost outcome SHALL invalidate authority. Reader backpressure SHALL NOT block audio.

#### Scenario: Newer positive overtakes a restriction
- **WHEN** routine progress arrives ahead of an intervening veto, mute edge, invalidation or terminal result on another lane
- **THEN** the consumer cannot admit the positive across the missing history, and retains the original interruption even after health returns

#### Scenario: Planned stream retirement
- **WHEN** a managed profile changes under an independent hold
- **THEN** eligible old trips and outstanding outcomes are reconciled through the outgoing terminal watermark before rebind
- **AND** returning to the same nominal rate cannot revive an earlier attempt

### Requirement: Direct emergency indication and independent expiry

Every emergency origin SHALL have a durable restrictive record, a direct bounded nonblocking indication independent of routine publication and independent protection already in force before detection. Native Watchdog SHALL inhibit on indication, ambiguous restriction or expiry without waiting for attribution or Python. Eligible trip origin SHALL survive malformed companion data and reading or draining an indication.

#### Scenario: Direct indication lost and publisher stopped
- **WHEN** an emergency wake is suppressed and the routine publisher stalls
- **THEN** the previously armed independent cutoff forces inhibition within the applicable budgets, and the original trip remains available for reconciliation
- **AND** no scheduled emergency scan, successful delivery or subsequent action by the failed owner is needed

#### Scenario: A different owner continues
- **WHEN** one guard, conversion or relevant backend owner stalls while others advance
- **THEN** only that owner's contiguous genuinely completed safe work could have extended its emergency deadline before expiry
- **AND** an emergency origin without a qualified work boundary or independent event-specific protection prevents admission

#### Scenario: Suspected bypass of final assessment or conversion
- **WHEN** independent evidence cannot exclude unassessed or substituted signal reaching playback
- **THEN** immediately withdraw both inputs, contain digitally and start independent Watchdog
  shutdown without relying on a healthy status, upstream Stop or DSP response
- **AND** allow no DSP signal to MOTU without complete assessment, verified conversion and
  final authorization of the exact immutable PCM
- **AND** forbid new Backend commitments from the original loss even without notice. Cancel
  avoidable work. During established qualified playback provisional C4c permits only one
  unavoidable immutable aggregate Loopback write finally authorized strictly before loss,
  with independently verified timely Watchdog shutdown
- **AND** retain the [aggregate frame ceilings](../../design.md#backend-input-on-suspected-dsp-bypass),
  earlier deadlines and independent vetoes including optical D4. Score the provisional 1 ms from
  final authorization through known local PCM return including suspension. A miss fails timing
  but alone does not bar unavoidable completion of that same write
- **AND** grant no retry, renewal or qualification credit. Reconcile the accepted prefix once,
  quarantine unknown effects and exclude residual audio and dependent state under inhibition
  before requalification

#### Scenario: REV01 combined failure after valid commitment
- **WHEN** both independently qualified layers actually fail after that valid commitment on
  REV01, with lost DSP protection and neither shutdown mechanism able to disable the amplifiers
- **THEN** accept possible speaker damage only for this combination. At most the same unavoidable
  Loopback write may complete under the same limits. Grant neither layer protection credit
- **AND** continue both shutdown attempts. Failed shutdown is fatal and blocks release pending
  resolution, verified off, fresh proof and full qualification
- **AND** retain strict exclusion for missing qualification, invalid or uncertain commitment,
  earlier hidden loss or missing shutdown proof outside this case. Preserve optical D4 independently

### Requirement: Progress deadlines remain independent

Watchdog SHALL expire guarded processing and hardware consumption independently at 30 ms from each original conservative lower bound. Keep conversion, required telemetry and short emergency deadlines separate. Hardware consumption time SHALL NOT serve as the emergency completion clock. Equality expires the prior authority before any successor. No observation, read or receipt SHALL restamp another source.

#### Scenario: Timely receipt with stale consumption
- **WHEN** a new publication arrives exactly at the prior consumption deadline while processing and conversion remain current
- **THEN** the attempt expires first and a later counter cannot bridge the gap

### Requirement: Exact local controls do not authorize system recovery

Only Watchdog SHALL issue HOLD, OBSERVE, OPEN and RESET over the authenticated native session.
Require the current owner, process, graph, stream, backend, reset, hold, attempt, fault, control
and observation generations. Distinguish queued from applied or rejected by durable correlated
receipts. Enforce caller-supplied absolute validity at application, with current hazards first. No
command SHALL release hardware, change user controls, clear Watchdog’s latch or attest cooldown.

#### Scenario: Successful guarded RESET
- **WHEN** the current Watchdog authorizes RESET for the complete eligible fault set and DSP applies it
- **THEN** advance reset generation and floor once, preserve compatible powers and remain held
  through fresh observation until a new valid OPEN
- **AND** detector readiness, user unmute and the RESET receipt cannot substitute for OPEN

#### Scenario: Incomplete final assessment
- **WHEN** the outstanding incident cannot be assessed completely
- **THEN** deny in-place RESET and automatic recovery, preserve known latches and unknowns, and
  require guarded manual replacement under verified inhibition after excluding unassessed output,
  settling prior effects and reconciling power history
- **AND** the replacement starts held without inherited qualification or authority

#### Scenario: Manual request precedes cooling eligibility
- **WHEN** cooling blocks recovery of an acknowledged incident
- **THEN** Watchdog alone retains one pending request without submitting RESET or earning credit
- **AND** a new fault, interrupted recovery or service replacement cancels the request
- **AND** submission after revalidation retains the original command bounds and requires fresh proof

#### Scenario: Reset races a newer trip
- **WHEN** a stale reset addressed to an earlier trip arrives or current assessment immediately discovers another hazard
- **THEN** the newer fault remains latched or retrips at the current boundary, and the receipt/evidence cannot be used as healthy opening authorization

#### Scenario: Candidate-dependent opening cannot finish
- **WHEN** a matching open waits for a candidate that never arrives before the caller-supplied validity deadline, including while capture is idle or output is blocked
- **THEN** the operation resolves without opening, fabricated progress or a delayed application after expiry

#### Scenario: Closure during a pending opening
- **WHEN** a restrictive fence arrives while OPEN awaits a candidate
- **THEN** closure takes priority, the pending operation receives a terminal rejection and later progress cannot apply it

#### Scenario: Terminal outcome delayed by retirement
- **WHEN** an exact receipt arrives after only the backend has retired
- **THEN** an already applied closure, observation setup or reset may settle the original request within its original deadline after the assertion barrier, without conferring new-epoch credit
- **AND** an old OPEN never receives this exception

### Requirement: Versioned migration fails closed

The v5 tagged WebSocket API SHALL preserve configuration, lifecycle, volume, mute and diagnostic
operations, including a bounded read-only protocol 3 snapshot. Every configuration mutation remains
subject to managed admission. Reject all WebSocket protection commands, including reset, and
protocol-2 fallback. The matched deployment SHALL migrate graphs, dependencies and clients and
reject incompatible versions, ownership, capabilities, profiles or geometry before release or grant.

#### Scenario: Mixed software versions
- **WHEN** the new DSP is paired with a legacy Watchdog or the new Watchdog sees a legacy or mismatched candidate outside an explicitly selected compatible rollback bundle
- **THEN** no release or content authorization is attributed to the incompatible contract

#### Scenario: Native v5 consumer read
- **WHEN** a consumer queries ordinary configuration, volume or a protection snapshot
- **THEN** native v5 tagged commands and replies remain available with explicitly versioned protection data and no managed approval or mutation authority

#### Scenario: Attempted alternate command path
- **WHEN** a client sends a WebSocket protection operation or tries to clear a latch through
  configuration, Stop or user controls
- **THEN** it gains no protection authority, clears no fault and cannot bypass the managed hold

### Requirement: Paired admission preserves revocation through playback

Before migration the companion owners SHALL demonstrate continuous revocation of dependent demand, openings and PCM with protection at least equivalent to the Controller’s existing 25 ms local acquisition rule. Keep every earlier producer limit. A pending demand SHALL require neither a grant nor released hardware. The gate SHALL withdraw affected authority on interruption, even without a new grant decision.

#### Scenario: Pending admission without a grant
- **WHEN** release and sense settlement take longer than one acquisition interval
- **THEN** only current, independently revocable controls and real demand receipts can maintain demand
- **AND** loss or expiry cancels it without waiting for a grant, challenge or polling cycle

#### Scenario: Conditional music opening
- **WHEN** Controller Python has preauthorized one opening and current release, settlement, demand and binding agree
- **THEN** the native gate can commit that exact operation once only with strictly more than 10 ms of applicable headroom
- **AND** the renderer enforces the immutable opening deadline through first handoff and checks current overlapping authority at every PCM handoff

### Requirement: Qualification and deployment evidence are candidate-specific

Software acceptance SHALL cover device-free parity, variable geometry, valid managed playback on
standard ALSA at 44.1 and 48 kHz, and negative controls for forbidden entry and PCM submission.
Verify algorithms, speaker calibration and routing independently. Each binding and later rate SHALL
require matched consumer, timing, containment, inhibition, reset, startup and transition evidence.
Keep H4/M2, managed-clock and six-rate scopes separate. Retain the prior reproducible bundle.

#### Scenario: Positive and negative controls at both initial rates
- **WHEN** the same managed binding is exercised with healthy audio and with rejected or
  substituted candidates at each rate
- **THEN** require actual useful playback of the authorized signal and exclusion of every
  forbidden offer, with independent checks through the accepted prefixes
- **AND** a system that stays held throughout cannot pass

#### Scenario: Unit and replay suites pass without target evidence
- **WHEN** software verification passes but the paired image or reproduced physical timing/kill-chain evidence is absent
- **THEN** implementation may be a software candidate but no physical qualification or connected-amplifier deployment claim is made

#### Scenario: Standard ALSA qualification cannot authorize a threaded build
- **WHEN** a protected profile qualified on standard ALSA is presented on a threaded build
- **THEN** the binding is rejected and receives no release or content authorization, even if the detector plan and nominal geometry are identical

#### Scenario: Rollback or geometry expansion
- **WHEN** a rebuild is rejected or a supported new rate/geometry becomes a deployment candidate
- **THEN** rollback uses a complete previously approved version-matched bundle under confirmed inhibition, or the new geometry receives independent matched qualification before being activated
