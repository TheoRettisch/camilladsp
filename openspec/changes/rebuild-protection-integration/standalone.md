# Standalone engine review · 16 December 2026

## Baseline before Rust changes

The clean branch `camilladsp-protected` at `b47787eec074c7961a06b12dd06ba8f8ef54466c` adds only
the 16 setup inputs to the [pinned beta 3 source](START-HERE.md#setup-record). Verified parent,
tree, ancestry (79 commits after beta 2, 11 after the planning pin), worktrees, clean reference
branch and the five copied hashes. The assignment hash matches too. The current Watchdog decisions
at `a690b7cd2fc75c0a7686674cdbb9410d77a495dc` with local edits have SHA-256
`c0a94f084d46742c2bc74cefbc6b056a5a9aee7c6fa4f0c61dadfc0caa1c9818`.
Keep standard ALSA for future protected playback and ordinary threaded ALSA intact.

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
| `c20b2a1`, `916b965`, `68eadef`, `517d41a`, `3e53129` | Reuse both upstream loops, `BacklogTrimmer`, restart and priming tests. Both use beta 3 `drain_playback` at EOS with nonblocking retry, dshare completion, no-progress timeout and cancellation by shutdown or `EnginePipeline::stop`. Ring tests exercise stalled and cancelled drains. Fork scripted partial writes, discard, XRUN and suspend passed. | §5 port only standard-path provenance, fences, independent occupancy and exact consumption. Check negotiated endpoints separately. Preserve device drain and cancellation tests for both builds. |
| `0e4305c`, `3997d25`, `aab0b3e`, `68eadef`, `a1a3764`, `4d1ea8b`, `517d41a` | Reuse `EnginePipeline` barrier, joins, engine restart and tagged WebSocket validation. `engine.rs` updates active after enqueue. Patches read active. Processing checks edits only after blocking capture and playback retry. Fork idle, blocked submission, stop and pending-command tests passed. | 4.5 port minimal installed acknowledgement, ordered edit and bounded servicing guarantees. Verify disconnect and failed reopen. |
| `584bfe9`, `33fd489`, `a8518fc`, `beac3e9` | Rewrite protection identity and evidence atop native typed schema later. Fork identity, retained trip, receipt and playback tests cover absent guarantees. Omit mandatory activation and protocol 2. | 3.6 local provenance and lifetime only. §§4–6 own installed identity, external controls and receipts. |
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

## Final checks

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
state. Call `Plan::compile(parameters, geometry, revision)`, then `SignalEngine::new(plan, context)`.
The v4 fixtures supply only signals, destinations and policies. Neither a graph nor a routing
digest is required. `Plan::targets()` reports resolved policy IDs, versions, raw observation
contributions and whole-block frames. Divide by the effective rate for seconds. A 2 s hold at
44.1 kHz and 256 frames contributes 88,200 frames and first completes at 88,320. Frozen needs
a signature baseline. Signed DC reserves an extra alignment window.

Supply complete planar binary64 blocks, valid frame count, actual Main visibility and a caller
hold decision to `process`. A malformed block returns `Discard`. Other blocks return unchanged
`Candidate` or all-lane `Silence`. Detector state advances from the candidate even while held or
latched. Excursion commits the selected output. The caller reports any missing span through
`interrupt`. No observation clears an external hold or changes context. A new attempt starts
without credit. Read the resulting interval through the accessors on `Observation`.

Use `replace` only with uninterrupted candidate and forwarded streams. An identical plan is a
no-op. A compatible edit starts a new observation attempt and retains the detector histories,
including both excursion trajectories. Geometry, revision and bindings must match. Peak limits
may change and peak coverage may be added. Power limits may change with unchanged power steps.
Other stateful policies must retain their definitions. Rejected edits leave the engine untouched.

When continuity cannot be established or an edit is incompatible, inhibit and retire the old
stream before calling `install_after_retirement`. This restarts consecutive histories and settling
even for the same plan. Only matched loads with compatible power steps migrate their heat.
The runtime must independently reject loss of required protection or managed hold on a live run.

The original fault survives both paths. Plan origins and generations are local to one engine.
`reset` accepts only its exact latched fault, including a private engine identity that distinguishes
reconstructed engines within this process. The managed caller must also bind each authorized reset
to the current owner, engine lifetime, stream and installed configuration. A successful reset
leaves managed output held.

### Technical limits and arithmetic

- Nonzero rate representable by a model's u32, at most 4,096 lanes, 1,024 loads and nine policies
  per load. These separate scratch and state budgets keep lane statistics below 256 KiB and
  window/model histories below 2 MiB. Bound the product of block size and channel/load count by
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

**First differences for owner review.** No production version selected. `Historical` uses
`8142520` for all policies. `Corrected` uses `94de654` for both powers and LF. There is no
implicit default. Recommend the corrected set for review because of the following misses.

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

The next DSP step is section 4's opt-in schema and final-candidate boundary after central review.
Keep the detector version decision, image custody and section 2.6 agreements separate. No
runtime hooks, protected backend capability, qualification or deployment are part of this review.
