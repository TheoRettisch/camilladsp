//! Device-free final candidate assessment. All signal arithmetic is binary64.
mod excursion;
mod lifted;
mod plan;
mod policy;
mod tweeter_lf;

pub use excursion::Pack;
pub use plan::{Geometry, Id, Instance, Parameters, Plan, Revision, Role, Signal, Target};
pub use tweeter_lf::Measurement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Reason {
    Peak = 1,
    Nonfinite = 2,
    Coverage = 3,
    Rms = 4,
    ShortPower = 5,
    LongPower = 6,
    Tone = 7,
    DcFrozen = 8,
    Numeric = 9,
    PositiveDc = 10,
    NegativeDc = 11,
    TweeterLf = 12,
    Excursion = 13,
    ModelDomain = 14,
}

impl Reason {
    // Encode DC polarity in the durable reason word so other faults can never
    // acquire a polarity. Both signs share one policy slot and tie rank.
    pub fn polarity(self) -> Option<i8> {
        match self {
            Self::PositiveDc => Some(1),
            Self::NegativeDc => Some(-1),
            _ => None,
        }
    }

    fn policy_slot(self) -> usize {
        match self {
            Self::NegativeDc => Self::PositiveDc as usize,
            Self::ModelDomain => Self::Excursion as usize,
            _ => self as usize,
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::Peak => "peak",
            Self::Nonfinite => "nonfinite",
            Self::Coverage => "coverage",
            Self::Rms => "rms",
            Self::ShortPower => "short_power",
            Self::LongPower => "long_power",
            Self::Tone => "crest_tone",
            Self::DcFrozen => "frozen",
            Self::Numeric => "numeric",
            Self::TweeterLf => "tweeter_lf",
            Self::Excursion => "excursion",
            Self::ModelDomain => "model_domain",
            Self::PositiveDc | Self::NegativeDc => "signed_dc",
        }
    }
}

/// Frame offsets are zero-based for instantaneous faults and exclusive ends
/// for block policies. Origin identifies the installed plan in this engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub generation: u64,
    pub origin: u64,
    pub reason: Reason,
    pub lane: Option<usize>,
    pub frame: u64,
    pub policy: Id,
    pub destination: Id,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    PreRelease,
    Normal,
}

/// Visibility of the actual final candidate, independent of downstream hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Main {
    Observable,
    Muted,
    Opening,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub origin: u64,
    pub context: Context,
    pub attempt: u64,
    pub generation: u64,
    pub reset: u64,
    pub floor: u64,
    pub end: u64,
    pub baseline_end: Option<u64>,
    pub required_frames: u64,
    pub main: Main,
    pub veto: bool,
}

impl Observation {
    pub fn healthy_frames(self) -> u64 {
        self.baseline_end.map_or(0, |base| self.end - base)
    }

    /// Applies only to this context and attempt. A new attempt starts at zero.
    pub fn ready(self) -> bool {
        self.healthy_frames() >= self.required_frames
    }

    fn invalidate(&mut self) {
        self.generation += 1;
        self.baseline_end = None;
        self.floor = self.end;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Candidate,
    Silence,
    Discard,
}

#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    peak: f64,
    power: f64,
    signed: Option<policy::CompensatedSum>,
}

#[derive(Default)]
struct History {
    policy: policy::History,
    excursion: excursion::History,
    filter: tweeter_lf::Cascade,
}

// Instantaneous peak/nonfinite evidence wins over coverage. Then compare
// numeric, model and block hazards, in that order, with stable lane and ID ties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    class: u8,
    lane: usize,
    offset: usize,
    kind: usize,
    policy: Id,
    destination: Id,
}

#[derive(Default)]
struct Hazards {
    first: Option<(Rank, Reason)>,
    veto: bool,
}

impl Hazards {
    fn record(&mut self, rank: Rank, reason: Reason) {
        if self.first.is_none_or(|(old, _)| rank < old) {
            self.first = Some((rank, reason));
        }
    }

