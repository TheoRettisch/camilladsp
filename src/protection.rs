//! Device-free final candidate assessment. All signal arithmetic is binary64.
mod excursion;
mod incident;
mod lifted;
#[cfg(all(test, carmilla_peer))]
mod peer;
mod plan;
mod policy;
mod recovery;
mod tweeter_lf;

use std::sync::atomic::{AtomicU64, Ordering};

pub use camilladsp_schema::protection::{Instance, Pack, Parameters, Role, Signal};
use incident::{Assessment, LoadTrips, Slot, Trace};
pub use incident::{Incident, Violation};
pub use plan::{CalibrationId, DestinationId, Geometry, Plan, PolicyId, Revision, Target};
pub use recovery::{Boundary, CoolingError, RecoveryId, Snapshot, VerifiedOff};
pub use tweeter_lf::Measurement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
struct EngineId(u64);

impl EngineId {
    fn new() -> Self {
        // Only used at construction. No data is published by this counter.
        // Reusing an ID after u64::MAX engine lifetimes would admit stale resets.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(
            NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .expect("exhausted protection engine identities"),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct PlanOrigin(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct FaultGeneration(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct ObservationAttempt(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct ObservationGeneration(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct ResetGeneration(pub u64);

/// A latched trip belongs to one engine lifetime, including across edits
/// and retirement. Origin and generation are local to that engine. Neither
/// identifies a session or authorizes a reset. Frame offsets are zero-based
/// for instantaneous faults and exclusive ends for block policies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Fault {
    engine: EngineId,
    generation: FaultGeneration,
    origin: PlanOrigin,
    pub reason: Reason,
    pub lane: Option<usize>,
    pub frame: u64,
    pub policy: PolicyId,
    pub destination: DestinationId,
}

impl Fault {
    pub fn origin(self) -> PlanOrigin {
        self.origin
    }

    pub fn generation(self) -> FaultGeneration {
        self.generation
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub enum Context {
    PreRelease,
    Normal,
}

/// Visibility of the actual final candidate, independent of downstream hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub enum Main {
    Observable,
    Muted,
    Opening,
    Unknown,
}

/// Read-only snapshot of local evidence for one plan, context and attempt.
/// Readiness never authorizes playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Observation {
    origin: PlanOrigin,
    context: Context,
    attempt: ObservationAttempt,
    generation: ObservationGeneration,
    reset: ResetGeneration,
    floor: u64,
    end: u64,
    baseline_end: Option<u64>,
    required_frames: u64,
    main: Main,
    veto: bool,
}

impl Observation {
    pub fn origin(self) -> PlanOrigin {
        self.origin
    }

    pub fn context(self) -> Context {
        self.context
    }

    pub fn attempt(self) -> ObservationAttempt {
        self.attempt
    }

    pub fn generation(self) -> ObservationGeneration {
        self.generation
    }

    pub fn reset(self) -> ResetGeneration {
        self.reset
    }

    pub fn floor(self) -> u64 {
        self.floor
    }

    pub fn end(self) -> u64 {
        self.end
    }

    pub fn baseline_end(self) -> Option<u64> {
        self.baseline_end
    }

    pub fn required_frames(self) -> u64 {
        self.required_frames
    }

    pub fn main(self) -> Main {
        self.main
    }

    pub fn veto(self) -> bool {
        self.veto
    }

    pub fn healthy_frames(self) -> u64 {
        self.baseline_end.map_or(0, |base| self.end - base)
    }

    /// Applies only to this context and attempt. A new attempt starts at zero.
    pub fn ready(self) -> bool {
        self.healthy_frames() >= self.required_frames
    }

    fn restart_context(self, revision: Revision) -> Context {
        match revision {
            Revision::SeparatePower => Context::PreRelease,
            Revision::Historical | Revision::Corrected => self.context,
        }
    }

    fn invalidate(&mut self, floor: u64) {
        self.generation.0 += 1;
        self.baseline_end = None;
        self.floor = floor;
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
    nonfinite: bool,
    peak: f64,
    power: f64,
    signed: Option<policy::CompensatedSum>,
}

impl Stats {
    fn scan(
        waveform: &[f64],
        block: usize,
        lane: usize,
        errors: &mut [Slot; 2],
        events: &mut Assessment<'_>,
    ) -> Self {
        let mut stats = Stats::default();
        for (offset, &sample) in waveform.iter().take(block).enumerate() {
            if !sample.is_finite() {
                if !stats.nonfinite {
                    events.invalid(&mut errors[0], Reason::Nonfinite, Some(lane), offset);
                    stats.nonfinite = true;
                }
            } else {
                stats.peak = stats.peak.max(sample.abs());
                stats.power += lifted::square(sample);
            }
        }
        stats.power /= block as f64;
        if !stats.power.is_finite() {
            events.invalid(&mut errors[1], Reason::Numeric, Some(lane), block);
        }
        stats
    }
}

#[derive(Default)]
struct History {
    trips: LoadTrips,
    policy: policy::History,
    // A later lane, veto or loss of authority can still reject this block.
    before_drive: policy::Power,
    excursion: excursion::History,
    filter: tweeter_lf::Cascade,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Unheld,
    Held,
    VerifiedOff,
}

struct Block {
    frames: usize,
    complete: bool,
    pre: bool,
    observable: bool,
    delivery: Delivery,
    revision: Revision,
}

impl History {
    fn check(
        &mut self,
        d: &plan::Destination,
        waveform: &[f64],
        stats: &mut Stats,
        block: &Block,
        events: &mut Assessment<'_>,
    ) {
        let trips = &mut self.trips;
        if let Some(limit) = d.peak {
            let mut trace = Trace::default();
            if stats.peak >= limit {
                for (offset, &x) in waveform.iter().take(block.frames).enumerate() {
                    if x.is_finite() {
                        trace.observe(offset, x.abs() >= limit);
                    }
                }
            } else {
                trace.observe(0, false);
            }
            events.targeted(d, trips, Reason::Peak, trace);
        }
        if !block.complete || stats.nonfinite {
            return;
        }
        if let Some(model) = d.model {
            let checks = model.assess(&mut self.excursion, waveform);
            events.targeted(d, trips, Reason::ModelDomain, checks.domain);
            events.targeted(d, trips, Reason::Excursion, checks.travel);
            if let Some(offset) = checks.numeric {
                events.numeric(d, trips, Reason::Excursion, offset);
            }
        }
        if !stats.power.is_finite() {
            return;
        }
        let checks = d.policy.assess(&mut self.policy, waveform, stats, block);
        events.veto |= checks.veto;
        events.targeted(
            d,
            trips,
            Reason::Rms,
            Trace::single(block.frames, checks.rms),
        );
        events.targeted(d, trips, Reason::ShortPower, checks.short);
        events.targeted(d, trips, Reason::LongPower, checks.long);
        events.targeted(
            d,
            trips,
            Reason::Tone,
            Trace::single(block.frames, checks.tone),
        );
        events.targeted(
            d,
            trips,
            Reason::DcFrozen,
            Trace::single(block.frames, checks.frozen),
        );
        if checks.numeric {
            events.numeric(d, trips, Reason::DcFrozen, block.frames);
        }
        if let Some(dc) = d.policy.signed_dc {
            let sum = stats
                .signed
                .get_or_insert_with(|| policy::CompensatedSum::block(waveform));
            let bias = dc.observe(&mut self.policy.signed_dc, *sum, block.pre);
            events.veto |= bias.veto;
            // Only a completed window can clear a previous polarity.
            if self.policy.signed_dc.completed() {
                for reason in [Reason::PositiveDc, Reason::NegativeDc] {
                    events.targeted(
                        d,
                        trips,
                        reason,
                        Trace::single(block.frames, bias.reason == Some(reason)),
                    );
                }
            }
        }
    }
}

/// Single-owner detector state. Construction and replacement are off the audio path.
pub struct SignalEngine {
    id: EngineId,
    plan: Plan,
    lanes: Vec<Stats>,
    history: Vec<History>,
    filtered: Vec<Option<f64>>,
    incident: Incident,
    lane_errors: Vec<[Slot; 2]>,
    coverage: Slot,
    sequence: u64,
    candidate_sequence: Option<u64>,
    recovery: Option<RecoveryId>,
    cooled_until: std::time::Duration,
    observation: Observation,
    settling: bool,
}

impl SignalEngine {
    pub fn new(plan: Plan, context: Context) -> Self {
        Self::with_id(plan, context, EngineId::new())
    }

    fn with_id(plan: Plan, context: Context, id: EngineId) -> Self {
        let count = plan.destinations.len();
        Self {
            id,
            lanes: vec![Stats::default(); plan.geometry.lanes],
            history: (0..count).map(|_| History::default()).collect(),
            filtered: vec![None; count],
            incident: Incident::new(id, &plan),
            lane_errors: vec![Default::default(); plan.geometry.lanes],
            coverage: Slot::default(),
            sequence: 0,
            candidate_sequence: None,
            recovery: None,
            cooled_until: std::time::Duration::ZERO,
            observation: Observation {
                origin: PlanOrigin(1),
                context,
                attempt: ObservationAttempt(1),
                generation: ObservationGeneration(1),
                reset: ResetGeneration(0),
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
        self.incident.primary
    }

    pub fn incident(&self) -> Option<&Incident> {
        self.fault().map(|_| &self.incident)
    }

    pub fn observation(&self) -> Observation {
        self.observation
    }

    /// Start a fresh observation interval without discarding candidate history.
    pub fn begin(&mut self, context: Context) {
        self.sequence += 1;
        self.recovery = None;
        self.incident.invalidate();
        self.observation.context = context;
        self.observation.attempt.0 += 1;
        self.observation.invalidate(self.observation.end);
        self.observation.main = Main::Unknown;
        self.observation.veto = false;
    }

    /// A pause or missing span invalidates both model trajectories and all
    /// consecutive windows. Time without observable samples cannot cool a load.
    pub fn interrupt(&mut self) {
        self.sequence += 1;
        self.recovery = None;
        self.incident.invalidate();
        for h in &mut self.history {
            h.policy.break_continuity();
            h.excursion = Default::default();
            h.filter = Default::default();
        }
        self.settling = self.plan.model_frames > 0;
        self.observation.context = self.observation.restart_context(self.plan.revision);
        self.observation.invalidate(self.observation.end);
        self.observation.main = Main::Unknown;
        self.observation.veto = false;
    }

    /// Replace a plan on an uninterrupted stream, retaining detector history.
    /// Identical plans are a no-op. An edit starts a new evidence interval.
    /// If continuity is uncertain, retire the stream under inhibition and use
    /// [Self::install_after_retirement] instead.
    pub fn replace(&mut self, plan: Plan) -> crate::Res<()> {
        if self.plan.geometry == plan.geometry
            && self.plan.calibration == plan.calibration
            && self.plan.revision == plan.revision
            && self.plan.parameters() == plan.parameters()
        {
            return Ok(());
        }
        if !self.plan.same_binding(&plan) {
            return Err("incompatible histories require explicit inhibited retirement".into());
        }
        self.plan = plan;
        self.observation.origin.0 += 1;
        self.observation.required_frames = self.plan.required_frames;
        self.begin(self.observation.context);
        Ok(())
    }

    /// Assess a complete planar binary64 candidate. Hold through qualification,
    /// then request forwarding on the opening block. Only an accepted opening
    /// starts normal assessment. If forwarding fails, report it immediately
    /// with [Self::reject_candidate]. Report missing spans via [Self::interrupt].
    #[must_use]
    pub fn process(
        &mut self,
        samples: &mut [Vec<f64>],
        valid_frames: usize,
        main: Main,
        held: bool,
    ) -> Output {
        let delivery = if held {
            Delivery::Held
        } else {
            Delivery::Unheld
        };
        let output = self.assess(samples, valid_frames, main, delivery);
        if output == Output::Candidate {
            if self.observation.context == Context::PreRelease
                && self.plan.revision == Revision::SeparatePower
            {
                self.begin(Context::Normal);
            }
            self.candidate_sequence = Some(self.sequence);
        }
        output
    }

    /// Report whole-block rejection before any submission or further processing.
    /// Supply the boundary taken immediately after [Self::process] returned
    /// [Output::Candidate]. Discard the signal and supply only containment zeros.
    /// A stale or unrelated report cannot amend history.
    #[must_use]
    pub fn reject_candidate(&mut self, expected: Boundary) -> bool {
        if self.candidate_sequence != Some(self.sequence) || expected != self.boundary() {
            return false;
        }
        self.reject_drive();
        true
    }

    fn reject_drive(&mut self) {
        self.retain_floor();
        self.begin(Context::PreRelease);
        let block = self.plan.geometry.block;
        let mut events = Assessment::new(
            &mut self.incident,
            self.observation.origin,
            self.observation.end - block as u64,
            false,
        );
        for (d, h) in self.plan.destinations.iter().zip(&mut self.history) {
            if let Some(model) = d.model
                && let Some(offset) = model.reject(&mut h.excursion, block)
            {
                events.numeric(d, &mut h.trips, Reason::Excursion, offset);
            }
        }
    }

    // Keep increases from possible drive without crediting a rejected block
    // with cooling. Never run the detector a second time.
    fn retain_floor(&mut self) {
        for h in &mut self.history {
            let p = &mut h.policy.power;
            p.short = p.short.max(h.before_drive.short);
            p.long = p.long.max(h.before_drive.long);
        }
    }

    fn assess(
        &mut self,
        samples: &mut [Vec<f64>],
        valid_frames: usize,
        main: Main,
        delivery: Delivery,
    ) -> Output {
        self.sequence += 1;
        let g = self.plan.geometry;
        let block = g.block;
        let pre = self.observation.context == Context::PreRelease;
        let observable = main == Main::Observable;
        if !observable {
            self.incident.invalidate();
        }
        let mut current = self.observation;
        let mut events =
            Assessment::new(&mut self.incident, current.origin, current.end, observable);
        let mut complete = valid_frames == block && samples.len() == g.lanes;
        let mut finite = true;
        for (lane, waveform) in samples.iter().take(g.lanes).enumerate() {
            complete &= waveform.len() == block;
            let stats = Stats::scan(
                waveform,
                block,
                lane,
                &mut self.lane_errors[lane],
                &mut events,
            );
            finite &= !stats.nonfinite;
            self.lanes[lane] = stats;
            #[cfg(carmilla_peer)]
            if lane == 11 {
                peer::cut("scan");
            }
        }
        if !complete {
            events.invalid(&mut self.coverage, Reason::Coverage, None, 0);
        }
        let context = Block {
            frames: block,
            complete,
            pre,
            observable,
            delivery,
            revision: self.plan.revision,
        };
        for (i, d) in self.plan.destinations.iter().enumerate() {
            let Some(waveform) = samples.get(d.lane) else {
                continue;
            };
            let stats = &mut self.lanes[d.lane];
            let h = &mut self.history[i];
            if delivery == Delivery::Unheld {
                h.before_drive = h.policy.power;
            }
            h.check(d, waveform, stats, &context, &mut events);
            if !complete || stats.nonfinite || !stats.power.is_finite() {
                continue;
            }
            let trips = &mut h.trips;
            if let Some(lf) = d.policy.tweeter_lf {
                // The first user of this lane and corner owns the measurement.
                if lf.source == i {
                    self.filtered[i] = h.filter.block_power(&lf.measurement.coefficients, waveform);
                }
                let result = lf.observe(&mut h.policy.lf_window, self.filtered[lf.source], pre);
                events.veto |= result.veto;
                if result.reason == Some(Reason::Numeric) {
                    events.numeric(d, trips, Reason::TweeterLf, block);
                } else {
                    events.targeted(
                        d,
                        trips,
                        Reason::TweeterLf,
                        Trace::single(block, result.reason.is_some()),
                    );
                }
            }
        }
        if !complete {
            self.interrupt();
            return Output::Discard;
        }
        if !finite {
            let veto = events.veto;
            self.interrupt();
            self.observation.end += block as u64;
            self.observation.main = main;
            self.observation.veto = veto;
        } else {
            current.veto = events.veto;
            current.main = main;
            current.end += block as u64;
            if delivery == Delivery::VerifiedOff || !observable || events.veto || events.inhibited()
            {
                current.invalidate(self.observation.end);
            } else {
                current.baseline_end.get_or_insert(current.end);
            }
            if self.settling && current.healthy_frames() >= self.plan.model_frames {
                self.settling = false;
            }
            let forward = delivery == Delivery::Unheld;
            // V1/V2 replay could forward the block that completed the window.
            let premature =
                self.plan.revision == Revision::SeparatePower && !self.observation.ready();
            let masked = !forward
                || events.inhibited()
                || self.settling
                || (pre && (premature || !current.ready()));
            for (d, h) in self.plan.destinations.iter().zip(&mut self.history) {
                if let Some(model) = d.model
                    && let Some(offset) = model.commit(&mut h.excursion, masked, block)
                {
                    events.numeric(d, &mut h.trips, Reason::Excursion, offset);
                    current.invalidate(self.observation.end);
                }
            }
            self.observation = current;
            if !masked && !events.inhibited() {
                return Output::Candidate;
            }
        }
        if delivery == Delivery::Unheld && self.plan.revision == Revision::SeparatePower {
            self.retain_floor();
        }
        for lane in samples {
            lane.fill(0.0);
        }
        Output::Silence
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::Duration;

    pub(super) const CALIBRATION: CalibrationId = CalibrationId(1);
    pub(super) const GEOMETRY: Geometry = Geometry {
        rate: 48000,
        block: 256,
        lanes: 24,
    };

    pub(crate) fn parameters(split: bool) -> Parameters {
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
            Plan::compile(with_policies(policies), geometry, CALIBRATION).unwrap(),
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
            let plan = Plan::compile(parameters(split), GEOMETRY, CALIBRATION).unwrap();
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
                assert_eq!(e.observation().end(), 0);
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
            let incomplete = e.incident().unwrap().clone();
            assert!(!incomplete.complete());
            assert!(!e.reset(&incomplete));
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

    const RECOVERY: RecoveryId = RecoveryId {
        source: 7,
        attempt: 1,
    };

    fn off(e: &SignalEngine, start: u64, end: u64) -> VerifiedOff {
        VerifiedOff {
            recovery: RECOVERY,
            boundary: e.boundary(),
            start: Duration::from_millis(start),
            end: Duration::from_millis(end),
        }
    }

    fn heat(e: &SignalEngine) -> (f64, f64) {
        power(e, "tw_l")
    }

    fn power_plan(rate: usize) -> Plan {
        Plan::compile(
            with_policies(json!({
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.1},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-25.0,"tau_s":1.0}
            })),
            Geometry { rate, ..GEOMETRY },
            CALIBRATION,
        )
        .unwrap()
    }

    // Closed form for a constant input over a whole interval.
    fn estimate(initial: f64, sample: f64, frames: usize, rate: usize, tau: f64) -> f64 {
        let q = sample * sample;
        q + (initial - q) * (-(frames as f64) / (rate as f64 * tau)).exp()
    }

    fn power(e: &SignalEngine, name: &str) -> (f64, f64) {
        let i = e
            .plan
            .destinations
            .iter()
            .position(|d| d.id.text() == Some(name))
            .unwrap();
        let h = &e.history[i].policy;
        (h.power.short, h.power.long)
    }

    #[test]
    fn detector_replay() {
        for revision in [Revision::Historical, Revision::Corrected] {
            let corrected = revision == Revision::Corrected;
            cases(|name, rate, policies, lane, pre, input| {
                let plan = Plan::compile_revision(
                    with_policies(policies),
                    Geometry { rate, ..GEOMETRY },
                    CALIBRATION,
                    revision,
                )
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
                    if e.observation().veto() {
                        veto.get_or_insert(e.observation().end());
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
        assert!(e.observation().attempt() > normal.attempt() && !e.observation().ready());
        let overload = 10f64.powf((-20.0 + 0.01) / 20.0);
        for _ in 0..=n {
            a[0].fill(overload);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert!(e.observation().veto() && !e.observation().ready());
        }
        assert!(e.fault().is_none());
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(e.observation().healthy_frames(), 0);
        for i in 1..=n {
            a[0].fill(0.001);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            assert_eq!(e.observation().ready(), i == n);
        }
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Candidate
        );
        assert_eq!(e.observation().context(), Context::Normal);
        e.begin(Context::PreRelease);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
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
            assert_eq!(e.observation().veto(), main == Main::Observable);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            let restored = e.observation();
            assert!(restored.generation() > previous.generation() && !restored.veto());
            assert_eq!(restored.baseline_end(), Some(restored.end()));
        }
    }

    #[test]
    fn opening_checks_both_histories_and_only_acceptance_starts_normal_power() {
        let mut a = vec![vec![0.0; 256]; 24];
        let qualify = |e: &mut SignalEngine, a: &mut [Vec<f64>]| {
            for _ in 0..=38 {
                assert_eq!(e.process(a, 256, Main::Observable, true), Output::Silence);
            }
            assert!(e.observation().ready());
        };
        // A single pulse trips only the warm speaker. The longer cold pulse
        // trips only the accelerated candidate. Both peaks fall before the end.
        for (samples, initial) in [(1, 0.00999), (82, 0.0)] {
            let mut e = SignalEngine::new(power_plan(48000), Context::PreRelease);
            e.history[4].policy.power.short = initial;
            qualify(&mut e, &mut a);
            a[0][..samples].fill(0.5);
            let speaker = estimate(initial, 0.5, samples, 48000, 0.1);
            let candidate = estimate(
                estimate(initial, 0.0, 39 * 256, 48000, 0.04),
                0.5,
                samples,
                48000,
                0.04,
            );
            assert_eq!(speaker >= 0.01, samples == 1);
            assert_eq!(candidate >= 0.01, samples == 82);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            assert!(a.iter().flatten().all(|&x| x == 0.0));
            let f = e.fault().unwrap();
            assert_eq!((f.reason, f.frame), (Reason::ShortPower, 40 * 256));
            assert_eq!(e.observation().context(), Context::PreRelease);
            assert_eq!(e.observation().veto(), samples == 82);
            assert_eq!(e.observation().baseline_end(), None);
            let end = |peak, tau| estimate(peak, 0.0, 256 - samples, 48000, tau);
            assert!(end(speaker, 0.1) < 0.01 && end(candidate, 0.04) < 0.01);
            assert!((heat(&e).0 - initial.max(end(speaker, 0.1))).abs() < 1e-14);
            assert!(
                (e.history[4].policy.preview.unwrap().short - end(candidate, 0.04)).abs() < 1e-14
            );
        }

        let mut e = SignalEngine::new(power_plan(48000), Context::PreRelease);
        qualify(&mut e, &mut a);
        a[0].fill(0.101);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        assert!(e.observation().veto() && e.fault().is_none());
        assert_eq!(e.observation().baseline_end(), None);
        let retained = heat(&e);
        assert!((retained.0 - estimate(0.0, 0.101, 256, 48000, 0.1)).abs() < 1e-14);
        assert!((retained.1 - estimate(0.0, 0.101, 256, 48000, 1.0)).abs() < 1e-14);
        // An early quiet request cannot buy cooling on either estimate.
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        assert_eq!(heat(&e), retained);
        assert_eq!(e.observation().context(), Context::PreRelease);
        assert_eq!(e.observation().healthy_frames(), 0);
        qualify(&mut e, &mut a);
        a[0].fill(0.05);
        let incoming = estimate(
            estimate(0.0, 0.101, 256, 48000, 0.04),
            0.0,
            40 * 256,
            48000,
            0.04,
        );
        let opened = estimate(incoming, 0.05, 256, 48000, 0.04);
        for frames in [256, 512] {
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Candidate
            );
            assert_eq!(e.observation().context(), Context::Normal);
            let preview = e.history[4].policy.preview.unwrap();
            assert!(
                (preview.short - estimate(opened, 0.05, frames - 256, 48000, 0.1)).abs() < 1e-14
            );
            assert!((heat(&e).0 - estimate(retained.0, 0.05, frames, 48000, 0.1)).abs() < 1e-14);
            assert!((heat(&e).1 - estimate(retained.1, 0.05, frames, 48000, 1.0)).abs() < 1e-14);
        }

        // A late refusal applies once to the exact candidate, also after OPEN.
        let previous = e.boundary();
        let retained = heat(&e);
        a[0].fill(0.0);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Candidate
        );
        let quiet = e.boundary();
        assert!(!e.reject_candidate(previous));
        assert!(heat(&e).0 < retained.0 && heat(&e).1 < retained.1);
        assert!(e.reject_candidate(quiet));
        assert_eq!(heat(&e), retained);
        assert_eq!(e.observation().context(), Context::PreRelease);
        assert_eq!(e.observation().baseline_end(), None);
        assert!(!e.reject_candidate(quiet));
    }

    #[test]
    fn loss_after_open_requires_fresh_pre_release_observation() {
        let mut e = SignalEngine::new(power_plan(48000), Context::PreRelease);
        let mut a = vec![vec![0.0; 256]; 24];
        let restarts: [fn(&mut SignalEngine); 4] = [
            |e| assert!(e.reject_candidate(e.boundary())),
            SignalEngine::interrupt,
            |e| e.install_after_retirement(power_plan(48000)).unwrap(),
            |e| {
                *e = SignalEngine::restore(power_plan(48000), e.boundary(), Some(e.snapshot()))
                    .unwrap()
            },
        ];
        for restart in restarts {
            for _ in 0..=e.observation().required_frames() / 256 {
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
            }
            a[0].fill(0.05);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Candidate
            );
            assert_eq!(e.observation().context(), Context::Normal);
            let retained = heat(&e);
            restart(&mut e);
            assert_eq!(e.observation().baseline_end(), None);
            assert_eq!(heat(&e), retained);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            assert_eq!(e.observation().context(), Context::PreRelease);
            assert_eq!(e.observation().healthy_frames(), 0);
            assert!(a[0].iter().all(|&x| x == 0.0));
            assert!(!e.reject_candidate(e.boundary()));
        }
    }

    #[test]
    fn continuous_edits_preserve_persistence_and_reject_lost_coverage() {
        let plan = |peak: f64, rms: Option<f64>| {
            let mut policies = json!({
                "peak":{"kind":"peak","targets":["tw_l"],"limit_dbfs":peak}
            });
            if let Some(db) = rms {
                policies["rms"] =
                    json!({"kind":"rms","targets":["tw_l"],"limit_dbfs":db,"hold_s":0.01});
            }
            Plan::compile(with_policies(policies), GEOMETRY, CALIBRATION).unwrap()
        };
        let mut a = vec![vec![0.4; 256]; 24];
        let mut e = SignalEngine::new(plan(-3.0, Some(-12.0)), Context::Normal);
        let mut process = |e: &mut SignalEngine| {
            a[0].fill(0.4);
            e.process(&mut a, 256, Main::Observable, false)
        };
        assert_eq!(process(&mut e), Output::Candidate);
        let before = e.observation();
        e.replace(plan(-3.0, Some(-12.0))).unwrap();
        assert_eq!(e.observation(), before);
        assert_eq!(process(&mut e), Output::Silence);
        let first = e.fault().unwrap();
        assert_eq!((first.reason, first.frame), (Reason::Rms, 512));
        assert!(e.reset(&e.incident().unwrap().clone()));

        assert_eq!(process(&mut e), Output::Silence);
        assert!(e.fault().is_none());
        e.install_after_retirement(plan(-3.0, Some(-12.0))).unwrap();
        assert_eq!(process(&mut e), Output::Silence);
        assert!(e.fault().is_none());
        let before = e.observation();
        assert!(e.replace(plan(-3.0, None)).is_err());
        assert!(e.replace(plan(-3.0, Some(-15.0))).is_err());
        assert_eq!(e.observation(), before);
        e.replace(plan(-4.0, Some(-12.0))).unwrap();
        assert_ne!(e.observation().origin(), before.origin());
        assert_eq!(e.observation().baseline_end(), None);
        assert_eq!(process(&mut e), Output::Silence);
        let second = e.fault().unwrap();
        assert_eq!((second.reason, second.frame), (Reason::Rms, 1280));
    }

    #[test]
    fn reset_rejects_a_matching_fault_from_another_engine() {
        let tripped = |db: f64| {
            let mut e = engine(
                json!({"p":{"kind":"peak","targets":["tw_l"],"limit_dbfs":db}}),
                GEOMETRY,
                Context::Normal,
            );
            let mut a = vec![vec![1.0; 256]; 24];
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            e
        };
        let stale = tripped(-3.0).incident().unwrap().clone();
        let mut current = tripped(-6.0);
        let fault = current.fault().unwrap();
        assert!(!current.reset(&stale));
        assert_eq!(current.fault(), Some(fault));
        assert!(current.reset(&current.incident().unwrap().clone()));
    }

    #[test]
    fn heat_survives_mask_pause_and_edits_and_fault_survives_retirement() {
        let plan = |db: f64, tau: f64| {
            Plan::compile(
                with_policies(json!({
                    "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":db,"tau_s":tau},
                    "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-40.0,"tau_s":10.0}
                })),
                GEOMETRY,
                CALIBRATION,
            )
            .unwrap()
        };
        let mut e = SignalEngine::new(plan(-3.0, 0.01), Context::PreRelease);
        let mut a = vec![vec![0.0; 256]; 24];
        a[0][0] = 0.75;
        assert_eq!(e.process(&mut a, 256, Main::Muted, true), Output::Silence);
        let before = heat(&e);
        assert!((before.0 - estimate(0.0, 0.75, 1, 48000, 0.01)).abs() < 1e-14);
        assert!((before.1 - estimate(0.0, 0.75, 1, 48000, 10.0)).abs() < 1e-14);
        let preview = e.history[4].policy.preview.unwrap();
        assert!((preview.short - estimate(0.0, 0.75, 1, 48000, 0.004)).abs() < 1e-14);
        for main in [Main::Muted, Main::Opening, Main::Unknown] {
            assert_eq!(e.process(&mut a, 256, main, true), Output::Silence);
            assert_eq!(heat(&e), before);
        }
        e.replace(plan(-4.0, 0.01)).unwrap();
        let edited = e.history[4].policy.preview.unwrap();
        assert_eq!((edited.short, edited.long), (preview.short, preview.long));
        assert_eq!(heat(&e), before);
        e.interrupt();
        assert!(e.replace(plan(-3.0, 0.02)).is_err());
        assert_eq!(heat(&e), before);
        e.replace(plan(-30.0, 0.01)).unwrap();
        assert_eq!(heat(&e), before);
        e.bind_recovery(RECOVERY);
        assert_eq!(
            e.preview(off(&e, 0, 10), &mut a, 256, Main::Observable),
            Ok(Output::Silence)
        );
        let fresh = e.history[4].policy.preview.unwrap();
        assert!((fresh.short - estimate(before.0, 0.0, 256, 48000, 0.004)).abs() < 1e-14);
        assert!((fresh.long - estimate(before.1, 0.0, 256, 48000, 10.0)).abs() < 1e-14);
        assert!(heat(&e).0 < 0.001);
        let first = e.fault().unwrap();
        assert_eq!(
            (first.origin(), first.reason, first.frame),
            (e.observation().origin(), Reason::ShortPower, 1280)
        );
        a[0].fill(0.4);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        assert!(heat(&e).0 > before.0);
        assert_eq!(
            e.incident().unwrap().generation().0,
            first.generation().0 + 1
        );
        e.replace(plan(-3.0, 0.01)).unwrap();
        let retained = heat(&e);
        let stale = e.incident().unwrap().clone();
        assert!(e.install_after_retirement(plan(-30.0, 0.02)).is_err());
        assert_eq!(heat(&e), retained);
        // Move the load to a new history index without losing either accumulator.
        let mut edited = plan(-30.0, 0.01).parameters().clone();
        edited.destinations.insert("another".into(), "bass".into());
        e.install_after_retirement(Plan::compile(edited, GEOMETRY, CALIBRATION).unwrap())
            .unwrap();
        assert_eq!(heat(&e), retained);
        assert_eq!(e.fault(), Some(first));
        e.bind_recovery(RECOVERY);
        let request = e.incident().unwrap().clone();
        assert!(!e.reset_eligible());
        e.cool(off(&e, 10, 110)).unwrap();
        let cooled = heat(&e);
        assert!((cooled.0 - retained.0 * (-10.0_f64).exp()).abs() < 1e-15);
        assert!((cooled.1 - retained.1 * (-0.01_f64).exp()).abs() < 1e-15);
        assert!(!e.reset(&request)); // long still exceeds its recovery margin
        e.cool(off(&e, 110, 5010)).unwrap();
        let cooled = heat(&e);
        assert!(cooled.0 > 0.0 && (cooled.1 - retained.1 * (-0.5_f64).exp()).abs() < 1e-15);
        assert!(!e.reset(&stale));
        assert!(e.reset(&request));
        assert_eq!(heat(&e), cooled);
        assert_eq!(
            (e.observation().reset(), e.observation().floor()),
            (ResetGeneration(1), 1536)
        );
        a[0].fill(0.4);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        let second = e.fault().unwrap();
        assert_eq!(
            (second.generation(), second.origin(), second.frame),
            (
                FaultGeneration(request.generation().0 + 1),
                PlanOrigin(first.origin().0 + 2),
                1792
            )
        );
        assert!(!e.reset(&request));
        assert_eq!(e.fault(), Some(second));
    }

    #[test]
    fn peak_reset_keeps_both_loads_hot_and_the_next_power_crossing_wins() {
        let mut e = engine(
            json!({
                "peak":{"kind":"peak","targets":["tw_l"],"limit_dbfs":-6.0},
                "s":{"kind":"short_power","targets":["sub_a","tw_l"],"limit_dbfs":-10.0,"tau_s":0.01},
                "l":{"kind":"long_power","targets":["sub_a","tw_l"],"limit_dbfs":-15.0,"tau_s":0.1}
            }),
            GEOMETRY,
            Context::Normal,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        let response = |tau: f64| 1.0 - (-256.0 / (48000.0 * tau)).exp();
        let woofer = (0.085 / response(0.01)).sqrt();
        a[4].fill(woofer);
        a[0].fill(0.2);
        a[0][255] = 0.8;
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        let request = e.incident().unwrap().clone();
        assert_eq!(e.fault().unwrap().reason, Reason::Peak);
        assert!(e.reset(&request)); // 85% on the woofer adds no wait
        let expected = |tau: f64| {
            0.04 * response(tau) + (0.64 - 0.04) * (1.0 - (-1.0 / (48000.0 * tau)).exp())
        };
        let (short, long) = heat(&e);
        assert!((short - expected(0.01)).abs() < 1e-14);
        assert!((long - expected(0.1)).abs() < 1e-14);
        let (short, long) = power(&e, "sub_a");
        assert!((short - 0.085).abs() < 1e-14);
        assert!((long - woofer * woofer * response(0.1)).abs() < 1e-14);
        a[4].fill(woofer);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let next = e.fault().unwrap();
        assert_eq!(
            (next.reason, next.destination.text(), next.frame),
            (Reason::ShortPower, Some("sub_a"), 512)
        );
        assert!(!e.reset(&request));
        assert_eq!(e.observation().reset(), ResetGeneration(1));
        assert_eq!(e.observation().baseline_end(), None);
    }

    #[test]
    fn simultaneous_members_and_each_speakers_recovery_margin_are_required() {
        let model: Value =
            serde_json::from_str(include_str!("../testdata/excursion-sub-b.json")).unwrap();
        let mut e = engine(
            json!({
                "peak":{"kind":"peak","targets":["tw_l"],"limit_dbfs":-6.0},
                "r":{"kind":"rms","targets":["sub_a"],"limit_dbfs":-12.0,"hold_s":0.001},
                "s":{"kind":"short_power","targets":["sub_a","sub_b"],"limit_dbfs":-20.0,"tau_s":0.005},
                "l":{"kind":"long_power","targets":["sub_a"],"limit_dbfs":-25.0,"tau_s":0.01},
                "x":{"kind":"excursion","targets":["sub_b"],"model":model},
                "m":{"kind":"short_power","targets":["mid_l"],"limit_dbfs":-10.0,"tau_s":0.002},
                "n":{"kind":"long_power","targets":["mid_l"],"limit_dbfs":-20.0,"tau_s":0.01}
            }),
            GEOMETRY,
            Context::PreRelease,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        a[0][7] = 0.9;
        a[2].fill(0.28);
        a[4].fill(0.45);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        let primary = e.fault().unwrap();
        assert_eq!((primary.reason, primary.frame), (Reason::Peak, 7));
        e.bind_recovery(RECOVERY);
        let request = e.incident().unwrap().clone();
        let mut members = request
            .members()
            .iter()
            .map(|member| {
                let f = &member.first;
                assert_eq!(primary.generation(), f.generation());
                (f.policy.text().unwrap(), f.destination.text().unwrap())
            })
            .collect::<Vec<_>>();
        members.sort_unstable();
        assert_eq!(
            members,
            [
                ("l", "sub_a"),
                ("n", "mid_l"),
                ("peak", "tw_l"),
                ("r", "sub_a"),
                ("s", "sub_a"),
                ("s", "sub_b"),
                ("x", "sub_b")
            ]
        );
        assert!(!e.reset(&request));
        e.cool(off(&e, 10, 110)).unwrap();
        // Long alone tripped at mid_l. Its enabled short companion still counts.
        e.history[0].policy.power.short = 0.065;
        assert!(!e.reset_eligible());
        e.history[0].policy.power.short = 0.05;
        // A disabled companion (sub_b) requires no evidence.
        assert!(e.reset_eligible());
        let mut partial = request.clone();
        partial.members.pop();
        assert!(!e.reset(&partial));
        assert_eq!(e.fault(), Some(primary));
        assert!(e.reset(&request));
        assert!(!e.reset(&request));
        assert_eq!(
            (e.observation().reset(), e.observation().floor()),
            (ResetGeneration(1), 256)
        );
        // Fresh baseline, then the entire 96,000-frame model window, always held.
        for n in 0..=375 {
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert_eq!(e.observation().healthy_frames(), n * 256);
            assert_eq!(e.observation().ready(), n == 375);
        }
    }

    #[test]
    fn quiet_held_candidates_cannot_cool_a_tripped_speaker() {
        let parameters = with_policies(json!({
            "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":1.0}
        }));
        for revision in [Revision::Corrected, Revision::SeparatePower] {
            let plan = Plan::compile_revision(parameters.clone(), GEOMETRY, CALIBRATION, revision)
                .unwrap();
            let mut e = SignalEngine::new(plan, Context::Normal);
            let mut a = vec![vec![0.0; 256]; 24];
            a[0].fill(0.5);
            for _ in 0..7 {
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, false),
                    Output::Candidate
                );
            }
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            let trip = e.fault().unwrap();
            assert_eq!((trip.reason, trip.frame), (Reason::ShortPower, 2048));
            let hot = 0.25 * (1.0 - (-2048.0_f64 / 48000.0).exp());
            assert!((heat(&e).0 - hot).abs() < 1e-14);
            e.begin(Context::PreRelease);
            e.bind_recovery(RECOVERY);
            let request = e.incident().unwrap().clone();
            for _ in 0..42 {
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
            }
            if revision == Revision::Corrected {
                // V2 incorrectly treated 224 ms of held silence as 560 ms off.
                assert!((heat(&e).0 - hot * (-0.56_f64).exp()).abs() < 1e-14);
                assert!(e.reset(&request));
                continue;
            }
            assert!(!e.reset_eligible() && !e.reset(&request));
            // The candidate has cleared, but the speaker is still over the limit.
            // A new candidate crossing must invalidate the old acknowledgement.
            assert_eq!(e.incident(), Some(&request));
            let stale = request;
            a[0].fill(0.8);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            let request = e.incident().unwrap().clone();
            for _ in 0..100 {
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
            }
            assert!((heat(&e).0 - hot).abs() < 1e-14);
            assert!(!e.reset(&request));
            e.cool(off(&e, 0, 554)).unwrap();
            assert!((heat(&e).0 - hot * (-0.554_f64).exp()).abs() < 1e-14);
            assert!(!e.reset_eligible() && !e.reset(&request));
            e.cool(off(&e, 554, 555)).unwrap();
            let cooled = heat(&e);
            assert!((cooled.0 - hot * (-0.555_f64).exp()).abs() < 1e-14);
            assert!(e.reset_eligible());
            assert_eq!(e.fault(), Some(trip));
            assert!(!e.reset(&stale));
            assert_eq!(request.generation().0, stale.generation().0 + 1);
            assert_eq!(request.members()[0].latest.frame, 51 * 256);
            assert!(e.reset(&request));
            assert_eq!(heat(&e), cooled);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert_eq!(e.observation().healthy_frames(), 0);
            assert!(e.fault().is_none());
            let fresh = e.history[4].policy.preview.unwrap();
            assert!((fresh.short - estimate(cooled.0, 0.0, 256, 48000, 0.4)).abs() < 1e-14);
        }
    }

    #[test]
    fn short_only_trip_waits_for_the_enabled_long_estimate_strictly_below_sixty_percent() {
        let mut e = engine(
            json!({
                "s":{"kind":"short_power","targets":["sub_a","tw_l"],"limit_dbfs":-10.0,"tau_s":0.001},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":1.0}
            }),
            GEOMETRY,
            Context::Normal,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        a[0].fill(0.4);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(e.fault().unwrap().reason, Reason::ShortPower);
        let request = e.incident().unwrap().clone();
        assert_eq!(request.members().len(), 1);
        // Seed exact linear boundary values. A time-derived approximation
        // cannot distinguish equality from one representable value below it.
        e.history[2].policy.power.short = 0.085; // sub_a never tripped
        e.history[4].policy.power.short = 0.055;
        let edge = 0.6_f64 * 0.01;
        for value in [f64::NAN, 0.0082, edge.next_up(), edge] {
            e.history[4].policy.power.long = value;
            assert!(!e.reset(&request));
            assert_eq!(e.observation().reset(), ResetGeneration(0));
        }
        e.history[4].policy.power.long = edge.next_down();
        assert!(e.reset_eligible());
        assert_eq!(e.incident(), Some(&request));
        assert!(e.reset(&request));
        assert_eq!(power(&e, "sub_a").0, 0.085);
    }

    #[test]
    fn power_recurrence_inside_one_block_cancels_an_unchanged_primary() {
        let mut e = engine(
            json!({
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.005}
            }),
            GEOMETRY,
            Context::Normal,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        let d = (-1.0_f64 / 240.0).exp();
        let decay = d.powi(256);
        a[0].fill((0.011 / (1.0 - decay)).sqrt());
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let request = e.incident().unwrap().clone();
        let first = e.fault();
        a[0].fill(((0.0105 - 0.011 * decay) / (1.0 - decay)).sqrt());
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(e.incident(), Some(&request)); // continuous 110% to 105%
        // Decay through 85%, cross to 103%, then fall below even 60%.
        let low = 0.0105 * d.powi(51);
        assert!((0.0084..0.0086).contains(&low));
        a[0][51] = ((0.0103 - d * low) / (1.0 - d)).sqrt();
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert!((e.history[4].policy.preview.unwrap().short - 0.0103 * d.powi(204)).abs() < 1e-14);
        assert_eq!(heat(&e).0, 0.0);
        assert_eq!(e.fault(), first);
        assert!(e.reset_eligible());
        assert!(e.incident().unwrap().generation() > request.generation());
        assert!(!e.reset(&request));
        let fresh = e.incident().unwrap().clone();
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(e.incident(), Some(&fresh));
        assert!(e.reset(&fresh));
    }

    #[test]
    fn masked_observation_and_interruption_cancel_without_proving_clearance() {
        let mut e = engine(
            json!({
                "p":{"kind":"peak","targets":["sub_a","sub_b"],"limit_dbfs":-6.0}
            }),
            GEOMETRY,
            Context::Normal,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        a[4].fill(0.7);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let initial = e.incident().unwrap().clone();
        assert_eq!(initial.members().len(), 2);
        assert_eq!(e.process(&mut a, 256, Main::Muted, true), Output::Silence);
        a[4].fill(0.7);
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let masked = e.incident().unwrap().clone();
        assert_eq!(initial.generation(), masked.generation());
        assert!(masked.continuity() > initial.continuity());
        assert!(!e.reset(&initial));
        e.interrupt();
        assert!(!e.reset(&masked));
        let resumed = e.incident().unwrap().clone();
        a[4].fill(0.7);
        a[4][20] = 0.0;
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert!(!e.reset(&resumed));
        assert_eq!(e.fault().unwrap().frame, 0);
        assert!(
            e.incident()
                .unwrap()
                .members()
                .iter()
                .all(|member| member.latest.frame == 3 * 256 + 21)
        );
    }

    #[test]
    fn covered_shutdown_keeps_preview_vetoes_and_rejects_late_or_overlapping_credit() {
        let mut e = engine(
            json!({
                "peak":{"kind":"peak","targets":["mid_l"],"limit_dbfs":-6.0},
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.1},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-25.0,"tau_s":1.0}
            }),
            GEOMETRY,
            Context::PreRelease,
        );
        let mut a = vec![vec![0.0; 256]; 24];
        // Possible drive up to shutdown, even though masked.
        a[0].fill(0.06);
        assert_eq!(e.process(&mut a, 256, Main::Muted, true), Output::Silence);
        let before = heat(&e);
        e.bind_recovery(RECOVERY);
        let stale = off(&e, 0, 100);
        for recovery in [
            RecoveryId {
                source: 8,
                ..RECOVERY
            },
            RecoveryId {
                attempt: 2,
                ..RECOVERY
            },
        ] {
            assert_eq!(
                e.cool(VerifiedOff { recovery, ..stale }),
                Err(CoolingError::StaleBoundary)
            );
        }
        assert_eq!(heat(&e), before);
        a[0].fill(0.25);
        assert_eq!(
            e.preview(off(&e, 100, 110), &mut a, 256, Main::Observable),
            Ok(Output::Silence)
        );
        assert!(e.observation().veto());
        assert!(e.fault().is_none());
        assert_eq!(e.observation().baseline_end(), None);
        let next = off(&e, 110, 120);
        a[0].fill(0.25);
        assert_eq!(
            e.preview(next, &mut a, 256, Main::Observable),
            Ok(Output::Silence)
        );
        // Two consecutive previews cross the short limit. Neither reached the load.
        assert_eq!(e.fault().unwrap().reason, Reason::ShortPower);
        assert_eq!(e.observation().baseline_end(), None);
        let cooled = heat(&e);
        assert!((cooled.0 - before.0 * (-0.02_f64 / 0.1).exp()).abs() < 1e-15);
        assert!((cooled.1 - before.1 * (-0.02_f64).exp()).abs() < 1e-15);
        assert_eq!(e.cool(next), Err(CoolingError::StaleBoundary));
        assert_eq!(
            e.cool(off(&e, 119, 130)),
            Err(CoolingError::InvalidInterval)
        );
        assert_eq!(heat(&e), cooled);
        let request = e.incident().unwrap().clone();
        a[2][4] = 0.8;
        assert_eq!(
            e.preview(off(&e, 120, 130), &mut a, 256, Main::Observable),
            Ok(Output::Silence)
        );
        assert!(e.reset_eligible() && !e.reset(&request));
        assert_eq!(
            e.incident().unwrap().members()[1].first.reason,
            Reason::Peak
        );
        // Ordinary masked samples charge again. Late evidence cannot erase them.
        let delayed = off(&e, 130, 200);
        a[0].fill(0.4);
        assert_eq!(e.process(&mut a, 256, Main::Muted, true), Output::Silence);
        let driven = heat(&e);
        assert!(driven.0 > cooled.0 && driven.1 > cooled.1);
        assert_eq!(e.cool(delayed), Err(CoolingError::StaleBoundary));
        assert_eq!(e.cool(stale), Err(CoolingError::StaleBoundary));
        assert_eq!(e.cool(next), Err(CoolingError::StaleBoundary));
        assert_eq!(heat(&e), driven);
        // Only 5 ms covered for a 5.33 ms block. Deny credit and keep
        // evaluating the real candidate, including the new peak occurrence.
        let prior = e.incident().unwrap().clone();
        a[2][1] = 0.9;
        assert_eq!(
            e.preview(off(&e, 130, 135), &mut a, 256, Main::Observable),
            Err(CoolingError::InvalidInterval)
        );
        assert_eq!(heat(&e), driven);
        assert!(a.iter().flatten().all(|&x| x == 0.0));
        assert!(e.incident().unwrap().generation() > prior.generation());
        assert_eq!(e.observation().baseline_end(), None);
        let pending = e.incident().unwrap().clone();
        e.bind_recovery(RecoveryId {
            source: 8,
            ..RECOVERY
        });
        assert!(e.incident().unwrap().continuity() > pending.continuity());
    }

    #[test]
    fn preview_crossing_on_loss_of_shutdown_proof_still_trips() {
        let mut e = SignalEngine::new(power_plan(48000), Context::PreRelease);
        let mut a = vec![vec![0.0; 256]; 24];
        e.bind_recovery(RECOVERY);
        a[0].fill(0.25);
        assert_eq!(
            e.preview(off(&e, 0, 10), &mut a, 256, Main::Observable),
            Ok(Output::Silence)
        );
        assert!(e.fault().is_none());
        assert_eq!(heat(&e), (0.0, 0.0));
        let stale = off(&e, 10, 20);
        // A second candidate crosses only on the continuous trajectory.
        // Its partially covered block must also charge the speaker once.
        a[0].fill(0.25);
        assert_eq!(
            e.preview(off(&e, 10, 15), &mut a, 256, Main::Observable),
            Err(CoolingError::InvalidInterval)
        );
        assert_eq!(e.fault().unwrap().reason, Reason::ShortPower);
        assert_eq!(e.observation().baseline_end(), None);
        let driven = heat(&e);
        assert!((driven.0 - estimate(0.0, 0.25, 256, 48000, 0.1)).abs() < 1e-14);
        assert!((driven.1 - estimate(0.0, 0.25, 256, 48000, 1.0)).abs() < 1e-14);
        assert_eq!(
            e.preview(stale, &mut a, 256, Main::Observable),
            Err(CoolingError::StaleBoundary)
        );
        assert_eq!(heat(&e), driven);
        assert!(a.iter().flatten().all(|&x| x == 0.0));
    }

    #[test]
    fn uninterrupted_held_power_vetoes_immediately_and_trips_in_block_three() {
        for rate in [44100, 48000] {
            let mut e = SignalEngine::new(power_plan(rate), Context::PreRelease);
            let mut a = vec![vec![0.0; 256]; 24];
            for frames in [256, 512, 768] {
                a[0].fill(0.18);
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
                assert!(e.observation().veto() && !e.observation().ready());
                assert_eq!(heat(&e), (0.0, 0.0));
                let preview = e.history[4].policy.preview.unwrap();
                assert!((preview.short - estimate(0.0, 0.18, frames, rate, 0.04)).abs() < 1e-14);
                assert!((preview.long - estimate(0.0, 0.18, frames, rate, 1.0)).abs() < 1e-14);
                assert_eq!(e.fault().is_some(), frames == 768);
            }
            let f = e.fault().unwrap();
            assert_eq!((f.reason, f.frame), (Reason::ShortPower, 768));
        }
    }

    #[test]
    fn interrupted_previews_restart_from_speaker_power_at_each_rate() {
        for (start, other) in [(44100, 48000), (48000, 44100)] {
            for warm in [false, true] {
                let context = if warm {
                    Context::Normal
                } else {
                    Context::PreRelease
                };
                let mut e = SignalEngine::new(power_plan(start), context);
                let mut a = vec![vec![0.0; 256]; 24];
                a[0].fill(if warm { 0.32 } else { 0.18 });
                let output = e.process(&mut a, 256, Main::Observable, !warm);
                assert_eq!(
                    output,
                    if warm {
                        Output::Candidate
                    } else {
                        Output::Silence
                    }
                );
                assert_eq!(e.observation().veto(), !warm);
                let retained = heat(&e);
                if warm {
                    assert!((retained.0 - estimate(0.0, 0.32, 256, start, 0.1)).abs() < 1e-14);
                    assert!((retained.1 - estimate(0.0, 0.32, 256, start, 1.0)).abs() < 1e-14);
                    e.begin(Context::PreRelease);
                } else {
                    assert_eq!(retained, (0.0, 0.0));
                }
                e.check_transfer(&power_plan(other)).unwrap();
                e.install_after_retirement(power_plan(other)).unwrap();
                for (rate, floor, sample) in [
                    (other, 256, if warm { 0.0 } else { 0.18 }),
                    (start, 512, if warm { 0.21 } else { 0.18 }),
                ] {
                    if rate == start {
                        e = SignalEngine::restore(
                            power_plan(rate),
                            e.boundary(),
                            Some(e.snapshot()),
                        )
                        .unwrap();
                    }
                    assert_eq!(heat(&e), retained);
                    assert_eq!(e.observation().baseline_end(), None);
                    assert_eq!(e.observation().floor(), floor);
                    a[0].fill(sample);
                    assert_eq!(
                        e.process(&mut a, 256, Main::Observable, true),
                        Output::Silence
                    );
                    assert!(a.iter().flatten().all(|&x| x == 0.0));
                    assert_eq!(e.observation().veto(), sample > 0.0);
                    assert_eq!(heat(&e), retained);
                    let preview = e.history[4].policy.preview.unwrap();
                    assert!(
                        (preview.short - estimate(retained.0, sample, 256, rate, 0.04)).abs()
                            < 1e-14
                    );
                    assert!(
                        (preview.long - estimate(retained.1, sample, 256, rate, 1.0)).abs() < 1e-14
                    );
                    assert_eq!(e.fault().is_some(), warm && rate == start);
                }
                if warm {
                    let f = e.fault().unwrap();
                    assert_eq!(
                        (f.reason, f.frame, f.lane),
                        (Reason::ShortPower, 768, Some(0))
                    );
                    assert_eq!(
                        (f.policy.text(), f.destination.text()),
                        (Some("s"), Some("tw_l"))
                    );
                }
            }
        }
    }

    #[test]
    fn v2_rate_and_process_replacement_carry_absolute_heat_through_the_return_crossing() {
        let plan = |rate| {
            let policies = json!({
                "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.1},
                "l":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-25.0,"tau_s":0.2}
            });
            Plan::compile_revision(
                with_policies(policies),
                Geometry { rate, ..GEOMETRY },
                CALIBRATION,
                Revision::Corrected,
            )
            .unwrap()
        };
        for (start, other) in [(44100, 48000), (48000, 44100)] {
            let mut e = SignalEngine::new(plan(start), Context::PreRelease);
            let mut a = vec![vec![0.0; 256]; 24];
            let mut expected = [0.0; 2];
            for (i, rate) in [start, other, start].into_iter().enumerate() {
                let prior = heat(&e);
                if i == 1 {
                    e.check_transfer(&plan(rate)).unwrap();
                    e.install_after_retirement(plan(rate)).unwrap();
                } else if i == 2 {
                    e = SignalEngine::restore(plan(rate), e.boundary(), Some(e.snapshot()))
                        .unwrap();
                }
                assert_eq!(heat(&e), prior);
                assert_eq!(e.observation().baseline_end(), None);
                assert_eq!(e.observation().floor(), (256 * i) as u64);
                a[0].fill(0.18);
                for (value, tau) in expected.iter_mut().zip([0.04, 0.2]) {
                    let d = (-1.0 / (rate as f64 * tau)).exp();
                    for _ in 0..256 {
                        *value = d * *value + (1.0 - d) * 0.18 * 0.18;
                    }
                }
                assert_eq!(
                    e.process(&mut a, 256, Main::Observable, true),
                    Output::Silence
                );
                let actual = heat(&e);
                assert!((actual.0 - expected[0]).abs() < 1e-14);
                assert!((actual.1 - expected[1]).abs() < 1e-14);
                assert_eq!(e.fault().is_some(), expected[0] >= 0.01);
            }
            let f = e.fault().unwrap();
            assert_eq!((f.reason, f.frame), (Reason::ShortPower, 768));
            let stale = e.incident().unwrap().clone();
            let saved = e.snapshot();
            let mut next = SignalEngine::restore(plan(other), e.boundary(), Some(saved)).unwrap();
            assert_eq!(next.fault(), Some(f));
            next.bind_recovery(RECOVERY);
            next.cool(off(&next, 0, 1000)).unwrap();
            assert!(!next.reset(&stale));
            assert!(next.reset(&next.incident().unwrap().clone()));
        }
    }

    #[test]
    fn earlier_replays_cool_shared_power_before_any_verified_preview() {
        let p = with_policies(json!({
            "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":0.1}
        }));
        for revision in [Revision::Historical, Revision::Corrected] {
            let plan = Plan::compile_revision(p.clone(), GEOMETRY, CALIBRATION, revision).unwrap();
            let mut e = SignalEngine::new(plan, Context::PreRelease);
            let mut a = vec![vec![0.0; 256]; 24];
            e.bind_recovery(RECOVERY);
            a[0].fill(0.21);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            e.cool(off(&e, 0, 100)).unwrap();
            let cooled = estimate(0.0, 0.21, 256, 48000, 0.04) * (-1.0_f64).exp();
            a[0].fill(0.21);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, true),
                Output::Silence
            );
            assert!(e.fault().is_none(), "{revision:?}");
            let expected = estimate(cooled, 0.21, 256, 48000, 0.04);
            assert!((heat(&e).0 - expected).abs() < 1e-14);
            // Only v3 restores the exposure floor on a rejected quiet request.
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            assert!((heat(&e).0 - estimate(expected, 0.0, 256, 48000, 0.04)).abs() < 1e-14);
        }
    }

    #[test]
    fn earlier_power_revisions_cannot_supply_v3_history() {
        let next = || power_plan(48000);
        assert_eq!(next().revision(), Revision::SeparatePower);
        for revision in [Revision::Historical, Revision::Corrected] {
            let old = Plan::compile_revision(
                next().parameters().clone(),
                GEOMETRY,
                CALIBRATION,
                revision,
            )
            .unwrap();
            let mut e = SignalEngine::new(old, Context::Normal);
            let mut a = vec![vec![0.0; 256]; 24];
            a[0].fill(0.5);
            assert_eq!(
                e.process(&mut a, 256, Main::Observable, false),
                Output::Silence
            );
            let incident = e.incident().unwrap().clone();
            let retained = heat(&e);
            assert!(retained.0 > 0.01 && retained.1 > 0.0);
            let boundary = e.boundary();
            assert!(e.replace(next()).is_err());
            assert!(e.check_transfer(&next()).is_err());
            assert!(e.install_after_retirement(next()).is_err());
            assert!(SignalEngine::restore(next(), boundary, Some(e.snapshot())).is_err());
            assert_eq!(e.plan().revision(), revision);
            assert_eq!(e.boundary(), boundary);
            assert_eq!(heat(&e), retained);
            assert_eq!(e.incident(), Some(&incident));
        }
    }

    #[test]
    fn transfer_rejects_mismatches_and_checks_the_incoming_limit_before_quiet_samples() {
        let plan = |rate, calibration, db: f64| {
            Plan::compile(
                with_policies(json!({
                    "s":{"kind":"short_power","targets":["tw_l"],"limit_dbfs":db,"tau_s":0.005}
                })),
                Geometry { rate, ..GEOMETRY },
                calibration,
            )
            .unwrap()
        };
        let mut e = SignalEngine::new(plan(44100, CALIBRATION, -10.0), Context::Normal);
        let mut a = vec![vec![0.0; 256]; 24];
        let mut stale = e.snapshot();
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        let next = || plan(48000, CALIBRATION, -20.0);
        let mut wrong = next().parameters().clone();
        wrong.signals.get_mut("high_l").unwrap().lane = 7;
        assert!(
            e.check_transfer(&Plan::compile(wrong, GEOMETRY, CALIBRATION).unwrap())
                .is_err()
        );
        assert!(
            e.check_transfer(&plan(48000, CalibrationId(2), -20.0))
                .is_err()
        );
        assert!(SignalEngine::restore(next(), e.boundary(), None).is_err());
        let mut missing = e.snapshot();
        missing.loads.remove(4);
        assert!(SignalEngine::restore(next(), e.boundary(), Some(missing)).is_err());
        let mut torn = e.snapshot();
        std::mem::swap(&mut torn.loads[4], &mut stale.loads[4]);
        assert!(SignalEngine::restore(next(), e.boundary(), Some(torn)).is_err());
        let saved = e.snapshot();
        let other = SignalEngine::new(plan(44100, CALIBRATION, -10.0), Context::Normal);
        assert!(SignalEngine::restore(next(), other.boundary(), Some(e.snapshot())).is_err());
        e.interrupt();
        assert!(SignalEngine::restore(next(), e.boundary(), Some(saved)).is_err());
        // Exactly the incoming limit. Neither cooling before the first
        // candidate nor a quiet first block may hide the violation.
        e.history[4].policy.power.short = 0.01;
        let mut restored = SignalEngine::restore(next(), e.boundary(), Some(e.snapshot())).unwrap();
        restored.bind_recovery(RECOVERY);
        restored.cool(off(&restored, 0, 10)).unwrap();
        assert!(heat(&restored).0 < 0.006);
        assert_eq!(restored.fault().map(|f| f.reason), Some(Reason::ShortPower));

        e.install_after_retirement(next()).unwrap();
        assert_eq!(
            e.process(&mut a, 256, Main::Observable, false),
            Output::Silence
        );
        assert_eq!(e.fault().unwrap().reason, Reason::ShortPower);
        assert_eq!(heat(&e).0, 0.01);
        let preview = e.history[4].policy.preview.unwrap();
        assert!((preview.short - estimate(0.01, 0.0, 256, 48000, 0.002)).abs() < 1e-14);

        // A live edit can tighten the limit below only the continuous candidate.
        let mut held = SignalEngine::new(plan(48000, CALIBRATION, -10.0), Context::Normal);
        a[0].fill(0.2);
        assert_eq!(
            held.process(&mut a, 256, Main::Observable, true),
            Output::Silence
        );
        assert_eq!(heat(&held), (0.0, 0.0));
        assert!(held.fault().is_none());
        held.replace(next()).unwrap();
        held.bind_recovery(RECOVERY);
        held.cool(off(&held, 0, 10)).unwrap();
        let f = held.fault().unwrap();
        assert_eq!((f.reason, f.frame), (Reason::ShortPower, 256));
        assert_eq!(f.origin(), held.observation().origin());
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn graph_documents(rate: usize) -> (Value, Value) {
        let ordinary = json!({
            "devices": {
                "samplerate": rate, "chunksize": 256,
                "capture": {"type":"Alsa", "device":"input", "channels":4},
                "playback": {"type":"Alsa", "device":"output", "channels":24}
            },
            "mixers": {"out":{"channels":{"in":4,"out":24},
                "mapping":[{"dest":0,"sources":[{"channel":0}]}]}},
            "pipeline": [{"type":"Mixer","name":"out"}]
        });
        let mut protected = ordinary.clone();
        protected["protection"] = json!({
            "name":"guard", "channels":24, "mode":"Managed", "parameters":parameters(false)
        });
        protected["pipeline"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"Processor","name":"guard"}));
        (ordinary, protected)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn graph_file_callers_validate_before_enqueue() {
        use crate::config::{
            admission::{self, Command},
            graph,
        };
        use crate::{engine, engine_process_signals};
        use parking_lot::Mutex;
        use std::fs;
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("camilladsp-graph-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("config.yml");
        let path = file.to_str().unwrap();
        let active = Mutex::new(Some(path.to_owned()));
        let inventory = dir.join("inventory.yml");
        fs::write(
            &inventory,
            json!({"calibration":CALIBRATION.0, "targets":parameters(false)}).to_string(),
        )
        .unwrap();
        let required = Arc::new(graph::load_requirements(inventory.to_str().unwrap()).unwrap());
        fs::remove_file(inventory).unwrap();
        let (trusted, rx, _) = admission::channel(Some(&required));
        let (missing, empty, _) = admission::channel(None);
        let reload = |controller| engine_process_signals::reload_config(&active, controller);

        for rate in [44100, 48000] {
            let (ordinary, mut managed) = graph_documents(rate);
            managed["filters"] = json!({"fir":{"type":"Conv","parameters":{
                "type":"Raw", "filename":"taps-$samplerate$.txt"
            }}});
            managed["pipeline"] = json!([
                {"type":"Mixer","name":"out"},
                {"type":"Filter","names":["fir"]},
                {"type":"Processor","name":"guard_$channels$"}
            ]);
            managed["protection"]["name"] = json!("guard_4");
            let taps = dir.join(format!("taps-{rate}.txt"));
            fs::write(&taps, "0.5\n-0.25\n").unwrap();
            let write =
                |doc: &Value| fs::write(&file, yaml_serde::to_string(doc).unwrap()).unwrap();
            write(&managed);
            let startup = |controller| engine::queue_initial_config(Some(path), controller);
            assert!(
                startup(&missing)
                    .unwrap_err()
                    .to_string()
                    .contains("trusted")
            );
            assert!(
                reload(&missing)
                    .unwrap_err()
                    .to_string()
                    .contains("trusted")
            );
            assert!(empty.is_empty());

            if cfg!(any(feature = "threaded-alsa", camillafloat_f32)) {
                let reason = if cfg!(feature = "threaded-alsa") {
                    "standard ALSA"
                } else {
                    "f64"
                };
                assert!(startup(&trusted).unwrap_err().to_string().contains(reason));
                assert!(reload(&trusted).unwrap_err().to_string().contains(reason));
                assert!(rx.is_empty());
                continue;
            }
            let mut resolved = managed.clone();
            resolved["pipeline"][2]["name"] = json!("guard_4");
            resolved["filters"]["fir"]["parameters"]["filename"] =
                json!(taps.canonicalize().unwrap());
            let expected: crate::config::graph::Graph = serde_json::from_value(resolved).unwrap();
            let receive = |coeffs: &[crate::CamillaFloat]| {
                let Command::Configure(change) = rx.try_recv().unwrap() else {
                    panic!("expected a configuration command");
                };
                let prepared = change.prepared;
                assert_eq!(prepared.graph(), &expected);
                assert_eq!(prepared.plan().geometry(), Geometry { rate, ..GEOMETRY });
                assert_eq!(prepared.plan().parameters(), &required.targets);
                assert_eq!(prepared.impulses().get("fir").unwrap(), coeffs);
                assert!(rx.is_empty());
            };
            startup(&trusted).unwrap();
            // Change the file before inspecting the first command and reloading.
            fs::write(&taps, "0.125\n").unwrap();
            receive(&[0.5, -0.25]);
            reload(&trusted).unwrap();
            receive(&[0.125]);

            let reject = |doc: &Value, reason: &str| {
                write(doc);
                let err = startup(&trusted).unwrap_err();
                assert!(err.to_string().contains(reason), "{err}");
                assert!(rx.is_empty());
                let err = reload(&trusted).unwrap_err();
                assert!(err.to_string().contains(reason), "{err}");
                assert!(rx.is_empty(), "SIGHUP queued {reason}");
            };
            reject(&ordinary, "Missing required");
            for (patch, reason) in [
                (
                    json!({"protection":{"mode":"SignalOnly"}}),
                    "explicit Managed",
                ),
                (json!({"protection":{"mode":null}}), "explicit Managed"),
                (
                    json!({"protection":{"parameters":{"policies":{"hf_peak":{"targets":["tw_l"]}}}}}),
                    "coverage",
                ),
                (
                    json!({"devices":{"chunksize":65536}}),
                    "processing capacity",
                ),
                (
                    json!({"devices":{"playback":{"type":"Stdout","device":null,"format":"S16_LE"}}}),
                    "standard ALSA",
                ),
            ] {
                let mut changed = managed.clone();
                json_patch::merge(&mut changed, &patch);
                reject(&changed, reason);
            }
            let mut duplicate = managed.clone();
            duplicate["pipeline"]
                .as_array_mut()
                .unwrap()
                .push(managed["pipeline"][2].clone());
            reject(&duplicate, "Duplicate guard");
            let mut misplaced = managed.clone();
            misplaced["pipeline"].as_array_mut().unwrap().swap(1, 2);
            reject(&misplaced, "final step");
            managed["pipeline"][2]["bypassed"] = json!(true);
            reject(&managed, "bypassed");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(all(
        target_os = "linux",
        not(feature = "threaded-alsa"),
        not(camillafloat_f32)
    ))]
    #[test]
    fn graph_installation_rechecks_transport_and_the_retired_prefix() {
        use crate::config::{
            AlsaSampleFormat,
            admission::{self, Base, Negotiated},
            graph::{Prepared, Requirements, Retirement, State},
        };
        use std::sync::Arc;
        let required = Arc::new(Requirements {
            calibration: CALIBRATION.0,
            targets: parameters(false),
        });
        let (controller, _rx, mut owner) = admission::channel(Some(&required));
        let shared = crate::SharedConfigs {
            active: Default::default(),
            previous: Default::default(),
        };
        let prepare = |doc: &Value| {
            controller.prepare(
                serde_json::from_value(doc.clone()).unwrap(),
                None,
                controller.replacement(),
            )
        };
        let negotiated = |next: &Prepared, rate| Negotiated {
            id: next.id(),
            rate,
            lanes: 24,
            format: AlsaSampleFormat::S24_3_LE,
            period: 128,
            buffer: 1024,
            direct_hw: true,
        };
        let ack = |next: &Prepared, _: Option<()>| Ok(next.id());
        let (ordinary, mut managed) = graph_documents(48000);
        managed["devices"]["playback"]["device"] = json!("null");
        managed["devices"]["playback"]["format"] = json!("S24_3_LE");
        managed["protection"]["parameters"]["policies"]["power"] = json!({
            "kind":"short_power","targets":["tw_l"],"limit_dbfs":-6.0,"tau_s":0.1
        });
        // The real ALSA null plugin accepts these parameters but has no hardware ring.
        let error = owner
            .configure(
                prepare(&managed).unwrap(),
                &shared,
                None,
                crate::alsa_backend::device::open_managed,
                |_, _| panic!("plugin reached installation"),
            )
            .unwrap_err();
        assert!(error.to_string().contains("direct hardware PCM"), "{error}");
        assert!(shared.active.lock().is_none());
        let initial = prepare(&managed).unwrap();
        let replacement = prepare(&managed).unwrap();
        let first = replacement.prepared.id();
        let r48 = |next: &Prepared| Ok((negotiated(next, 48000), ()));
        owner.configure(initial, &shared, None, r48, ack).unwrap();
        let base = controller.view();
        let stale = controller
            .prepare(
                base.active.as_deref().unwrap().clone(),
                None,
                Base::Edit(base),
            )
            .unwrap();
        owner
            .configure(replacement, &shared, None, r48, ack)
            .unwrap();
        let run = owner.installed();
        assert_eq!(run.id(), first);
        assert_eq!(run.plan().revision(), Revision::SeparatePower);
        let mut samples = vec![vec![0.0; 256]; 24];
        samples[0][37] = 1.0;
        assert_eq!(
            run.detector()
                .process(&mut samples, 256, Main::Unknown, true),
            Output::Silence
        );
        let fault = run.detector().fault().unwrap();
        let power = heat(run.detector());
        assert!(power.0 > 0.0);
        let end = run.boundary();
        let view = controller.view();
        assert!(
            owner
                .configure(stale, &shared, None, r48, ack)
                .unwrap_err()
                .to_string()
                .contains("Stale")
        );
        let err = owner
            .configure(prepare(&managed).unwrap(), &shared, None, r48, |_, _| {
                Ok(first)
            })
            .unwrap_err();
        assert!(err.to_string().contains("different graph"));
        let retired = |id, end| {
            Some((
                Retirement {
                    id,
                    inhibited: true,
                    output_retired: true,
                    commands_retired: true,
                    evidence_retired: true,
                },
                end,
            ))
        };
        managed["devices"]["samplerate"] = json!(44100);
        let err = owner
            .configure(
                prepare(&managed).unwrap(),
                &shared,
                retired(first, end),
                r48,
                ack,
            )
            .unwrap_err();
        assert!(err.to_string().contains("Negotiated"), "{err}");
        assert!(Arc::ptr_eq(&view, &controller.view()));
        let run = owner.installed();
        assert_eq!(run.boundary(), end);
        assert_eq!(run.state(), State::Held);
        assert_eq!(run.detector().fault(), Some(fault));
        assert_eq!(heat(run.detector()), power);
        let r44 = |next: &Prepared| Ok((negotiated(next, 44100), ()));
        owner
            .configure(
                prepare(&managed).unwrap(),
                &shared,
                retired(first, end),
                r44,
                ack,
            )
            .unwrap();
        let run = owner.installed();
        let second = run.id();
        assert_ne!(second, first);
        assert_eq!(run.plan().geometry().rate, 44100);
        let before_stop = run.boundary();
        let pending = prepare(&managed).unwrap();
        owner.stop(&shared);
        assert!(shared.active.lock().is_none());
        let previous = controller.view().previous.clone().unwrap();
        let recovery = || {
            controller
                .prepare((*previous).clone(), None, controller.replacement())
                .unwrap()
        };
        let err = owner
            .configure(recovery(), &shared, retired(second, before_stop), r44, ack)
            .unwrap_err();
        assert!(err.to_string().contains("final assessment"));
        let stopped = owner.installed().boundary();
        let err = owner
            .configure(pending, &shared, retired(second, stopped), r44, ack)
            .unwrap_err();
        assert!(err.to_string().contains("Stale"));
        let err = owner
            .configure(recovery(), &shared, retired(second, stopped), r48, ack)
            .unwrap_err();
        assert!(err.to_string().contains("Negotiated"));
        assert_eq!(owner.installed().state(), State::Stopped);
        assert!(controller.view().active.is_none());
        assert!(
            prepare(&ordinary)
                .err()
                .unwrap()
                .to_string()
                .contains("Missing required")
        );
        managed["protection"]["mode"] = json!("SignalOnly");
        assert!(
            prepare(&managed)
                .err()
                .unwrap()
                .to_string()
                .contains("explicit Managed")
        );
        owner
            .configure(recovery(), &shared, retired(second, stopped), r44, ack)
            .unwrap();
        let run = owner.installed();
        assert_ne!(run.id(), second);
        assert_eq!(run.state(), State::Held);
        assert_eq!(run.detector().observation().baseline_end(), None);
        assert_eq!(run.detector().fault(), Some(fault));
        assert_eq!(heat(run.detector()), power);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn graph_admission_requires_managed_coverage_and_standard_alsa() {
        use crate::config::graph::{Graph, Preview, State};

        let required = parameters(false);
        let prepare = |doc| {
            let graph: Graph = serde_json::from_value(doc).unwrap();
            Preview::prepare(graph, None, CALIBRATION, &required)
        };
        for rate in [44100, 48000] {
            let (ordinary, managed) = graph_documents(rate);
            let result = prepare(managed.clone());
            if cfg!(feature = "threaded-alsa") {
                assert!(result.err().unwrap().to_string().contains("standard ALSA"));
            } else if cfg!(camillafloat_f32) {
                assert!(result.err().unwrap().to_string().contains("f64"));
            } else {
                let mut preview = result.unwrap();
                assert_eq!(preview.state(), State::Held);
                assert_eq!(
                    preview.detector().observation().context(),
                    Context::PreRelease
                );
                let plan = preview.plan();
                assert_eq!(plan.geometry(), Geometry { rate, ..GEOMETRY });
                assert_eq!(plan.revision(), Revision::SeparatePower);
                assert_eq!(
                    plan.required_frames(),
                    if rate == 44100 { 88320 } else { 96000 }
                );
            }

            let mut absent = ordinary.clone();
            absent["protection"] = Value::Null;
            let mut omitted = managed.clone();
            omitted["protection"]
                .as_object_mut()
                .unwrap()
                .remove("mode");
            let mut missing = managed.clone();
            missing["protection"]["parameters"]["policies"]["hf_peak"]["targets"] = json!(["tw_l"]);
            let mut remapped = managed.clone();
            remapped["protection"]["parameters"]["signals"]["high_r"]["lane"] = json!(23);
            for (doc, reason) in [
                (ordinary, "Missing required final guard"),
                (absent, "Missing required final guard"),
                (omitted, "explicit Managed"),
                (missing, "coverage"),
                (remapped, "speaker mapping"),
            ] {
                let err = prepare(doc).err().unwrap();
                assert!(err.to_string().contains(reason), "{err}");
            }
            for mode in [Value::Null, json!("SignalOnly")] {
                let mut doc = managed.clone();
                doc["protection"]["mode"] = mode;
                let err = prepare(doc).err().unwrap();
                assert!(err.to_string().contains("explicit Managed"), "{err}");
            }
            let mut stdout = managed;
            stdout["devices"]["playback"] =
                json!({"type":"Stdout","channels":24,"format":"S16_LE"});
            let err = prepare(stdout).err().unwrap();
            assert!(err.to_string().contains("standard ALSA"), "{err}");
        }
        if !cfg!(any(feature = "threaded-alsa", camillafloat_f32)) {
            let (_, mut doc) = graph_documents(32000);
            doc["devices"]["chunksize"] = json!(128);
            doc["devices"]["capture_samplerate"] = json!(44100);
            doc["devices"]["resampler"] = json!({"type":"Synchronous"});
            doc["devices"]["playback"]["channels"] = json!(5);
            doc["mixers"]["out"]["channels"]["out"] = json!(5);
            doc["protection"]["channels"] = json!(5);
            let preview = prepare(doc).unwrap();
            assert_eq!(
                preview.plan().geometry(),
                Geometry {
                    rate: 32000,
                    block: 128,
                    lanes: 5
                }
            );
        }
    }

    #[cfg(all(
        target_os = "linux",
        not(feature = "threaded-alsa"),
        not(camillafloat_f32)
    ))]
    #[test]
    fn graph_edits_keep_the_installed_binding_until_verified_retirement() {
        use crate::config::graph::{Preview, Retirement, State};
        let parse = |doc| serde_json::from_value(doc).unwrap();
        let retired = |id| Retirement {
            id,
            output_retired: true,
            commands_retired: true,
            evidence_retired: true,
            inhibited: true,
        };
        let required = parameters(false);
        for rate in [44100, 48000] {
            let (ordinary, mut managed) = graph_documents(rate);
            managed["protection"]["parameters"]["policies"]["power"] = json!({
                "kind":"short_power","targets":["tw_l"],"limit_dbfs":-6.0,"tau_s":0.1
            });
            let mut run =
                Preview::prepare(parse(managed.clone()), None, CALIBRATION, &required).unwrap();
            let first = run.id();
            let mut samples = vec![vec![0.0; 256]; 24];
            // Uncertain drive gives the retirement checks real exposure to carry.
            samples[0][37] = 1.0;
            assert_eq!(
                run.detector()
                    .process(&mut samples, 256, Main::Unknown, true),
                Output::Silence
            );
            let fault = run.detector().fault().unwrap();
            assert_eq!(fault.reason, Reason::Peak);
            let power = heat(run.detector());
            assert!(power.0 > 0.0);
            let boundary = run.detector().boundary();
            let installed = run.graph().clone();
            let expected = &installed.protection.as_ref().unwrap().parameters;

            // Omission replaces the entire object on full reload or pointer replacement.
            let mut omitted = managed.clone();
            omitted["protection"]
                .as_object_mut()
                .unwrap()
                .remove("mode");
            let yaml = yaml_serde::to_string(&omitted).unwrap();
            let err = run
                .reload(
                    yaml_serde::from_str(&yaml).unwrap(),
                    Some("reload.yml"),
                    CALIBRATION,
                    None,
                )
                .unwrap_err();
            assert!(err.to_string().contains("explicit Managed"), "{err}");
            let err = run
                .set_value(
                    "/protection",
                    omitted["protection"].clone(),
                    CALIBRATION,
                    None,
                )
                .unwrap_err();
            assert!(err.to_string().contains("explicit Managed"), "{err}");
            let err = run
                .set_value(
                    "/devices/playback/type",
                    json!("Unknown"),
                    CALIBRATION,
                    None,
                )
                .unwrap_err();
            assert!(err.to_string().contains("unknown variant"), "{err}");
            let stdout = json!({"type":"Stdout","channels":24,"format":"S16_LE"});
            let err = run
                .set_value(
                    "/devices/playback",
                    stdout,
                    CALIBRATION,
                    Some(retired(first)),
                )
                .unwrap_err();
            assert!(err.to_string().contains("standard ALSA"), "{err}");
            let mut signal = managed.clone();
            signal["protection"]["mode"] = json!("SignalOnly");
            signal["devices"]["target_level"] = json!(768);
            let err = run
                .reload(
                    parse(signal.clone()),
                    None,
                    CALIBRATION,
                    Some(retired(first)),
                )
                .unwrap_err();
            assert!(err.to_string().contains("explicit Managed"), "{err}");
            for (patch, reason) in [
                (json!({"protection":{"mode":null}}), "explicit Managed"),
                (
                    json!({"protection":{"mode":"SignalOnly"}}),
                    "explicit Managed",
                ),
                (
                    json!({"protection":null,"pipeline":ordinary["pipeline"]}),
                    "Missing required final guard",
                ),
                (
                    json!({"protection":{"channels":5}}),
                    "all 24 playback channels",
                ),
                (
                    json!({
                        "devices":{"target_level":768},
                        "protection":{"parameters":{"policies":{"hf_peak":{"targets":["tw_l"]}}}}
                    }),
                    "coverage",
                ),
                (
                    json!({"protection":{"parameters":{"policies":{"hf_peak":{"limit_dbfs":0.1}}}}}),
                    "limit_dbfs",
                ),
                (
                    json!({"devices":{"chunksize":65536}}),
                    "processing capacity",
                ),
                (json!({"devices":{"chunksize":usize::MAX}}), "overflows"),
                (
                    json!({"devices":{"target_level":512}}),
                    "restart requires retirement",
                ),
            ] {
                let err = run.patch(&patch, CALIBRATION, None).unwrap_err();
                assert!(err.to_string().contains(reason), "{err}");
                assert_eq!(run.id(), first);
                assert_eq!(run.state(), State::Held);
                assert_eq!(run.graph(), &installed);
                assert_eq!(run.plan().parameters(), expected);
                assert_eq!(run.detector().boundary(), boundary);
                assert_eq!(run.detector().fault(), Some(fault));
                assert_eq!(heat(run.detector()), power);
            }

            // A merge retains Managed. The same changed device graph needs retirement.
            let edit = json!({
                "devices":{
                    "capture":{"type":"Stdin", "format":"S32_LE", "device":null,
                        "link_volume_control":null, "link_mute_control":null, "stop_on_inactive":null},
                    "enable_rate_adjust":true, "resampler":{"type":"Slip"}
                },
                "protection":{"parameters":{"policies":{"hf_peak":{"limit_dbfs":-1.0}}}}
            });
            // Same initial document and local edit count, but a different preview.
            let other =
                Preview::prepare(parse(managed.clone()), None, CALIBRATION, &required).unwrap();
            let err = run
                .patch(&edit, CALIBRATION, Some(retired(other.id())))
                .unwrap_err();
            assert!(err.to_string().contains("Incomplete retirement"), "{err}");
            assert_eq!(run.id(), first);
            assert_eq!(run.detector().boundary(), boundary);
            run.patch(&edit, CALIBRATION, Some(retired(first))).unwrap();
            let second = run.id();
            assert_ne!(second, first);
            assert_eq!(run.state(), State::Held);
            assert!(matches!(
                run.plan().parameters().policies["hf_peak"],
                Instance::Peak {
                    limit_dbfs: -1.0,
                    ..
                }
            ));
            assert_eq!(run.detector().fault(), Some(fault));
            assert_eq!(heat(run.detector()), power);
            let err = run
                .restart(retired(second), parse(managed.clone()), None, CALIBRATION)
                .unwrap_err();
            assert!(err.to_string().contains("explicit Stop"), "{err}");
            run.stop();
            let err = run
                .reload(parse(managed.clone()), None, CALIBRATION, None)
                .unwrap_err();
            assert!(err.to_string().contains("fresh run"), "{err}");
            for proof in [
                retired(first),
                Retirement {
                    output_retired: false,
                    ..retired(second)
                },
                Retirement {
                    commands_retired: false,
                    ..retired(second)
                },
                Retirement {
                    evidence_retired: false,
                    ..retired(second)
                },
                Retirement {
                    inhibited: false,
                    ..retired(second)
                },
            ] {
                let err = run
                    .restart(proof, parse(managed.clone()), None, CALIBRATION)
                    .unwrap_err();
                assert!(err.to_string().contains("Incomplete retirement"), "{err}");
                assert_eq!(run.id(), second);
            }
            let mut weaker = managed.clone();
            weaker["protection"]["parameters"]["policies"]
                .as_object_mut()
                .unwrap()
                .remove("hf_freeze");
            for (doc, reason) in [
                (ordinary, "Missing required final guard"),
                (omitted, "explicit Managed"),
                (signal, "explicit Managed"),
                (weaker, "coverage"),
            ] {
                let err = run
                    .restart(retired(second), parse(doc), None, CALIBRATION)
                    .unwrap_err();
                assert!(err.to_string().contains(reason), "{err}");
                assert_eq!(run.state(), State::Stopped);
                assert_eq!(run.id(), second);
            }
            let new_rate = if rate == 44100 { 48000 } else { 44100 };
            managed["devices"]["samplerate"] = json!(new_rate);
            run.restart(retired(second), parse(managed), None, CALIBRATION)
                .unwrap();
            assert_ne!(run.id(), second);
            assert_eq!(run.state(), State::Held);
            assert_eq!(run.plan().geometry().rate, new_rate);
            assert_eq!(run.detector().fault(), Some(fault));
            assert_eq!(heat(run.detector()), power);
        }
    }

    #[cfg(all(
        target_os = "linux",
        not(feature = "threaded-alsa"),
        not(camillafloat_f32)
    ))]
    #[test]
    fn graph_recovery_rechecks_the_binding_and_restarts_observation() {
        use crate::config::graph::{Preview, Retirement, State};
        let required = with_policies(json!({
            "peak":{"kind":"peak","targets":["tw_l"],"limit_dbfs":-1.0}
        }));
        let (_, mut doc) = graph_documents(48000);
        doc["protection"]["parameters"] = json!(required);
        let graph = serde_json::from_value(doc).unwrap();
        let mut run = Preview::prepare(graph, None, CALIBRATION, &required).unwrap();
        let mut samples = vec![vec![0.0; 256]; 24];
        let mut observe = |run: &mut Preview| {
            run.detector().begin(Context::Normal);
            for _ in 0..2 {
                assert_eq!(
                    run.detector()
                        .process(&mut samples, 256, Main::Observable, true),
                    Output::Silence
                );
            }
            assert!(run.detector().observation().ready());
            assert_eq!(run.state(), State::Held);
        };
        observe(&mut run);
        // Gain changes invalidate credit even when the detector plan is identical.
        run.set_value(
            "/mixers/out/mapping/0/sources/0/gain",
            json!(-3),
            CALIBRATION,
            None,
        )
        .unwrap();
        assert_eq!(run.detector().observation().context(), Context::PreRelease);
        assert_eq!(run.detector().observation().baseline_end(), None);
        observe(&mut run);
        run.set_value(
            "/protection/parameters/policies/peak/limit_dbfs",
            json!(-2.0),
            CALIBRATION,
            None,
        )
        .unwrap();
        assert_eq!(run.detector().observation().context(), Context::PreRelease);
        assert_eq!(run.detector().observation().baseline_end(), None);
        observe(&mut run);
        let ready = run.detector().observation();
        let id = run.id();
        let retired = || Retirement {
            id,
            output_retired: true,
            commands_retired: true,
            evidence_retired: true,
            inhibited: true,
        };
        let err = run.recover(retired(), CalibrationId(2)).unwrap_err();
        assert!(err.to_string().contains("calibration"), "{err}");
        assert_eq!(run.state(), State::Stopped);
        assert_eq!(run.id(), id);
        run.recover(retired(), CALIBRATION).unwrap();
        assert_ne!(run.id(), id);
        assert_eq!(run.state(), State::Held);
        let fresh = run.detector().observation();
        assert_ne!(fresh.attempt(), ready.attempt());
        assert_eq!(fresh.context(), Context::PreRelease);
        assert_eq!(fresh.floor(), ready.end());
        assert_eq!(fresh.baseline_end(), None);
        assert_eq!(fresh.healthy_frames(), 0);
    }
}
