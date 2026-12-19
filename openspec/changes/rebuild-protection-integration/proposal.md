# Proposal

## Why

The [Carmilla fork](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#scope-of-the-protected-camilladsp-fork)
needs one supervised playback path that cannot bypass protection during startup, edits or recovery.
Rebuild on the pinned CamillaDSP 5 base with small, isolated changes so upstream fixes remain easy
to adopt.

## What Changes

- Use the isolated `camilladsp-protected` worktree at upstream
  [v5.0.0-beta.3](https://github.com/HEnquist/camilladsp/commit/49ffe5be49fa49e1506fc081abeb7537e7a8169d).
  Keep both upstream ALSA baselines for comparison. Reuse the processing engine, FIR preparation,
  faders, startup barrier and standard ALSA loop. Leave threaded ALSA source untouched.
- Select corrected short and long power and tweeter LF for integration. Retain the historical
  replay. Bind guarded reset to the complete incident, preserve compatible speaker power through
  reset and replacement and account for verified absence of drive separately from held candidates.
- Extract the device-free detector engine. Preserve numerical behavior, fault attribution and history. Derive timing and LF filter settling from the effective plan and geometry. Reject unsupported combinations before processing.
- **BREAKING** Require Watchdog-managed protection and standard ALSA for every executable graph,
  including inhibited checkout. Reject unsupported configurations before activation. Remove
  unprotected and signal-only playback, independent reset and downgrade, even after Stop.
- Require one enabled final guard after all processing and gains. Assess every output and contain
  the whole block locally on failure. Verify conversion and authorize the exact immutable PCM
  before submission. Fence retired spans and measure hardware consumption and occupancy separately,
  including with rate adjustment disabled. Invalidate affected histories on gaps or inserted silence.
- **BREAKING** Replace protection protocol 2 with protocol 3. Every run starts held. Only Watchdog
  issues HOLD, OBSERVE, OPEN and RESET over the current private native session. RESET leaves the
  gate held. A fresh OPEN must pass all pre-release vetoes on the decisive candidate. Push evidence,
  exact receipts and direct emergency indications backed by durable records. Keep independent expiry
  and shutdown. Retain v5 configuration, volume, mute and read-only diagnostics over WebSocket.
  Reject WebSocket protection commands and polling fallback.
- Verify versioned detector parity offline, managed playback and rejection controls at 44.1 and
  48 kHz, and matched consumers. Require separate qualification for later rates. Keep the
  [V3.3](../../../../CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md)
  feasibility, target and deployment decisions separate. DSP 2.6 and Watchdog WP1 remain blocked.

### Non-goals

- Change detector algorithms, speaker limits, GPIO or kill-chain requirements, hardware, route approval or deployment rate policy.
- Provide general-purpose playback compatibility, replace upstream DSP or ALSA wholesale, or follow
  a moving upstream branch.
- Implement sibling services, deploy a candidate, enable amplifiers or claim physical or six-rate qualification. Keep the existing `native-protection-measurement-diagnostics` change independent.

## Capabilities

### New Capabilities

- `protection-signal-engine` covers detector semantics, validated geometry, continuous observation, fault and history lifetime.
- `protection-runtime-integration` covers mandatory admission, held startup, final assessment,
  authorization of converted PCM, standard ALSA continuity and rejection of unsupported playback.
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
