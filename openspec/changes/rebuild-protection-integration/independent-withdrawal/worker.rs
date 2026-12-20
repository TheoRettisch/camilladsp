//! Private standard-build probe. The processing thread owns the only engine.
//! One outstanding block, a synchronous memory sink, no device or native service.
use super::*;
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;
use std::os::fd::FromRawFd;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PRIMARY: usize = 8;
const AUTH: usize = 16;
const OFFER: usize = 24;
const ACCEPT: usize = 32;
const REVOKED: usize = 40;
const PUBLISHED: usize = 48;

const BODY: usize = 40;

thread_local! {
    static PAGE: RefCell<Option<Region>> = const { RefCell::new(None) };
    static STOP: Cell<u8> = const { Cell::new(0) };
    static RESUME: RefCell<Option<File>> = const { RefCell::new(None) };
    static ALLOCS: Cell<Option<usize>> = const { Cell::new(None) };
}

// Count allocator calls only around the detector and publication. Fault
// injection itself (stderr and a blocking pipe) is outside the measurement.
struct Counter;
#[global_allocator]
static COUNTER: Counter = Counter;
// SAFETY: all operations pass the original pointers and layouts to System.
// Counting uses only a preinitialized thread-local Cell.
unsafe impl std::alloc::GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get().map(|n| n + 1)));
        // SAFETY: same allocator and layout as required by the caller.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: std::alloc::Layout) {
        ALLOCS.with(|c| c.set(c.get().map(|n| n + 1)));
        // SAFETY: p was allocated above with this layout.
        unsafe { std::alloc::System.dealloc(p, layout) }
    }
}

fn cut(id: u8) {
    if STOP.get() == id {
        eprintln!(
            "{}",
            json!({"cut":id,"thread":std::thread::current().name()})
        );
        RESUME.with_borrow_mut(|f| f.as_mut().unwrap().read_exact(&mut [0]).unwrap());
    }
}

pub(crate) fn scan() {
    cut(3)
}
pub(crate) fn trip(f: Fault) {
    cut(4);
    PAGE.with_borrow(|p| {
        if let Some(p) = p {
            let marker = f.frame << 16 | (f.lane.unwrap_or(255) as u64) << 8 | f.reason as u64;
            p.at(PRIMARY).store(marker, SeqCst);
            cut(5);
        }
    });
}

#[derive(Clone, Copy, serde::Deserialize, PartialEq, Eq)]
enum Action {
    Observe,
    Masked,
    Open,
    Play,
    Preview,
    Cool,
    Reset,
    Interrupt,
}

#[derive(Clone, Copy, serde::Deserialize, Default)]
#[serde(default)]
struct Injection {
    cut: u8,
    missing: bool,
}

#[derive(Clone, Copy, serde::Deserialize)]
struct Step {
    action: Action,
    #[serde(default)]
    off: [u64; 2],
    #[serde(default)]
    inject: Injection,
}

struct Setup {
    fd: i32,
    resume: File,
    key: String,
    binding: u64,
    engine: SignalEngine,
    controls: Receiver<Step>,
    decisions: Sender<Decision>,
    veto: bool,
}
static SETUP: Mutex<Option<Setup>> = Mutex::new(None);

pub(crate) struct Guard {
    setup: Setup,
    saved: Snapshot,
    scratch: Vec<u8>,
    index: u64,
}

pub(crate) fn start() -> Option<Guard> {
    let setup = SETUP.lock().unwrap().take()?;
    assert_eq!(std::thread::current().name(), Some("processing"));
    let p = Region::map(setup.fd);
    p.word().store(setup.binding << 48, SeqCst);
    PAGE.set(Some(p));
    RESUME.set(Some(setup.resume.try_clone().unwrap()));
    let saved = setup.engine.prepared_snapshot();
    Some(Guard {
        setup,
        saved,
        scratch: vec![0; SLOT - BODY],
        index: 0,
    })
}

fn checksum(bytes: &[u8]) -> u64 {
    // Accidental damage control for this private export only.
    bytes.chunks(8).fold(0u64, |sum, c| {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        sum.rotate_left(7) ^ u64::from_le_bytes(b)
    })
}
fn fingerprint(c: &AudioChunk) -> u64 {
    let mut h = DefaultHasher::new();
    for w in &c.waveforms {
        h.write_usize(w.len());
        for v in w {
            h.write_u64(v.to_bits());
        }
    }
    h.finish()
}

