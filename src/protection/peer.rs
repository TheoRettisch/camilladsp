//! Device-free managed worker. Built only into the private libtest target.
//! A single owner serializes the final guard, history and memory sink.
//! Commands, fault rendezvous and diagnostics run outside DSP processing.
mod autonomous;
mod history;
mod local;
mod pcm;
mod pipeline;
mod transport;

use super::*;
use crate::{Res, audiochunk::AudioChunk, fader::FaderGain};
use history::{History, Scope, Span};
use pipeline::{Frames, Pipeline};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    fs::File,
    time::Duration,
};
use transport::{Page, Socket};

const N: usize = 256;
const LANES: usize = 24;
const ASSESS: u64 = u64::from_le_bytes(*b"DASSESS1");
const TRIP: u64 = u64::from_le_bytes(*b"DTRIP001");

thread_local! {
    // The test thread owns the direct emergency edge. A detector callback
    // must not take a lock or serialize the incident to reach it.
    static EMERGENCY: RefCell<Option<Emergency>> = const { RefCell::new(None) };
    static INJECT: RefCell<String> = const { RefCell::new(String::new()) };
    static SUPPRESS: Cell<bool> = const { Cell::new(false) };
}
fn inject(site: &str) -> bool {
    INJECT.with_borrow(|s| s == site)
}
pub(super) fn cut(site: &str) {
    if inject(site) {
        nix::sys::signal::raise(nix::sys::signal::Signal::SIGSTOP).unwrap();
    }
}

struct Emergency {
    page: Page<10>,
    ticket: u64,
    now: u64,
    published: u64,
}
fn trip<R>(f: impl FnOnce(&mut Emergency) -> R) -> R {
    EMERGENCY.with_borrow_mut(|p| f(p.as_mut().expect("registered trip page")))
}
fn restrict(reason: u64, frame: u64) {
    trip(|t| {
        if t.page.words[8] == 0 {
            let origin = autonomous::clock(t.now);
            let store = autonomous::clock(origin);
            let signalled = t.page.publish(&[t.ticket, origin, store, reason, frame]);
            t.published = autonomous::clock(store);
            if !signalled && autonomous::active() {
                panic!("mandatory restriction delivery failed");
            }
            cut("primary");
        }
    })
}
pub(super) fn detected(f: Fault) {
    if EMERGENCY.with_borrow(Option::is_some) {
        cut("private");
        let integrity = matches!(
            f.reason,
            Reason::Coverage | Reason::Nonfinite | Reason::Numeric
        );
        restrict(
            if integrity { 2 } else { 1 },
            if f.reason == Reason::Coverage {
                u64::MAX
            } else {
                f.frame
            },
        );
    }
}
fn clear() -> bool {
    trip(|t| t.page.words[8] == 0 && t.page.intact())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Held,
    Observing,
    Pending {
        until: u64,
        attempt: u64,
        generation: u64,
    },
    Open,
}
struct Worker {
    engine: SignalEngine,
    pipeline: Option<Pipeline>,
    history: History,
    assessment: Page<12>,
    gate: Gate,
    sink: pcm::Sink,
    custodian: bool,
    backlog: u64,
    was_muted: bool,
    through: u64,
    lease: u64,
    saved_incident: Option<Incident>,
    pending: Option<Frames>,
    clean: bool,
    measured: [u64; 4],
    nonzero: usize,
}

