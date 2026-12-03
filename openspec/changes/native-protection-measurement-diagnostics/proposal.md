# Proposal

## Why

CamillaWatchdog currently inserts source-pinned Rust patches into a private checkout for owner observations and capture sealing, and reimplements DSP ramp/filter math to choose S3 stimuli. Native compile-time diagnostics and offline evaluation should evolve with the actual DSP implementation, without requiring per-revision edits to the measurement tooling.

## What Changes

- Extend the existing `protection-test-capture` feature with maintained owner recording, processing-owner registration and capture sealing/drain observation. Move the general recorder and Rust regressions from CamillaWatchdog, preserving the shared paused-control and processing-owner observation contract.
- Maintain feature-only `SealProtectionTestCapture`, `StartProtectionMeasurements`, `StopProtectionMeasurements` and `GetProtectionMeasurementOwner` with bounded, versioned observation formats, explicit loss and independently scheduled diagnostic connections.
- Add a feature-only, offline S3 input evaluator using normal config validation, the real pipeline, Volume and guard, without opening audio devices, serving RPCs, accessing GPIO or supplying target evidence.
- Support the initial `s3-volume-ramp-v1` diagnostic method using the six-destination parity graph as the logical basis for a DSP-owned fixture. Validate its actual geometry, policy and ramp, rather than a global graph hash; reject unsupported/infeasible inputs. The synthetic fixture is not a physical MOTU route/catalog.
- Support paired locked production/observer builds from the same clean selected source or identified source archive, with exact executable provenance and matching production protection-profile exports; no fictitious instrumentation patch.
- Preserve production protection, control, processing, playback, status, guard and admission semantics. Production feature-off builds contain neither added diagnostic storage/hooks nor test RPCs/evaluator entry point. No change to the protection protocol or physical qualification.
- Retire cross-repository general overlay maintenance only after Watchdog migrates its consumers and tests. Source-specific G6 queue fencing and the canonical capture-build qualification record are distinct and not automatically covered.

## Capabilities

### New Capabilities

- `protection-measurement-diagnostics`: feature-isolated bounded native observations, capture sealing, native offline S3 prediction and reviewable paired-build diagnostic contract.

### Modified Capabilities

None.

## Impact

- DSP: `src/protection/{measurements,capture,wire,control}.rs`, `src/protection.rs`, `src/processing.rs`, CLI/offline evaluator, pipeline and Volume reuse, test fixtures, CI and `PROTECTION_TEST_CAPTURE.md`.
- **Companion consumer:** CamillaWatchdog OpenSpec change `decouple-s3-measurement-tooling` supplies candidate/attempt binding, bounded input search, bench ownership, feeder/catalog admission and independent replay. Agree on capability/report formats before coding; this change delivers instrumentation first and then the evaluator/build artifacts. Watchdog consumes those, verifies shared owner contracts and removes its general overlay; physical readiness and measurement remain independently scoped future actions.
