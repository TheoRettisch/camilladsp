//! Measurement-only LR4 low-pass on the final tweeter candidate.
use super::{Geometry, Reason, Revision, lifted, policy::Assessment};
use crate::{
    Res,
    config::{BiquadParameters, FiniteF64},
    filters::biquad::BiquadCoefficients,
};

#[derive(Clone, Copy, Debug)]
pub struct Measurement {
    pub corner_hz: f64,
    pub coefficients: BiquadCoefficients,
    pub settling_blocks: usize,
    pub energy_blocks: u8,
    pub hold_blocks: u8,
    pub required_frames: u64,
}

impl Measurement {
    pub(super) fn compile(hp: f64, geometry: Geometry, energy: u8, hold: u8) -> Res<Self> {
        let corner_hz = hp / 3.0;
        if !(600.0..=12000.0).contains(&hp) || hp >= geometry.rate as f64 / 2.0 {
            return Err(
                "'expected_highpass_hz' must be between 600 and 12000 Hz and below Nyquist".into(),
            );
        }
        // Each filtered block mean is at most MAX / block. Leave headroom
        // for the two bounded sums even at the smallest admitted block.
        if usize::from(energy.max(hold)) >= geometry.block {
            return Err(
                "'energy_blocks' and 'hold_blocks' must be smaller than the block length".into(),
            );
        }
        let coefficients = BiquadCoefficients::from_config(
            geometry.rate,
            BiquadParameters::Lowpass {
                freq: FiniteF64::expect_finite(corner_hz),
                q: FiniteF64::expect_finite(std::f64::consts::FRAC_1_SQRT_2),
            },
        );
        let settling_blocks = settling(coefficients, geometry.block)?;
        Ok(Self {
            corner_hz,
            coefficients,
            settling_blocks,
            energy_blocks: energy,
            hold_blocks: hold,
            required_frames: (geometry.block
                * (settling_blocks + usize::from(energy) + usize::from(hold) - 1))
                as u64,
        })
    }
}