impl Worker {
    fn new(scope: Scope, prior: Option<(history::Record, [u64; 2])>, now: u64) -> Res<Self> {
        let (pipeline, plan) = Pipeline::start(scope.rate, scope.power)?;
        let mut engine = SignalEngine::new(plan, Context::PreRelease);
        engine.observation.reset = ResetGeneration(4);
        let mut assessment = Page::new(ASSESS, &scope)?;
        let mut page = Page::new(TRIP, &scope)?;
        if !page.publish(&[0; 5]) {
            return Err("trip init".into());
        }
        EMERGENCY.set(Some(Emergency {
            page,
            ticket: 0,
            now: 0,
            published: 0,
        }));
        let mut history = trip(|t| History::new(scope, &engine, assessment.file(), t.page.file()))?;
        let mut through = 0;
        if let Some((old, [from, through_ns])) = prior {
            // The new object is still unregistered and cannot supply authority.
            // Publish busy before installing any predecessor state.
            let fields = [1, 2, old.through, old.through, now, 0, 0];
            if !assessment.publish(&fields) {
                return Err("turnover".into());
            }
            engine = SignalEngine::restore(engine.plan, old.boundary, Some(old.saved))?;
            let proof = Self::proof(&mut engine, from, through_ns);
            engine
                .compensate(proof)
                .map_err(|_| "invalid compensation")?;
            engine.begin(Context::PreRelease);
            through = old.through;
            history.record.saved = engine.prepare_history();
            history.record.through = through;
            history.record.span = Span {
                ticket: 1,
                start: through,
                end: through,
                begin: now,
                ..Span::default()
            };
            history.record.veto = old.veto;
            history.record.last_generation = old.last_generation;
            history.record.changes.extend(old.changes);
            trip(|t| {
                t.ticket = 1;
                t.now = now;
            });
            let [_, origin, _, reason, frame] = old.restriction;
            if reason != 0 {
                if !trip(|t| t.page.publish(&[1, origin, now, reason, frame])) {
                    return Err("turnover restriction".into());
                }
            } else if old.veto || engine.fault().is_some() {
                return Err("missing predecessor restriction".into());
            }
            if !history.commit(&engine, now)
                || !assessment.publish(&[1, 3, through, through, now, now, 1])
            {
                return Err("uncovered turnover".into());
            }
        }
        Ok(Self {
            engine,
            pipeline: Some(pipeline),
            history,
            assessment,
            gate: Gate::Held,
            sink: pcm::Sink::new(),
            custodian: false,
            backlog: 0,
            was_muted: false,
            through,
            lease: 0,
            saved_incident: None,
            pending: None,
            clean: true,
            measured: [0; 4],
            nonzero: 0,
        })
    }

    fn hold(&mut self) {
        self.gate = Gate::Held;
        self.sink.fence();
    }

    fn reserve(&mut self, now: u64, frames: u64) -> Res<()> {
        if self.pipeline.is_none()
            || self.pending.is_some()
            || self.sink.pending()
            || self.sink.uncertain
        {
            return Err("unsettled previous work".into());
        }
        cut("before");
        let old = self.assessment.words;
        if old[5] != 0
            && (!self.assessment.intact()
                || !self.history.covered()
                || old[11] != self.history.record.span.ticket)
        {
            return Err("uncovered predecessor".into());
        }
        let ticket = old[5].checked_add(1).ok_or("ticket exhausted")?;
        let start = self.engine.observation.end();
        let end = start.checked_add(frames).ok_or("frame overflow")?;
        let deadline = now.checked_add(30_000_000).ok_or("clock overflow")?;
        trip(|t| {
            t.ticket = ticket;
            t.now = now;
        });
        if !self.assessment.publish(&[ticket, 2, start, end, now, 0, 0]) {
            return Err("reservation failed".into());
        }
        self.history.record.span = Span {
            ticket,
            start,
            end,
            begin: now,
            deadline,
            ..Span::default()
        };
        self.history.record.signal = false;
        self.history.record.fade = false;
        self.history.record.decision = None;
        Ok(())
    }

    fn publish(&mut self, now: u64, safe: bool) -> Res<()> {
        let r = &mut self.history.record;
        let obs = self.engine.observation();
        r.span.reset = obs.reset().0;
        r.span.attempt = obs.attempt().0;
        r.span.generation = obs.generation().0;
        r.through = self.through;
        // Confirmed authorizations at entry. A signal span is additional
        // possible exposure until a later reservation settles it.
        r.backlog = self.backlog;
        let s = r.span;
        if !self.history.commit(&self.engine, now) {
            return Err("retention failed".into());
        }
        let now = autonomous::clock(now);
        self.measured[1] = now;
        let state = if safe && clear() { 1 } else { 3 };
        if !self
            .assessment
            .publish(&[s.ticket, state, s.start, s.end, s.begin, now, s.ticket])
        {
            return Err("completion failed".into());
        }
        self.measured[2] = autonomous::clock(now);
        Ok(())
    }

    fn covered(&mut self, now: u64) -> bool {
        let r = &self.history.record;
        let s = r.span;
        self.gate == Gate::Open
            && self.custodian
            && r.signal
            && !r.veto
            && clear()
            && now >= s.begin
            && now < s.deadline
            && now < self.lease
            && self.assessment.intact()
            && self.assessment.words[6] == if r.fade { 3 } else { 1 }
            && self.assessment.words[11] == s.ticket
            && r.boundary == self.engine.boundary()
            && self.engine.fault().is_none()
            && self.history.covered()
    }

