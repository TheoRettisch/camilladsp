# Phase 1 · Device-free D peer

20 December 2026 · [Assignment][task] · [Agreement][contract] · [Worker][worker] ·
[Observations](observations.ndjson) · [Working inputs](peer.sha256) · [Earlier run](README.md)

## Paste for central review

> D at `e4c83fc` plus the working sources in `peer.sha256`. From the protected DSP root run
> `bash openspec/changes/rebuild-protection-integration/independent-withdrawal/build-peer.sh`.
> Launch `./target/d-peer --exact protection::peer::endpoint --ignored` with the inherited
> `CARMILLA_TEST_FD`. At both rates the held worker exposed busy before scanning and retained
> the frame 293 trip across a lost wake. The local observer cut an unfinished scan and a hidden
> trip alike at discovery. Supplied W commands separately enabled checked 24-lane S24 output
> to memory, including 17, zero and 239. No readiness-only opening.
>
> All eight disputed writes remain unknown. Under supplied inhibition, exclusion and off bounds,
> all eight joined forks reconstructed held with zero credit, preserved heat and a clean marker
> after fresh qualification and OPEN. A 49,999,999 ns or unknown interval failed. Exactly 50 ms
> covered 46,439,910 / 42,666,667 ns of uncertain updates without cooling. Unfinished assessment,
> missing reap, late effects, incidents and vetoes still blocked their respective next actions.
> Replace the private peers at integration. No physical off, real PCM, timing or gate credit.

## Reproduce from working sources

Linux x86-64 WSL2, Rust and Cargo 1.97.1, Python 3.14.4, standard ALSA development libraries,
the existing lockfiles and cached dependencies. The build uses a separate Cargo target directory,
the pinned IPC library and the libtest target only. The launcher checks the supplied UTF-8 scope
tags. No archived patch, installed command, listener or device is needed.

```bash
cd /home/ozie/carmilla/camilladsp-protected
h=openspec/changes/rebuild-protection-integration/independent-withdrawal
sha256sum --quiet -c "$h/peer.sha256" &&
bash "$h/build-peer.sh" &&
python3 -B "$h/verify-peer.py" >target/observations.ndjson &&
cmp "$h/observations.ndjson" target/observations.ndjson
```

The two expected “non-contiguous range” closures exercise stale requests. The launcher writes
host identities and injections separately to `target/d-peer-driver.ndjson`. The absolute executable
path is in `target/d-peer.path`. This build's executable SHA-256 was
`10b6aaa8300b0f3614c05e7730d6b6948306f89ae5f5c949259dab104f3004ad`.
The common command accepts v1 init, two W notify edges, ready,
process and resume steps, service and finish on an inherited Unix seqpacket socket. Init returns
the read-only DASSESS1 and DTRIP001 descriptors in that order. Start a fresh process per binding.
Set `CARMILLA_TEST_DROP_RESUME_WAKE=1` on a lost-wake launch only. The separate `exercise` test
adds supplied W commands, read-only history custody, scripted returns and interruption controls.
The common endpoint remains held and exports only the two agreed pages.

| Checkout | HEAD at comparison |
|---|---|
| camilladsp-protected | `e4c83fc8e481c410864fef51ab0a615a1a213727` |
| CamillaWatchdog | `005202537ce250e77fc4c2cbf40a0e8394cafdc5` |
| CarmillaBackend | `b2e871916aa795bc386c60292e1764b40226ae71` |
| CarmillaIPC | `2268d29c877cdde8eb495b05993c0756568b6977` |

The manifest includes the working central decisions and agreement, ignored DSP lockfile,
[checkpoint](../graph-validation.md), uncommitted suspension inputs, historical detections and
the original writer evidence. Keep the prior verdicts separate. No central or task file changed.

## What ran

* Existing managed preparation and negotiation checks bind a fixed synthetic graph at 44,100 or
  48,000 Hz. Direct hardware, period 128 and buffer 1,024 are supplied. The v5 startup barrier,
  RT channels, Main fader, 4-to-24 mixer and two-worker FIR run between memory endpoints. The
  protected worker alone takes the final chunk and owns the last guard, history and sink.
  Main gain travels with the actual chunk across mixer replacement. The prepared impulse returns
  a quarter-scale pulse on lanes 4 and 5 exactly four blocks later. No ALSA source changed.
