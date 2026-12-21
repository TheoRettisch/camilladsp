//! Managed graph preparation and held installation. Neither permits playback.
use super::{ConfigChange, PlaybackDevice, config_diff};
use crate::{
    Res,
    protection::{CalibrationId, Context, Geometry, Parameters, Plan, SignalEngine},
};
use camilladsp_schema::filters::fftconv::ImpulseCache;
pub use camilladsp_schema::protection::{Graph, Requirements};
use serde_json::Value;
use std::sync::Arc;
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
    pub(crate) fn verify(&self, current: GraphId) -> Res<()> {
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
    graph: Arc<Graph>,
    impulses: ImpulseCache,
    id: GraphId,
}

/// Only admission can construct this. The graph, plan and validated taps travel together.
pub(crate) struct Prepared {
    binding: Binding,
    plan: Plan,
}

impl Prepared {
    fn admit(
        mut graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
        required: &Parameters,
    ) -> Res<Self> {
        let (impulses, parameters) = graph.validate_managed(filename, required)?;
        let devices = &graph.config.devices;
        let PlaybackDevice::Alsa { device, .. } = &devices.playback else {
            return Err("Protected playback requires standard ALSA".into());
        };
        if !cfg!(all(target_os = "linux", not(feature = "threaded-alsa"))) {
            return Err("Protected playback requires standard ALSA".into());
        }
        if device.contains('\0') {
            return Err("ALSA device name contains a NUL byte".into());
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
        Ok(Self {
            binding: Binding {
                graph: Arc::new(graph),
                impulses,
                id: GraphId::new()?,
            },
            plan,
        })
    }

    pub(crate) fn prepare(
        graph: Graph,
        path: Option<&str>,
        requirements: &Requirements,
    ) -> Res<Self> {
        Self::admit(
            graph,
            path,
            CalibrationId(requirements.calibration),
            &requirements.targets,
        )
    }

    pub(crate) fn id(&self) -> GraphId {
        self.binding.id
    }

    pub(crate) fn graph(&self) -> &Graph {
        &self.binding.graph
    }

    pub(crate) fn into_document(self) -> Arc<Graph> {
        self.binding.graph
    }

    pub(crate) fn plan(&self) -> &Plan {
        &self.plan
    }

    #[cfg(carmilla_peer)]
    pub(crate) fn into_plan(self) -> Plan {
        self.plan
    }

    #[cfg(test)]
    pub(crate) fn impulses(&self) -> &ImpulseCache {
        &self.binding.impulses
    }
}

/// Read once from a launcher-controlled file. The graph and WebSocket
/// commands cannot select this path or update the loaded inventory.
pub fn load_requirements(path: &str) -> Res<Requirements> {
    let required: Requirements = yaml_serde::from_str(&std::fs::read_to_string(path)?)?;
    required.targets.validate_inventory(usize::MAX)?;
    Ok(required)
}

/// Ordinary offline checks remain available. When given independent coverage,
/// also check the managed declaration and compile at the effective geometry.
pub fn check_file(path: &str, requirements: Option<&Requirements>) -> Res<()> {
    match requirements {
        Some(required) => Prepared::prepare(read_graph(path)?, Some(path), required).map(drop),
        None => super::load_validate_config(path)
            .map(drop)
            .map_err(Into::into),
    }
}

pub(crate) fn read_graph(path: &str) -> Res<Graph> {
    let document = std::fs::read_to_string(path)
        .map_err(|err| format!("Could not read config file '{path}': {err}"))?;
    Ok(yaml_serde::from_str(&document)?)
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
        let prepared = Prepared::admit(graph, filename, calibration, required)?;
        Ok(Self::from_prepared(prepared, required))
    }

    pub(crate) fn from_prepared(prepared: Prepared, required: &'a Parameters) -> Self {
        let Prepared { binding, plan } = prepared;
        Self {
            binding,
            detector: SignalEngine::new(plan, Context::PreRelease),
            required,
            state: State::Held,
        }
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
        let next = Prepared::admit(graph, filename, calibration, self.required)?;
        self.install(next, retired)
    }

    pub(crate) fn document(&self) -> Arc<Graph> {
        self.binding.graph.clone()
    }

    pub(crate) fn boundary(&self) -> crate::protection::Boundary {
        self.detector.boundary()
    }

    pub(crate) fn check_transfer(&self, next: &Prepared) -> Res<()> {
        self.detector.check_transfer(next.plan())
    }

    pub(crate) fn needs_restart(&self, next: &Prepared) -> bool {
        self.state == State::Stopped
            || matches!(
                config_diff(&self.graph().config, &next.graph().config),
                ConfigChange::Devices
            )
    }

    pub(crate) fn install(&mut self, next: Prepared, retired: Option<Retirement>) -> Res<()> {
        let attempt = self.detector.observation().attempt();
        if let Some(proof) = retired {
            proof.verify(self.id())?;
            self.detector.install_after_retirement(next.plan)?;
        } else {
            if self.needs_restart(&next) {
                return Err("Device restart requires retirement".into());
            }
            self.detector.replace(next.plan)?;
        }
        // A plan change restarts observation in the old context. A gain or
        // filter change alone can leave the entire old attempt intact.
        let current = self.detector.observation();
        if current.attempt() == attempt || current.context() != Context::PreRelease {
            self.detector.begin(Context::PreRelease);
        }
        self.binding = next.binding;
        self.state = State::Held;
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
        self.restart(retired, self.graph().clone(), None, calibration)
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
        let next = Prepared::admit(graph, filename, calibration, self.required)?;
        self.install(next, Some(retired))
    }
}
