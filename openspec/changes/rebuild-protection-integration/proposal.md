# Proposal

## Why

The current protection fork couples harmful-audio detection to one installation's clocks, geometry and activation policy. Rebuild on a clean CamillaDSP 5 base and give [CamillaWatchdog native supervisor V3.3](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md) the evidence and exact digital controls it needs to supervise that installation without polling.

## What Changes

- Use the isolated `camilladsp-protected` worktree at upstream [v5.0.0-beta.3](https://github.com/HEnquist/camilladsp/commit/49ffe5be49fa49e1506fc081abeb7537e7a8169d). Baseline both ordinary ALSA builds first. Reuse upstream fixes for FIR preparation, capture, faders, recovery, owner/configuration handling and shutdown wherever they cover the required behavior. Keep the historical detector comparison, later power and LF revisions, integration reference, package pin and signed image distinct.
- Select corrected short and long power and tweeter LF for integration. Retain the historical
  replay. Bind guarded reset to the complete incident, preserve compatible speaker power through
  reset and replacement and account for verified absence of drive separately from held candidates.
- Extract the device-free detector engine. Preserve numerical behavior, fault attribution and history. Derive timing and LF filter settling from the effective plan and geometry. Reject unsupported combinations before processing.
- **BREAKING** Make protection opt-in. Ordinary graphs retain upstream behavior. Protected graphs require one final guard, complete coverage and immediate all-output containment. Keep signal-only operation independent. Managed graphs start held and cannot drop that contract through live edits. Watchdog authorizes digital opening after contained observation. The opening candidate itself must pass every pre-release veto.
- Limit protected playback to [standard ALSA](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#playback-continuity-under-load). Preserve ordinary `threaded-alsa` unchanged. At integration, reject unsupported protected playback before activation without fallback or downgrade. Account for actual hardware consumption, fence queued output and retire affected model history on discontinuity, including inserted silence with no missing candidate. Report measured playback occupancy even with rate adjustment disabled.
- **BREAKING** Replace protection protocol 2 with one typed protocol 3 contract. Managed production uses a private native subscription for pushed evidence, exact controls and terminal receipts, plus a direct emergency indication backed by a durable record. Watchdog independently enforces emergency and source deadlines. Preserve native v5 tagged WebSocket operations and a read-only protection snapshot for distinct consumers. No polling fallback or second managed command path.
- Verify detector parity by version, both ordinary builds, protected standard ALSA, rejection on threaded builds and matched consumer behavior. Require the V3.3 feasibility trials before committing to production migration, then separate software, target and deployment decisions. Device-free detector work can proceed while owner agreements and timing evidence are pending.

### Non-goals

- Change detector algorithms, speaker limits, GPIO or kill-chain requirements, hardware, route approval or deployment rate policy.
- Replace ordinary upstream DSP or ALSA behavior wholesale, promise every backend or precision, or follow a moving upstream branch.
- Implement sibling services, deploy a candidate, enable amplifiers or claim physical or six-rate qualification. Keep the existing `native-protection-measurement-diagnostics` change independent.

## Capabilities

### New Capabilities

- `protection-signal-engine` covers detector semantics, validated geometry, continuous observation, fault and history lifetime.
- `protection-runtime-integration` covers optional final protection, managed hold, candidate ordering, protected standard ALSA and rejection on unsupported builds and stream continuity.
- `protection-system-boundary` covers versioned evidence, direct notification, exact controls, ownership and coordinated migration.

### Modified Capabilities

None. The local main specification inventory is empty.

## Impact

| Owner | Required work |
| --- | --- |
| CamillaDSP | Integrate the engine, final guard, prepared graph identity, applied Main provenance, standard ALSA adapter, managed publisher, schema, offline export and bounded replay tooling into the pinned v5 workspace. |
| CamillaWatchdog | Replace the [installed protocol-2 acquisition and activation contract](/home/ozie/carmilla/CamillaWatchdog/openspec/specs/camilladsp-protection-status/spec.md) through companion changes. Native owns admission, deadlines and fault GPIO. Python owns qualification, reset policy, physical proof and heartbeat. Preserve independent hardware, thermal, route and timing gates. |
| CarmillaController and renderer | Retain serialized inhibited transitions and content authority. Review continuous revocation against the existing 25 ms acquisition guarantee, including pending demand. Python authorizes an exact opening, native commits it conditionally and the writer checks every handoff. |
| CarControl and destination owner | Keep user intent and optical readiness with their producers. Integrate ordered withdrawal and preserve independent level, mute and recovery checks. Migrate ordinary and raw v5 clients together. |
| Buildroot and deployment owners | Package one matched set of binaries, dependencies, graphs, clock helpers, calibration, route and profile identities. Verify actual endpoint geometry and selected backend. Preserve H4/M2, managed-clock and six-rate scope and a complete inhibited rollback. |

This change plans the DSP side. See the [setup record](START-HERE.md#setup-record) for the pin and transferred inputs. The [design](design.md) and [tasks](tasks.md) identify companion approvals and evidence still required.
