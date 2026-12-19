//! Detector configuration and final guard validation for v5 graphs.
//! Numerical preparation at the effective geometry belongs to the signal engine.
use crate::{
    Res,
    config::{self, Configuration, Issue, Issues, PipelineStep, issue_path},
    filters::fftconv::ImpulseCache,
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error, MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt,
    marker::PhantomData,
    num::NonZeroUsize,
};

/// Minimum coverage supplied separately by the launcher. Only the mapping and
/// required policy kinds are compared. Limit approval belongs to Watchdog.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirements {
    pub calibration: u64,
    pub targets: Parameters,
}

/// An additive view of a v5 document, including its final guard.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    #[serde(flatten)]
    pub config: Configuration,
    #[serde(default)]
    pub protection: Option<Guard>,
}

impl Graph {
    /// Offline validation accepts ordinary graphs and makes no playback decision.
    pub fn validate(&mut self, filename: Option<&str>) -> Result<ImpulseCache, Issues> {
        let impulses =
            config::validate_graph(&mut self.config, filename, self.protection.as_ref())?;
        if let Some(guard) = &self.protection {
            guard.coverage()?;
        }
        Ok(impulses)
    }

    /// Resolve v5 overrides and pipeline references and check the required speaker
    /// mapping and policy kinds against an independent inventory. The engine still
    /// checks the build and compiles these parameters at the resolved geometry.
    pub fn validate_managed(
        &mut self,
        filename: Option<&str>,
        required: &Parameters,
    ) -> Result<(ImpulseCache, Parameters), Issues> {
        let guard = self.protection.as_ref().ok_or_else(|| {
            Issue::invalid(issue_path!["protection"], "Missing required final guard")
        })?;
        let impulses = config::validate_graph(&mut self.config, filename, Some(guard))?;
        if guard.mode != Some(Mode::Managed) {
            return Err(Issue::invalid(
                issue_path!["protection", "mode"],
                "The final guard requires explicit Managed mode",
            )
            .into());
        }
        let covered = guard.coverage()?;
        let expected = required.coverage(guard.channels.get()).map_err(|e| {
            Issue::invalid(
                issue_path!["protection"],
                format!("Invalid required inventory: {e}"),
            )
        })?;
        if guard.parameters.signals != required.signals
            || guard.parameters.destinations != required.destinations
            || !expected.is_subset(&covered)
        {
            return Err(Issue::invalid(
                issue_path!["protection", "parameters"],
                "Missing required target coverage or changed speaker mapping",
            )
            .into());
        }
        Ok((impulses, guard.parameters.clone()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Mode {
    SignalOnly,
    Managed,
}

/// Referenced by name from the final Processor step. The width includes
/// every output, even lanes without a destination-specific policy.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub name: String,
    pub channels: NonZeroUsize,
    #[serde(default)]
    pub mode: Option<Mode>,
    pub parameters: Parameters,
}

impl Guard {
    fn coverage(&self) -> Result<Coverage<'_>, Issue> {
        self.parameters
            .coverage(self.channels.get())
            .map_err(|e| Issue::invalid(issue_path!["protection", "parameters"], e.to_string()))
    }

    /// Return the ordinary steps only after accounting for the entire pipeline.
    pub(crate) fn validate<'a>(
        &self,
        conf: &'a Configuration,
    ) -> Result<&'a [PipelineStep], Issue> {
        if self.name.trim().is_empty()
            || conf
                .processors
                .as_ref()
                .is_some_and(|p| p.contains_key(&self.name))
        {
            return Err(Issue::invalid(
                issue_path!["protection", "name"],
                "The guard needs a nonempty, distinct processor name",
            ));
        }
        let steps = conf.pipeline.as_deref().unwrap_or_default();
        let mut guards = steps.iter().enumerate().filter_map(|(i, step)| match step {
            PipelineStep::Processor(p) if p.name == self.name => Some((i, p)),
            _ => None,
        });
        let Some((index, step)) = guards.next() else {
            return Err(Issue::invalid(
                issue_path!["pipeline"],
                "Missing final guard",
            ));
        };
        if guards.next().is_some() {
            return Err(Issue::invalid(issue_path!["pipeline"], "Duplicate guard"));
        }
        if step.is_bypassed() {
            return Err(Issue::invalid(
                issue_path!["pipeline", index, "bypassed"],
                "The guard cannot be bypassed",
            ));
        }
        if index + 1 != steps.len() {
            return Err(Issue::invalid(
                issue_path!["pipeline", index],
                "The guard must be the final step",
            ));
        }
        let lanes = conf.devices.playback.channels();
        if self.channels.get() != lanes {
            return Err(Issue::invalid(
                issue_path!["protection", "channels"],
                format!("The guard must cover all {lanes} playback channels"),
            ));
        }
        Ok(&steps[..index])
    }
}

