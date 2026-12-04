# Proposal

## Why

The current protection fork conflates real-time harmful-audio detection with the clock, transport, graph approval and system activation rules of one qualified installation. Rebuild the integration from the clean CamillaDSP 4.1.3-derived base, reusing the proven detectors and their evidence, so that changes to the managed hardware or clock architecture no longer require detector code changes.

## What Changes

- Establish a new implementation branch/worktree from `2a13f1d` (the pre-protection base of the existing fork); retain `codex/protection-status-p2` at its recorded revision as a read-only behavioral reference and independently deployable rollback baseline. Port small, justified changes rather than inheriting the old protection integration or reverting it wholesale.
- Split the implementation into a hardware-independent, sample-domain detector engine, a small final-output integration and backend evidence adapters. Reuse the current peak, nonfinite/numeric, RMS, short/long power, crest/tone, frozen, signed DC, tweeter LF and excursion algorithms, including validated numerical and real-time optimizations. Preserve safety semantics and compare against the existing implementation before retiring it.
- **BREAKING:** restore ordinary CamillaDSP configuration/build behavior where protection is not selected. For a protected graph, resolve actual engine rate, chunk size, lane count and configured detector targets; require complete final guard coverage, but do not embed a deployment's rate list, capture topology, PCM format, clock strategy, target level or ALSA geometry in the detector or its admission path. Validate only actual technical support and explicit requirements of the selected guard/backend.
- Keep immediate local containment, persistent fault evidence, detector histories and exact sample-to-playback continuity. Remove system activation decisions from DSP protection. Publish local observation/readiness facts; CamillaWatchdog owns complete qualification, deadline, reset authorization, independent hardware inhibition and release. If contained observation is needed, implement a small externally commanded digital hold, not an autonomous competing activation state machine.
- **BREAKING:** replace the coupled protocol-2 activation/control and fixed-geometry identity contract with a versioned, narrowly scoped evidence/control contract. Preserve required facts, conservative source timestamps, independent playback consumption, precise transactions and trip continuity. Actual technical geometry and semantic identity are reported, not self-approved; no legacy consumer may mistakenly treat a new reply as release authority.
- CarmillaController remains the owner of serialized managed rate/graph/clock transitions and content admission; it requests and waits for independent Watchdog inhibition/approval rather than transferring deployment decisions into CamillaDSP. Buildroot owns packaging, clock/transport helpers and reviewed binding artifacts; CarControl retains user volume/mute intent. Define required companion work and one coordinated cutover before changing the deployed system.
- Preserve upstream functionality and ordinary DSP behavior. Review the old branch's independent FIR, capture dependency, configuration transaction, volume, recovery and shutdown fixes individually; port only justified changes, preserving real safety dependencies and regression protection.
- Deliver offline detector parity, protected and ordinary pipeline coverage, geometry/backend contract verification and a matched cross-repository acceptance plan. Keep old target evidence scoped to its original binaries and profiles; a rebuilt candidate requires its own software and target qualification before any release/deployment decision.

### Non-goals

- Rewrite the existing detector algorithms, change speaker limits or introduce new detectors.
- Simultaneously upgrade CamillaDSP to a different upstream major version, rewrite its audio backends or claim support for every backend/precision.
- Change hardware, physical kill timing, independent Watchdog safety policies, optical ingress/audioGuard, CarControl ownership, or existing qualified deployment geometry as part of this rebuild.
- Deploy, authorize amplifier enable, claim six-rate qualification or rewrite sibling repositories from this CamillaDSP planning change.
- Supersede or silently implement the separate `native-protection-measurement-diagnostics` proposal on the existing branch.

## Capabilities

### New Capabilities

- `protection-signal-engine`: reusable detector semantics, configured signal geometry, complete assessment and persistent detector/fault state independent of hardware or system activation.
- `protection-runtime-integration`: opt-in final guard and immediate containment, supported backend evidence, normal CamillaDSP behavior and bounded digital hold semantics.
- `protection-system-boundary`: versioned truthful evidence and exact local controls, external ownership, compatibility/cutover and qualification obligations.

### Modified Capabilities

None. This repository has no archived/main protection capability specs yet; the existing diagnostics capability belongs to an unimplemented separate change.

## Impact

- CamillaDSP: `src/protection*`, `src/{processing,pipeline,audiochunk,audiodevice,lib,bin,socketserver}.rs`, config admission/preparation, supported playback adapters, local Volume provenance, FIR identity where required, CLI export, tests, build/CI and documentation. The clean base is a deliberate implementation constraint, not a request to modify or delete an existing branch.
- CamillaWatchdog: companion change to its `camilladsp-protection-status` and dependent safety/control requirements is required before a matched deployment. The existing [mandatory guard, qualification and protocol-2 contract](../../../../CamillaWatchdog/openspec/specs/camilladsp-protection-status/spec.md) must be explicitly reconciled, not treated as already satisfied by the new API.
- CarmillaController: reconcile the existing protected graph transition, renderer preparation, demand and admission requirements with the new evidence and Watchdog-owned qualification; maintain single transition owner and current user intent.
- CarmillaDSP-Buildroot: select and package one reviewed, version-matched candidate, configure actual devices and clocks, regenerate and verify graph/profile bindings and update existing managed-clock/native-rate plans to consume the generic interface. Keep the initial H4/M2 candidate, managed hardware-clock migration and six-rate expansion independently scoped.
- Implementation and cross-repository edits require an explicit apply/handoff. This proposal is authored in the existing reference worktree; carry its reviewed artifacts, not the old integration commits, to the clean implementation branch.
