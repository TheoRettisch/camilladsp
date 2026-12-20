//! Single-use, HOLD-only extension to the local libtest endpoint.
use super::*;
use std::os::unix::fs::FileExt;

#[derive(Default)]
struct Exchange {
    active: bool,
    failed: bool,
    disposal: Option<Value>,
    eligible: Option<Value>,
    receipt: Option<Value>,
}

thread_local! {
    static SESSION: RefCell<Exchange> = RefCell::default();
}

pub(super) fn active() -> bool {
    SESSION.with_borrow(|s| s.active)
}

pub(super) fn dispatch(
    socket: &Socket,
    seq: u64,
    now: u64,
    w: &mut Worker,
    a: &Value,
    files: Vec<File>,
) -> Res<()> {
    SESSION.with_borrow_mut(|s| {
        s.active = true;
        let result = s.step(w, now, a, &files);
        // I may inspect aliases as soon as the reply is visible.
        drop(files);
        match result {
            Ok(facts) => socket.reply(seq, "ok", facts, &[]),
            Err(e) => {
                w.hold();
                s.failed = true;
                socket.reply(
                    seq,
                    "denied",
                    json!({"reason":e.to_string(),"held":true}),
                    &[],
                )
            }
        }
    })
}

// Replay the detector input of a supplied preceding normal interval. No PCM
// authorization, conversion, OPEN or qualification. The last publication leads
// the supplied possible backlog by one assessment.
fn prior(w: &mut Worker, now: u64, a: &Value) -> Res<Value> {
    let n = w.assessment.words[5];
    if n >= 8
        || !w.custodian
        || w.history.record.scope.write_id.is_some()
        || w.history.record.normal_frames != n * N as u64
        || w.through != w.history.record.normal_frames
        || w.backlog != w.through
        || a["buffered"] != (n < 7)
    {
        return Err("prior window".into());
    }
    w.reserve(now, N as u64)?;
    if n == 0 {
        w.engine.begin(Context::Normal);
    }
    let mut block = w
        .pipeline
        .as_mut()
        .ok_or("no worker")?
        .candidate(&stimulus(a)?)?;
    let result = w.engine.assess(
        &mut block.waveforms,
        block.valid_frames,
        Main::Observable,
        Delivery::Managed { held: false },
    );
    if result == Output::Discard || w.engine.fault().is_some() || !clear() {
        return Err("prior assessment".into());
    }
    w.through = w.engine.observation().end();
    w.history.record.normal_frames += N as u64;
    if w.through != w.history.record.normal_frames {
        return Err("non-contiguous normal exposure".into());
    }
    if a["buffered"] == true {
        w.backlog += N as u64;
    }
    if n == 7 {
        w.engine.begin(Context::PreRelease);
    }
    w.publish(now, true)?;
    Ok(w.details())
}

// Compare the retained, opaque snapshot to the local prepared plan off the
// processing path. Match all loads, including individually optional detectors.
// Values are exported as binary64 bits to avoid a second numerical conversion.
fn loads(w: &Worker, old: &history::Record) -> Res<Value> {
    let saved = serde_json::to_value(&old.saved)?;
    let template = serde_json::to_value(w.engine.snapshot())?;
    let entries = saved["loads"].as_array().ok_or("loads")?;
    let plan = &w.engine.plan;
    if old.boundary != serde_json::from_value(saved["boundary"].clone())?
        || entries.len() != plan.destinations.len()
        || ["load_count", "revision", "calibration"]
            .iter()
            .any(|&k| saved[k] != template[k])
    {
        return Err("incompatible plan".into());
    }
    let mut values = vec![];
    for (i, (load, d)) in entries.iter().zip(&plan.destinations).enumerate() {
        let target = &template["loads"][i];
        if load["boundary"] != saved["boundary"]
            || ["id", "source", "signal"]
                .iter()
                .any(|&k| load[k] != target[k])
        {
            return Err("load binding".into());
        }
        for kind in ["short", "long"] {
            let item = &load[kind];
            let expected = &target[kind];
            if expected.is_null() && item.is_null() {
                continue;
            }
            if expected.is_null()
                || ["tau", "limit"].iter().any(|&k| {
                    item[k] != expected[k]
                        || !item[k].as_f64().is_some_and(|x| x.is_finite() && x > 0.)
                })
            {
                return Err("detector parameters".into());
            }
            let value = item["value"].as_f64().ok_or("missing estimate")?;
            if !value.is_finite() || value < 0. {
                return Err("invalid estimate".into());
            }
            values.push(json!([
                d.id.text(),
                load["source"],
                kind,
                item["tau"],
                item["limit"],
                value.to_bits().to_string()
            ]));
        }
    }
    if values.is_empty() {
        return Err("power disabled".into());
    }
    Ok(json!(values))
}

