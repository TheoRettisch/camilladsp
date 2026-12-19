# Spec Delta

## Purpose

Require Watchdog-managed protection on every Carmilla playback path, from graph admission through
the exact PCM submitted to standard ALSA. Preserve local containment and truthful playback evidence.

## ADDED Requirements

### Requirement: Every executable graph requires managed protection

CamillaDSP SHALL admit only Watchdog-managed graphs with exactly one enabled final guard after
all processing and gains. Require complete output and required target coverage, including shape and
numerical checks on lanes without targets. Resolve overrides and defaults before admission. Offline
parsing or detector validation SHALL NOT confer playback eligibility.

#### Scenario: Missing or weaker protection at initial load
- **WHEN** a file or a configuration supplied in standby lacks protection, omits the required
  managed setting or requests signal-only operation
- **THEN** the executable refuses activation even if the document parses offline

#### Scenario: Guard does not cover the final output
- **WHEN** the guard is missing, duplicated, disabled, bypassed, followed by a transform or gain,
  or does not cover the entire final width or all required targets
- **THEN** admission fails before any output from that graph can reach playback

### Requirement: Replacement and recovery cannot weaken admission

CamillaDSP SHALL apply the same admission checks to the fully resolved graph on full replacement,
partial edit, implicit restart, recovery and a new run after Stop. Validate edits against the
installed graph before committing a change or disrupting the current run. No fallback or mode
downgrade is permitted.

#### Scenario: Replacement would remove the hold but retain the guard
- **WHEN** a full reload or partial edit switches to signal-only operation or removes the required
  managed setting by omission or deletion
- **THEN** reject it even if the guard, coverage and backend remain valid
- **AND** a merge that leaves the installed managed setting intact still undergoes full validation

#### Scenario: Invalid edit would cause a device restart
- **WHEN** a reload, merge patch or pointer replacement removes protection, loses coverage
  or selects an unsupported backend
- **THEN** the edit fails without replacing or reporting a change to the installed graph, plan,
  identity, hold, latched faults or compatible histories

#### Scenario: New run after explicit Stop
- **WHEN** another configuration is provided after Stop
- **THEN** require verified retirement under inhibition of old output, commands and evidence
- **AND** reject unprotected and signal-only replacements even after retirement
- **AND** a valid replacement starts held with fresh generations and no inherited opening credit

#### Scenario: Recovery or implicit restart
- **WHEN** a device is reopened or a run is rebuilt following interruption
- **THEN** revalidate the effective graph and actual capabilities, retain faults and compatible
  thermal history, and require fresh observation and OPEN before forwarding
- **AND** failure leaves output held or stopped

### Requirement: Only standard ALSA supports playback

The executable SHALL require standard ALSA and validate effective candidate geometry, numerical
limits, capacity, negotiation and required playback capabilities before activation. Report missing
capabilities explicitly. Admission SHALL NOT impose deployment choices for capture, rate, format,
clock, rate adjustment or ALSA geometry beyond technical support.

#### Scenario: Equivalent protected graph with different clock policy
- **WHEN** two otherwise technically supported protected graphs differ in capture topology or rate adjustment, with valid final candidate geometry in both
- **THEN** protection admission and signal semantics do not depend on the clock/capture choice

#### Scenario: Unsupported backend or build
- **WHEN** an otherwise valid managed graph selects non-ALSA playback or the build uses threaded
  ALSA or cannot establish the standard implementation
- **THEN** activation fails explicitly without switching backend, bypassing protection or submitting PCM

#### Scenario: Negotiated transport differs from a deployment expectation
- **WHEN** a backend opens with a technically supported period or buffer different from a reviewed deployment's expected geometry
- **THEN** CamillaDSP reports the actual negotiated state and does not pretend it is the reviewed binding
- **AND** the external approval owner can withhold release

### Requirement: Immediate final-candidate containment

The guard SHALL assess the full final candidate before conversion. Contain prohibited, tripped,
incomplete or invalid output across all lanes by zeroing or discarding the entire block, independent
of RPC, Watchdog scheduling or hardware acknowledgement. Healthy admitted samples SHALL remain
bit-identical to native processing, preserving gain, user targets and interrupted ramps.

#### Scenario: Watchdog unavailable during an audio fault
- **WHEN** a protected candidate exceeds a threshold in the absence of an evidence consumer
- **THEN** local detection and containment still precede submission, and the original trip remains visible on reconnection

#### Scenario: Safe audio and ordinary mute ramp
- **WHEN** healthy audio follows a valid OPEN, including an admitted mute fade
- **THEN** the final guard does not change ordinary processed sample values or timing of the configured fade

#### Scenario: Incomplete assessment with a known trip
- **WHEN** a peak is present but one output lane is missing
- **THEN** retain the known trip and incomplete finding, suppress all signal from that block and
  subsequent blocks, and refuse in-place RESET or automatic clearance

### Requirement: Every run starts and recovers held

The digital gate SHALL start held and separate observation from forwarding. Only a fresh valid
Watchdog OPEN for the current session and generations can lift the hold. Missing or lost authority,
HOLD, fault, retirement or lost continuity SHALL close or keep closed the gate and fence stale output.
RESET SHALL leave output held without unmuting.