#[derive(Clone, Copy)]
struct Decision {
    token: u64,
    start: u64,
    slot: usize,
    len: usize,
    sum: u64,
    samples: u64,
    signal: bool,
    verified: bool,
    output: Output,
    elapsed: [u64; 2],
    allocations: Option<usize>,
}

impl Guard {
    pub(crate) fn assess(&mut self, chunk: &mut AudioChunk) {
        let step = self.setup.controls.try_recv().unwrap();
        STOP.set(step.inject.cut);
        let s = &mut self.setup;
        let e = &mut s.engine;
        // Test driver supplies the exact current incident for this guarded command.
        let ack = (step.action == Action::Reset).then(|| e.incident.clone());
        if step.inject.missing {
            chunk.waveforms.pop();
        }
        cut(1);
        let start = e.observation().end();
        let now = Instant::now();
        ALLOCS.set((step.inject.cut == 0).then_some(0));
        let ticket = PAGE.with_borrow(|p| reserve(p.as_ref().unwrap().word()));
        cut(2);
        let token = ticket.busy;
        let pre = e.observation().context() == Context::PreRelease;
        let send = match step.action {
            Action::Open => pre && e.observation().ready(),
            Action::Play => !pre,
            _ => false,
        } && !s.veto
            && e.fault().is_none()
            && PAGE.with_borrow(|p| p.as_ref().unwrap().at(REVOKED).load(SeqCst) == 0);
        if step.action == Action::Cool {
            e.bind_recovery(RecoveryId {
                source: 1,
                attempt: s.binding,
            });
        }
        let interval = VerifiedOff {
            recovery: RecoveryId {
                source: 1,
                attempt: s.binding,
            },
            boundary: e.boundary(),
            start: Duration::from_nanos(step.off[0]),
            end: Duration::from_nanos(step.off[1]),
        };
        let samples = &mut chunk.waveforms;
        let mut verified = true;
        let output = match step.action {
            Action::Cool | Action::Reset | Action::Interrupt => {
                // Off-path commands carried on a discarded test tick. No audio credit.
                match step.action {
                    Action::Cool => verified = e.cool(interval).is_ok(),
                    Action::Reset => verified = e.reset(ack.as_ref().unwrap()),
                    _ => e.interrupt(),
                }
                Output::Discard
            }
            Action::Preview => match e.preview(interval, samples, N, Main::Observable) {
                Ok(o) => o,
                Err(_) => {
                    verified = false;
                    Output::Discard
                }
            },
            _ => {
                let main = if step.action == Action::Masked {
                    Main::Unknown
                } else {
                    Main::Observable
                };
                e.process(samples, chunk.valid_frames, main, !send)
            }
        };
        if send && output != Output::Candidate {
            // A rejected span cannot buy decay. At this cut the previous
            // complete snapshot is still local and in the other slot.
            e.retain_floor(&self.saved);
        }
        let obs = e.observation();
        s.veto |= obs.veto();
        let signal = send && output == Output::Candidate && !s.veto && e.fault().is_none();
        let checked = now.elapsed().as_nanos() as u64;
        cut(6);
        let mark = Instant::now();
        e.refresh(&mut self.saved);
        let mut writer = std::io::Cursor::new(&mut self.scratch[..]);
        let candidate = e.history.iter().rev().take(2).map(|h| {
            let p = h.policy.preview.unwrap_or(h.policy.power);
            [p.short.to_bits(), p.long.to_bits()]
        });
        let mut preview = [[0; 2]; 2];
        for (pair, p) in preview.iter_mut().rev().zip(candidate) {
            *pair = p;
        }
        let record = (&s.key, token, start, signal, s.veto, preview, &self.saved);
        let fits = serde_json::to_writer(&mut writer, &record).is_ok();
        let len = writer.position() as usize;
        let body = &self.scratch[..len];
        let sum = checksum(body);
        let slot = HEAD + (self.index % 2) as usize * SLOT;
        self.index += 1;
        let mut safe = false;
        PAGE.with_borrow(|p| {
            let p = p.as_ref().unwrap();
            if !fits || token & LOW == LOW {
                p.at(REVOKED).store(1, SeqCst);
                return;
            }
            p.at(slot).store(2 * self.index - 1, SeqCst);
            for (i, v) in [self.index, token, len as u64, sum].into_iter().enumerate() {
                p.at(slot + 8 * (i + 1)).store(v, SeqCst);
            }
            p.copy(slot + BODY, &body[..len / 2]);
            cut(7);
            p.copy(slot + BODY + len / 2, &body[len / 2..]);
            p.at(slot).store(2 * self.index, SeqCst);
            p.at(PUBLISHED).store(token, SeqCst);
            cut(8);
            if !s.veto
                && e.fault().is_none()
                && verified
                && obs.main() == Main::Observable
                && output != Output::Discard
                && step.action != Action::Preview
                && p.at(REVOKED).load(SeqCst) == 0
            {
                safe = finish(p.word(), ticket);
            }
        });
        let published = mark.elapsed().as_nanos() as u64;
        let allocations = ALLOCS.replace(None);
        if safe && signal && pre {
            e.begin(Context::Normal);
        }
        let decision = Decision {
            token,
            start,
            slot,
            len,
            sum,
            samples: fingerprint(chunk),
            signal: safe && signal,
            verified,
            output,
            elapsed: [checked, published],
            allocations,
        };
        s.decisions.try_send(decision).unwrap();
    }
}

