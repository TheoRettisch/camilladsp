//! Sealed single-driver voltage-to-displacement estimate. Compilation is off-thread.
use super::{Pack, incident::Trace, lifted};
use crate::Res;

#[derive(Clone, Copy, Debug)]
pub(super) struct Model {
    native_coefficients: bool,
    lifted_state_limit: u64,
    matrix: [[f64; 3]; 3],
    input: [f64; 3],
    gain: f64,
    voltage_limit: f64,
    limit_mm: f64,
    margin_mm: f64,
}

impl Model {
    pub(super) fn compile(pack: &Pack, dest: &str, sample_rate: usize, block: usize) -> Res<Model> {
        let s = &pack.si;
        if pack.model_type != "sealed_linear_v1"
            || pack.loading != "sealed_independent_single_coil"
            || !matches!(pack.registration.as_str(), "physical" | "synthetic")
            || pack.sample_rate_hz as usize != sample_rate
            || pack.destination_id != dest
            || pack.settle_blocks == 0
            || pack.calibration_sha256.len() != 64
            || !pack
                .calibration_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || ![
                s.re_ohm,
                s.le_h,
                s.bl_n_per_a,
                s.mms_kg,
                s.rms_ns_per_m,
                s.cms_m_per_n,
                s.sd_m2,
                s.vb_m3,
                s.rho_kg_per_m3,
                s.c_m_per_s,
                pack.volts_peak_per_fs,
                pack.terminal_peak_bound_v,
                pack.limit_mm_one_way,
                pack.error_margin_mm,
            ]
            .iter()
            .all(|x| x.is_finite() && *x > 0.)
            || s.sd_m2 * (pack.limit_mm_one_way / 1000.) >= s.vb_m3
            || !pack.transition_error_mm.is_finite()
            || !(pack.validated_error_mm >= 0.
                && pack.transition_error_mm >= 0.
                && pack.validated_error_mm < pack.error_margin_mm
                && pack.error_margin_mm < pack.limit_mm_one_way)
        {
            return Err("invalid sealed excursion pack".into());
        }

        let t = 0.5 / sample_rate as f64;
        let spring = 1. / s.cms_m_per_n
            + s.rho_kg_per_m3 * s.c_m_per_s * s.c_m_per_s * s.sd_m2 * s.sd_m2 / s.vb_m3;
        let (a, b) = (1. + t * s.re_ohm / s.le_h, t * s.bl_n_per_a / s.le_h);
        let (d, e, f) = (
            t * s.bl_n_per_a / s.mms_kg,
            1. + t * s.rms_ns_per_m / s.mms_kg,
            t * spring / s.mms_kg,
        );
        let pivot = e + f * t + d * b / a;
        let solve = |x, y, z| {
            let v = (y + d * (x / a) - f * z) / pivot;
            [(x - b * v) / a, v, z + t * v]
        };
        let cols = [solve(1., 0., 0.), solve(0., 1., 0.), solve(0., 0., 1.)];
        let inv_norm = (0..3)
            .map(|i| cols.iter().map(|col| col[i].abs()).sum::<f64>())
            .fold(0., f64::max);
        let condition = (a + b).max(d + e + f).max(1. + t) * inv_norm;
        let matrix: [[f64; 3]; 3] =
            std::array::from_fn(|i| std::array::from_fn(|j| 2. * cols[j][i] - f64::from(i == j)));
        let input = solve(t / s.le_h, 0., 0.);
        let mut admitted = [0.; 12];
        for (index, word) in pack.coefficient_words.iter().enumerate() {
            if word.len() != 16
                || !word
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err("invalid excursion coefficient word".into());
            }
            admitted[index] = f64::from_bits(u64::from_str_radix(word, 16)?);
        }
        if !condition.is_finite()
            || condition > 1e8
            || matrix
                .iter()
                .flatten()
                .chain(&input)
                .zip(admitted)
                .any(|(x, word)| !x.is_finite() || x.to_bits() != word.to_bits())
        {
            return Err("excursion coefficients differ from SI model".into());
        }
        let matrix = std::array::from_fn(|i| std::array::from_fn(|j| admitted[3 * i + j]));
        let input = [admitted[9], admitted[10], admitted[11]];
        // The verified words round-trip exactly. Enclose the infinite unknown
        // input-history tail for these rounded coefficients at the admitted N.
        let tail = history_tail(
            matrix,
            input,
            usize::from(pack.settle_blocks)
                .checked_mul(block)
                .ok_or("excursion settling overflow")?,
        )
        .ok_or("unverified excursion poles or settling")?;
        let budget = ((2. * pack.terminal_peak_bound_v * tail).next_up()
            + pack.transition_error_mm)
            .next_up()
            + pack.validated_error_mm;
        if !budget.is_finite() || budget.next_up() > pack.error_margin_mm {
            return Err("insufficient excursion settling/error budget".into());
        }
        // Each row has three state products and one product of a voltage pair.
        // Bound their lifted sum by 5 * 2^(498+512), leaving room for the
        // final factor of 1000. Large coefficients can still advance tiny states.
        let max_coefficient = admitted.into_iter().map(f64::abs).fold(1.0, f64::max);
        let lifted_state_limit = (2.0_f64.powi(498) / max_coefficient)
            .min(2.0_f64.powi(256))
            .to_bits();
        Ok(Model {
            native_coefficients: admitted.into_iter().all(native_operand),
            lifted_state_limit,
            matrix,
            input,
            gain: pack.volts_peak_per_fs,
            voltage_limit: pack.terminal_peak_bound_v,
            limit_mm: pack.limit_mm_one_way,
            margin_mm: pack.error_margin_mm,
        })
    }
}

