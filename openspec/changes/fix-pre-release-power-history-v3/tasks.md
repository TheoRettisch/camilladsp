# Tasks

## 1. Preserve the replay baseline and identify v3

- [ ] 1.1 Pin the existing rate and process replacement regression to explicit v2. Run it in both
  directions and confirm the frame-768 trip, retained values, fault transfer and stale reset
  rejection. Compare the existing v1 and v2 detector traces with the [recorded replays][replays].
- [ ] 1.2 Add the v3 plan revision and reuse corrected LF and sample-wise power arithmetic.
  Verify the reported target versions for mixed policies and unchanged observation lengths.
  Keep the public selection on v2 until the v3 state transitions are in place.
- [ ] 1.3 Bind revision checks to live edits, planned transfer and same-boot restore. Exercise
  mismatched power revisions with otherwise identical parameters and verify refusal preserves
  the installed graph, retained values and latches.

## 2. Separate candidate assessment and retained exposure

- [ ] 2.1 Extend the existing engine tests with the [early reset sequence][examples]. Show the
  v2 failure at 224 ms. Require v3 to deny reset through extended HOLD and 554 ms verified off,
  then allow the exact incident reset after one further verified millisecond, still held.
- [ ] 2.2 Share the two-history scan across public processing and the managed peer. Preserve
  binary64 arithmetic and ordered trip evidence. Verify uninterrupted frame-768 detection,
  raw vetoes, incoming heat, transient peaks, same-block recurrence and unaccelerated long power.
- [ ] 2.3 Update masked and lost-proof cases to distinguish conservative normal charging from
  accelerated preview detection. Check both retained values, no double credit, invalid and stale
  intervals, and incoming-limit checks before cooling with and without a candidate.
- [ ] 2.4 Account for possible OPEN drive once and preserve the prior exposure floor on rejection.
  Exercise each history crossing alone, a veto without a trip, a denied quiet opening and
  successful OPEN followed by NORMAL. Verify containment, credit and estimates on both paths.

## 3. Preserve continuity and select v3

- [ ] 3.1 Keep both histories through uninterrupted context changes and compatible edits. Seed
  fresh candidates from retained power after interruption, exact reset and retirement. Exercise
  the [cold and warm return sequences][examples] at both rates through installation and restore.
  Check both absolute estimates, the return decision, attribution and fresh baseline.
- [ ] 3.2 Select v3 in the public compiler. Check graph admission, worker publication and recovery
  against the new plan. Verify that legacy replays still select their original revisions and
  current power-enabled plans cannot fall back to them.
- [ ] 3.3 Document the new selection and recovery semantics alongside the integration guidance.
  Record v3 outcomes separately and verify that pinned comparisons, captures and historical
  replay instructions still describe their original revisions.

## 4. Validate the integrated change

- [ ] 4.1 Build the v3 peer and run the [managed peer checks][peer] at 44.1 and 48 kHz with
  256-frame blocks. Check interrupted OPEN, reset, turnover, denied offers and compensation.
  Record v3 output separately. Use the old manifest and byte comparison only for the pinned
  revision. Report unavailable inputs and timing limits.
- [ ] 4.2 Run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features` and
  `cargo test --workspace` in order, stopping at the first failure. Run the [applicable CI checks][ci]
  including strict lint, feature builds, and workspace tests and Clippy with
  `RUSTFLAGS="--cfg camillafloat_f32"`. Report failures and unverified environments.
- [ ] 4.3 Run `openspec validate --all --strict` and review the final diff against the
  [requirements](specs/protection-signal-engine/spec.md). Confirm the v1/v2 evidence is intact.

[examples]: design.md#independent-regression-calculations
[replays]: ../rebuild-protection-integration/standalone.md#detector-comparison
[peer]: ../rebuild-protection-integration/independent-withdrawal/peer.md#reproduce-from-working-sources
[ci]: ../../../RUST-GUIDE.md#verify-the-change