    fn fail(&mut self, now: u64) {
        trip(|t| t.now = now);
        self.hold();
        restrict(2, u64::MAX);
        let w = self.assessment.words;
        if w[6] != 2 {
            self.assessment
                .publish(&[w[5], 3, w[7], w[8], w[9], w[10], w[11]]);
        }
    }

    fn service(&mut self, now: u64) -> Res<()> {
        trip(|t| t.now = now);
        if !trip(|t| t.page.intact())
            || (self.assessment.words[5] != 0 && !self.assessment.intact())
        {
            return Err("damaged publication".into());
        }
        if self.assessment.words[11] != 0 && !self.history.covered() {
            self.fail(now);
        }
        if self.gate != Gate::Held
            && (now >= self.lease
                || matches!(self.gate, Gate::Pending { until, .. } if now >= until))
        {
            self.hold();
        }
        Ok(())
    }

    fn process(&mut self, now: u64, frames: &Frames, preview: Option<[u64; 2]>) -> Res<bool> {
        self.service(now)?;
        let pipeline = self.pipeline.as_mut().ok_or("retired")?;
        let mut block = pipeline.candidate(frames)?;
        let muted = pipeline.params.is_mute(0);
        let (gain, main) = match block.main_gain {
            Some(FaderGain::Constant(v)) if v.is_finite() && (0.0..=1.0).contains(&v) => (
                [1, v.to_bits(), 0],
                if muted || v == 0. {
                    Main::Muted
                } else {
                    Main::Observable
                },
            ),
            Some(FaderGain::Ramp { start_db, end_db })
                if start_db.is_finite() && end_db.is_finite() && start_db.max(end_db) <= 0. =>
            {
                (
                    [2, start_db.to_bits() as u64, end_db.to_bits() as u64],
                    if muted {
                        Main::Muted
                    } else if self.was_muted || end_db > start_db {
                        Main::Opening
                    } else {
                        Main::Observable
                    },
                )
            }
            _ => return Err("unverified gain".into()),
        };
        if !muted && self.was_muted {
            self.hold()
        }
        self.was_muted = muted;
        if inject("missing") {
            block.waveforms.pop();
        }
        if inject("short") {
            block.valid_frames -= 1;
        }
        if inject("nonfinite") {
            block.waveforms[23][2] = f64::NAN
        }
        if inject("numeric") {
            block.waveforms[23][2] = f64::MAX
        }
        self.clean &= block.waveforms.iter().flatten().all(|&x| x == 0.);
        let obs = self.engine.observation();
        let opening = matches!(
            self.gate, Gate::Pending { until, attempt, generation }
                if now < until && attempt == obs.attempt().0 && generation == obs.generation().0
                    && obs.ready() && obs.context() == Context::PreRelease && main == Main::Observable
        );
        let r = &mut self.history.record;
        let s = &mut r.span;
        s.gain = gain;
        let stale = now >= s.deadline || s.start != obs.end() || s.end - s.start != N as u64;
        let send = (opening || self.gate == Gate::Open)
            && now < self.lease
            && !stale
            && clear()
            && preview.is_none()
            && !r.veto
            && self.engine.fault().is_none();
        let valid = if block.channels == LANES && block.frames == N {
            block.valid_frames
        } else {
            0
        };
        if autonomous::active() {
            self.nonzero = block
                .waveforms
                .iter()
                .flatten()
                .filter(|&&v| v != 0.)
                .count();
        }
        let result = if let Some([start, end]) = preview {
            let proof = Self::proof(&mut self.engine, start, end);
            self.engine
                .preview(proof, &mut block.waveforms, valid, main)
                .unwrap_or(Output::Discard)
        } else {
            self.engine.assess(
                &mut block.waveforms,
                valid,
                main,
                if send {
                    Delivery::Unheld
                } else {
                    Delivery::Held
                },
            )
        };
        let now = autonomous::clock(now);
        self.measured = [now, 0, 0, 0];
        let stale = stale
            || now >= s.deadline
            || (send
                && (now >= self.lease
                    || matches!(self.gate, Gate::Pending { until, .. } if now >= until)));
        let after = self.engine.observation();
        r.decision = Some(after);
        if result != Output::Discard && self.engine.incident.complete() {
            self.through = after.end()
        }
        if stale || result == Output::Discard || !self.engine.incident.complete() {
            restrict(2, u64::MAX);
        } else if after.veto() {
            restrict(3, s.end);
        }
        r.veto |= after.veto() || stale || result == Output::Discard;
        let healthy = preview.is_none()
            && result != Output::Discard
            && !r.veto
            && self.engine.fault().is_none()
            && after.end() == s.end
            && clear();
        let signal = healthy && send && result == Output::Candidate;
        r.signal = signal;
        r.fade = signal && main != Main::Observable;
        if signal {
            r.normal_frames = r
                .normal_frames
                .checked_add(N as u64)
                .ok_or("exposure overflow")?;
            s.deadline = s.deadline.min(self.lease);
            if opening {
                self.engine.begin(Context::Normal);
                self.gate = Gate::Open;
            }
        } else {
            if result == Output::Candidate {
                self.engine.reject_drive();
            }
            if !healthy || matches!(self.gate, Gate::Pending { .. }) || send {
                self.hold()
            }
        }
        if signal {
            self.sink.bind(&block)
        }
        self.publish(now, healthy && main == Main::Observable)?;
        if signal {
            if inject("loss") {
                self.history.damage()
            }
            if inject("swap") {
                block.waveforms.swap(0, 1)
            }
            if inject("padding") {
                block.valid_frames = 0
            }
            let converted = self.covered(now) && self.sink.convert(block) && self.covered(now);
            let preempted = converted && inject("preempt");
            let backlog = self
                .backlog
                .checked_add(N as u64)
                .filter(|&n| n <= 41 * self.history.record.scope.rate as u64 / 1000);
            let Some(backlog) = backlog.filter(|_| converted && !preempted) else {
                if preempted {
                    self.hold();
                } else {
                    self.fail(now);
                }
                // The provisional signal was published before conversion.
                // Fence it and publish the held boundary on a fresh ticket.
                self.engine.reject_drive();
                if self.history.covered() {
                    self.reserve(now, 0)?;
                    self.publish(now, false)?;
                }
                return Ok(false);
            };
            self.sink.authorize(self.history.record.span);
            self.backlog = backlog;
            cut("authorized");
        } else if autonomous::active() && healthy && self.gate == Gate::Held {
            // Validate conversion of containment zeros without authorizing an offer.
            self.sink.bind(&block);
            if block.waveforms.iter().flatten().any(|&v| v != 0.) || !self.sink.convert(block) {
                self.fail(autonomous::clock(now));
                return Err("held conversion failed".into());
            }
            self.measured[3] = autonomous::clock(now);
        } else {
            crate::utils::stash::recycle_chunk(block);
        }
        Ok(signal)
    }

