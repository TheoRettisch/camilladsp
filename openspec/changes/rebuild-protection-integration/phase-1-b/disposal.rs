//! Offline Phase 1B probe. Copied into the pinned private export only.
use super::*;
use crate::{
    CaptureStatus, CommandMessage, PlaybackStatus, ProcessingParameters, Res, StatusMessage,
    StatusStructs,
    audiochunk::AudioChunk,
    audiodevice::*,
    config::{
        BinarySampleFormat::*,
        Configuration,
        graph::{Prepared, Requirements},
    },
    engine_pipeline::{EnginePipeline, start_with_devices},
    utils::conversions::{buffer_to_chunk_rawbytes, chunk_to_buffer_rawbytes},
};
use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::BufRead,
    sync::{Arc, Barrier},
    thread::{Builder, JoinHandle},
};

const N: usize = 256;
const BYTES: usize = 24 * N * 3;
type Frames = Vec<[i32; 4]>;

fn prepare(rate: usize) -> (Configuration, Plan) {
    let doc: Value =
        yaml_serde::from_str(include_str!("../../testdata/protection-parity.yml")).unwrap();
    let mut inventory = doc["processors"]["protection"]["parameters"].clone();
    for key in ["activity", "routing_sha256"] {
        inventory.as_object_mut().unwrap().remove(key);
    }
    let loads = ["tw_l", "tw_r"];
    inventory["policies"]["s"] =
        json!({"kind":"short_power","targets":loads,"tau_s":0.005,"limit_dbfs":-20.0});
    inventory["policies"]["l"] =
        json!({"kind":"long_power","targets":loads,"tau_s":0.01,"limit_dbfs":-25.0});
    let required = Requirements {
        calibration: 1,
        targets: serde_json::from_value(inventory).unwrap(),
    };
    // A copy delayed by four blocks makes a retained filter visible *inside* observation.
    let mut taps = vec![0.; 4 * N + 1];
    taps[4 * N] = 1.;
    let graph = json!({
        "devices":{"samplerate":rate,"chunksize":N,"queuelimit":1,
            "multithreaded":true,"worker_threads":2,
            "capture":{"type":"Alsa","device":"input","channels":4,"format":"S32_LE"},
            "playback":{"type":"Alsa","device":"output","channels":24,"format":"S24_3_LE"}},
        "mixers":{"out":{"channels":{"in":4,"out":24},"mapping":[
            {"dest":0,"sources":[{"channel":0}]},{"dest":1,"sources":[{"channel":1}]},
            {"dest":2,"sources":[{"channel":2}]},{"dest":3,"sources":[{"channel":3}]},
            {"dest":4,"sources":[{"channel":0}]},{"dest":5,"sources":[{"channel":1}]}]}},
        "filters":{"echo":{"type":"Conv","parameters":{"type":"Values","values":taps}}},
        "protection":{"name":"guard","channels":24,"mode":"Managed","parameters":required.targets},
        "pipeline":[{"type":"Mixer","name":"out"},{"type":"Filter","channels":[4,5],"names":["echo"]},
                    {"type":"Processor","name":"guard"}]
    });
    let prepared =
        Prepared::prepare(serde_json::from_value(graph).unwrap(), None, &required).unwrap();
    // v5 has no executable guard step. The probe owns it at the channel output.
    let mut config = prepared.graph().config.clone();
    assert!(
        matches!(config.pipeline.as_mut().unwrap().pop(), Some(crate::config::PipelineStep::Processor(p)) if p.name=="guard")
    );
    (config, prepared.plan)
}

fn capture(frames: &[[i32; 4]]) -> AudioChunk {
    assert_eq!(frames.len(), N);
    let bytes: Vec<_> = frames
        .iter()
        .flatten()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    buffer_to_chunk_rawbytes(&bytes, 4, &S32_LE, bytes.len(), &[true; 4], false)
}

