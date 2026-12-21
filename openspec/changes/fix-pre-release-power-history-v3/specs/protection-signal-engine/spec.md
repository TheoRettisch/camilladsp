# Spec Delta

## Purpose

Assess final audio candidates and preserve per-speaker power across containment and recovery,
independently of the playback device and release authority.

## ADDED Requirements

### Requirement: Versioned power history

The public detector plan SHALL select and report v3 for short and long power, v2 for tweeter LF
and unchanged versions for all other detectors. The engine SHALL preserve separate v1 and v2
power replays with their original decisions and terminal states. Integration SHALL reject
incompatible power history before use.

#### Scenario: Earlier power revision
- **WHEN** a v1 or v2 power record is offered to a v3 plan for replacement or restoration
- **THEN** the engine refuses transfer without reinterpreting or zeroing the estimates
- **AND** a rejected edit leaves the installed plan intact and an interrupted run stays inhibited

#### Scenario: Historical comparison
- **WHEN** the original held rate-switch and process replacement sequence is replayed under v2
- **THEN** short power still trips at exclusive frame 768 in both rate orders

### Requirement: Independent candidate and speaker power

For each enabled v3 power policy the engine SHALL check both incoming estimates and every sample
update against the inclusive linear limit. It SHALL retain each terminal estimate separately.
Through the decisive OPEN block the short candidate uses τ/2.5. Retained short power and both
long estimates always use their normal constants. Device-free and managed assessments SHALL agree
under equivalent conditions.

#### Scenario: Either trajectory crosses
- **WHEN** only the candidate or only the speaker estimate reaches its limit, even transiently
- **THEN** the engine contains the whole block and records the policy, destination, lane and
  exclusive block end, preserving the primary fault and evidence of recurrence

#### Scenario: Sustained candidate under uninterrupted hold
- **WHEN** a cold short detector with τ = 100 ms and limit 0.01 observes three consecutive held
  pre-release blocks of 256 samples at 0.18 FS at a fixed 44.1 or 48 kHz
- **THEN** the strict raw mean-square veto applies from the first block and short power first
  trips at frame 768 while retained exposure remains zero

#### Scenario: Decisive opening candidate
- **WHEN** OPEN is attempted after the full uninterrupted pre-release window, which includes
  twice the normal short time constant and no long-power timer
- **THEN** a raw mean square strictly above the short limit, a signed DC or LF veto, or a trip
  still blocks OPEN on that candidate
- **AND** the engine accounts for possible drive once at normal constants and credits no decay
  for a rejected opening. Only a successful OPEN selects NORMAL for the following candidate

### Requirement: Held assessment and verified recovery

Observable held v3 candidates SHALL advance detection while leaving both retained estimates unchanged
in the absence of verified cooling. Only a verified drive-free interval SHALL earn cooling during
hold, once at each normal time constant. Reset eligibility for a complete incident SHALL require
every enabled retained estimate on each power-tripped speaker to be strictly below 60% of its own
linear limit. Eligibility alone SHALL grant neither reset nor release.

#### Scenario: Quiet held blocks after a normal power trip
- **WHEN** a cold short-only detector with τ = 1 s and limit 0.01 trips after eight normal
  256-frame blocks at 0.5 FS and 48 kHz, then observes quiet pre-release blocks under HOLD
- **THEN** reset remains ineligible after 42 quiet blocks (224 ms) and throughout unverified HOLD
- **AND** 554 ms of subsequent verified cooling still blocks reset. One further verified
  millisecond makes the incident eligible while the fault stays latched and output stays held

#### Scenario: Covered preview and loss of proof
- **WHEN** a held preview has valid coverage followed by a preview with insufficient coverage
- **THEN** only the verified interval reduces retained estimates, without charging the covered
  preview or earning qualification
- **AND** the engine rejects the invalid proof, continues checking the candidate across the
  boundary and conservatively charges possible drive at normal constants without decay

#### Scenario: Masked or uncertain exposure
- **WHEN** Main is muted, opening or unknown outside verified shutdown, or exposure is uncertain
- **THEN** possible drive can only increase retained estimates, even within a block
- **AND** missing samples, masking and gaps provide no clearance or qualification

### Requirement: Power continuity across observation and replacement

The engine SHALL preserve both v3 histories across uninterrupted changes of observation context.
After a genuine discontinuity, guarded reset or inhibited replacement it SHALL seed fresh candidate
assessment from compatible retained exposure. It SHALL carry absolute speaker estimates once,
preserve outstanding faults except those cleared by exact reset and require fresh qualification.

#### Scenario: Interrupted previews at two rates
- **WHEN** the same three cold-start 0.18 FS pre-release blocks run at 44.1 → 48 → 44.1 kHz or in
  reverse, with retirement before the second block and same-boot restoration before the third
- **THEN** each held block vetoes readiness and stays silent, both transferred powers remain zero
  and there is no short-power trip at frame 768

#### Scenario: Nonzero exposure on return
- **WHEN** compatible nonzero speaker power survives rate and process replacement
- **THEN** the engine checks the incoming value against the new limit before decay, uses the new
  rate for subsequent samples and trips on the first violating block even if a cold start would
  have passed
