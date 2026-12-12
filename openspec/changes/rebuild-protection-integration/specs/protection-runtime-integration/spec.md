# Spec Delta

## Purpose

Integrate optional final-sample protection into ordinary CamillaDSP processing, ensuring immediate local containment and truthful playback evidence without incorporating the deployed system's transport or release policy.

## ADDED Requirements

### Requirement: Ordinary CamillaDSP functionality remains available

Protection SHALL be opt-in. Ordinary graphs SHALL retain the pinned CamillaDSP 5 schema, processing, devices, clocks, formats, build behavior and both ALSA variants. Restrictions on a protected implementation or evidence capability SHALL apply only where selected.

#### Scenario: Ordinary upstream graph
- **WHEN** a base-supported graph omits the protection processor
- **THEN** it runs through the ordinary DSP path with no protection owner, hold, qualification or protected-status prerequisite

#### Scenario: Ordinary ALSA build variant
- **WHEN** an ordinary graph is run using standard or threaded ALSA
- **THEN** upstream playback, capture, buffering, rate adjustment, stall and recovery behavior remains available without a protection-specific prerequisite

### Requirement: A live run cannot lose protection or managed hold

Every live configuration path SHALL reject removal, bypass or relocation of the final guard, loss of required coverage or a managed-to-signal-only transition. Validation SHALL compare the resolved result with the installed run, including defaults and implicit restarts. Downgrade SHALL require an explicit stopped-run transition with old output, commands and evidence retired.

#### Scenario: Protected graph cannot become silently unprotected
- **WHEN** a live protected run receives a configuration change that would omit, bypass or invalidate its final guard
- **THEN** the change is rejected without publishing it as installed or allowing unassessed output on that protected run

#### Scenario: Hold removed while the guard survives
- **WHEN** a full reload or partial edit removes managed mode explicitly or by omission while retaining the final guard and all detector and backend coverage
- **THEN** the installed mode, identity and hold remain intact and the edit cannot cause forwarding without OPEN

#### Scenario: Intentional downgrade after Stop
- **WHEN** a stopped run is retired and explicitly replaced by a signal-only or ordinary run
- **THEN** the new run reports its actual mode, inherits no opening authority and supplies no managed evidence

### Requirement: Protected configuration is validated for technical support only

Exactly one enabled final guard SHALL follow all processing and applied gains. Validate complete targets, numerical limits, capacity, ordinary negotiation and effective candidate geometry. Report missing capabilities explicitly. Both standard and threaded ALSA SHALL support technically valid protected hardware playback. Admission SHALL NOT impose deployment choices of capture, rate, format, clock, rate adjustment or ALSA geometry.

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

The guard SHALL assess the full final candidate before conversion or playback. Prohibited, tripped or invalid output SHALL be contained on every lane by zeroing or discarding before submission, independent of RPC, Watchdog scheduling or hardware acknowledgement. Healthy unheld samples SHALL remain bit-identical to ordinary output, preserving native gain, user targets and interrupted ramps.

#### Scenario: Watchdog unavailable during an audio fault
- **WHEN** a protected candidate exceeds a threshold in the absence of an evidence consumer
- **THEN** local detection and containment still precede submission, and the original trip remains visible on reconnection

#### Scenario: Safe audio and ordinary mute ramp
- **WHEN** valid healthy audio is processed without a managed hold or trip, including an ordinary admitted mute fade
- **THEN** the final guard does not change ordinary processed sample values or timing of the configured fade

### Requirement: Optional externally owned digital containment

Signal-only protection SHALL operate without a parent or system qualification. Managed mode SHALL start held and separate candidate observation from forwarding. It SHALL open only by an exact current command. Hold closure, fault, session loss, retirement or lost continuity SHALL revoke opening authority and fence stale output. Reset SHALL leave managed output held and SHALL NOT unmute.

#### Scenario: Detector readiness without a release command
- **WHEN** a managed held graph completes a valid detector observation interval
- **THEN** it reports readiness while remaining digitally held until a current explicit opening command is accepted

#### Scenario: Unmute or epoch change races an old open
- **WHEN** opening-ramp observation, current stream generation or fault/evidence generation changes before application of an older opening command
- **THEN** the stale command cannot authorize output in the new context, and the hold remains closed

#### Scenario: Admitted fade and unmute
- **WHEN** an already admitted healthy run begins an ordinary Main mute fade
- **THEN** the fade may complete natively within that admission, but masking invalidates observation credit and pending openings
- **AND** unmute or reversal closes the managed gate before the first opening sample, retaining actual applied volume provenance

### Requirement: Digital OPEN consumes pre-release evidence atomically

OBSERVE SHALL start a fresh held PRE_RELEASE attempt. OPEN SHALL require its full uninterrupted window and assess the current candidate in PRE_RELEASE before forwarding. The DSP SHALL recheck identity, generations, coverage, observability, veto, trip and expiry at commit. Only successful OPEN can select NORMAL for the following candidate. Failed OPEN SHALL stay held and require a fresh attempt.

