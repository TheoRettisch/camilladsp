# Phase 1 · Retained history before final PCM authorization

20 December 2026 · [Assignment][task] · [Decision register][decisions] · [Replay](replay.sh) ·
[Decisions](traces.ndjson.xz) · [Host observations](host.ndjson) · [Inputs](inputs.sha256)

## Paste for central review

> DSP at `a5aa111`, `openspec/changes/rebuild-protection-integration/independent-withdrawal`.
> Both rates reproduced T's 60 rows. Of 42 current restores, 22 carried restrictions and four
> differed at the boundary. Keep 18 holds. The actual processing worker published before the
> scripted sink could authorize or retry. A healthy scan and private trip were indistinguishable
> until the first restriction store. Retire both at unresolved discovery. After reap, 13 of 64
> first seal attempts were busy. Keep inhibition until exclusion and intact coverage are proved.
>
> At 44.1 / 48 kHz, 1,792 buffered frames plus 256 published ahead gave 46,439,910 / 42,666,667 ns
> of normal updates. Only Watchdog T/full met the off condition. The 50 ms was spent once with
> unchanged estimates. A torn assessment remains unresolved. Separate accelerated assessment and
> normal retained power caught crossings on either history through OPEN. All eight unknown R calls
> remain quarantined on original evidence. With supplied exclusion and disposal, clean reconstruction
> required no invented count. Trips and vetoes still blocked observation. No R-to-T binding, real
> ALSA submission, physical timing, automatic release or gate credit.

## Scope and comparison