fn covered(p: &Region, d: Decision, binding: u64) -> bool {
    let read = |i| p.at(i).load(SeqCst);
    if !d.signal
        || d.token >> 48 != binding
        || read(0) != d.token + 1
        || read(PUBLISHED) != d.token
        || read(PRIMARY) != 0
        || read(REVOKED) != 0
        || read(d.slot + 16) != d.token
        || read(d.slot) == 0
        || read(d.slot) & 1 != 0
        || read(d.slot + 24) != d.len as u64
        || read(d.slot + 32) != d.sum
    {
        return false;
    }
    // One in flight, worker is quiescent until the sink returns the buffer.
    // SAFETY: d.slot and d.len are private, bounded by the fixed scratch area.
    let bytes = unsafe { std::slice::from_raw_parts(p.0.add(d.slot + BODY), d.len) };
    checksum(bytes) == d.sum
}

struct Grant<'a> {
    d: Decision,
    pcm: &'a [u8],
    cursor: usize,
    unknown: bool,
}
impl Grant<'_> {
    fn offer(
        &mut self,
        p: &Region,
        binding: u64,
        start: u64,
        bytes: &[u8],
        accepted: Option<usize>,
    ) -> bool {
        if self.unknown
            || self.cursor == N
            || start != self.d.start + self.cursor as u64
            || bytes != &self.pcm[self.cursor * 72..]
            || !covered(p, self.d, binding)
            || p.at(AUTH).load(SeqCst) != self.d.token
        {
            return false;
        }
        p.at(OFFER).store(self.d.start + N as u64, SeqCst);
        cut(12);
        if let Some(n) = accepted {
            assert!(n <= N - self.cursor);
            self.cursor += n;
            p.at(ACCEPT)
                .store(self.d.start + self.cursor as u64, SeqCst);
        } else {
            self.unknown = true;
        }
        true
    }
}

fn sink(
    run: &mut Run,
    p: &Region,
    binding: u64,
    mut chunk: AudioChunk,
    d: Decision,
    cmd: &Value,
) -> Value {
    if !d.signal {
        if d.output == Output::Silence {
            assert!(zeros(&chunk));
        }
        return Value::Null;
    }
    cut(9);
    if cmd["swap"] == true {
        chunk.waveforms[0][0] = 0.5;
    }
    if chunk.valid_frames != N
        || chunk.channels != 24
        || chunk.frames != N
        || fingerprint(&chunk) != d.samples
    {
        p.at(REVOKED).store(1, SeqCst);
        return Value::Null;
    }
    let bytes = run.convert(chunk);
    cut(10);
    if !covered(p, d, binding) {
        p.at(REVOKED).store(1, SeqCst);
        return Value::Null;
    }
    assert!(!covered(
        p,
        Decision {
            token: d.token - 2,
            ..d
        },
        binding
    ));
    p.at(AUTH).store(d.token, SeqCst);
    cut(11);
    let mut g = Grant {
        d,
        pcm: bytes,
        cursor: 0,
        unknown: false,
    };
    let mut delivered = Vec::new();
    for n in cmd["returns"].as_array().unwrap() {
        let from = d.start + g.cursor as u64;
        let suffix = &bytes[g.cursor * 72..];
        if !suffix.is_empty() {
            let mut altered = suffix.to_vec();
            altered[0] ^= 1;
            assert!(!g.offer(p, binding, from, &altered, Some(0)));
            assert!(!g.offer(p, binding, from + 1, suffix, Some(0)));
            assert!(!g.offer(p, binding + 1, from, suffix, Some(0)));
        }
        if g.cursor != 0 {
            assert!(!g.offer(p, binding, d.start, bytes, Some(0)));
        }
        let result = n.as_u64().map(|n| n as usize);
        let allowed = g.offer(p, binding, from, suffix, result);
        delivered.push(allowed);
        if allowed && g.cursor == 17 {
            cut(13);
            STOP.set(0);
        }
    }
    if g.cursor != N {
        // Uncertain acceptance or abandoned suffix ends this stream.
        p.at(REVOKED).store(1, SeqCst);
    }
    let mut hash = DefaultHasher::new();
    hash.write(bytes);
    json!({"start":d.start,"hash":hash.finish(),"offers":delivered,"accepted":g.cursor,"unknown":g.unknown,
        "first":&bytes[..6]})
}