// The rendezvous after each send lets the supervisor establish real backpressure.
struct Input(Receiver<Option<AudioChunk>>, Sender<()>);
impl CaptureDevice for Input {
    fn start(
        &mut self,
        audio: AudioSender,
        barrier: Arc<Barrier>,
        status: Sender<StatusMessage>,
        commands: Receiver<CommandMessage>,
        capture_status: Arc<RwLock<CaptureStatus>>,
        _: Arc<ProcessingParameters>,
    ) -> Res<Box<JoinHandle<()>>> {
        let (rx, ack) = (self.0.clone(), self.1.clone());
        Ok(Box::new(Builder::new().name("capture".into()).spawn(
            move || {
                status.send(StatusMessage::CaptureReady).unwrap();
                barrier.wait();
                loop {
                    crossbeam_channel::select! {
                        recv(commands) -> command => {
                            assert!(matches!(command,Ok(CommandMessage::Exit)));
                            break;
                        }
                        recv(rx) -> chunk => {
                            let Some(chunk) = chunk.unwrap() else {
                                // Close callback ingress before acknowledging exclusion.
                                // Keep the worker alive for the real Stop and EOS.
                                drop(rx);
                                ack.send(()).unwrap();
                                assert!(matches!(commands.recv(),Ok(CommandMessage::Exit)));
                                break;
                            };
                            crate::push_capture_audio_buffer(&capture_status,&chunk);
                            audio.send(AudioMessage::Audio(chunk)).unwrap();
                            ack.send(()).unwrap();
                        }
                    }
                }
                audio.send(AudioMessage::EndOfStream).unwrap();
            },
        )?))
    }
}

struct Sink(Sender<AudioChunk>, Sender<usize>);
impl PlaybackDevice for Sink {
    fn start(
        &mut self,
        audio: AudioReceiver,
        barrier: Arc<Barrier>,
        status: Sender<StatusMessage>,
        _: Arc<RwLock<PlaybackStatus>>,
        _: Arc<ProcessingParameters>,
    ) -> Res<Box<JoinHandle<()>>> {
        let tx = self.0.clone();
        let discarded = self.1.clone();
        Ok(Box::new(Builder::new().name("playback".into()).spawn(
            move || {
                status.send(StatusMessage::PlaybackReady).unwrap();
                barrier.wait();
                let mut count = 0;
                while let AudioMessage::Audio(chunk) = audio.recv().unwrap() {
                    // A disconnected sink discards all pending frames through EOS.
                    if tx.send(chunk).is_err() {
                        count += 1;
                    }
                }
                discarded.send(count).unwrap();
            },
        )?))
    }
}

struct Run {
    pipeline: EnginePipeline,
    input: Sender<Option<AudioChunk>>,
    ack: Receiver<()>,
    output: Receiver<AudioChunk>,
    discarded: Receiver<usize>,
    status: StatusStructs,
    partial: Frames,
    pending: Vec<u8>,
    conversion: Vec<u8>,
}

impl Run {
    fn start(config: &Configuration, shared: &StatusStructs) -> Self {
        assert_eq!(shared.capture.read().audio_buffer.channel_count(), 0);
        assert_eq!(shared.playback.read().audio_buffer.channel_count(), 0);
        let (input, rx) = bounded(0);
        let (tx, output) = bounded(0);
        let (done, ack) = bounded(0);
        let (count, discarded) = bounded(1);
        let (mut pipeline, status) = start_with_devices(
            config,
            shared,
            Box::new(Input(rx, done)),
            Box::new(Sink(tx, count)),
        );
        for _ in 0..2 {
            match status.recv().unwrap() {
                StatusMessage::PlaybackReady => pipeline.set_playback_ready(),
                StatusMessage::CaptureReady => pipeline.set_capture_ready(),
                _ => panic!("startup failed"),
            }
        }
        assert!(pipeline.release_barrier_if_ready());
        Self {
            pipeline,
            input,
            ack,
            output,
            discarded,
            status: shared.clone(),
            partial: vec![],
            pending: vec![],
            conversion: vec![0xa5; BYTES],
        }
    }

    fn send(&self, frames: &[[i32; 4]]) {
        let chunk = capture(frames);
        self.input.send(Some(chunk)).unwrap();
        self.ack.recv().unwrap();
    }

    fn fence(&self) {
        self.input.send(None).unwrap();
        self.ack.recv().unwrap();
        assert!(matches!(
            self.input.try_send(Some(capture(&[[0; 4]; N]))),
            Err(crossbeam_channel::TrySendError::Disconnected(_))
        ));
    }

    fn candidate(&mut self, frames: &[[i32; 4]]) -> AudioChunk {
        self.partial.extend_from_slice(frames);
        self.send(&self.partial[..N]);
        self.partial.drain(..N);
        self.output.recv().unwrap()
    }

    fn convert(&mut self, chunk: AudioChunk) -> &[u8] {
        crate::push_playback_audio_buffer(&self.status.playback, &chunk);
        assert_eq!(
            chunk_to_buffer_rawbytes(chunk, &mut self.conversion, &S24_3_LE),
            (BYTES, 0)
        );
        &self.conversion
    }

