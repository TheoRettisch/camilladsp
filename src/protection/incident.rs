//! One bounded set of outstanding violations. Keep the first diagnostic even
//! when a later assessment invalidates the acknowledgement.
use super::{
    DestinationId, EngineId, Fault, FaultGeneration, Plan, PlanOrigin, PolicyId, Reason, plan,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Violation {
    pub first: Fault,
    pub latest: Fault,
    #[cfg(carmilla_peer)]
    pub occurrences: u64,
}

/// Read by reference. An external owner can copy this off the audio path for
/// exact comparison at reset. Never queue a reset here while awaiting cooling.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct Incident {
    pub(super) engine: EngineId,
    pub(super) primary: Option<Fault>,
    generation: FaultGeneration,
    continuity: u64,
    complete: bool,
    pub(super) members: Vec<Violation>,
}

impl Incident {
    pub fn members(&self) -> &[Violation] {
        &self.members
    }

    pub fn complete(&self) -> bool {
        self.complete
    }

    pub fn continuity(&self) -> u64 {
        self.continuity
    }

    pub fn generation(&self) -> FaultGeneration {
        self.generation
    }

    pub(super) fn invalidate(&mut self) {
        self.continuity += 1;
    }

    pub(super) fn clear(&mut self) {
        self.members.clear();
        self.primary = None;
    }

    pub(super) fn new(engine: EngineId, plan: &Plan) -> Self {
        // One slot per possible violation, including both DC signs, model
        // domain, and three policy-specific numerical failures. Budget by
        // destination so adding policies off-path never shrinks the reserve.
        let capacity = 14 * plan.destinations.len() + 2 * plan.geometry.lanes + 1;
        Self {
            engine,
            primary: None,
            generation: FaultGeneration(0),
            continuity: 0,
            complete: true,
            members: Vec::with_capacity(capacity),
        }
    }

    pub(super) fn inherit(&mut self, previous: &Self) {
        self.primary = previous.primary;
        self.generation = previous.generation;
        self.continuity = previous.continuity;
        self.complete = previous.complete;
        self.members.extend_from_slice(&previous.members);
    }
}

/// A terminal sample cannot distinguish continuous overload from a dip and
/// renewed crossing. Fold the ordered decisions while the samples are hot.
#[derive(Default, Debug)]
pub(super) struct Trace {
    pub first: Option<usize>,
    last: Option<(bool, bool)>,
    latest_rise: Option<usize>,
    #[cfg(carmilla_peer)]
    rises: u64,
    #[cfg(carmilla_peer)]
    starts_high: bool,
}

impl Trace {
    pub fn observe(&mut self, offset: usize, hit: bool) {
        self.observe_pair(offset, hit, false);
    }

    // Either trajectory can cross while the other stays high. Simultaneous
    // rises still describe one occurrence for this detector and destination.
    pub fn observe_pair(&mut self, offset: usize, candidate: bool, speaker: bool) {
        if candidate || speaker {
            self.first.get_or_insert(offset);
            if self
                .last
                .is_none_or(|(c, s)| (candidate && !c) || (speaker && !s))
            {
                if self.last.is_some() {
                    self.latest_rise = Some(offset);
                }
                #[cfg(carmilla_peer)]
                {
                    self.starts_high |= self.last.is_none();
                    self.rises += 1;
                }
            }
        }
        self.last = Some((candidate, speaker));
    }

    pub fn single(offset: usize, hit: bool) -> Self {
        let mut trace = Self::default();
        trace.observe(offset, hit);
        trace
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub(super) struct Slot {
    index: Option<usize>,
    active: bool,
}

#[derive(Default, Clone, Copy, Debug)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub(super) struct LoadTrips {
    reasons: [Slot; Reason::ModelDomain as usize + 1],
    numeric: [Slot; 3],
}

impl LoadTrips {
    pub fn power_trip(&self) -> bool {
        self.reasons[Reason::ShortPower as usize].index.is_some()
            || self.reasons[Reason::LongPower as usize].index.is_some()
    }
}

// Order within an assessment only. Never reprioritize a previous latch.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    class: u8,
    lane: Option<usize>,
    offset: usize,
    kind: usize,
    policy: PolicyId,
    destination: DestinationId,
}

pub(super) struct Assessment<'a> {
    incident: &'a mut Incident,
    origin: PlanOrigin,
    start: u64,
    observable: bool,
    latched: bool,
    rank: Option<Rank>,
    changed: bool,
    pub veto: bool,
}

