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