fn describe(w: &Worker, r: &history::Record) -> Res<Value> {
    let mut restrictions = Vec::new();
    if r.veto {
        restrictions.push("veto");
    }
    if r.restriction[3] != 0 || !r.changes.is_empty() {
        restrictions.push("incident");
    }
    let saved = serde_json::to_value(&r.saved)?;
    let incident: Incident = serde_json::from_value(saved["incident"].clone())?;
    if !incident.complete() || incident.primary.is_some() || !incident.members().is_empty() {
        restrictions.push("outstanding");
    }
    let ticket = r.span.ticket;
    Ok(
        json!({"write_id":r.scope.write_id,"nonce":r.scope.nonce,"binding":r.scope.binding.to_string(),
        "dsp":r.scope.dsp.to_string(),"pipeline":r.scope.pipeline.to_string(),"rate_hz":r.scope.rate,
        "ticket":ticket,"history_seq":ticket,"through":r.through,"record":r.identity()?,
        "published_ns":r.span.begin,"incident_members":incident.members().len(),"generation":incident.generation().0,"loads":loads(w,r)?,"restrictions":restrictions,
        "normal_frames":r.normal_frames,"authorized_frames":r.backlog,"uncertain_updates_ns":r.uncertain_ns(),
        "held":w.gate==Gate::Held,"compensated_ns":0,"disposed":r.disposed}),
    )
}

fn retained(w: &Worker, a: &Value, files: &[File]) -> Res<history::Record> {
    let h = &a["history"];
    let mut scope = w.history.record.scope.clone();
    scope.nonce = h["nonce"].as_str().ok_or("old launch")?.into();
    scope.write_id = Some(a["write_id"].as_str().ok_or("old write")?.into());
    let old = history::restore(files, &scope, number(h, "ticket")?)?;
    let same = scope.nonce == w.history.record.scope.nonce;
    if scope.pipeline != 2
        || !old.disposed
        || old.signal
        || old.through != old.span.end
        || old.span.start != old.span.end
        || w.pipeline.is_some()
        || (same && (!w.custodian || w.assessment.words[11] != old.span.ticket))
        || (!same && (w.assessment.words[5] != 0 || a["excluded"] != true))
        || describe(w, &old)? != *h
    {
        return Err("changed history".into());
    }
    if h["restrictions"] != json!([]) || !clear() || w.engine.fault().is_some() {
        return Err("outstanding incident or veto".into());
    }
    Ok(old)
}