pub const MAX_DESTINATIONS: usize = 1024;
const POLICIES_PER_DESTINATION: usize = 9;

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
                if !valid_id(&key)
                    || entries.contains_key(&key)
                    || entries.len() == MAX_DESTINATIONS * POLICIES_PER_DESTINATION
                {
                    return Err(A::Error::custom(format!(
                        "invalid, duplicate or excess protection ID '{key}'"
                    )));
                }
                entries.insert(key, map.next_value()?);
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_map(Unique(PhantomData))
}

pub fn valid_id(s: &str) -> bool {
    (1..=31).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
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
        model: Box<Pack>,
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
    pub fn targets(&self) -> &[String] {
        match self {
            Self::Peak { targets, .. }
            | Self::Rms { targets, .. }
            | Self::ShortPower { targets, .. }
            | Self::LongPower { targets, .. }
            | Self::CrestTone { targets, .. }
            | Self::Excursion { targets, .. }
            | Self::TweeterLf { targets, .. }
            | Self::SignedDc { targets, .. }
            | Self::Frozen { targets, .. } => targets,
        }
    }
}

type Coverage<'a> = HashSet<(&'a str, std::mem::Discriminant<Instance>)>;

impl Parameters {
    /// Check inventory and coverage before preparing any numerical state.
    pub fn validate_inventory(&self, channels: usize) -> Res<()> {
        self.coverage(channels).map(drop)
    }

    fn coverage(&self, channels: usize) -> Res<Coverage<'_>> {
        let count = self.destinations.len();
        if !(1..=MAX_DESTINATIONS).contains(&count) {
            return Err(format!("expected 1 to {MAX_DESTINATIONS} protection destinations").into());
        }
        if self.signals.is_empty() || self.signals.len() > channels {
            return Err(format!("expected 1 to {channels} protection signals").into());
        }
        let mut remaining = POLICIES_PER_DESTINATION * count;
        if self.policies.is_empty() || self.policies.len() > remaining {
            return Err(format!("expected 1 to {remaining} protection policies").into());
        }
        let mut lanes = BTreeSet::new();
        for (name, signal) in &self.signals {
            if !valid_id(name) {
                return Err(format!("invalid signal ID '{name}'").into());
            }
            if signal.lane >= channels || !lanes.insert(signal.lane) {
                return Err(format!(
                    "signal '{name}' has duplicate or out-of-range lane {}",
                    signal.lane
                )
                .into());
            }
            if !self.destinations.values().any(|s| s == name) {
                return Err(format!("unused protection signal '{name}'").into());
            }
        }
        for (name, source) in &self.destinations {
            if !valid_id(name) {
                return Err(format!("invalid destination ID '{name}'").into());
            }
            if !self.signals.contains_key(source) {
                return Err(
                    format!("destination '{name}' refers to unknown signal '{source}'").into(),
                );
            }
        }
        let mut covered = Coverage::new();
        for (name, instance) in &self.policies {
            if !valid_id(name) {
                return Err(format!("invalid policy ID '{name}'").into());
            }
            let targets = instance.targets();
            if targets.is_empty()
                || targets.len() > remaining
                || targets.windows(2).any(|w| w[0] >= w[1])
            {
                return Err(format!(
                    "policy '{name}' requires a nonempty, bounded, strictly sorted list of targets"
                )
                .into());
            }
            remaining -= targets.len();
            for id in targets {
                let source = self
                    .destinations
                    .get(id)
                    .ok_or_else(|| format!("policy '{name}' targets unknown destination '{id}'"))?;
                if !covered.insert((id, std::mem::discriminant(instance))) {
                    return Err(format!("policy '{name}' overlaps another policy of the same kind at destination '{id}'").into());
                }
                let role = self.signals[source].role;
                match instance {
                    Instance::CrestTone { .. } | Instance::TweeterLf { .. }
                        if role != Role::Tweeter =>
                    {
                        return Err(format!(
                            "policy '{name}' requires a tweeter at destination '{id}'"
                        )
                        .into());
                    }
                    Instance::Excursion { .. } if role == Role::Tweeter || targets.len() != 1 => {
                        return Err(format!(
                            "policy '{name}' requires one sub or midwoofer destination, got '{id}'"
                        )
                        .into());
                    }
                    _ => {}
                }
            }
        }
        Ok(covered)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub re_ohm: f64,
    pub le_h: f64,
    pub bl_n_per_a: f64,
    pub mms_kg: f64,
    pub rms_ns_per_m: f64,
    pub cms_m_per_n: f64,
    pub sd_m2: f64,
    pub vb_m3: f64,
    pub rho_kg_per_m3: f64,
    pub c_m_per_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    #[serde(rename = "type")]
    pub model_type: String,
    pub registration: String,
    pub destination_id: String,
    pub loading: String,
    pub sample_rate_hz: u32,
    pub si: Driver,
    pub settle_blocks: u16,
    pub volts_peak_per_fs: f64,
    pub terminal_peak_bound_v: f64,
    pub limit_mm_one_way: f64,
    pub error_margin_mm: f64,
    pub validated_error_mm: f64,
    pub transition_error_mm: f64,
    pub calibration_sha256: String,
    pub coefficient_words: [String; 12],
}
