//! Resolve one immutable detector plan before processing any samples.
use super::{
    Reason,
    policy::{Policy, PowerStep},
};
use crate::Res;
use camilladsp_schema::protection::{Instance, MAX_DESTINATIONS, Parameters, valid_id};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
struct Id([u8; 32]);
impl Id {
    fn new(s: &str) -> Res<Self> {
        if !valid_id(s) {
            return Err("invalid protection ID".into());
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct PolicyId(Id);

impl PolicyId {
    pub fn text(&self) -> Option<&str> {
        self.0.text()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct DestinationId(Id);

impl DestinationId {
    pub fn text(&self) -> Option<&str> {
        self.0.text()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Destination {
    pub id: DestinationId,
    pub lane: usize,
    pub policies: [PolicyId; Reason::Excursion as usize + 1],
    pub model: Option<super::excursion::Model>,
    pub peak: Option<f64>,
    pub policy: Policy,
}

// Bound the cached statistics and the per-destination filter/window storage
// separately from work per candidate. One work unit visits one sample of
// one lane or destination. Each destination has at most one of each policy.
const MAX_LANES: usize = 4096;
const MAX_WORK: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub rate: usize,
    pub block: usize,
    pub lanes: usize,
}

/// Identity of the calibrated output scales for this set of speakers.
/// The caller must change it when any scale changes, even with identical lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub struct CalibrationId(pub u64);

/// Only power and LF changed version. Earlier plans are for test replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(carmilla_peer, derive(serde::Serialize, serde::Deserialize))]
pub enum Revision {
    Historical,
    Corrected,
    SeparatePower,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub policy: PolicyId,
    pub destination: DestinationId,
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
    pub(super) calibration: CalibrationId,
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

    // BTreeMap order fixes destination indices and shared LF filter owners.
    // Peak has no history. Power limits can change without changing the EWMA.
    // For other policies require the same definition before reusing state.
    pub(crate) fn same_binding(&self, other: &Self) -> bool {
        self.geometry == other.geometry
            && self.calibration == other.calibration
            && self.revision == other.revision
            && self.parameters.signals == other.parameters.signals
            && self.parameters.destinations == other.parameters.destinations
            && self
                .destinations
                .iter()
                .zip(&other.destinations)
                .all(|(a, b)| {
                    a.policies.iter().zip(&b.policies).all(|(&old, &new)| {
                        match (self.instance(old), other.instance(new)) {
                            (None | Some(Instance::Peak { .. }), Some(Instance::Peak { .. })) => {
                                true
                            }
                            (
                                Some(Instance::ShortPower { .. }),
                                Some(Instance::ShortPower { .. }),
                            ) => a.policy.short_step == b.policy.short_step,
                            (
                                Some(Instance::LongPower { .. }),
                                Some(Instance::LongPower { .. }),
                            ) => a.policy.long_step == b.policy.long_step,
                            (old, new) => old == new,
                        }
                    })
                })
    }

    fn instance(&self, policy: PolicyId) -> Option<&Instance> {
        let name = policy.text()?;
        // Compilation fills slots only from this plan's immutable inventory.
        Some(&self.parameters.policies[name])
    }
}

fn power(field: &str, db: f64) -> Res<f64> {
    let value = 10f64.powf(db / 10.0);
    if db.is_finite() && db < 0.0 && value > 0.0 {
        Ok(value)
    } else {
        Err(
            format!("'{field}' must be finite, below 0 dBFS and representable as positive power")
                .into(),
        )
    }
}

fn positive(field: &str, value: f64) -> Res<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!("'{field}' must be finite and positive").into())
    }
}

fn frames(field: &str, seconds: f64, sample_rate: usize) -> Res<u64> {
    let count = (positive(field, seconds)? * sample_rate as f64).ceil();
    if count >= i64::MAX as f64 {
        return Err(format!("'{field}' exceeds the supported duration").into());
    }
    Ok(count as u64)
}

fn power_step(tau: f64, geometry: Geometry, revision: Revision) -> Res<PowerStep> {
    frames("tau_s", tau, geometry.rate)?;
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

impl Geometry {
    fn validate(self, count: usize) -> Res<()> {
        if self.rate == 0
            || self.rate > u32::MAX as usize
            || self.block == 0
            || !(1..=MAX_LANES).contains(&self.lanes)
            || !(1..=MAX_DESTINATIONS).contains(&count)
            || self.block > MAX_WORK / (self.lanes + count)
        {
            return Err(format!("unsupported protection geometry or processing capacity for {self:?} and {count} destinations").into());
        }
        Ok(())
    }
}

impl Plan {
    pub fn compile(
        parameters: Parameters,
        geometry: Geometry,
        calibration: CalibrationId,
    ) -> Res<Self> {
        Self::compile_revision(parameters, geometry, calibration, Revision::SeparatePower)
    }

    pub(super) fn compile_revision(
        parameters: Parameters,
        geometry: Geometry,
        calibration: CalibrationId,
        revision: Revision,
    ) -> Res<Self> {
        let count = parameters.destinations.len();
        geometry.validate(count)?;
        parameters.validate_inventory(geometry.lanes)?;
        let mut compiler = Compiler {
            geometry,
            revision,
            lf_sources: BTreeMap::new(),
            targets: Vec::new(),
            model_frames: 0,
        };
        let mut destinations = Vec::with_capacity(count);
        for (index, (id, source)) in parameters.destinations.iter().enumerate() {
            // Inventory validation resolved every source before plan preparation.
            let lane = parameters.signals[source].lane;
            let dest = compiler.destination(index, id, lane, &parameters.policies)?;
            destinations.push(dest);
        }
        let required_frames = compiler
            .targets
            .iter()
            .map(|t| t.effective_frames)
            .fold(geometry.block as u64, u64::max);
        Ok(Self {
            geometry,
            revision,
            destinations,
            calibration,
            model_frames: compiler.model_frames,
            required_frames,
            parameters,
            targets: compiler.targets,
        })
    }
}

struct Compiler {
    geometry: Geometry,
    revision: Revision,
    lf_sources: BTreeMap<(usize, u64), usize>,
    targets: Vec<Target>,
    model_frames: u64,
}

// Compare configured dB values before conversion to rounded linear power.
#[derive(Default)]
struct Limits {
    peak_db: f64,
    ceiling: Option<f64>,
    short: Option<(f64, f64)>,
    long: Option<(f64, f64)>,
}

impl Limits {
    fn level(&mut self, field: &str, db: f64) -> Res<f64> {
        let value = power(field, db)?;
        self.ceiling = Some(self.ceiling.map_or(db, |old| old.max(db)));
        Ok(value)
    }

    fn validate(self, id: &str) -> Res<()> {
        if self.ceiling.is_some_and(|db| db >= self.peak_db) {
            return Err(format!(
                "destination '{id}' requires sustained levels below the peak limit"
            )
            .into());
        }
        if let Some((db, tau)) = self.long
            && self.short.is_none_or(|(s, t)| db >= s || tau <= t)
        {
            return Err(format!("destination '{id}' requires short power with higher 'limit_dbfs' and shorter 'tau_s' than long power").into());
        }
        Ok(())
    }
}

impl Compiler {
    fn destination(
        &mut self,
        index: usize,
        id: &str,
        lane: usize,
        policies: &BTreeMap<String, Instance>,
    ) -> Res<Destination> {
        let mut dest = Destination {
            id: DestinationId(Id::new(id)?),
            lane,
            ..Default::default()
        };
        let mut limits = Limits::default();
        for (name, instance) in policies {
            if instance
                .targets()
                .binary_search_by(|s| s.as_str().cmp(id))
                .is_err()
            {
                continue;
            }
            let (reason, frames) = self
                .policy(instance, id, index, &mut dest, &mut limits)
                .map_err(|err| format!("policy '{name}' at destination '{id}', {err}"))?;
            let policy = PolicyId(Id::new(name)?);
            dest.policies[reason.policy_slot()] = policy;
            let version = match (reason, self.revision) {
                (Reason::ShortPower | Reason::LongPower, Revision::SeparatePower) => 3,
                (Reason::ShortPower | Reason::LongPower, Revision::Corrected)
                | (Reason::TweeterLf, Revision::Corrected | Revision::SeparatePower) => 2,
                _ => 1,
            };
            let block = self.geometry.block as u64;
            self.targets.push(Target {
                policy,
                destination: dest.id,
                lane,
                kind: reason.kind(),
                version,
                frames,
                effective_frames: frames.div_ceil(block) * block,
                lf: if reason == Reason::TweeterLf {
                    dest.policy.tweeter_lf.map(|lf| lf.measurement)
                } else {
                    None
                },
            });
        }
        limits.validate(id)?;
        Ok(dest)
    }

    fn policy(
        &mut self,
        instance: &Instance,
        id: &str,
        index: usize,
        dest: &mut Destination,
        limits: &mut Limits,
    ) -> Res<(Reason, u64)> {
        let geometry = self.geometry;
        let revision = self.revision;
        let sample_rate = geometry.rate;
        let block = geometry.block;
        let p = &mut dest.policy;
        Ok(match *instance {
            Instance::Peak { limit_dbfs, .. } => {
                if !(-120.0..=0.0).contains(&limit_dbfs) {
                    return Err("'limit_dbfs' must be between -120 and 0".into());
                }
                limits.peak_db = limit_dbfs;
                dest.peak = Some(10f64.powf(limit_dbfs / 20.0));
                (Reason::Peak, 0)
            }
            Instance::Rms {
                limit_dbfs, hold_s, ..
            } => {
                p.rms_limit = Some(limits.level("limit_dbfs", limit_dbfs)?);
                p.rms_frames = frames("hold_s", hold_s, sample_rate)?;
                (Reason::Rms, p.rms_frames)
            }
            Instance::ShortPower {
                limit_dbfs, tau_s, ..
            } => {
                p.short_limit = Some(limits.level("limit_dbfs", limit_dbfs)?);
                p.short_step = power_step(tau_s, geometry, revision)?;
                p.prearm_step = power_step(tau_s / 2.5, geometry, revision)?;
                limits.short = Some((limit_dbfs, tau_s));
                (
                    Reason::ShortPower,
                    frames("tau_s", 2.0 * tau_s, sample_rate)?,
                )
            }
            Instance::LongPower {
                limit_dbfs, tau_s, ..
            } => {
                p.long_limit = Some(limits.level("limit_dbfs", limit_dbfs)?);
                p.long_step = power_step(tau_s, geometry, revision)?;
                limits.long = Some((limit_dbfs, tau_s));
                (Reason::LongPower, 0)
            }
            Instance::CrestTone {
                min_rms_dbfs,
                max_crest_db,
                hold_s,
                ..
            } => {
                p.tone_limit = Some(limits.level("min_rms_dbfs", min_rms_dbfs)?);
                p.tone_crest = positive("max_crest_db", max_crest_db)?;
                p.tone_frames = frames("hold_s", hold_s, sample_rate)?;
                (Reason::Tone, p.tone_frames)
            }
            Instance::Excursion { ref model, .. } => {
                dest.model = Some(
                    super::excursion::Model::compile(model, id, sample_rate, block)
                        .map_err(|err| format!("'model' failed validation ({err})"))?,
                );
                let settling = block as u64 * u64::from(model.settle_blocks);
                self.model_frames = self.model_frames.max(settling);
                (Reason::Excursion, settling)
            }
            Instance::TweeterLf {
                expected_highpass_hz,
                limit_dbfs,
                energy_blocks,
                hold_blocks,
                ..
            } => {
                if !(1..=32).contains(&energy_blocks) {
                    return Err("'energy_blocks' must be between 1 and 32".into());
                }
                if !(1..=64).contains(&hold_blocks) {
                    return Err("'hold_blocks' must be between 1 and 64".into());
                }
                // Identical filters on a shared lane advance once per candidate.
                let source = *self
                    .lf_sources
                    .entry((dest.lane, expected_highpass_hz.to_bits()))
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
                    limit_power: power("limit_dbfs", limit_dbfs)?,
                });
                (Reason::TweeterLf, measurement.required_frames)
            }
            Instance::SignedDc {
                limit_fs,
                window_blocks,
                same_sign_windows,
                ..
            } => {
                if !(64..=192).contains(&window_blocks) {
                    return Err("'window_blocks' must be between 64 and 192".into());
                }
                if !(2..=8).contains(&same_sign_windows) {
                    return Err("'same_sign_windows' must be between 2 and 8".into());
                }
                if !(limit_fs > 0.0 && limit_fs <= 1.0) {
                    return Err("'limit_fs' must be positive and at most 1".into());
                }
                p.signed_dc = Some(super::policy::SignedDc {
                    limit_fs,
                    frames: block * usize::from(window_blocks),
                    window_blocks,
                    same_sign_windows,
                });
                // All factors are bounded above before widening.
                (
                    Reason::PositiveDc,
                    block as u64 * u64::from(window_blocks) * (1 + u64::from(same_sign_windows)),
                )
            }
            Instance::Frozen {
                floor_dbfs,
                crest_tolerance_db,
                quantum_db,
                hold_s,
                ..
            } => {
                p.freeze_floor = Some(limits.level("floor_dbfs", floor_dbfs)?);
                p.dc_tolerance = positive("crest_tolerance_db", crest_tolerance_db)?;
                p.epsilon = positive("quantum_db", quantum_db)?;
                p.dc_frames = frames("hold_s", hold_s, sample_rate)?;
                (Reason::DcFrozen, p.dc_frames)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protection::{
        Context, Main, Output, SignalEngine,
        tests::{CALIBRATION, GEOMETRY, parameters},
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
            let plan = Plan::compile(parameters(true), g, CALIBRATION).unwrap();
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
                Plan::compile(
                    parameters(true),
                    Geometry { rate, block, lanes },
                    CALIBRATION
                )
                .is_err()
            );
        }
    }

    #[test]
    fn invalid_levels_and_durations_identify_the_policy_destination_and_field() {
        for (limit, hold, field) in [(-12.0, 0.0, "hold_s"), (0.0, 0.01, "limit_dbfs")] {
            let mut params = parameters(false);
            params.policies.insert(
                "mid_rms".into(),
                Instance::Rms {
                    targets: vec!["mid_l".into()],
                    limit_dbfs: limit,
                    hold_s: hold,
                },
            );
            let err = Plan::compile(params, GEOMETRY, CALIBRATION)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("mid_rms") && err.contains("mid_l") && err.contains(field),
                "{err}"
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
                Plan::compile(params, GEOMETRY, CALIBRATION).is_err(),
                "{path}"
            );
        }
        let duplicate = r#"{"signals":{"a":{"lane":0,"role":"sub"},"a":{"lane":1,"role":"sub"}},"destinations":{"s":"a"},"policies":{}}"#;
        assert!(serde_json::from_str::<Parameters>(duplicate).is_err());
    }
}
