# Spec Delta

## Purpose

Provide a reusable final-sample protection engine that detects harmful audio with the same validated signal semantics independently of the physical playback system, configuration orchestration and activation authority.

## ADDED Requirements

### Requirement: Signal-domain engine is independent of deployment

Protection detection SHALL accept actual sample-domain geometry (rate, frame/block length and available output lanes) and configured detector parameters/targets. It SHALL operate on synthetic or recorded candidate samples without opening audio devices, reading hardware topology, requiring a Watchdog or Controller connection, or depending on a clock-management strategy. No deployment rate whitelist, fixed installation lane count, capture topology, PCM device name/format, rate-adjust setting, or ALSA target, period or buffer size SHALL be a detector prerequisite. Technical numerical, resource and real-time limits SHALL be explicit, justified and validated before processing.

#### Scenario: Offline detector operation
- **WHEN** the same configured sample sequence is evaluated without any audio device or external controller
- **THEN** the detector decisions, attribution and state evolution are equivalent to those from the live final-candidate engine at the same geometry and observation context

#### Scenario: Supported geometry differs from the historical installation
- **WHEN** a valid detector plan is prepared at a different rate, chunk length or lane count within its documented numerical and resource limits
- **THEN** coverage, processing and exported effective detector parameters follow that geometry without a deployment-specific code change
- **AND** an invalid or unsupported numerical/size combination fails explicitly, rather than disabling coverage or fabricating a healthy result

### Requirement: Preserve reviewed detector behavior

The engine SHALL retain all existing configured detector types: peak, nonfinite/numeric and coverage checking, sustained RMS, short and long power, crest/tone, frozen, persistent signed DC, tweeter low-frequency energy and destination-specific excursion. It SHALL preserve threshold comparisons, windows, persistence, deterministic fault precedence, decisive frame/polarity and policy/destination/lane attribution, including independent destinations sharing a lane, at equivalent geometry and context. Numeric precision, subnormal handling, error bounds and model validation SHALL protect the same safety properties as the reference implementation. A changed algorithm or threshold SHALL be a separately reviewed, versioned decision, not an incidental integration change.

#### Scenario: Equivalent candidate replay
- **WHEN** reference and rebuilt engines receive equivalent initial histories, plan, geometry, observation context and complete samples
- **THEN** both detect the same hazards with equivalent thresholds, decision frames, attribution, state and containment, using the reference's explicit numerical contracts

#### Scenario: Shared signal with multiple loads
- **WHEN** several configured destinations share a lane and only one destination exceeds its own limit
- **THEN** the engine evaluates each destination's policy and attributes the resulting fault to the correct destination and policy

### Requirement: Effective timing and target coverage are derived

Audio-time policy windows, smoothing, filter coefficients, block/frame counts and model validation SHALL use the actual processing rate and block geometry. A time-defined policy SHALL preserve its configured time meaning within its declared whole-block/sample rounding. Block-defined policies SHALL have their actual effective duration reported; they SHALL NOT be silently reinterpreted or rescaled when geometry changes. The system SHALL require complete candidate coverage for the configured output geometry, including numeric checks on untargeted lanes, and reject unknown, ambiguous or infeasible detector targets. Inventory/storage limits SHALL derive from declared technical capacity rather than a physical installation's assumed speaker count.

#### Scenario: Time-defined hold at a new rate
- **WHEN** a supported rate and block size change
- **THEN** the hold and power coefficients are recalculated using the admitted values, and the report describes the actual whole-block decision timing

#### Scenario: Missing target or invalid candidate
- **WHEN** a configured lane is absent, a required sample is invalid or a chunk does not provide its declared complete geometry
- **THEN** the engine reports invalid coverage or the appropriate fault and cannot issue healthy current evidence for that chunk

### Requirement: Persistent faults and correct history lifetime

A detected fault SHALL remain observable until an explicit accepted exact-state reset, preserving its origin identity, destination, policy, polarity where applicable, frame and generation across compatible graph changes and missed readers. Local sample history SHALL be preserved where mathematically compatible, and invalidated or replaced only where its continuity or interpretation is no longer valid. Missing status consumers, a graph edit, mute, pause or playback discontinuity SHALL NOT silently clear a trip or imply physical cooling. Incompatible history changes SHALL require explicit state retirement under external inhibition before a new state can be relied upon. Reset SHALL clear only the agreed detector state, establish a new evidence floor and permit a same-boundary new hazard to latch immediately.

#### Scenario: Graph reload after a fault
- **WHEN** a compatible graph edit or backend restart occurs after a latched detector fault
- **THEN** a later status still carries the original fault and its origin, and no healthy evidence authorizes recovery from that fault

#### Scenario: Missing samples cannot cool the model
- **WHEN** the stream pauses, is muted or its candidate is unobservable
- **THEN** continuity-dependent windows are invalidated as appropriate and retained thermal history is not reduced by invented or unobservable samples

### Requirement: Local detector observation is distinct from system qualification

The engine SHALL expose the continuous observable candidate evidence and detector-imposed prerequisites necessary for an independent release decision: baseline, current observation generation and healthy frame interval, derived required frame count, current veto and durable invalidation/veto history. It SHALL preserve the existing short-power accelerated observation behavior and strict veto, DC and LF vetoes and other detector-derived window semantics under explicit observation context, without implementing system-level startup or release policy. The long-power time constant SHALL NOT become a system startup timer. Main-muted or opening-ramp samples SHALL NOT constitute evidence of hidden-hazard clearance; observation SHALL use the state actually applied to the candidate.

#### Scenario: Transient veto between status reads
- **WHEN** an observable candidate exceeds the configured pre-release detector veto and later returns below it before the next status read
- **THEN** the continuous evidence interval is restarted and the durable generation or equivalent evidence reveals the lost continuity to the external owner

#### Scenario: Healthy observations while held
- **WHEN** valid observable candidate samples reach the guard while its managed digital output is held
- **THEN** candidate-domain detector evidence can mature without counting forwarded zeros, without modifying user volume and without granting system release

#### Scenario: Detector-ready does not authorize activation
- **WHEN** the local detector window becomes complete
- **THEN** readiness is reported as a local fact and no external hold, amplifier permission or controller content grant is automatically released
