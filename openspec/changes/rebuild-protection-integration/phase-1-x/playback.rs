//! Private X adapter around O's managed worker. No reference data in this process.
use super::*;
use n100_a::{
    Window,
    autonomous::Session,
    now_ns,
    plan::{Digest, Sha256, marker},
};
use std::io::Write;

#[derive(Default)]
pub(super) struct Playback {
    custody: Vec<File>,
    input: u64,
    opening: u64,
    accepted: u64,
    held: u64,
    nonzero: u64,
    live_nonzero: u64,
    lanes: [u64; 5],
    offers: [Value; 3],
    prefix: Option<[u64; 2]>,
    fault: String,
    missed: bool,
    fault_at: u64,
    hashes: [Sha256; 6],
}

impl Playback {
    pub fn new(w: &mut Worker, io: &Session) -> Res<Self> {
        // As in O, history custody is supplied. No independent storage claim.
        let custody = w
            .history
            .files()
            .iter()
            .map(|f| f.try_clone())
            .collect::<Result<Vec<_>, _>>()?;
        w.custodian = w.history.registered(&custody);
        assert!(w.custodian && w.gate == Gate::Held);
        let fault = io.stimulus()["fault"].as_str().unwrap_or_default();
        let hz = w.history.record.scope.rate as u64;
        let opening = (2 * hz).div_ceil(256) * 256 + 512;
        Ok(Self {
            custody,
            opening,
            fault_at: opening + if fault == "decisive" { 0 } else { 256 },
            offers: [17, 239, 256].map(|count| json!({"count": count})),
            fault: match fault {
                "missed" | "decisive" => "peak",
                _ => fault,
            }
            .into(),
            missed: fault == "missed",
            ..Self::default()
        })
    }

    // One scheduled scripted capture per turn. W originates all three commands
    // and separately acknowledges the two zero-frame history publications.
    pub fn start(&mut self, w: &mut Worker, io: &mut Session, window: &Window) -> Res<bool> {
        let rate = u64::from(window.rate_hz);
        while self.input < self.opening + 512 {
            let from_end = self.opening + 512 - self.input;
            let due = window.start_ns - (from_end * 1_000_000_000).div_ceil(rate);
            let next = window.start_ns - ((from_end - 256) * 1_000_000_000).div_ceil(rate);
            let op = match self.input {
                0 => Some("hold"),
                256 => Some("observe"),
                f if f == self.opening => Some("open"),
                _ => None,
            };
            if let Some(op) = op {
                io.wait(due, &[], &["W"])?;
                let Some(cmd) = io.recv("W")? else {
                    return Ok(false);
                };
                let cmd: Value = serde_json::from_str(&cmd.to_string())?;
                let now = now_ns()?;
                if io.stopped()
                    || now >= due
                    || cmd["op"] != op
                    || cmd["floor"] != self.input
                    || cmd["issued"].as_u64().is_none_or(|t| t > now)
                    || cmd["by"].as_u64().is_none_or(|t| t <= now)
                    || cmd["until"].as_u64().is_none_or(|t| t > window.stop_ns)
                    || !w.control(op, now, &cmd)?
                {
                    return Ok(false);
                }
                if op != "open" {
                    io.wait(due, &[], &["W"])?;
                    if io.stopped()
                        || io
                            .recv("W")?
                            .is_none_or(|ack| ack["seen"] != w.assessment.words[5])
                    {
                        return Ok(false);
                    }
                }
            }
            let wake = io.wait(due, &[], &["W"])?;
            if io.stopped() || wake.notice_mask != 0 || wake.service_ns >= next {
                return Ok(false);
            }
            let frames: Frames = std::array::from_fn(|i| {
                let position = self.input + i as u64;
                let [a, b] = marker(u32::MAX, position, false);
                let [c, d] = marker(u32::MAX, position, true);
                [a, b, c, d]
            });
            let mut bytes = [0; 16 * N];
            for (dst, s) in bytes.chunks_exact_mut(4).zip(frames.iter().flatten()) {
                dst.copy_from_slice(&s.to_le_bytes());
            }
            if self.input == self.fault_at && !self.fault.is_empty() {
                INJECT.set(std::mem::take(&mut self.fault));
                SUPPRESS.set(self.missed);
            }
            let begin = now_ns()?;
            w.reserve(begin, 256)?;
            if !self.block(w, &frames, &bytes, now_ns()?)? {
                io.failed_point(now_ns()?, "direct_restriction", trip(|t| t.page.words[6]));
                return Ok(false);
            }
            let lo = now_ns()?;
            if lo >= next {
                return Ok(false);
            }
            // Keep the accepted decisive span outstanding through the next decision.
            if self.input != self.opening + 256 {
                self.consumed(w);
            }
            self.progress(w, io, lo, now_ns()?)?;
            io.span("prelude", begin, now_ns()?);
        }
        Ok(true)
    }

