# D3INC001 · offline DSP comparison bytes for assignment 8

Use the [old field order](../../../../../CamillaWatchdog/evidence/phase-1-protocol-3/layout.md#L9-L41)
with the changes below. This is a separate provisional incident subset. The D03 rules on unsigned
magnitude, signed DC, exact consent and inhibition stand independently of the encoding. W alone
commands the session. Assume verified binding, asserted hold, protective mute, settled effects
and uninterrupted custody only in isolated positive RESET fixtures. No socket, hardware policy,
WebSocket fallback, grant, proof or right to arm.

## Reading and driving

[packets.ndjson.gz](packets.ndjson.gz) contains gzip JSON Lines arrays
`[rate_hz, case, direction, delivery_ns, packet_hex]`. Decode with bytes.fromhex. Each rate/case is
a fresh session. W denotes **local request stimuli**, D the captured DSP comparison packets.
Keep labels, next events, peer decisions and scoring outside the actor. Preserve delivery order.
No implicit padding. Uncompressed input is available with `gzip -dc packets.ndjson.gz`.

* [engine.py](engine.py#L48-L60) opens one scratch probe per branch. Using the binary at
  `$out/target/debug/probe`, enter `with engine(binary, rate, policies) as (plan, step)` and
  construct `codec.Session(rate, binding, plan, step)`. Use None for parity, or the mixed model
  prepared at [protocol.py](protocol.py#L117-L141). The plan includes speaker order, reserve and
  targets as kind, destination, policy, lane, version and rounded window.
* [Session.receive(raw, now, owner="W")](codec.py#L100-L128) consumes exact request bytes. A
  malformed envelope raises ValueError. An identical last request returns inspection of the
  retained result without a new sequence or action. For HOLD, OBSERVE and RESET use
  `reason, row = d.apply(now)`, then `d.finish(now, reason)`. RESET requires fresh guard inputs
  and exact saved engine state. At a simultaneous retrip assess held and store first.
* [Driver order](protocol.py#L145-L241) shows how to substitute actual external bytes for the
  local request builder. Feed held prefix blocks to progress, then the actual decisive input to
  assess. Send store, finish and diagnose separately. The header times encode original events,
  independently of file deliveries. The [local vector reader](protocol.py#L40-L110) checks
  structure and hashes bytes. It cannot certify W. Use the independent W decoder in 8.
  [Scoring](score.py#L27-L126) runs after capture. No new W examples were read in assignment 4.

## Layout changes from WD3FIX01

All words are u64 little endian. Replace magic at byte 0 with ASCII D3INC001. Retain the 128-byte
header, identity through byte 239 and separate consecutive routine and urgent sequences. Nonce
words equal binding and rate. Binding 1 selects parity, 5 mixed and 6 the isolated DC plan. The
private fork and immutable installed catalog are assumed. No globally unique session or authenticated
plan digest is claimed. COMMAND, PROGRESS, RESULT and bad TELEMETRY retain lengths and offsets.
A well-framed RESET can terminate REJECTED with reason 4 for member mismatch, 5 for unavailable
history or capacity and 6 for consent or engine refusal. Digital result and latch are distinct.

* [TRIP](codec.py#L260-L276) is 336 bytes. Source at 104, store at 112, latch +20 ms at 120,
  count 0 meaning unknown at 312, generation at 320, latch at 328. The primary is independent of
  diagnosis. This leaves 176 bytes in a 512-byte first-loss slot before outer stamps.
* [INCIDENT](codec.py#L278-L304) includes first frame, end, count, engine recovery continuity and
  plan origin at 240, 248, 256, 264 and 272. From 280 each 48-byte entry is detector, destination
  index, lane, polarity, frame and engine fault generation. Destination follows the compiled name
  order mid_l, mid_r, sub_a, sub_b, tw_l, tw_r. Detector IDs 1–8 denote peak, short, excursion,
  long, RMS, signed DC, frozen and model domain. Polarity is 0 except positive DC 1 or negative DC
  2. Raw sign omitted. Peak and excursion use offsets within the block. Power, DC and RMS use its
  exclusive end. Order numerically by destination, detector and polarity. Require the exact primary
  anywhere. Only single-assessment sets with representable first and latest fields are exported.
* RESET bytes [280,312) equal raw SHA-256 of concatenated INCIDENT slices [48,64), [72,96) and
  [128,end). These include session, binding, continuity, watermark, identity and the complete
  counted payload. Sequence, receipt and publication timing cannot change membership. See
  [lines 10–16](scores.ndjson#L10-L16) and 57–63 for both digests. Omission removes sub_b short,
  substitution changes just its generation. Comparing those alternate commitments with the
  actual saved incident yields a terminal rejection in each case.
* [Reserve](../../../../src/protection/incident.rs#L51-L65) measured 133 slots for six destinations
  and 24 lanes (14×6 + 2×24 + 1). The mixed plan has eight real targets, with at most nine signal
  reasons including excursion domain. Parity has four and DC two including both signs. The reserve
  bounds stored violation slots, including invalidity, independently of signal reachability.
  A 48-byte projection of 133 slots needs 6664 bytes, above 4 KiB and below 16 KiB. Invalid or
  incomplete incidents are ineligible. Seven actual members need 616 bytes. A forced 615-byte cap
  denied completion. No general bound on recurring occurrences or supported larger plans follows.

## Clocks and retained controls

At u+4 ms the decisive input is available, at +5 latch and OPEN disposition, +5.1 store,
+5.2 TRIP delivery, +6 RESULT delivery, +6.1 bad meter on peak forks. Full diagnosis at +6.2
arrives +6.5. Mixed RESET submission/application/delivery at +116/117/118 follow simulated
cooling. Prior positive source validity has long expired. No qualification is reused. Parity
RESET uses +7/8/9. Retrip source +9 or +10, latch 100000 ns later, store 300000 ns after source,
receipt fixed at +11. Only the source shift moves the +20 ms latch end by 1000000 ns. Moving
receipt alone to +13 retains every end. Same-boundary source +7.9 latches at +8, reaches the
reader at +8.5 before the +9 applied receipt. Delivery timing is scripted throughout.

[Historical bytes and observations](../protocol-3/README.md#L11-L63) reproduced separately.
The original 88 occurrences reuse 44 requests across 52 transcripts. Independent acceptance,
byte and observation matches were 86/88, 18/52 and 24/52. Aligned +9 ms gave 88/88, 50/52
and 50/52. Aligned +10 gave 88/88, 52/52 and 52/52. The extra negative control lost attribution
at TRIP +264 (123040 / 394128) and left 23 unsettled before the meter despite inhibition.
The historical synthetic secondary findings remain synthetic.

* [Old rows 4–5, 18–20](../protocol-3/receipts.ndjson#L4-L20), add 26 for 48 kHz. Only mask
  2045 is eligible. Reject 2046 threaded and 2047 ambiguous. INVALIDATED carries zero operation,
  RESULT retains 23. Four PROGRESS starts use trigger plus floor(frame × 10⁹ / rate). Restamping
  at previous completion pushes block 2 by 195012 / 666667 ns and block 3 by 390023 / 1333334 ns.
* Rows 9–10 and 16–17 retain saturated lanes, lost wake and frozen publication. The +12 ms end
  predates service at +12.2 by 200000 ns. Mock high +12.5 misses the direct target. Charged parent
  12.8 ms cannot prove timing. Pre-store stop leaves unknown cause. Stored first loss survives.
* Rows 19–20 retain two pristine readers before trigger, refusal on overwrite at 33, one ns before
  S+2 s versus equality, actual held assessment ③ and scripted post-OPEN ring ⑤. Short and
  substituted controls fail. USB ⑥ stays open. [Additional probes](protocol.py#L263-L275) isolate
  expiry of each installed reader limit at +57 or +59 ms with the peer advanced. Both deny at
  equality. No claim of independent enforcement while a writer is stopped.
* Rows 21–26 retain retirement 24 on PCM and callback, last digital control 23 and last hazard
  through return or later callback. Known [768,785) counted once. Unknown [768,1024), absent
  disposal or join prevented seal. XRUN remained a loss without a detector latch. Callback at
  +7000001 ns invalidated quiescence. Only clean seal, reconciliation and fresh mock confirmation
  allowed simulated Stop.
