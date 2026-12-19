# Rust engineering guide

Use this guide alongside [AGENTS.md](AGENTS.md). Prioritise correctness, predictable recovery
and required timing and resource bounds. Keep the implementation simple enough to verify.

## Before editing

- Inspect the working tree and preserve unrelated edits. Check the affected crate's manifest,
  minimum supported Rust version, features, target platforms and existing checks.
- Trace the path from input through state changes and side effects to callers and tests. Find
  consumers of a contract before changing it, including config, websocket and crate clients.
- Identify the behaviour to change, what must remain true and how to verify both. Reproduce
  bugs when practical. Resolve routine choices from repository evidence.

## Model the domain

- Give mutable state one owner. Derive secondary views and define when cached observations
  expire or become invalid.
- Represent mutually exclusive states with an `enum` carrying the data each variant requires.
  Keep independent dimensions separate. Match exhaustively when a new state needs a decision.
- Use newtypes where mixing units, identifiers or generations would cause errors. Enforce
  constraints with private fields and checked constructors or `TryFrom`. Ensure deserialisation
  and config updates pass through equivalent validation before use.
- Use types to enforce operation order when that simplifies the API. For externally driven
  transitions, make the runtime state and accepted events explicit.

## Keep the implementation direct

- Prefer immutable bindings, borrowed inputs such as `&str` and `&[T]`, and explicit ownership
  transfers. Clone when independent ownership is needed.
- Prefer straightforward functions, standard traits and narrow interfaces. Choose loops or
  iterators that make ordering, early exits and costs clear. Share rules that must evolve together.
- Where sequencing matters, pass events, observations and time into deterministic decision logic.
  Perform I/O separately and feed its outcome back into the state transition.
- Reuse existing facilities before adding traits, generics, macros, dependencies or configuration.
  Keep names consistent across code, tests and diagnostics. Document non-obvious guarantees and
  failure modes where they are enforced.
