# Spec Delta

## Purpose

Integrate optional final-sample protection into ordinary CamillaDSP processing, ensuring immediate local containment and truthful playback evidence without incorporating the deployed system's transport or release policy.

## ADDED Requirements

### Requirement: Ordinary CamillaDSP functionality remains available

Configurations that do not select protection SHALL retain the ordinary configuration schema, processing, device, clock and format options, and build behavior of the pinned upstream CamillaDSP 5 base, including both standard and threaded ALSA variants. Protection SHALL be explicitly selected rather than required on every graph. Any supported-platform or backend limitations SHALL be scoped to the selected protection/evidence implementation and SHALL NOT globally remove unrelated ordinary DSP functionality. A live protected run SHALL reject removal, bypass or relocation of its final guard or a downgrade of required backend coverage; obtaining an intentionally unprotected ordinary run SHALL require an explicit stopped-run configuration transition and SHALL NOT present protected evidence for that run.

#### Scenario: Ordinary upstream graph
- **WHEN** a base-supported graph omits the protection processor
- **THEN** it runs through the ordinary DSP path with no protection owner, hold, qualification or protected-status prerequisite

#### Scenario: Ordinary ALSA build variant
- **WHEN** an ordinary graph is run using standard or threaded ALSA
- **THEN** upstream playback, capture, buffering, rate adjustment, stall and recovery behavior remains available without a protection-specific prerequisite

#### Scenario: Protected graph cannot become silently unprotected
- **WHEN** a live protected run receives a configuration change that would omit, bypass or invalidate its final guard
- **THEN** the change is rejected without publishing it as installed or allowing unassessed output on that protected run

### Requirement: Protected configuration is validated for technical support only

A protected graph SHALL have exactly one enabled final guard after all ordinary signal processing including the actual applied gain path, with valid target coverage. Admission SHALL derive its candidate shape from the effective graph and selected backend. It SHALL NOT require specific deployment capture devices, sample rates, sample formats, clock strategies, rate-adjust flags or ALSA geometry. Guard capacity, numerical requirements and actual backend capabilities SHALL be checked explicitly; unsupported protected or evidence modes SHALL report the missing capability. Generic device configuration and negotiation SHALL remain backend concerns and normal technical validation SHALL not be bypassed. Standard and threaded ALSA SHALL both support technically valid protected hardware playback; neither shall be excluded solely by its implementation or build feature.

#### Scenario: Equivalent protected graph with different clock policy
- **WHEN** two otherwise technically supported protected graphs differ in capture topology or rate adjustment, with valid final candidate geometry in both
- **THEN** protection admission and signal semantics do not depend on the clock/capture choice

#### Scenario: Select either upstream ALSA implementation
- **WHEN** the same technically supported protected configuration is opened with the standard ALSA build or the threaded ALSA build
- **THEN** both enforce the same final detector coverage and containment for equivalent candidates, without detector-specific changes or a fixed deployment backend selection

#### Scenario: Negotiated transport differs from a deployment expectation
- **WHEN** a backend opens with a technically supported period or buffer different from a reviewed deployment's expected geometry
- **THEN** CamillaDSP reports the actual negotiated state and does not pretend it is the reviewed binding
- **AND** the external approval owner can withhold release

### Requirement: Immediate final-candidate containment

Protection SHALL check the complete final candidate before passing it to playback or conversion. A prohibited or structurally invalid candidate SHALL not be forwarded as audible samples; detected hazardous chunks and subsequent tripped output SHALL be contained using the existing all-output zeroing/discard semantics. The protection logic SHALL not wait for RPC, Watchdog scheduling or amplifier acknowledgement. Healthy unheld output SHALL remain sample-identical to the ordinary DSP output. Normal user gain/mute placement, ramps and interrupted-ramp semantics SHALL be preserved; protection SHALL not substitute an unrelated system fade or change the user's targets.

#### Scenario: Watchdog unavailable during an audio fault
- **WHEN** a protected candidate exceeds a configured threshold while the status connection is absent
- **THEN** local detection and containment still take effect before that candidate is submitted, and the trip remains available when status resumes

#### Scenario: Safe audio and ordinary mute ramp
- **WHEN** valid healthy audio is processed without a managed hold or trip, including an ordinary admitted mute fade
- **THEN** the final guard does not change ordinary processed sample values or timing of the configured fade

### Requirement: Optional externally owned digital containment

