# Carmilla managed playback

## Current handoff · 19 December 2026

The [owner decision](../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#no-unassessed-dsp-output)
and [handover](../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/dsp-managed-admission.md)
supersede earlier runtime compatibility instructions. Every executable graph requires the managed
final guard and standard ALSA. Every run starts held. Only Watchdog commands protection. Keep
the device-free detector and upstream comparisons. Reject threaded playback and leave its source
untouched.

Read the [managed admission results](graph-validation.md#managed-admission) separately from the
[historical preview](graph-validation.md#design-and-observations). [Task 4.1](tasks.md#4-require-managed-protection-for-every-playback-graph)
remains open for real callers. [AGENTS.md](../../../AGENTS.md#carmilla-protection), the
[Rust guide](../../../RUST-GUIDE.md#carmilla-protection) and
[V3.3](../../../../CamillaWatchdog/openspec/changes/CamillaWatchdog-native-output-arbiter-plan-v3.3.md#L434)
require managed operation even after Stop. Only Watchdog commands HOLD, OBSERVE, OPEN and RESET.
RESET stays held. Keep activation blocked until §§4–6 enforce the complete path together.

On suspected bypass follow the [Backend boundary](design.md#backend-input-on-suspected-dsp-bypass).
The conditional completion of one earlier Loopback write grants no DSP output authority.
[Migration](migration.md), companion agreement and qualification remain open. DSP 2.6 and
Watchdog WP1 remain blocked.

## Power history v3

`Plan::compile` selects `SeparatePower` for current graphs. Short and long power report v3,
tweeter LF retains v2 and the other detector versions are unchanged. This supersedes the
[original selection](design.md#3-preserve-the-detector-algorithms-at-the-effective-geometry)
for power. Keep `Historical` and `Corrected` for the [v1 and v2 replays](standalone.md#detector-comparison).

Hold through the baseline and full observation window. The opening candidate still uses
pre-release checks, including short τ/2.5 and the strict raw veto. Only a successful OPEN
starts NORMAL on the next candidate. Both speaker estimates use normal time constants.
Observable HOLD advances detection without changing exposure. Uncertain drive can only add
heat. A rejected opening keeps at least the incoming exposure. Apply verified off time once,
without qualification credit.

Keep both histories across continuous edits. After interruption, exact reset or inhibited
replacement, seed the next candidate from retained speaker power and requalify under HOLD.
Reconcile plan and history revisions under inhibition. A v1 or v2 power record cannot establish
v3 exposure. Reject the edit or keep the retired run inhibited. See the
[v3 results](../fix-pre-release-power-history-v3/verification.md) separately from the
[original rate-switch results](standalone.md#recovery-reconciliation).

## Historical standalone assignment

The [recovery follow-up](/home/ozie/carmilla/CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/dsp-recovery-reconciliation.md)
supersedes the original assignment below for recovery and detector selection. See
[section 3](tasks.md#3-rebuild-the-standalone-signal-engine) and the [return](standalone.md#recovery-reconciliation).
Keep section 2 and sections 4 onward open.

## Original assignment

16 December 2026 · Independent implementation · WSL, device-free

Act as the CamillaDSP owner in the new WSL Codex project `/home/ozie/carmilla/camilladsp-protected` on branch `camilladsp-protected`. Finish **section 1** and implement **section 3** of the local `rebuild-protection-integration` change. Deliver a runnable signal engine and reproducible detector comparison. Work independently of Watchdog WP1, Backend and the unresolved production agreement in DSP task 2.6.

## Establish the baseline

1. Read AGENTS.md, the contributing guidance and `openspec/changes/rebuild-protection-integration/START-HERE.md` including the setup record. Read the local proposal, design, tasks and `specs/protection-signal-engine/spec.md` in that directory. Consult `/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md` for the shared decisions. All edits belong in the new worktree.
2. Verify the branch, status, transferred inputs and ancestry from upstream commit `49ffe5be49fa49e1506fc081abeb7537e7a8169d`, tree `828a5b8023d36707a10beb0ecd5977235150bbff`. Preserve setup files even if untracked. Do not create another worktree, repeat the transfer or switch branches. If setup is incomplete, report the specific missing prerequisite before editing affected files.
3. Before changing Rust code, record the unmodified v5 toolchain, versions, ordinary standard and threaded ALSA builds, device-free workspace and schema checks, precision coverage, pre-existing failures and unavailable device checks. Complete the upstream reuse assessment in task 1.3. Keep the detector, integration, package and signed-image references separate.
4. Record both upstream builds as baseline comparisons. Leave both backend implementations
   untouched during this standalone assignment.

## Protect against a detector regression

The design names `8142520` for historical parity and `3e53129` for integration. The later fork commit `94de654` changes the power and tweeter LF algorithms. Read the copied `references/PROTECTION_DETECTORS.md` and inspect the diff, algorithm versions and independent regressions from the shared Git history before porting these policies.

- Replay identical final samples, geometry, initial history, observation context and forwarding decisions. Preserve the historical comparison and explicitly score the newer sample-wise power maxima, terminal heat and averaged LF exposure. Include a short pulse moved within a block and sustained LF with fluctuating window energy.
- Identify the first differing decision and explain which version each result matches. Preserve the newer regression cases. Do not silently drop a fix, blend algorithms, change thresholds or claim parity across different versions. If the required version is unresolved, isolate that choice, return the differing trace for owner review and complete independent work. Leave disputed parity open.

## Implement and verify tasks 3.1–3.7

- Prepare a validated, bounded detector plan from actual rate, block length, lanes and destinations. Allocate before processing. Reject unsupported geometry or invalid coverage explicitly. Check all lanes and preserve deterministic attribution when destinations share a lane.
- Implement peak and numerical checks, sustained RMS, short and long power, crest/tone, frozen signal, signed DC, tweeter LF and excursion. Preserve numerical precision, pre-release vetoes, settling, decisive frames, candidate history and the separate history of actual forwarded samples.
- Preserve the fault latch, compatible thermal memory, reset semantics, observation generations, zero-credit baseline and loss of continuity. Exercise held zeros, mute, ramp, transient veto and interrupted history. Detector readiness supplies evidence only. Keep the engine independent of device selection, deployment rates, services, control transport and amplifier release.
- Reuse existing test modules and reference fixtures for a common in-memory replay. Verify 44.1 and 48 kHz at 256 frames, representative other geometries and the design's 192 kHz, 32-frame, 200 Hz LF step. Establish veto before readiness or explicit rejection. Verify unchanged healthy samples, first crossing and attribution with independent expected results. Keep full-graph arithmetic differences separate.
- Run the applicable v5 validation sequence, including the alternate sample precision and strict validation of the transferred OpenSpec change. Record what passed, failed or was unavailable. Mark only demonstrated tasks complete. Report changes to existing upstream files separately from new protection modules.

## Return to central and stop

Return the worktree and branch, exact revisions, changed paths, reproducible commands, task status and a compact parity table by detector and geometry. Include expected and actual decisive frame, attribution, material numerical differences, unresolved versions and the smallest remaining counterexample. Identify the next integration dependency.

Stop after the clean baseline and standalone engine. Leave sections 2 and 4 onward open. No runtime graph hooks, managed commands, protocol implementation, PCM integration, new companion proposals, sibling edits, N100 access, hardware, deployment or qualification. Do not stage or commit. Return the report in this session for central review.

## Setup record

16 December 2026 · Task 1.1 · Branch `camilladsp-protected` in
`/home/ozie/carmilla/camilladsp-protected`.

- The owner selected the upstream `v5.0.0-beta.3` tag. Verified with `git ls-remote` against
  `https://github.com/HEnquist/camilladsp.git`. HEAD and tree are the pair in baseline step 2.
  Beta 3 descends from beta 2 (`1ea8b9c`, 79 commits) and the original planning pin
  `883a615e1e93269acb7f9ae3b2700c0433fd35f9` (11 commits, original tree
  `41cb5060e16db435ef13d5a6d65c31f032760a9d`). Review end-of-stream drain and cancellation
  in task 1.3. Earlier playback measurements remain scoped to their original build.
- The clean source `/home/ozie/carmilla/camilladsp-protection-status-p2` at `94de654` matches
  the reviewed revision, one local commit ahead of origin. No later edits. The old branch
  and detached D03/D05 checkout at `883a615` remain intact. Keep the shared Git history.
- Copied `openspec/config.yaml`, both `.gitkeep` files and the entire change including
  `.openspec.yaml`, proposal, design, tasks and all three deltas. Updated the pin, WSL links,
  version comparisons and [standard ALSA decision](/home/ozie/carmilla/CamillaWatchdog/openspec/changes/native-integration-decisions.md#playback-continuity-under-load)
  in the copies. Task 5.3 owns rejection before activation. Retain the threaded baseline.
- This assignment came from the untracked CamillaWatchdog file
  `openspec/deferred/native-protection-integration-planning/phase-1/dsp-standalone-engine.md`.
  The project path, base and tree changed above. The central decisions include local edits at Watchdog
  HEAD `8cb04d1f6ad9cd2c166b7cd452ac26de67e11d89`. Read the current WSL file in step 1.

### Comparison revisions

| Role | Shared Git commit |
| --- | --- |
| Historical parity | `81425208e5cd569535fd8bfb18e988b83e44a67b` |
| Integration | `3e53129d1a16e15fb2e3a2743070f10a8d230001` |
| Reviewed source and version 2 power and LF | `94de654a8f50f1d1754f036f83450421b8317ff4` |
| Buildroot package comparison | `591af6d6546d4ec18bd4c331f66bfc4f0631bde5` |
| Signed H4/M2 image comparison | `090855e0617037436dc45434373e141cde662886` |

Run from the new root. The power and numerical tests live beside their implementations.

```bash
git show 8142520:src/protection.rs
git show 8142520:src/protection/policy.rs
git show 8142520:src/protection/lifted.rs
git show 8142520:src/protection/excursion_tests.rs
git show 94de654:src/protection/tweeter_lf_tests.rs
git show 94de654:src/protection/policy.rs
git diff 8142520 94de654 -- src/protection.rs src/protection/{plan,policy,tweeter_lf,tweeter_lf_tests}.rs
```

### Input SHA-256

Both detector revisions use exactly these four fixtures. Keep the v4 YAML as replay data until
adapted. The [detector notes](references/PROTECTION_DETECTORS.md) describe the later revision.
The first five hashes record the original byte-identical transfers from `94de654`.
The detector notes now distinguish archived and v5 reset behavior. The last two hashes identify
Watchdog inputs before adaptation.

```text
facf285c1d1f91ee34b817ed5b53091def63d853ba67b6ec575495e47d341cff  testdata/protection-parity.yml
3e3deb1b9a624706d4ea4b0e19814b332130655d95218a654d8dc0a1cc298fda  testdata/protection-split.yml
ada76eb9866841cff3aa02a3197fb43873330ba3421e1de5961743021d97d4b2  testdata/excursion-model.json
32dad2cf138c710bc072da09bb4c47d1539c28bca79049de7ad459fdaba0e301  testdata/excursion-sub-b.json
d7f821f0672d0be1caa7e3ae6b9e661df49ccbecd632063fc5379baccf879f2c  openspec/changes/rebuild-protection-integration/references/PROTECTION_DETECTORS.md
558869c0bb828cf322ee9fddd56b62f49e0eeddf668c29eb8dece74981b0e131  dsp-standalone-engine.md
5f6618dd97a0b531cc599a67527291502e56d189f49b15cb574672b59675134c  native-integration-decisions.md
```

### Verification and remaining work

Setup checks passed for the 16 untracked files, unchanged upstream index and working tree,
fixture hashes, historical source and test retrieval, links and
`openspec validate rebuild-protection-integration --strict` with OpenSpec 2.2.0.
The [design](design.md#context) matches the Buildroot recipe and signed-image records.
Task 1.1 remains partially open for retained image verification. The checked local bundles
have different identities from H4/M2. Leave that check with the image owner if
the retained files are unavailable. No target access is needed for standalone work.
See the [original results](standalone.md#detector-comparison) and the
[recovery follow-up](standalone.md#recovery-reconciliation) for completed work.
The corrected power and LF algorithms are selected. Production agreement 2.6 remains open.
