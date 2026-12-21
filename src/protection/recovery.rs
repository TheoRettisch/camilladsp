//! Deterministic recovery inputs. No clock reads, authorization or release state.
use super::{
    Assessment, CalibrationId, Delivery, DestinationId, EngineId, Incident, LoadTrips, Main,
    Observation, Output, Plan, PlanOrigin, Reason, Revision, Signal, SignalEngine, Trace, lifted,
    plan,
};
use std::time::Duration;

/// An exact completed prefix in this in-memory model, including intervening
/// edits, interruptions and cooling. The external owner retains it independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Boundary {
    engine: EngineId,
    sequence: u64,
    rate: usize,
    credited_end: Duration,
}

/// Opaque identities supplied by the owner of the verified interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryId {
    pub source: u64,
    pub attempt: u64,
}

/// External proof covers [start, end) in one monotonic domain. The producer
/// must account for all possible drive through start, including runoff, and
/// bind the boundary there. A mute or the passage of time is insufficient.
#[derive(Clone, Copy, Debug)]
pub struct VerifiedOff {
    pub recovery: RecoveryId,
    pub boundary: Boundary,
    pub start: Duration,
    pub end: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoolingError {
    StaleBoundary,
    InvalidInterval,
    IncompleteCandidate,
}

impl SignalEngine {
    pub fn boundary(&self) -> Boundary {
        Boundary {
            engine: self.id,
            sequence: self.sequence,
            rate: self.plan.geometry.rate,
            credited_end: self.cooled_until,
        }
    }

    /// Bind external cooling evidence before capturing its first boundary.
    /// No pending request or previous observation credit transfers to a new source.
    pub fn bind_recovery(&mut self, recovery: RecoveryId) {
        if self.recovery != Some(recovery) {
            self.sequence += 1;
            self.recovery = Some(recovery);
            self.incident.invalidate();
            self.observation.invalidate(self.observation.end);
        }
    }

    /// Local eligibility only. Independent holds, vetoes and proof still apply.
    pub fn reset_eligible(&self) -> bool {
        self.fault().is_some()
            && self.incident.complete()
            && self
                .plan
                .destinations
                .iter()
                .zip(&self.history)
                .all(|(d, h)| {
                    let below = |power: f64, limit: Option<f64>| {
                        limit.is_none_or(|limit| {
                            power.is_finite() && power >= 0.0 && power < 0.60 * limit
                        })
                    };
                    !h.trips.power_trip()
                        || (below(h.policy.power.short, d.policy.short_limit)
                            && below(h.policy.power.long, d.policy.long_limit))
                })
    }

    /// The caller checks authority, command deadline and hold. An assessment
    /// at this same boundary follows reset, still held, and can immediately trip.
    #[must_use]
    pub fn reset(&mut self, expected: &Incident) -> bool {
        if self.incident != *expected || !self.reset_eligible() {
            return false;
        }
        self.incident.clear();
        for h in &mut self.history {
            h.trips = LoadTrips::default();
        }
        self.observation.reset.0 += 1;
        self.interrupt();
        true
    }

    fn covered(&self, interval: VerifiedOff) -> Result<Duration, CoolingError> {
        if Some(interval.recovery) != self.recovery || interval.boundary != self.boundary() {
            return Err(CoolingError::StaleBoundary);
        }
        if interval.start < self.cooled_until || interval.end <= interval.start {
            return Err(CoolingError::InvalidInterval);
        }
        Ok(interval.end - interval.start)
    }

    /// Apply a covered interval without any candidate frames.
    pub fn cool(&mut self, interval: VerifiedOff) -> Result<(), CoolingError> {
        let duration = self.covered(interval)?;
        // A tighter limit can take effect before the next audio block. Check
        // the incoming powers at this boundary, without inventing samples or
        // inferring clearance from the absence of a candidate.
        let mut events = Assessment::new(
            &mut self.incident,
            self.observation.origin,
            self.observation.end,
            false,
        );
        for (d, h) in self.plan.destinations.iter().zip(&mut self.history) {
            let power = h.policy.power;
            let candidate = match self.plan.revision {
                Revision::SeparatePower => h.policy.preview.unwrap_or(power),
                Revision::Historical | Revision::Corrected => power,
            };
            for (reason, value, limit) in [
                (
                    Reason::ShortPower,
                    power.short.max(candidate.short),
                    d.policy.short_limit,
                ),
                (
                    Reason::LongPower,
                    power.long.max(candidate.long),
                    d.policy.long_limit,
                ),
            ] {
                if limit.is_some_and(|limit| value >= limit) {
                    events.targeted(d, &mut h.trips, reason, Trace::single(0, true));
                }
            }
        }
        self.decay(interval, duration);
        self.sequence += 1;
        self.observation.invalidate(self.observation.end);
        Ok(())
    }