// Directed interval products keep cancellation in powers of A and enclose
// every rounding error in the stability/settling certificate.
#[derive(Clone, Copy, Default)]
struct Interval(f64, f64);
impl Interval {
    fn exact(x: f64) -> Self {
        Self(x, x)
    }
    fn add(self, b: Self) -> Self {
        Self((self.0 + b.0).next_down(), (self.1 + b.1).next_up())
    }
    fn mul(self, b: Self) -> Self {
        let terms = [self.0 * b.0, self.0 * b.1, self.1 * b.0, self.1 * b.1];
        if terms.iter().any(|x| !x.is_finite()) {
            return Self(f64::NEG_INFINITY, f64::INFINITY);
        }
        Self(
            terms.into_iter().fold(f64::INFINITY, f64::min).next_down(),
            terms
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max)
                .next_up(),
        )
    }
    fn abs(self) -> f64 {
        self.0.abs().max(self.1.abs())
    }
}
type Matrix = [[Interval; 3]; 3];
fn mul(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            (0..3).fold(Interval::exact(0.), |v, k| v.add(a[i][k].mul(b[k][j])))
        })
    })
}
fn row_norm(row: &[Interval; 3]) -> f64 {
    row.iter().fold(0., |a, x| (a + x.abs()).next_up())
}
fn history_tail(a: [[f64; 3]; 3], b: [f64; 3], frames: usize) -> Option<f64> {
    // The certificate below checks at most 20 powers of two.
    if !(1..=1 << 20).contains(&frames) {
        return None;
    }
    let units = [1., 1., 1024.];
    let mut power: Matrix = std::array::from_fn(|i| {
        std::array::from_fn(|j| Interval::exact(a[i][j]).mul(Interval::exact(units[i] / units[j])))
    });
    let mut prefix: Matrix =
        std::array::from_fn(|i| std::array::from_fn(|j| Interval::exact(f64::from(i == j))));
    let input: Matrix = std::array::from_fn(|i| {
        [
            Interval::exact(b[i]).mul(Interval::exact(units[i])),
            Interval::default(),
            Interval::default(),
        ]
    });
    let mut state = mul(power, input);
    for i in 0..3 {
        state[i][0] = state[i][0].add(input[i][0]);
    }
    let mut n = frames - 1;
    let mut sum_bound = None;
    for _ in 0..20 {
        if sum_bound.is_none() {
            let norm = power.iter().map(row_norm).fold(0., f64::max);
            if !norm.is_finite() {
                return None;
            }
            if norm < 0.5 {
                sum_bound = Some((row_norm(&prefix[2]) / (1. - norm).next_down()).next_up());
            } else {
                let extra = mul(prefix, power.map(|row| row.map(|v| Interval(0., v.abs()))));
                prefix =
                    std::array::from_fn(|i| std::array::from_fn(|j| prefix[i][j].add(extra[i][j])));
            }
        }
        if n & 1 == 1 {
            state = mul(power, state);
        }
        n >>= 1;
        if n == 0
            && let Some(factor) = sum_bound
        {
            let state_norm = state.iter().map(|v| v[0].abs()).fold(0., f64::max);
            let tail = ((factor * state_norm).next_up() * (1000. / 1024.)).next_up();
            return tail.is_finite().then_some(tail);
        }
        power = mul(power, power);
    }
    None
}

#[derive(Clone, Copy, Debug, Default)]
struct Trajectory {
    s: [f64; 3],
    previous: f64,
}