// For the rounded complex pole pair, ||1/A||₁ <= (1-r)^-2. Bound
// roundoff per section by 64 eps times the input plus output envelope.
// Each section has ||B/A||₁ <= 3, so 4 and 16 enclose both outputs.
fn settling(c: BiquadCoefficients, block: usize) -> Res<usize> {
    if !c.is_stable()
        || !(c.b0 > 0.0 && c.b0 < 0.5)
        || c.b1 != 2.0 * c.b0
        || c.b2 != c.b0
        || (c.a1 * c.a1).next_up() >= 4.0 * c.a2
    {
        return Err("invalid rounded LF section".into());
    }
    let r = c.a2.sqrt().next_up();
    let inverse = 1.0 / (1.0 - r).powi(2);
    let gain = 4.0 * c.b0 * inverse;
    let dc = 4.0 * c.b0 / (1.0 + c.a1 + c.a2);
    if gain > 3.0
        || (dc - 1.0).abs() > 1e-9
        || 64.0 * f64::EPSILON * inverse * (5.0 * gain + 20.0) > 1e-6
    {
        return Err("unsupported LF roundoff budget".into());
    }
    // Four inverse factors give C(j+3,3) r^j. Allow four numerator
    // delays and bound the series by its first (largest) ratio. Use
    // 2 in place of the reference numerator/gain bound 1.83. Keep
    // the reviewed eight-block minimum even for faster corners.
    let settled = |blocks: usize| {
        let j = blocks * block - 3;
        let x = j as f64;
        let ratio = (r * ((x + 4.0) / (x + 1.0)).next_up()).next_up();
        if ratio >= 1.0 {
            return false;
        }
        let (mut power, mut base, mut n) = (1.0, r, j);
        while n > 0 {
            if n & 1 != 0 {
                power = (power * base).next_up();
            }
            base = (base * base).next_up();
            n >>= 1;
        }
        // Round the constant up from 32/6 to cover the remaining products.
        5.34 * (x + 3.0) * (x + 2.0) * (x + 1.0) * power < 0.0002 * (1.0 - ratio)
    };
    let (mut lo, mut hi) = (8, (1 << 20) / block + 8);
    if !settled(hi) {
        return Err("unbounded LF settling interval".into());
    }
    while lo < hi {
        let mid = (lo + hi) / 2;
        if settled(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Ok(lo)
}

// Preserve the historical operation order independently of the ordinary
// pipeline's fused operations and choice of sample precision.
fn step(
    c: &BiquadCoefficients,
    x: f64,
    s1: &mut f64,
    s2: &mut f64,
    mul: impl Fn(f64, f64) -> f64,
) -> f64 {
    let y = *s1 + mul(c.b0, x);
    *s1 = *s2 + mul(c.b1, x) - mul(c.a1, y);
    *s2 = mul(c.b2, x) - mul(c.a2, y);
    y
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Cascade {
    stages: [[f64; 2]; 2],
}

impl Cascade {
    fn step(&mut self, coefficients: &BiquadCoefficients, sample: f64) -> f64 {
        let mut x = sample;
        for [s1, s2] in &mut self.stages {
            if [x, *s1, *s2].into_iter().all(lifted::operand) {
                // Keep the additions on the lifted grid as well. Admitted
                // low-pass coefficients have magnitude below two, leaving
                // ample exponent range for both sums and the output feedback.
                let (mut a, mut b) = (lifted::up(*s1), lifted::up(*s2));
                let out = step(coefficients, lifted::up(x), &mut a, &mut b, lifted::mul);
                *s1 = lifted::down(a);
                *s2 = lifted::down(b);
                x = lifted::down(out);
            } else {
                x = step(coefficients, x, s1, s2, lifted::product);
            }
        }
        x
    }

    // Advance the bounded prefix in lifted coordinates. A large input can
    // switch coordinates at any sample without repeating its preceding work.
    fn lifted_prefix(&mut self, c: &BiquadCoefficients, samples: &[f64]) -> (usize, f64) {
        if !self.stages.iter().flatten().copied().all(lifted::operand) {
            return (0, 0.0);
        }
        let mut stages = self.stages.map(|s| s.map(lifted::up));
        let mut count = 0;
        let mut sum = 0.0;
        for &sample in samples {
            if !lifted::operand(sample) {
                break;
            }
            let mut x = lifted::up(sample);
            for [s1, s2] in &mut stages {
                // The admitted low-pass has identical b0 and b2.
                let feed = lifted::mul(c.b0, x);
                let y = *s1 + feed;
                *s1 = *s2 + lifted::mul(c.b1, x) - lifted::mul(c.a1, y);
                *s2 = feed - lifted::mul(c.a2, y);
                x = y;
            }
            if !x.is_finite() {
                return (0, 0.0);
            }
            sum += lifted::square(lifted::down(x));
            count += 1;
        }
        if !stages.iter().flatten().all(|x| x.is_finite()) {
            return (0, 0.0);
        }
        self.stages = stages.map(|s| s.map(lifted::down));
        (count, sum)
    }

    pub(super) fn block_power(&mut self, c: &BiquadCoefficients, samples: &[f64]) -> Option<f64> {
        let mut next = *self;
        let (used, mut sum) = next.lifted_prefix(c, samples);
        for &sample in &samples[used..] {
            sum += lifted::square(next.step(c, sample));
        }
        // Non-finite outputs propagate into sum. Check the terminal delays too,
        // including the last sample, before committing any part of this block.
        if !sum.is_finite() || !next.stages.iter().flatten().all(|v| v.is_finite()) {
            return None;
        }
        for delay in next.stages.iter_mut().flatten() {
            if delay.is_subnormal() {
                *delay = 0.0;
            }
        }
        *self = next;
        Some(sum / samples.len() as f64)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TweeterLf {
    pub measurement: Measurement,
    pub revision: Revision,
    pub source: usize,
    pub limit_power: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EnergyWindow {
    blocks: SlidingSum<32>,
    margins: SlidingSum<64>,
    consecutive: u8,
}

#[derive(Clone, Copy, Debug)]
struct SlidingSum<const N: usize> {
    values: [f64; N],
    next: usize,
    count: usize,
}

impl<const N: usize> Default for SlidingSum<N> {
    fn default() -> Self {
        Self {
            values: [0.0; N],
            next: 0,
            count: 0,
        }
    }
}

impl<const N: usize> SlidingSum<N> {
    fn push(&mut self, value: f64, width: u8) -> Option<f64> {
        let width = usize::from(width);
        self.values[self.next] = value;
        self.next = (self.next + 1) % width;
        self.count = (self.count + 1).min(width);
        // Recompute bounded sums to avoid accumulating subtraction error.
        (self.count == width).then(|| self.values[..width].iter().sum())
    }
}

impl TweeterLf {
    pub(super) fn observe(
        &self,
        window: &mut EnergyWindow,
        power: Option<f64>,
        prearm: bool,
    ) -> Assessment {
        let Some(power) = power else {
            return Assessment {
                reason: Some(Reason::Numeric),
                veto: false,
            };
        };
        // Average the last H complete W-block means. Each dip contributes
        // its deficit instead of discarding all preceding excess. Summing
        // margins also preserves an inclusive trip for H individual hits.
        let margin = window
            .blocks
            .push(power, self.measurement.energy_blocks)
            .map(|sum| sum / f64::from(self.measurement.energy_blocks) - self.limit_power);
        let hit = margin.is_some_and(|m| m >= 0.0);
        let hold = self.measurement.hold_blocks;
        let trip = match self.revision {
            Revision::Historical => {
                window.consecutive = if hit {
                    (window.consecutive + 1).min(hold)
                } else {
                    0
                };
                window.consecutive == hold
            }
            Revision::Corrected | Revision::SeparatePower => margin
                .and_then(|m| window.margins.push(m, hold))
                .is_some_and(|sum| sum >= 0.0),
        };
        Assessment {
            reason: trip.then_some(Reason::TweeterLf),
            veto: prearm && hit,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::protection::{
        Context, Main, Output, Plan,
        tests::{CALIBRATION, GEOMETRY, engine, with_policies},
    };
    use num_complex::Complex64;
    use serde_json::json;
    use std::f64::consts::{PI, SQRT_2, TAU};

    // Independent direct form I with prewarped coefficients and a single
    // trapezoidal weight on the raw energies for the corrected policy.
    struct Reference {
        k: f64,
        delays: [[f64; 4]; 2],
        powers: Vec<f64>,
    }

    impl Reference {
        fn new(corner: f64, sample_rate: usize) -> Self {
            Self {
                k: (std::f64::consts::PI * corner / sample_rate as f64).tan(),
                delays: [[0.0; 4]; 2],
                powers: Vec::new(),
            }
        }

        fn push(&mut self, samples: &[f64], width: usize, hold: usize) -> f64 {
            let k2 = self.k * self.k;
            let damping = std::f64::consts::SQRT_2 * self.k;
            let mut sum = 0.0;
            for &sample in samples {
                let mut x = sample;
                for delays in &mut self.delays {
                    let [x1, x2, y1, y2] = *delays;
                    let y = (k2 * (x + 2.0 * x1 + x2) + 2.0 * (1.0 - k2) * y1
                        - (1.0 - damping + k2) * y2)
                        / (1.0 + damping + k2);
                    *delays = [x, x1, y, y1];
                    x = y;
                }
                sum += x * x;
            }
            self.powers.push(sum / samples.len() as f64);
            // One trapezoid on raw filtered energies, with silence before onset.
            // The two slopes count the windows containing each block.
            let span = width + hold - 1;
            self.powers
                .iter()
                .rev()
                .take(span)
                .enumerate()
                .map(|(i, p)| p * (i + 1).min(span - i).min(width).min(hold) as f64)
                .sum::<f64>()
                / (width * hold) as f64
        }
    }

    pub(in crate::protection) fn first_crossing(
        input: &[f64],
        rate: usize,
        corrected: bool,
    ) -> Option<u64> {
        let mut reference = Reference::new(1000.0, rate);
        let mut hits = 0;
        for (i, samples) in input.chunks_exact(256).enumerate() {
            let mean = reference.push(samples, 8, if corrected { 6 } else { 1 });
            hits = if mean >= 10f64.powf(-2.4) {
                hits + 1
            } else {
                0
            };
            let required = if corrected { 1 } else { 6 };
            if hits == required {
                return Some((i as u64 + 1) * 256);
            }
        }
        None
    }

    const FRAMES: usize = 256;

    fn lf(hp: f64, energy: u8, hold: u8) -> serde_json::Value {
        json!({"kind":"tweeter_lf","targets":["tw_l"],"expected_highpass_hz":hp,
            "limit_dbfs":-24.0,"energy_blocks":energy,"hold_blocks":hold})
    }

    #[test]
    fn short_blocks_veto_the_step_before_settling_and_restart_after_a_gap() {
        let g = Geometry {
            rate: 192000,
            block: 32,
            lanes: 5,
        };
        let mut e = engine(json!({"lf":lf(600.0,1,1)}), g, Context::PreRelease);
        let m = e.plan().targets()[0].lf.unwrap();
        assert_eq!(m.corner_hz, 200.0);
        assert_eq!(
            e.plan().required_frames(),
            32 * (1 + m.settling_blocks as u64)
        );
        let mut a = vec![vec![0.0; 32]; 5];
        for _ in 0..16 {
            a[0].fill(0.1);
            assert_eq!(
                e.process(&mut a, 32, Main::Observable, true),
                Output::Silence
            );
            assert!(!e.observation().ready() && e.fault().is_none());
        }
        e.interrupt();
        let mut independent = Reference::new(200.0, g.rate);
        for b in 1..=17 {
            a[0].fill(0.1);
            let above = independent.push(&a[0], 1, 1) >= 10f64.powf(-2.4);
            assert_eq!(above, b == 17);
            assert_eq!(
                e.process(&mut a, 32, Main::Observable, false),
                Output::Silence
            );
            assert_eq!(e.observation().veto(), above);
            assert_eq!(e.fault().is_some(), above);
            assert!(!e.observation().ready());
        }
        let t = e.fault().unwrap();
        assert_eq!((t.reason, t.frame), (Reason::TweeterLf, 32 * (16 + 17)));
        println!(
            "192k LF settling {} blocks, required {} frames, first veto 544",
            m.settling_blocks, m.required_frames
        );
    }

    #[test]
    fn settling_encloses_step_and_complex_impulse_response() {
        // Find the slowest admitted response at the minimum corner.
        let (mut low, mut high) = (192000, u32::MAX as usize);
        while high - low > 1 {
            let rate = low + (high - low) / 2;
            if Measurement::compile(600.0, Geometry { rate, ..GEOMETRY }, 1, 1).is_ok() {
                low = rate;
            } else {
                high = rate;
            }
        }
        for (rate, block, hp) in [
            (low, 256, 600.0),
            (44100, 256, 600.0),
            (48000, 256, 600.0),
            (48000, 256, 12000.0),
            (96000, 127, 3000.0),
            (192000, 32, 600.0),
        ] {
            let g = Geometry {
                rate,
                block,
                lanes: 5,
            };
            let m = Measurement::compile(hp, g, 1, 1).unwrap();
            let c = m.coefficients;
            let mut impulse = Cascade::default();
            let mut dc = Cascade::default();
            let n = block * m.settling_blocks;
            let response: Vec<_> = (0..n)
                .map(|i| {
                    dc.step(&c, 1.0);
                    impulse.step(&c, f64::from(i == 0))
                })
                .collect();
            assert!((dc.step(&c, 1.0) - 1.0).abs() < 2e-10);
            for f in [0.0, m.corner_hz, 3.0 * m.corner_hz, 12000.0] {
                let w = PI * f / rate as f64;
                let u = w.tan() / (PI * m.corner_hz / rate as f64).tan();
                let den = Complex64::new(1.0 - u * u, SQRT_2 * u);
                let z = Complex64::from_polar(1.0, -2.0 * w);
                let response = response
                    .iter()
                    .rev()
                    .fold(Complex64::default(), |acc, &x| acc * z + x);
                assert!((response - 1.0 / (den * den)).norm() < 2e-10);
            }
        }
        let mut c = Measurement::compile(600.0, GEOMETRY, 1, 1)
            .unwrap()
            .coefficients;
        c.a2 = 1.0;
        assert!(settling(c, 256).is_err());
        for (rate, block) in [(96000, 8), (1000, 256), (u32::MAX as usize, 256)] {
            let g = Geometry {
                rate,
                block,
                ..GEOMETRY
            };
            assert!(
                Plan::compile(with_policies(json!({"lf":lf(600.0,8,6)})), g, CALIBRATION).is_err()
            );
        }
    }

    #[test]
    fn shared_lane_exposures_keep_their_own_limits_and_reset_both_windows() {
        let mut sensitive = lf(12000.0, 1, 3);
        sensitive["targets"] = json!(["extra"]);
        let mut tolerant = lf(12000.0, 1, 3);
        tolerant["limit_dbfs"] = json!(-12.0);
        let mut narrow = lf(600.0, 1, 3);
        narrow["targets"] = json!(["third"]);
        let mut p = with_policies(json!({"wide":sensitive,"other":tolerant,"narrow":narrow}));
        for id in ["extra", "third"] {
            p.destinations.insert(id.into(), "high_l".into());
        }
        let mut e = crate::protection::SignalEngine::new(
            Plan::compile(p, GEOMETRY, CALIBRATION).unwrap(),
            Context::PreRelease,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        for b in 0..5 {
            if b == 2 {
                e.interrupt();
            }
            // A quiet middle block breaks consecutive hits. The average of
            // the three complete windows still exceeds the wide load's limit.
            if b != 3 {
                for (i, x) in a[0].iter_mut().enumerate() {
                    *x = 0.14 * (TAU * 1500.0 * i as f64 / 48000.0).sin();
                }
            }
            assert_eq!(e.process(&mut a, 256, Main::Opening, true), Output::Silence);
            assert_eq!(e.observation().veto(), b != 3);
            assert_eq!(e.fault().is_some(), b == 4);
        }
        let t = e.fault().unwrap();
        assert_eq!(
            (t.policy.text(), t.destination.text()),
            (Some("wide"), Some("extra"))
        );
    }

    #[test]
    fn inclusive_impulse_and_filtered_overflow_are_attributed() {
        let mut p = lf(3000.0, 1, 1);
        p["limit_dbfs"] = json!(-159.0);
        let c = Measurement::compile(3000.0, GEOMETRY, 1, 1)
            .unwrap()
            .coefficients;
        let limit = 10f64.powf(-15.9);
        let equal = (limit * 256.0).sqrt() / c.b0 / c.b0;
        for pulse in [equal.next_down(), equal] {
            let mut e = engine(json!({"lf":p}), GEOMETRY, Context::PreRelease);
            let mut a = vec![vec![0.0; 256]; 24];
            a[0][255] = pulse;
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert_eq!(e.fault().is_some(), pulse == equal);
        }
        let mut e = engine(json!({"lf":lf(3000.0,8,6)}), GEOMETRY, Context::PreRelease);
        let mut a = vec![vec![0.0; 256]; 24];
        let x = (f64::MAX / 129.0).sqrt();
        a[0][128..].fill(x);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert!(e.fault().is_none());
        a[0][..128].fill(x);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let t = e.fault().unwrap();
        assert_eq!(
            (t.reason, t.policy.text(), t.frame),
            (Reason::Numeric, Some("lf"), 512)
        );
    }

    #[test]
    fn tiny_samples_and_decaying_delays_match_native_through_block_cleanup() {
        for hp in [600.0, 3000.0, 12000.0] {
            let c = Measurement::compile(hp, GEOMETRY, 1, 1)
                .unwrap()
                .coefficients;
            let mut filter = Cascade::default();
            let mut reference = [[0.0; 2]; 2];
            for amplitude in [1e-153, 1e-159, 1e-307, f64::from_bits(17), 0.0, 0.25, 0.5] {
                let mut samples: [f64; FRAMES] =
                    std::array::from_fn(|i| if i % 7 < 3 { amplitude } else { -amplitude });
                if amplitude == 0.25 {
                    // Fall back at the last sample, then start the next block
                    // with large delays. Both must commit the native history.
                    samples[FRAMES - 1] = 2.0_f64.powi(300);
                }
                let mut sum = 0.0;
                let mut per_sample = filter;
                for &x in &samples {
                    let mut y = x;
                    for [s1, s2] in &mut reference {
                        y = step(&c, y, s1, s2, |a, b| a * b);
                    }
                    assert_eq!(per_sample.step(&c, x).to_bits(), y.to_bits());
                    assert_eq!(
                        per_sample.stages.map(|s| s.map(f64::to_bits)),
                        reference.map(|s| s.map(f64::to_bits))
                    );
                    sum += y * y;
                }
                for delay in reference.iter_mut().flatten() {
                    if delay.is_subnormal() {
                        *delay = 0.0;
                    }
                }
                let power = filter.block_power(&c, &samples).unwrap();
                assert_eq!(power.to_bits(), (sum / FRAMES as f64).to_bits());
                assert_eq!(
                    filter.stages.map(|s| s.map(f64::to_bits)),
                    reference.map(|s| s.map(f64::to_bits))
                );
            }
        }
    }
}