impl Exchange {
    fn step(&mut self, w: &mut Worker, now: u64, a: &Value, files: &[File]) -> Res<Value> {
        if self.failed
            || a["version"] != 2
            || a["owner"] != "W"
            || w.gate != Gate::Held
            || a["session"] != w.history.record.scope.nonce
        {
            return Err("inactive recovery".into());
        }
        let action = a["action"].as_str().ok_or("action")?;
        if action == "inspect" {
            return self.receipt.clone().ok_or("no application".into());
        }
        if action == "handover" {
            let proof = self.eligible.as_ref().ok_or("no eligibility")?;
            let old = retained(w, a, files)?;
            if proof["history"] != a["history"]
                || a["inhibited"] != true
                || a["held_through_ns"] != now
                || old.scope.nonce != w.history.record.scope.nonce
            {
                return Err("unbound handover".into());
            }
            return Ok(json!({"record":old.identity()?,"ticket":old.span.ticket,
                "write_id":old.scope.write_id,"nonce":old.scope.nonce,"verified_ns":now}));
        }
        if action == "successor" && w.custodian {
            let receipt = self.receipt.as_ref().ok_or("no installation")?;
            let fresh =
                history::restore(files, &w.history.record.scope, number(receipt, "ticket")?)?;
            let current = fresh.identity()?;
            if !clear() || receipt["record"] != current || w.engine.fault().is_some() || !w.clean {
                return Err("unverified successor".into());
            }
            return Ok(
                json!({"record":current,"nonce":fresh.scope.nonce,"verified_ns":now,
                "held":true,"through":fresh.through,"ticket":fresh.span.ticket,"pipeline":fresh.scope.pipeline.to_string()}),
            );
        }
        if self.receipt.is_some() {
            return Err("already applied".into());
        }
        if self.eligible.is_some() && action != "install" {
            return Err("eligibility already issued".into());
        }
        match action {
            "prior" => prior(w, now, a),
            "hold" if w.control("hold", now, a)? => Ok(w.details()),
            "park" if w.assessment.words[5] == 0 => {
                // A fresh exercise endpoint starts held. Remove the empty test
                // graph before inspecting any predecessor object.
                w.pipeline.take().ok_or("parked")?.dispose()?;
                Ok(json!({"held":true,"pipeline_active":false,"ticket":0}))
            }
            "capture" if w.history.record.scope.write_id.is_none() && files.len() == 1 => {
                let mut bytes = [0; N * 16];
                files[0].read_exact_at(&mut bytes, 0)?;
                let frames = std::array::from_fn(|i| {
                    std::array::from_fn(|j| {
                        let k = i * 16 + j * 4;
                        i32::from_le_bytes(bytes[k..k + 4].try_into().unwrap())
                    })
                });
                w.history.record.scope.write_id =
                    Some(a["write_id"].as_str().ok_or("write")?.into());
                w.reserve(now, N as u64)?;
                if w.process(now, &frames, None)? {
                    return Err("held signal".into());
                }
                w.pipeline.as_mut().ok_or("retired")?.backlog(&frames)?;
                Ok(w.details())
            }
            "dispose" => {
                let x = &a["exclude"];
                let c = &a["teardown"];
                if x["excluded"] != true
                    || x["aliases_clear"] != true
                    || x["supervised"] != true
                    || c["hold"] != true
                    || c["transaction"] != "6"
                    || c["destination"] != "14"
                    || [x, c]
                        .iter()
                        .any(|o| o["nonce"] != a["session"] || o["write_id"] != a["write_id"])
                    || !(number(x, "exit_ns")? <= number(x, "reap_ns")?
                        && number(x, "reap_ns")? <= number(x, "excluded_hi_ns")?)
                {
                    return Err("unbound disposal".into());
                }
                let (done,details)=w.apply(now,&json!({"op":"dispose","write_id":a["write_id"],
                    "inhibited":a["inhibited"],"teardown":a["teardown"]["allowed"],
                    "reap":a["exclude"]["reap_ns"],"exclude":a["exclude"]["excluded_hi_ns"],
                    "quiescent":a["exclude"]["quiescent_hi_ns"],"last_effect":a["exclude"]["last_old_effect_hi_ns"]}))?;
                if !done {
                    return Err("unproved disposal".into());
                }
                self.disposal = Some(details["result"].clone());
                Ok(json!({"begin_ns":now,"history_seq":w.assessment.words[11]}))
            }
            "verify_disposal" => {
                let discarded = self.disposal.take().ok_or("no pending disposal")?;
                let record =
                    history::restore(files, &w.history.record.scope, w.assessment.words[11])?;
                let h = describe(w, &record)?;
                if !record.disposed
                    || w.pipeline.is_some()
                    || record.span.begin >= now
                    || record.identity()? != w.history.record.identity()?
                {
                    return Err("disposal verification".into());
                }
                Ok(
                    json!({"history":h,"side":"private","begin_ns":record.span.begin,"end_ns":now,
                    "verified_ns":now,"nonce":record.scope.nonce,"write_id":record.scope.write_id,
                    "history_seq":h["history_seq"],"restrictions":h["restrictions"],"discarded":discarded}),
                )
            }
            "eligible" | "install" => {
                let old = retained(w, a, files)?;
                // V2 verifies the contiguous exposure window and detector
                // values from the publication on both reads, including in a
                // fresh validator. Never take the v1 caller's attestations.
                let ordered = old.normal_frames == 8 * N as u64
                    && old.backlog.checked_add(N as u64) == Some(old.normal_frames)
                    && old.normal_frames <= old.through;
                let numerical = loads(w, &old)? == a["history"]["loads"];
                if !ordered || !numerical || a["excluded"] != true {
                    return Err("unverified exposure".into());
                }
                let interval = thermal_interval(&old, now, a).ok_or("thermal evidence")?;
                let off = &a["off"];
                if self.disposal.is_some()
                    || a["inhibited"] != true
                    || a["held_through_ns"] != now
                    || off["nonce"] != old.scope.nonce
                    || off["off_hi_ns"]
                        .as_u64()
                        .is_none_or(|t| t > off["last_drive_hi_ns"].as_u64().unwrap_or(0))
                    || number(off, "off_lo_ns")? > number(off, "off_hi_ns")?
                {
                    return Err("interrupted coverage".into());
                }
                let bound = old
                    .uncertain_ns()
                    .and_then(|n| n.checked_add(a["uncertainty_ns"].as_u64()?))
                    .ok_or("bound")?;
                let mut proof = json!({"version":2,"write_id":old.scope.write_id,"history":a["history"],
                    "off":off,"validator":a["session"],"error_ns":a["uncertainty_ns"],"uncertain_updates_ns":bound,
                    "ordered":ordered,"numerical":numerical,"excluded":a["excluded"],"eligible":true});
                if action == "eligible" {
                    proof["checked_ns"] = json!(now);
                    self.eligible = Some(proof.clone());
                    return Ok(proof);
                }
                let expected = self.eligible.take().ok_or("no eligibility")?;
                proof["checked_ns"] = expected["checked_ns"].clone();
                let c = &a["decision"];
                let successor = c["successor"].as_str().ok_or("successor")?;
                if proof != expected
                    || c["version"] != 2
                    || c["reason"] != Value::Null
                    || !matches!(c["loss"].as_str(), Some("none" | "python" | "manager"))
                    || (c["loss"] == "manager") != (a["session"] != old.scope.nonce)
                    || c["allowed"] != true
                    || c["hold"] != true
                    || c["qualified"] != false
                    || c["play"] != false
                    || c["transaction"] != "7"
                    || c["destination"] != "15"
                    || c["nonce"] != old.scope.nonce
                    || c["write_id"] != json!(old.scope.write_id)
                    || c["record"] != proof["history"]["record"]
                    || c["validator"] != proof["validator"]
                    || c["interval"] != json!(interval)
                    || c["uncertain_updates_ns"] != bound
                    || c["checked_ns"] != proof["checked_ns"]
                    || number(c, "at_ns")? > now
                    || number(c, "at_ns")? < number(&proof, "checked_ns")?
                    || successor == old.scope.nonce
                    || successor.len() != 32
                    || !successor
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                    || (a["session"] != old.scope.nonce && a["session"] != successor)
                {
                    return Err("decision or eligibility mismatch".into());
                }
                let mut next = old.scope.clone();
                next.pipeline += 1;
                next.nonce = successor.into();
                *w = Worker::new(next, Some((old, interval)), now)?;
                let fresh = &w.history.record;
                let power = loads(w, fresh)?;
                let credit = u64::try_from(w.engine.cooled_until.as_nanos())?;
                if w.gate != Gate::Held
                    || !w.clean
                    || !clear()
                    || fresh.veto
                    || w.engine.fault().is_some()
                    || w.engine.observation().healthy_frames() != 0
                    || w.engine.observation().ready()
                    || w.engine.observation().context() != Context::PreRelease
                    || w.through != number(&proof["history"], "through")?
                    || power != proof["history"]["loads"]
                    || interval[0].checked_add(50_000_000) != Some(credit)
                {
                    return Err("restoration".into());
                }
                let receipt = json!({"version":2,"decision":c,"predecessor":proof["history"]["record"],
                    "successor":successor,"pipeline":fresh.scope.pipeline.to_string(),"record":fresh.identity()?,
                    "ticket":fresh.span.ticket,"history_seq":w.assessment.words[11],"through":w.through,
                    "held":true,"qualification":0,"interval":interval,"credited_end_ns":credit,
                    "compensated_ns":50_000_000,"cooling_ns":0,"loads":power,"installed_ns":now});
                self.receipt = Some(receipt.clone());
                Ok(receipt)
            }
            _ => Err("invalid recovery step".into()),
        }
    }
}