Signal-only protected operation SHALL not require a parent qualification or control owner to assess and pass otherwise valid unheld samples. Managed operation SHALL explicitly request a persistent digital hold facility, initialized held before its first candidate. That facility SHALL separate candidate observation from forwarded output, acknowledge only exact current-state commands, and never autonomously open based on time or detector readiness. A fault or loss of valid guarded stream continuity SHALL invalidate an outstanding open authorization and prevent stale reopening; observation invalidation SHALL invalidate pending opening requests without by itself interrupting an already admitted ordinary mute fade-out; an observed Main unmute transition in managed mode SHALL revoke prior opening permission before the first opening sample while preserving ordinary admitted fade-out and actual applied-volume provenance. Reset SHALL neither unmute the user nor release the hold.

#### Scenario: Detector readiness without a release command
- **WHEN** a managed held graph completes a valid detector observation interval
- **THEN** it reports readiness while remaining digitally held until a current explicit opening command is accepted

#### Scenario: Unmute or epoch change races an old open
- **WHEN** opening-ramp observation, current stream generation or fault/evidence generation changes before application of an older opening command
- **THEN** the stale command cannot authorize output in the new context, and the hold remains closed

### Requirement: Accurate backend evidence and stream fencing

Protected playback SHALL ensure that only current assessed or contained samples are eligible for a supported playback path. Queueing, conversion, submission and confirmed backend consumption SHALL be distinguished. Partial writes and discontinuities SHALL preserve exact accounted prefixes, invalidate obsolete evidence and prevent old queued samples from being replayed into a new stream. Both standard and threaded ALSA SHALL provide protected hardware PCM-ring accounting with conservative observation source intervals using actual negotiated parameters. Their reported implementation identities SHALL be distinguishable. Threaded playback SHALL preserve protected frame origin through conversion, its intermediate software ring, chunk splitting/coalescing, partial writes and remainders. Software-ring consumption, estimator updates, backlog drops and backend-generated priming/pause/stall silence SHALL NOT count as consumed protected samples; valid stamped guard-contained zeros remain eligible. Dropped protected ranges or ambiguous provenance SHALL invalidate/retire continuity rather than rebase old data as new evidence. An unsupported or weaker consumption capability SHALL be explicitly unavailable or distinguishable, never presented as equivalent hardware progress. A device or stream fault SHALL be reported to the external safety owner without claiming that local recovery reauthorizes the system.

#### Scenario: Processing advances while playback stalls
- **WHEN** the processing owner advances protected frames but the playback boundary stops consuming
- **THEN** playback consumption evidence does not advance with processing or queued writes

#### Scenario: Threaded software ring drains while hardware stalls
- **WHEN** converted guarded frames are enqueued and removed from the threaded software ring but the actual hardware PCM has not consumed them
- **THEN** guarded hardware-consumption evidence does not advance solely from software queue activity, including when backend buffering or silence writes continue

#### Scenario: Synthetic silence and guarded silence
- **WHEN** either ALSA backend writes priming or stall-recovery silence and later writes valid guard-contained or unheld candidate spans
- **THEN** hardware accounting distinguishes the inserted silence from the consumed guarded frame intervals and only eligible guarded frames advance protected evidence

#### Scenario: Partial write followed by a discontinuity
- **WHEN** a backend accepts a prefix and then experiences XRUN, suspension or disconnect
- **THEN** accepted frames remain attributed to their original generation, the stream retires, and retired suffixes cannot be replayed as fresh guarded output

#### Scenario: Threaded discontinuity with pending byte-ring data
- **WHEN** a stream, reset or hold generation changes while a converted protected span remains in the software ring, queued messages or a partially written remainder
- **THEN** retired data is fenced from the new stream, accepted prefixes retain their original attribution and no later hardware observation re-labels them as current protected progress

### Requirement: Bounded real-time integration and coherent reconfiguration

Detector plans, buffers and state SHALL be prepared outside the steady-state audio path with bounded memory and work. Steady-state protected processing SHALL not perform synchronous RPC, wait on status consumers or allocate unbounded work on the audio thread. Configuration preparation, control servicing, stream retirement and installed-state publication SHALL remain coherent during live updates, stopped/idle capture, blocked playback and owner shutdown. A graph identity SHALL describe the configuration and FIR data actually installed, not queued changes; invalid or interrupted installation SHALL not be reported as active. Ordinary behavior SHALL remain consistent with the pinned v5 baseline, including its native FIR preparation, fader behavior and backend recovery outside the protected evidence requirements. Any necessary integration changes SHALL preserve these upstream behaviors.

#### Scenario: Update during idle or blocked playback
- **WHEN** a valid configuration or local control arrives while no audio is flowing or playback is applying backpressure
- **THEN** the owner applies or rejects it at a defined bounded transition without falsely publishing installation, progressing samples or reviving retired evidence

#### Scenario: File-backed filter changes after preparation
- **WHEN** a FIR file changes after the graph is prepared
- **THEN** the installed filter uses the prepared identified coefficients or rejects the installation; it cannot report an identity for different coefficients
