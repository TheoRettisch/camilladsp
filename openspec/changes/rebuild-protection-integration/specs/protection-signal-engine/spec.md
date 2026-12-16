# Spec Delta

## Purpose

Provide a reusable final-sample protection engine that detects harmful audio with the same validated signal semantics independently of the physical playback system, configuration orchestration and activation authority.

## ADDED Requirements

### Requirement: Signal-domain engine is independent of deployment

The engine SHALL operate on synthetic, recorded or live samples using effective rate, block length, lanes and configured detector targets. It SHALL require no device, service, physical topology, deployment rate list, PCM format, clock policy, rate adjustment or ALSA geometry. It SHALL validate explicit numerical, resource and real-time limits before processing.

#### Scenario: Offline detector operation
- **WHEN** the same configured sample sequence is evaluated without any audio device or external controller
- **THEN** the detector decisions, attribution and state evolution are equivalent to those from the live final-candidate engine at the same geometry and observation context

#### Scenario: Supported geometry differs from the historical installation
- **WHEN** a valid detector plan is prepared at a different rate, chunk length or lane count within its documented numerical and resource limits
- **THEN** coverage, processing and exported effective detector parameters follow that geometry without a deployment-specific code change
- **AND** an invalid or unsupported numerical/size combination fails explicitly, rather than disabling coverage or fabricating a healthy result

### Requirement: Preserve reviewed detector behavior

The engine SHALL preserve peak, finite and numeric coverage, sustained RMS, short and long power, crest/tone, frozen, signed DC, tweeter LF and destination-specific excursion behavior. At equivalent inputs it SHALL retain thresholds, windows, persistence, deterministic precedence, decisive frame, polarity and policy, destination and lane attribution. Changing an algorithm or threshold SHALL require separate review and versioning.

#### Scenario: Equivalent candidate replay
- **WHEN** reference and rebuilt engines use the same algorithm versions and receive equivalent initial histories, plan, geometry, observation context, forwarding decisions and complete samples
- **THEN** both detect the same hazards with equivalent thresholds, decision frames, attribution, state and containment, using the reference's explicit numerical contracts

#### Scenario: Shared signal with multiple loads
- **WHEN** several configured destinations share a lane and only one destination exceeds its own limit
- **THEN** the engine evaluates each destination's policy and attributes the resulting fault to the correct destination and policy

### Requirement: Numerical and excursion integrity

Model validation, precision, subnormal handling and error bounds SHALL preserve reference safety properties. The engine SHALL assess both continuous candidates and the transition from actual forwarded history, including after containment. Either predicted displacement reaching the limit with its margin SHALL trip on the first violating frame.

#### Scenario: Forwarding resumes from a different history
- **WHEN** a candidate is safe on the continuous trajectory but violates the bound from previously forwarded zeros
- **THEN** the engine reports the affected destination and first crossing before any of the candidate is forwarded

### Requirement: Effective timing and target coverage are derived

Policy windows, smoothing, coefficients and model validation SHALL use the actual rate and block length. Time-defined windows SHALL preserve duration within declared rounding. Configured block counts SHALL retain their counts and report the effective time. Capacity SHALL follow documented technical limits. The engine SHALL reject unknown, ambiguous or infeasible targets and check every lane for shape and numerical validity, including untargeted lanes.

#### Scenario: Time-defined hold at a new rate
- **WHEN** a supported rate and block size change
- **THEN** the hold and power coefficients are recalculated using the admitted values, and the report describes the actual whole-block decision timing

#### Scenario: Missing target or invalid candidate
- **WHEN** a configured lane is absent, a required sample is invalid or a chunk does not provide its declared complete geometry
- **THEN** the engine reports invalid coverage or the appropriate fault and cannot issue healthy current evidence for that chunk

### Requirement: Tweeter LF readiness includes verified filter settling

The engine SHALL validate a conservative settling allowance for the actual cascade, corner, precision, rate and block length or reject the combination. It SHALL export that allowance separately from configured counts. After baseline, the required LF window SHALL cover at least the settling blocks plus integration blocks plus persistence blocks minus one. Detection and vetoes SHALL operate during settling.

#### Scenario: Short blocks at a high rate
- **WHEN** the inherited eight-block allowance could admit a sustained LF overload before the filter reveals it
- **THEN** the plan is rejected or uses a verified longer allowance and the overload blocks readiness before opening

#### Scenario: Interrupted filter history
- **WHEN** a discontinuity invalidates the LF filter state
- **THEN** the filter and integration history restart and the complete settling and observation requirement applies again

### Requirement: Persistent faults and correct history lifetime

A fault SHALL persist across compatible edits and skipped readers until exact reset, retaining origin, generation, destination, policy, polarity and decisive frame as applicable. Preserve mathematically compatible history. Incompatible state SHALL require explicit retirement under inhibition. A pause, discontinuity, mute or absent reader SHALL NOT clear a trip or imply cooling. Reset SHALL affect only agreed state, advance the evidence floor and permit immediate retrip.

#### Scenario: Graph reload after a fault
- **WHEN** a compatible graph edit or backend restart occurs after a latched detector fault
- **THEN** a later status still carries the original fault and its origin, and no healthy evidence authorizes recovery from that fault

#### Scenario: Missing samples cannot cool the model
- **WHEN** the stream pauses, is muted or its candidate is unobservable
- **THEN** continuity-dependent windows are invalidated as appropriate and retained thermal history is not reduced by invented or unobservable samples

#### Scenario: Excursion history loses continuity
- **WHEN** the playback boundary reports a gap in the modeled sequence
- **THEN** the engine retires the affected trajectories and requires a new baseline, full validated settling interval and first-forwarding assessment before relying on them again
- **AND** compatible thermal history and the original fault survive

### Requirement: Local detector observation is distinct from system qualification

The engine SHALL expose a zero-credit baseline, context, attempt and observation generation, continuous healthy interval, required frames, current veto and durable interruption history. Only observable candidates under the actual applied Main state SHALL earn credit. Main mute, opening ramps and forwarded hold zeros SHALL NOT conceal a hazard or supply qualification. Readiness SHALL grant no system authority.

#### Scenario: Transient veto between observations
- **WHEN** an observable candidate exceeds a pre-release veto and returns below it before the next consumer observation
- **THEN** the continuous evidence interval is restarted and the durable generation or equivalent evidence reveals the lost continuity to the external owner

#### Scenario: Healthy observations while held
- **WHEN** valid observable candidate samples reach the guard while its managed digital output is held
- **THEN** candidate-domain detector evidence can mature without counting forwarded zeros, without modifying user volume and without granting system release

#### Scenario: Detector-ready does not authorize activation
- **WHEN** the local detector window becomes complete
- **THEN** readiness is reported as a local fact and no external hold, amplifier permission or controller content grant is automatically released

### Requirement: Pre-release assessment retains all vetoes

Throughout pre-release observation, including the decisive opening candidate, the engine SHALL apply accelerated short-power charging, its strict raw-power veto, the twice-normal-tau observation term, signed DC and LF vetoes. Long power SHALL remain unaccelerated and SHALL NOT add a startup timer. Normal-context observations SHALL NOT satisfy pre-release evidence.

#### Scenario: Marginal sustained overload
- **WHEN** candidate mean-square power stays just above the short limit but the smoothed value has not reached its trip threshold
- **THEN** the veto blocks readiness, and clearance requires the full uninterrupted pre-release interval