    pub fn block(&mut self, w: &mut Worker, frames: &Frames, bytes: &[u8], now: u64) -> Res<bool> {
        let start = self.input;
        self.input += 256;
        let params = &w.pipeline.as_ref().unwrap().params;
        if let Some(k) = start.checked_sub(self.opening) {
            // O's ordered changes through the downward Main ramp, closer together.
            let levels = match k / 256 {
                16 => Some([3., -6., -3., -9., -6.]),
                48 => Some([3., 18., 12., 6., 6.]),
                112 => Some([-6., 18., 12., 6., 6.]),
                _ => None,
            };
            if let Some(levels) = levels {
                for (i, db) in levels.into_iter().enumerate() {
                    params.set_target_volume(i, db);
                }
            }
        }
        let signal = w.process(now, frames, None)?;
        if !clear() || !w.history.covered() || w.measured[3] == 0 {
            return Ok(false);
        }
        if signal {
            let offers = if start == self.opening {
                &self.offers[..2]
            } else {
                &self.offers[2..]
            };
            for offer in offers {
                let from = w.sink.cursor;
                if !w.offer(now_ns()?, offer) {
                    return Ok(false);
                }
                self.accepted += (w.sink.cursor - from) as u64;
                if w.sink.pending() {
                    self.prefix = Some([start, start + w.sink.cursor as u64]);
                }
            }
        } else {
            self.held += 256;
        }
        let pcm = w.sink.observed_bytes(signal);
        self.hashes[0].update(bytes);
        for words in w.audit.chunks_exact(N) {
            let mut lane = [0; N * 8];
            for (dst, word) in lane.chunks_exact_mut(8).zip(words) {
                dst.copy_from_slice(&word.to_le_bytes());
            }
            self.hashes[1].update(lane);
        }
        for word in w.history.record.span.gain {
            self.hashes[2].update(word.to_le_bytes());
        }
        self.hashes[3].update(pcm);
        self.hashes[if signal { 4 } else { 5 }].update(pcm);
        for row in pcm.chunks_exact(72) {
            assert!(row[15..].iter().all(|&b| b == 0));
            let nz = u64::from(row[..15].iter().any(|&b| b != 0));
            self.nonzero += nz;
            if start >= self.opening + 768 {
                self.live_nonzero += nz;
            }
            for (dst, s) in self.lanes.iter_mut().zip(row.chunks_exact(3)) {
                *dst += u64::from(s != [0; 3]);
            }
        }
        Ok(true)
    }

    // Scripted synchronous drain. As in O's consumed transaction, retire only
    // complete offers. Fold the settled state into the next audio reservation.
    pub fn consumed(&self, w: &mut Worker) {
        if w.gate == Gate::Open {
            assert!(!w.sink.pending() && w.sink.cursor == N);
            w.backlog = 0;
            w.history.record.normal_frames = 0;
        }
    }

