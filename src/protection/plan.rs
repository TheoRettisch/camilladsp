//! Resolve one immutable detector plan before processing any samples.
use super::{
    Reason,
    policy::{Policy, PowerStep},
};
use crate::Res;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error, MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    marker::PhantomData,
};

fn invalid(message: &str) -> Box<dyn std::error::Error> {
    message.into()
}

// Serde's ordinary BTreeMap deserializer silently overwrites duplicate keys.
fn unique<'de, D, V>(deserializer: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Unique<V>(PhantomData<V>);
    impl<'de, V: Deserialize<'de>> Visitor<'de> for Unique<V> {
        type Value = BTreeMap<String, V>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a mapping with unique protection IDs")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some(key) = map.next_key::<String>()? {
                if !Id::valid(&key)
                    || entries.contains_key(&key)
                    || entries.len() == MAX_DESTINATIONS * 9
                {
                    return Err(A::Error::custom(
                        "invalid, duplicate or excess protection ID",
                    ));
                }
                entries.insert(key, map.next_value()?);
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_map(Unique(PhantomData))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(pub(super) [u8; 32]);
impl Id {
    pub(super) fn valid(s: &str) -> bool {
        (1..=31).contains(&s.len())
            && s.as_bytes()[0].is_ascii_lowercase()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
    pub(super) fn new(s: &str) -> Res<Self> {
        if !Self::valid(s) {
            return Err(invalid("invalid protection ID"));
        }
        let mut id = Self::default();
        id.0[..s.len()].copy_from_slice(s.as_bytes());
        Ok(id)
    }
    pub fn text(&self) -> Option<&str> {
        let len = self.0.iter().position(|b| *b == 0)?;
        (len > 0)
            .then(|| std::str::from_utf8(&self.0[..len]).ok())
            .flatten()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    #[serde(deserialize_with = "unique")]
    pub signals: BTreeMap<String, Signal>,
    #[serde(deserialize_with = "unique")]
    pub destinations: BTreeMap<String, String>,
    #[serde(deserialize_with = "unique")]
    pub policies: BTreeMap<String, Instance>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Tweeter,
    Midwoofer,
    Sub,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub lane: usize,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Instance {
    Peak {
        targets: Vec<String>,
        limit_dbfs: f64,
    },
    Rms {
        targets: Vec<String>,
        limit_dbfs: f64,
        hold_s: f64,
    },
    ShortPower {
        targets: Vec<String>,
        limit_dbfs: f64,
        tau_s: f64,
    },
    LongPower {
        targets: Vec<String>,
        limit_dbfs: f64,
        tau_s: f64,
    },
    CrestTone {
        targets: Vec<String>,
        min_rms_dbfs: f64,
        max_crest_db: f64,
        hold_s: f64,
    },
    Excursion {
        targets: Vec<String>,
        model: Box<super::excursion::Pack>,
    },
    TweeterLf {
        targets: Vec<String>,
        expected_highpass_hz: f64,
        limit_dbfs: f64,
        energy_blocks: u8,
        hold_blocks: u8,
    },
    SignedDc {
        targets: Vec<String>,
        limit_fs: f64,
        window_blocks: u8,
        same_sign_windows: u8,
    },
    Frozen {
        targets: Vec<String>,
        floor_dbfs: f64,
        crest_tolerance_db: f64,
        quantum_db: f64,
        hold_s: f64,
    },
}
impl Instance {
    fn descriptor(&self) -> (&[String], Reason) {
        match self {
            Self::Excursion { targets, .. } => (targets, Reason::Excursion),
            Self::TweeterLf { targets, .. } => (targets, Reason::TweeterLf),
            Self::SignedDc { targets, .. } => (targets, Reason::PositiveDc),
            Self::Peak { targets, .. } => (targets, Reason::Peak),
            Self::Rms { targets, .. } => (targets, Reason::Rms),
            Self::ShortPower { targets, .. } => (targets, Reason::ShortPower),
            Self::LongPower { targets, .. } => (targets, Reason::LongPower),
            Self::CrestTone { targets, .. } => (targets, Reason::Tone),
            Self::Frozen { targets, .. } => (targets, Reason::DcFrozen),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Destination {
    pub id: Id,
    pub lane: usize,
    pub policies: [Id; Reason::Excursion as usize + 1],
    pub model: Option<super::excursion::Model>,
    pub peak: Option<f64>,
    pub policy: Policy,
}

// Bound the cached statistics and the per-destination filter/window storage
// separately from work per candidate. One work unit visits one sample of
// one lane or destination. Each destination has at most one of each policy.
const MAX_LANES: usize = 4096;
const MAX_DESTINATIONS: usize = 1024;
const MAX_WORK: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub rate: usize,
    pub block: usize,
    pub lanes: usize,
}

/// Select the reference explicitly. Only power and LF changed version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revision {
    Historical,
    Corrected,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub policy: Id,
    pub destination: Id,
    pub lane: usize,
    pub kind: &'static str,
    pub version: u8,
    /// Observation contribution before and after rounding up to a complete block.
    pub frames: u64,
    pub effective_frames: u64,
    pub lf: Option<super::Measurement>,
}

#[derive(Debug)]
pub struct Plan {
    pub(super) geometry: Geometry,
    pub(super) revision: Revision,
    pub(super) destinations: Vec<Destination>,
    pub(super) peak_floor: Vec<f64>,
    pub(super) model_frames: u64,
    pub(super) required_frames: u64,
    parameters: Parameters,
    targets: Vec<Target>,
}

impl Plan {
    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn parameters(&self) -> &Parameters {
        &self.parameters
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn required_frames(&self) -> u64 {
        self.required_frames
    }

    // A changed threshold keeps the same thermal state. A changed tau does not.
    pub(super) fn same_binding(&self, other: &Self) -> bool {
        self.geometry == other.geometry
            && self.revision == other.revision
            && self.parameters.signals == other.parameters.signals
            && self.parameters.destinations == other.parameters.destinations
            && self
                .destinations
                .iter()
                .zip(&other.destinations)
                .all(|(a, b)| {
                    a.policy.short_step == b.policy.short_step
                        && a.policy.long_step == b.policy.long_step
                        && self.model(a) == other.model(b)
                })
    }

    pub(super) fn same_load(&self, other: &Self, id: Id) -> bool {
        let name = id.text().unwrap();
        let signal = &self.parameters.destinations[name];
        self.geometry.rate == other.geometry.rate
            && self.revision == other.revision
            && signal == &other.parameters.destinations[name]
            && self.parameters.signals[signal] == other.parameters.signals[signal]
    }

    fn model(&self, dest: &Destination) -> Option<&super::Pack> {
        let id = dest.policies[Reason::Excursion as usize].text()?;
        match &self.parameters.policies[id] {
            Instance::Excursion { model, .. } => Some(model),
            _ => unreachable!(),
        }
    }
}

fn power(db: f64) -> Res<f64> {
    let value = 10f64.powf(db / 10.0);
    if db.is_finite() && db < 0.0 && value > 0.0 {
        Ok(value)
    } else {
        Err(invalid("invalid protection level"))
    }
}
fn positive(value: f64) -> Res<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(invalid("invalid positive protection parameter"))
    }
}
fn frames(seconds: f64, sample_rate: usize) -> Res<u64> {
    let count = (positive(seconds)? * sample_rate as f64).ceil();
    if count >= i64::MAX as f64 {
        return Err(invalid("protection duration overflow"));
    }
    Ok(count as u64)
}
fn power_step(tau: f64, geometry: Geometry, revision: Revision) -> Res<PowerStep> {
    frames(tau, geometry.rate)?;
    let per_block = revision == Revision::Historical;
    let exponent = if per_block {
        -(geometry.block as f64 / geometry.rate as f64) / tau
    } else {
        -1.0 / (geometry.rate as f64 * tau)
    };
    Ok(PowerStep {
        per_block,
        gain: -exponent.exp_m1(),
        decay: exponent.exp(),
        tau,
    })
}

impl Parameters {
    pub fn compile(self, geometry: Geometry, revision: Revision) -> Res<Plan> {
        let Geometry {
            rate: sample_rate,
            block,
            lanes: channels,
        } = geometry;
        let count = self.destinations.len();
        if sample_rate == 0
            || sample_rate > u32::MAX as usize
            || block == 0
            || !(1..=MAX_LANES).contains(&channels)
            || !(1..=MAX_DESTINATIONS).contains(&count)
            || block > MAX_WORK / (channels + count)
        {
            return Err(invalid(
                "unsupported protection geometry or processing capacity",
            ));
        }
        if self.signals.is_empty()
            || self.signals.len() > channels
            || self.policies.is_empty()
            || self.policies.len() > 9 * count
        {
            return Err(invalid("invalid signal or policy inventory"));
        }
        let mut lanes = BTreeSet::new();
        for (name, signal) in &self.signals {
            Id::new(name)?;
            if signal.lane >= channels
                || !lanes.insert(signal.lane)
                || !self.destinations.values().any(|s| s == name)
            {
                return Err(invalid("unused signal, duplicate or out-of-range lane"));
            }
        }
        let mut remaining = 9 * count;
        for (name, instance) in &self.policies {
            Id::new(name)?;
            let (targets, _) = instance.descriptor();
            if targets.is_empty()
                || targets.len() > remaining
                || targets.windows(2).any(|w| w[0] >= w[1])
                || targets.iter().any(|s| !self.destinations.contains_key(s))
            {
                return Err(invalid(
                    "empty, unsorted, repeated or unknown policy target",
                ));
            }
            remaining -= targets.len();
        }
        let mut destinations = Vec::with_capacity(count);
        let mut peak_floor = vec![f64::INFINITY; channels];
        let mut required_frames = block as u64;
        let mut model_frames = 0;
        let mut lf_sources = BTreeMap::new();
        let mut resolved = Vec::new();
        for (index, (id, source)) in self.destinations.iter().enumerate() {
            let signal = self
                .signals
                .get(source)
                .ok_or("unknown destination signal")?;
            let mut dest = Destination {
                id: Id::new(id)?,
                lane: signal.lane,
                ..Default::default()
            };
            let mut peak_db = 0.0;
            let mut ceiling = f64::NEG_INFINITY;
            let (mut short, mut long) = (None, None);
            for (name, instance) in &self.policies {
                let (targets, reason) = instance.descriptor();
                if targets.binary_search(id).is_err() {
                    continue;
                }
                let slot = &mut dest.policies[reason.policy_slot()];
                if *slot != Id::default() {
                    return Err(invalid("overlapping kind and destination"));
                }
                *slot = Id::new(name)?;
                let p = &mut dest.policy;
                let q = match *instance {
                    Instance::Peak { limit_dbfs, .. } => {
                        if !(-120.0..=0.0).contains(&limit_dbfs) {
                            return Err(invalid("invalid peak threshold"));
                        }
                        peak_db = limit_dbfs;
                        let limit = 10f64.powf(peak_db / 20.0);
                        dest.peak = Some(limit);
                        peak_floor[dest.lane] = peak_floor[dest.lane].min(limit);
                        0
                    }
                    Instance::Rms {
                        limit_dbfs, hold_s, ..
                    } => {
                        ceiling = ceiling.max(limit_dbfs);
                        p.rms_limit = Some(power(limit_dbfs)?);
                        p.rms_frames = frames(hold_s, sample_rate)?;
                        p.rms_frames
                    }
                    Instance::ShortPower {
                        limit_dbfs, tau_s, ..
                    } => {
                        ceiling = ceiling.max(limit_dbfs);
                        p.short_limit = Some(power(limit_dbfs)?);
                        p.short_step = power_step(tau_s, geometry, revision)?;
                        p.prearm_step = power_step(tau_s / 2.5, geometry, revision)?;
                        short = Some((limit_dbfs, tau_s));
                        frames(2.0 * tau_s, sample_rate)?
                    }
                    Instance::LongPower {
                        limit_dbfs, tau_s, ..
                    } => {
                        ceiling = ceiling.max(limit_dbfs);
                        p.long_limit = Some(power(limit_dbfs)?);
                        p.long_step = power_step(tau_s, geometry, revision)?;
                        long = Some((limit_dbfs, tau_s));
                        0
                    }
                    Instance::CrestTone {
                        min_rms_dbfs,
                        max_crest_db,
                        hold_s,
                        ..
                    } => {
                        if signal.role != Role::Tweeter {
                            return Err(invalid("crest tone requires tweeter"));
                        }
                        ceiling = ceiling.max(min_rms_dbfs);
                        p.tone_limit = Some(power(min_rms_dbfs)?);
                        p.tone_crest = positive(max_crest_db)?;
                        p.tone_frames = frames(hold_s, sample_rate)?;
                        p.tone_frames
                    }
                    Instance::Excursion { ref model, .. } => {
                        if signal.role == Role::Tweeter || targets.len() != 1 {
                            return Err(invalid(
                                "excursion requires one sub or midwoofer destination",
                            ));
                        }
                        dest.model = Some(model.compile(id, sample_rate, block)?);
                        model_frames =
                            model_frames.max(block as u64 * u64::from(model.settle_blocks));
                        block as u64 * u64::from(model.settle_blocks)
                    }
                    Instance::TweeterLf {
                        expected_highpass_hz,
                        limit_dbfs,
                        energy_blocks,
                        hold_blocks,
                        ..
                    } => {
                        if signal.role != Role::Tweeter
                            || !(1..=32).contains(&energy_blocks)
                            || !(1..=64).contains(&hold_blocks)
                        {
                            return Err(invalid(
                                "invalid tweeter LF role, integration or persistence",
                            ));
                        }
                        // Identical filters on a shared lane advance once per candidate.
                        let source = *lf_sources
                            .entry((signal.lane, expected_highpass_hz.to_bits()))
                            .or_insert(index);
                        let measurement = super::Measurement::compile(
                            expected_highpass_hz,
                            geometry,
                            energy_blocks,
                            hold_blocks,
                        )?;
                        p.tweeter_lf = Some(super::tweeter_lf::TweeterLf {
                            measurement,
                            revision,
                            source,
                            limit_power: power(limit_dbfs)?,
                        });
                        measurement.required_frames
                    }
                    Instance::SignedDc {
                        limit_fs,
                        window_blocks,
                        same_sign_windows,
                        ..
                    } => {
                        if !(64..=192).contains(&window_blocks)
                            || !(2..=8).contains(&same_sign_windows)
                            || !(limit_fs > 0.0 && limit_fs <= 1.0)
                        {
                            return Err(invalid("invalid signed DC window, persistence or limit"));
                        }
                        p.signed_dc = Some(super::policy::SignedDc {
                            limit_fs,
                            frames: block * usize::from(window_blocks),
                            window_blocks,
                            same_sign_windows,
                        });
                        // All factors are bounded above before widening.
                        block as u64 * u64::from(window_blocks) * (1 + u64::from(same_sign_windows))
                    }
                    Instance::Frozen {
                        floor_dbfs,
                        crest_tolerance_db,
                        quantum_db,
                        hold_s,
                        ..
                    } => {
                        ceiling = ceiling.max(floor_dbfs);
                        p.freeze_floor = Some(power(floor_dbfs)?);
                        p.dc_tolerance = positive(crest_tolerance_db)?;
                        p.epsilon = positive(quantum_db)?;
                        p.dc_frames = frames(hold_s, sample_rate)?;
                        p.dc_frames
                    }
                };
                let version = match reason {
                    Reason::ShortPower | Reason::LongPower | Reason::TweeterLf
                        if revision == Revision::Corrected =>
                    {
                        2
                    }
                    _ => 1,
                };
                let effective_frames = q.div_ceil(block as u64) * block as u64;
                required_frames = required_frames.max(effective_frames);
                resolved.push(Target {
                    policy: *slot,
                    destination: dest.id,
                    lane: dest.lane,
                    kind: reason.kind(),
                    version,
                    frames: q,
                    effective_frames,
                    lf: if reason == Reason::TweeterLf {
                        p.tweeter_lf.map(|lf| lf.measurement)
                    } else {
                        None
                    },
                });
            }
            if ceiling >= peak_db
                || long.is_some_and(|(db, tau)| short.is_none_or(|(s, t)| db >= s || tau <= t))
            {
                return Err(invalid(
                    "incompatible destination thresholds or power time constants",
                ));
            }
            destinations.push(dest);
        }
        Ok(Plan {
            geometry,
            revision,
            destinations,
            peak_floor,
            model_frames,
            required_frames,
            parameters: self,
            targets: resolved,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protection::{
        Context, Main, Output, SignalEngine,
        tests::{GEOMETRY, parameters},
    };
    use serde_json::json;

    #[test]
    fn actual_geometry_sets_hold_and_bounds_untargeted_work() {
        for (rate, block, lanes, expected) in [
            (44100, 256, 24, 88320),
            (48000, 256, 24, 96000),
            (96000, 127, 40, 192024),
            (32000, 64, 6, 64000),
        ] {
            let g = Geometry { rate, block, lanes };
            let plan = parameters(true).compile(g, Revision::Corrected).unwrap();
            assert_eq!(plan.required_frames(), expected);
            let mut e = SignalEngine::new(plan, Context::Normal);
            let mut a = vec![vec![0.01; block]; lanes];
            a[lanes - 1][block - 1] = f64::NAN;
            assert_eq!(
                e.process(&mut a, block, Main::Observable, false),
                Output::Silence
            );
            let trip = e.fault().unwrap();
            assert_eq!((trip.lane, trip.frame), (Some(lanes - 1), block as u64 - 1));
        }
        for (rate, block, lanes) in [
            (0, 256, 24),
            (44100, 0, 24),
            (48000, 256, 5),
            (96000, usize::MAX, 6),
            (48000, 1024, 4096),
        ] {
            assert!(
                parameters(true)
                    .compile(Geometry { rate, block, lanes }, Revision::Historical)
                    .is_err()
            );
        }
    }

    #[test]
    fn ambiguous_and_infeasible_plans_fail_before_processing() {
        let p = serde_json::to_value(parameters(false)).unwrap();
        for (path, value) in [
            ("/signals/high_l/lane", json!(1)),
            ("/destinations/tw_l", json!("unknown")),
            ("/policies/hf_peak/targets", json!([])),
            ("/policies/hf_peak/targets", json!(["tw_l", "tw_l"])),
            ("/policies/hf_peak/targets", json!(["missing"])),
            ("/policies/hf_freeze/hold_s", json!(1e25)),
            ("/policies/hf_freeze/floor_dbfs", json!(-0.2)),
            ("/policies/hf_freeze", p["policies"]["hf_peak"].clone()),
            (
                "/policies",
                json!({"long":{"kind":"long_power","targets":["tw_l"],"limit_dbfs":-20.0,"tau_s":5.0}}),
            ),
        ] {
            let mut bad = p.clone();
            *bad.pointer_mut(path).unwrap() = value;
            let params: Parameters = serde_json::from_value(bad).unwrap();
            assert!(
                params.compile(GEOMETRY, Revision::Corrected).is_err(),
                "{path}"
            );
        }
        let duplicate = r#"{"signals":{"a":{"lane":0,"role":"sub"},"a":{"lane":1,"role":"sub"}},"destinations":{"s":"a"},"policies":{}}"#;
        assert!(serde_json::from_str::<Parameters>(duplicate).is_err());
    }
}
