# Proposal

## Why

The current protection fork conflates real-time harmful-audio detection with the clock, transport, graph approval and system activation rules of one qualified installation. Rebuild the integration from a clean, pinned upstream CamillaDSP 5 base, reusing the proven detectors and their evidence, so that changes to the managed hardware or clock architecture no longer require detector code changes.

## What Changes

- Establish a new implementation branch/worktree from upstream `next5` pinned to [`883a615e1e93269acb7f9ae3b2700c0433fd35f9`](https://github.com/HEnquist/camilladsp/commit/883a615e1e93269acb7f9ae3b2700c0433fd35f9) (the selected successor to v5.0.0-beta.2, not the beta tag or a moving branch). Retain `codex/protection-status-p2` at its recorded revision as a read-only behavioral reference and independently deployable rollback baseline. Establish the clean v5 baseline before adding protection; do not inherit the old integration or unrelated fork changes.
- Split the implementation into a hardware-independent, sample-domain detector engine, a small final-output integration and backend evidence adapters. Reuse the current peak, nonfinite/numeric, RMS, short/long power, crest/tone, frozen, signed DC, tweeter LF and excursion algorithms, including validated numerical and real-time optimizations. Preserve safety semantics and compare against the existing implementation before retiring it.
- **BREAKING:** preserve ordinary upstream CamillaDSP 5 configuration/build behavior where protection is not selected. For a protected graph, resolve actual engine rate, chunk size, lane count and configured detector targets; require complete final guard coverage, but do not embed a deployment's rate list, capture topology, PCM format, clock strategy, target level or ALSA geometry in the detector or its admission path. Validate only actual technical support and explicit requirements of the selected guard/backend.
- Support both upstream standard ALSA and the optional `threaded-alsa` build as first-class protected playback paths, with the same detector and truthful hardware-consumption evidence. Keep backend-specific queue, partial-write, silence and recovery accounting in the adapters; verify both independently rather than force one deployment/backend choice into protection.
- Keep immediate local containment, persistent fault evidence, detector histories and exact sample-to-playback continuity. Remove system activation decisions from DSP protection. Publish local observation/readiness facts; CamillaWatchdog owns complete qualification, deadline, reset authorization, independent hardware inhibition and release. If contained observation is needed, implement a small externally commanded digital hold, not an autonomous competing activation state machine.
- **BREAKING:** use the native CamillaDSP 5 configuration schema and tagged WebSocket protocol; replace the coupled protection protocol-2 activation/control and fixed-geometry identity contract with a versioned, narrowly scoped evidence/control extension through the v5 typed API. Preserve required facts, conservative source timestamps, independent playback consumption, precise transactions and trip continuity. Actual technical geometry and semantic identity are reported, not self-approved; no legacy consumer may mistakenly treat a new reply as release authority.
- CarmillaController remains the owner of serialized managed rate/graph/clock transitions and content admission; it requests and waits for independent Watchdog inhibition/approval rather than transferring deployment decisions into CamillaDSP. Buildroot owns packaging, clock/transport helpers and reviewed binding artifacts; CarControl retains user volume/mute intent. Define required companion work and one coordinated cutover before changing the deployed system.
- Treat the selected upstream fixes and architecture as the primary implementation. Review the reference fixes against the pinned v5 source and regression evidence (including FIR preparation, capture dependencies, fader ramps, playback recovery, configuration/owner handling and shutdown). Reuse existing upstream implementations and tests where sufficient; port only demonstrably missing behavior or protection-specific evidence, with the smallest justified patch.
- Deliver offline detector parity, protected and ordinary pipeline coverage, geometry and both ALSA backend contract verification and a matched cross-repository acceptance plan. Keep old target evidence scoped to its original binaries and profiles; a rebuilt candidate requires its own software and target qualification before any release/deployment decision.

### Non-goals

- Rewrite the existing detector algorithms, change speaker limits or introduce new detectors.
- Track a moving upstream branch, add an unrelated future upstream upgrade, rewrite ALSA wholesale, or claim support for every backend/precision. The pinned CamillaDSP 5 migration is in scope; target backend selection remains external.
- Change hardware, physical kill timing, independent Watchdog safety policies, optical ingress/audioGuard, CarControl ownership, or existing qualified deployment geometry as part of this rebuild.
- Deploy, authorize amplifier enable, claim six-rate qualification or rewrite sibling repositories from this CamillaDSP planning change.
- Supersede or silently implement the separate `native-protection-measurement-diagnostics` proposal on the existing branch.

## Capabilities

### New Capabilities

- `protection-signal-engine`: reusable detector semantics, configured signal geometry, complete assessment and persistent detector/fault state independent of hardware or system activation.
- `protection-runtime-integration`: opt-in final guard and immediate containment, standard and threaded ALSA evidence, normal CamillaDSP 5 behavior and bounded digital hold semantics.
- `protection-system-boundary`: versioned truthful evidence and exact local controls, external ownership, compatibility/cutover and qualification obligations.

### Modified Capabilities

None. This repository has no archived/main protection capability specs yet; the existing diagnostics capability belongs to an unimplemented separate change.

## Impact

- CamillaDSP: new `src/protection*`, `src/{processing,pipeline,engine_pipeline,audiochunk,audiodevice,lib}.rs`, upstream fader and prepared coefficient paths, `camilladsp-schema` configuration/protocol, `src/websocket_server`, both ALSA adapters, CLI export, upstream dummy/ALSA end-to-end tests, build/CI and documentation. The clean base is a deliberate implementation constraint, not a request to modify or delete an existing branch.
- CamillaWatchdog: companion change to its `camilladsp-protection-status` and dependent safety/control requirements is required before a matched deployment. The existing [mandatory guard, qualification and protocol-2 contract](../../../../CamillaWatchdog/openspec/specs/camilladsp-protection-status/spec.md) must be explicitly reconciled, including ordinary CamillaDSP client migration, not treated as already satisfied by the new API.
- CarmillaController: reconcile the existing protected graph transition, renderer preparation, demand and admission requirements with the new evidence and Watchdog-owned qualification; maintain single transition owner and current user intent; migrate raw WebSocket/ordinary v5 clients. Coordinate CarControl's volume/mute and status clients with their owner.
- CarmillaDSP-Buildroot: select and package one reviewed, version-matched candidate, configure actual devices and clocks, migrate v5 graphs, packaging, dependencies and client versions, bind the selected ALSA build variant and regenerate and verify graph/profile bindings, and adapt existing managed-clock/native-rate plans to consume the generic interface. Keep the initial H4/M2 candidate, managed hardware-clock migration and six-rate expansion independently scoped.
- Implementation and cross-repository edits require an explicit apply/handoff. This proposal is authored in the existing reference worktree; carry its reviewed artifacts, not the old integration commits, to the clean implementation branch.