#### Scenario: Authority lost or absent
- **WHEN** no Watchdog session exists or authority expires or is lost during playback
- **THEN** no new signal is authorized, pending openings lose validity and reconnecting alone
  cannot reopen the gate

#### Scenario: Detector readiness without a release command
- **WHEN** a managed held graph completes a valid detector observation interval
- **THEN** it reports readiness while remaining held until a valid Watchdog OPEN is applied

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
- **AND** a rejected OPEN requires a new OBSERVE and the full uninterrupted window before retry

#### Scenario: Successful digital opening
- **WHEN** the current candidate and all prior evidence pass under the exact pre-release attempt before expiry
- **THEN** the DSP commits the opening and corresponding forwarded history once, identifies that candidate in the receipt and starts normal treatment on the next candidate

### Requirement: Only authorized immutable PCM can supply signal

After complete successful assessment and digital admission, CamillaDSP SHALL verify conversion
and authorize the exact immutable PCM across all lanes before submission. Bind bytes and range
to the DSP instance, device, stream, graph, applied gains, uninterrupted protection history,
generations and original deadlines. Standard ALSA SHALL exclude raw, rejected, incomplete,
substituted, stale or retired signal on every write, including retries.

#### Scenario: Valid managed submission
- **WHEN** the current OPEN permits a fully assessed candidate and conversion is verified
- **THEN** authorize only its exact immutable bytes and frame range and offer them in order
- **AND** a partial return consumes its accepted prefix once, leaving only the eligible suffix

#### Scenario: No usable decision
- **WHEN** assessment stalls, conversion fails verification, a handoff is lost or rejected
  candidate storage still contains signal
- **THEN** no signal from that candidate reaches a PCM offer, even if later processing advances

#### Scenario: Substitution after authorization
- **WHEN** bytes, frame range, gains, binding or generations differ at the writer
- **THEN** the writer withholds the affected offer and fences dependent output before submission

#### Scenario: Isolated trip after earlier authorization
- **WHEN** a later block trips after final authorization of an earlier intact block
- **THEN** freeze the earlier authorized end and exclude the entire tripping block and later signal
- **AND** only the unchanged contiguous remainder before that end can complete once in order,
  subject to all independent limits and immediate shutdown without waiting for drain

### Requirement: Accurate backend evidence and stream fencing

Protected standard ALSA SHALL distinguish assessed output, conversion, submission and actual hardware-ring consumption using negotiated geometry and conservative source intervals. Identify the implementation and evidence capability. Only consumption of current stamped frames, including valid contained zeros, SHALL earn progress. Software movement, estimates, drops and generated padding SHALL NOT qualify. Expose weaker or unavailable evidence explicitly.

#### Scenario: Processing advances while playback stalls
- **WHEN** the processing owner advances protected frames but the playback boundary stops consuming
- **THEN** playback consumption evidence does not advance with processing or queued writes

#### Scenario: PCM accepts a write while hardware consumption stalls
- **WHEN** standard ALSA accepts guarded frames but the hardware has yet to consume them
- **THEN** submission advances by the accepted prefix and hardware consumption earns no credit for it

#### Scenario: Synthetic silence and guarded silence
- **WHEN** standard ALSA writes priming or stall-recovery silence and later writes valid guard-contained or unheld candidate spans
- **THEN** hardware accounting distinguishes the inserted silence from the consumed guarded frame intervals and only eligible guarded frames advance protected evidence

### Requirement: Discontinuities retire dependent output before resumption

The standard ALSA writer SHALL preserve span provenance through splitting, coalescing, buffering and partial writes. On interruption, dropped ranges or uncertain provenance it SHALL report the loss, retire affected evidence and trajectories, count accepted prefixes exactly once and fence pending output before resumption. Local recovery SHALL NOT reauthorize a system. If continuity or safe resumption cannot be established, protected forwarding SHALL stop.

#### Scenario: Backend inserts zeros without dropping a candidate
- **WHEN** the backend inserts silence between guarded spans, even with consecutive candidate numbers and intact software queues
- **THEN** it invalidates dependent excursion predictions, retires queued suffixes and prevents their submission under the old assessment
- **AND** resumption requires a fresh baseline, required model settling, first-transition checks,
  fresh OBSERVE and successful OPEN

#### Scenario: Partial write followed by a discontinuity
- **WHEN** a backend accepts a prefix and then experiences XRUN, suspension or disconnect
- **THEN** accepted frames remain attributed to their original generation, the stream retires, and retired suffixes cannot be replayed as fresh guarded output

#### Scenario: Generation changes with pending standard ALSA output
- **WHEN** a stream, reset or hold generation changes while a converted protected span remains queued or partially written
- **THEN** retired data is fenced from the new stream, accepted prefixes retain their original attribution and no later hardware observation re-labels them as current protected progress

### Requirement: Measured playback occupancy survives hardware clocking

Protected standard ALSA SHALL report measured playback occupancy with rate adjustment enabled or disabled, preserving ordinary v5 buffer query behavior. Report the measurement boundary, frames, negotiated capacity, generation, source interval and validity. Separate software buffering from hardware occupancy. An unavailable measurement SHALL be distinguishable from measured zero and SHALL NOT confer playback progress.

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
