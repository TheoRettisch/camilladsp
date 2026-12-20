//! Supplied Watchdog commands and scripted outcomes. Not exposed by D's endpoint.
use super::*;

#[path = "recovery.rs"]
mod supervised;

pub(super) fn configure(scope: &mut Scope) -> Res<()> {
    scope.power = true;
    scope.write_id = std::env::var("D_WRITE").ok();
    Ok(())
}

impl Worker {
    pub(super) fn proof(e: &mut SignalEngine, start: u64, end: u64) -> VerifiedOff {
        let recovery = RecoveryId {
            source: 1,
            attempt: 8,
        };
        e.bind_recovery(recovery);
        VerifiedOff {
            recovery,
            boundary: e.boundary(),
            start: Duration::from_nanos(start),
            end: Duration::from_nanos(end),
        }
    }

    fn details(&self) -> Value {
        let o = self.engine.observation();
        let powers: Vec<_> = self
            .engine
            .history
            .iter()
            .zip(&self.engine.plan.destinations)
            .filter(|(_, d)| d.policy.short_limit.is_some())
            .map(|(h, d)| {
                let p = h.policy.power;
                let q = h.policy.preview.unwrap_or(p);
                json!([
                    d.id.text(),
                    p.short.to_bits(),
                    p.long.to_bits(),
                    q.short.to_bits(),
                    q.long.to_bits()
                ])
            })
            .collect();
        let members: Vec<_> = self
            .engine
            .incident
            .members()
            .iter()
            .map(|m| {
                json!([
                    m.first.reason.kind(),
                    m.first.destination.text(),
                    m.first.lane,
                    m.first.frame,
                    m.latest.frame,
                    m.occurrences
                ])
            })
            .collect();
        let r = &self.history.record;
        json!({"ticket":r.span.ticket,"history_seq":self.assessment.words[11],"through":self.through,
            "state":self.assessment.words[6],"held":self.gate!=Gate::Open,"veto":r.veto,
            "reset":o.reset().0,"attempt":o.attempt().0,"generation":o.generation().0,
            "ready":o.ready(),"credit":o.healthy_frames(),"required":o.required_frames(),"gain":r.span.gain,
            "context":o.context(),"main":o.main(),"power":powers,"members":members,
            "complete":self.engine.incident.complete(),"clean":self.clean,"pcm":self.sink.facts(),
            "signal":r.signal,"backlog":self.backlog,"updates":r.normal_frames,
            "uncertain_updates_ns":r.uncertain_ns()})
    }
}

fn number(a: &Value, key: &str) -> Res<u64> {
    a[key]
        .as_u64()
        .ok_or_else(|| format!("missing {key}").into())
}
fn stimulus(a: &Value) -> Res<Frames> {
    let mut frames = [[0; 4]; N];
    match a["input"].as_str().unwrap_or("quiet") {
        "quiet" => {}
        "music" => frames.fill([1 << 25, -(1 << 24), 1 << 23, -(1 << 22)]),
        "marker" => frames[37][2] = 1 << 24,
        "peak" => frames[37][0] = i32::MIN,
        "pair" => frames[37] = [i32::MAX, i32::MIN, 0, 0],
        "pulse" => frames[..17].fill([1 << 29, -(1 << 29), 0, 0]),
        "twice" => {
            frames[37][0] = i32::MAX;
            frames[55][0] = i32::MIN;
        }
        "old" => {
            let samples: Vec<[i32; 4]> = serde_json::from_str(&std::env::var("D_INPUT")?)?;
            frames = samples.try_into().map_err(|_| "invalid historic block")?;
        }
        "hot" => frames.fill([1 << 30, -(1 << 30), 0, 0]),
        "accelerated" => frames[..80].fill([1 << 30, 0, 0, 0]),
        "single" => frames[0][0] = 1 << 30,
        "marginal" => frames.fill([
            (0.1 * 10.0_f64.powf(0.01 / 20.) * 2147483648.).ceil() as i32,
            0,
            0,
            0,
        ]),
        _ => return Err("unknown input".into()),
    }
    Ok(frames)
}

