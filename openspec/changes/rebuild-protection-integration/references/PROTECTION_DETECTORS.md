# Power and tweeter LF detector limits

The guard assesses the final candidate before choosing what to forward. At
44,100 or 48,000 samples/s, each block has 256 frames. A trip suppresses the
entire block on every lane. These policies report its exclusive end frame,
even when the maximum occurs earlier. Each policy has its own linear power
limit `L = 10^(limit_dbfs / 10)`. The times below measure candidate audio.
They exclude buffering, playback and external intervention.

## Short and long power

For each observable sample `x` at rate `F`, the model advances by one sample
interval.

```
d = exp(-1 / (F × tau_s))
E_next = d × E + (1 - d) × x²
```

The guard trips if the incoming state or **any** updated state reaches L.
It carries the terminal state into the next block. For example, from zero at
48 kHz with a 5 ms time constant, three consecutive samples of magnitude 0.9
reach 0.010062. That crosses a −20 dBFS limit even though the block mean
with 253 zeros is only 0.009492. Placing the pulse first leaves 0.003506
at block end. Placing it last leaves 0.010062.

Prearm divides the short time constant by 2.5. A raw block mean strictly above
the short limit also vetoes qualification. Long power always uses its normal
time constant. Unobservable candidates may increase either state but cannot
cool it, even between samples. Pauses preserve both states. The archived
`94de654` reset clears them. The [v5 recovery decision](../design.md#speaker-recovery)
preserves both through guarded reset. These are digital power estimates. A physical temperature claim
would require calibration against the load.

## Tweeter LF exposure

Let W be `energy_blocks` and H be `hold_blocks`. Apply the measurement-only
LR4 low-pass to the candidate, then compute each block's mean square.
Every complete W-block sliding mean at or above L vetoes prearm.
**The trip threshold is L on the average of the last H complete means**,
in linear power. This tests energy over `D = W + H − 1` blocks. Interruption
clears both windows and filter state. Qualification allows an additional eight
blocks for settling, with detection running throughout.

For W = 8 and H = 6 the weights on the last 13 filtered block powers are
`[1, 2, 3, 4, 5, 6, 6, 6, 5, 4, 3, 2, 1] / 48`. Six consecutive crossings
still suffice. A low window deducts its deficit from earlier excess. Once the
windows are full, a short loud burst can consume the whole allowance. For
example, with otherwise zero filtered power, a single block reaching
`max(W, H) × L` trips by the time it receives its maximum weight. Review
transient tolerance when selecting W and H.

The weights are nonnegative and sum to one. For a bounded signal they preserve
the long-run mean of the filtered block powers. If that mean exceeds L, the
averaged values cannot all stay below L. Arbitrary intermittent signals have
no fixed time to the first overload.

### Sine threshold and maximum delay

For a continuous sine of peak amplitude A, frequency `0 < f < F/2` and
arbitrary phase, set
`B = 256`, `ω = 2πf/F`, `c = expected_highpass_hz / 3` and `K = tan(πc/F)`.
The steady-state amplitude gain G and filtered mean power P are

```
G = 1 / (1 + (tan(ω/2) / K)⁴)
P = (A × G)² / 2
```

Thus the sustained threshold in input peak FS is `sqrt(2L) / G`. Above it,
a sustained sine trips. A lower amplitude can still trip on a crest of the
finite average or a startup transient. Squaring the sine produces a ripple
at twice its frequency. Summing that sinusoid over WB samples, then over H
block shifts, gives the following relative ripple amplitude.

```
R = |sin(WBω) / (WB sin ω)| × |sin(HBω) / (H sin(Bω))|
```

Use 1 for the second factor at integral half-cycles per block, where the first
factor is zero. Steady decisions lie between `P(1 − R)` and `P(1 + R)`.
For onset from silence, allow S settling blocks and a relative power error ε
as derived below. If `P(1 − R − ε) ≥ L`, the guard trips within **S + D blocks**.
If `P(1 + R + ε) < L`, subsequent full exposures stay below L.

For example, with a 3 kHz expected high-pass, −24 dBFS limit, W = 8 and H = 6,
a 20 Hz, 0.092 FS sine at 48 kHz gives −23.735 dBFS and R ≈ 0.03071.
Even the lower bound exceeds the limit with S = 8 and ε = 0.001.
The phase-independent bound is 21 blocks (112 ms). The same bound in blocks
applies at 15 Hz and 44.1 kHz (122 ms). At 20 Hz and 48 kHz the 0.087 FS
control has an upper bound below the limit after settling.

For smaller excesses, consider N consecutive decisions. Averaging over N
block shifts first gives an NB-sample rectangular average with relative
ripple at most `1 / (NB |sin ω|)`. The W and H averages cannot enlarge it.
At least one decision reaches L if their average does. For `m = 1 − L/P > ε`
a sufficient bound is therefore

```
N = ceil(1 / (B |sin ω| (m − ε)))
maximum blocks = S + D + N − 1
```

For 15 Hz through 12 kHz, all admitted corners and at least 0.25 dB of
**filtered** excess, use S = 8 and ε = 0.001. The smallest sine factor in
this band occurs at 15 Hz. Times are rounded up to whole milliseconds.

| Rate | N | W = 8, H = 6 | Largest W = 32, H = 64 |
|---|---|---|---|
| 44.1 kHz | 34 | 54 blocks / 314 ms | 136 blocks / 790 ms |
| 48 kHz | 37 | 57 blocks / 304 ms | 139 blocks / 742 ms |

These bounds assume uninterrupted, block-aligned onset from silence. Add up
to one block for arbitrary alignment. The example band and excess specify
the delay calculation only. For lower positive frequencies or smaller positive
excess, use the formula with a sufficiently small ε. There is no uniform
deadline down to zero frequency or arbitrarily small excess. At DC a constant
offset has power equal to its square. See also `signed_dc` for polarity.

### Startup allowance

The following conservative bound is for the linear filter in exact arithmetic.
It covers all admitted corners (200–4,000 Hz) at both rates and frequencies
through 12 kHz. Leave additional margin for finite precision and calibration.

Each Butterworth section has pole radius
`sqrt((1 − a)/(1 + a)) < r = 0.982`, where `a = sin(2πc/F)/sqrt(2)`.
The four inverse pole factors give an absolute impulse coefficient bound
`C(j+3,3) r^j` at index j, by counting products of four geometric sequences.
The numerator is `b₀² (1 + z⁻¹)⁴` with `b₀ = K² / (1 + sqrt(2) K + K²)`.
Here `b₀²/G ≤ K⁴ + tan(ω/2)⁴ < 1.83`.

After S blocks the missing pre-onset samples contribute only the impulse
tail from index `SB + 1` onward. Allowing four numerator delays gives
`J = SB − 3`. Bounding the remaining series by its largest successive ratio
gives the following error relative to steady peak amplitude, then to P.

```
e = 16 × 1.83 × C(J+3,3) × r^J / (1 − r × (J+4)/(J+1))
ε ≥ 4e + 2e²
```

For S = 8, e is below 0.000187, so ε = 0.001 suffices. For smaller margins
increase S until ε is below m. This analysis bounds detection time without
delaying the running detector.

## Applying the limits

Compare the input thresholds and delay of all enabled policies with the
destination's allowed voltage versus frequency and duration, using the
calibrated gain from FS to volts. For instance, at 48 kHz with c = 1 kHz,
a 2 kHz, 0.8 FS sine measures about −29.7 dBFS after weighting. A −24 dBFS
LF policy alone gives no sustained trip guarantee there. Check the region
near the intended crossover as well as bass and treble.

`frozen` requires low crest and repetition of a quantized peak/RMS pair.
Even tiny changes across a bin boundary can restart its timer. Use `signed_dc`
for sustained signed offsets. A constant offset meeting its limit needs
`same_sign_windows` complete non-overlapping windows and may wait up to one
extra window for alignment. Include that delay in the load assessment.
