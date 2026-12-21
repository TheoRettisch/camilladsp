# Standalone engine review · 16 December 2026

## Baseline before Rust changes

The clean branch `camilladsp-protected` at `b47787eec074c7961a06b12dd06ba8f8ef54466c` adds only
the 16 setup inputs to the [pinned beta 3 source](START-HERE.md#setup-record). Verified parent,
tree, ancestry (79 commits after beta 2, 11 after the planning pin), worktrees, clean reference
branch and the five copied hashes. The assignment hash matches too. The current Watchdog decisions
at `a690b7cd2fc75c0a7686674cdbb9410d77a495dc` with local edits have SHA-256
`c0a94f084d46742c2bc74cefbc6b056a5a9aee7c6fa4f0c61dadfc0caa1c9818`.
Use standard ALSA for playback. Leave the upstream threaded source untouched.

Checked all five [reference revisions](START-HERE.md#comparison-revisions) in shared Git.
`3e53129` changes the 44.1 kHz transport assumptions, independently of detector versions.
Verified the recipe at Buildroot `a1aa4c5` pins `591af6d`. The [H4/M2 record](design.md#context)
identifies `090855e`. None of the local RAUC bundles under the Carmilla projects matched
`bbd085f5…1356`. The image owner still needs to verify those bytes and signed root. Leave 1.1 open.

Linux x86_64, Rust and Cargo 1.97.1, rustfmt 1.9.0, Clippy 0.1.97, ALSA 1.2.15.3,
OpenSpec 2.2.0. Workspace minimum Rust 1.95. Beta 3 generates a local lockfile, here SHA-256
`ef788b87874a10ab2988ac67667259f7765db8a781f26772770766f8060e3ec2`.
Cargo needed write access to populate the local registry cache. Clippy and builds reported two
pre-existing deprecated `alsa::ctl::DeviceIter` uses with alsa 0.12.2. No `/dev/snd` here for
either ALSA loopback suite, XRUN, suspend or PCM drain checks.

Formatting check, all-target/all-feature Clippy and both ordinary ALSA builds passed. Workspace
tests passed at both precisions (322 engine and 47 schema each). Standard and threaded dummy
runs each passed 334 engine and 47 schema tests. Both schema documentation checks passed.
The optimized dummy selection passed all 104 graph, volume, config, lifecycle, queue teardown,
churn and pause/stall cases. No baseline test failures.

## Reuse decisions

These decisions refer to [design §§3 and 8](design.md#3-preserve-the-detector-algorithms-at-the-effective-geometry).
Both reference library suites passed (236 at `8142520`, 239 at `94de654`) from Git archives with
their own lockfiles. Both binary supervisor suites passed another nine cases each, including
ordered patch installation, stop/join, changed capture mask and failed playback open. The
reproducer below isolates the archives from the enclosing Cargo workspace.

| Prior changes | Native evidence and decision | Remaining requirement |
| --- | --- | --- |
| `0d44164`, `62a9bd4`, `8142520`, `01dfc27` | Reuse `fader.rs` and pipeline placement. `starts_at_the_limit`, Aux settings, `volume_mute_tests` cover lowering limits, ramp resize, reversal, muted edits, pause and rebuild. Old Aux startup and fade tests passed. | 4.3 verify actual first Main/Aux samples against the reference ceilings and add applied Main provenance through mixer replacement. |
| `b80681b`, `4082e4c` | Reuse schema `validate_config`, `processor_parameters_changed` (kind change rebuilds), `used_capture_channels` and supervisor mask update. Tests cover pre-mixer dependencies, sidechains in the fork and reuse after file removal on live edits in `engine_pipeline`. | 4.4 verify mask switch at install. Startup/restart drops `_impulses` in `engine.rs`, builds with an empty cache in `processing.rs`. Bind decoded taps there too. Fork FIR identity and reload tests supply the regression. |
| `3624098`, `d2c63b0` | Reuse `ConvCoeffCache::transformed` on live updates, stash and bounded RT queues. Tests cover transform selection, no reread, ordering, timeout and disconnect wakeups. Omit v4 yields and map copies. | 3.1 preallocate private histories. 4.5 and 8.4 still need owner timing under pressure. |
| `c20b2a1`, `916b965`, `68eadef`, `517d41a`, `3e53129` | Reuse both upstream loops, `BacklogTrimmer`, restart and priming tests. Both use beta 3 `drain_playback` at EOS with nonblocking retry, dshare completion, no-progress timeout and cancellation by shutdown or `EnginePipeline::stop`. Ring tests exercise stalled and cancelled drains. Fork scripted partial writes, discard, XRUN and suspend passed. | §5 port only standard-path provenance, fences, independent occupancy and exact consumption. Check negotiated endpoints separately. Retain upstream drain and cancellation comparisons. Require managed playback only on standard ALSA. |
| `0e4305c`, `3997d25`, `aab0b3e`, `68eadef`, `a1a3764`, `4d1ea8b`, `517d41a` | Reuse `EnginePipeline` barrier, joins, engine restart and tagged WebSocket validation. `engine.rs` updates active after enqueue. Patches read active. Processing checks edits only after blocking capture and playback retry. Fork idle, blocked submission, stop and pending-command tests passed. | 4.5 port minimal installed acknowledgement, ordered edit and bounded servicing guarantees. Verify disconnect and failed reopen. |
| `584bfe9`, `33fd489`, `a8518fc`, `beac3e9` | Rewrite protection identity and evidence atop native typed schema later. Fork identity, retained trip, receipt and playback tests cover absent guarantees. Omit the old local activation machine and protocol 2. | 3.6 local provenance and lifetime only. §§4–6 own installed identity, external controls and receipts. |
| `5be7df1`, `e875c68`, archive checks, `a9d5613` | Keep v5 workspace, minimum, dummy and feature builds. Omit blanket clean-tree and platform restrictions, P0 history and old capture integration. Fork archive provenance tests passed. | §7 scope packaging and bounded opt-in diagnostic replay separately. |
| `9a5367e`, `2449199`, `f3043f8`, `94de654` | Port detector-only logic. Ordinary meters and filters lack policy windows and exact vetoes. Use schema binary64 low-pass setup, preserve measurement recurrence independently of v5 sample kernels. Reference policy, DC, LF and ripple regressions passed. | 3.2–3.4 isolate both versions and derive settling. |
| `99e6216`, `50173b4`, `8a525f6`, `d70baed`, `b6883ef`, `090855e` | Port sealed model, directed certificate, lifted arithmetic and stationary-state optimizations. Fork scalar displacement, transition, underflow and first-crossing tests passed. Rewrite fixed geometry and attribution storage. | 3.1 and 3.5 bind actual dimensions. Omit device, route approval and clock rules. |

## Reproduction

Run in the specified checkout. For the unmodified baseline run the following against the setup
revision before applying the engine. Use the upstream [Python test dependencies](../../../docs/testing.md)
for the device-free E2E selection.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
cargo build --locked
cargo build --locked --features threaded-alsa
cargo test --workspace --features threaded-alsa,dummy-backend
cargo test -p camilladsp-schema --features utoipa --test ws_docs
cargo test --workspace --features dummy-backend
cargo build --profile e2e --features dummy-backend
python -m pytest -q testscripts/e2e/test_{processing,volume,config_commands,lifecycle,teardown,config_churn,dummy_states}.py
RUSTFLAGS="--cfg camillafloat_f32" cargo test --workspace
```

For the references, use fresh ignored build directories. The empty workspace declaration keeps
Cargo from enrolling the archived packages in the v5 workspace.

```bash
mkdir -p target
scratch=$(mktemp -d "$PWD/target/comparison.XXXXXX")
for rev in 8142520 94de654; do
  mkdir "$scratch/$rev"
  git archive "$rev" | tar -xf - -C "$scratch/$rev"
  printf '\n[workspace]\n' >> "$scratch/$rev/Cargo.toml"
  (cd "$scratch/$rev" && CAMILLA_PROTECTION_REVISION=$(git rev-parse "$rev") \
    CARGO_TARGET_DIR="$scratch/ref-target" cargo test --locked --lib --bin camilladsp)
done
```

Run the comparison below in the same Bash session, once per fresh pair of archives. It appends
only a test adapter inside the temporary sources. Normal cases begin admitted. Pre-release cases
have no owner and stay held. This fixes forwarding independently of old control receipts. The
44.1 kHz rate-adjust flag only satisfies the respective archived admission rules. Both guards
receive the same in-memory candidate samples and Main state.

```bash
(
set -e
for rev in 8142520 94de654; do
  file="$scratch/$rev/src/protection.rs"
  test -n "$scratch" && test -f "$file" || exit 1
  {
    echo '#[cfg(test)] mod comparison { use super::*; use serde_json::{Value,json};'
    sed -n '/^    fn cases(/,/^    }$/p' src/protection.rs
    cat <<'RUST'
#[test]
fn detector_replay() {
    let corrected = env!("CAMILLA_PROTECTION_BUILD_REVISION").starts_with("94de654");
    cases(|name,rate,policies,lane,pre,input| {
        let mut graph: Value = yaml_serde::from_str(include_str!("../testdata/protection-parity.yml")).unwrap();
        graph["devices"]["samplerate"] = json!(rate);
        if rate==44100 { graph["devices"]["enable_rate_adjust"] = json!(!corrected); }
        graph["processors"]["protection"]["parameters"]["policies"]=policies;
        let conf=config::validate_config(serde_json::from_value(graph).unwrap(),None).unwrap();
        let mut g=Guard::new(Arc::new(Shared::default()));
        assert!(g.install(&conf));
        if !pre { g.control.mode=Mode::Armed; g.qualification=Qualification::Active{frames:0}; }
        let mut veto=None;
        for samples in input.chunks_exact(256) {
            let mut a=tests::chunk();
            for w in &mut a.waveforms { w.fill(0.0); }
            a.waveforms[lane].copy_from_slice(samples);
            g.process(&mut a);
            if g.detector.prearm_veto { veto.get_or_insert(g.stream.frames); }
            if pre || g.trip().is_some() { assert!(lifecycle_tests::zero(&a)); }
            else { assert_eq!(a.waveforms[lane],samples); }
            if g.trip().is_some() {break;}
        }
        let trip=g.trip();
        let result=trip.as_ref().map(|t|(t.reason,t.channel,t.frame,t.policy_id.text(),t.destination_id.text()));
        let heat=&g.detector.history[4];
        println!("TRACE {corrected} {rate} {name} {result:?} {veto:?} {:x} {:x}", heat.short_power.to_bits(),heat.long_power.to_bits());
    });
}
}
RUST
  } >> "$file"
  (cd "$scratch/$rev" && CAMILLA_PROTECTION_REVISION=$(git rev-parse "$rev") \
    CARGO_TARGET_DIR="$scratch/ref-target" cargo test --locked --lib comparison::detector_replay -- --nocapture > "$scratch/trace-$rev")
done
cargo test --lib protection::tests::detector_replay -- --nocapture > "$scratch/trace-v5"
diff -u <(cat "$scratch"/trace-{8142520,94de654} | grep '^TRACE ') <(grep '^TRACE ' "$scratch/trace-v5")
grep -c '^TRACE ' "$scratch/trace-v5"
)
```

## Original standalone checks

Run in order from the worktree root.

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
RUSTFLAGS="--cfg camillafloat_f32" cargo test --workspace
cargo build --locked
cargo build --locked --features threaded-alsa
openspec validate rebuild-protection-integration --strict
```

Formatting and Clippy passed with only the same two ALSA warnings. Both workspace runs passed
347 engine and 47 schema tests. Both ordinary ALSA builds and strict change validation passed.
The 25 protection tests adapt the fork's in-module oracles and cover the new geometry, version
and state boundaries. Upstream tests remain unchanged. The replay compares final candidates
without changing the real pipeline or exercising a physical output.

## Standalone boundary

The standalone configuration types and inventory checks live in
`camilladsp_schema::protection`. The engine prepares the numerical models and owns all detector
state. Call `Plan::compile(parameters, geometry, calibration)`, then `SignalEngine::new(plan, context)`.
Supply a stable `CalibrationId` for the calibrated output scales. Changing any scale must change
the ID. This conservative identity covers the full set of loads.
The v4 fixtures supply only signals, destinations and policies. Neither a graph nor a routing
digest is required. `Plan::targets()` reports resolved policy IDs, versions, raw observation
contributions and whole-block frames. Divide by the effective rate for seconds. A 2 s hold at
44.1 kHz and 256 frames contributes 88,200 frames and first completes at 88,320. Frozen needs
a signature baseline. Signed DC reserves an extra alignment window.

Supply complete planar binary64 blocks, valid frame count, actual Main visibility and a caller
hold decision to `process`. A malformed block returns `Discard`. Other blocks return unchanged
`Candidate` or all-lane `Silence`. Detector state advances from the candidate even while held or
latched. Readiness never clears an external hold. Hold through the full pre-release window.
The opening block still uses pre-release checks. Returning `Candidate` selects `Normal` for
the following block.

If the whole candidate is rejected before submission, call `reject_candidate` with the
`boundary` taken immediately after `process`, before advancing the engine. Discard the signal.
Rejection preserves exposure increases, cancels any decay and commits containment zeros to
forwarded excursion history. Report any missing span through `interrupt`. Rejection, interruption,
reset and inhibited replacement restart `PreRelease` without credit. Read the resulting interval
through the accessors on `Observation`.

Use `replace` only with uninterrupted candidate and forwarded streams. An identical plan is a
no-op. A compatible edit starts a new observation attempt and retains the detector histories,
including both excursion trajectories. Geometry, revision and bindings must match. Peak limits
may change and peak coverage may be added. Power limits may change with unchanged power steps.
Other stateful policies must retain their definitions. Rejected edits leave the engine untouched.

Before retiring a stream, use `check_transfer` to reject a changed calibration, algorithm,
speaker mapping, power inventory or time constant. Under inhibition, `install_after_retirement`
rechecks compatibility and carries absolute power once by destination ID. The new plan supplies
the steps and limits. Check incoming power before the first block or candidate-free decay.
Restart all consecutive histories and settling even at the same rate.
A replacement engine consumes a `snapshot` via `restore` against the independently retained
final `boundary`. Each load must match the completed prefix, with its original rate, limit and
time constant. A failed restore gives no engine.
This move-only in-memory model assumes one boot. Real process, boot, stream and publication
identity, proof of the last completed assessment and exclusion of unverified output remain open.

`fault` retains first attribution. `incident` exposes the complete outstanding set, with first
and latest occurrences grouped by assessment generation. Copy it off the audio path. Verified
persistence preserves the generation. A fresh crossing, including within a block, advances it.
Masking or interruption invalidates the continuity revision without proving clearance. Coverage
and numerical failures leave completeness unproved and block reset. `reset_eligible` checks
completeness and the power margin. `reset` rechecks both and compares the entire incident including
engine identity and continuity. Success advances reset and floor once and restarts the baseline,
consecutive histories and model settling. The caller retains hold, supplies the simultaneous
candidate for assessment and owns all external prerequisites. No command waits here. Runtime
integration must bind reset to the current owner, stream and installed configuration and reject
loss of required protection or managed hold.

Use `bind_recovery` with the external source and attempt before taking a cooling boundary.
Supply the same identities and that exact prefix, including the prior credited end, in `VerifiedOff`.
Start only after all possible drive. Use `cool` without candidates, or `preview` for an interval
covering one complete held block. Split the proof at candidate boundaries. Both operations consume
their prefix and reject overlap. Distinct estimates decay by `exp(−seconds / normal_tau)`.
A preview advances the candidate trajectory and earns no credit. When drive becomes possible,
check both trajectories until interruption or reset. An unproved preview remains held and can
charge exposure. The caller must report any missing span via `interrupt` and establish interval
coverage externally. No local timestamp can establish absence of drive.

### Technical limits and arithmetic

- Nonzero rate representable by a model's u32, at most 4,096 lanes, 1,024 loads and nine policies
  per load. Reserve at most `14 × destinations + 2 × lanes + 1` incident entries, including
  numerical failures and coverage. Fold ordered crossings into fixed state per detector. A peak
  hit can require an extra scan per destination. Power tracks at most two trajectories per
  detector and decay costs one exponential per enabled estimate per interval. Allocate snapshots
  and acknowledgement copies outside processing. Bound the product of block size and lane/load count by
  `block × (lanes + destinations) ≤ 2²⁰` before allocating. Each target has a fixed number of
  passes. No resize, map lookup, reader, lock or I/O in processing. The engine always takes f64,
  including when testing the ordinary f32 build. No f32 graph adapter was added.
- DC sums at most 192 blocks of at most 524,288 samples each. A finite squared sum bounds each
  magnitude by √MAX. Frame counts remain exactly representable. Preserve compensated residuals
  and fused comparisons. LF windows retain the reviewed limits of 32 and 64 blocks and must both
  be shorter than the block's frame count for sum headroom. Reject an unrepresentable filter,
  an expected crossover at or above Nyquist or a failed error bound before processing.
- LF uses the v5 schema's equivalent binary64 coefficients and the reference measurement
  recurrence. For rounded complex poles use an upper radius r and section inverse norm bounded by
  `D = (1−r)⁻²`. Require `G = 4 b₀ D ≤ 3` and section DC gain within 1e−9 of unity. Relative to
  bounded peak input, stage amplitudes stay below 4 and 16. Each section's three multiply/add
  updates introduce at most `64 ε` times its input plus output envelope per sample, allowing
  for both delays. Propagating both errors requires `64 ε D (5 G + 20) ≤ 1e−6` for binary64 ε.
  This is an absolute envelope error relative to input peak.
- Apply the [four-pole tail bound](references/PROTECTION_DETECTORS.md#startup-allowance) to the
  rounded section. Bound the numerator factor by 2, above both the reference 1.83 and the
  absolute b₀². With J = S × block − 3, round the geometric ratio and exponentiation upwards.
  Require a decreasing tail below 0.0002. Keep the eight-block minimum and increase it as
  necessary. The independent step and complex impulse checks include the slowest admitted
  response at the minimum corner. Detection starts immediately. At 192 kHz, 32 frames, 200 Hz,
  W = H = 1, S = 291. The required interval is 9,344 frames after baseline. A −20 dBFS step
  against −24 dBFS first vetoes and trips at block 17, frame 544, including on fresh replay after
  interruption. Eight settling blocks alone could have allowed readiness at block 10.
- Excursion verifies all 12 words and the interval certificate at the actual block length. Its
  20 binary powers can certify at most 2²⁰ settling frames. A wrong-rate pack fails explicitly.
  The available 48 kHz fixtures also exercise 128-frame blocks, forwarded zeros, resumption,
  independent load trajectories and subnormal first crossings. No 44.1 kHz pack was supplied.

## Detector comparison

Each cell gives **archive / engine** decisive frame. Frames start at zero for instantaneous
faults. Window and power decisions use the exclusive block end. A dash means no trip during
the trace. Comparisons use 24 lanes and 256 frames, cold histories except for the stated
LF warmup. The 33 cases per revision compare first reason, lane, frame, policy, destination,
first veto and terminal short/long heat words. Both sides check containment and healthy samples.
All 66 matched within their revision. There is no cross-version equivalence claim.

| Detector and revision | 44,100 Hz | 48,000 Hz | Lane / destination / policy |
| --- | --- | --- | --- |
| Peak, v1 | 7 / 7 | 7 / 7 | 4 / sub_a / p, shared tie |
| Nonfinite, v1 | 7 / 7 | 7 / 7 | 23, untargeted |
| Numeric overflow, v1 | 256 / 256 | 256 / 256 | 23, untargeted |
| RMS, v1 | 512 / 512 | 768 / 768 | 2 / mid_l / r |
| Crest/tone, v1 | 512 / 512 | 768 / 768 | 0 / tw_l / t |
| Frozen, v1 | 768 / 768 | 1,024 / 1,024 | 0 / tw_l / f |
| Negative DC, v1 | 32,768 / 32,768 | 32,768 / 32,768 | 4 / sub_a / d, veto 16,384 |
| Pre-release short, v1 and v2 | 512 / 512 | 512 / 512 | 0 / tw_l / s, veto 256 |
| Short and long pulses, v1 | — / — | — / — | 0 / tw_l, both positions |
| Short and long pulses, v2 | 256 / 256 | 256 / 256 | 0 / tw_l / s or l, both positions |
| LF step, v1 and v2 | 3,328 / 3,328 | 3,328 / 3,328 | 0 / tw_l / lf, veto 2,048 |
| LF ripple, v1 | — / — | — / — | 0 / tw_l, through 83 sine blocks |
| LF ripple, v2 | 8,704 / 8,704 | 8,960 / 8,960 | 0 / tw_l / lf |
| LF π/4 phase, v1 then v2 | unused | — / — then 8,704 / 8,704 | 0 / tw_l / lf |
| LF 0.087 control, both | unused | — / — | 0 / tw_l |
| Excursion, v1 | no pack | 223 / 223 | 4 / sub_b / x |
| Model domain, v1 | no pack | 37 / 37 | 4 / sub_b / x |
| Excursion from held zeros, v1 | no pack | 96,236 / 96,236 | 4 / sub_a / x |

**First differences and selection.** Keep `Historical` (`8142520`) for replay only.
[D03](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#camilladsp-detector-versions)
originally selected `Corrected` (`94de654`) for both powers and LF. The
[current compiler](START-HERE.md#power-history-v3) selects v3 for power and keeps v2 for LF.
Other detector versions and all thresholds are unchanged.

- The smallest pulse in the reviewed cold 5 ms, −20 dBFS, 0.9 FS example is three samples.
  Move [+0.9, −0.9, +0.9] between offsets 0 and 253, leaving the other 253 samples zero.
  Both positions have mean square 0.0094921875. At 48 kHz v1 ends at 0.006225415 either way.
  V2 reaches 0.010061982 on pulse sample three, reports frame 256 and retains 0.003506427
  early or 0.010061982 late. At 44.1 kHz the corresponding values are 0.006519485 in v1
  and 0.003474886 or 0.010945778 in v2. Both short and long cases diverge on block one.
- After 23 silent blocks, 0.092 FS at 20 Hz and 48 kHz first separates the LF policies on
  sine block 12. The six complete W = 8 means divided by the limit are 0.90314, 1.14333,
  1.21375, 1.05153, 0.90706 and 1.00330. Their average is 1.03702. Consecutive hits restart,
  averaged exposure trips. At 15 Hz and 44.1 kHz the separation is sine block 11.
- From 96,000 held frames at −0.4 FS, a +1 FS block stays below 2.4 mm on the continuous
  candidate but crosses at offset 236 from forwarded silence. The independent scalar model
  supplies the expected crossing. Full-graph FIR, biquad, volume and conversion comparisons,
  old ARM/receipt/wire tests and physical terminal-enable timing remain separate. The old
  crossover/misrouting and delayed physical enable scenarios were run in the archives only.

## Recovery reconciliation

16 December 2026 · DSP `c83faf027f47324f33ac94642b5891b0f089d822` plus this change on
`camilladsp-protected`. The only initial difference was an unstaged AGENTS.md edit, preserved.
[Central working copies](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#speaker-power-history-on-guarded-reset)
advanced from `f0831721f2a22285abb1f2dd98821fc9133993a0` to
`b037a32e05b523eaff70430da52c5fb730367648` during verification.
The [consolidated contract](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-wp0-contract.md#dsp-incident-and-power-history)
now binds cooling to the source, attempt, assessment and prior credited end.
The reviewed SHA-256 values follow.

```text
0bffa233aff09361510e3896c1b5ac4ca4aa548b08ad69f04968a3c88aa7c06c  native-integration-decisions.md
cccde50de4f0ef8f20203b2fc282f839ae2a127bebf9ef5c9d5920e94906b1fd  native-wp0-contract.md
1f5ce9dd9f41e0b236cd5eec58190e39c88a63582c58151e593702232c38d179  native-wp0-replays.md
```

[Recovery cases](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-wp0-replays.md#speaker-power-history-on-guarded-reset)
use power-enabled synthetic policies, 24 lanes and 256 frames. The comparison profiles enable
peak and frozen checks only. The table gives expected and observed digital behavior.

| Case | Expected | Observed |
| --- | --- | --- |
| Tweeter peak | Preserve both powers on both loads. Woofer at 85% adds no wait. | Reset once, woofer short tripped on the next block at frame 512. |
| Mixed assessment | Peak primary at frame 7, RMS, both powers and shared-lane excursion among seven violations. | All seven retained. Partial request rejected. After cooling, one reset, zero-credit baseline and 96,000 held frames to readiness. |
| Recovery margin | Short at 55%, long at 82% or 60% blocks. Unrelated 85% allowed. | Missing and equal blocked. One representable step below 60% passed. An enabled short companion also blocked a long-only trip. |
| Persistence | 110% to 105% continues. A dip through 85% then 103% renews. | Same primary, new generation even with terminal power 0.00440237 below 0.006. Old request rejected. Masking and gaps invalidated continuity. |
| Verified shutdown | Normal decay once, including before a request. Reject mismatched source or attempt, duplicates, overlaps and late evidence. | Matched closed-form decay. Long power still blocked after 100 ms and permitted reset after 5 s in the retirement case. A later peak invalidated the pending request. |
| Partial coverage | At 48 kHz, two 0.25 FS blocks at accelerated 40 ms reach 0.01462948 against 0.01. Only the second may drive. | An initial implementation dropped the first preview on lost proof. With 5 ms covering the second 5.33 ms block, the corrected path rejected credit, tripped and retained 0.00780167 exposure. |
| 44.1 → 48 → 44.1 kHz and reverse | Preserve absolute power with a changed time step. First short crossing on the return block. | Both crossed at frame 768. Both estimates matched independent recurrence within 1e−14. Wrong scale, mapping, time constant, predecessor, stale, absent and torn records rejected. |
| Tighter replacement limit | Trip at incoming equality before quiet samples or verified cooling. | A 10 ms interval at 5 ms tau initially hid the trip before the first block. Both paths now latch before decay. |

The engine checks eligibility and exact application. Watchdog owns the one pending manual
request, cancellation on independent faults or service loss and fresh proof. Its command
deadline begins at submission after revalidation. No automatic clearing or release follows
from eligibility. Run these checks alongside the [original standalone checks](#original-standalone-checks).

```bash
cargo test --lib protection::
cargo check
cargo fmt --all -- --check
cargo test --workspace --features pipewire-backend
cargo test --workspace --features debug,secure-websocket
cargo test -p camilladsp-schema --features utoipa
cargo clippy -p camilladsp-schema --all-targets --features utoipa -- -D warnings
cargo package --workspace --allow-dirty --offline
cargo clippy --workspace -- -D warnings
RUSTFLAGS="--cfg camillafloat_f32" cargo clippy --workspace --all-targets -- -D warnings
```

On the same Linux x86_64 toolchain and lockfile, the default, f32, PipeWire and debug plus
secure WebSocket runs each passed 359 engine and 47 schema tests. All 37 protection tests
passed. Compared the new replay against the two saved archive outputs from
[Reproduction](#reproduction). All 66 rows matched, including terminal heat words. Formatting,
check, both ordinary builds, offline package verification, schema tests including both generated
document checks, strict schema Clippy and strict OpenSpec validation passed. All-feature Clippy
passed with the two baseline warnings. Both workspace `-D warnings` commands failed on the
existing alsa 0.12.2 `DeviceIter` deprecations at `src/alsa_backend/utils.rs` lines 20 and 105.
The baseline log has both. No backend changes or lint exceptions.

Sections 3.8–3.10 cover only the in-memory results. There is no device here for ALSA loopback.
No target timing, hardware withdrawal, calibration, physical cooling, connected-amplifier or
six-rate qualification was attempted. The arithmetic uses the supplied rate, including for
future 88.2, 96, 176.4 and 192 kHz profiles. Verify higher-rate transfers separately. Retain all
earlier timing and image limitations. Standard ALSA remains the only planned protected target.

After central review, continue [4.1](tasks.md#4-require-managed-protection-for-every-playback-graph)
with mandatory managed admission. Keep the [offline results](graph-validation.md) as historical
evidence. Section 2 and sections 4 onward remain open. WP1 and DSP 2.6 remain blocked.
