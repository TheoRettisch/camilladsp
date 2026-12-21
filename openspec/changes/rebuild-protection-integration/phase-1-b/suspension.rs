//! Offline owner-suspension probe. Copied into a private export as a child
//! module of the disposal probe, so it reuses that harness unchanged.
use super::*;
use nix::libc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

// One reservation word and two checkpoint slots in the parent's memfd.
// Word: high 16 bits binding, low 48 bits sequence. Odd reserves, even
// nonzero names the matching safe completion, as in the first-heartbeat gate.
const LOW: u64 = (1 << 48) - 1;
const HEAD: usize = 64;
const SLOT: usize = 1 << 16;
const SIZE: usize = HEAD + 2 * SLOT;

struct Region(*mut u8);

impl Region {
    fn map(fd: i32) -> Self {
        // SAFETY: the parent sized this memfd to SIZE. A shared mapping keeps
        // every executed store visible to the parent after this process dies.
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                SIZE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        assert_ne!(p, libc::MAP_FAILED);
        Self(p.cast())
    }

    fn at(&self, offset: usize) -> &AtomicU64 {
        // SAFETY: aligned offsets inside the live mapping.
        unsafe { &*self.0.add(offset).cast::<AtomicU64>() }
    }

    fn word(&self) -> &AtomicU64 {
        self.at(0)
    }

    fn copy(&self, offset: usize, bytes: &[u8]) {
        assert!(offset + bytes.len() <= SIZE);
        // SAFETY: inside the mapping. Readers validate the slot generation.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.0.add(offset), bytes.len()) }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: unmaps exactly the mapping created in `map`.
        assert_eq!(unsafe { libc::munmap(self.0.cast(), SIZE) }, 0);
    }
}

struct Ticket {
    busy: u64,
    eligible: bool,
}

// Same encoding and saturation as the first-heartbeat return's Gate.
fn reserve(word: &AtomicU64) -> Ticket {
    let last = word.load(SeqCst);
    let busy = if last & LOW >= LOW - 2 {
        (last & !LOW) | LOW
    } else {
        (last + 1) | 1
    };
    word.store(busy, SeqCst);
    Ticket {
        busy,
        eligible: last & 1 == 0 && busy & LOW != LOW,
    }
}

fn finish(word: &AtomicU64, t: Ticket) -> bool {
    t.eligible
        && word
            .compare_exchange(t.busy, t.busy + 1, SeqCst, SeqCst)
            .is_ok()
}

/// The single owner of the engine, the word and the checkpoint.
struct Owner {
    engine: SignalEngine,
    region: Region,
    key: Value,
    covers: u64,
    publication: u64,
    veto: bool,
    retiring: bool,
    cuts: Vec<(String, String)>,
}

impl Owner {
    fn new(engine: SignalEngine, region: Region, key: Value, binding: u64, veto: bool) -> Self {
        let mut owner = Self {
            engine,
            region,
            key,
            covers: binding << 48,
            publication: 0,
            veto,
            retiring: false,
            cuts: vec![],
        };
        owner.region.word().store(owner.covers, SeqCst);
        owner.publish("start");
        owner
    }

    /// Observer-only fault injection. Stops every thread of this process at
    /// a configured cut. Nothing printed here is an input to the survivor.
    fn at(&mut self, point: &str, label: &str) {
        let Some(i) = self.cuts.iter().position(|(p, l)| p == point && l == label) else {
            return;
        };
        self.cuts.remove(i);
        eprintln!(
            "{}",
            json!({"cut":[point,label],"private":facts(&self.engine),"veto":self.veto,
                "word":self.region.word().load(SeqCst),"covers":self.covers})
        );
        // SAFETY: no memory effects. SIGCONT or SIGKILL comes from the parent.
        assert_eq!(unsafe { libc::raise(libc::SIGSTOP) }, 0);
    }

    /// Seqlock publication into the slot not holding the latest record.
    fn publish(&mut self, label: &str) {
        let body = serde_json::to_vec(&(&self.key, self.veto, self.engine.snapshot())).unwrap();
        assert!(32 + body.len() <= SLOT);
        let slot = HEAD + (self.publication % 2) as usize * SLOT;
        self.publication += 1;
        let generation = self.region.at(slot).load(SeqCst);
        self.region.at(slot).store(generation + 1, SeqCst);
        self.region.at(slot + 8).store(self.publication, SeqCst);
        self.region.at(slot + 16).store(self.covers, SeqCst);
        self.region.at(slot + 24).store(body.len() as u64, SeqCst);
        let half = body.len() / 2;
        self.region.copy(slot + 32, &body[..half]);
        self.at("mid-publish", label);
        self.region.copy(slot + 32 + half, &body[half..]);
        self.region.at(slot).store(generation + 2, SeqCst);
    }