#### Scenario: Premature normal context
- **WHEN** a requester tries to select NORMAL before OPEN or presents an interval earned under NORMAL
- **THEN** the DSP rejects the operation without credit or forwarding

#### Scenario: Veto on the opening boundary
- **WHEN** a current OPEN meets an otherwise complete window but the decisive block produces a short-power, DC or LF veto, loses coverage or trips
- **THEN** all output remains contained, the interruption survives later healthy progress and no successful OPEN receipt is emitted

#### Scenario: Successful digital opening
- **WHEN** the current candidate and all prior evidence pass under the exact pre-release attempt before expiry
- **THEN** the DSP commits the opening and corresponding forwarded history once, identifies that candidate in the receipt and starts normal treatment on the next candidate

### Requirement: Accurate backend evidence and stream fencing

Both ALSA variants SHALL distinguish assessed output, conversion, submission and actual hardware-ring consumption using negotiated geometry and conservative source intervals. Identify the implementation and evidence capability. Only consumption of current stamped frames, including valid contained zeros, SHALL earn progress. Software movement, estimates, drops and generated padding SHALL NOT qualify. Expose weaker or unavailable evidence explicitly.

#### Scenario: Processing advances while playback stalls
- **WHEN** the processing owner advances protected frames but the playback boundary stops consuming
- **THEN** playback consumption evidence does not advance with processing or queued writes

#### Scenario: Threaded software ring drains while hardware stalls
- **WHEN** converted guarded frames are enqueued and removed from the threaded software ring but the actual hardware PCM has not consumed them
- **THEN** guarded hardware-consumption evidence does not advance solely from software queue activity, including when backend buffering or silence writes continue

#### Scenario: Synthetic silence and guarded silence
- **WHEN** either ALSA backend writes priming or stall-recovery silence and later writes valid guard-contained or unheld candidate spans
- **THEN** hardware accounting distinguishes the inserted silence from the consumed guarded frame intervals and only eligible guarded frames advance protected evidence

### Requirement: Discontinuities retire dependent output before resumption

Both writers SHALL preserve span provenance through splitting, coalescing, buffering and partial writes. On interruption, dropped ranges or uncertain provenance they SHALL report the loss, retire affected evidence and trajectories, count accepted prefixes exactly once and fence pending output before resumption. Local recovery SHALL NOT reauthorize a system. If continuity or safe resumption cannot be established, protected forwarding SHALL stop.

#### Scenario: Backend inserts zeros without dropping a candidate
- **WHEN** the backend inserts silence between guarded spans, even with consecutive candidate numbers and intact software queues
- **THEN** it invalidates dependent excursion predictions, retires queued suffixes and prevents their submission under the old assessment
- **AND** forwarding requires a fresh baseline, any required model settling and first-transition checks, plus new observation and opening in managed mode

#### Scenario: Partial write followed by a discontinuity
- **WHEN** a backend accepts a prefix and then experiences XRUN, suspension or disconnect
- **THEN** accepted frames remain attributed to their original generation, the stream retires, and retired suffixes cannot be replayed as fresh guarded output

#### Scenario: Threaded discontinuity with pending byte-ring data
- **WHEN** a stream, reset or hold generation changes while a converted protected span remains in the software ring, queued messages or a partially written remainder
- **THEN** retired data is fenced from the new stream, accepted prefixes retain their original attribution and no later hardware observation re-labels them as current protected progress

### Requirement: Measured playback occupancy survives hardware clocking

Both ALSA builds SHALL report measured playback occupancy with rate adjustment enabled or disabled, preserving ordinary v5 buffer query behavior. Report the measurement boundary, frames, negotiated capacity, generation, source interval and validity. Separate software buffering from hardware occupancy. An unavailable measurement SHALL be distinguishable from measured zero and SHALL NOT confer playback progress.

#### Scenario: Hardware clock with adjustment off
- **WHEN** the ordinary buffer query returns its disabled value while hardware playback contains queued frames
- **THEN** the protected measurement reports actual occupancy independently and the query value cannot stand in for measurement or consumption

### Requirement: Bounded real-time integration and coherent reconfiguration

Prepare detector plans, buffers and state outside the audio path. Real-time work SHALL be bounded and independent of RPC and reader progress. Service controls, retirement, configuration and shutdown coherently even during pause or backpressure. Published identity SHALL describe the installed graph and prepared FIR data. Failed or queued installation SHALL NOT change it. Preserve native v5 preparation, faders and recovery outside protected constraints.

#### Scenario: Update during idle or blocked playback
- **WHEN** a valid configuration or local control arrives while no audio is flowing or playback is applying backpressure
- **THEN** the owner applies or rejects it at a defined bounded transition without falsely publishing installation, progressing samples or reviving retired evidence

#### Scenario: File-backed filter changes after preparation
- **WHEN** a FIR file changes after the graph is prepared
- **THEN** installation uses the prepared identified coefficients or fails without reporting an identity for different coefficients
