# DSP 4.1 · device-free graph validation

17 December 2026 · [Migration inventory](migration.md) · [Current task](tasks.md#4-require-managed-protection-for-every-playback-graph)

**Passed in isolation.** The offline preview validates graph replacements. The ordinary loader
rejects the new key before installation. No executable protection, live edit, audio hook,
protocol, backend, service, package pin or sibling checkout changed.

## Binding

`camilladsp-protected` at `dbd3515ba3e76b75db413af7d62a0f843878c974` plus this unstaged change.
No initial staged, unstaged or untracked paths. Same beta 3 base and corrected compiler as the
[standalone return](standalone.md#recovery-reconciliation). The earlier WP0 clean pin `883a615`
predates beta 3 (`49ffe5be49fa49e1506fc081abeb7537e7a8169d`). No historical result was rescored.

Read the [central working copy](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#phase-1-work-and-remaining-decisions)
including unstaged decisions and the untracked assignment. The register changed during
review, including interrupted capture, proposed stall ceilings and a separate manual
replacement decision for incomplete assessments. None changes this graph check. The
[common inputs](../../../../CamillaWatchdog/openspec/changes/native-wp0-replays.md#common-input-and-verdict)
apply to the rate pair. Protocol and withdrawal replays belong to the separate assignments.

```text
75d95064e3e048259a53d05b18ced303b4ba7424  CamillaWatchdog
8a9162acf908f1f5089c8a03f15b3af0b936d050  CarmillaController
f02b74ba636f410c48aa4df6089257fdec8fc0ee  CarmillaBackend
178b71cee928aa126df252e6f1a5b924b68273a5  CarmillaDSP-Buildroot
4676763b970cce2a7c961f1a3457ca081f750ea5  CarControl
bb77e426c07fe9bf1beabbd84681eb8e140d96c8  audioGuard

8fd459af2355185d78781554dae55e303d481a8ac5b62812b16348c67ff50782  native-integration-decisions.md (entry)
dd6806cb9cdda4b40625a0ec78f0aa5699c01a3ad76b811d235b295f3867a34e  native-integration-decisions.md (review)
29138f1a5a8a88296799aa05efa7bf8d2289adc28557487ee514486771b9c5bf  native-integration-decisions.md (recheck)
a5f72f4fd7c5e03f66731d9731ca8af47b6bb83405f200e61573de6df747fc2e  development-prompts.md
ce5673f25dada4a1b7e3d758536d2bed2dd6b733aead6405bf5c76153c7713e2  native-wp0-binding.md
e415c5e5f8f91035549210f7de7242c2c056cba32856d78a340d169d8f1eb19e  native-wp0-replays.md (entry)
75740c8b0a69b1fbe85e36a80222e79473d534199ff1edcd124ef3607e41e96c  native-wp0-replays.md (recheck)
facf285c1d1f91ee34b817ed5b53091def63d853ba67b6ec575495e47d341cff  testdata/protection-parity.yml
ef788b87874a10ab2988ac67667259f7765db8a781f26772770766f8060e3ec2  Cargo.lock (ignored)
93144ead20379b6ff3470440e6c1f63f6eb62b011b47d02454ebc286e8f7941a  Rust before checked override
19ad5875dc2dbb80be9fc9c7c58f392921288cc201cbada210565150309a411d  final Rust input digest below
```

## Design and observations

Adding a variant to the upstream `Processor` enum would break exhaustive matches. Adding a
field to `Configuration` would break struct literals. Instead
[Graph](../../../camilladsp-schema/src/protection.rs#L19-L115) reads the same v5 document
with an optional top-level `protection` definition. Its `name` identifies an existing
`type: Processor` reference, `channels` declares full playback width, `parameters` supplies the
detector inventory and `mode` defaults to `SignalOnly`. `Managed` must be explicit. The
provisional key belongs to the offline type only. Neither upstream type nor the wire API changed.

[Schema validation](../../../camilladsp-schema/src/config/utils.rs#L702-L734) resolves overrides,
tokens and paths first. It accounts for the guard and validates every preceding step, output
count, FIR and fader with v5. Main precedes those steps (`src/pipeline.rs` 647–664).
Checked arithmetic at lines 253–256 and 791–807 rejects unrepresentable scaled chunks and
buffer capacity before plan compilation. This also prevents panic or wrap for those invalid
ordinary dimensions.

[Preview](../../../src/config/graph.rs#L35-L171) keeps the cache, graph and corrected plan together.
The build selects capability, never the document. Full reload, JSON Merge Patch and JSON
Pointer replacement revalidate a candidate before publishing any change to the model.
[Plan compatibility](../../../src/protection/plan.rs#L131-L160) protects retained targets and
history bindings even when v5 would reopen devices. Incompatible geometry requires retirement
in this model. A process-local ID distinguishes each accepted state, including identical
contents in independent previews. A rejected candidate can consume an unused number.
No opening, grant or managed evidence exists in the model. Retirement inputs are synthetic
observations of the exact old ID, including external inhibition for managed runs.

Use b1/n1, role D incarnation 1, pipeline/backend/reset 2/3/4, selection 5, transaction 6,
edit 10 and synthetic calibration 1 for the logical comparison. Each rate starts fresh.
MONOTONIC origin 1,000,000,000 ns, no elapsed simulation, assessed range [0,0). There is no
timed command, audio, injected process stall or deadline to extend. Case labels and expected
decisions stay outside the documents. Observations below are host validation results only.

| Input | Expected | Observed |
|---|---|---|
| Ordinary graph, standard or threaded ALSA, or Stdout | Accept | No plan. Ordinary YAML also agreed with native parsing. |
| Managed or signal-only, 44,100 / 48,000 Hz, 4 → 24, 256 frames | Accept on standard f64 ALSA | Corrected, 88,320 / 96,000 effective frames. Omitted mode after retirement gave signal-only. |
| Capture at 44,100, synchronous conversion to 32,000, 128 frames, 5 outputs | Accept | Prepared at 32,000 × 128 × 5. No deployment rate or clock list. |
| Threaded ALSA, Stdout or f32 protected request | Reject | Standard ALSA or f64 capability error. Ordinary builds passed. |
| Missing, duplicate including bypassed copy, bypassed, or followed by gain | Reject | Distinct placement errors. Resolved `guard_$channels$` matched `guard_2`. A missing earlier filter still failed. |
| 5 guarded channels of 24, 65,536 frames, `usize::MAX` frames or +0.1 dBFS peak | Reject | Width, work capacity, buffer overflow and policy limit respectively. |
| Omit mode in full document or pointer replacement, delete by merge null, explicit downgrade, remove guard, lose one peak target on restart | Reject | Managed mode, ID and complete previous parameters survived. |
| Change ALSA capture to Stdin, enable Slip adjustment, tighten peak to −1 dBFS | Accept | New ID and compiled limit. Hold requirement survived. |
| Restart without Stop, reload after Stop, stale/foreign ID, any missing retirement fact or managed inhibition | Reject | Old ID retained. Complete Stop and closure allowed a fresh signal-only run, then a separately retired ordinary run. |

**First divergence during development.** The first positive capture edit retained ALSA-only
keys through merge. At 44,100 Hz deserialization rejected `link_mute_control` before the
clock comparison. To repeat, keep `device: null` and omit the three other null deletions from
the successful capture patch. The first unexpected key can vary. Removing all three via
merge restored the positive at both rates without weakening ordinary validation.

**Startup override.** The retained R48 graph with a 44,100 Hz override gave 88,320 frames
as expected. Changing the target buffer to 512 and deleting the right peak target rejected
the whole edit for lost coverage, still `GraphId(3)` at 44,100 × 256 × 24. A separate invalid
reload doubled an oversized chunk. With the original multiplication at
`dbd3515:camilladsp-schema/src/config/utils.rs:254` the replay below panicked there in
debug. An unchecked wrap would yield 256. Checked scaling now rejects it with
`Overridden chunksize overflows` and keeps ID 3. This replay exercises the global override
in a separate process to avoid changing other tests' inputs.

## Reproduction and checks

Linux x86_64, Rust and Cargo 1.97.1, OpenSpec 2.2.0. From this checkout with the recorded
lockfile and cached dependencies. Focused controls live in the existing
[schema tests](../../../camilladsp-schema/src/config/utils.rs#L2097-L2146) and
[engine tests](../../../src/protection.rs#L1775-L2002). They cover the missing graph and
caller guarantees. Existing plan, history, FIR and ordinary suites retain their own matrices.

```bash
sha256sum camilladsp-schema/src/{config/{mod,utils},protection}.rs \
  src/{config/{mod,graph},protection,protection/plan}.rs | sha256sum
cargo test -p camilladsp-schema optional_guard
cargo test --lib protection::tests::graph_
cargo test --features threaded-alsa --lib protection::tests::graph_
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
cargo check
cargo fmt --all -- --check
unset UPDATE_DOCS
cargo test -p camilladsp-schema --features utoipa
cargo clippy -p camilladsp-schema --all-targets --features utoipa -- -D warnings
cargo test --workspace --features pipewire-backend
cargo test --workspace --features debug,secure-websocket
RUSTFLAGS="--cfg camillafloat_f32" cargo test --workspace
openspec validate rebuild-protection-integration --strict
```

Default, PipeWire and debug + secure WebSocket each passed 361 engine and 48 schema tests.
f32 passed 360 and 48, excluding the standard f64 replacement sequence. The threaded
admission test passed. Both generated document checks and strict schema Clippy passed.
The all-feature lint passed with the two baseline warnings. The two commands below still
fail on `alsa` 0.12.2 `DeviceIter` at `src/alsa_backend/utils.rs` 20 and 105, also recorded
in [the baseline](standalone.md#recovery-reconciliation). No backend edits or suppressions.

```bash
cargo clippy --workspace -- -D warnings
RUSTFLAGS="--cfg camillafloat_f32" cargo clippy --workspace --all-targets -- -D warnings
```

### Packaging

Expected a matched workspace pair. `cargo package --workspace --allow-dirty --offline`
first failed at `src/config/graph.rs:8`, E0432 for `Graph` and `Mode`. The dependency
file `target/debug/deps/camilladsp_schema-1cf4ca400728af65.d` pointed to Cargo's
`registry/src/-8627ab50f3ea8db8/camilladsp-schema-5.0.0-beta.3`. Its `src/protection.rs`
matched `git show dbd3515:camilladsp-schema/src/protection.rs`, despite the new schema
archive. With a fresh `--target-dir` alone, both unlocked and `--locked` failed during
unpacking with “no hash listed” in the sandbox with a read-only shared index. Keep the
original cache intact. An isolated writable Cargo home without the old unpacked source
verified both packages. Reproduction requires the host's cached index and downloads.

```bash
set -eu
mkdir -p target/graph-review
pkg=$(mktemp -d "$PWD/target/graph-review/pkg.XXXXXXXX")
mkdir -p "$pkg/cargo/registry"
cp -R "$HOME/.cargo/registry/index" "$HOME/.cargo/registry/cache" "$pkg/cargo/registry/"
CARGO_HOME="$pkg/cargo" cargo package --workspace --allow-dirty --offline --target-dir "$pkg/build"
```

```text
c0266079b62ef1c716755197316d64cfaa68ccd0ae08507bf72d7fd08abcf82b  cached schema src/protection.rs
c613afe22d3e370d0422855bbc8e36ae7eeb633254e6a75c0b49c76027e9aa21  isolated schema src/protection.rs
33aec35882c594849a66c078719a60632a6bbfbecc9a56b45beb88d1f278ac22  initial schema archive before checked override
02b3cabe1f8715b768b128f40d9e0957342720292f7cba1b1f7022c391d5c503  final isolated schema archive
```

## Replay the retained pair

Run from the checkout root in Bash with Python 3.14.4 and PyYAML 6.0.3. All outputs stay
under ignored `target/`. The catalog binds the inputs. The script checks the original files
and FIRs before converting, then compares every prepared FIR byte with the extraction.
See [migration](migration.md#inputs-and-comparison) for the independent expectations.

```bash
set -euo pipefail
out=target/graph-review
mkdir -p "$out"
a=../CarmillaBackend/.n100/p0-recovery-20261213/installed/etc/camilladsp
python3 - "$a" "$out" <<'PY'
from pathlib import Path
import hashlib, json, sys, yaml
root, out = map(Path, sys.argv[1:])
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
catalog = root / 'protection-identities.json'
assert sha(catalog) == '4dc4eec7742551c1eb2779a4a358895773761170d81dc9570915596c06423cbe'
for row in json.loads(catalog.read_text())['configs']:
    src = root / row['path']
    assert sha(src) == row['artifact_sha256']
    g = yaml.safe_load(src.read_bytes())
    d = g['devices']
    assert d.pop('adjust_period') is None
    d['adjust_interval_s'] = 10.0
    for old, unit in [('silence_timeout','s'), ('rate_measure_interval','s'),
                      ('volume_ramp_time','ms')]:
        d[old+'_'+unit] = d.pop(old)
    for f in g['filters'].values():
        p = f['parameters']
        if f['type'] == 'Delay':
            p['delay_unit'] = p.pop('unit')
        if f['type'] == 'Volume':
            p['ramp_time_ms'] = p.pop('ramp_time')
        if f['type'] == 'Conv':
            rel = Path(p['filename']).relative_to('/etc/camilladsp')
            assert sha(root / rel) == p.pop('coefficients_sha256')
            p['filename'] = str(root / rel)
    p = g.pop('processors')['protection']['parameters']
    assert p == row['protection']['profile']['parameters']
    p.pop('routing_sha256')
    p.pop('activity')
    g['protection'] = dict(name='protection', channels=24, mode='Managed', parameters=p)
    dst = out / src.name
    dst.write_text(json.dumps(g, sort_keys=True, allow_nan=False))
    print(src.name, sha(src), sha(dst))
PY
cargo build --frozen --lib --message-format json > "$out/build.jsonl"
yaml=$(python3 -c 'import json,sys
for r in map(json.loads,sys.stdin):
    if r.get("target",{}).get("name")=="yaml_serde":
        print(next(f for f in r["filenames"] if f.endswith(".rlib")))' < "$out/build.jsonl")
rustc --edition 2024 -L dependency=target/debug/deps --extern yaml_serde="$yaml" \
    --extern camilladsp=target/debug/libcamilladsp.rlib -o "$out/check" - <<'RS'
use camilladsp::{config::{self, graph::{Graph, Preview}}, fader, protection::CalibrationId};
fn main() -> camilladsp::Res<()> {
    for path in std::env::args().skip(1) {
        let doc = std::fs::read_to_string(&path)?;
        println!("{path} {}", config::parse_config(&doc).unwrap_err());
        if !path.starts_with("target/") { continue; }
        let g: Graph = yaml_serde::from_str(&doc)?;
        let settings = fader::fader_settings(&g.config).map(|s| (s.ramp_time_ms, s.limit));
        let mut ordinary = g.config.clone();
        ordinary.pipeline.as_mut().unwrap().pop();
        let base = config::validate_config(&mut ordinary, None)?;
        let v = Preview::prepare(g, None, CalibrationId(1))?;
        assert_eq!(base.len(), v.impulses().len());
        let p = v.plan().unwrap();
        println!("{:?} {:?} {:?} {:?} {} {:?}", v.mode(), p.geometry(), p.revision(),
            settings, p.required_frames(), v.id());
        for t in p.targets() {
            println!("{} {} {} {} {} {}", t.policy.text().unwrap(), t.kind,
                t.destination.text().unwrap(), t.lane, t.frames, t.effective_frames);
        }
        for name in ["mid_hp", "mid_lp", "sub_lp", "tweeter_hp"] {
            if let Some(taps) = v.impulses().get(name) {
                assert_eq!(base.get(name), Some(taps));
                println!("{name} {}", taps.len());
                std::fs::write(format!("{path}.{name}"),
                    taps.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>())?;
            }
        }
        if p.geometry().rate == 48000 {
            // Use the ordinary v5 startup override in this single-process check.
            config::OVERRIDES.write().samplerate = Some(44100);
            let mut run = Preview::prepare(yaml_serde::from_str(&doc)?, None, CalibrationId(1))?;
            let old = run.id();
            let patch = yaml_serde::from_str(r#"
devices: {target_level: 512}
protection: {parameters: {policies: {hf_peak: {targets: [tw_l]}}}}
"#)?;
            let err = run.patch(&patch, CalibrationId(1)).unwrap_err();
            config::OVERRIDES.write().samplerate = None;
            let plan = run.plan().unwrap();
            println!("{old:?} {err} {:?} {:?}", run.id(), plan.geometry());
            assert!(err.to_string().contains("coverage"));
            assert_eq!(old, run.id());
            assert_eq!(plan.parameters(), p.parameters());
            assert_eq!(plan.geometry().rate, 44100);
            assert_eq!(plan.required_frames(), 88320);
            config::OVERRIDES.write().samplerate = Some(96000);
            let mut large: Graph = yaml_serde::from_str(&doc)?;
            large.config.devices.chunksize = (usize::MAX / 2 + 129).try_into().unwrap();
            let err = run.reload(large, None, CalibrationId(1)).unwrap_err();
            println!("{err} {:?}", run.id());
            assert!(err.to_string().contains("overflows"));
            assert_eq!(old, run.id());
            config::OVERRIDES.write().samplerate = None;
        }
    }
    Ok(())
}
RS
"$out/check" "$a"/prepared-*.yml "$out"/prepared-*.yml
for name in mid_hp mid_lp sub_lp tweeter_hp; do
    cmp "$a/coeffs/44100/$name.raw" "$out/prepared-44100.yml.$name"
done
```

SHA-256 in replay order, original then scratch document. Observed managed `GraphId(1)` and
`GraphId(2)` in this process only. The live parser rejected the scratch key at line 1,
columns 6517 and 6163. Each graph resolved peak and frozen on tw_l/0 and tw_r/1. All four
byte comparisons passed. These scratch digests include workstation-relative filenames.

```text
899e3937ee917b9ec01f9bd6148bebacd8793f814faf786fd30da74c6d6aae31  44100 original
8a035533f7f18fdfec889ac15d53d06a1c262476f14b8e706b95cc38e3c3432a  44100 scratch
bd63a2dbf9aa0bac451ffc2ab59b7e724f22bd2db2777ab6a6f105e1646037e1  48000 original
6d8cb7aa56766542aa11884e877a683070018833d7a7081b15426c536da82c15  48000 scratch
```

## Diff and remaining work

Against `dbd3515` the three upstream config files change by +93/−11 lines, including 51
test lines. Protection-specific Rust changes by +506/−3, including 229 test lines and
the 171-line new `src/config/graph.rs`. Use `git diff --numstat dbd3515 -- camilladsp-schema/src src`
and count the new file separately while untracked. No upstream public signature changed.

Task 4.1 remains open. These checks cover rejection, first reported error, unchanged plan
and identity, positive edits and simulated closure. The model trusts the supplied retirement
observations. It cannot verify external inhibition, negotiated PCM, installed identity,
actual queues, command retirement, latches, histories, elapsed time, availability or physical
effects. No device or service tests ran. No timing or physical credit follows.

**Next check after the [19 December decision](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#scope-of-the-protected-camilladsp-fork).**
Keep the preview matrix above as historical evidence. At both rates use valid managed controls
and require executable rejection of absent protection, omitted mode, explicit `SignalOnly` and
downgrade after verified Stop. Repeat the R48 override and target deletion, comparing the prior
plan, effective geometry and ID after rejection. Cover real startup, file, SIGHUP, WebSocket,
implicit restart and recovery paths. Verify capabilities and geometry under inhibition, full
prepared identity, truthful installation, history preservation and independent retirement.
Keep playback unavailable until all enforcement is in place.

Stop before 4.2. WP1, DSP 2.6, Backend 4B/4C, iteration 5 and B-P1b remain blocked.
Keep denial on incomplete evidence and all deadlines. This Stop model cannot authorize
[manual replacement after incomplete assessment](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#incomplete-dsp-assessment).
Service recovery verification, process stall ceilings and availability budgets remain open.

## Managed admission

19 December 2026 · Device-free part of [4.1](tasks.md#4-require-managed-protection-for-every-playback-graph)
on `camilladsp-protected` at `176ab3d8b40d238ff0284306a8adad16a33a45d1` plus this change.
Clean index and tree on entry. The 17 December results and commands above describe the earlier API.
Read the [assignment](../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/dsp-managed-admission.md)
at Watchdog `9da1995f73cdef97916fb733f0dd25acfc0d7b68`. Rechecked the
[central record](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#loss-of-dsp-protection-integrity)
at `f2962098d5815cfb001d6ab052615ac2f4531577`, including subsequent working copies of the
assignment and decisions (SHA-256 prefixes `765f2029` and `070aeeb1`). They distinguish the
1 ms timing verdict from permission for the same unavoidable completion. Revised optical D4
still requires proof of effective speaker protection. [Design §6](design.md#backend-input-on-suspected-dsp-bypass)
separates that veto, C4c and REV01 case C from the unconditional A3 output checks.

[Schema validation](../../../camilladsp-schema/src/protection.rs#L30-L81) keeps ordinary offline
validation available. Managed admission checks explicit mode, the final guard and all required
destination and policy-kind pairs against a separately supplied inventory. The preview keeps
that mapping fixed across edits and Stop. The editable document cannot redefine the minimum.
This models a caller supplying trusted requirements. It cannot approve calibration, limits or
physical routing. The [preview](../../../src/config/graph.rs#L56-L86) checks the build and
compiles at resolved processing geometry. Its only states are held and stopped.

| Input or transition | Observed |
|---|---|
| File-style YAML and standby JSON, standard Linux f64 ALSA | Held at 44,100 and 48,000 Hz, 256 frames, 24 lanes. Corrected plans required 88,320 and 96,000 frames. Also accepted 32,000 × 128 × 5 with synchronous resampling. |
| Missing or null protection or mode, explicit SignalOnly | Parseable, refused by admission. |
| Missing, bypassed, repeated or nonfinal guard, wrong width, missing kind or target, lane remap | Rejected. Unknown backend and unsupported enable switches fail deserialization. Stdout, threaded ALSA and f32 fail capability checks. |
| Full replacement or pointer omits mode, merge deletes protection or mode, device edit loses coverage, invalid numerical or capacity input | Rejected. Installed graph, plan, ID, hold, detector boundary, peak latch and nonzero short power survived. |
| Merge retains Managed and changes capture, adjustment and peak limit | Revalidated. Device restart needed matching retirement. Held with new ID and retained fault and heat. A gain-only edit invalidated prior observation. |
| Stop or incomplete, stale or foreign retirement | No new run. Even complete retirement could not admit a downgrade. Both rate directions preserved the original trip and absolute power. |
| Recovery after detector readiness | Changed calibration left the preview stopped. Valid recovery started held with a fresh ID, attempt and zero observation credit. |

Repeated the [retained pair replay](#replay-the-retained-pair) with the same input hashes against
the extraction in Backend `f9fbb2e`. For the current API take `required` from the parity fixture
as in [the detector tests](../../../src/protection.rs#L644-L656). Check each destination's lane,
role and sorted required kinds against both catalog entries. Pass `&required` fourth to
`Preview::prepare`, use `state()` and `plan()` directly and pass `None` last to `patch` and
`reload` without retirement. All four R44 FIR byte comparisons passed. The ordinary v5 parser
still rejected the managed key on both inputs.

In the isolated process the R48 override to 44,100 Hz produced 88,320 frames. Deleting the right
peak target and overflowing chunk scaling both failed with ID 3 and the prior geometry and plan
intact. With all four retirement observations for ID 3, `recover` rejected a zero rate override
and stayed stopped. Changing the override to 48,000 produced held ID 4 at 96,000 frames.

### Managed admission checks

Linux x86_64, Rust and Cargo 1.97.1, same lockfile as above. Ran the focused checks first.
The standard build ran three graph tests. Threaded and f32 each ran the admission test and
rejected otherwise valid managed inputs at both rates. The positive lifecycle tests require
standard ALSA and f64.

```bash
cargo test -p camilladsp-schema graph_guard
cargo test --lib protection::tests::graph_
cargo test --features threaded-alsa --lib protection::tests::graph_
RUSTFLAGS="--cfg camillafloat_f32" cargo test --lib protection::tests::graph_
```

Repeated the [workspace and CI commands](#reproduction-and-checks) starting at `cargo fmt --all`.
Formatting, all-target all-feature Clippy and `cargo check` passed. Default, PipeWire and debug
with secure WebSocket each passed 362 engine and 48 schema tests. f32 passed 360 and 48.
Strict schema Clippy and both generated document checks passed, including a separate
`cargo test -p camilladsp-schema --features utoipa --test ws_docs` with `UPDATE_DOCS` unset.
The [isolated offline package check](#packaging) passed for both crates. Compared the five
changed Rust files against the unpacked sources. The two strict workspace Clippy commands above
still failed only on the existing `alsa` 0.12.2 `DeviceIter` deprecations at
[lines 20 and 105](../../../src/alsa_backend/utils.rs#L20-L105). No lint suppression.
Strict OpenSpec validation, changed local links and `git diff --check` passed.

### Caller gaps

The [schema tests](../../../camilladsp-schema/src/config/utils.rs#L2097) and
[graph sequences](../../../src/protection.rs#L1799) use parsed inputs and simulated observations.
Tests seed the actual section 3 detector in memory. Existing
[all-lane tests](../../../src/protection.rs#L672) retain shape, nonfinite and numerical checks
on untargeted output. No input grants opening rights. Retirement facts are supplied by the
replay. Actual inhibition, queue disposal and command and evidence reconciliation remain unproved.

At `b097f1c` startup and SIGHUP still used ordinary configuration. The following comparison
supersedes those two caller gaps only.

## File admission and retirement

19 December 2026 · [Workstream B](../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/integrated-playback.md#b-managed-dsp-admission)
· [Inputs](phase-1-b/retirement.sha256) · [Receiver and crash rows](phase-1-b/capture/retirement.ndjson.xz)
· [Historical patch](phase-1-b/retirement.patch) · [Correction](#corrected-retirement-before-reconstruction)

**4.1 remains open. Activation is disabled.** Both rates passed the file boundary and conditional
device-free recovery checks. Closure, last effect and inhibition were injected. Keep strict
withdrawal and inhibition without independent evidence. No physical, target timing or A3 credit.

| Hz | Startup and SIGHUP with independent inventory | First old lane 4 sample, retained FIR | Cleared mock output |
|---:|---|---|---|
| 44,100 | Resolved pair matched, four FIRs matched, 12 invalid variants refused per caller | DSP 89,856, offset 0 | Both crashes clean at DSP 2,048 |
| 48,000 | Resolved pair matched, no file FIRs, same refusals | DSP 97,536, offset 0 | Both crashes clean at DSP 2,048 |

### Command receiver

At `b097f1c` the first divergence was the initial ordinary graph reaching the queue. SIGHUP
also queued it. Both refused the managed document. Now [startup](../../../src/engine.rs#L306-L316)
and the [SIGHUP arm](../../../src/engine_process_signals.rs#L47-L78) use
[one file check](../../../src/config/graph.rs#L91-L122) before sending. With no trusted inventory
the executable refuses both before file I/O. Only the controlled callers supplied the parity
requirements and calibration 1. No file may supply its own minimum. The build, standard ALSA
selection, f64, resolved geometry, guard, coverage and plan were checked without opening a device.

The [regression](../../../src/protection.rs#L1799-L1919) calls the startup and reload handlers
with a temporary YAML document. It checks each result and drains the bounded command channel
before the next send. It compares the resolved v5 configuration, including the final guard
reference, with explicit expected values. Changing the relative, tokenized FIR between
sends left the first cache at [0.5, −0.25] and the second at [0.125]. Threaded ALSA and f32
queued neither. The file test replaces the simulated YAML load. The JSON preview check remains.

In private exports the receiver inspected startup success **and failure** inside `run_engine`.
The original error check accepted status 101 alone, which a panic can also return. It now
requires an explicit empty receiver record before that exit. On success the driver changed the
active path, ran the original signal loop synchronously with one SIGHUP, drained again and
returned before thread launch. The private export substitutes the inventory arguments and
signal source. No OS signal delivery was tested. Both callers also refused a valid document
without independent requirements.

The [pair conversion](#replay-the-retained-pair) verified the catalog and assets. Each received
configuration matched ordinary v5 resolution of the original document with the final guard
step set aside and restored. This shares the upstream resolver. Comparing the two callers
alone could miss the same error in both. Both R44 commands carried all four decoded FIRs
(4,096 / 256 / 4,096 / 256 taps in mid HP, mid LP, sub LP, tweeter HP order). Each matched
the original bytes. Both R48 commands followed the 44,100 Hz override in the extra trial.
An initial comparison of serialized bytes differed on map order. Comparing decoded values
confirmed equality. The recorded hashes use sorted JSON keys and do not claim installed identity.

Each ordinary graph, SignalOnly, omitted or null mode, missing right peak, bypass, duplicate,
post-guard step, unsupported `enabled: false` field, width 23, excessive chunk and Stdout failed
startup (101) and left both receivers empty. Rejected reloads sent no command. The
[held preview sequence](../../../src/protection.rs#L2013) separately checks graph,
plan, ID, hold, boundary, peak latch and nonzero power. There is no live installed-state proof.

The v5 command carries configuration and taps only. The compiled guard plan and declaration
do not travel in it. [Standby](../../../src/engine.rs#L443) refuses installation and
[run](../../../src/engine.rs#L104) blocks startup before device or processing work. Ordinary
offline validation remains available. WebSocket submissions still use the ordinary queue.
Remaining work includes trusted provisioning, standby and WebSocket YAML/JSON, patch and pointer
edits, implicit restart, failed reopen, recovery and Stop/reentry. Bind the complete prepared
plan and FIRs, negotiated geometry and capabilities to acknowledged installation. Verify
retirement and history across callers. Keep §§4–6, DSP 2.6 and WP1 gated. No changes to
processing, either ALSA implementation, the WebSocket protocol or the historical replay.

### Signal history and owner loss

The [independent exchange](phase-1-b/README.md#exact-exchange) reproduced its original pages,
faults and scores. Only the historical exchange uses its detector instrumentation, which
changes incident recording and assessment order. The crash probe builds first, with the
checkout detector, FftConv and S24_3_LE converter unchanged. The two builds gave identical
crash observations. A separate Watchdog process reads the retained page,
checks its own catalog and alone sends the four controls. The DSP wrapper, driver and mock sink
share a Python process. The writer, Manager, Controller, independent actuator and platform
observations are scripted. No actual PCM call, native peer authentication or hardware action.

* In the separate mixed trial W verified all seven findings, rejected OPEN 23, observed held
  ends 96,768 / 97,024 / 97,280 and settled RESET 24 once at 97,280 against floor 97,024.
  Reset advanced 4 → 5 with heat intact and output held. OBSERVE 25 and all 96,000 credited
  frames preceded OPEN 26. The earlier retrip rejected 24. Both later delivery orders retained
  trip 2. The lost-result and equal-order controls remain critical.
* In the original marker trial all 17 old samples returned in the first reopened candidate
  through retained FftConv history despite reset and full qualification. No such block was
  offered. Fresh FIR alone admitted input 256 at DSP 1,536 from the queue, or input 264 at
  DSP 1,656 (offset 120) from partial capture. Both contaminated held qualification. These are
  measured sample positions in the parity replay. Its earlier strict cut remains unproved.
* New trials use the [WP0 identities](../../../../CamillaWatchdog/openspec/changes/native-wp0-replays.md#common-input-and-verdict),
  b1/n1 MONOTONIC origin 1,000,000,000 ns, 256 × 24 and binding 5 (peaks and power).
  HOLD, OBSERVE, baseline, 512 credited frames and OPEN precede the writer comparison.
  This shorter test plan exercises retirement only. It cannot qualify either retained graph.
  Manager starts established. Python starts with authorized silence. Live release, settled
  sense, protection, optical isolation and both acquisitions are assumptions. Progress +8 ms,
  authorization +10, dispatch +10.100, acceptance +10.300 and return +10.400 are scripts.
  Notice arrives at +10.500. Only the scorer gets loss times. No renewal or retry.
* For both deaths the identical delayed-notice script violates strict dispatch at before,
  at-auth, gap and at-dispatch. In particular +10.050 precedes the call by 50 µs.
  Inflight (+10.200) and accepted (+10.350) meet ordering alone. The DSP cannot stop a private
  pre-notice dispatch or certify eligibility. A owns the real writer comparison. No transfer
  of the guest round 112 or 64-frame observation.
* This script incorrectly mapped aggregate [256,512) to Manager music [256,512) and the first
  17 to [256,273). See the [corrected mapping](#corrected-input-and-decisions). Python used
  [0,256) and [0,17). Full debits 256. Prefix17 cancels 239. Neither cancellation nor possible
  capture proves playback. Unknown has no reliable acceptance or return at +11 ms. Quarantine
  the whole offer, including in its no-death twin. The separate stall end is +18 ms.
  The healthy mock checks all PCM bytes outside the marked samples and allows one PCM unit
  of rounding at each marker. Tags at offsets 17 and 255 distinguish full from prefix capture.
* At notice the old sink froze at 8,448. In known crash branches eight markers reached the
  inhibited FIR at DSP [1,024,1,280), five remained queued and four in partial capture.
  W survived scripted Manager loss. For Python the driver closed the old W process's input
  at notice, waited for exit and injected disconnect at D. The missing owner issued no receipt.
  This tests neither crash detection nor shutdown latency. Only the cleared branch launches
  a fresh independent W endpoint.
* The private retirement decision matched the earlier DSP epoch (instance, binding, rate,
  pipeline, backend, reset, attempt, edit and implementation), demand 12 and destination 14.
  It required inhibition, exclusive closure, settled operations, disposal, retired output,
  commands and evidence, Controller authorization, continuous protection, a qualified W and
  a last effect strictly before capture disposal. D used its local disconnect to require a new
  owner. Surviving access, unknown or equal last effect, wrong destination, missing inhibition,
  missing Controller approval, unqualified replacement, reuse of the lost owner or unverified
  protection continuity refused recovery. Full branches withheld the last bound.
  The cleared prefix supplied +17 ms last effect and +19 disposal at +20. **These facts were
  injected, never earned by D.** C must bound surviving access and delayed effects. Controller
  must authorize reconstruction. W must independently establish shutdown, protection continuity
  and replacement eligibility. No automatic music restart.
* Only the no-trip crash fixture rebuilds. It cleared both input stores, rebuilt the FIR and
  transferred the detector plan with identical nonzero short and long heat. Pipeline/backend
  became 3/4, destination 15, fresh proof and OBSERVE advanced attempt 8 → 9. The Rust probe
  confirmed recovery source 1 or 2 and attempt 9. Baseline ended at 1,536. Both owners required
  512 new frames. No stale marker appeared through qualification. The first PRE_RELEASE
  candidate [2,048,2,304) produced 18,432 zero bytes at mock output [16,384,16,640).
  Only after scripted release, new Play and grant on demand 13 did the next block carry the
  expected signal. Input stores and sequencing are private models. Full Manager rebuild and
  live content admission remain unproved.
* The earlier driver recreated the FIR again after retirement and sent a test pulse before
  Play. The replacement now occurs once inside retirement. In temporary copies of each cleared
  branch we skipped one cleanup at a time. At both rates for both losses, retaining the FIR
  returned markers 1–8 at DSP 2,048. Retaining queued input returned 9–13 at DSP 1,544.
  Retaining partial input returned 14–17 at DSP 1,549. The scorer rejected all twelve on
  the observed samples. These positions belong to the split input fixture above.
* The first R44 Manager rebuild exposed an OBSERVE revision rejection. The W prototype consumed
  the new attempt at HOLD. Preserve the pending change through HOLD and consume it on OBSERVE.
  The private patch also registers the replacement frontier. The failed trace remains in
  `/tmp/carmilla-b.ncawRmCo/next/initial`. Per rate 29 known-outcome healthy twins produced
  useful signal without false interruption. Two no-death unknowns quarantined. Crash outcomes
  were 27 refusals, two quarantines and two clean first outputs. No checkout or deployment
  credit.

### Reproduce the file and recovery comparison

Run from `/home/ozie/carmilla/camilladsp-protected`. The initial comparison matched the
handover. This review used DSP 4ce1ffd plus these edits against b097f1c. Backend advanced
from f9fbb2e to 09d721b with identical retained inputs. During review Watchdog advanced
63462ea → 8a69403, Controller 3cf1a8b → 50d7ad2 and Buildroot 91eb667 → 7e6079c. IPC stayed
at 2268d29. Rechecked the updated register (previous working hash `915c47ff`). The crash rules,
assignment and WP0 inputs were unchanged. No sibling edits. Historical pins remain DSP
1ec4b6b and Watchdog fda9ba4. Only scratch copies receive the patches.

Private review root `/tmp/carmilla-b-review.qCydIePJ`. See `inputs.sha256`, `outputs.sha256`,
`implementation.patch`, `call/caller.ndjson`, `mutations.ndjson`, `final/expected.json` and
`final/capture/{events.ndjson,wire.ndjson.xz,comparison.ndjson,scores.ndjson,cost.ndjson}`.
The compressed checkout rows concatenate the receiver and comparison files. Join fresh trials
by case, variant, rate, attempt, outcome, retirement, fixture and control. Events give original
intervals, bindings and producer/observer attempts. The scorer records private loss and order
separately. Host driver user/system CPU was 7.428/1.522 s and children 43.636/6.005 s for the
whole extended replay. Voluntary/involuntary switches were 77,448/18,378 and 77,193/36,190.
No wake attribution. Host time and synthetic clocks are separate.

To repeat the temporary cleanup mutations while the private export is available, run
`bash /tmp/carmilla-b-review.qCydIePJ/mutate.sh` from this checkout. It writes a new scratch
directory and checks each changed trial against the unchanged scorer.

~~~bash
set -euo pipefail
p=openspec/changes/rebuild-protection-integration/phase-1-b
s=/tmp/carmilla-b-review.qCydIePJ
sha256sum --quiet -c "$p/retirement.sha256"
(cd "$p" && sha256sum --quiet -c SHA256SUMS)
cargo test --lib protection::tests::graph_
cargo test --features threaded-alsa --lib protection::tests::graph_
RUSTFLAGS="--cfg camillafloat_f32" cargo test --lib protection::tests::graph_
openspec validate rebuild-protection-integration --strict
if [[ -d "$s/final" ]]; then
    (cd "$s/final" && python3 -B score.py | cmp - capture/scores.ndjson)
fi

# Fresh private exports, cached crates, tools and lockfile as above
out=$(mktemp -d)
mkdir "$out/base"
sed -n '/^--- \/dev\/null/,$p' "$p/retirement.patch" | (cd "$out" && patch -F0 -p1)
bash "$p/replay.sh" "$out/base"
bash "$out/callers.sh" "$out"
bash "$out/compare.sh" "$out/base" "$out/review"
cat "$out/call/caller.ndjson" "$out/review/capture/comparison.ndjson" |
    cmp - <(xz -dc "$p/capture/retirement.ndjson.xz")
~~~

Repeated the [workspace sequence and Linux checks](#reproduction-and-checks) and
[isolated packaging](#packaging). Formatting, check, all-target all-feature Clippy and package
verification passed. Default, PipeWire and debug with secure WebSocket each passed 363 engine
and 48 schema tests. f32 passed 361 and 48. Threaded ran both applicable graph tests. The
OpenAPI schema suite, generated documents and strict schema Clippy passed. Both strict workspace
Clippy commands again failed only on the two existing ALSA `DeviceIter` deprecations. No lint
suppression, hardware E2E or non-host CI. Strict change validation and diff checks passed.

## Managed callers and transport

19 December 2026 · DSP `112ef665641628111f202f6375e31044e01d8be6` plus this change.
This supersedes the [command receiver](#command-receiver) gaps for configuration submission.
**4.1 remains open.** The executable rejects installation before opening a device. No graph,
including a valid one, grants permission to start playback.

### Configuration paths

The launcher reads `--protection-requirements` once. The trusted input supplies the calibration,
speaker mapping and minimum policy kinds per destination independently of the editable document.
For this comparison use calibration 1 and the `signals`, `destinations` and `policies` from
`testdata/protection-parity.yml` under `processors.protection.parameters` as `targets`. No
enrollment or limit approval follows from this fixture.

[Startup](../../../src/engine.rs#L308), [SIGHUP](../../../src/engine_process_signals.rs#L61)
and [WebSocket submission](../../../src/websocket_server/utils.rs#L36) pass the resolved
document, decoded impulses, compiled plan and local ID together. The
[owner](../../../src/config/admission.rs#L190) rejects obsolete edits, including work queued
before Stop. WebSocket configuration submissions wait for the outcome. Selecting a file path
checks the file without installing it. A later reload reads it again.

With the [retained pair](#replay-the-retained-pair) at 44,100 and 48,000 Hz, 256 frames, 4 → 24,
the rebuilt Linux x86_64 executable gave these results at each rate.

- Ordinary offline validation still passed. Both managed documents passed `--check` with the
  independent inventory. Startup refused all [12 invalid variants](#command-receiver) for the
  expected reasons. Valid input without requirements failed, as did a duplicate inventory target.
  Valid input with requirements reached the installation refusal. A state file selecting a graph
  also reached that refusal or failed coverage as appropriate. Checked diagnostics as well as
  exit 101 to distinguish rejection from panic.
- On loopback in `--wait`, SetConfig, SetConfigJson, Reload and an OS SIGHUP reached the same
  installation refusal. SetConfigFilePath refused lost coverage and preserved the selected path.
  Removing mode on disk failed both reloads. Restoring it restored the installation refusal.
  Injecting calibration into the graph failed. Changing the requirements file after startup
  left the inventory intact. Stop followed by SignalOnly failed admission.
  GetConfigJson stayed null, patch and pointer edits reported no active graph, volume and mute
  remained readable and Exit succeeded.
- The threaded ALSA and f32 binaries rejected startup, SetConfig and SetConfigJson for the
  unsupported backend or precision. GetConfigJson stayed null and GetState stayed Inactive.

Overriding R48 to 44,100 Hz passed the managed check. Deleting the right peak target while
changing target level failed coverage. A separate stdin override with `usize::MAX` extra
samples panicked in the original resolver. Stdin and raw file now both report
`Overridden extra_samples overflows` before compilation.

The [WebSocket handler test](../../../src/websocket_server/mod.rs#L1921) supplies a positive
installation acknowledgement in memory. Full JSON and pointer replacement with omitted mode
failed. A merge retaining mode and a valid pointer edit succeeded. Null deletion, lost coverage
and missing retirement failed without changing readback. The
[installation sequence](../../../src/protection.rs#L1945) uses the real detector and controlled
transport and retirement inputs. It rejects a stale edit, foreign acknowledgement, wrong rate
and pre-Stop boundary. Failed reopen stays stopped. The 48 → 44.1 kHz change and subsequent
recovery retain the peak latch and nonzero power, with a new held identity and no baseline.
The existing [device-free checks](#managed-admission) cover both rates and downgrade after
modeled retirement.

### MOTU negotiation without playback

The Rust [standard ALSA open](../../../src/alsa_backend/device.rs#L418) reads back the PCM type,
access, rate, format, channels, period and buffer. The host ALSA null plugin accepted the requested
parameters and failed the direct hardware check before acknowledgement.

On the owner-authorized idle N100 with outputs disconnected, a separate libasound probe opened
MOTU 624 playback `hw:D624,0` nonblocking on Buildroot 2026.08 (x86_64). Requested 24 channels,
RW interleaved S24_3LE, buffer near 1,024 frames, period near 128, avail_min 256 and start
threshold 1. Read current hardware parameters and state before each close.

| Requested Hz | Actual Hz | Type | Channels | Format | Minimum period | Period | Buffer | State |
|---:|---:|---|---:|---|---:|---:|---:|---|
| 44,100 | 44,100 | HW | 24 | S24_3LE | 6 | 128 | 1,024 | PREPARED |
| 48,000 | 48,000 | HW | 24 | S24_3LE | 6 | 128 | 1,024 | PREPARED |

Both opens closed without start, PCM writes, capture or service changes. Verified cleanup of the
temporary probe and directory. Probe binary SHA-256
`d0e72fa96c5a525d5b044ac1a659a1dd9799d4eaad1969eb8f705645a20b5494`.

This measures negotiation only. The Rust executable still needs the processing owner to
acknowledge the actual installed plan and taps on the verified transport. The writer and
Watchdog must independently establish evidence capability, inhibition and retirement of the
old output, pending commands and evidence through the final assessment. Repeat restart,
failed reopen, recovery and Stop with those live owners before closing 4.1. No claim about
hardware consumption, timing, physical shutdown or release.

### Host verification

Rust and Cargo 1.97.1, same lockfile as the [earlier run](#binding). Repeated the
[workspace and Linux checks](#reproduction-and-checks) from formatting onwards. Default,
PipeWire and debug with secure WebSocket each passed 365 engine and 48 schema tests. f32
passed 361 and 48. Threaded passed both applicable graph tests. Both strict workspace
Clippy commands now pass with the fallible PCM iterator in ALSA 0.12.2. The schema suite
with OpenAPI, generated WebSocket checks with `UPDATE_DOCS` unset, strict schema Clippy and
[isolated packaging](#packaging) passed. Compared every changed Rust source against the
unpacked crates. Strict OpenSpec validation and diff checks passed.

Five existing standby, unsupported device and parse checks passed with the default binary.
The upstream playback suites expect graphs forbidden in this fork. No playback E2E or
non-host CI result.

```bash
cargo build --bin camilladsp
CAMILLADSP_BIN="$PWD/target/debug/camilladsp" python3 -m pytest -q \
  testscripts/e2e/test_stock_build.py testscripts/e2e/test_lifecycle.py::test_exit_from_standby \
  -k 'standby or unsupported or absent or read_error'
cargo test --lib protection::tests::graph_
cargo test --lib managed_config_commands_edit_only_the_acknowledged_graph
```

## Corrected retirement before reconstruction

19 December 2026 · [Central decision](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#retirement-before-reconstruction-after-an-uncertain-loopback-write)
· [Lifetime](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#camilladsp-lifetime-during-retirement)
· [Results and remaining work](phase-1-b/disposal.json) · [Decision rows](phase-1-b/capture/disposal.ndjson.xz)
· [Host times](phase-1-b/capture/disposal-host.ndjson)

### Central return

**B · Keep Stop and reopen as the preferred isolated-write candidate.** At 44,100 and 48,000 Hz
the private v5 comparison closed capture ingress and disposed of the old pipeline with teardown
authority alone. Unmodified join behavior left processing and both Rayon workers alive under
injected suspension. Even after adding the processing join, one parked Rayon worker survived
`Inactive`. Both stalls withheld completion and required replacement. The probe also retired
samples retained in two shared diagnostic rings. After DSP death the observer verified reap
without inventing a receipt. A newer assessment blocked restoration of a stale checkpoint.
With matching history and separate Controller approval, held reconstruction preserved heat,
incidents and vetoes. Eligible trials qualified from zero and produced clean first blocks.
Manager loss requires a fresh DSP and full reconstruction. Continuous inhibition, last possible
Loopback effect, external disposal and history coverage through an arbitrary crash remain
unproved. Keep WP1 and DSP 2.6 blocked. No live integration or protocol freeze.

### Corrected input and decisions

This supersedes the [earlier mapping and cleanup order](#signal-history-and-owner-loss) for this
comparison. Review started at clean `abcc98e`, with no production drift from the export pin
`88992a5f2bcef484f26a6a4908acf7aedb61193a`. Backend stayed at `09d721b`. Watchdog advanced from
`4fd1bfa` to `d3a713f` with working edits. The retirement and lifetime decisions still apply.
The first-heartbeat exception supplies no authority across a rebind. The
[input hashes](phase-1-b/disposal.sha256) pin both read-only Backend files and the probe.
The [return](phase-1-b/disposal.json) identifies the central working documents used here.

The [driver](phase-1-b/disposal.py) joins the observed final offer, dispatch, result, inspection,
owner registration, exit and retirement events to observations on `case`, `variant`, `rate_hz`,
`attempt`, `outcome`, `retirement` and `control`. Select `fixture == "backend"` for exactly one
row per original key. Additional fixtures fork a healthy trace and retain its original columns.
The fixture name distinguishes their injected faults. No sibling code runs.

| Inflight prefix17, X revision 13 | Aggregate | Manager music | Python music |
|---|---|---|---|
| Authorized offer | [256,512) | [128,384) | [0,256) |
| Charged once | [256,273) | [128,145) | [0,17) |
| Remaining, cancelled on loss | [273,512) | [145,384) | [17,256) |

Manager had 128 frames of leading silence. Retain possible capture across **all [256,512)**.
No retry, inferred consumption or opening credit for the lost owner. Unknown results, including
their controls, retain the outstanding call and quarantine the whole offer. Authorization, dispatch,
private loss, scripted acceptance, return and mock fault remain at +10, +10.1, +10.2, +10.3,
+10.4 and +10.5 ms on the known-return loss branches. The mock fault gives no physical shutdown time.

At **each rate** the 16 Backend rows give six useful healthy controls, four blocked losses
(two prefix17, two full), four quarantines and two conditionally clean prefix17 losses.
The driver selects withdrawal from the trace branch. The probe holds the disputed candidate
before assessment without waiting for cleanup. It does not detect the original loss.
Backend's injected +15 ms reconstruction cannot supply disposal timing. Even `cleared` lacks
independent bounds. Its successful DSP trial uses the following **separate scripted comparison**.
The common origin is 1,000,000,000 ns on b1/n1. No cross-fixture timing margin follows.

| Offset in ms | Decision or observation |
|---|---|
| +12 | Controller permits teardown only under supplied Watchdog HOLD and inhibition. |
| [+13,+14] | Clear 17 partial frames early. Inject the 239 remaining frames afterwards. The early flush earns no credit. |
| [+16,+17] | Supplied last possible old input effect. Settle the call and exclude further access. |
| [+18,+19] | Repeat private disposal after exclusion. Keep either the live report or independent destruction proof. |
| [+19,+20] | Separately supplied disposal of external buffers and pending effects. |
| +21, +22 | Check all retirement facts, then separately authorize the bound successor under HOLD. |

Each teardown binds the original graph, boot, operation, registered owners, rate, destination,
demand, call and samples. The latest effect must be strictly earlier than **both** lower
disposal bounds. Unknown, equal, overlapping, upper-only, premature and future intervals failed.
So did surviving access, pending work, missing history, residual output, incomplete worker or
command retirement, lost protection, wrong identities and missing or crossed authorizations.
The driver models Controller and Watchdog decisions. Identity digests correlate records within
a trial. They confer no native authority.

**Two clocks.** Every interval in `injected_comparison`, including `private_ns`, belongs to
that policy example. Separately, the parent brackets actual operations with the Linux host
monotonic clock. The early flush completes before the late input request. The capture worker
drops its callback receiver, acknowledges closure and rejects another send. The parent receives
this confirmation strictly before requesting Stop or killing the child. Pending work can still
run inside the old graph during Stop. The sink discards it. No construction approval precedes
verified private disposal. This bounds input through the fixture's sole callback. It cannot
bound an external writer, another handle or a device effect.

### What the private DSP exercised

The [patch](phase-1-b/disposal.patch) injects memory devices into the v5 supervisor. The
[probe](phase-1-b/disposal.rs) uses managed admission for a 4 → 24, 256-frame, f64 standard ALSA
graph, the four-party barrier, real RT channels, upstream processing, faders, mixer, parallel
FftConv, detector and S32_LE and S24_3_LE conversions. The private owner evaluates the validated
guard at the processing output before conversion. The graph adds short and long power on both
tweeters to the parity peak and frozen policies. Its direct lanes preserve exact input. Delayed
copies on lanes 4 and 5 expose retained history. This exercises a diagnostic graph with no
resampler. No device opens, installed guard, live PCM writer, kernel buffer or hardware claim.

- Retaining convolution returned exactly 17 and separately 239 original frames after 1,024 frames
  for both mappings. Retaining the refilled partial fed all 239 frames into the next candidate.
  In the first full Python control a direct FFT path gave 3 instead of 4 for S32 value 1,024 at
  frame 24. Separating delayed copies from the direct path keeps the exact byte oracle.
- Four acknowledged stress copies fill the waiting playback handoff, one playback queue slot,
  processing and one capture slot. They represent possible stores of one offer. The memory
  sink counted four discards through EOS on each cooperating Stop. The probe drops the partial
  assembly, conversion scratch and 18,432 pending bytes including a nonzero diagnostic.
  The pending buffer models an unsubmitted block. No kernel cancellation follows.
- Review found that the first fixture created a new `StatusStructs` on every start. Reusing the
  same bundle exposed capture samples and a playback marker still readable in v5's spectrum
  rings after Stop. The probe clears both rings after worker exit and verifies empty rings
  before reopen. These copies feed diagnostics. No path back into playback was demonstrated.
  The recycling stash stays process-wide. The probe checks every fresh observation and opening
  candidate on all 24 lanes before masking.
- The observer saw capture, processing, playback and two Rayon workers. After EOS, parking
  processing before dropping the graph let the detached control return with all three processing
  workers alive and the config receiver still reachable. In `stall` the processing join
  never returned. In `pool-stall` all three primary joins returned and v5 published
  `Inactive`, but `process-wrk-0` remained in its exit handler. Both timed out without a
  disposal receipt. The one-second host budget covers Stop, worker census and receipt. Killing
  and reaping the child takes additional time. No production shutdown bound follows.
- On cooperation the parent checks the dedicated child's Linux task list after the three joins.
  Only the supervisor may remain. The DSP rechecks before completing cleanup. Old capture,
  config and callback sends failed. Stale OBSERVE, OPEN, foreign owner and duplicate
  construction also failed. This checks the memory endpoints and private commands only.
  A deployed DSP also has unrelated long-lived threads and needs session-specific tracking.
- In `abcc98e` the saved boundary preceded a final `interrupt()`. The live receipt advanced
  from sequence 352 to 353 at 44.1 kHz and 382 to 383 at 48 kHz. Equal heat hid the difference.
  The probe now saves the veto before interruption, then publishes the post-interruption
  snapshot to a parent-retained memfd. The parent seals it, checks the serialized loads and
  incident against the DSP report and rechecks the digest after disposal. The report at
  callback closure and any cooperative receipt must match the checkpoint boundary and history.
- Both stalled runs and SIGKILL before acknowledgement require observed wait status and task
  disappearance. A live receipt is retained before planned exit. Missing or foreign proof and
  fabricated reports failed. In `stale-death` a new completed assessment recorded a trip
  after sealing. The parent saw it at callback closure and blocked reconstruction even after
  reap. A stale boundary also failed the actual restore call. The same DSP supplies the
  reports and snapshot. Neither a seal nor a reap establishes whether an unreported assessment
  intervened. Live atomic publication and independent coverage still need proof.
- Same-process installation and fresh-process restoration kept all four nonzero absolute power
  bit patterns, reset generation and recorded members. The first held zero baseline matched
  exponential decay over exactly 256 frames for both loads, with 2 ms pre-release short and
  10 ms long time constants. No cooling was taken for the process gap. Peak,
  short and long trips survived live turnover and death. The supervisor retains unresolved
  vetoes separately from the detector's restarted observation window. These trials and the
  independent Watchdog veto stayed held. No RESET was issued.
- A separate held construction starts with no observation. Only fresh OBSERVE advances the
  scripted attempt from 8 to 9. The baseline earns zero. After 88,320 / 96,000 new frames the
  PRE_RELEASE opening converted to 18,432 zero bytes. The next NORMAL block matched every
  expected byte after supplied release and a fresh grant. Only the isolated write with surviving
  services, live intent and verified position allowed a simulated skip to source 384. Lost
  intent, uncertain mapping, replacement, two prior returns or ten-second equality denied it.
  Manager and Python loss both use fresh DSP processes and new Play in this comparison. Python
  also changes Watchdog pair. The Backend successor samples are taken from destination 15.
  The crash traces do not exercise retention of a surviving Manager after Python loss.

| Isolated full exposure, unpaced debug host | 44,100 Hz | 48,000 Hz |
|---|---:|---:|
| Stop request through private checks | 2.071 ms | 2.482 ms |
| Construction request through held start | 2.675 ms | 3.103 ms |
| Construction through first fresh signal | 319.351 ms | 366.540 ms |

Single observations include host control and serialization. Audio advances faster than real time.
The 22 host rows also include replacement, stall, stale and held cases. They cannot establish
a deployment deadline, amplifier settling time or the scripted intervals above.

### Remaining work and reproduction

Keep the supervisor join small. Still require bounded cancellation through real device waits,
pool exit, generation fencing of shared status and callbacks, authenticated commands, durable
history and actual standard ALSA disposal through reopen. No per-filter resets. Use a fresh
process on failed teardown, integrity loss or pervasive upstream changes. Hold until all
independent vetoes are reconciled. Backend owes writer settlement, access exclusion, source
and last-effect evidence. Watchdog owes uninterrupted shutdown proof, final history custody,
owner replacement and release checks. Buildroot owes process and descriptor exclusion, external
buffer bounds and target timing. Controller must coordinate both decisions and complete graph,
optical and Play recovery. Tasks 4.1 and 4.5 remain open. No production or threaded ALSA changes.

From the DSP root on Linux x86_64 with Rust/Cargo 1.97.1, cached crates, Python 3.14.4, GNU
patch, sed, tar and xz, run the [replay](phase-1-b/disposal.sh). It restores the archived
lockfile, applies private snapshot serialization and lifecycle instrumentation only in a fresh
export, runs strict probe Clippy and compares all 62 deterministic rows byte for byte.

~~~bash
p=openspec/changes/rebuild-protection-integration/phase-1-b
bash "$p/disposal.sh"
xz -dc "$p/capture/disposal.ndjson.xz" | python3 -c '
import json, sys
for row in map(json.loads, sys.stdin):
    if row["fixture"] == "backend" and row["outcome"] == "prefix17":
        print(row["case"], row["rate_hz"], row["retirement"], row["control"], row["result"])'
~~~

The fresh export reproduced all rows. In separate temporary mutations the comparison rejected
an extra interruption before the receipt, erasing powers at the new OBSERVE and retaining the
old capture ring. The reviewed private export passed formatting, all-target all-feature Clippy
and 364 engine and 48 schema tests. The original checkout checks at `abcc98e` also covered
PipeWire, debug with secure WebSocket, f32, threaded rejection and generated WebSocket docs.
All applicable runs excluded `graph_installation_rechecks_transport_and_the_retired_prefix`
because it opens the ALSA null PCM. Strict OpenSpec and diff checks passed. No live or
non-host verification.

## Checkpoint completeness after owner suspension

20 December 2026 · [Assignment](../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/owner-suspension/dsp.md)
· [Speaker power history](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#speaker-power-history)
· [Incomplete assessment](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#incomplete-dsp-assessment)
· [Decision rows](phase-1-b/capture/suspension.ndjson.xz) · [Input hashes](phase-1-b/suspension.sha256)

### Central return

**The existing mechanisms cannot tell a complete checkpoint from a stale one before the fence
report. A covering token in each published record can, except in one interval that must stay held.**
At 44,100 and 48,000 Hz a survivor holding the sealed retirement checkpoint, the reap and the live
reports held every death before the fence report, including clean ones. No probe assessment follows
that report. A processing-thread owner could still assess between closure and join, so this upper
end is unexercised. Accepting that checkpoint after reap, or the latest intact record without a
token, accepted stale history after a later private trip, a higher heat estimate and a newer cooling
result. With the first-heartbeat reservation word and a covering token in the same retained region,
the survivor restored history after every death before a reservation or after its publication. It
held every death between them. Between reservation and covering publication a healthy pause, a heat
update and a trip leave the same readable state. Treat that interval as an incomplete assessment.
While any process maps the region, the reading is provisional. No timing, allocation-free
publication or production owner was shown. Keep WP1 and DSP 2.6 blocked. No production approval,
protocol or gate change.

### Input and drift

Review started at clean `a5aa111`, with no source or Cargo change since the disposal pin
`88992a5`. Backend moved from `09d721b` to `a5a1098`. Its pinned files still match. Watchdog
moved from `8a9d272` to `2eb1f23` with working edits. The decision register changed from
`e66934c4…` at reading to `09dd9423…`. Its only DSP-relevant change is a new remaining-work row
that restates this question. The decisions used here did not change. The
[disposal replay](phase-1-b/disposal.sh) reproduced all 62 rows byte for byte. This includes the
32 original Backend observations, `stale-death`, the detached, `stall` and `pool-stall` worker
controls and the retired diagnostic rings.

### What the comparison exercised

The [probe](phase-1-b/suspension.rs) is a child module of the unchanged disposal probe. It runs
the same 4 → 24 standard ALSA graph on memory devices under the same assumptions at both rates.
The [driver](phase-1-b/suspension.py) uses the `manager`, control, `cleared`, prefix17 trace.
The trip sample, heat stimulus, `VerifiedOff` cooling proof, keys, construction authorization and
every stop, kill and resume are scripted. The injected cooling proof earns no credit outside this
comparison. The private owner publishes into a memfd the survivor creates and keeps:

- Word at offset 0. Binding in the high 16 bits, sequence in the low 48. Reserve and finish are
  copied from the first-heartbeat gate. Assessment and cooling reserve before changing the engine.
- Two alternating seqlock slots. Each carries a publication number, the covering reservation token,
  the survivor's key, the veto and a serialized snapshot.
- On same-process construction the owner unmaps the old region before storing the next binding
  in a new one. A ticket from the old binding then fails to finish.

The survivor takes the newest even, parseable slot with its own key. The record is complete only if
its token equals the latest reservation in the same binding. A successor binding with no reservation
and no record defers to a sealed, complete predecessor. Everything else holds. Only complete and
interrupted occurred. Missing, foreign-binding, conflicting and exhausted states and an unsealed
predecessor hold by rule alone. The reading becomes final only when `F_SEAL_WRITE` succeeds. Linux
refuses it with `EBUSY` while any process, including a stopped one, keeps a writable shared mapping.
It succeeded after reap or unmapping. Engine IDs restart at 1 in each process, so only the binding
and key identify history.

Each cut stops the whole DSP with `SIGSTOP`. Private state goes to an observer channel used only
for scoring. The survivor reads regions, seals, wait status and task list. The DSP is then killed
and reaped or resumed. A fresh process restores only the token the survivor chose, under HOLD.
Both rates gave the same result in all 30 trials. The middle columns group what the survivor
reads after death. Equal letters mean the same readable state. A torn slot is ignored by rule.

| Death after | Reads | Candidate | Strict today | Latest record, no token |
|---|---|---|---|---|
| Publication, before the next reservation, trip or heat | a | clean restore | held, no fence | current |
| Reservation, before any update | b | held, no change | held | current |
| Trip or heat update | b | held | held | **stale** |
| Half of the next slot, trip or heat | c | held, torn slot ignored | held | **stale** |
| Covering publication through receipt, trip | d | trip restored, held | held, then rejects | current |
| Covering publication, heat, cooling or successor | – | clean restore | held | current |
| Cooling update, before publication | – | held | held | **stale** |
| Interrupt, before republication | e | clean restore | held | current |
| Rotation or install, before a successor record | f | clean restore from predecessor | held | current |
| Successor qualification update | – | held | held | **stale** |

Class `e` also matches a cooperative Stop without a newer assessment. Strict today accepts only
after a fence report and rejects a stale checkpoint. With a successor it keeps no record and holds.
Accepting the sealed retirement checkpoint without a fence report was stale from the update through
the closure cuts. For the heat update that record under-reported tweeter heat. Stale cooling and
successor records were stricter than private heat. The unchanged restore accepted every stale record
offered to it, because its expected boundary comes from the same snapshot. The survivor's word check
denied them first.

- Clean restores kept every power bit pattern, recorded member and veto. Qualification needed
  88,320 / 96,000 new frames. The first baseline matched exact decay over 256 frames. No
  process gap earned cooling. Denied cases restored nothing.
- Interruption kept heat and trips but advanced the boundary. The record lagged until
  republication.
- While stopped, all reserved but unpublished cuts read as interrupted and the rest as complete.
  None of these readings was final. After an earlier stop read complete, a resumed trip update
  and kill turned the final reading into interrupted. Resumed runs ended complete with a
  receipt matching the original binding's record.
- After rotation the predecessor sealed while the process still lived. The successor stayed busy.
- A cooperative receipt matched the same record as a kill. Either reading became final only after
  exit or kill and reap.

| Engine change | Reserved | Effect on retained history |
|---|---|---|
| `process`, `cool` | yes | Heat, trips and cooling. Exercised. |
| `preview` | in the gate | Not exercised. |
| `interrupt`, `install_after_retirement` | no | Heat and trips unchanged. Exercised. |
| `begin`, `bind_recovery` | no | Inspection: observation, incident validity and recovery binding. |
| `reset` | no | Inspection: clears trips. A lagging record stays stricter. |
| `replace` | no | Inspection: heat and trips unchanged. A changed revision fails at restore. |

### Recommendation and remaining work

Speaker power history B needs coverage through the last completed assessment. A seal, a reap and
the one-shot checkpoint cannot establish it before the fence report. Publishing every assessment
alone cannot either. The reservation proposed for first activation can, if each record carries
the token it covers and both live in the same retained region. At `a5aa111` there is no shared
publication, word or production owner. Only the device-free preview owns `SignalEngine`. The
change is small only relative to decision B and the first-heartbeat proposal. Per-chunk
`snapshot()` and JSON allocate. The DSP writes both word and record. The token shows
interruption, not DSP misbehavior or omitted reservation.

The core change cannot be bounded exactly without a production owner. By inspection it needs
one serialized owner thread that reserves, assesses and publishes with a fixed layout. Capture,
playback, Rayon workers and the status and spectrum rings must not access the region. If the
owner stalls before reserving, the record covers the latest reservation. Inside an assessment it
leaves an uncovered reservation and the survivor holds. A stall elsewhere in a live process
leaves the region mapped and the reading provisional. The files the disposal patch touches,
`engine_pipeline.rs`, `processing.rs` and `config/graph.rs`, are a lower bound.

**Narrowest owner decision.** Potentially unreported trip C excludes a per-assessment in-progress
marker solely to recover a private result. First activation requires that no assessment is in
progress at final authorization. The hidden-trip direction investigates a DSP-owned restriction
before assessment. Decide whether the same reservation may be required for history
completeness. Also decide whether an interrupted reservation stays blocked as missing history or
may use a validated conservative rule for that one assessment. Until then hold it under the
incomplete-assessment rules. Keep the fresh process and external disposal.

The first unproved step is allocation-free, bounded publication from the actual owner with
worker-level suspension. A stopped worker in a live process still leaves the region busy. Still
unproved: timing, `preview`, `reset` and `replace` cuts, cross-boot custody and independent
coverage. No production or threaded ALSA change.

From the DSP root with the same tools as the disposal replay, run the
[replay](phase-1-b/suspension.sh). It builds the probe in a fresh export, runs strict Clippy and
compares all 60 rows. Group what the survivor reads:

~~~bash
p=openspec/changes/rebuild-protection-integration/phase-1-b
bash "$p/disposal.sh"
bash "$p/suspension.sh"
xz -dc "$p/capture/suspension.ndjson.xz" | python3 -c '
import collections, json, sys
groups = collections.defaultdict(list)
for row in map(json.loads, sys.stdin):
    groups[row["rate_hz"], row["candidate"]["visible"][:8]].append(row["trial"])
for key, trials in sorted(groups.items()):
    print(*key, *trials)'
~~~
