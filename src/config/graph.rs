//! Offline graph preparation. No path from this model starts a pipeline or opens a device.
use super::PlaybackDevice;
use crate::{
    Res,
    protection::{CalibrationId, Geometry, Plan},
};
use camilladsp_schema::filters::fftconv::ImpulseCache;
pub use camilladsp_schema::protection::{Graph, Mode};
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

/// A validated candidate. The original guard reference remains in the pipeline.
/// There is deliberately no conversion to an executable configuration.
pub struct Preview {
    graph: Graph,
    impulses: ImpulseCache,
    plan: Option<Plan>,
    id: GraphId,
    stopped: bool,
}

impl Preview {
    pub fn prepare(
        mut graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
    ) -> Res<Self> {
        let impulses = graph.validate(filename)?;
        let devices = &graph.config.devices;
        let plan = if let Some(guard) = &graph.protection {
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
            Some(Plan::compile(
                guard.parameters.clone(),
                geometry,
                calibration,
            )?)
        } else {
            None
        };
        Ok(Self {
            graph,
            impulses,
            plan,
            id: GraphId::new()?,
            stopped: false,
        })
    }

    pub fn id(&self) -> GraphId {
        self.id
    }

    pub fn mode(&self) -> Option<Mode> {
        self.graph.protection.as_ref().map(|g| g.mode())
    }

    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    pub fn impulses(&self) -> &ImpulseCache {
        &self.impulses
    }

    /// Check the entire replacement even when v5 would classify it as a device restart.
    pub fn reload(
        &mut self,
        graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
    ) -> Res<()> {
        if self.stopped {
            return Err("Stop requires verified retirement before replacement".into());
        }
        let next = Self::prepare(graph, filename, calibration)?;
        if let Some(current) = &self.plan {
            let Some(replacement) = &next.plan else {
                return Err("Cannot remove the final guard".into());
            };
            if self.mode() == Some(Mode::Managed) && next.mode() != Some(Mode::Managed) {
                return Err("Cannot remove managed hold".into());
            }
            if !current.same_binding(replacement) {
                return Err(
                    "Changed coverage or incompatible detector history requires retirement".into(),
                );
            }
        }
        *self = next;
        Ok(())
    }

    /// Apply v5 merge semantics to the last accepted document only.
    pub fn patch(&mut self, patch: &Value, calibration: CalibrationId) -> Res<()> {
        let mut value = serde_json::to_value(&self.graph)?;
        json_patch::merge(&mut value, patch);
        self.reload(serde_json::from_value(value)?, None, calibration)
    }

    /// Replacing a whole object by pointer can omit a field that a merge would retain.
    pub fn set_value(
        &mut self,
        pointer: &str,
        value: Value,
        calibration: CalibrationId,
    ) -> Res<()> {
        let mut doc = serde_json::to_value(&self.graph)?;
        *doc.pointer_mut(pointer).ok_or("Unknown graph path")? = value;
        self.reload(serde_json::from_value(doc)?, None, calibration)
    }

    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// Simulate a separately configured run. Stop alone cannot release the old binding.
    pub fn restart(
        &mut self,
        retired: Retirement,
        graph: Graph,
        filename: Option<&str>,
        calibration: CalibrationId,
    ) -> Res<()> {
        if !self.stopped
            || retired.id != self.id
            || !retired.output_retired
            || !retired.commands_retired
            || !retired.evidence_retired
            || (self.mode() == Some(Mode::Managed) && !retired.inhibited)
        {
            return Err("Missing explicit Stop or incomplete retirement".into());
        }
        *self = Self::prepare(graph, filename, calibration)?;
        Ok(())
    }
}
