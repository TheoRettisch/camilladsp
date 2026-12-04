# Spec Delta

## Purpose

Define a narrow, versioned protection evidence and control boundary with independent external authority, explicit compatibility and qualification rules for transitioning from the previous integrated fork.

## ADDED Requirements

### Requirement: External owners retain exclusive system responsibilities

CamillaDSP SHALL own sample detection, immediate containment, local detector state and factual stream/guard evidence only, together with its ordinary DSP/backend operation. CamillaWatchdog SHALL own independent binding approval, freshness/deadline policy, startup/recovery qualification, reset authorization, hardware and thermal supervision, amplifier inhibition and release. CarmillaController SHALL own serialized managed rate/graph/clock transitions and content/session admission, with disruptive transitions behind confirmed independent inhibition; a Controller request SHALL NOT constitute Watchdog approval. Buildroot and the deployment/ingress owners SHALL configure and package the approved devices, clocks, geometry and immutable assets; CarControl SHALL retain desired volume/mute and its own recovery permissions.

#### Scenario: Hardware or clock migration
- **WHEN** an externally reviewed deployment changes its supported clock/PCM geometry while preserving valid detector configuration
- **THEN** Watchdog and Controller can change their selected profiles and deployment inputs without a new detector-specific allowlist or safety policy in CamillaDSP

#### Scenario: Controller requests recovery
- **WHEN** Controller requests a new rate or resumes a content session
- **THEN** it cannot independently release the amplifier, clear the Watchdog latch or treat DSP detector readiness as a content grant

### Requirement: Truthful versioned evidence and exported identity

The rebuilt DSP SHALL expose a versioned, non-consuming, bounded status and an offline export using the same canonical prepared graph and actual effective detector plan. Status SHALL distinguish local observations from external authorization and identify its protocol, build, process, graph, protection plan, actual processing dimensions, relevant backend capability, actual standard/threaded ALSA implementation and build variant where selected, and actual negotiated transport where available. Offline export SHALL distinguish declared/requested configuration from negotiated runtime facts and SHALL NOT fabricate a live device observation. Semantic hashes SHALL identify normalized effective data and actual prepared FIR inputs; executable/artifact provenance SHALL be independently verifiable. Coherent source times, processing and playback counters, epochs and frame floors, trip origin, coverage/observation generations, forwarded telemetry, activity and conversion validity SHALL remain available to the parent; unknown/incomplete/invalid evidence SHALL not be labeled healthy.

#### Scenario: Export and corresponding installed graph
- **WHEN** a graph and its assets are prepared offline and installed unchanged
- **THEN** offline and live semantic identities agree and status separately reports actual negotiated hardware facts without inventing them offline

#### Scenario: Source or identity changes despite a responsive status connection
- **WHEN** progress is stale, a generation retires, the selected backend lacks consumed-frame evidence or a live graph differs from the offline entry
- **THEN** the facts expose that distinction and do not assert deployment approval or produce replacement healthy evidence

### Requirement: Exact local controls do not authorize system recovery

The versioned control boundary SHALL distinguish queued from applied operations and expose durable correlated owner receipts. Managed digital hold changes, observation-context changes and reset SHALL be scoped to the current process/stream/reset/observation and expected fault/control revision, reject missing or stale state, and resolve concurrently detected hazards before any opening application. The DSP SHALL implement a caller-supplied bounded validity deadline for a pending candidate-dependent command rather than its own fixed parent activation deadline. No DSP command SHALL release hardware, modify user mute/volume, clear the Watchdog latch or attest physical cooldown. The Watchdog SHALL authorize reset and opening only after its independent checks and SHALL own the full external qualification and timing rule. Local commands are not an authentication mechanism; the matched deployment SHALL restrict control access and prevent competing owners.

#### Scenario: Reset races a newer trip
- **WHEN** a stale reset addressed to an earlier trip arrives or current assessment immediately discovers another hazard
- **THEN** the newer fault remains latched or retrips at the current boundary, and the receipt/evidence cannot be used as healthy opening authorization

#### Scenario: Candidate-dependent opening cannot finish
- **WHEN** a matching open waits for a candidate that never arrives before the caller-supplied validity deadline, including while capture is idle or output is blocked
- **THEN** the operation resolves without opening, fabricated progress or a delayed application after expiry

### Requirement: Versioned migration fails closed

The rebuilt protection interface SHALL have a new incompatible protection protocol version with explicit semantics and paired consumer migration, carried through the native CamillaDSP 5 typed tagged WebSocket API. Ordinary configuration validation and commands SHALL follow the pinned upstream v5 schema, including standard command/reply envelopes, rather than maintain a shadow legacy API for this migration. Legacy protocol-2 activation commands or legacy profile/status assumptions SHALL NOT be silently accepted as new commands or valid new evidence. The prior deployment shall remain reproducible from its pinned artifacts. Watchdog and Controller contracts affected by optional protection, local observation counters, digital hold, backend identity and actual geometry SHALL be reconciled in companion changes before a matched image is eligible. Affected ordinary DSP clients, including CarControl, and packaged graphs/client dependencies SHALL also be migrated and verified against v5 while preserving their respective authority and intended audio behavior. Unknown protocol, missing required coverage, inconsistent ownership or incompatible profile/geometry SHALL prevent watchdog release and controller content grant.

#### Scenario: Mixed software versions
- **WHEN** the new DSP is paired with a legacy Watchdog or the new Watchdog sees a legacy or mismatched candidate outside an explicitly selected compatible rollback bundle
- **THEN** no release or content authorization is attributed to the incompatible contract

#### Scenario: Native v5 client command
- **WHEN** an updated consumer queries ordinary DSP configuration, status or volume and protection evidence on the rebuilt DSP
- **THEN** the commands and replies follow the native v5 tagged schema, with protection evidence explicitly versioned and no interpretation of a legacy payload as new authorization

### Requirement: Qualification and deployment evidence are candidate-specific

The rebuild SHALL retain the reference detector evidence for comparison, but SHALL NOT inherit physical qualification solely from algorithm or config parity. Software acceptance SHALL demonstrate device-free detector parity, supported variable geometry, optional protection and ordinary pinned-v5 DSP regressions, exact controls, coverage, bounded status and independent hardware playback progress for both standard and threaded ALSA. Matched deployment evidence SHALL identify the actual ALSA implementation/build and its reviewed transport; software or target results for one implementation SHALL NOT qualify the other. The matched candidate SHALL require independent Watchdog and Controller software acceptance and the applicable target timing, fault containment, hardware inhibition, reset, startup and rate-transition qualification at approved configurations before a deployment decision. Historical H4/M2, managed clock and six-rate milestones SHALL retain their own scope and approval gates. No new fixed hardware dimensions SHALL be encoded in the generic detector to satisfy a qualification test.

#### Scenario: Unit and replay suites pass without target evidence
- **WHEN** software verification passes but the paired image or reproduced physical timing/kill-chain evidence is absent
- **THEN** implementation may be a software candidate but no physical qualification or connected-amplifier deployment claim is made

#### Scenario: Alternate ALSA implementation has not been approved
- **WHEN** a profile qualified on standard ALSA is presented on the threaded build, or vice versa, without a matching reviewed binding and backend-specific target evidence
- **THEN** the alternate backend receives no release or content authorization from the original qualification, even if the detector plan and nominal geometry are identical

#### Scenario: Rollback or geometry expansion
- **WHEN** a rebuild is rejected or a supported new rate/geometry becomes a deployment candidate
- **THEN** rollback uses a complete previously approved version-matched bundle under confirmed inhibition, or the new geometry receives independent matched qualification before being activated