pub fn run() {
    let mut init = next();
    let rate = init["rate"].as_u64().unwrap() as usize;
    let binding = init["binding"].as_u64().unwrap();
    let (config, plan) = prepare(rate);
    let mut engine = if init["saved"].is_object() {
        let saved = serde_json::from_value(init["saved"].take()).unwrap();
        let boundary = serde_json::from_value(init["boundary"].take()).unwrap();
        SignalEngine::restore(plan, boundary, Some(saved)).unwrap()
    } else {
        let mut e = SignalEngine::new(plan, Context::PreRelease);
        for h in &mut e.history[4..] {
            h.policy.power.short = init["seed"][0].as_f64().unwrap();
            h.policy.power.long = init["seed"][1].as_f64().unwrap();
        }
        e
    };
    engine.begin(Context::PreRelease);
    let recovery = RecoveryId {
        source: 1,
        attempt: binding,
    };
    engine.bind_recovery(recovery);
    let prior = facts(&engine);
    let compensation = if let Some(span) = init["compensate"].as_array() {
        let proof = VerifiedOff {
            recovery,
            boundary: engine.boundary(),
            start: Duration::from_nanos(span[0].as_u64().unwrap()),
            end: Duration::from_nanos(span[1].as_u64().unwrap()),
        };
        let applied = engine.compensate(proof).is_ok();
        let duplicate = engine
            .compensate(VerifiedOff {
                boundary: engine.boundary(),
                ..proof
            })
            .is_ok();
        let cooling = engine
            .cool(VerifiedOff {
                boundary: engine.boundary(),
                ..proof
            })
            .is_ok();
        json!({"applied":applied,"duplicate":duplicate,"cooling":cooling})
    } else {
        Value::Null
    };
    let (tx, controls) = bounded(1);
    let (decisions, rx) = bounded(1);
    let fd = fd(&init, "page");
    let page = Region::map(fd);
    let key = init["key"].as_str().unwrap().to_owned();
    let veto = init["veto"] == true;
    let history = facts(&engine);
    // SAFETY: this inherited pipe end is transferred exactly once.
    let resume = unsafe { File::from_raw_fd(init["fds"]["resume"].as_i64().unwrap() as i32) };
    RESUME.set(Some(resume.try_clone().unwrap()));
    *SETUP.lock().unwrap() = Some(Setup {
        fd,
        resume,
        binding,
        key,
        engine,
        controls,
        decisions,
        veto,
    });
    let shared = StatusStructs::default();
    let mut run = Run::start(&config, &shared);
    reply(json!({"prior":prior,"held":history,"compensation":compensation}));
    loop {
        let mut cmd = next();
        if cmd["op"] == "exit" {
            run.stop(config);
            break;
        }
        let step: Step = serde_json::from_value(cmd["step"].take()).unwrap();
        let frames: Frames = serde_json::from_value(cmd["frames"].take()).unwrap();
        let repeat = cmd["repeat"].as_u64().unwrap();
        let mut times = Vec::new();
        let mut result = Value::Null;
        for _ in 0..repeat {
            STOP.set(step.inject.cut);
            tx.try_send(step).unwrap();
            let block = run.candidate(&frames);
            let d = rx.try_recv().unwrap();
            let t = Instant::now();
            let pcm = sink(&mut run, &page, binding, block, d, &cmd);
            times.push([d.elapsed[0], d.elapsed[1], t.elapsed().as_nanos() as u64]);
            if let Some(n) = d.allocations {
                assert_eq!(n, 0);
            }
            result = json!({"token":d.token,"signal":d.signal,"verified":d.verified,"alloc":d.allocations,
                "bytes":d.len,"pcm":pcm,"output":format!("{:?}",d.output)});
        }
        result["times"] = json!(times);
        reply(result);
    }
}