    fn assess(&mut self, chunk: &mut AudioChunk, main: Main, held: bool, label: &str) -> Output {
        self.at("before-reserve", label);
        let ticket = reserve(self.region.word());
        self.covers = ticket.busy;
        self.at("after-reserve", label);
        let out = self.engine.process(&mut chunk.waveforms, N, main, held);
        if self.retiring {
            self.veto |= self.engine.observation().veto();
        }
        self.at("after-update", label);
        self.publish(label);
        self.at("after-publish", label);
        let eligible = main == Main::Observable
            && matches!(
                (held, out),
                (false, Output::Candidate) | (true, Output::Silence)
            );
        if eligible && self.engine.fault().is_none() && !self.engine.observation().veto() {
            finish(self.region.word(), ticket);
        }
        out
    }

    fn cool(&mut self, proof: VerifiedOff, label: &str) {
        self.at("before-reserve", label);
        self.covers = reserve(self.region.word()).busy;
        self.at("after-reserve", label);
        self.engine.cool(proof).unwrap();
        self.at("after-update", label);
        self.publish(label);
        self.at("after-publish", label);
    }

    /// Entries without a signal decision republish under the same reservation.
    fn control(&mut self, label: &str, change: impl FnOnce(&mut SignalEngine)) {
        change(&mut self.engine);
        self.at("after-control", label);
        self.publish(label);
        self.at("after-republish", label);
    }

    /// Externally authorized turnover. The old mapping is gone before the new
    /// binding exists. Returns whether an old ticket could finish afterwards.
    fn rotate(&mut self, region: Region, binding: u64, label: &str) -> bool {
        let stale = Ticket {
            busy: self.region.word().load(SeqCst),
            eligible: true,
        };
        self.region = region;
        self.covers = binding << 48;
        self.publication = 0;
        self.region.word().store(self.covers, SeqCst);
        let finished = finish(self.region.word(), stale);
        self.at("after-rotate", label);
        finished
    }

    fn qualify(&mut self, run: &mut Run, owner: u64, attempt: u64, label: &str) -> Value {
        self.control("begin", |e| e.begin(Context::PreRelease));
        self.control("bind", |e| {
            e.bind_recovery(RecoveryId {
                source: owner,
                attempt,
            })
        });
        let start = self.engine.observation();
        let required = start.required_frames();
        assert_eq!(start.healthy_frames(), 0);
        let mut baseline_power = Value::Null;
        for credit in (0..=required).step_by(N) {
            assert!(!self.engine.observation().ready());
            let mut block = run.candidate(&[[0; 4]; N]);
            assert!(zeros(&block), "contamination before hold at {credit}");
            let out = self.assess(&mut block, Main::Observable, true, label);
            assert_eq!(out, Output::Silence);
            assert!(run.convert(block).iter().all(|&b| b == 0));
            assert_eq!(self.engine.observation().healthy_frames(), credit);
            if credit == 0 {
                baseline_power = facts(&self.engine)["power_bits"].take();
            }
        }
        let end = self.engine.observation();
        assert!(end.ready());
        json!({"attempt":attempt,"baseline_end":end.baseline_end(),"baseline_power_bits":baseline_power,
            "start":start.end(),"credited":end.healthy_frames(),"required":required,"end":end.end(),
            "covers":self.covers})
    }

    fn open(&mut self, run: &mut Run, frames: &[[i32; 4]]) -> Vec<u8> {
        let mut block = run.candidate(frames);
        let obs = self.engine.observation();
        assert!(obs.ready() && obs.context() == Context::PreRelease);
        let out = self.assess(&mut block, Main::Observable, false, "open");
        assert_eq!(out, Output::Candidate);
        assert!(!self.engine.observation().veto() && self.engine.fault().is_none());
        let pcm = run.convert(block).to_vec();
        self.control("normal", |e| e.begin(Context::Normal));
        pcm
    }