    /// A complete, held candidate inside a verified interval. On bad proof
    /// assess conservatively and discard any qualification. Never forward.
    pub fn preview(
        &mut self,
        interval: VerifiedOff,
        samples: &mut [Vec<f64>],
        valid_frames: usize,
        main: Main,
    ) -> Result<Output, CoolingError> {
        let g = self.plan.geometry;
        let coverage = self.covered(interval).and_then(|duration| {
            if duration.as_nanos() * (g.rate as u128) < g.block as u128 * 1_000_000_000 {
                Err(CoolingError::InvalidInterval)
            } else {
                Ok(duration)
            }
        });
        let duration = match coverage {
            Ok(duration) => duration,
            Err(error) => {
                // Coverage is uncertain. Allow charge but no decay or clearance.
                let _ = self.assess(samples, valid_frames, Main::Unknown, Delivery::Held);
                return Err(error);
            }
        };
        let result = self.assess(samples, valid_frames, main, Delivery::VerifiedOff);
        if result == Output::Discard || !self.incident.complete() {
            return Err(CoolingError::IncompleteCandidate);
        }
        self.decay(interval, duration);
        Ok(result)
    }

    fn decay(&mut self, interval: VerifiedOff, duration: Duration) {
        if !self.cooled_until.is_zero() && interval.start > self.cooled_until {
            // An uncovered gap cannot extend the previous recovery attempt.
            self.incident.invalidate();
        }
        let seconds = duration.as_secs_f64();
        for (d, h) in self.plan.destinations.iter().zip(&mut self.history) {
            let p = &d.policy;
            if p.short_limit.is_some() {
                h.policy.power.short =
                    lifted::product(h.policy.power.short, (-seconds / p.short_step.tau).exp());
            }
            if p.long_limit.is_some() {
                h.policy.power.long =
                    lifted::product(h.policy.power.long, (-seconds / p.long_step.tau).exp());
            }
        }
        self.cooled_until = interval.end;
    }
}

/// A sealed in-memory publication, moved into a fresh binding off the audio
/// path. This models one boot. It makes no claim about crash-safe publication.
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Snapshot {
    boundary: Boundary,
    observation: Observation,
    incident: Incident,
    calibration: CalibrationId,
    revision: Revision,
    load_count: usize,
    pub(super) loads: Vec<Load>,
}

#[derive(Clone, Copy)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
struct Estimate {
    tau: f64,
    limit: f64,
    value: f64,
}

#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub(super) struct Load {
    boundary: Boundary,
    id: DestinationId,
    source: String,
    signal: Signal,
    short: Option<Estimate>,
    long: Option<Estimate>,
    trips: LoadTrips,
}

impl Load {
    fn check(&self, plan: &Plan, d: &plan::Destination) -> crate::Res<()> {
        let p = &d.policy;
        let name = d.id.text().expect("compiled destination");
        let params = plan.parameters();
        let compatible = |saved: Option<Estimate>, tau: f64| {
            // The original limit belongs to the record. A different new
            // limit is allowed and never rescales the saved absolute value.
            saved.map_or(tau == 0.0, |old| {
                old.tau == tau
                    && old.limit.is_finite()
                    && old.limit > 0.0
                    && old.value.is_finite()
                    && old.value >= 0.0
            })
        };
        if self.source != params.destinations[name]
            || self.signal != params.signals[&self.source]
            || !compatible(self.short, p.short_step.tau)
            || !compatible(self.long, p.long_step.tau)
        {
            return Err(format!("incompatible power history for {name}").into());
        }
        Ok(())
    }
}

impl SignalEngine {
    /// Capture after the last completed assessment. Allocation is off-path.
    pub fn snapshot(&self) -> Snapshot {
        let boundary = self.boundary();
        let params = self.plan.parameters();
        let loads = self
            .plan
            .destinations
            .iter()
            .zip(&self.history)
            .map(|(d, h)| {
                let source = &params.destinations[d.id.text().expect("compiled destination")];
                let p = &d.policy;
                Load {
                    boundary,
                    id: d.id,
                    source: source.clone(),
                    signal: params.signals[source],
                    short: p.short_limit.map(|limit| Estimate {
                        tau: p.short_step.tau,
                        limit,
                        value: h.policy.power.short,
                    }),
                    long: p.long_limit.map(|limit| Estimate {
                        tau: p.long_step.tau,
                        limit,
                        value: h.policy.power.long,
                    }),
                    trips: h.trips,
                }
            })
            .collect();
        Snapshot {
            boundary,
            observation: self.observation,
            incident: self.incident.clone(),
            calibration: self.plan.calibration,
            revision: self.plan.revision,
            load_count: self.history.len(),
            loads,
        }
    }