    fn targeted(&mut self, d: &plan::Destination, offset: usize, reason: Reason, kind: Reason) {
        let numeric = reason == Reason::Numeric;
        self.record(
            Rank {
                class: if numeric {
                    0
                } else if kind == Reason::Excursion {
                    1
                } else {
                    2
                },
                lane: d.lane,
                offset,
                kind: if numeric { 1 } else { kind.policy_slot() },
                policy: d.policies[kind.policy_slot()],
                destination: d.id,
            },
            reason,
        );
    }
}

/// Single-owner detector state. Construction and replacement are off the audio path.
pub struct SignalEngine {
    plan: Plan,
    lanes: Vec<Stats>,
    history: Vec<History>,
    filtered: Vec<Option<f64>>,
    fault_generation: u64,
    fault: Option<Fault>,
    observation: Observation,
    settling: bool,
}

impl SignalEngine {
    pub fn new(plan: Plan, context: Context) -> Self {
        let count = plan.destinations.len();
        Self {
            lanes: vec![Stats::default(); plan.geometry.lanes],
            history: (0..count).map(|_| History::default()).collect(),
            filtered: vec![None; count],
            fault_generation: 0,
            fault: None,
            observation: Observation {
                origin: 1,
                context,
                attempt: 1,
                generation: 1,
                reset: 0,
                floor: 0,
                end: 0,
                baseline_end: None,
                required_frames: plan.required_frames,
                main: Main::Unknown,
                veto: false,
            },
            settling: plan.model_frames > 0,
            plan,
        }
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn fault(&self) -> Option<Fault> {
        self.fault
    }

    pub fn observation(&self) -> Observation {
        self.observation
    }

    /// Start a fresh observation interval without discarding candidate history.
    pub fn begin(&mut self, context: Context) {
        self.observation.context = context;
        self.observation.attempt += 1;
        self.observation.invalidate();
        self.observation.main = Main::Unknown;
        self.observation.veto = false;
    }

    /// A pause or missing span invalidates both model trajectories and all
    /// consecutive windows. Time without observable samples cannot cool a load.
    pub fn interrupt(&mut self) {
        for h in &mut self.history {
            h.policy.break_continuity();
            h.excursion = Default::default();
            h.filter = Default::default();
        }
        self.settling = self.plan.model_frames > 0;
        self.observation.invalidate();
        self.observation.main = Main::Unknown;
        self.observation.veto = false;
    }

    pub fn reset(&mut self, expected: Fault) -> bool {
        if self.fault != Some(expected) {
            return false;
        }
        self.fault = None;
        self.observation.reset += 1;
        self.interrupt();
        for h in &mut self.history {
            h.policy = Default::default();
        }
        true
    }

    /// A compatible edit preserves accumulated heat, including heat that
    /// already violates a newly tightened limit.
    pub fn replace(&mut self, plan: Plan) -> crate::Res<()> {
        if !self.plan.same_binding(&plan) {
            return Err("incompatible histories require explicit inhibited retirement".into());
        }
        self.install_after_retirement(plan);
        Ok(())
    }

    /// Caller must inhibit and retire the old stream first. Keep the original
    /// fault and migrate compatible loads by name even if indices changed.
    pub fn install_after_retirement(&mut self, plan: Plan) {
        let mut next = Self::new(plan, self.observation.context);
        next.fault_generation = self.fault_generation;
        next.fault = self.fault;
        next.observation = Observation {
            origin: self.observation.origin + 1,
            required_frames: next.plan.required_frames,
            ..self.observation
        };
        next.begin(self.observation.context);
        for (i, d) in next.plan.destinations.iter().enumerate() {
            if let Ok(j) = self
                .plan
                .destinations
                .binary_search_by_key(&d.id, |old| old.id)
                && self.plan.same_load(&next.plan, d.id)
            {
                let old = &self.history[j].policy;
                let prior = &self.plan.destinations[j].policy;
                let new = &mut next.history[i].policy;
                if prior.short_step == d.policy.short_step {
                    new.short_power = old.short_power;
                }
                if prior.long_step == d.policy.long_step {
                    new.long_power = old.long_power;
                }
            }
        }
        *self = next;
    }

    fn latch(
        &mut self,
        reason: Reason,
        lane: Option<usize>,
        offset: usize,
        policy: Id,
        destination: Id,
    ) {
        if self.fault.is_none() {
            self.fault_generation += 1;
            self.fault = Some(Fault {
                generation: self.fault_generation,
                origin: self.observation.origin,
                reason,
                lane,
                frame: self.observation.end + offset as u64,
                policy,
                destination,
            });
        }
    }

    fn scan(&mut self, samples: &[Vec<f64>], valid_frames: usize) -> (bool, bool) {
        let g = self.plan.geometry;
        let mut complete = valid_frames == g.block && samples.len() == g.lanes;
        let mut finite = true;
        for (lane, waveform) in samples.iter().take(g.lanes).enumerate() {
            complete &= waveform.len() == g.block;
            let mut stats = Stats::default();
            for (offset, &sample) in waveform.iter().take(g.block).enumerate() {
                stats.peak = stats.peak.max(sample.abs());
                stats.power += lifted::square(sample);
                if !sample.is_finite() {
                    finite = false;
                    self.latch(
                        Reason::Nonfinite,
                        Some(lane),
                        offset,
                        Id::default(),
                        Id::default(),
                    );
                } else if self.fault.is_none() && sample.abs() >= self.plan.peak_floor[lane] {
                    let (policy, dest) = self
                        .plan
                        .destinations
                        .iter()
                        .filter(|d| d.lane == lane && d.peak.is_some_and(|p| sample.abs() >= p))
                        .map(|d| (d.policies[Reason::Peak as usize], d.id))
                        .min()
                        .unwrap();
                    self.latch(Reason::Peak, Some(lane), offset, policy, dest);
                }
            }
            stats.power /= g.block as f64;
            self.lanes[lane] = stats;
        }
        if !complete {
            self.latch(Reason::Coverage, None, 0, Id::default(), Id::default());
        }
        (complete, finite)
    }

    fn assess(&mut self, samples: &[Vec<f64>], observable: bool) -> bool {
        let block = self.plan.geometry.block;
        let pre = self.observation.context == Context::PreRelease;
        let mut hazards = Hazards::default();
        for (lane, stats) in self.lanes.iter().enumerate() {
            if !stats.power.is_finite() {
                hazards.record(
                    Rank {
                        class: 0,
                        lane,
                        offset: block,
                        kind: 0,
                        policy: Id::default(),
                        destination: Id::default(),
                    },
                    Reason::Numeric,
                );
            }
        }
        for (i, d) in self.plan.destinations.iter().enumerate() {
            let waveform = &samples[d.lane];
            let stats = &mut self.lanes[d.lane];
            let h = &mut self.history[i];
            if let Some(model) = d.model
                && let Some((reason, offset)) = model.assess(&mut h.excursion, waveform)
            {
                hazards.targeted(d, offset, reason, Reason::Excursion);
            }
            if !stats.power.is_finite() {
                continue;
            }
            let mut result = d.policy.assess(
                &mut h.policy,
                waveform,
                stats.peak,
                stats.power,
                pre,
                observable,
            );
            if let Some(dc) = d.policy.signed_dc {
                let sum = stats
                    .signed
                    .get_or_insert_with(|| policy::CompensatedSum::block(waveform));
                let bias = dc.observe(&mut h.policy.signed_dc, *sum, pre);
                result.reason = result.reason.or(bias.reason);
                result.veto |= bias.veto;
            }
            hazards.veto |= result.veto;
            if let Some(reason) = result.reason {
                let kind = if reason == Reason::Numeric {
                    Reason::DcFrozen
                } else {
                    reason
                };
                hazards.targeted(d, block, reason, kind);
            }
            if let Some(lf) = d.policy.tweeter_lf {
                // Destinations are visited in compilation order. The first
                // user of this lane and corner owns the measurement state.
                if lf.source == i {
                    self.filtered[i] = h.filter.block_power(&lf.measurement.coefficients, waveform);
                }
                let result = lf.observe(&mut h.policy.lf_window, self.filtered[lf.source], pre);
                hazards.veto |= result.veto;
                if let Some(reason) = result.reason {
                    hazards.targeted(d, block, reason, Reason::TweeterLf);
                }
            }
        }
        if let Some((rank, reason)) = hazards.first {
            self.latch(
                reason,
                Some(rank.lane),
                rank.offset,
                rank.policy,
                rank.destination,
            );
        }
        hazards.veto
    }

    /// Assess a complete planar binary64 candidate. The caller supplies its
    /// forwarding decision for this block. A hold always produces zeros,
    /// even after readiness. Discard malformed input without advancing time.
    /// The caller must report any subsequent loss of continuity via interrupt.
    #[must_use]
    pub fn process(
        &mut self,
        samples: &mut [Vec<f64>],
        valid_frames: usize,
        main: Main,
        held: bool,
    ) -> Output {
        let (complete, finite) = self.scan(samples, valid_frames);
        if !complete {
            self.interrupt();
            return Output::Discard;
        }
        let block = self.plan.geometry.block;
        let observable = main == Main::Observable;
        let veto = if finite {
            self.assess(samples, observable)
        } else {
            self.interrupt();
            false
        };
        let end = self.observation.end + block as u64;
        let obs = &mut self.observation;
        obs.main = main;
        obs.veto = veto;
        if !observable || veto || self.fault.is_some() {
            obs.invalidate();
        } else {
            obs.baseline_end.get_or_insert(end);
        }
        if self.settling
            && obs
                .baseline_end
                .is_some_and(|base| end - base >= self.plan.model_frames)
        {
            self.settling = false;
        }
        let pre = obs.context == Context::PreRelease;
        let ready = obs
            .baseline_end
            .is_some_and(|base| end - base >= obs.required_frames);
        let masked = held || self.fault.is_some() || self.settling || (pre && !ready);
        if finite {
            let mut failures = Hazards::default();
            for (d, h) in self.plan.destinations.iter().zip(&mut self.history) {
                if let Some(model) = d.model
                    && let Some(offset) = model.commit(&mut h.excursion, masked, block)
                {
                    failures.targeted(d, offset, Reason::Numeric, Reason::Excursion);
                }
            }
            if let Some((rank, reason)) = failures.first {
                self.latch(
                    reason,
                    Some(rank.lane),
                    rank.offset,
                    rank.policy,
                    rank.destination,
                );
                self.observation.invalidate();
            }
        }
        self.observation.end = end;
        if masked {
            for lane in samples {
                lane.fill(0.0);
            }
            Output::Silence
        } else {
            Output::Candidate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    pub(super) const GEOMETRY: Geometry = Geometry {
        rate: 48000,
        block: 256,
        lanes: 24,
    };

    pub(super) fn parameters(split: bool) -> Parameters {
        let yaml = if split {
            include_str!("../testdata/protection-split.yml")
        } else {
            include_str!("../testdata/protection-parity.yml")
        };
        let graph: Value = yaml_serde::from_str(yaml).unwrap();
        let mut p = graph["processors"]["protection"]["parameters"].clone();
        for key in ["activity", "routing_sha256"] {
            p.as_object_mut().unwrap().remove(key);
        }
        serde_json::from_value(p).unwrap()
    }

    pub(super) fn with_policies(policies: Value) -> Parameters {
        let mut p = parameters(false);
        p.policies = serde_json::from_value(policies).unwrap();
        p
    }

    pub(super) fn engine(policies: Value, geometry: Geometry, context: Context) -> SignalEngine {
        SignalEngine::new(
            with_policies(policies)
                .compile(geometry, Revision::Corrected)
                .unwrap(),
            context,
        )
    }

    #[test]
    fn coverage_checks_all_lanes_and_preserves_available_instantaneous_evidence() {
        for (split, lane, bad, reason, offset) in [
            (true, 5, 0.8, Reason::Peak, 37),
            (false, 23, f64::INFINITY, Reason::Nonfinite, 37),
            (false, 23, f64::MAX, Reason::Numeric, 256),
            (false, 23, 0.0, Reason::Coverage, 0),
        ] {
            let plan = parameters(split)
                .compile(GEOMETRY, Revision::Corrected)
                .unwrap();
            let mut e = SignalEngine::new(plan, Context::Normal);
            let mut a = vec![vec![0.01; 256]; 24];
            a[lane][37] = bad;
            if split {
                a[9].clear();
            }
            let valid = if reason == Reason::Coverage { 255 } else { 256 };
            let output = e.process(&mut a, valid, Main::Observable, false);
            if split || valid != 256 {
                assert_eq!(output, Output::Discard);
                assert_eq!(e.observation().end, 0);
            } else {
                assert_eq!(output, Output::Silence);
                assert!(a.iter().flatten().all(|&x| x == 0.0));
            }
            let mut healthy = vec![vec![0.02; 256]; 24];
            assert_eq!(
                e.process(&mut healthy, 256, Main::Observable, false),
                Output::Silence
            );
            let f = e.fault().unwrap();
            assert_eq!((f.reason, f.frame), (reason, offset));
            assert_eq!(f.lane, (reason != Reason::Coverage).then_some(lane));
            assert_eq!(f.destination.text(), split.then_some("sub_b"));
            assert!(!e.observation().ready());
        }
    }

    #[test]
    fn peak_selects_first_eligible_load_then_breaks_ties_by_policy_and_destination() {
        for (x, expected) in [(0.6, "sub_a"), (0.9, "sub_b")] {
            let mut e = engine(
                json!({
                    "z":{"kind":"peak","targets":["sub_a"],"limit_dbfs":-6.0},
                    "a":{"kind":"peak","targets":["sub_b"],"limit_dbfs":-3.0}
                }),
                GEOMETRY,
                Context::Normal,
            );
            let mut a = vec![vec![0.0; 256]; 24];
            a[4][7] = x;
            a[4][8] = 1.0;
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            let f = e.fault().unwrap();
            assert_eq!((f.destination.text(), f.frame), (Some(expected), 7));
        }
    }

    // Shared with the two archived guards. Pass only final samples, policy
    // definitions and treatment, without running a graph or opening a device.
    fn cases(mut run: impl FnMut(&str, usize, Value, usize, bool, Vec<f64>)) {
        for rate in [44100, 48000] {
            let mut a = vec![0.0; 256];
            a[7] = 1.0;
            run(
                "peak",
                rate,
                json!({"p":{"kind":"peak","targets":["sub_a","sub_b"],"limit_dbfs":0.0}}),
                4,
                false,
                a.clone(),
            );
            a[7] = f64::NAN;
            let peak = json!({"p":{"kind":"peak","targets":["tw_l"],"limit_dbfs":0.0}});
            run("nonfinite", rate, peak.clone(), 23, false, a.clone());
            a[7] = f64::MAX;
            run("numeric", rate, peak, 23, false, a);
            run(
                "rms",
                rate,
                json!({"r":{"kind":"rms","targets":["mid_l"],"limit_dbfs":-12.0,"hold_s":0.011}}),
                2,
                false,
                vec![0.3; 768],
            );
            run(
                "tone",
                rate,
                json!({"t":{"kind":"crest_tone","targets":["tw_l"],"min_rms_dbfs":-12.0,"max_crest_db":1.0,"hold_s":0.011}}),
                0,
                false,
                [0.3, -0.3].repeat(384),
            );
            run(
                "frozen",
                rate,
                json!({"f":{"kind":"frozen","targets":["tw_l"],"floor_dbfs":-70.0,"crest_tolerance_db":0.25,"quantum_db":0.05,"hold_s":0.011}}),
                0,
                false,
                vec![0.2; 1024],
            );
            run(
                "dc",
                rate,
                json!({"d":{"kind":"signed_dc","targets":["sub_a"],"limit_fs":0.125,"window_blocks":64,"same_sign_windows":2}}),
                4,
                true,
                vec![-0.125; 128 * 256],
            );
            for (name, start) in [("early", 0), ("late", 253)] {
                let mut a = vec![0.0; 256];
                a[start..start + 3].copy_from_slice(&[0.9, -0.9, 0.9]);
                run(
                    name,
                    rate,
                    json!({"s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.005}}),
                    0,
                    false,
                    a.clone(),
                );
                run(
                    if start == 0 {
                        "long_early"
                    } else {
                        "long_late"
                    },
                    rate,
                    json!({
                        "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-6.0,"tau_s":0.002},
                        "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.005}
                    }),
                    0,
                    false,
                    a,
                );
            }
            run(
                "pre",
                rate,
                json!({"s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.01}}),
                0,
                true,
                vec![0.11; 512],
            );
            let lf = json!({"lf":{"kind":"tweeter_lf","targets":["tw_l"],"expected_highpass_hz":3000.0,"limit_dbfs":-24.0,"energy_blocks":8,"hold_blocks":6}});
            run("lf_step", rate, lf.clone(), 0, true, vec![0.1; 13 * 256]);
            let hz = if rate == 44100 { 15.0 } else { 20.0 };
            for (name, amplitude, phase) in [
                ("ripple", 0.092, 0.0),
                ("phase", 0.092, std::f64::consts::FRAC_PI_4),
                ("control", 0.087, 0.0),
            ] {
                if rate == 44100 && name != "ripple" {
                    continue;
                }
                let mut a = vec![0.0; 23 * 256];
                let omega = std::f64::consts::TAU * hz / rate as f64;
                a.extend((0..83 * 256).map(|i| amplitude * (omega * i as f64 + phase).sin()));
                run(name, rate, lf.clone(), 0, false, a);
            }
        }
        let model: Value =
            serde_json::from_str(include_str!("../testdata/excursion-sub-b.json")).unwrap();
        let mut primary: Value =
            serde_json::from_str(include_str!("../testdata/excursion-model.json")).unwrap();
        let travel = json!({
            "primary":{"kind":"excursion","targets":["sub_a"],"model":primary},
            "x":{"kind":"excursion","targets":["sub_b"],"model":model}
        });
        run("travel", 48000, travel.clone(), 4, true, vec![0.45; 256]);
        let mut a = vec![0.0; 256];
        a[37] = 0.6;
        run("domain", 48000, travel, 4, true, a);
        primary["limit_mm_one_way"] = json!(2.4);
        let mut transition = vec![-0.4; 96000];
        transition.extend([1.0; 256]);
        run(
            "transition",
            48000,
            json!({"x":{"kind":"excursion","targets":["sub_a"],"model":primary}}),
            4,
            true,
            transition,
        );
    }

    fn heat(e: &SignalEngine) -> (f64, f64) {
        let i = e
            .plan
            .destinations
            .iter()
            .position(|d| d.id.text() == Some("tw_l"))
            .unwrap();
        let h = &e.history[i].policy;
        (h.short_power, h.long_power)
    }

    #[test]
    fn detector_replay() {
        for revision in [Revision::Historical, Revision::Corrected] {
            let corrected = revision == Revision::Corrected;
            cases(|name, rate, policies, lane, pre, input| {
                let plan = with_policies(policies)
                    .compile(Geometry { rate, ..GEOMETRY }, revision)
                    .unwrap();
                let mut e = SignalEngine::new(
                    plan,
                    if pre {
                        Context::PreRelease
                    } else {
                        Context::Normal
                    },
                );
                let mut a = vec![vec![0.0; 256]; 24];
                let mut veto = None;
                for samples in input.chunks_exact(256) {
                    a[lane].copy_from_slice(samples);
                    let output = e.process(&mut a, 256, Main::Observable, pre);
                    if e.observation().veto {
                        veto.get_or_insert(e.observation().end);
                    }
                    if pre || e.fault().is_some() {
                        assert_eq!(output, Output::Silence);
                        assert!(a.iter().flatten().all(|&x| x == 0.0));
                    } else {
                        assert_eq!(output, Output::Candidate);
                        assert!(
                            a[lane]
                                .iter()
                                .zip(samples)
                                .all(|(a, b)| a.to_bits() == b.to_bits())
                        );
                    }
                    if e.fault().is_some() {
                        break;
                    }
                }
                let trip = e.fault();
                let result = trip.as_ref().map(|t| {
                    (
                        t.reason,
                        t.lane,
                        t.frame,
                        t.policy.text(),
                        t.destination.text(),
                    )
                });
                let (short_heat, long_heat) = heat(&e);
                println!(
                    "TRACE {corrected} {rate} {name} {result:?} {veto:?} {:x} {:x}",
                    short_heat.to_bits(),
                    long_heat.to_bits()
                );
                // Eleven milliseconds first fit in two or three complete blocks.
                let hold = if rate == 44100 { 512 } else { 768 };
                let expected = match name {
                    "peak" => Some((Reason::Peak, 7, Some("p"), Some("sub_a"))),
                    "nonfinite" => Some((Reason::Nonfinite, 7, None, None)),
                    "numeric" => Some((Reason::Numeric, 256, None, None)),
                    "rms" => Some((Reason::Rms, hold, Some("r"), Some("mid_l"))),
                    "tone" => Some((Reason::Tone, hold, Some("t"), Some("tw_l"))),
                    "frozen" => Some((Reason::DcFrozen, hold + 256, Some("f"), Some("tw_l"))),
                    "dc" => Some((Reason::NegativeDc, 32768, Some("d"), Some("sub_a"))),
                    "early" | "late" | "long_early" | "long_late" => {
                        let tau = rate as f64 * 0.005;
                        let maximum = 0.81 * (1.0 - (-3.0 / tau).exp());
                        let end = if corrected {
                            maximum
                                * (if name.ends_with("early") {
                                    -253.0 / tau
                                } else {
                                    0.0
                                })
                                .exp()
                        } else {
                            2.43 / 256.0 * (1.0 - (-256.0 / tau).exp())
                        };
                        let long = name.starts_with("long");
                        assert!(((if long { long_heat } else { short_heat }) - end).abs() < 1e-14);
                        corrected.then_some(if long {
                            (Reason::LongPower, 256, Some("l"), Some("tw_l"))
                        } else {
                            (Reason::ShortPower, 256, Some("s"), Some("tw_l"))
                        })
                    }
                    "pre" => Some((Reason::ShortPower, 512, Some("s"), Some("tw_l"))),
                    "lf_step" => Some((Reason::TweeterLf, 3328, Some("lf"), Some("tw_l"))),
                    "domain" => Some((Reason::ModelDomain, 37, Some("x"), Some("sub_b"))),
                    "transition" => Some((
                        Reason::Excursion,
                        excursion::tests::transition_crossing(),
                        Some("x"),
                        Some("sub_a"),
                    )),
                    "travel" => Some((
                        Reason::Excursion,
                        excursion::tests::first_crossing(),
                        Some("x"),
                        Some("sub_b"),
                    )),
                    "ripple" | "phase" | "control" => {
                        tweeter_lf::tests::first_crossing(&input, rate, corrected)
                            .map(|frame| (Reason::TweeterLf, frame, Some("lf"), Some("tw_l")))
                    }
                    _ => unreachable!(),
                };
                assert_eq!(
                    result,
                    expected.map(|(r, f, p, d)| (r, Some(lane), f, p, d)),
                    "{rate} {name}"
                );
                assert_eq!(
                    veto,
                    match name {
                        "dc" => Some(16384),
                        "pre" => Some(256),
                        "lf_step" => Some(2048),
                        _ => None,
                    }
                );
            });
        }
    }

    #[test]
    fn held_observation_restarts_after_a_marginal_veto_or_invisible_main() {
        let g = Geometry {
            lanes: 5,
            ..GEOMETRY
        };
        let mut e = engine(
            json!({"s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.1}}),
            g,
            Context::Normal,
        );
        let mut a = vec![vec![0.0; 256]; 5];
        let n = 38;
        for _ in 0..=n {
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Candidate
            );
        }
        let normal = e.observation();
        assert!(normal.ready());
        e.begin(Context::PreRelease);
        assert!(e.observation().attempt > normal.attempt && !e.observation().ready());
        let overload = 10f64.powf((-20.0 + 0.01) / 20.0);
        for _ in 0..=n {
            a[0].fill(overload);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert!(e.observation().veto && !e.observation().ready());
        }
        assert!(e.fault().is_none());
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(e.observation().healthy_frames(), 0);
        for main in [Main::Muted, Main::Opening, Main::Unknown, Main::Observable] {
            for i in 1..=n {
                a[0].fill(0.001);
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
                assert_eq!(e.observation().healthy_frames(), i * 256);
                assert_eq!(e.observation().ready(), i == n);
                assert_eq!(a[0][0], 0.0);
            }
            let previous = e.observation();
            if main == Main::Observable {
                a[0].fill(overload);
            }
            // The very block requested for forwarding can still veto.
            assert_eq!(e.process(&mut a, 256, main, false), Output::Silence);
            assert_eq!(e.observation().veto, main == Main::Observable);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            let restored = e.observation();
            assert!(restored.generation > previous.generation && !restored.veto);
            assert_eq!(restored.baseline_end, Some(restored.end));
        }
    }

    #[test]
    fn heat_survives_mask_pause_and_edits_and_fault_survives_retirement() {
        let plan = |db: f64, tau: f64| {
            with_policies(json!({
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":db,"tau_s":tau},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-40.0,"tau_s":10.0}
            }))
            .compile(GEOMETRY, Revision::Corrected)
            .unwrap()
        };
        let mut e = SignalEngine::new(plan(-3.0, 0.01), Context::PreRelease);
        let mut a = vec![vec![0.0; 256]; 24];
        a[0][0] = 0.5;
        assert_eq!(e.process(&mut a, 256, Main::Muted, true), Output::Silence);
        let before = heat(&e);
        assert!((before.0 - 0.25 * (1.0 - (-1.0_f64 / 192.0).exp())).abs() < 1e-14);
        assert!((before.1 - 0.25 * (1.0 - (-1.0_f64 / 480000.0).exp())).abs() < 1e-14);
        for main in [Main::Muted, Main::Opening, Main::Unknown] {
            assert_eq!(e.process(&mut a, 256, main, true), Output::Silence);
            assert_eq!(heat(&e), before);
        }
        e.interrupt();
        assert!(e.replace(plan(-3.0, 0.02)).is_err());
        assert_eq!(heat(&e), before);
        e.replace(plan(-30.0, 0.01)).unwrap();
        assert_eq!(heat(&e), before);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let first = e.fault().unwrap();
        assert_eq!(
            (first.origin, first.reason, first.frame),
            (e.observation().origin, Reason::ShortPower, 1280)
        );
        a[0].fill(0.4);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert!(heat(&e).0 > before.0);
        e.replace(plan(-3.0, 0.01)).unwrap();
        let long = heat(&e).1;
        // Move the load to a new history index without losing its compatible accumulator.
        let mut edited = plan(-30.0, 0.02).parameters().clone();
        edited.destinations.insert("another".into(), "bass".into());
        e.install_after_retirement(edited.compile(GEOMETRY, Revision::Corrected).unwrap());
        assert_eq!(heat(&e), (0.0, long));
        assert_eq!(e.fault(), Some(first));
        assert!(e.reset(first));
        assert_eq!(heat(&e), (0.0, 0.0));
        assert_eq!((e.observation().reset, e.observation().floor), (1, 1536));
        a[0].fill(0.4);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        let second = e.fault().unwrap();
        assert_eq!(
            (second.generation, second.origin, second.frame),
            (first.generation + 1, first.origin + 2, 1792)
        );
        assert!(!e.reset(first));
        assert_eq!(e.fault(), Some(second));
    }
}
