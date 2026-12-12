# Proposal

## Why

The current protection fork couples harmful-audio detection to one installation's clocks, geometry and activation policy. Rebuild on a clean CamillaDSP 5 base and give [CamillaWatchdog native supervisor V3.3](../../../../CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md) the evidence and exact digital controls it needs to supervise that installation without polling.

## What Changes

- Start the implementation in an isolated worktree at upstream [`next5` commit `883a615e1e93269acb7f9ae3b2700c0433fd35f9`](https://github.com/HEnquist/camilladsp/commit/883a615e1e93269acb7f9ae3b2700c0433fd35f9). Baseline both builds first. Reuse upstream fixes for FIR preparation, capture, faders, recovery, owner/configuration handling and shutdown wherever they cover the required behavior. Preserve the detector comparison, later integration reference, deployed package pin and signed rollback artifacts separately.
- Extract the device-free detector engine. Preserve numerical behavior, fault attribution and history. Derive timing and LF filter settling from the effective plan and geometry. Reject unsupported combinations before processing.
- **BREAKING** Make protection opt-in. Ordinary graphs retain upstream behavior. Protected graphs require one final guard, complete coverage and immediate all-output containment. Keep signal-only operation independent. Managed graphs start held and cannot drop that contract through live edits. Watchdog authorizes digital opening after contained observation. The opening candidate itself must pass every pre-release veto.
- Support standard ALSA and `threaded-alsa` independently. Account for actual hardware consumption, fence queued output and retire affected model history on discontinuity, including inserted silence with no missing candidate. Report measured playback occupancy even with rate adjustment disabled.
- **BREAKING** Replace protection protocol 2 with one typed protocol 3 contract. Managed production uses a private native subscription for pushed evidence, exact controls and terminal receipts, plus a direct emergency indication backed by a durable record. Watchdog independently enforces emergency and source deadlines. Preserve native v5 tagged WebSocket operations and a read-only protection snapshot for distinct consumers. No polling fallback or second managed command path.
- Verify parity, both backends and matched consumer behavior. Require the V3.3 feasibility trials before committing to production migration, then separate software, target and deployment decisions. Device-free detector work can proceed while owner agreements and timing evidence are pending.

### Non-goals

- Change detector algorithms, speaker limits, GPIO or kill-chain requirements, hardware, route approval or deployment rate policy.
- Replace ordinary upstream DSP or ALSA behavior wholesale, promise every backend or precision, or follow a moving upstream branch.
- Implement sibling services, deploy a candidate, enable amplifiers or claim physical or six-rate qualification. Keep the existing `native-protection-measurement-diagnostics` change independent.

## Capabilities

### New Capabilities

- `protection-signal-engine` covers detector semantics, validated geometry, continuous observation, fault and history lifetime.
- `protection-runtime-integration` covers optional final protection, managed hold, candidate ordering, both ALSA paths and stream continuity.
- `protection-system-boundary` covers versioned evidence, direct notification, exact controls, ownership and coordinated migration.

### Modified Capabilities

None. The local main specification inventory is empty.

## Impact

| Owner | Required work |
| --- | --- |
| CamillaDSP | Integrate the engine, final guard, prepared graph identity, applied Main provenance, backend adapters, managed publisher, schema, offline export and bounded replay tooling into the pinned v5 workspace. |
| CamillaWatchdog | Replace the [installed protocol-2 acquisition and activation contract](../../../../CamillaWatchdog/openspec/specs/camilladsp-protection-status/spec.md) through companion changes. Native owns admission, deadlines and fault GPIO. Python owns qualification, reset policy, physical proof and heartbeat. Preserve independent hardware, thermal, route and timing gates. |
| CarmillaController and renderer | Retain serialized inhibited transitions and content authority. Review continuous revocation against the existing 25 ms acquisition guarantee, including pending demand. Python authorizes an exact opening, native commits it conditionally and the writer checks every handoff. |
| CarControl and destination owner | Keep user intent and optical readiness with their producers. Integrate ordered withdrawal and preserve independent level, mute and recovery checks. Migrate ordinary and raw v5 clients together. |
| Buildroot and deployment owners | Package one matched set of binaries, dependencies, graphs, clock helpers, calibration, route and profile identities. Verify actual endpoint geometry and selected backend. Preserve H4/M2, managed-clock and six-rate scope and a complete inhibited rollback. |

This change plans the DSP side. Transfer the reviewed planning artifacts to the clean pin at implementation time. The [design](design.md) and [tasks](tasks.md) identify companion approvals and evidence still required.
