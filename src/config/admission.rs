//! Configuration commands share one bounded queue with Stop and Exit. Only
//! the supervisor can commit a prepared graph or retire the previous one.
use super::AlsaSampleFormat;
use super::graph::{self, Graph, GraphId, Prepared, Preview, Requirements, Retirement, State};
use crate::{ControllerMessage, Res, SharedConfigs, protection::Boundary};
use crossbeam_channel::{Receiver, Sender, TrySendError};
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub(crate) struct View {
    pub active: Option<Arc<Graph>>,
    pub previous: Option<Arc<Graph>>,
    // Full replacements survive intervening installs, but never a Stop.
    since_stop: Arc<()>,
}

pub(crate) enum Base {
    Replacement(Arc<()>),
    Edit(Arc<View>),
}

impl Base {
    fn matches(&self, current: &Arc<View>) -> bool {
        match self {
            Self::Replacement(token) => Arc::ptr_eq(token, &current.since_stop),
            Self::Edit(view) => Arc::ptr_eq(view, current),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Controller {
    // The upstream library entry points have no independent coverage input.
    Unbound(Sender<ControllerMessage>),
    Managed {
        requirements: Option<Arc<Requirements>>,
        view: Arc<Mutex<Arc<View>>>,
        tx: Sender<Command>,
    },
}

pub(crate) enum Command {
    Configure(Box<Change>),
    Stop(Option<Sender<()>>),
    Exit,
}

pub(crate) struct Change {
    base: Base,
    pub prepared: Prepared,
    pub reply: Option<Sender<Result<(), String>>>,
}

impl Controller {
    pub fn view(&self) -> Arc<View> {
        match self {
            Self::Managed { view, .. } => view.lock().clone(),
            Self::Unbound(_) => Arc::default(),
        }
    }

    fn requirements(&self) -> Res<&Requirements> {
        match self {
            Self::Managed {
                requirements: Some(r),
                ..
            } => Ok(r),
            _ => Err("Missing trusted protection requirements".into()),
        }
    }

    /// Validate without submitting a change or opening a device.
    pub fn validate(&self, mut graph: Graph) -> Res<Arc<Graph>> {
        if let Self::Managed {
            requirements: Some(required),
            ..
        } = self
        {
            return Ok(Prepared::prepare(graph, None, required)?.into_document());
        }
        graph.validate(None)?;
        Ok(Arc::new(graph))
    }

    pub fn replacement(&self) -> Base {
        Base::Replacement(self.view().since_stop.clone())
    }

    pub fn prepare(&self, graph: Graph, path: Option<&str>, base: Base) -> Res<Change> {
        let required = self.requirements()?;
        if !base.matches(&self.view()) {
            return Err("Stale configuration change".into());
        }
        Ok(Change {
            base,
            prepared: Prepared::prepare(graph, path, required)?,
            reply: None,
        })
    }

    pub fn file(&self, path: &str) -> Res<Change> {
        self.requirements()?;
        let base = self.replacement();
        self.prepare(graph::read_graph(path)?, Some(path), base)
    }

    pub fn stop(&self) -> Result<(), TrySendError<()>> {
        if let Self::Unbound(_) = self {
            return self.try_send(Command::Stop(None));
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.try_send(Command::Stop(Some(tx)))?;
        rx.recv().map_err(|_| TrySendError::Disconnected(()))
    }

    pub fn try_send(&self, command: Command) -> Result<(), TrySendError<()>> {
        fn simplified<T>(error: TrySendError<T>) -> TrySendError<()> {
            match error {
                TrySendError::Full(_) => TrySendError::Full(()),
                TrySendError::Disconnected(_) => TrySendError::Disconnected(()),
            }
        }
        match self {
            Self::Managed { tx, .. } => tx.try_send(command).map_err(simplified),
            Self::Unbound(tx) => tx
                .try_send(match command {
                    Command::Stop(_) => ControllerMessage::Stop,
                    Command::Exit => ControllerMessage::Exit,
                    Command::Configure(_) => return Err(TrySendError::Disconnected(())),
                })
                .map_err(simplified),
        }
    }
}

/// Facts from the opened standard ALSA handle, tied to this preparation.
/// The configuration cannot supply these or the install acknowledgement.
pub(crate) struct Negotiated {
    pub id: GraphId,
    pub rate: usize,
    pub lanes: usize,
    pub format: AlsaSampleFormat,
    pub period: usize,
    pub buffer: usize,
    pub direct_hw: bool,
}

impl Negotiated {
    pub fn verify(&self, prepared: &Prepared) -> Res<()> {
        let geometry = prepared.plan().geometry();
        let super::PlaybackDevice::Alsa { format, .. } = prepared.graph().config.devices.playback
        else {
            return Err("Protected playback requires standard ALSA".into());
        };
        if self.id != prepared.id()
            || self.rate != geometry.rate
            || self.lanes != geometry.lanes
            || format.is_some_and(|requested| requested != self.format)
            || self.period == 0
            || self.period > self.buffer
            || self.buffer < geometry.block
            || self
                .buffer
                .checked_mul(self.lanes)
                .and_then(|n| n.checked_mul(self.format.to_binary_format().bytes_per_sample()))
                .is_none_or(|bytes| bytes > isize::MAX as usize)
        {
            return Err("Negotiated playback does not match the prepared graph".into());
        }
        if !self.direct_hw {
            return Err("Playback is not a direct hardware PCM".into());
        }
        Ok(())
    }
}

pub(crate) struct Owner<'a> {
    requirements: Option<&'a Requirements>,
    view: Arc<Mutex<Arc<View>>>,
    installed: Option<Preview<'a>>,
}

pub(crate) fn channel(
    requirements: Option<&Arc<Requirements>>,
) -> (Controller, Receiver<Command>, Owner<'_>) {
    let (tx, rx) = crossbeam_channel::bounded(10);
    let view = Arc::new(Mutex::new(Arc::new(View::default())));
    let controller = Controller::Managed {
        requirements: requirements.cloned(),
        view: view.clone(),
        tx,
    };
    (
        controller,
        rx,
        Owner {
            requirements: requirements.map(Arc::as_ref),
            view,
            installed: None,
        },
    )
}

impl<'a> Owner<'a> {
    #[cfg(all(
        test,
        target_os = "linux",
        not(feature = "threaded-alsa"),
        not(camillafloat_f32)
    ))]
    pub(crate) fn installed(&mut self) -> &mut Preview<'a> {
        self.installed.as_mut().unwrap()
    }

    pub fn stop(&mut self, shared: &SharedConfigs) {
        if let Some(run) = &mut self.installed
            && run.state() == State::Held
        {
            run.stop();
            let mut active = shared.active.lock();
            *shared.previous.lock() = active.take();
        }
        // Fence queued edits even when Stop races an initial load.
        let mut view = self.view.lock();
        *view = Arc::new(View {
            previous: view.active.clone().or_else(|| view.previous.clone()),
            ..View::default()
        });
    }

    /// Acknowledge every install. A new handle is supplied only when opening
    /// the device. Otherwise the processing owner keeps the verified transport.
    pub fn configure<T>(
        &mut self,
        mut change: Change,
        shared: &SharedConfigs,
        retirement: Option<(Retirement, Boundary)>,
        negotiate: impl FnOnce(&Prepared) -> Res<(Negotiated, T)>,
        acknowledge: impl FnOnce(&Prepared, Option<T>) -> Res<GraphId>,
    ) -> Res<()> {
        let reply = change.reply.take();
        let result = self.apply(change, shared, retirement, negotiate, acknowledge);
        if let Some(reply) = reply {
            let _ = reply.try_send(result.as_ref().map(|_| ()).map_err(ToString::to_string));
        }
        result
    }

    /// Check the predecessor again when dequeuing. Two concurrent patches
    /// based on the same document must never overwrite one another.
    fn apply<T>(
        &mut self,
        change: Change,
        shared: &SharedConfigs,
        retirement: Option<(Retirement, Boundary)>,
        negotiate: impl FnOnce(&Prepared) -> Res<(Negotiated, T)>,
        acknowledge: impl FnOnce(&Prepared, Option<T>) -> Res<GraphId>,
    ) -> Res<()> {
        if !change.base.matches(&self.view.lock()) {
            return Err("Stale configuration change".into());
        }
        let next = change.prepared;
        let required = self
            .requirements
            .ok_or("Missing trusted protection requirements")?;
        if let Some(run) = &self.installed {
            if run.needs_restart(&next) || retirement.is_some() {
                let (proof, through) = retirement
                    .as_ref()
                    .ok_or("Device restart requires retirement")?;
                proof.verify(run.id())?;
                if *through != run.boundary() {
                    return Err("Retirement misses the final assessment".into());
                }
                run.check_transfer(&next)?;
            } else if !run.plan().same_binding(next.plan()) {
                return Err("Incompatible histories require retirement".into());
            }
        }
        // A live edit keeps the verified open transport. Device changes
        // require retirement above, as does a new run after Stop.
        let handle = if self.installed.is_none() || retirement.is_some() {
            let (actual, handle) = negotiate(&next)?;
            actual.verify(&next)?;
            Some(handle)
        } else {
            None
        };
        if acknowledge(&next, handle)? != next.id() {
            return Err("Installation acknowledged a different graph".into());
        }
        let run = match &mut self.installed {
            Some(run) => {
                run.install(next, retirement.map(|(proof, _)| proof))?;
                run
            }
            slot @ None => slot.insert(Preview::from_prepared(next, &required.targets)),
        };
        let mut active = shared.active.lock();
        *active = Some(run.graph().config.clone());
        let mut view = self.view.lock();
        *view = Arc::new(View {
            active: Some(run.document()),
            previous: view.previous.clone(),
            since_stop: view.since_stop.clone(),
        });
        Ok(())
    }
}