    /// Late observable assessments after the checkpoint and report.
    fn newer(&mut self, run: &mut Run, variant: &str) {
        let held = |o: &mut Self, run: &mut Run, frames: &[[i32; 4]]| {
            o.control("newer-begin", |e| e.begin(Context::PreRelease));
            let mut chunk = run.candidate(frames);
            assert_eq!(
                o.assess(&mut chunk, Main::Observable, true, "newer"),
                Output::Silence
            );
        };
        match variant {
            "trip" => {
                held(self, run, &[[i32::MAX, 0, 0, 0]; N]);
                assert!(self.engine.fault().is_some() && self.engine.observation().veto());
            }
            "heat" => {
                // Healthy twin. Charges both tweeters without a trip or veto.
                let frames: Frames = (0..N)
                    .map(|i| {
                        let x = ((i % 16) as i32 - 8) << 20;
                        [x, -x, 0, 0]
                    })
                    .collect();
                let before = facts(&self.engine)["power_bits"].clone();
                held(self, run, &frames);
                assert!(self.engine.fault().is_none() && !self.engine.observation().veto());
                assert_ne!(facts(&self.engine)["power_bits"], before);
            }
            // Unchanged numeric heat with an advanced boundary.
            "interrupt" => self.control("newer", |e| e.interrupt()),
            // Verified-off cooling changes heat without any frames.
            "cool" => {
                let recovery = RecoveryId {
                    source: 1,
                    attempt: 9,
                };
                self.control("newer-bind", |e| e.bind_recovery(recovery));
                let proof = VerifiedOff {
                    recovery,
                    boundary: self.engine.boundary(),
                    start: std::time::Duration::ZERO,
                    end: std::time::Duration::from_millis(5),
                };
                let before = facts(&self.engine)["power_bits"].clone();
                self.cool(proof, "newer");
                assert_ne!(facts(&self.engine)["power_bits"], before);
            }
            "none" => {}
            _ => panic!("unknown variant"),
        }
    }
}

pub fn run() {
    let init = next();
    match init["op"].as_str().unwrap() {
        "old" => old(init),
        "fresh" => fresh(init),
        _ => panic!("invalid initial state"),
    }
}

fn fd(init: &Value, name: &str) -> i32 {
    init["fds"][name].as_i64().unwrap() as i32
}

fn old(mut init: Value) {
    let rate = init["rate"].as_u64().unwrap() as usize;
    let key = init["key"].take();
    let variant = init["variant"].as_str().unwrap().to_owned();
    let shared = StatusStructs::default();
    let (config, plan) = prepare(rate);
    let mut run = Run::start(&config, &shared);
    let engine = SignalEngine::new(plan, Context::PreRelease);
    let region = Region::map(fd(&init, "n"));
    let mut o = Owner::new(engine, region, key.clone(), 1, false);
    o.cuts = serde_json::from_value(init["cuts"].take()).unwrap();
    o.qualify(&mut run, 1, 8, "observe");
    crate::spectrum::request_spectrum_data(crate::SpectrumSide::Capture);
    crate::spectrum::request_spectrum_data(crate::SpectrumSide::Playback);
    let mut prior = [[0; 4]; N];
    prior[3][2] = 1 << 24;
    run.pending = o.open(&mut run, &prior);
    let frames: Frames = serde_json::from_value(init["frames"].take()).unwrap();
    o.control("withdraw", |e| e.interrupt());
    let mut chunk = run.candidate(&frames);
    assert_eq!(s32(&chunk, 0), frames);
    let out = o.assess(&mut chunk, Main::Unknown, true, "withdrawn");
    assert_eq!(out, Output::Silence);
    assert!(run.convert(chunk).iter().all(|&b| b == 0));
    o.veto = o.engine.observation().veto();
    o.retiring = true;
    o.control("retire", |e| e.interrupt());
    // The existing one-shot record, written exactly as the disposal probe does.
    let existing = format!("/proc/self/fd/{}", fd(&init, "e"));
    serde_json::to_writer(
        File::create(existing).unwrap(),
        &(&key, o.veto, o.engine.snapshot()),
    )
    .unwrap();
    run.partial.extend_from_slice(&frames[..17]);
    reply(json!({"held_bytes":BYTES,"history":facts(&o.engine),"veto":o.veto,"covers":o.covers}));
    let cmd = next();
    assert!(cmd["op"] == "premature" && cmd["key"] == key);
    run.partial.clear();
    reply(json!({"partial":run.partial.len()}));
    assert_eq!(next()["op"], "late");
    o.newer(&mut run, &variant);
    run.partial.extend_from_slice(&frames[17..]);
    for _ in 0..4 {
        run.send(&frames);
    }
    reply(json!({"late":run.partial.len(),"queued":4}));
    let cmd = next();
    assert!(cmd["op"] == "fence" && cmd["key"] == key);
    o.at("before-closure", "fence");
    run.fence();
    o.at("after-closure", "fence");
    reply(json!({"fenced":key,"history":facts(&o.engine),"veto":o.veto,"covers":o.covers}));
    o.at("after-report", "fence");
    let cmd = next();
    assert!(cmd["op"] == "teardown" && cmd["key"] == key);
    drop(frames);
    let mut stopped = run.stop(config);
    reply(json!({"joined":true}));
    let cmd = next();
    assert!(cmd["op"] == "workers-gone" && cmd["key"] == key);
    assert_eq!(std::fs::read_dir("/proc/self/task").unwrap().count(), 1);
    assert_eq!(stopped["discarded_blocks"], 4);
    // Retire diagnostic audio only after the last possible producer exited.
    {
        let mut cap = shared.capture.write();
        let latest = cap.audio_buffer.read_latest(N, Some(0)).unwrap();
        assert!(latest.iter().any(|&v| v != 0.));
        cap.audio_buffer = Default::default();
    }
    {
        let mut pb = shared.playback.write();
        let latest = pb.audio_buffer.read_latest(2 * N, Some(2)).unwrap();
        assert_eq!(latest[3], 1. / 128.);
        pb.audio_buffer = Default::default();
    }
    for check in ["callback_closed", "command_closed", "config_closed"] {
        assert_eq!(stopped[check], true);
    }
    stopped["spectrum_rings_retired"] = json!(true);
    o.at("before", "receipt");
    stopped["receipt"] = key.clone();
    stopped["history"] = facts(&o.engine);
    stopped["veto"] = json!(o.veto);
    stopped["covers"] = json!(o.covers);
    reply(stopped);
    o.at("after", "receipt");
    // Optional same-process reconstruction under HOLD into a new binding.
    let cmd = next();
    if cmd["op"] == "exit" {
        return;
    }
    assert!(cmd["op"] == "construct" && cmd["key"] == key && cmd["hold"] == true);
    assert_eq!(cmd["binding"], 2);
    let (config, plan) = prepare(rate);
    let stale = o.rotate(Region::map(fd(&init, "s")), 2, "turnover");
    o.control("turnover", |e| e.install_after_retirement(plan).unwrap());
    let mut run = Run::start(&config, &shared);
    reply(
        json!({"held":true,"history":facts(&o.engine),"covers":o.covers,"stale_ticket_finished":stale}),
    );
    let cmd = next();
    assert!(cmd["op"] == "observe" && cmd["key"] == key);
    reply(o.qualify(&mut run, 1, 9, "requalify"));
    assert_eq!(next()["op"], "exit");
    run.stop(config);
}