    fn stop(self, previous: Configuration) -> Value {
        let command = self.pipeline.tx_command_cap.clone();
        let config = self.pipeline.tx_pipeconf.clone();
        let pending = self.pending.len();
        let partial = self.partial.len();
        drop(self.output);
        self.pipeline.stop(false);
        assert_eq!(
            self.status.capture.read().state,
            crate::ProcessingState::Inactive
        );
        drop((self.partial, self.pending, self.conversion));
        let change = (
            crate::config::ConfigChange::Devices,
            previous,
            crate::filters::fftconv::ConvCoeffCache::new(),
        );
        json!({"partial_frames":partial,"pending_bytes":pending,
            "discarded_blocks":self.discarded.recv().unwrap(),
            "callback_closed":self.input.send(Some(capture(&[[0;4];N]))).is_err(),
            "command_closed":command.send(CommandMessage::Exit).is_err(),
            "config_closed":config.send(change).is_err()})
    }
}

fn facts(engine: &SignalEngine) -> Value {
    let mut powers = json!({});
    for (d, h) in engine.plan.destinations.iter().zip(&engine.history) {
        if d.policy.short_limit.is_some() {
            let p = h.policy.power;
            powers[d.id.text().unwrap()] = json!([p.short.to_bits(), p.long.to_bits()]);
        }
    }
    let obs = engine.observation();
    json!({"power_bits":powers,"boundary":engine.boundary(),"reset":obs.reset(),"origin":obs.origin(),
        "continuity":engine.incident.continuity(),"fault_generation":engine.incident.generation(),
        "veto":obs.veto(),"credit":obs.healthy_frames(),"end":obs.end(),
        "members":engine.incident().map(Incident::members),"primary":engine.fault()})
}

fn zeros(chunk: &AudioChunk) -> bool {
    chunk.valid_frames == N
        && chunk.waveforms.len() == 24
        && chunk
            .waveforms
            .iter()
            .all(|w| w.len() == N && w.iter().all(|&x| x == 0.))
}

fn observe(run: &mut Run, engine: &mut SignalEngine, owner: u64, attempt: u64) -> Value {
    engine.begin(Context::PreRelease);
    engine.bind_recovery(RecoveryId {
        source: owner,
        attempt,
    });
    let start = engine.observation();
    let required = start.required_frames();
    assert_eq!(start.healthy_frames(), 0);
    let mut baseline_power = Value::Null;
    for credit in (0..=required).step_by(N) {
        assert!(!engine.observation().ready());
        let mut block = run.candidate(&[[0; 4]; N]);
        assert!(
            zeros(&block),
            "contamination before hold at credit {credit}"
        );
        assert_eq!(
            engine.process(&mut block.waveforms, N, Main::Observable, true),
            Output::Silence
        );
        assert!(run.convert(block).iter().all(|&b| b == 0));
        assert_eq!(engine.observation().healthy_frames(), credit);
        if credit == 0 {
            baseline_power = facts(engine)["power_bits"].take();
        }
    }
    let end = engine.observation();
    assert!(end.ready());
    json!({"attempt":attempt,"baseline_end":end.baseline_end(),"baseline_power_bits":baseline_power,"start":start.end(),
        "credited":end.healthy_frames(),"required":required,"end":end.end()})
}

fn opened(run: &mut Run, engine: &mut SignalEngine, frames: &[[i32; 4]]) -> Vec<u8> {
    let mut block = run.candidate(frames);
    assert!(engine.observation().ready() && engine.observation().context() == Context::PreRelease);
    if frames.iter().flatten().all(|&x| x == 0) {
        assert!(zeros(&block));
    }
    assert_eq!(
        engine.process(&mut block.waveforms, N, Main::Observable, false),
        Output::Candidate
    );
    assert!(!engine.observation().veto() && engine.fault().is_none());
    let pcm = run.convert(block).to_vec();
    engine.begin(Context::Normal);
    pcm
}

