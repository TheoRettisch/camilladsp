# Phase 1 U · Protective unmute at the final guard

21 December 2026 · [Assignment](../../../../../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/implementation/U.md)
· [PCM evidence](results.ndjson)
· [CarControl return](../../../../../CarControl/tools/phase1_u/README.md)
· [Shared U/V cases](../../../../../CarControl/tools/phase1_u/cases.ndjson)

**The pinned peer can forward a reversal under the old OPEN.** A clear after four admitted
fade blocks makes the next gain rise. Remute after rendering but before the
[late read](../../../../src/protection/peer.rs#L324-L357). The old guard sees Muted, keeps the
gate open and accepts the whole reversal in two writes. The first 17 already include changed
PCM. This is a reproducible digital escape on a scripted sink. No physical output was tested.

**Option B is feasible for the exercised, validly committed order with local invalidation.**
The exported candidate withholds the entire affected block and the following block before
delayed HOLD arrives. Where loss before submission is indistinguishable from loss after it,
keep both histories inhibited and require strict prevention. Containment cannot make an
invalid submission valid. No integrated release proof follows.

## Decisive ranges

Zero-based frames, exclusive ends. The prior 256 frames remain outstanding. The fader uses
the same initial dB value at offset zero in both trajectories. Score the whole opening block
from its start, separately from the first observed difference against a continuing fade.

| Event | 44,100 Hz | 48,000 Hz |
|---|---:|---:|
| Last accepted fade before reversal | [90,112, 90,368) | [97,792, 98,048) |
| First reversal block starts | 90,368 | 98,048 |
| Main ramp, dB | −5.79710 → −5.71309 | −5.33333 → −5.26222 |
| First different final binary64 word by frame | 90,368 | 98,049 |
| First different S24_3_LE frame | 90,369 | 98,049 |
| Baseline accepted / different packed frames | 256 / 255 | 256 / 255 |
| Candidate accepted from that block | 0 | 0 |
| First opening frame behind HOLD in the bound executor run | 35,840 | 38,912 |
| Fresh clear starts after verified remute | 54,016 | 58,624 |
| Fresh credited frames after 256-frame baseline | 88,320 | 96,000 |
| Fresh digital OPEN / next NORMAL | 160,768 / 161,024 | 174,592 / 174,848 |

The two experiments use separate origins. The reversal comparison uses O's +3 dB request
limited to 0 dB, unity aux, useful markers from the first block, one OPEN and a native fade
starting two blocks later. The bound CarControl worker starts behind HOLD with a verified
−35/−6 pair, then muted. It reads O's continuous marker segment from OPEN +240 blocks for
the clear. The first opening candidate already contains nonzero samples. The sink verifies
zero conversion and receives no offer. The handler uses ordinary SetMute. A fresh automatic
clear after a lost reply requires reasserted mute, current intent, levels, session and fresh
permission. A setter response cannot issue OBSERVE or OPEN. Only scripted W issues them.
The full fresh window and decisive candidate stay PRE_RELEASE. The next candidate is NORMAL.
Inhibition is supplied throughout, including while the memory sink accepts useful audio.

## What changes in the private export

[guard.patch](guard.patch) applies after [O's unchanged instrumentation](../phase-1-o/peer.patch).
Only the mute storage in `ProcessingParameters` and the private final guard change. The
existing public setters, toggle return convention, fader math, chunk gain, filters, mixers,
detector, converter and standard ALSA design remain in place. No recovery policy in the DSP.

* Pack the bit and transition history into one atomic word per fader. Odd means muted.
  Repeated absolute writes do not advance it. The upper bits count transitions to clear.
  Exhaustion is terminal, held and muted. Only the control writers perform atomic updates.
  The audio side reads the word without locks or allocation.
* This stepped peer sends exactly one chunk and joins its result. Loads around that rendezvous
  bracket the fader's own load of the same atomic. They need no publication of unrelated data.
  If they differ, classify visibility as Unknown, keep the exact applied gain, close the gate
  and still assess the entire candidate. An advanced clear count also closes the gate when
  both loads agree. This catches clear then remute between blocks, including the case of no
  applied ramp. Recheck the word at coverage checks, including each retry.
* This deliberately sacrifices availability on uncertainty. A concurrent ordinary mute
  inside the bracket can close the gate early. A changed word before retry can take the
  existing integrity failure path. Do not equate that restriction with a detector trip.
  The uncontested admitted fade retains ordinary timing and bytes. A queued or autonomous
  pipeline needs the exact fader observation attached at rendering or equivalent enforced
  serialization. A bracket around dequeue alone would be unsound.

[probe.rs](probe.rs) extends O's ignored libtest caller. [commands.rs](commands.rs) enters
the actual WebSocket handlers without a listener. SetMute, ToggleMute, SetFaderMute(0) and
ToggleFaderMute(0) use the same storage. A private hook places the final remute exactly
between candidate construction and classification. This exercises an allowed interleaving
deterministically. It does not establish client access policy or general concurrent safety.
The driver also suppresses processing-thread priority requests in these exports.

| Order | Independent expectation and observed comparison |
|---|---|
| `ordered` | Both versions close before reversal. No affected offer. |
| `remute` | Old peer calls the rising block Muted and accepts it. Candidate records Unknown, zero credit and verified silence. |
| `pending` | Set mute and toggle clear after W queues OPEN. No gain change is necessary. The old attempt opens at 88,832 / 96,512. Candidate rejects it and stays held. |
| `hidden` | Clear and remute before rendering. The old bytes match the continuing fade. Candidate still invalidates admission on the interruption. |
| `suffix` | Clear after a short return from an earlier fade. The old peer accepts the remaining 239. Candidate retains only the original 17 ending at 90,129 / 97,809 and fences the retry. This earlier material is separate from the reversal. |
| `missing` | Remove lane 23 and inject 0.99 on lane 0 at offset 37 during the race. Both discard, retain Peak and Coverage, refuse conversion and keep the latch through HOLD. The following input advances while assessment reserves the old position. |
| Retirement | A zero-input block still has filter tail after markers. Under supplied exclusion, join the old pipeline with 239 partial frames and four queued blocks discarded. A separate clean worker has 4,608 zero frames. No faulted worker is replaced for recovery credit. |

The ordinary oracle runs twice from beta 3, once continuing mute and once reversing. The
protected comparison checks every lane and gain from OPEN through the reversal against
that independent process. O's sink independently checks Q31 packing and the exact immutable
suffix. The driver also compares the decisive accepted prefix to ordinary PCM. An all-silent
comparison fails. Each `cut` records input position, assessment, actual gain bits, pre/post
gate, attempt, fault and coverage. Span times are frame-derived ns. The decision attempt
can precede a context change in the published span. Gain tags 1 and 2 denote a constant
binary64 gain and binary32 ramp endpoints in dB. `prior` and `offers` give triples of requested
start, exclusive end and accepted end. Equal start and accepted end in the suffix case mark
a refused retry before the sink. Backlog is conservative potential exposure. Consumption
is scripted, never derived from authorization or the gate.

## Offline replay

From the DSP root on x86-64 Linux, use the local O extraction and Git history, adjacent
CarControl and CarmillaIPC, Python 3.14.4 with PyYAML 6.0.3, GNU tar and patch, Rust/Cargo
1.97.1 and cached crates. Use the same FFT dispatch for exact retained fingerprints.

```bash
python3 -IB openspec/changes/rebuild-protection-integration/phase-1-u/replay.py
```

[The driver](replay.py) rejects unexpected original and transformed sources and compares
both result files byte for byte. It builds only in fresh temporary exports and discards
raw candidates, PCM, metrics and build outputs. One-byte source mutations failed the checks
in each of the original, observed and candidate exports. No live service or device is needed.

| Input | Identity |
|---|---|
| DSP including O | `defbb83528747e7f1952cd09d503fff314c547f6` |
| Ordinary reference | `49ffe5be49fa49e1506fc081abeb7537e7a8169d` |
| R and IPC | `da22fa7fdcd94dd8a3031091b6e111bd2f254dd1` and `2268d29c877cdde8eb495b05993c0756568b6977` |
| O inventory with graph, FIR, installed, marker, lock and source hashes | [results.ndjson](../phase-1-o/results.ndjson) SHA-256 `72c8d79fe00f25d238f377cc638691a15500a0630dc3bb863620befb6b07ef4c` |
| Working decision register | `ea7efb288ce838254302ee42bb7b395ca1ee18ee4f32723a35dffcccd4548c6a` |
| WP0 replays | `e362a7b47b5a5b51b1d4b9b37aad5c01f657743f096412feedadb67c6915cadc` |
| UVWX agreement | `0f0c39b49c1d93e1d401fb7e601aa257f8c3eec23e55037ef4e9a440dae7aee6` |
| U assignment | `2c0c171718cf874420116751d6e79f85172b7a1c9940880cf433bd3054569ba2` |

The [central review](../../../../../CamillaWatchdog/evidence/phase-1-opqr-2026-12-21/README.md)
was read at SHA-256 `b6aea77a8063a0bbfe4cc18a6d517555848e2fd1b8f9b4b2ff57b51701366e74`.
The original P inventory passed in a private export at
`a8eeb36db94e71dafa66326221658464f527267e` with its decision register and three WP0 inputs
from `75eb367711d64c697cf6149bb7100aab7bed7199`. Q and the independent V reader are not
runtime inputs. O's two ordinary ALSA DeviceIter deprecation warnings remain. The first
combined replay rejected an unbalanced executor patch hunk before building the peer. The
corrected patch reproduces the intended exported daemon hash without fuzz.

## Verification and boundaries

The clean replay reproduced 28 DSP rows and 42 executor rows, respectively SHA-256
`228558020138ab3a424bbfd6639f187733731570c3c437f7b590655c56c682e4` and
`04c2a20c94e4cffecd718b382d382b51d67710ac73f2e7df7dc3b3d0b54e67b5`.
The original [O comparison](../phase-1-o/README.md#comparison) also passed unchanged with
the candidate. For that control use O's export recipe with `guard.patch` immediately after
`peer.patch`, the priority suppression from `instrument` in the driver and O's original
workload alone. Reuse O's `generate`, `retained` and `score`. Both healthy records, including
the accepted hashes for 138,496 and 140,032 frames, and all ten adverse controls per rate
matched. This comparison protects ordinary processing. U adds the previously absent races.

Separate private candidate workspace with O's lock, O's peer patch and workload and U's
guard patch, without test hooks. Formatting, all-target all-feature Clippy, workspace tests,
Linux check, warnings-as-errors Clippy, PipeWire, debug with secure WebSocket, f32 tests
and Clippy, two threaded rejection checks and both WebSocket documentation checks passed.
Default, PipeWire and debug each passed 364 engine and 48 schema checks. f32 passed 361 and
48. All runs excluded `graph_installation_rechecks_transport_and_the_retired_prefix` where
present because it opens the ALSA null PCM. The actual U peer uses binary64 and builds with
warnings denied. Strict change validation passed. CarControl gate details and interruptions
are in its [return](../../../../../CarControl/tools/phase1_u/README.md#host-verification).

**Smallest remaining proof.** Establish the original submission order through a real
bound transport. Then prove continuous coverage from each fader decision through every
queued block and final PCM commitment, including a stop between validation and submission.
The stepped peer cannot prove that last interval, simultaneous writers, autonomous
deadlines, actual ring consumption, survival of independent custody, physical inhibition,
cooling or exclusion of live old inputs. The graphs have no linked ALSA mute control.
The writer-side atomic update loop has no real-time bound for a different configuration.

Keep strict prevention wherever order, authority or containment is uncertain. No scheduling,
hardware or timing qualification. The J/K pilot, limits and prior failures are unchanged.
WP1, WD-0D, DSP 2.6, Backend 4B/4C, iteration 5, physical B-P0 and B-P1b stay blocked.