// Zero or 2^-200 <= |x| <= 2^200. Every operand, including a cancelled
// voltage sum, is a multiple of 2^-252. Products and partial row sums are
// multiples of 2^-504, even after rounding. The row magnitude is at most
// 5 * 2^400 before conversion to mm, so every nonzero intermediate is normal.
#[inline]
fn native_operand(x: f64) -> bool {
    let magnitude = x.abs().to_bits();
    magnitude == 0 || ((823_u64 << 52)..=(1223_u64 << 52)).contains(&magnitude)
}

impl Trajectory {
    fn same_words(&self, other: &Self) -> bool {
        self.previous.to_bits() == other.previous.to_bits()
            && self.s.map(f64::to_bits) == other.s.map(f64::to_bits)
    }

    fn step(&mut self, m: &Model, u: f64) -> Option<f64> {
        if m.native_coefficients
            && native_operand(u)
            && native_operand(self.previous)
            && self.s.into_iter().all(native_operand)
        {
            let [i, v, z] = self.s;
            let pair = u + self.previous;
            self.s = std::array::from_fn(|k| {
                let [a, b, c] = m.matrix[k];
                a * i + b * v + c * z + m.input[k] * pair
            });
            self.previous = u;
            return Some(1000. * self.s[2]);
        }
        let fits = |x: f64| x.abs().to_bits() <= m.lifted_state_limit;
        if self.s.into_iter().all(fits) && fits(self.previous) && fits(u) {
            let [i, v, z] = self.s.map(lifted::up);
            let pair = lifted::up(u) + lifted::up(self.previous);
            let next: [f64; 3] = std::array::from_fn(|k| {
                let [a, b, c] = m.matrix[k];
                lifted::mul(a, i)
                    + lifted::mul(b, v)
                    + lifted::mul(c, z)
                    + lifted::mul(m.input[k], pair)
            });
            self.s = next.map(lifted::down);
            self.previous = u;
            return Some(lifted::down(lifted::mul(1000., next[2])));
        }
        let [i, v, z] = self.s;
        let pair = u + self.previous;
        let next = std::array::from_fn(|k| {
            let [a, b, c] = m.matrix[k];
            lifted::product(a, i)
                + lifted::product(b, v)
                + lifted::product(c, z)
                + lifted::product(m.input[k], pair)
        });
        let mm = 1000. * next[2];
        if !mm.is_finite() || !next.iter().all(|v| v.is_finite()) {
            return None;
        }
        self.s = next;
        self.previous = u;
        Some(mm)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct History {
    candidate: Trajectory,
    forwarded: Trajectory,
    preview: Trajectory,
}
#[derive(Default)]
pub(super) struct Checks {
    pub domain: Trace,
    pub travel: Trace,
    pub numeric: Option<usize>,
}

impl Model {
    pub(super) fn assess(&self, history: &mut History, samples: &[f64]) -> Checks {
        history.preview = history.forwarded;
        if history.candidate.same_words(&history.preview) {
            let result = self.assess_samples::<true>(history, samples);
            history.preview = history.candidate;
            result
        } else {
            self.assess_samples::<false>(history, samples)
        }
    }

    fn assess_samples<const SHARED: bool>(&self, history: &mut History, samples: &[f64]) -> Checks {
        let mut checks = Checks::default();
        for (offset, x) in samples.iter().enumerate() {
            let u = lifted::product(self.gain, *x);
            let volts = u.to_bits() & !(1 << 63);
            let outside = volts <= f64::INFINITY.to_bits() && volts > self.voltage_limit.to_bits();
            checks.domain.observe(offset, outside);
            if outside {
                continue;
            }
            let candidate = history.candidate.step(self, u);
            let preview = if SHARED {
                candidate
            } else {
                history.preview.step(self, u)
            };
            let (Some(a), Some(b)) = (candidate, preview) else {
                checks.numeric = Some(offset);
                break;
            };
            let peak = f64::from_bits((a.to_bits() & !(1 << 63)).max(b.to_bits() & !(1 << 63)));
            let travel = if lifted::operand(peak) && lifted::operand(self.margin_mm) {
                lifted::down(lifted::up(peak) + lifted::up(self.margin_mm))
            } else {
                peak + self.margin_mm
            };
            checks
                .travel
                .observe(offset, travel.to_bits() >= self.limit_mm.to_bits());
        }
        checks
    }

    pub(super) fn commit(
        &self,
        history: &mut History,
        masked: bool,
        block: usize,
    ) -> Option<usize> {
        if masked {
            for offset in 0..block {
                let before = history.forwarded;
                if history.forwarded.step(self, 0.).is_none() {
                    return Some(offset);
                }
                // A bit-identical state repeats exactly for the remaining zeros.
                if offset == 0 && before.same_words(&history.forwarded) {
                    break;
                }
            }
        } else {
            // Keep the previous state until conversion and authorization
            // settle. The next assessment overwrites the scratch trajectory.
            std::mem::swap(&mut history.forwarded, &mut history.preview);
        }
        None
    }

    pub(super) fn reject(&self, history: &mut History, block: usize) -> Option<usize> {
        std::mem::swap(&mut history.forwarded, &mut history.preview);
        self.commit(history, true, block)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::protection::{
        Context, Geometry, Instance, Main, Output, Plan, Reason,
        tests::{CALIBRATION, GEOMETRY, engine, with_policies},
    };
    use serde_json::{Value, json};

    #[test]
    fn preview_uses_its_own_previous_voltage_even_with_identical_state() {
        let pack: Pack =
            serde_json::from_str(include_str!("../../testdata/excursion-model.json")).unwrap();
        let mut model = Model::compile(&pack, &pack.destination_id, 48_000, 256).unwrap();
        let mut history = History::default();
        history.forwarded.previous = 1.0;
        model.limit_mm = 1000.0 * model.input[2].abs() + model.margin_mm;
        assert_eq!(model.assess(&mut history, &[0.0]).travel.first, Some(0));
        assert_eq!(history.candidate.s[2].to_bits(), 0.0_f64.to_bits());
        assert_eq!(history.preview.s[2].to_bits(), model.input[2].to_bits());
    }
    // Independent scalar difference equation, obtained by substituting
    // s=96000(1-q)/(1+q) in the continuous displacement transfer.
    #[derive(Clone, Copy, Default)]
    struct Reference {
        u: [f64; 4],
        z: [f64; 3],
    }
    impl Reference {
        fn step(&mut self, u: f64) -> f64 {
            self.step_in_box(u, 0.02)
        }

        fn step_in_box(&mut self, u: f64, volume: f64) -> f64 {
            let k = 1000. + 1.2 * 343. * 343. * 0.03 * 0.03 / volume;
            let a = 4. * k;
            let b = (4. + 0.0005 * k + 100.) * 96000.;
            let c = (4. * 0.05 + 0.0005) * 96000_f64.powi(2);
            let d = 0.0005 * 0.05 * 96000_f64.powi(3);
            let den = [
                a + b + c + d,
                3. * a + b - c - 3. * d,
                3. * a - b - c + 3. * d,
                a - b + c - d,
            ];
            self.u.rotate_right(1);
            self.u[0] = u;
            let next = (10000. * (self.u[0] + 3. * self.u[1] + 3. * self.u[2] + self.u[3])
                - den[1] * self.z[0]
                - den[2] * self.z[1]
                - den[3] * self.z[2])
                / den[0];
            self.z.rotate_right(1);
            self.z[0] = next;
            next
        }
    }

    pub(in crate::protection) fn first_crossing() -> u64 {
        let (mut a, mut b) = (Reference::default(), Reference::default());
        (0..256)
            .find(|_| {
                assert!(a.step(4.5).abs() + 0.05 < 2.1);
                b.step_in_box(9.0, 0.024).abs() + 0.05 >= 2.1
            })
            .unwrap()
    }

    fn pack() -> Value {
        serde_json::from_str(include_str!("../../testdata/excursion-model.json")).unwrap()
    }
    fn policy(model: Value) -> Value {
        json!({"travel":{"kind":"excursion","targets":[model["destination_id"]],"model":model}})
    }

    pub(in crate::protection) fn transition_crossing() -> u64 {
        let mut candidate = Reference::default();
        for _ in 0..96000 {
            candidate.step(-4.0);
        }
        let mut preview = Reference::default();
        (96000..96256)
            .find(|_| {
                assert!(candidate.step(10.0).abs() + 0.05 < 2.4);
                preview.step(10.0).abs() + 0.05 >= 2.4
            })
            .unwrap()
    }

    #[test]
    fn settling_covers_the_actual_block_and_restarts_after_interruption() {
        let g = Geometry {
            block: 128,
            lanes: 5,
            ..GEOMETRY
        };
        let mut m = pack();
        m["settle_blocks"] = json!(750);
        let mut e = engine(policy(m), g, Context::Normal);
        assert_eq!(e.plan().required_frames(), 96000);
        let mut a = vec![vec![0.0; 128]; 5];
        let mut expected = Reference::default();
        // Compare a ramping 80 Hz candidate and the actual forwarded sequence
        // separately, including the first forwarded block and a return to hold.
        let mut actual = Reference::default();
        for i in 0..755 {
            if i == 752 {
                // Both trajectories are live and differ after two forwarded blocks.
                let mut edited = e.plan().parameters().clone();
                edited.policies.insert(
                    "peak".into(),
                    Instance::Peak {
                        targets: vec!["tw_l".into()],
                        limit_dbfs: -3.0,
                    },
                );
                e.replace(Plan::compile(edited, g, CALIBRATION).unwrap())
                    .unwrap();
            }
            for (j, x) in a[4].iter_mut().enumerate() {
                let n = (128 * i + j) as f64;
                *x = 0.99 * (n / 48000.0).min(1.0) * (std::f64::consts::TAU * n / 600.0).cos();
                expected.step(10.0 * *x);
            }
            let pass = i >= 750 && i != 753;
            let output = e.process(&mut a, 128, Main::Observable, i == 753);
            assert_eq!(
                output,
                if pass {
                    Output::Candidate
                } else {
                    Output::Silence
                }
            );
            if i == 754 {
                // Rejection replaces only the forwarded trajectory with zeros.
                assert!(e.reject_candidate(e.boundary()));
                a[4].fill(0.0);
            }
            for &x in &a[4] {
                actual.step(10.0 * x);
            }
            let history = &e.history[2].excursion;
            assert!((history.candidate.s[2] * 1000.0 - expected.z[0]).abs() < 1e-7);
            assert!((history.forwarded.s[2] * 1000.0 - actual.z[0]).abs() < 1e-7);
        }
        e.interrupt();
        for i in 0..=751 {
            a[4].fill(0.01);
            let output = e.process(&mut a, 128, Main::Observable, false);
            assert_eq!(e.observation().ready(), i == 750);
            assert_eq!(
                output,
                if i == 751 {
                    Output::Candidate
                } else {
                    Output::Silence
                }
            );
        }
    }

    #[test]
    fn full_precision_json_preserves_the_sealed_model() {
        let mut m = pack();
        // This change in compliance affects only two of the reference words.
        m["si"]["cms_m_per_n"] = json!(0.0009999999999998923);
        m["coefficient_words"][2] = json!("3fe2d799b330b7c3");
        m["coefficient_words"][5] = json!("c0087eae35bf554a");
        let parsed: Pack = serde_json::from_str(&m.to_string()).unwrap();
        Model::compile(&parsed, "sub_a", 48000, 256).unwrap();
    }

    #[test]
    fn wrong_words_role_rate_and_insufficient_settling_are_rejected() {
        for (path, value) in [
            ("/settle_blocks", json!(1)),
            ("/destination_id", json!("tw_l")),
            ("/sample_rate_hz", json!(96000)),
            ("/limit_mm_one_way", json!(700.0)),
            ("/loading", json!("coupled")),
            ("/coefficient_words/1", json!("bfd8999a57138cd7")),
        ] {
            let mut m = pack();
            *m.pointer_mut(path).unwrap() = value;
            assert!(
                Plan::compile(with_policies(policy(m)), GEOMETRY, CALIBRATION).is_err(),
                "{path}"
            );
        }
        let g = Geometry {
            block: 2,
            ..GEOMETRY
        };
        assert!(Plan::compile(with_policies(policy(pack())), g, CALIBRATION).is_err());
    }
    #[test]
    fn tiny_gain_preserves_the_first_excursion_crossing() {
        let mut m = pack();
        let gain = 6.0e-306_f64;
        let sample = 1.0 / 1024.0;
        let margin = 1.0e-315_f64;
        let bd = f64::from_bits(
            u64::from_str_radix(m["coefficient_words"][11].as_str().unwrap(), 16).unwrap(),
        );
        let volts = gain * sample;
        let displacement = 1000.0 * (bd * volts);
        assert!(volts.is_subnormal() && displacement.is_subnormal());
        let edge = displacement + margin;
        m["volts_peak_per_fs"] = json!(gain);
        m["terminal_peak_bound_v"] = json!(volts);
        m["validated_error_mm"] = json!(0.0);
        m["error_margin_mm"] = json!(margin);
        for (limit, crosses) in [(edge, true), (edge.next_up(), false)] {
            m["limit_mm_one_way"] = json!(limit);

            for sign in [-1.0, 1.0] {
                let mut e = engine(policy(m.clone()), GEOMETRY, Context::PreRelease);
                let mut a = vec![vec![0.0; 256]; 24];
                a[4][255] = sign * sample;
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
                assert_eq!(
                    e.fault().map(|t| (t.reason, t.frame)),
                    crosses.then_some((Reason::Excursion, 255))
                );
            }
        }
    }
}