- Follow the [compatibility rules](AGENTS.md#breaking-changes) for public APIs, wire formats and
  features. Preserve the supported toolchain. For performance work, compare equivalent inputs and
  builds. Measure the relevant costs, including copies and contention.

## Handle failure and concurrency

- Use `Option` for expected absence and `Result` for failure. Preserve distinctions that affect
  recovery. Propagate with `?`, retaining the cause and adding actionable context at boundaries.
- Validate inputs before committing state. Define what remains valid after partial success,
  timeout, cancellation or retry. Publish a config as current only after installation succeeds.
- Reserve production `unwrap`, `expect` and panics for justified invariants or required termination.
  Explain the justification. In tests, use them when failure should fail the test.
- Use RAII for cleanup. Keep destructors free of panics and provide explicit completion when
  callers must observe cleanup errors.
- Minimise shared mutation and lock scope. Avoid holding locks across I/O or `.await`. If required
  for correctness, bound the critical section and document its invariant. Define queue capacity,
  overload handling and how blocked participants exit on cancellation, disconnect or shutdown.
- Prefer safe Rust. Isolate necessary `unsafe` behind a narrow interface. Document caller
  obligations under `# Safety` and justify unsafe operations locally with `// SAFETY:` comments.

## Real-time processing

- Prepare plans, buffers and scratch storage before processing. Validate sizes and bound work
  using the effective rate, block length, lanes and targets.
- Keep allocation, deallocation, blocking locks, synchronous logging, external I/O and unbounded
  work off audio callbacks and per-chunk DSP paths. Check implicit drops, including the last
  `Arc`, on success, error and replacement paths.
- Keep callbacks independent of readers and control services. Check queue saturation and stalled
  consumers. For deadline-sensitive work, bound waits by the actual deadline and measure worst
  observed latency and remaining margin under representative load.

## Verify the change

- Check existing coverage first. Prefer extending a focused test at the layer that owns the
  behaviour. Use independent expected results and verify relevant caller-specific guarantees,
  including argument binding, failure propagation and use of validated results.
- Replay consequential event sequences with controlled time and explicit synchronisation.
  For fixes, show that the regression case distinguishes the old and new behaviour when practical.
  Use the [existing end-to-end suite](docs/testing.md) for boundaries that need the real binary.
- For documentation, check links and examples. For Rust changes, run the
  [workspace sequence](AGENTS.md#tests-and-validation). Follow the path and target selection in
  the [CI workflow](.github/workflows/ci_test.yml) for additional checks. CI checks formatting with
  `cargo fmt --all -- --check` and treats warnings as errors with
  `cargo clippy --workspace -- -D warnings`. Keep lint exceptions narrow and justified.
- Test affected configurations separately. Linux CI runs `cargo test --workspace` once each with
  `--features pipewire-backend` and `--features debug,secure-websocket`. Retain useful upstream
  comparisons across [both ALSA builds](.github/workflows/e2e_alsa.yml). For Carmilla playback,
  verify managed operation on standard ALSA and rejection before activation on threaded and other
  unsupported builds. Report any mismatch with existing CI expectations.
- Sample precision is a rustc cfg. For sample arithmetic changes run both commands below.

```sh
RUSTFLAGS="--cfg camillafloat_f32" cargo test --workspace
RUSTFLAGS="--cfg camillafloat_f32" cargo clippy --workspace --all-targets -- -D warnings
```

- For schema changes, run `cargo test -p camilladsp-schema --features utoipa` and
  `cargo clippy -p camilladsp-schema --all-targets --features utoipa -- -D warnings`. To check
  generated websocket files alone, run the following with `UPDATE_DOCS` unset.

```sh
cargo test -p camilladsp-schema --features utoipa --test ws_docs
```

- Inspect the final diff. Never weaken a test, lint or acceptance criterion to obtain a pass.
  Report checks and results, including the command and configuration for failures. Distinguish
  confirmed pre-existing failures from regressions and identify missing evidence.

## Carmilla protection

Apply these rules to the detector and every playback path in the Carmilla fork. Consult the
[ownership design][design] and the relevant specification. Keep the upstream pipeline, faders,
startup barrier and standard ALSA loop wherever practical. Isolate protection changes and leave
threaded ALSA source untouched.

- **[Signal engine][signal]** — Keep the [device-free engine][standalone] available for tests and
  offline verification. Use actual geometry and a validated plan. Keep device selection, transport
  and deployment policy outside the detector. Preserve reviewed precision, thresholds, timing,
  decisive frames and attribution. Algorithm or threshold changes require separate review and
  versioning.
- **[Runtime admission][runtime]** — Require explicit Watchdog-managed protection and standard
  ALSA. Validate the resolved graph and actual capabilities on initial load, full replacement,
  partial edit, implicit restart, recovery and a new run after Stop. Reject missing protection
  or managed settings, bypass, downgrade and unsupported playback before activation. Preserve
  the installed graph on rejection. Generic offline validation grants no playback authority.
- **Final output** — Require exactly one enabled guard after all processing and gains. Assess
  every lane before conversion. Contain the entire invalid, incomplete or tripped block locally
  without waiting for a reader. Verify conversion and authorise only the exact immutable PCM.
  Bind each offer to the current instance, device, stream, graph, gains, frame range, history,
  generations and original deadlines. Exclude rejected, substituted and stale signal on every
  write and retry. Count accepted prefixes once and fence retired suffixes. Distinguish verified
  containment zeros from synthetic padding.
- **History and recovery** — Keep candidate and forwarded histories distinct. A gap invalidates
  continuity-dependent evidence. Preserve latched faults and compatible thermal history. Missing
  samples cannot establish cooling. Incomplete assessment requires guarded manual replacement.
  After Stop, verify retirement of output, commands and evidence under inhibition before a new
  run. Test interruptions, stale resets and immediate retrips.
- **Managed hold** — Start every run held. Accept HOLD, OBSERVE, OPEN and RESET only from
  Watchdog over the current authenticated native session. Match commands and observations to the
  owner, stream, installed graph and generations. Hold output and fence stale work if authority
  lapses or required evidence is missing, stale, contradictory or invalid. RESET leaves output held.
  Only a fresh valid OPEN after uninterrupted observation and all pre-release checks on the
  opening candidate can lift the hold. Detector readiness alone grants no authority.
- **[System boundary][boundary]** — Separate playback intent, observed progress and authorisation.
  Watchdog owns reset authorisation, independent shutdown and hardware release. Controller owns
  content admission. Require immediate withdrawal and independent inhibition on suspected bypass.
  Preserve physical inhibition during checkout. Keep WebSocket protection status read-only, with
  no polling fallback or independent reset. A successful write proves neither hardware consumption
  nor permission to release. Exercise delayed acknowledgements, stale events, lost ownership and
  faults during recovery where relevant.
- **Verification** — Preserve deadlines. Report rates, buffer sizes and timing conditions.
  Distinguish host simulation, cross-compilation, target execution, device observations and physical
  measurements. For playback acceptance at 44.1 and 48 kHz, verify useful managed playback and
  rejection of forbidden graphs and PCM offers. Verify algorithms, speaker calibration and routing
  independently. Qualify each later rate separately. Software results alone cannot establish
  physical inhibition.

[design]: openspec/changes/rebuild-protection-integration/design.md#2-explicit-ownership-and-dependency-direction
[standalone]: openspec/changes/rebuild-protection-integration/standalone.md#standalone-boundary
[signal]: openspec/changes/rebuild-protection-integration/specs/protection-signal-engine/spec.md
[runtime]: openspec/changes/rebuild-protection-integration/specs/protection-runtime-integration/spec.md
[boundary]: openspec/changes/rebuild-protection-integration/specs/protection-system-boundary/spec.md