The DSP checkout and comparison pin were `a5aa1116914195cf0dd5eb4eceba0c1b5fc7dfec`. The working
[checkpoint section](../graph-validation.md#checkpoint-completeness-after-owner-suspension),
local [suspension sources and capture](../phase-1-b/suspension.sha256) and original
[disposal bundle](../phase-1-b/disposal.sha256) are inputs. Their bytes are unchanged. Replay
requires those local files. Watchdog was `a84f7c0af682d7eed085aa73913cdb612d932ea1` and Backend
`b2e871916aa795bc386c60292e1764b40226ae71`. The [working brief][brief], register, WP0 files,
shared controls, endpoints and archived traces are pinned by content. The original source
export has no executable guard at this point. Only the private copy installs the worker hook.

The original 60 suspension rows and 62 disposal rows reproduced byte for byte before the probe
changes. Rows 1–60 of the new ledger retain the historical scores and scope. At each rate
`interrupt/after-control` and `turnover/after-control@turnover` preserved protective data with
a different boundary. Comparing just heat, incident, reset and veto cannot settle that boundary.

| Original reader, both rates | Current | Stale accepted | Held |
|---|---:|---:|---:|
| Retirement checkpoint with fence report required | 2 | 0 | 58 |
| Trust retirement checkpoint without report | 20 | 24 | 16 |
| Latest intact record without word | 46 | 14 | 0 |
| Matching reservation and record | 42 | 0 | 18 |

Four of the last 18 had unchanged private protective data. Only the scorer knows that.
The new runs occupy rows 61–125 at 44,100 Hz and 126–190 at 48,000 Hz. R occupies rows 191–236.
Ordered events describe rendezvous order only. Logical b1/n1 times start at 1,000,000,000 ns.
Physical uncertainty and last effects are unknown unless explicitly supplied for a comparison.
Host elapsed times never advance a logical clock.

## What survives a stopped worker

The [patch](worker.patch) uses the disposal export's prepared managed standard ALSA graph, two
filter workers, startup barrier, faders, real channels and memory devices. Each 256-frame S32
input has four lanes. The mixer produces 24 lanes with a four-block delayed copy on lanes 4–5.
The two tweeters have the fixture's additional power detectors. No hardware period was negotiated.
The [guard](worker.rs#L169) owns one engine immediately after `pipeline.process_chunk`. The
parent retains a memfd across DSP loss. Injection stops one thread on a pipe. A separate observer
identifies the cut for scoring. The [reader](replay.py#L136) uses only retained bytes, the
expected binding and kernel facts. It reads stable copies at quiescent cuts. Live views remain
provisional. A kill is followed by wait, task disappearance and a successful write seal.

1. Reuse the first-heartbeat word and reserve before mutation. The fixture uses a 16-bit binding
   and 48-bit sequence. The first detector latch stores reason, lane and frame immediately,
   before finishing diagnosis or serializing anything. The reservation already prevents a new
   signal grant. A missing lane alongside the peak at frame 37 preserved Peak and Coverage,
   returned Discard and never reached conversion.
2. Refresh a preallocated snapshot for the fixed plan. Alternate two 64 KiB slots. Each carries
   the token, stream key, span, veto, candidate estimates, observation, exact load estimates and
   incident. Stamp even only after the body and checksum. Publish the watermark before finishing
   an eligible ticket. A matching record alone confers no authority. A seal alone says nothing
   about which assessment it covers.
3. The [memory sink](worker.rs#L375) checks the transferred candidate, runs v5 S24_3_LE
   conversion, rechecks coverage and binds one immutable buffer. Each scripted offer requires the
   current token, matching intact slot, binding, next frame and exact remaining bytes. The local
   fingerprint and checksum detect the injected substitutions. They supply no authentication.
   The worker cannot run ahead of this sink. Earlier accepted audio may remain buffered.
4. Preserve the prior slot through a torn replacement. On turnover the predecessor remains
   sealed. The successor reused numeric engine ID 1, started held, denied old playback and left
   its own reservation visible across a torn update. Independent recovery still needs original
   load compatibility, exposure and exclusion evidence. An older intact record cannot excuse
   damage to an already published record.

| Cut or attempted misuse | Evidence and consequence in the private run |
|---|---|
| Before reservation | Previous word, record and output remain current. |
| Reserved, scan after lane 11, private trip or assessment before publication | Prior record survives. New outcome unknown. No grant for the disputed span. |
| First primary store, then torn trip publication | Immediate restriction survives without a complete diagnosis. Keep the primary and hold. |
| Mid-slot without primary | Uncovered token, torn slot ignored. A stopped worker may resume. |
| Even publication, before and after conversion | Matching history precedes grant. Delivery remains unproved. |
| After authorization, in dispatch, after first return | Respectively zero attempted, 0–256 possible, 17 confirmed. Physical delivery remains unknown. |
| Retry | 17, zero, 239 debited once. Denied replay, changed bytes, wrong start, wrong binding and stale token. Unknown after 17 fenced all further offers. |
| Damage before grant or after 17 | Refused grant or suffix. Reader rejected the damaged publication even after death. |

**Smallest counterexample.** Stop a healthy scan and a private peak before its first store with
the same earlier audio. Their entire reader summaries match. Neither can be diagnosed as healthy.
In the scripted one-shot comparison the unresolved check at +10 ms retired both arms before
resumption. One healthy continuation per rate was lost. The adverse run then recorded Peak,
ShortPower and LongPower. The original +13 ms writer and +30 ms source ends did not move.
The parent injected retirement directly. This proves neither timely Watchdog discovery nor an
atomic device cutoff. At a later cut an already dispatched write remains a possible effect.

## Pre-arm and recovery

At the pin, ordinary observable hold advances the same power state as accelerated assessment.
The earlier replay checks that decay. The private fork checks both incoming states and every
update. A known held preview only advances the candidate. Uncertain exposure can charge retained
power without reducing it. Verified off time decays retained estimates once at normal constants.
An invalid preview proof cannot cool or qualify. Both preview branches and no-frame cooling
were interrupted mid-publication. The prior record survived each interruption.

* With 100 ms / 1 s constants and initial powers 0.008 / 0.002, twelve quiet held blocks, masked
  input and the full observation window left the retained values unchanged. At 48 kHz those
  twelve held blocks alone represent 160 ms of accelerated short decay. The first baseline
  earned zero, followed by 88,320 / 96,000 credited frames. The decisive ±1/64 OPEN used 40 ms
  candidate short, 100 ms retained short and 1 s long. The next block used normal constants.
  Independent exponential checks matched one opening update and one following block.
* A raw level 0.01 dB above the short limit vetoed OPEN without a power trip. With 5 / 10 ms
  constants, two 0.75 samples crossed only the accelerated short limit. One 0.5 sample with
  retained short 0.0095 crossed only the retained limit. Both tripped. A mixed incident and
  the raw veto survived fresh construction. A rejected candidate could not purchase decay.
* OPEN interrupted mid-slot retained the earlier heat. After publication and authorization
  the published value matched uninterrupted OPEN. Preserve both records and hold on ambiguous
  delivery. The ordinary established-playback shortcut below grants no OPEN recovery.
* A hot reset was denied. A supplied 100 ms off interval allowed a separate incident-bound
  reset. Reset preserved the cooled values and invalidated observation. The next held overload
  immediately retripped. No process gap or reset supplied cooling.

## T · Conditional thermal prerequisite

Use the [Watchdog export][intervals] directly. Its supplied feedback at +27.7 ms, 2 ms runoff and
250,000 ns start uncertainty put the common last possible drive at 1,029,950,000 ns. The credited
end already subtracts 50,000 ns. Unbounded runoff makes even the start unknown.

| Input | End in ns | Verified lower bound in ns | Result at both rates |
|---|---:|---:|---|
| T/short | 1,079,949,999 | 49,999,999 | Hold |
| T/full | 1,079,950,000 | 50,000,000 | Thermal prerequisite only |
| T/unknown | unknown | unknown | Hold |

The fixture assumes prior OPEN settled, unchanged ordered exposure and no further drive after
the supplied boundary. Seven normal blocks remain possible. The first contains 17 frames of
magnitude 0.25 followed by zeros. Its scripted returns were 17, zero and 239. Six quiet blocks
then rolled both slots repeatedly. Kill during or just after publication of an eighth quiet
block, before grant. A torn eighth contributes no updates under the tested exclusion ordering.
The closed-form bound follows from nonnegative charge. For a stopping estimate E and H seconds
of remaining normal updates, the saved value is at least E × exp(−H/τ) in exact arithmetic.

| Hz | Authorized / 41 ms ceiling in frames | Torn, 1,792 updates in ns | Published, 2,048 updates in ns |
|---:|---:|---:|---:|
| 44,100 | 1,792 / 1,808 | 40,634,921 | 46,439,910 |
| 48,000 | 1,792 / 1,968 | 37,333,334 | 42,666,667 |

Durations round up. The [independent calculation](replay.py#L769) visits the incoming state and
every prefix at 60 decimal digits. The peak after 17 frames would be understated by the terminal
value without compensation. For each enabled estimate the actual saved binary64 value exceeded
the worst prefix after 50 ms off by more than the comparison margin. Identical stimuli on both
loads gave identical bits. This is a numerical check for these trajectories only.

Separate supplied uncertainty brought the upper bound to 50 ms − 1 ns, equality and +1 ns.
Only the first two fit. Starting off credit a nanosecond early, later possible drive, a feedback
gap, request alone, reordered exposure, missing numerical proof and subnormal input all held.
The reader can satisfy the thermal condition with an uncovered eighth only under proved exclusion.
Its missing assessment stays unresolved. A fresh held engine consumed the 50 ms without reducing
any estimate. Duplicate and overlapping cooling failed. Only a **separate supplied** millisecond
decayed the values. A third process rejected reuse after inheriting that boundary. Crash-safe
custody during construction, general rounding bounds and physical off timing remain open.

## R · Disposal while inhibited

[Replay](replay.py#L970) recomputes each write_id from the exact Backend offer and joins all
seven fields, retaining the original variant, service history and separate disposal variant.
At each rate the original 16 rows gave six healthy controls, four blocked losses, two conditional
clean rebuilds and four quarantines. Keep both +25 ms acquisitions, +18 ms prior progress end,
unknown local results, opening failures and all original scores. No debit or skip is inferred
for any unknown call. Worst-case capture remains [256,512).

For each of the eight unknowns a separate branch supplies continuous inhibition, Controller
teardown at +12 ms, writer termination and reap, exclusion of further work, aliases and relaunch,
and PCM closure. The supplied last contribution ends at +17. Private disposal begins at +18,
external disposal at +19, verification at +21 and a separate construction approval at +22.
These are the earlier DSP example clocks. No physical or peer observations establish them.
An absent, overlapping or equal boundary, premature flush or missing independent approval failed.

The disposal probe uses its original supervisor-owned detector with the split policy. This is
a separate lifecycle experiment from the worker cuts. A premature flush left 239 late frames,
four queued blocks and 18,432 pending bytes. Stop joined capture, playback and processing.
The supervisor checked pool exit and retired the diagnostic rings, commands and callbacks.
Reconstruction discarded the four-block filter tail. All eight conditional branches preserved
speaker history, started at zero credit and passed the clean-window, silent OPEN and new marker
checks under supplied commands. Surviving controls reused the process. Owner losses used fresh
processes. Additional cooperative trip, death with trip and independent veto branches all
refused observation. Death supplied no DSP receipt. The original detached, stalled, stale-record,
partial and delayed-filter counterexamples remain in the 62-row replay.

**No R-to-T join.** Watchdog exports no retirement binding. R supplies no verified last drive
or physical disposal boundary for the same operation. Retain quarantine and require new Play.

## Host cost and limits

Linux x86-64 WSL2, Rust 1.97.1, optimized default binary64 build. After 32 warm-up blocks,
measure 1,024 varying blocks and one mixed trip per rate. A constant stimulus first triggered
the frozen-signal policy and remains a separate control. No allocator calls or frees were
observed around assessment and publication on the measured processing thread. The scratch
body is bounded by the slot. Normal final bodies were 5,807 bytes and mixed trips 7,593 / 7,592.
Serialization failure retires the stream. Worst-case layout capacity remains unqualified.

| Hz | Assessment median ns | Publication median / p99 / max ns | Single trip publication ns |
|---:|---:|---:|---:|
| 44,100 | 23,866 | 16,085 / 25,548 / 75,958 | 21,070 |
| 48,000 | 23,744 | 16,202 / 24,471 / 50,501 | 48,036 |

Publication includes refresh, serialization, checksum, slot stores and ticket completion.
Fingerprinting, pipeline work, conversion, deliberate pauses and the instrumented sink are
outside this measurement. No sampled publication exceeded 1 ms. The host gives no worst-case
deadline guarantee. The original immediate-seal assumption failed. After reap, 6/32 and 7/32
first attempts were busy. Retrying under hold took up to 71,566,285 / 87,654,173 ns from the
first attempt, including driver scheduling. The one-second harness timeout grants no grace.
Conditional private retirement took 1.65–2.85 / 1.60–2.98 ms in the four ordinary branches per rate.
None of these elapsed intervals can pay for thermal compensation.

**First unsupported step.** The actual standard ALSA queue, write and recovery paths lack this
end-to-end association. The smallest upstream-sensitive work is to retain and join processing,
install the owner after final gain, carry its immutable decision with the block and enforce it
through standard ALSA conversion, each submission, retry and retirement. Retain the prepared
plan and verify the end of every worker. The experiment serializes one block and uses private
memory devices. It cannot prove racing publication, arbitrary corruption, independent device
exclusion, a live veto deadline, actual occupancy, calibration or amplifier runoff.

Keep fallback B inhibition for any failed ordering or bound. On a stalled worker or failed
teardown require independently verified exclusion, fresh process and external disposal.
The remaining owner decision is whether the serialized handoff can meet continuity and custody
requirements or needs a bounded queue with per-span evidence. If normal off proof is impractical,
the two-group maxima alternative needs its own evaluation. No protocol adoption. Keep WP1,
DSP 2.6, Backend 4B/4C, iteration 5, B-P1b, deployment and physical qualification blocked.

## Replay

From the DSP root with the pinned sibling files, cached Cargo dependencies, Python, GNU patch
and xz, run the following. Build products and regenerated rows stay in the printed temporary
directory. The script compares deterministic rows byte for byte. Host observations vary.

~~~bash
h=openspec/changes/rebuild-protection-integration/independent-withdrawal
bash "$h/replay.sh"
xz -dc "$h/traces.ndjson.xz" | sha256sum
~~~

Decompressed SHA-256 digests are listed below. [SHA256SUMS](SHA256SUMS) covers stored files.

| Data | SHA-256 |
|---|---|
| Suspension | `79c9b2b39e5601db3164be8187392bee51c192ca39e75c60ddeb1600b3f83d0c` |
| Disposal | `cd3c460f9987cf6a0c346fc6ab6d69a3a8a5c496816bcd2c27595538c1ec9e50` |
| Backend events | `92378a8e0b39c60881eb8352f9e7177473d5f974b5b1333ba5db8a007ca4c1f8` |
| Watchdog | `1e28e59dd91d775f02b23795a2bcbfec84884e893b26869f969bcd6f6f3cd1be` |
| Decision rows | `55d6cd8002e12cedc5e7dc2e75ce4c2d40ea495b3347286963ff279c1ca31d8c` |

[task]: ../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/independent-withdrawal/dsp.md
[brief]: ../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/independent-withdrawal/README.md
[decisions]: ../../../../../CamillaWatchdog/openspec/changes/native-integration-decisions.md#thermal-recovery-after-interrupted-publication
[intervals]: ../../../../../CamillaWatchdog/evidence/wd-independent-withdrawal-2026-12-20/README.md#L111-L119