    fn facts(&self) -> Value {
        let w = self.assessment.words;
        json!({"ticket":w[5],"state":w[6],"history_seq":w[11],"through":self.through})
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    v: u64,
    seq: u64,
    op: String,
    now_ns: u64,
    args: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    start_frame: u64,
    stimulus: String,
    pause_after_reserve: bool,
}

fn scope(args: &Value) -> Res<Scope> {
    let rate = args["rate_hz"].as_u64().ok_or("missing rate")? as usize;
    let known: Value = serde_json::from_str(env!("D_REGISTRATION"))?;
    let row = &known[rate.to_string()];
    let nonce = args["nonce"].as_str().ok_or("nonce")?;
    if nonce.len() != 32
        || !nonce
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || args["role"] != "D"
        || row.is_null()
        || ["binding", "roles", "scope"]
            .iter()
            .any(|&k| args[k] != row[k])
        || args.as_object().is_none_or(|a| a.len() != 6)
    {
        return Err("registration mismatch".into());
    }
    Ok(Scope {
        rate,
        nonce: nonce.into(),
        binding: row["binding"].as_str().unwrap().parse()?,
        dsp: row["roles"]["D"].as_str().unwrap().parse()?,
        pipeline: row["scope"]["pipeline"].as_u64().unwrap(),
        write_id: None,
        power: false,
    })
}

impl Worker {
    fn step(&mut self, now: u64, args: &Value) -> Res<()> {
        if args.as_object().is_none_or(|a| a.len() != 2) {
            return Err("step fields".into());
        }
        match args["event"].as_str() {
            Some("process") => {
                let job: Job = serde_json::from_value(args["data"].clone())?;
                if job.start_frame != self.engine.observation.end() {
                    return Err("non-contiguous range".into());
                }
                let mut frames = [[0; 4]; N];
                match job.stimulus.as_str() {
                    "quiet" => {}
                    "peak" => frames[37][0] = i32::MIN,
                    _ => return Err("unknown input".into()),
                }
                self.reserve(now, N as u64)?;
                if job.pause_after_reserve {
                    self.pending = Some(frames);
                } else {
                    self.process(now, &frames, None)?;
                }
            }
            Some("resume") if args["data"] == json!({}) => {
                let frames = self.pending.take().ok_or("no reservation")?;
                self.process(now, &frames, None)?;
            }
            _ => return Err("invalid step".into()),
        }
        Ok(())
    }
}

fn serve(local: bool) -> Res<()> {
    // The launcher supplies registration. Pin its lifetime independently.
    let parent = carmilla_ipc::Peer::open(nix::unistd::getppid().as_raw() as u32)?;
    let socket = Socket::inherited()?;
    let mut worker: Option<Worker> = None;
    let mut now = 0;
    let mut ready = false;
    let mut edges = Vec::new();
    let drop_resume_wake = std::env::var_os("CARMILLA_TEST_DROP_RESUME_WAKE").is_some();
    for seq in 1u64.. {
        let request = socket.recv();
        let mut stop = false;
        let result = (|| -> Res<()> {
            let (q, mut files) = request?;
            if !parent.live() || q.v != 1 || q.seq != seq || q.now_ns < now || !q.args.is_object() {
                return Err("invalid controller, clock or sequence".into());
            }
            now = q.now_ns;
            let a = &q.args;
            if q.op == "init" && seq == 1 && files.is_empty() {
                let mut s = scope(a)?;
                if local {
                    local::configure(&mut s)?
                }
                let w = Worker::new(s, None, now)?;
                let clear = trip(|t| t.page.file().try_clone())?;
                let facts =
                    json!({"pages":[w.assessment.registration()?,trip(|t|t.page.registration())?]});
                socket.reply(seq, "ok", facts, &[w.assessment.file(), &clear])?;
                worker = Some(w);
                return Ok(());
            }
            let w = worker.as_mut().ok_or("init required")?;
            w.service(now)?;
            if q.op == "notify"
                && !ready
                && a["reader"] == "W"
                && a.as_object().unwrap().len() == 2
                && files.len() == 1
            {
                let file = files.pop().unwrap();
                let id = transport::edge(&file)?;
                if edges.contains(&id) {
                    return Err("duplicate edge".into());
                }
                match a["magic"].as_str() {
                    Some("DASSESS1") if w.assessment.wake.is_none() => {
                        w.assessment.wake = Some(file)
                    }
                    Some("DTRIP001") if trip(|t| t.page.wake.is_none()) => {
                        trip(|t| t.page.wake = Some(file))
                    }
                    _ => return Err("invalid edge".into()),
                }
                edges.push(id);
                return socket.reply(seq, "ok", json!({}), &[]);
            }
            if local && ready && q.op == "local" {
                return local::command(&socket, seq, now, w, a, files);
            }
            if !files.is_empty() {
                return Err("unexpected descriptors".into());
            }
            match q.op.as_str() {
                "ready" if !ready && edges.len() == 2 && clear() && *a == json!({}) => ready = true,
                "step" if ready => {
                    SUPPRESS.set(drop_resume_wake && a["event"] == "resume");
                    w.step(now, a)?;
                    SUPPRESS.set(false);
                }
                "service" if ready && *a == json!({}) => {}
                "finish" if *a == json!({}) => {
                    w.hold();
                    if w.pending.is_some() {
                        w.fail(now)
                    }
                    if let Some(p) = w.pipeline.take() {
                        p.dispose()?;
                    }
                    stop = true;
                }
                _ => return Err("operation unavailable".into()),
            }
            socket.reply(seq, "ok", w.facts(), &[])
        })();
        if let Err(e) = result {
            if let Some(w) = &mut worker {
                w.fail(now);
            }
            let _ = socket.reply(seq, "error", json!({}), &[]);
            eprintln!("D closed at {seq}: {e}");
            return Ok(());
        }
        if ready && autonomous::active() {
            drop(socket);
            return autonomous::run(worker.as_mut().ok_or("missing worker")?);
        }
        if stop {
            return Ok(());
        }
    }
    Err("sequence exhausted".into())
}

#[test]
#[ignore = "private inherited CARMILLA_TEST_FD"]
fn endpoint() {
    serve(false).unwrap()
}

#[test]
#[ignore = "private qualification controls"]
fn exercise() {
    serve(true).unwrap()
}