impl<'a> Assessment<'a> {
    pub fn new(
        incident: &'a mut Incident,
        origin: PlanOrigin,
        start: u64,
        observable: bool,
    ) -> Self {
        Self {
            latched: incident.primary.is_some(),
            incident,
            origin,
            start,
            observable,
            rank: None,
            changed: false,
            veto: false,
        }
    }

    pub fn inhibited(&self) -> bool {
        self.incident.primary.is_some()
    }

    pub fn invalid(&mut self, slot: &mut Slot, reason: Reason, lane: Option<usize>, offset: usize) {
        self.record(
            slot,
            reason,
            Trace::single(offset, true),
            Rank {
                class: match reason {
                    Reason::Nonfinite => 0,
                    Reason::Coverage => 1,
                    _ => 2,
                },
                lane,
                offset,
                kind: 0,
                policy: PolicyId::default(),
                destination: DestinationId::default(),
            },
        );
    }

    pub fn targeted(
        &mut self,
        d: &plan::Destination,
        trips: &mut LoadTrips,
        reason: Reason,
        trace: Trace,
    ) {
        let slot = &mut trips.reasons[reason as usize];
        let class = match reason {
            Reason::Peak => 0,
            Reason::Excursion | Reason::ModelDomain => 3,
            _ => 4,
        };
        self.record(
            slot,
            reason,
            trace,
            Rank {
                class,
                lane: Some(d.lane),
                offset: 0,
                kind: reason.policy_slot(),
                policy: d.policies[reason.policy_slot()],
                destination: d.id,
            },
        );
    }

    pub fn numeric(
        &mut self,
        d: &plan::Destination,
        trips: &mut LoadTrips,
        kind: Reason,
        offset: usize,
    ) {
        let slot = match kind {
            Reason::DcFrozen => 0,
            Reason::TweeterLf => 1,
            Reason::Excursion => 2,
            _ => unreachable!("only these policies have independent numerical failures"),
        };
        self.record(
            &mut trips.numeric[slot],
            Reason::Numeric,
            Trace::single(offset, true),
            Rank {
                class: 2,
                lane: Some(d.lane),
                offset,
                kind: 1,
                policy: d.policies[kind.policy_slot()],
                destination: d.id,
            },
        );
    }

    fn record(&mut self, slot: &mut Slot, reason: Reason, trace: Trace, mut rank: Rank) {
        #[cfg(carmilla_peer)]
        let added = if self.observable {
            trace.rises - u64::from(slot.active && trace.starts_high)
        } else {
            u64::from(!slot.active)
        };
        let fresh = !slot.active || (self.observable && trace.latest_rise.is_some());
        if self.observable
            && let Some((candidate, speaker)) = trace.last
        {
            slot.active = candidate || speaker;
        } else if trace.first.is_some() {
            slot.active = true;
        }
        let Some(offset) = trace.first else { return };
        rank.offset = offset;
        let incident = &mut self.incident;
        if matches!(
            reason,
            Reason::Coverage | Reason::Nonfinite | Reason::Numeric
        ) {
            incident.complete = false;
        }
        if !fresh {
            return;
        }
        if !self.changed {
            incident.generation.0 += 1;
            self.changed = true;
        }
        let fault = Fault {
            engine: incident.engine,
            generation: incident.generation,
            origin: self.origin,
            reason,
            lane: rank.lane,
            frame: self.start + offset as u64,
            policy: rank.policy,
            destination: rank.destination,
        };
        if !self.latched && self.rank.is_none_or(|old| rank < old) {
            #[cfg(carmilla_peer)]
            if self.rank.is_none() {
                super::peer::detected(fault);
            }
            incident.primary = Some(fault);
            self.rank = Some(rank);
        }
        let mut latest = fault;
        if self.observable
            && let Some(rise) = trace.latest_rise
        {
            latest.frame = self.start + rise as u64;
        }
        if let Some(i) = slot.index {
            incident.members[i].latest = latest;
            #[cfg(carmilla_peer)]
            if let Some(count) = incident.members[i].occurrences.checked_add(added) {
                incident.members[i].occurrences = count;
            } else {
                incident.complete = false;
            }
        } else if incident.members.len() < incident.members.capacity() {
            slot.index = Some(incident.members.len());
            incident.members.push(Violation {
                first: fault,
                #[cfg(carmilla_peer)]
                occurrences: added,
                latest,
            });
        } else {
            incident.complete = false;
        }
    }
}
