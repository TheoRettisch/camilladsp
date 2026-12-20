//! Memory endpoints around the ordinary four-party v5 pipeline. The only
//! playback recipient is the final guard. No device or second signal route.
use super::*;
use crate::{
    CaptureStatus, CommandMessage, PlaybackStatus, ProcessingParameters, Res, StatusMessage,
    StatusStructs,
    audiodevice::*,
    config::{
        AlsaSampleFormat, PipelineStep,
        admission::Negotiated,
        graph::{Prepared, Requirements},
    },
    engine_pipeline::{EnginePipeline, start_with_devices},
    filters::fftconv::ConvCoeffCache,
    utils::conversions::buffer_to_chunk_rawbytes,
};
use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use std::{
    sync::{Arc, Barrier},
    thread::{Builder, JoinHandle},
    time::Duration,
};

struct Input(Receiver<AudioChunk>, Sender<()>);
impl CaptureDevice for Input {
    fn start(
        &mut self,
        audio: AudioSender,
        barrier: Arc<Barrier>,
        status: Sender<StatusMessage>,
        commands: Receiver<CommandMessage>,
        _: Arc<RwLock<CaptureStatus>>,
        _: Arc<ProcessingParameters>,
    ) -> Res<Box<JoinHandle<()>>> {
        let (rx, ack) = (self.0.clone(), self.1.clone());
        Ok(Box::new(Builder::new().name("capture".into()).spawn(move || {
            status.send(StatusMessage::CaptureReady).unwrap();
            barrier.wait();
            loop {
                crossbeam_channel::select! {
                    recv(commands) -> _ => break,
                    recv(rx) -> chunk => {
                        let Ok(chunk) = chunk else { break };
                        if audio.send(AudioMessage::Audio(chunk)).is_err() || ack.send(()).is_err() { break }
                    }
                }
            }
            let _ = audio.send(AudioMessage::EndOfStream);
        })?))
    }
}

struct OutputQueue(Sender<AudioChunk>, Sender<usize>);
impl PlaybackDevice for OutputQueue {
    fn start(
        &mut self,
        audio: AudioReceiver,
        barrier: Arc<Barrier>,
        status: Sender<StatusMessage>,
        _: Arc<RwLock<PlaybackStatus>>,
        _: Arc<ProcessingParameters>,
    ) -> Res<Box<JoinHandle<()>>> {
        let (tx, discarded) = (self.0.clone(), self.1.clone());
        Ok(Box::new(Builder::new().name("playback".into()).spawn(
            move || {
                status.send(StatusMessage::PlaybackReady).unwrap();
                barrier.wait();
                let mut count = 0;
                while let Ok(AudioMessage::Audio(chunk)) = audio.recv() {
                    if tx.send(chunk).is_err() {
                        count += 1;
                    }
                }
                let _ = discarded.send(count);
            },
        )?))
    }
}

pub(super) type Frames = [[i32; 4]; N];

pub(super) struct Pipeline {
    engine: EnginePipeline,
    input: Sender<AudioChunk>,
    ack: Receiver<()>,
    output: Receiver<AudioChunk>,
    discarded: Receiver<usize>,
    pub params: Arc<ProcessingParameters>,
    partial: Vec<[i32; 4]>,
}