* The upstream-sensitive edits are device factories in EnginePipeline, the private processing
  join and initial FIR cache, gain provenance and moving the prepared plan into the guard.
  The detector shares the policy scan. Test-only hooks separate normal exposure from accelerated
  assessment, publish the first restriction before detailed diagnosis and retain the complete
  incident, recurrence counts, RESET outcomes and original cut. Missing lanes, non-finite and
  numerical failures, raw +0.01 dB vetoes and either power trajectory prevented conversion.
* The observer reads the actual descriptors at controlled stops. On ticket 2, DASSESS1 matches
  the vector payload with live stamp 6 after reserve and completion of ticket 1. The independent
  example has stamp 4. DTRIP001 matched all 80 bytes. A healthy overlap supplied no new witness.
  With separate simulated DSP progress at +8 ms, discovery at +18 retired even the healthy
  unfinished scan. That interruption was unnecessary in hindsight. A completed healthy scan
  survived discovery and still expired at +21. No electrical inference follows.
* Before signal the external holder returns the same eight history objects. Two alternating
  slots each hold up to 16,192 bytes with a 32-change bound. A busy ticket has no completion.
  Each offer checks the exact published span, independent restriction, original ends, retained
  bytes and immutable suffix. The sink compares every input bit and every converted byte against
  a separate signed Q31 to packed S24 calculation. Stale history, substituted lanes or bytes,
  padding, replay, changed gain, expiry and unknown acceptance all prevented further submission.
  Authorizations are serialized. A dispatched call interrupted before return stays unknown.
* The [scorer](verify-peer.py) recomputes each write ID and sample digest, checks the original
  eight-field key and preserves the source and writer attempts. All 54 R forks use the disputed
  samples as possible input only. Private disposal at +19 to +19.2 ms followed a supplied latest
  influence of +17. It discarded 239 partial frames and four queued blocks, joined processing
  and both endpoints, checked task exit and discarded the old filters. Six killed predecessors
  supplied no D receipt. The surviving pages exposed a busy replacement even when the previous
  slot was intact. A separate cut during successor publication preserved both boundaries.
* For established playback, 1,792 authorized frames fit the 1,808 / 1,968 frame ceilings.
  One more published block ahead of authorization makes 2,048 normal updates. The independent
  decimal calculation bounds every stopping prefix by the peak after 17 samples, then checks
  both saved estimates against that peak after verified off. Added uncertainty at 50 ms passes,
  one ns more fails. Only the supplied continuous interval from +22 through +72 can pay the
  full 50 ms once. Overlap and duplicate cooling failed. The arithmetic proof is specific to
  the ordered pulse and silence fixture.
* The 438 observations cover 146 runs. R and T share the run, exact write and pipeline-2
  history. T reports the compensated predecessor and the successor sequence separately.
  Construction at +1012 requires separate supplied approval. Manager loss and D death used a
  fresh process. Python loss assumes supervised W replacement. A clean successor was tested
  through silent OPEN and the new marker. A retained incident or veto denied observation.
  No fork grants music, settles the disputed debit or authorizes automatic restart.

## Limits and checks

The launcher supplies custody, boot and time namespace, role and lifetime registration. Retained
descriptors survive the exercised kills. The checksum detects damage only. Continuous custody,
authentication, capacity for arbitrary installations and crash-safe registration across owners
remain open. The clock is logical, including batched qualification and a scripted consumption
boundary. External exclusion, aliases, independent progress, W off evidence, external disposal,
restart charges, Controller approval and GPIO conditions are supplied or outside D. The first
unsupported output action is a real PCM submission. Live edits, physical inhibition, concurrent
in-flight effects, general numerical bounds and timing need independent qualification. Join W
with the held D pages before the combined replay, then evaluate timing on the bare-metal N100.
DSP 2.6 and all deployment gates remain open.

Earlier attempts failed on a stale ramp field name, an unreached conversion cut at OPEN expiry,
a scorer expecting restricted state after death despite a prior safe held completion, and a
half-sized expected FIR pulse. The fixture now uses the v5 millisecond field, exercises equality
separately, reads the surviving state and checks the signed quarter-scale output. The original
[checkpoint](../phase-1-b/README.md) and [withdrawal evidence](README.md) remain unchanged.

Workspace format, all-target all-feature Clippy, tests, Linux feature checks, f32 tests and
Clippy, threaded admission checks, strict Clippy and WebSocket docs passed. Separate packaging
initially selected an older same-version schema. A fresh target hit Cargo 1.97.1's “no hash
listed” error in the temporary registry, also with a locked retry. The unpacked crates checked
together with the matching local schema. Package verification remains open.

[task]: ../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/implementation/C.md
[contract]: ../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/implementation/interfaces.md
[worker]: ../../../../src/protection/peer.rs