impl Worker {
    fn control(&mut self, op: &str, now: u64, a: &Value) -> Res<bool> {
        let obs = self.engine.observation();
        let bound = a["owner"] == "W"
            && a["nonce"] == self.history.record.scope.nonce
            && a["pipeline"] == self.history.record.scope.pipeline
            && a["reset"] == obs.reset().0
            && a["attempt"] == obs.attempt().0
            && a["generation"] == obs.generation().0
            && a["floor"].as_u64().is_some_and(|x| x <= obs.end())
            && a["until"].as_u64().is_some_and(|x| x > now);
        if !bound || self.pipeline.is_none() {
            self.hold();
            return Ok(false);
        }
        let until = number(a, "until")?;
        match op {
            "hold" => {
                self.hold();
                self.reserve(now, 0)?;
                self.lease = until;
                self.engine.interrupt();
                self.publish(now, false)?;
            }
            "observe"
                if self.gate == Gate::Held
                    && now < self.lease
                    && clear()
                    && !self.history.record.veto
                    && self.engine.fault().is_none() =>
            {
                self.reserve(now, 0)?;
                self.engine.begin(Context::PreRelease);
                self.gate = Gate::Observing;
                self.publish(now, false)?;
            }
            "open"
                if self.gate == Gate::Observing
                    && self.custodian
                    && now < self.lease
                    && clear()
                    && obs.ready()
                    && obs.context() == Context::PreRelease
                    && obs.main() == Main::Observable =>
            {
                self.gate = Gate::Pending {
                    until: until.min(now.saturating_add(10_000_000)),
                    attempt: obs.attempt().0,
                    generation: obs.generation().0,
                };
            }
            "reset" if self.gate == Gate::Held && now < self.lease && a["inhibited"] == true => {
                let Some(ack) = self.saved_incident.take() else {
                    return Ok(false);
                };
                self.reserve(now, 0)?;
                let applied = self.engine.reset(&ack);
                if !self.history.append(history::Change::Reset {
                    pipeline: self.history.record.scope.pipeline,
                    ticket: self.history.record.span.ticket,
                    at: now,
                    requested_floor: number(a, "floor")?,
                    applied_floor: obs.end(),
                    before: obs.reset().0,
                    after: self.engine.observation().reset().0,
                    applied,
                }) {
                    return Err("reset journal full".into());
                }
                self.publish(now, false)?;
                return Ok(applied);
            }
            _ => {
                self.hold();
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn offer(&mut self, now: u64, a: &Value) -> bool {
        if inject("lost-suffix") {
            self.history.damage()
        }
        let mut span = self.history.record.span;
        if inject("stale") {
            span.ticket = span.ticket.saturating_sub(1)
        }
        if inject("gain") {
            span.gain[1] ^= 1
        }
        let from = a["from"]
            .as_u64()
            .unwrap_or(span.start + self.sink.cursor as u64);
        if self.covered(now)
            && self
                .sink
                .offer(span, from, now, a["count"].as_u64().map(|n| n as usize))
        {
            return true;
        }
        self.fail(now);
        false
    }

    fn apply(&mut self, now: u64, a: &Value) -> Res<(bool, Value)> {
        let op = a["op"].as_str().ok_or("missing operation")?;
        let mut extra = json!({});
        let applied = match op {
            "hold" | "observe" | "open" | "reset" => self.control(op, now, a)?,
            "warm" if self.assessment.words[5] == 0 => {
                self.reserve(now, 0)?;
                for (d, h) in self
                    .engine
                    .plan
                    .destinations
                    .iter()
                    .zip(&mut self.engine.history)
                {
                    if d.policy.short_limit.is_some() {
                        h.policy.power.short = 0.00999;
                        h.policy.power.long = 0.002;
                    }
                }
                self.publish(now, false)?;
                true
            }
            "save" => {
                self.saved_incident = self.engine.incident().cloned();
                self.saved_incident.is_some()
            }
            "block" | "preview" if op == "block" || self.gate == Gate::Held => {
                let frames = stimulus(a)?;
                let proof = if op == "preview" {
                    Some([number(a, "start")?, number(a, "end")?])
                } else {
                    None
                };
                self.reserve(now, N as u64)?;
                if let Some(p) = &self.pipeline {
                    if let Some(m) = a["mute"].as_bool() {
                        p.params.set_mute(0, m)
                    }
                    if let Some(v) = a["volume"].as_f64() {
                        p.params.set_target_volume(0, v as f32)
                    }
                }
                if proof.is_some_and(|[_, end]| end > now) {
                    return Err("future evidence".into());
                }
                self.process(now, &frames, proof)?
            }
            "quiet" => {
                let count = number(a, "blocks")?;
                if count > 400 {
                    return Err("too many blocks".into());
                }
                for _ in 0..count {
                    self.reserve(now, N as u64)?;
                    self.process(now, &[[0; 4]; N], None)?;
                }
                true
            }
            "offer" => self.offer(now, a),
            "consumed"
                if !self.sink.pending() && self.gate == Gate::Open && self.sink.cursor == N =>
            {
                self.reserve(now, 0)?;
                self.backlog = 0;
                self.history.record.normal_frames = 0;
                self.publish(now, false)?;
                true
            }
            "cool" if self.gate == Gate::Held => {
                self.reserve(now, 0)?;
                let start = number(a, "start")?;
                let end = number(a, "end")?;
                let proof = Self::proof(&mut self.engine, start, end);
                let result = end <= now && self.engine.cool(proof).is_ok();
                self.publish(now, false)?;
                result
            }
            "backlog" if self.gate == Gate::Held => {
                self.pipeline
                    .as_mut()
                    .ok_or("retired")?
                    .backlog(&stimulus(a)?)?;
                true
            }
            "dispose"
                if self.gate == Gate::Held
                    && self.pipeline.is_some()
                    && self.history.record.scope.write_id.is_some()
                    && a["write_id"] == json!(self.history.record.scope.write_id)
                    && a["inhibited"] == true
                    && a["teardown"] == true
                    && ["reap", "exclude", "quiescent", "last_effect"]
                        .iter()
                        .all(|&k| a[k].as_u64().is_some_and(|x| x < now)) =>
            {
                self.reserve(now, 0)?;
                self.engine.interrupt();
                let (partial, discarded) = self.pipeline.take().unwrap().dispose()?;
                self.sink = pcm::Sink::new();
                self.saved_incident = None;
                self.lease = 0;
                self.history.record.disposed = true;
                self.publish(now, false)?;
                extra = json!({"partial":partial,"discarded":discarded});
                true
            }
            _ => false,
        };
        let mut facts = self.details();
        facts["result"] = extra;
        Ok((applied, facts))
    }
}

pub(super) fn command(
    socket: &Socket,
    seq: u64,
    now: u64,
    w: &mut Worker,
    a: &Value,
    files: Vec<File>,
) -> Res<()> {
    if a["op"] == "recovery" {
        return supervised::dispatch(socket, seq, now, w, a, files);
    }
    if supervised::active() && !matches!(a["op"].as_str(), Some("retain" | "custody")) {
        return socket.reply(seq, "denied", json!({"reason":"supervised recovery"}), &[]);
    }
    INJECT.set(a["inject"].as_str().unwrap_or("").into());
    SUPPRESS.set(a["suppress"] == true);
    if a["op"] == "retain" && files.is_empty() {
        let clear = trip(|t| t.page.file().try_clone())?;
        let mut pages = w.history.files();
        pages.extend([w.assessment.file(), &clear]);
        return socket.reply(seq, "ok", w.details(), &pages);
    }
    let (applied, facts) = if a["op"] == "custody" && !w.custodian {
        // Require the independent holder to return the same objects once.
        // The lifetime of its copies remains a launcher assumption.
        w.custodian = w.history.registered(&files);
        (w.custodian, w.details())
    } else if a["op"] == "construct" || a["op"] == "thermal" {
        let mut previous = w.history.record.scope.clone();
        let same = a["nonce"] == previous.nonce;
        previous.nonce = a["nonce"].as_str().ok_or("previous nonce")?.into();
        let old = history::restore(&files, &previous, number(a, "ticket")?);
        if let Ok(old) = old
            && a["inhibited"] == true
            && let Some(off) = verified_off(&old, now, a)
            && a["write_id"] == json!(previous.write_id)
            && previous.write_id.is_some()
            && previous.pipeline == 2
            && !old.signal
            && (old.disposed || (!same && a["destruction"] == true))
            && old.through == number(a, "through")?
            && ((same && w.pipeline.is_none() && w.assessment.words[11] == old.span.ticket)
                || (!same && w.assessment.words[5] == 0 && a["excluded"] == true))
        {
            if a["op"] == "thermal" {
                return socket.reply(
                    seq,
                    "ok",
                    json!({"through":old.through,"ticket":old.span.ticket}),
                    &[],
                );
            }
            if a["approved"] != true
                || a["transaction"] != 7
                || a["destination"] != 15
                || a["external_disposed"] != true
            {
                return socket.reply(seq, "denied", w.details(), &[]);
            }
            if let Some(p) = w.pipeline.take() {
                p.dispose()?;
            }
            let mut next = w.history.record.scope.clone();
            next.pipeline += 1;
            *w = Worker::new(next, Some((old, off)), now)?;
            (true, w.details())
        } else {
            (false, w.details())
        }
    } else if files.is_empty() {
        w.apply(now, a)?
    } else {
        return Err("unexpected fds".into());
    };
    INJECT.set(String::new());
    SUPPRESS.set(false);
    socket.reply(seq, if applied { "ok" } else { "denied" }, facts, &[])
}

// The two limits cover different sets. The last publication can include a
// complete normal update for a candidate that was never authorized.
fn verified_off(old: &history::Record, now: u64, a: &Value) -> Option<[u64; 2]> {
    if a["ordered"] != true || a["numerical"] != true || a["unresolved"] != false {
        return None;
    }
    thermal_interval(old, now, a)
}

fn thermal_interval(old: &history::Record, now: u64, a: &Value) -> Option<[u64; 2]> {
    let off = &a["off"];
    let rate = old.scope.rate as u64;
    let start = off["verified_from_ns"].as_u64()?;
    let end = off["verified_through_ns"].as_u64()?;
    let updates = old
        .uncertain_ns()?
        .checked_add(a["uncertainty_ns"].as_u64()?)?;
    (off["write_id"] == a["write_id"]
        && off["pipeline"] == old.scope.pipeline
        && off["history_seq"] == old.span.ticket
        && off["through"] == old.through
        && off["continuous"] == true
        && off["last_drive_hi_ns"].as_u64()? <= start
        && end <= now
        && end.checked_sub(start)? >= 50_000_000
        && old.span.begin <= start
        && old.backlog <= 41 * rate / 1000
        && old.normal_frames >= old.backlog
        && updates <= 50_000_000
        && a["transaction_old"] == 6
        && a["destination_old"] == 14)
        .then_some([start, end])
}