impl Pipeline {
    pub fn start(rate: usize, power: bool) -> Res<(Self, Plan)> {
        if !matches!(rate, 44100 | 48000) {
            return Err("unbound rate".into());
        }
        let doc: Value =
            yaml_serde::from_str(include_str!("../../../testdata/protection-parity.yml"))?;
        let mut inventory = doc["processors"]["protection"]["parameters"].clone();
        for key in ["activity", "routing_sha256"] {
            inventory.as_object_mut().unwrap().remove(key);
        }
        if power {
            for (name, kind, tau, limit) in [
                ("s", "short_power", 0.1, -20.),
                ("l", "long_power", 1., -25.),
            ] {
                inventory["policies"][name] = json!({"kind":kind,"targets":["tw_l","tw_r"],
                    "tau_s":tau,"limit_dbfs":limit});
            }
        }
        let required = Requirements {
            calibration: 1,
            targets: serde_json::from_value(inventory)?,
        };
        // A four-block impulse makes a surviving filter observable even behind HOLD.
        let mut taps = vec![0.; 4 * N + 1];
        taps[4 * N] = 1.;
        let mapping: Vec<_> = (0..6)
            .map(|dest| json!({"dest":dest,"sources":[{"channel":dest%4}]}))
            .collect();
        let graph = json!({
            "devices":{"samplerate":rate,"chunksize":N,"queuelimit":1,
                "multithreaded":true,"worker_threads":2,"volume_limit":0.0,"volume_ramp_time_ms":20.0,
                "capture":{"type":"Alsa","device":"input","channels":4,"format":"S32_LE"},
                "playback":{"type":"Alsa","device":"output","channels":LANES,"format":"S24_3_LE"}},
            "mixers":{"out":{"channels":{"in":4,"out":LANES},"mapping":mapping}},
            "filters":{"echo":{"type":"Conv","parameters":{"type":"Values","values":taps}}},
            "protection":{"name":"guard","channels":LANES,"mode":"Managed","parameters":required.targets},
            "pipeline":[{"type":"Mixer","name":"out"},{"type":"Filter","channels":[4,5],"names":["echo"]},
                        {"type":"Processor","name":"guard"}]
        });
        let prepared = Prepared::prepare(serde_json::from_value(graph)?, None, &required)?;
        // Scripted transport facts. No snd_pcm handle is created.
        Negotiated {
            id: prepared.id(),
            rate,
            lanes: LANES,
            format: AlsaSampleFormat::S24_3_LE,
            period: 128,
            buffer: 1024,
            direct_hw: true,
        }
        .verify(&prepared)?;
        let mut config = prepared.graph().config.clone();
        if !matches!(config.pipeline.as_mut().and_then(Vec::pop),Some(PipelineStep::Processor(p)) if p.name=="guard" && !p.is_bypassed())
        {
            return Err("missing final guard".into());
        }
        let cache = ConvCoeffCache::transformed(&config, &["echo".into()], prepared.impulses())?;
        if cache.len() != 1 {
            return Err("missing prepared FIR".into());
        }
        let (input, rx) = bounded(0);
        let (tx, output) = bounded(0);
        let (done, ack) = bounded(0);
        let (count, discarded) = bounded(1);
        let shared = StatusStructs::default();
        let (mut engine, status) = start_with_devices(
            &config,
            &shared,
            || Box::new(Input(rx, done)),
            || Box::new(OutputQueue(tx, count)),
            cache,
        );
        for _ in 0..2 {
            match status.recv_timeout(Duration::from_secs(2))? {
                StatusMessage::PlaybackReady => engine.set_playback_ready(),
                StatusMessage::CaptureReady => engine.set_capture_ready(),
                _ => return Err("worker startup failed".into()),
            }
        }
        if !engine.release_barrier_if_ready() {
            return Err("incomplete startup".into());
        }
        Ok((
            Self {
                engine,
                input,
                ack,
                output,
                discarded,
                params: shared.processing,
                partial: Vec::with_capacity(N),
            },
            prepared.into_plan(),
        ))
    }

    fn send(&self, frames: &Frames) -> Res<()> {
        let mut bytes = [0; N * 16];
        for (dst, s) in bytes.chunks_exact_mut(4).zip(frames.iter().flatten()) {
            dst.copy_from_slice(&s.to_le_bytes());
        }
        let chunk = buffer_to_chunk_rawbytes(
            &bytes,
            4,
            &crate::config::BinarySampleFormat::S32_LE,
            bytes.len(),
            &[true; 4],
            false,
        );
        self.input.send_timeout(chunk, Duration::from_secs(2))?;
        self.ack.recv_timeout(Duration::from_secs(2))?;
        Ok(())
    }

    pub fn candidate(&mut self, frames: &Frames) -> Res<AudioChunk> {
        if self.partial.is_empty() {
            self.send(frames)?;
        } else {
            let mut block = [[0; 4]; N];
            let n = self.partial.len();
            block[..n].copy_from_slice(&self.partial);
            block[n..].copy_from_slice(&frames[..N - n]);
            self.partial.copy_from_slice(&frames[N - n..]);
            self.send(&block)?;
        }
        Ok(self.output.recv_timeout(Duration::from_secs(2))?)
    }

    pub fn backlog(&mut self, frames: &Frames) -> Res<()> {
        self.partial.extend_from_slice(&frames[17..]);
        // Block the playback rendezvous, then fill both RT queues.
        for _ in 0..4 {
            self.send(frames)?;
        }
        Ok(())
    }

    pub fn dispose(self) -> Res<(usize, usize)> {
        let partial = self.partial.len();
        drop((self.partial, self.output));
        self.engine.stop(false);
        let count = self.discarded.recv_timeout(Duration::from_secs(1))?;
        if !matches!(
            self.input.try_send(AudioChunk::new(vec![], 0., 0., 0, 0)),
            Err(crossbeam_channel::TrySendError::Disconnected(_))
        ) {
            return Err("capture still reachable".into());
        }
        // Rayon may still be tearing down after the processing join. In this
        // dedicated test process only libtest and its single test may survive.
        let limit = std::time::Instant::now() + Duration::from_secs(1);
        while std::fs::read_dir("/proc/self/task")?.count() > 2 {
            if std::time::Instant::now() >= limit {
                return Err("workers still live".into());
            }
            std::thread::yield_now();
        }
        Ok((partial, count))
    }
}
