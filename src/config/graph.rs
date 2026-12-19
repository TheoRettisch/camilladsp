//! Offline graph preparation. No path from this model starts a pipeline or opens a device.
use super::{ConfigChange, PlaybackDevice, config_diff};
use crate::{
    Res,
    protection::{CalibrationId, Context, Geometry, Parameters, Plan, SignalEngine},
};
use camilladsp_schema::filters::fftconv::ImpulseCache;
pub use camilladsp_schema::protection::Graph;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

/// Identifies a single prepared graph in this process only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphId(u64);

impl GraphId {
    fn new() -> Res<Self> {
        // A retirement for a different preview must not match, even on its first edit.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map(Self)
            .map_err(|_| "Graph identity exhausted".into())
    }
}

/// Independent observations supplied by the rehearsal, never by the graph.
pub struct Retirement {
    pub id: GraphId,
    pub output_retired: bool,
    pub commands_retired: bool,
    pub evidence_retired: bool,
    pub inhibited: bool,
}

impl Retirement {
    fn verify(self, current: GraphId) -> Res<()> {
        if self.id != current
            || !self.output_retired
            || !self.commands_retired
            || !self.evidence_retired
            || !self.inhibited
        {
            return Err("Incomplete retirement under inhibition".into());
        }
        Ok(())
    }
}

struct Binding {
    graph: Graph,
    impulses: ImpulseCache,
    id: GraphId,
}

impl Binding {
    fn admit(
        mut graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
        required: &Parameters,
    ) -> Res<(Self, Plan)> {
        let (impulses, parameters) = graph.validate_managed(filename, required)?;
        let devices = &graph.config.devices;
        if !matches!(devices.playback, PlaybackDevice::Alsa { .. })
            || !cfg!(all(target_os = "linux", not(feature = "threaded-alsa")))
        {
            return Err("Protected playback requires standard ALSA".into());
        }
        if cfg!(camillafloat_f32) {
            return Err("Protected graphs require f64 samples".into());
        }
        let geometry = Geometry {
            rate: devices.samplerate(),
            block: devices.chunksize(),
            lanes: devices.playback.channels(),
        };
        let plan = Plan::compile(parameters, geometry, calibration)?;
        Ok((
            Self {
                graph,
                impulses,
                id: GraphId::new()?,
            },
            plan,
        ))
    }
}

/// Supplied independently of the file. The executable has no trusted source yet.
#[derive(Clone, Copy)]
pub(crate) struct Requirements<'a> {
    pub calibration: CalibrationId,
    pub targets: &'a Parameters,
}

/// Check the file before either caller submits it. The v5 command carries the
/// resolved pipeline (including its guard reference) and the validated taps.
/// It cannot carry an installed guard or attest negotiated device capabilities.
pub(crate) fn file_candidate(
    path: &str,
    requirements: Option<Requirements<'_>>,
) -> Res<crate::ControllerMessage> {
    let document = std::fs::read_to_string(path)
        .map_err(|err| format!("Could not read config file '{path}': {err}"))?;
    let graph = yaml_serde::from_str(&document)?;
    let requirements = requirements.ok_or("Missing trusted protection requirements")?;
    let (binding, _plan) = Binding::admit(
        graph,
        Some(path),
        requirements.calibration,
        requirements.targets,
    )?;
    Ok(crate::ControllerMessage::ConfigChanged(
        Box::new(binding.graph.config),
        binding.impulses,
    ))
}

/// No configuration-only command can establish a managed installation.
pub(crate) fn require_installation() -> Res<()> {
    Err("Managed playback installation is unavailable".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Held,
    Stopped,
}

/// The guard stays in the pipeline. No opening operation or executable configuration
/// is available from the preview, even if the detector has completed observation.
pub struct Preview<'a> {
    binding: Binding,
    detector: SignalEngine,
    required: &'a Parameters,
    state: State,
}

impl<'a> Preview<'a> {
    /// Supply the required coverage independently of the editable document.
    pub fn prepare(
        graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
        required: &'a Parameters,
    ) -> Res<Self> {
        let (binding, plan) = Binding::admit(graph, filename, calibration, required)?;
        Ok(Self {
            binding,
            detector: SignalEngine::new(plan, Context::PreRelease),
            required,
            state: State::Held,
        })
    }

    pub fn id(&self) -> GraphId {
        self.binding.id
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn graph(&self) -> &Graph {
        &self.binding.graph
    }

    pub fn plan(&self) -> &Plan {
        self.detector.plan()
    }

    pub fn impulses(&self) -> &ImpulseCache {
        &self.binding.impulses
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn detector(&mut self) -> &mut SignalEngine {
        &mut self.detector
    }

    /// Check the entire replacement before changing the binding or detector.
    /// A device change requires retirement even without an explicit Stop.
    pub fn reload(
        &mut self,
        graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
        retired: Option<Retirement>,
    ) -> Res<()> {
        if self.state == State::Stopped {
            return Err("Stop requires a fresh run".into());
        }
        let (next, plan) = Binding::admit(graph, filename, calibration, self.required)?;
        if let Some(proof) = retired {
            proof.verify(self.id())?;
            self.detector.install_after_retirement(plan)?;
        } else {
            if matches!(
                config_diff(&self.binding.graph.config, &next.graph.config),
                ConfigChange::Devices
            ) {
                return Err("Device restart requires retirement".into());
            }
            // An unchanged detector plan can still accompany different gains or filters.
            let attempt = self.detector.observation().attempt();
            self.detector.replace(plan)?;
            if self.detector.observation().attempt() == attempt {
                self.detector.begin(Context::PreRelease);
            }
        }
        self.binding = next;
        Ok(())
    }

    /// Apply v5 merge semantics to the last accepted document only.
    pub fn patch(
        &mut self,
        patch: &Value,
        calibration: CalibrationId,
        retired: Option<Retirement>,
    ) -> Res<()> {
        let mut value = serde_json::to_value(&self.binding.graph)?;
        json_patch::merge(&mut value, patch);
        self.reload(serde_json::from_value(value)?, None, calibration, retired)
    }

    /// Replacing a whole object by pointer can omit a field that a merge would retain.
    pub fn set_value(
        &mut self,
        pointer: &str,
        value: Value,
        calibration: CalibrationId,
        retired: Option<Retirement>,
    ) -> Res<()> {
        let mut doc = serde_json::to_value(&self.binding.graph)?;
        *doc.pointer_mut(pointer).ok_or("Unknown graph path")? = value;
        self.reload(serde_json::from_value(doc)?, None, calibration, retired)
    }

    pub fn stop(&mut self) {
        if self.state == State::Held {
            self.detector.interrupt();
            self.state = State::Stopped;
        }
    }

    /// Recheck the installed graph and current overrides on recovery.
    pub fn recover(&mut self, retired: Retirement, calibration: CalibrationId) -> Res<()> {
        self.stop();
        self.restart(retired, self.binding.graph.clone(), None, calibration)
    }

    /// Simulate a separately configured run. Stop alone cannot release the old binding.
    pub fn restart(
        &mut self,
        retired: Retirement,
        graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
    ) -> Res<()> {
        if self.state != State::Stopped {
            return Err("Missing explicit Stop".into());
        }
        retired.verify(self.id())?;
        let (next, plan) = Binding::admit(graph, filename, calibration, self.required)?;
        self.detector.install_after_retirement(plan)?;
        self.binding = next;
        self.state = State::Held;
        Ok(())
    }
}