fn next() -> Value {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

fn reply(row: Value) {
    println!("{row}");
}

fn s32(chunk: &AudioChunk, offset: usize) -> Frames {
    (0..N)
        .map(|i| {
            std::array::from_fn(|ch| (chunk.waveforms[offset + ch][i] * 2147483648.).round() as i32)
        })
        .collect()
}

pub fn run() {
    let mut init = next();
    let rate = init["rate"].as_u64().unwrap() as usize;
    let binding = init["key"].take();
    let key = &binding;
    let file = format!("/proc/self/fd/{}", init["fd"]);
    // v5 keeps this bundle across Stop. Only a fresh process gets new Arcs.
    let shared = StatusStructs::default();
    let previous = match init["op"].as_str().unwrap() {
        "old" => match retire(init, key, rate, &file, &shared) {
            Some(engine) => Some(engine),
            None => return,
        },
        "fresh" => None,
        _ => panic!("invalid initial state"),
    };
    reconstruct(previous, key, rate, &file, &shared);
}

fn overload(run: &mut Run, engine: &mut SignalEngine) {
    engine.begin(Context::PreRelease);
    let mut chunk = run.candidate(&[[i32::MAX, 0, 0, 0]; N]);
    assert_eq!(
        engine.process(&mut chunk.waveforms, N, Main::Observable, true),
        Output::Silence
    );
    assert!(engine.fault().is_some() && engine.observation().veto());
}

fn retire(
    mut init: Value,
    key: &Value,
    rate: usize,
    file: &str,
    shared: &StatusStructs,
) -> Option<SignalEngine> {
    let (config, plan) = prepare(rate);
    let mut run = Run::start(&config, shared);
    let mut engine = SignalEngine::new(plan, Context::PreRelease);
    observe(&mut run, &mut engine, 1, 8);
    crate::spectrum::request_spectrum_data(crate::SpectrumSide::Capture);
    crate::spectrum::request_spectrum_data(crate::SpectrumSide::Playback);
    // A converted, unsubmitted diagnostic on lane 2 is pending at withdrawal.
    let mut prior = [[0; 4]; N];
    prior[3][2] = 1 << 24;
    run.pending = opened(&mut run, &mut engine, &prior);
    assert!(run.pending.iter().any(|&b| b != 0));
    let frames: Frames = serde_json::from_value(init["frames"].take()).unwrap();
    let healthy = init["healthy"] == true;
    if !healthy {
        // Withdrawal is unconditional. No controller decision is needed here.
        engine.interrupt();
    }
    let mut chunk = run.candidate(&frames);
    assert_eq!(s32(&chunk, 0), frames);
    let main = if healthy {
        Main::Observable
    } else {
        Main::Unknown
    };
    let decision = engine.process(&mut chunk.waveforms, N, main, !healthy);
    let pcm = run.convert(chunk);
    if healthy {
        assert_eq!(decision, Output::Candidate);
        reply(json!({"pcm":pcm,"history":facts(&engine)}));
        run.stop(config);
        return None;
    }
    assert_eq!(decision, Output::Silence);
    assert!(pcm.iter().all(|&b| b == 0));
    if init["retain"] == true {
        // Counterfactual only. Inspect the pre-mask candidate, never submit it.
        for delay in 1..=4 {
            let mut chunk = run.candidate(&[[0; 4]; N]);
            if delay == 4 {
                reply(json!({"echo":s32(&chunk,4)}));
            }
            assert_eq!(
                engine.process(&mut chunk.waveforms, N, Main::Unknown, true),
                Output::Silence
            );
        }
        run.stop(config);
        return None;
    }
    if init["trip"] == true {
        overload(&mut run, &mut engine);
    }
    // Interruption advances the boundary and clears instantaneous veto evidence.
    // Retain that restriction with the checkpoint, separately from readiness.
    let veto = engine.observation().veto();
    engine.interrupt();
    serde_json::to_writer(File::create(file).unwrap(), &(key, veto, engine.snapshot())).unwrap();
    run.partial.extend_from_slice(&frames[..17]);
    reply(json!({"held_bytes":BYTES,"history":facts(&engine),"veto":veto}));
    let permit = next();
    assert_eq!(permit["op"], "premature");
    assert_eq!(permit["key"], *key);
    run.partial.clear();
    reply(json!({"partial":run.partial.len()}));
    let cmd = next();
    assert_eq!(cmd["op"], "late");
    // Negative control. A later completed assessment invalidates the sealed record.
    if cmd["newer"] == true {
        overload(&mut run, &mut engine);
    }
    // Capture suffix alone into the assembly buffer. The queue stress copies
    // are independent possible stores, never new Backend writes.
    run.partial.extend_from_slice(&frames[17..]);
    if cmd["drain"] == true {
        let mut chunk = run.candidate(&[[0; 4]; 17]);
        let leaked = s32(&chunk, 0);
        assert_eq!(
            engine.process(&mut chunk.waveforms, N, Main::Unknown, true),
            Output::Silence
        );
        reply(json!({"leaked":leaked}));
        run.stop(config);
        return None;
    }
    for _ in 0..4 {
        run.send(&frames);
    }
    reply(json!({"late":run.partial,"queued":4}));
    let fence = next();
    assert_eq!(fence["op"], "fence");
    assert_eq!(fence["key"], *key);
    run.fence();
    reply(json!({"fenced":key,"history":facts(&engine)}));
    loop {
        let cmd = next();
        if cmd["op"] == "teardown" && cmd["key"] == *key {
            break;
        }
        reply(json!({"denied":true}));
    }
    drop(frames);
    let mut stopped = run.stop(config);
    if std::env::var_os("DETACH_PROCESSING").is_some() {
        reply(stopped);
        assert_eq!(next()["op"], "exit");
        return None;
    }
    // Stop can return before Rayon finishes shutting down. Require a separate
    // supervisor observation of the original worker set before issuing a receipt.
    reply(json!({"joined":true}));
    let observed = next();
    assert_eq!(observed["op"], "workers-gone");
    assert_eq!(observed["key"], *key);
    assert_eq!(std::fs::read_dir("/proc/self/task").unwrap().count(), 1);
    assert_eq!(stopped["discarded_blocks"], 4);
    // The shared diagnostic rings still contain raw samples after Stop. Only
    // retire them after the last possible producer has exited.
    {
        let mut cap = shared.capture.write();
        assert!(
            cap.audio_buffer
                .read_latest(N, Some(0))
                .unwrap()
                .iter()
                .any(|&v| v != 0.)
        );
        cap.audio_buffer = Default::default();
    }
    {
        let mut pb = shared.playback.write();
        assert_eq!(
            pb.audio_buffer.read_latest(2 * N, Some(2)).unwrap()[3],
            1. / 128.
        );
        pb.audio_buffer = Default::default();
    }
    assert_eq!(shared.capture.read().audio_buffer.channel_count(), 0);
    assert_eq!(shared.playback.read().audio_buffer.channel_count(), 0);
    stopped["spectrum_rings_retired"] = json!(true);
    for check in ["callback_closed", "command_closed", "config_closed"] {
        assert_eq!(stopped[check], true);
    }
    stopped["receipt"] = key.clone();
    stopped["history"] = facts(&engine);
    reply(stopped);
    Some(engine)
}

fn reconstruct(
    previous: Option<SignalEngine>,
    key: &Value,
    rate: usize,
    file: &str,
    shared: &StatusStructs,
) {
    let construct = loop {
        let cmd = next();
        if cmd["op"] == "exit" {
            return;
        }
        if cmd["op"] == "construct"
            && cmd["key"] == *key
            && cmd["hold"] == true
            && cmd["owner"].is_u64()
            && cmd["successor"].is_string()
            && cmd["successor"] != *key
            && previous
                .as_ref()
                .is_none_or(|old| cmd["boundary"] == json!(old.boundary()))
        {
            break cmd;
        }
        reply(json!({"denied":true}));
    };
    let (config, plan) = prepare(rate);
    let mut engine = if let Some(mut old) = previous {
        old.install_after_retirement(plan).unwrap();
        old
    } else {
        let (source, veto, snapshot): (Value, bool, Snapshot) =
            serde_json::from_reader(File::open(file).unwrap()).unwrap();
        assert_eq!(source, *key);
        assert!(!veto || construct["veto"] == true);
        let expected = serde_json::from_value(construct["boundary"].clone()).unwrap();
        let Ok(engine) = SignalEngine::restore(plan, expected, Some(snapshot)) else {
            reply(json!({"denied":true}));
            return;
        };
        engine
    };
    let mut run = Run::start(&config, shared);
    let new = &construct["successor"];
    let mut observing = false;
    reply(json!({"held":true,"history":facts(&engine)}));
    loop {
        let cmd = next();
        if cmd["op"] == "exit" {
            break;
        }
        if cmd["key"] != *new
            || cmd["owner"] != construct["owner"]
            || engine.fault().is_some()
            || construct["veto"] != false
        {
            reply(json!({"denied":true}));
            continue;
        }
        match cmd["op"].as_str().unwrap() {
            "observe" if !observing => {
                observing = true;
                reply(observe(
                    &mut run,
                    &mut engine,
                    construct["owner"].as_u64().unwrap(),
                    9,
                ));
            }
            "open" if observing => {
                reply(json!({"pcm":opened(&mut run,&mut engine,&[[0;4];N])}));
                let play = next();
                assert_eq!(play["key"], *new);
                assert_eq!(play["op"], "grant");
                let frames: Frames = serde_json::from_value(play["frames"].clone()).unwrap();
                let mut chunk = run.candidate(&frames);
                assert_eq!(s32(&chunk, 0), frames);
                assert_eq!(
                    engine.process(&mut chunk.waveforms, N, Main::Observable, false),
                    Output::Candidate
                );
                reply(json!({"pcm":run.convert(chunk)}));
                break;
            }
            _ => reply(json!({"denied":true})),
        }
    }
    run.stop(config);
}