    /// Same-boot replacement under inhibition. The predecessor boundary must
    /// come from independent evidence of the final completed assessment.
    pub fn restore(plan: Plan, expected: Boundary, snapshot: Option<Snapshot>) -> crate::Res<Self> {
        let saved = snapshot.ok_or("missing predecessor history")?;
        saved.install(plan, expected, EngineId::new())
    }

    /// Validate before retiring a live graph. Recheck at installation.
    pub fn check_transfer(&self, plan: &Plan) -> crate::Res<()> {
        self.snapshot().validate(plan, self.boundary())
    }

    /// Inhibited retirement restarts all settling and observation even if
    /// the geometry is unchanged. A rejected transfer leaves this engine intact.
    pub fn install_after_retirement(&mut self, plan: Plan) -> crate::Res<()> {
        *self = self.snapshot().install(plan, self.boundary(), self.id)?;
        Ok(())
    }
}

impl Snapshot {
    fn validate(&self, plan: &Plan, expected: Boundary) -> crate::Res<()> {
        if self.boundary != expected
            || self.incident.engine != expected.engine
            || self.loads.len() != self.load_count
            || self.loads.windows(2).any(|pair| pair[0].id >= pair[1].id)
            || !self.incident.complete()
            || self.revision != plan.revision
            || self.calibration != plan.calibration
        {
            return Err("unverified predecessor history or changed calibration/algorithm".into());
        }
        for load in &self.loads {
            if load.boundary != expected {
                return Err("torn predecessor history".into());
            }
            let i = plan
                .destinations
                .binary_search_by_key(&load.id, |d| d.id)
                .map_err(|_| "missing predecessor speaker")?;
            load.check(plan, &plan.destinations[i])?;
        }
        for d in &plan.destinations {
            if d.policy.short_limit.is_some()
                && self.loads.binary_search_by_key(&d.id, |l| l.id).is_err()
            {
                return Err("missing required speaker history".into());
            }
        }
        Ok(())
    }

    fn install(self, plan: Plan, expected: Boundary, engine: EngineId) -> crate::Res<SignalEngine> {
        self.validate(&plan, expected)?;
        let context = self.observation.restart_context(plan.revision);
        let mut next = SignalEngine::with_id(plan, context, engine);
        next.sequence = expected.sequence;
        next.incident.inherit(&self.incident);
        next.cooled_until = self.boundary.credited_end;
        next.observation = Observation {
            origin: PlanOrigin(self.observation.origin.0 + 1),
            required_frames: next.plan.required_frames,
            ..self.observation
        };
        next.begin(context);
        for load in self.loads {
            let i = next
                .plan
                .destinations
                .binary_search_by_key(&load.id, |d| d.id)
                .map_err(|_| "missing predecessor speaker")?;
            let h = &mut next.history[i];
            h.trips = load.trips;
            if let Some(saved) = load.short {
                h.policy.power.short = saved.value;
            }
            if let Some(saved) = load.long {
                h.policy.power.long = saved.value;
            }
        }
        Ok(next)
    }
}

#[cfg(carmilla_peer)]
impl SignalEngine {
    // The managed worker never changes its plan in place. Keep strings, load
    // order and enough space for every possible member out of the hot path.
    pub(super) fn prepare_history(&self) -> Snapshot {
        let mut saved = self.snapshot();
        saved
            .incident
            .members
            .reserve(self.incident.members.capacity());
        saved
    }

    pub(super) fn refresh(&self, saved: &mut Snapshot) {
        saved.boundary = self.boundary();
        saved.observation = self.observation;
        saved.incident.members.clear();
        saved.incident.inherit(&self.incident);
        for (load, h) in saved.loads.iter_mut().zip(&self.history) {
            load.boundary = saved.boundary;
            load.trips = h.trips;
            if let Some(s) = &mut load.short {
                s.value = h.policy.power.short;
            }
            if let Some(l) = &mut load.long {
                l.value = h.policy.power.long;
            }
        }
    }

    pub(super) fn compensate(&mut self, interval: VerifiedOff) -> Result<(), CoolingError> {
        let span = Duration::from_millis(50);
        if self.covered(interval)? < span {
            return Err(CoolingError::InvalidInterval);
        }
        self.cooled_until = interval.start + span;
        self.sequence += 1;
        self.observation.invalidate(self.observation.end);
        Ok(())
    }
}