/// Fresh replacement. The parent supplies the token and boundary it accepted.
/// This process re-reads the sealed record but applies no word policy itself.
fn fresh(mut init: Value) {
    let rate = init["rate"].as_u64().unwrap() as usize;
    let key = init["key"].take();
    let raw = std::fs::read(format!("/proc/self/fd/{}", fd(&init, "old"))).unwrap();
    assert_eq!(raw.len(), SIZE);
    // A republication without a reservation keeps the token. Take the newest.
    let record = |token: &Value| {
        (0..2)
            .filter_map(|i| {
                let base = HEAD + i * SLOT;
                let word =
                    |k: usize| u64::from_le_bytes(raw[base + k..base + k + 8].try_into().unwrap());
                let length = word(24) as usize;
                let complete = word(0) != 0 && word(0) % 2 == 0 && length <= SLOT - 32;
                (complete && json!(word(16)) == *token).then(|| (word(8), base, length))
            })
            .max()
            .map(|(_, base, length)| {
                let body = &raw[base + 32..base + 32 + length];
                serde_json::from_slice::<(Value, bool, Snapshot)>(body).unwrap()
            })
    };
    loop {
        let cmd = next();
        if cmd["op"] == "exit" {
            return;
        }
        assert_eq!(cmd["op"], "restore");
        let (config, plan) = prepare(rate);
        let restored = record(&cmd["token"]).and_then(|(source, veto, snapshot)| {
            let expected = serde_json::from_value(cmd["boundary"].clone()).unwrap();
            (source == key)
                .then(|| SignalEngine::restore(plan, expected, Some(snapshot)).ok())
                .flatten()
                .map(|engine| (engine, veto))
        });
        let Some((engine, veto)) = restored else {
            reply(json!({"denied":true}));
            continue;
        };
        if cmd["construct"] != true {
            reply(json!({"restorable":true,"veto":veto}));
            continue;
        }
        let shared = StatusStructs::default();
        let region = Region::map(fd(&init, "new"));
        let binding = cmd["binding"].as_u64().unwrap();
        let mut o = Owner::new(engine, region, key.clone(), binding, veto);
        let mut run = Run::start(&config, &shared);
        reply(json!({"held":true,"history":facts(&o.engine),"veto":veto,"covers":o.covers}));
        let cmd = next();
        if cmd["op"] == "observe" {
            reply(o.qualify(&mut run, 1, 9, "requalify"));
            assert_eq!(next()["op"], "exit");
        } else {
            assert_eq!(cmd["op"], "exit");
        }
        run.stop(config);
        return;
    }
}
