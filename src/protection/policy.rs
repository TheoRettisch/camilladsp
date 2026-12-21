//! Fixed-size sample statistics and audio-time policy, owned by the guard.

use super::{Block, Delivery, Reason, Revision, Stats, incident::Trace, lifted};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Power {
    pub short: f64,
    pub long: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct History {
    pub power: Power,
    pub(super) preview: Option<Power>,
    rms_frames: u64,
    tone_frames: u64,
    dc_frames: u64,
    signature: Option<(f64, f64)>,
    pub(super) signed_dc: DcWindow,
    pub(super) lf_window: super::tweeter_lf::EnergyWindow,
}

impl History {
    pub fn break_continuity(&mut self) {
        *self = Self {
            power: self.power,
            ..Self::default()
        };
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Policy {
    pub(super) signed_dc: Option<SignedDc>,
    pub(super) tweeter_lf: Option<super::tweeter_lf::TweeterLf>,
    pub(super) rms_limit: Option<f64>,
    pub(super) short_limit: Option<f64>,
    pub(super) long_limit: Option<f64>,
    pub(super) tone_limit: Option<f64>,
    pub(super) rms_frames: u64,
    pub(super) tone_frames: u64,
    pub(super) dc_frames: u64,
    pub(super) short_step: PowerStep,
    pub(super) prearm_step: PowerStep,
    pub(super) long_step: PowerStep,
    pub(super) tone_crest: f64,
    pub(super) dc_tolerance: f64,
    pub(super) epsilon: f64,
    pub(super) freeze_floor: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CompensatedSum {
    sum: f64,
    correction: f64,
}

impl CompensatedSum {
    fn add(&mut self, x: f64) {
        // Neumaier summation retains small residuals even across cancellation.
        let next = self.sum + x;
        self.correction += if self.sum.abs() >= x.abs() {
            (self.sum - next) + x
        } else {
            (x - next) + self.sum
        };
        self.sum = next;
    }

    pub fn block(samples: &[f64]) -> Self {
        let mut total = Self::default();
        for &x in samples {
            total.add(x);
        }
        total
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SignedDc {
    pub limit_fs: f64,
    pub window_blocks: u8,
    pub frames: usize,
    pub same_sign_windows: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DcWindow {
    total: CompensatedSum,
    blocks: u8,
    // Sign and length of the last run of completed, above-limit means.
    run: i8,
}

impl DcWindow {
    pub fn completed(&self) -> bool {
        self.blocks == 0
    }
}

impl SignedDc {
    pub fn observe(
        &self,
        window: &mut DcWindow,
        block: CompensatedSum,
        prearm: bool,
    ) -> Assessment {
        // The caller has checked finite lane sum-of-squares. This bounds every
        // sample by sqrt(f64::MAX), far below overflow even over 192 blocks.
        window.total.add(block.sum);
        window.total.add(block.correction);
        window.blocks += 1;
        let mut reason = None;
        if window.blocks == self.window_blocks {
            let frames = self.frames as f64;
            // Normalize the high/low pair after cancellation. Compare the signed
            // sum with ±limit*N using a fused difference: rounding the mean (or
            // the scaled threshold) first can miss equality at non-power-of-two N.
            let mut total = CompensatedSum::default();
            total.add(window.total.sum);
            total.add(window.total.correction);
            let above = (-self.limit_fs).mul_add(frames, total.sum) + total.correction >= 0.0;
            let below = self.limit_fs.mul_add(frames, total.sum) + total.correction <= 0.0;
            window.total = CompensatedSum::default();
            window.blocks = 0;
            let k = self.same_sign_windows as i8;
            window.run = if above {
                (window.run.max(0) + 1).min(k)
            } else if below {
                (window.run.min(0) - 1).max(-k)
            } else {
                0
            };
            if window.run == k {
                reason = Some(Reason::PositiveDc);
            } else if window.run == -k {
                reason = Some(Reason::NegativeDc);
            }
        }
        Assessment {
            reason,
            veto: prearm && window.run != 0,
        }
    }
}

pub(super) struct Assessment {
    pub reason: Option<Reason>,
    pub veto: bool,
}

fn consecutive(block: usize, total: &mut u64, condition: bool, limit: u64) -> bool {
    *total = if condition {
        total.saturating_add(block as u64).min(limit)
    } else {
        0
    };
    condition && *total >= limit
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PowerStep {
    pub tau: f64,
    pub per_block: bool,
    pub gain: f64,
    pub decay: f64,
}

struct Exposure<'a> {
    state: &'a mut f64,
    step: PowerStep,
}

impl PowerStep {
    fn update(self, state: &mut f64, power: f64, observable: bool) {
        if !observable && power <= *state {
            return;
        }
        // Use the smaller weight directly. Computing it by subtraction
        // loses the charge for long taus or the decay for sub-frame taus.
        *state = if self.per_block {
            *state + self.gain * (power - *state)
        } else if self.gain <= 0.5 {
            *state + lifted::product(self.gain, power - *state)
        } else {
            power + lifted::product(self.decay, *state - power)
        };
    }

    // Include both incoming values and every update. The lane sum of
    // squares is finite, so each step interpolates between finite powers.
    fn observe(
        self,
        candidate: &mut f64,
        mut exposure: Option<Exposure<'_>>,
        samples: &[f64],
        mean: f64,
        block: &Block,
        limit: f64,
    ) -> Trace {
        // V1/V2 replay charged held samples at the candidate time constant.
        let replay = block.revision != Revision::SeparatePower;
        let update = match block.delivery {
            Delivery::VerifiedOff => false,
            Delivery::Held => replay || !block.observable,
            Delivery::Unheld => true,
        };
        let mut trace = Trace::default();
        let mut check = |candidate: f64, exposure: &Option<Exposure<'_>>| {
            let speaker = exposure.as_ref().is_some_and(|e| *e.state >= limit);
            if replay {
                trace.observe(samples.len(), candidate >= limit || speaker);
            } else {
                trace.observe_pair(samples.len(), candidate >= limit, speaker);
            }
        };
        check(*candidate, &exposure);
        let mut advance = |power| {
            self.update(candidate, power, block.observable);
            if update && let Some(e) = &mut exposure {
                e.step.update(e.state, power, block.observable);
            }
            check(*candidate, &exposure);
        };
        if self.per_block {
            advance(mean);
        } else {
            for &sample in samples {
                advance(lifted::square(sample));
            }
        }
        trace
    }
}

#[derive(Default)]
pub(super) struct Checks {
    pub rms: bool,
    pub short: Trace,
    pub long: Trace,
    pub tone: bool,
    pub frozen: bool,
    pub numeric: bool,
    pub veto: bool,
}

impl Policy {
    pub fn assess(&self, h: &mut History, samples: &[f64], stats: &Stats, block: &Block) -> Checks {
        // The engine has already checked the full lane sum of squares.
        let (q, peak) = (stats.power, stats.peak);
        // Candidate assessment can use accelerated short power.
        // Speaker exposure uses normal constants, even on the opening block.
        let short = if block.pre {
            self.prearm_step
        } else {
            self.short_step
        };
        // Earlier revisions shared one estimate (including cooling) until
        // a verified-off preview first split the two trajectories.
        let (candidate, mut exposure, retained_step) = if block.revision == Revision::SeparatePower
        {
            (
                h.preview.get_or_insert(h.power),
                Some(&mut h.power),
                self.short_step,
            )
        } else if block.delivery == Delivery::VerifiedOff {
            (h.preview.get_or_insert(h.power), None, short)
        } else if let Some(preview) = &mut h.preview {
            (preview, Some(&mut h.power), short)
        } else {
            (&mut h.power, None, short)
        };
        let mut checks = Checks {
            rms: consecutive(
                samples.len(),
                &mut h.rms_frames,
                self.rms_limit.is_some_and(|limit| q >= limit),
                self.rms_frames,
            ),
            veto: block.pre && self.short_limit.is_some_and(|limit| q > limit),
            ..Default::default()
        };
        if let Some(limit) = self.short_limit {
            checks.short = short.observe(
                &mut candidate.short,
                exposure.as_deref_mut().map(|p| Exposure {
                    state: &mut p.short,
                    step: retained_step,
                }),
                samples,
                q,
                block,
                limit,
            );
        }
        if let Some(limit) = self.long_limit {
            checks.long = self.long_step.observe(
                &mut candidate.long,
                exposure.map(|p| Exposure {
                    state: &mut p.long,
                    step: self.long_step,
                }),
                samples,
                q,
                block,
                limit,
            );
        }
        let levels = (q > 0.0
            && (self.tone_limit.is_some_and(|l| q >= l)
                || self.freeze_floor.is_some_and(|l| q > l)))
        .then(|| (20.0 * peak.log10(), 10.0 * q.log10()));
        let (peak_db, rms_db) = levels.unwrap_or((0.0, 0.0));
        let crest = peak_db - rms_db;
        checks.tone = consecutive(
            samples.len(),
            &mut h.tone_frames,
            self.tone_limit.is_some_and(|limit| q >= limit) && crest <= self.tone_crest,
            self.tone_frames,
        );
        let signature = if self.freeze_floor.is_some_and(|l| q > l && peak * peak > l)
            && crest.abs() <= self.dc_tolerance
        {
            Some((
                (peak_db / self.epsilon).round_ties_even(),
                (rms_db / self.epsilon).round_ties_even(),
            ))
        } else {
            None
        };
        if signature.is_some_and(|(a, b)| !a.is_finite() || !b.is_finite()) {
            checks.numeric = true;
            return checks;
        }
        checks.frozen = consecutive(
            samples.len(),
            &mut h.dc_frames,
            signature.is_some() && signature == h.signature,
            self.dc_frames,
        );
        h.signature = signature;
        checks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protection::{
        Context, Geometry, Main, Output, Plan, Revision,
        tests::{CALIBRATION, GEOMETRY, engine, with_policies},
    };
    use serde_json::json;

    fn assess(
        policy: &Policy,
        h: &mut History,
        samples: &[f64],
        peak: f64,
        power: f64,
        pre: bool,
        revision: Revision,
    ) -> Checks {
        let block = Block {
            frames: samples.len(),
            complete: true,
            pre,
            observable: true,
            delivery: Delivery::Unheld,
            revision,
        };
        policy.assess(
            h,
            samples,
            &Stats {
                peak,
                power,
                ..Default::default()
            },
            &block,
        )
    }

    #[test]
    fn short_accelerates_only_during_observation_and_long_has_no_startup_timer() {
        let g = Geometry {
            rate: 96000,
            block: 127,
            lanes: 6,
        };
        for (version, power, lf) in [
            (Revision::Historical, 1, 1),
            (Revision::Corrected, 2, 2),
            (Revision::SeparatePower, 3, 2),
        ] {
            let plan = Plan::compile_revision(
                with_policies(json!({
                    "p":{"kind":"peak","targets":["tw_l"],"limit_dbfs":0.0},
                    "lf":{"kind":"tweeter_lf","targets":["tw_l"],"expected_highpass_hz":3000.0,
                          "limit_dbfs":-20.0,"energy_blocks":4,"hold_blocks":2},
                    "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-10.0,"tau_s":0.1},
                    "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":10.0}
                })),
                g,
                CALIBRATION,
                version,
            )
            .unwrap();
            assert_eq!(plan.required_frames(), 152 * 127);
            let target = |kind| plan.targets().iter().find(|t| t.kind == kind).unwrap();
            assert_eq!(target("peak").version, 1);
            assert_eq!(target("tweeter_lf").version, lf);
            assert_eq!(target("short_power").version, power);
            assert_eq!(target("long_power").version, power);
            assert_eq!(target("short_power").frames, 19200);
            assert_eq!(target("long_power").frames, 0);
            let mut p = plan.destinations[4].policy;
            for pre in [true, false] {
                let mut h = History::default();
                for _ in 0..100 {
                    assess(&p, &mut h, &[0.1; 127], 0.1, 0.01, pre, version);
                }
                let dt = 12700.0 / 96000.0_f64;
                let tau = if pre { 0.04 } else { 0.1 };
                let preview = h.preview.unwrap_or(h.power);
                assert!((preview.short - 0.01 * (1.0 - (-dt / tau).exp())).abs() < 1e-14);
                let retained_tau = if power == 3 { 0.1 } else { tau };
                assert!((h.power.short - 0.01 * (1.0 - (-dt / retained_tau).exp())).abs() < 1e-14);
                assert_eq!(preview.long, h.power.long);
                assert!((h.power.long - 0.01 * (1.0 - (-dt / 10.0).exp())).abs() < 1e-14);
            }
            // A fixed point trips inclusively while the raw veto stays strict.
            p.short_limit = Some(0.0625);
            let mut h = History {
                power: Power {
                    short: 0.0625,
                    ..Default::default()
                },
                ..Default::default()
            };
            let a = assess(&p, &mut h, &[0.25; 127], 0.25, 0.0625, true, version);
            assert_eq!(a.short.first, Some(127));
            assert!(!a.veto);
        }
    }

    #[test]
    fn incoming_heat_can_be_the_maximum_for_a_late_pulse() {
        let p = Plan::compile(
            with_policies(json!({
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-6.0,"tau_s":0.002},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.005}
            })),
            GEOMETRY,
            CALIBRATION,
        )
        .unwrap();
        let mut policy = p.destinations[4].policy;
        let decay = (-1.0_f64 / 240.0).exp();
        for start in [0, 255] {
            let mut samples = [0.0; 256];
            samples[start] = 0.9;
            let mut maximum = 0.0099_f64;
            let mut end = maximum;
            for x in samples {
                end = decay * end + (1.0 - decay) * x * x;
                maximum = maximum.max(end);
            }
            for delta in [-1e-14, 1e-14] {
                policy.long_limit = Some(maximum + delta);
                let mut h = History {
                    power: Power {
                        long: 0.0099,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let a = assess(
                    &policy,
                    &mut h,
                    &samples,
                    0.9,
                    0.81 / 256.0,
                    true,
                    p.revision(),
                );
                assert_eq!(a.long.first, (delta < 0.0).then_some(256));
                assert!((h.power.long - end).abs() < 1e-14);
            }
        }
    }

    #[test]
    fn persistence_restarts_on_miss_or_gap_and_frozen_needs_a_matching_signature() {
        for (kind, policy) in [
            (Reason::Rms, json!({"kind":"rms","limit_dbfs":-12.0})),
            (
                Reason::Tone,
                json!({"kind":"crest_tone","min_rms_dbfs":-12.0,"max_crest_db":1.0}),
            ),
            (
                Reason::DcFrozen,
                json!({"kind":"frozen","floor_dbfs":-70.0,"quantum_db":0.05,"crest_tolerance_db":0.25}),
            ),
        ] {
            let mut p = policy;
            p["targets"] = json!(["tw_l"]);
            p["hold_s"] = json!(0.01);
            let mut e = engine(json!({"policy":p}), GEOMETRY, Context::Normal);
            let mut a = vec![vec![0.0; 256]; 24];
            let frozen = kind == Reason::DcFrozen;
            for x in [0.4, 0.0, 0.4] {
                a[0].fill(x);
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, false),
                    Output::Candidate
                );
            }
            e.interrupt();
            for x in if frozen {
                vec![0.4, 0.4, 0.3, 0.3]
            } else {
                vec![0.4]
            } {
                a[0].fill(x);
                assert_eq!(e.process(&mut a, 256, Main::Muted, false), Output::Silence);
                assert!(e.fault().is_none());
            }
            a[0].fill(if frozen { 0.3 } else { 0.4 });
            assert_eq!(e.process(&mut a, 256, Main::Muted, false), Output::Silence);
            assert_eq!(e.fault().unwrap().reason, kind);
        }
    }

    #[test]
    fn signed_means_preserve_equality_after_cancellation_and_one_ulp_misses() {
        for limit in [0.99, f64::from_bits(1)] {
            let dc = SignedDc {
                limit_fs: limit,
                window_blocks: 65,
                same_sign_windows: 2,
                frames: 65 * 127,
            };
            for sign in [-1.0, 1.0] {
                let mut w = DcWindow::default();
                for b in 0..4 * 65 {
                    let mut a = [sign * limit; 127];
                    if b == 0 || b == 65 {
                        a[0] = sign * limit.next_down();
                    }
                    let r = dc.observe(&mut w, CompensatedSum::block(&a), true);
                    assert_eq!(r.veto, b + 1 >= 3 * 65);
                    assert_eq!(
                        r.reason.and_then(Reason::polarity),
                        (b + 1 == 4 * 65).then_some(sign as i8)
                    );
                }
            }
        }
        let block = CompensatedSum::block(&[1e50, 0.375, -1e50]);
        let dc = SignedDc {
            limit_fs: 0.125,
            window_blocks: 64,
            same_sign_windows: 2,
            frames: 64 * 3,
        };
        let mut w = DcWindow::default();
        for _ in 0..64 {
            dc.observe(&mut w, block, true);
        }
        assert!(dc.observe(&mut w, block, true).veto);
    }

    #[test]
    fn shared_dc_windows_restart_on_interruption_and_resolve_polarity_by_policy() {
        for (fast, expected, dest) in [
            ("a_fast", Reason::NegativeDc, "sub_a"),
            ("z_fast", Reason::PositiveDc, "sub_b"),
        ] {
            let g = Geometry {
                block: 32,
                lanes: 5,
                ..GEOMETRY
            };
            let mut e = engine(
                json!({
                    fast:{"kind":"signed_dc","targets":["sub_a"],"limit_fs":0.125,"window_blocks":64,"same_sign_windows":2},
                    "slow":{"kind":"signed_dc","targets":["sub_b"],"limit_fs":0.125,"window_blocks":96,"same_sign_windows":2}
                }),
                g,
                Context::PreRelease,
            );
            assert_eq!(e.plan().required_frames(), 32 * 96 * 3);
            let mut a = vec![vec![0.0; 32]; 5];
            for _ in 0..96 {
                a[4].fill(0.9);
                assert_eq!(
                    e.process(&mut a, 32, Main::Observable, true),
                    Output::Silence
                );
            }
            e.interrupt();
            for b in 0..192 {
                a[4].fill(match b {
                    0..64 => 0.9,
                    64..96 => -0.95,
                    96..128 => 0.65,
                    _ => -0.125,
                });
                assert_eq!(e.process(&mut a, 32, Main::Muted, true), Output::Silence);
                assert_eq!(e.fault().is_some(), b == 191);
            }
            let t = e.fault().unwrap();
            assert_eq!((t.reason, t.destination.text()), (expected, Some(dest)));
        }
    }
}
