# Tasks

## 1. Stage 1 — native owner and capture diagnostics

- [ ] 1.1 Coordinate the initial capability/RPC, offline request/report and paired-build artifact schemas with CamillaWatchdog change `decouple-s3-measurement-tooling`; publish representative typed success/refusal examples covering all identity fields in both contracts. Verify the consumer can map its binding requirements without any global DSP revision constant.
- [ ] 1.2 Migrate Watchdog's `tools/camilla_protection_measurement.rs` into `src/protection/measurements.rs` under the existing feature. Port the relevant `tests/rust/protection_measurements.rs` checks; verify session ID/overlap refusal, bounded 1,024-event recording, causal brackets, explicit loss and no producer-side blocking/allocation/I/O.
- [ ] 1.3 Connect passive queue/control/candidate and processing pause/service/resume hooks at their native ownership points, including TID registration and retirement on loop exit. Verify normal control semantics and actual paused versus candidate-bound outcomes with migrated control/lifecycle regressions; incomplete brackets and retired owners are not valid evidence.
- [ ] 1.4 Integrate native capture Seal and epoch-scoped eligibility/drain into the existing 128-record pool. Migrate/extend `tests/rust/protection_capture_seal.rs` and existing capture tests to exercise in-flight guard at Seal, trailing conversion, wrong/reused ID, later guard rejection, reset/backend retirement, overflow/missing conversion and bounded Stop retirement. Verify loss or missing conversion never yields a complete claim.
- [ ] 1.5 Register the native test-only RPCs and separate connection policy (SCHED_OTHER/0, unchanged affinity before any diagnostic work); preserve existing Start/Stop semantics and ordinary dispatch. Verify malformed/unsupported requests refuse, diagnostic policy failures fail, and status/control connections and audio owners are unaffected.
- [ ] 1.6 Verify feature-off exclusion of sample/owner RPCs and added storage/hooks in an actual ordinary binary (not just a unit-test build with cfg(test)); run production control/guard/playback regressions. The native instrumentation gate must pass before Stage 2; leave Watchdog overlay retirement to the companion change.

## 2. Stage 2 — same-executable offline S3 evaluation

- [ ] 2.1 Maintain an offline S3 fixture based on `testdata/protection-parity.yml` in the DSP tree; validate real supported geometry, destination-specific peak policies and effective 400 ms ordinary main ramp with normal configuration loading. Verify unsupported graph/rate/chunk/ramp returns refusal and synthetic route identities are not advertised as physical bindings.
- [ ] 2.2 Add a bounded device-free evaluator using the actual Pipeline, Volume, ProcessingParameters and Guard. Drive local qualification/healthy entry, exact PCM repetition/mapping and ordinary -30 to 0 dB transition; extend existing lifecycle and exact-capture fixtures to verify real first-trip policy/destination/frame and that no-trip, wrong-quarter, competing faults or invalid input cannot produce an eligible prediction.
- [ ] 2.3 Add the test-feature-only offline command and versioned capability/report export. Verify strict bounded parsing, finite work/output, graph/profile/PCM and execution identity fields, fixed method/schedule/capacity, failure report handling and no audio/server/GPIO side effects. Test that the actual feature-off CLI rejects both diagnostic entry points.
- [ ] 2.4 Verify all four quarter predictions on the supported offline fixture with the same executable used for the observer side of a paired build; retain representative eligible and infeasible reports for consumer contract tests, not target timing proof. A different unsupported geometry or absence of a valid set must remain refusal.

## 3. Paired artifact handoff and host verification

- [ ] 3.1 Document and verify ordinary locked paired production/observer builds from an exactly identified clean source revision or independently identified source archive (same dependencies, target, toolchain and settings except the feature; separate output paths). Retain the exact source/build provenance, feature and executable hashes and capability artifact without a dummy patch hash; keep existing dirty Git rejection and archive provenance requirements.
- [ ] 3.2 Run `--export-protection-profile` on both binaries for the same selected fixture/graph and check identical production-contract content. Verify mismatch or unproven source/build is ineligible for native binding; provide paired exports and exact evaluator/observer artifact plus native reports to the companion, with explicit diagnostic-only scope.
- [ ] 3.3 Extend the existing Linux CI with applicable feature-on tests and feature-off binary interface checks. Run locked checks/tests for normal and `protection-test-capture` features, including `cargo test --locked`, `cargo test --locked --features protection-test-capture`, `cargo fmt --all -- --check` and clippy for both configurations, plus existing applicable backend CI. Use meaningful existing regression extensions, not source-text/constant assertions; verify all required checks pass on correctly identified buildable sources.
- [ ] 3.4 Update `PROTECTION_TEST_CAPTURE.md` and applicable README/CLI docs with native RPCs, seal/loss/retirement, feature isolation, method/format/version, build provenance and offline limits. Verify documented example commands and cross-repository artifact contract reflect the actual behavior.
- [ ] 3.5 Deliver the verified Stage 1–2 producer interface and paired offline artifacts to Watchdog Stage 3; record the exact artifact references for interoperability checks. Confirm paused-control and processing-owner contracts are represented, while G6 source-specific and canonical capture-build migration remain explicitly excluded.

## 4. Stage 4 — coordinated cutover handoff

- [ ] 4.1 Provide the consumer with any required native schema/producer conformance corrections found by actual artifact integration; verify both repos agree on the supported capability/report/build contract. Watchdog owns deletion of its overlay and duplicated Rust tests after its consumer verification; no physical campaign is required for this DSP software deliverable.

## Subsequent verification gates (separate authorization and claims)

Host verification establishes only native diagnostic compatibility and offline
feasibility. A new live candidate needs four disconnected-bench input
confirmations against its independently reviewed graph/catalog/route, a
new S3 population claim requires the complete existing loaded population, and
deployment requires the separate exact-target qualification and owner decision.
Do not run a bench, install a diagnostic graph or claim physical credit as
part of this implementation checklist.