    pub fn progress(&self, w: &Worker, io: &Session, lo: u64, hi: u64) -> Res<()> {
        let r = &w.history.record;
        let o = r.decision.unwrap();
        let fields = [
            r.span.ticket,
            self.input,
            lo,
            hi,
            w.measured[0],
            w.measured[3],
            o.attempt().0,
            o.generation().0,
            o.reset().0,
            o.baseline_end().unwrap_or(0),
            o.healthy_frames(),
            o.required_frames(),
            u64::from(o.context() == Context::PreRelease),
            u64::from(o.main() == Main::Observable && !o.veto()),
            if r.signal { w.sink.cursor as u64 } else { 0 },
            o.floor(),
        ];
        let mut bytes = [0; 128];
        for (dst, word) in bytes.chunks_exact_mut(8).zip(fields) {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        if io.link("W_out").write(&bytes)? != bytes.len() {
            return Err("progress channel".into());
        }
        Ok(())
    }

    pub fn report(&self, w: &Worker) -> n100_a::plan::serde_json::Value {
        let r = &w.history.record;
        let digests = self.hashes.clone().map(|h| format!("{:x}", h.finalize()));
        let value = json!({"registered":w.history.registered(&self.custody), "input":self.input,
            "span":r.span,"candidate_published":r.signal,"through":w.through, "published":r.restriction, "direct":trip(|t|t.page.words),
            "decision":format!("{:?}",w.result), "authorized":w.sink.authorized_end,
            "backlog":w.backlog,"missed":self.missed,"accepted":self.accepted,"held":self.held,"prefix":self.prefix,
            "conversions":w.sink.conversions, "complete":w.engine.incident.complete(),
            "fault":w.engine.fault().map(|f| (f.reason,f.lane,f.frame)),
            "nonzero":self.nonzero, "source_nonzero":self.live_nonzero,"lanes":self.lanes,"sha256":digests});
        n100_a::plan::serde_json::from_str(&value.to_string()).unwrap()
    }
}

// Logical stream accounting only. Never grants authority, opens, offers, or
// assumes elapsed time. The real guard receives every full candidate once.
#[test]
#[ignore = "X full-range projection"]
fn project() -> Res<()> {
    use std::io::Read;
    let (rate, binding): (usize, u64) = serde_json::from_reader(File::open("scope.json")?)?;
    let scope = Scope {
        rate,
        binding,
        nonce: format!("{binding:032x}"),
        dsp: 1,
        pipeline: 1,
        write_id: None,
        power: false,
    };
    let mut w = Worker::new(scope, None, 0)?;
    let mut source = std::io::stdin().lock();
    let mut hashes = [Sha256::new(), Sha256::new(), Sha256::new()];
    let mut totals = [0; 3];
    let last = (rate * 360).next_multiple_of(N);
    let change = (rate * 210 + 37) as u32;
    for start in (0..last).step_by(N) {
        let mut bytes = [0; 16 * N];
        source.read_exact(&mut bytes)?;
        let frames: Frames = std::array::from_fn(|i| {
            let at = (start + i) as u64;
            let [a, b] = marker(change, at, false);
            let [c, d] = marker(change, at, true);
            [a, b, c, d]
        });
        for (i, (sample, raw)) in frames
            .iter()
            .flatten()
            .zip(bytes.chunks_exact(4))
            .enumerate()
        {
            assert_eq!(
                sample.to_le_bytes(),
                raw,
                "input frame {} lane {}",
                start + i / 4,
                i % 4
            );
        }
        let now = start as u64 * 1_000_000_000 / rate as u64;
        w.reserve(now, N as u64)?;
        assert!(!w.process(now, &frames, None)?);
        assert!(clear() && w.history.covered() && w.result == Some(Output::Silence));
        assert_eq!(w.through, (start + N) as u64);
        assert!(w.sink.observed_bytes(false).iter().all(|&b| b == 0));
        for (j, (lo, hi)) in [(0, 60 * rate), (60 * rate, 360 * rate), (360 * rate, last)]
            .into_iter()
            .enumerate()
        {
            let first = lo.max(start);
            let end = hi.min(start + N);
            if first < end {
                totals[j] += end - first;
                hashes[j].update(&bytes[(first - start) * 16..(end - start) * 16]);
            }
        }
    }
    assert_eq!(source.read(&mut [0])?, 0);
    assert_eq!(w.sink.conversions, (last / N) as u64);
    assert_eq!(w.pipeline.take().unwrap().dispose()?, (0, 0));
    let out = json!({"assessed":w.through,"blocks":w.sink.conversions,"frames":totals,
        "change":change,"digests":hashes.map(|h|format!("{:x}",h.finalize()))});
    std::fs::write("projection.json", serde_json::to_vec(&out)?)?;
    Ok(())
}
