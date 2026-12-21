//! Test-only caller of the stepped peer. Observation and scoring run between transactions.
use super::*;
use crate::config::{
    self,
    graph::{Graph, Prepared, Requirements},
};
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};

fn admit(rate: usize, graph: Graph) -> Res<(Prepared, Vec<String>)> {
    let required: Requirements = serde_json::from_reader(File::open("requirements.json")?)?;
    let prepared = Prepared::prepare(graph, None, &required)?;
    let config = &prepared.graph().config;
    assert_eq!(config::used_capture_channels(config), [true; 4]);
    assert!(!config.devices.multithreaded());
    assert_eq!(config.devices.worker_threads(), 0);
    assert_eq!(
        prepared.plan().geometry(),
        Geometry {
            rate,
            block: N,
            lanes: LANES
        }
    );
    assert_eq!(prepared.plan().revision(), Revision::Corrected);
    assert_eq!(prepared.plan().parameters(), &required.targets);
    let mut names = Vec::new();
    if rate == 44100 {
        for name in ["mid_hp", "mid_lp", "sub_lp", "tweeter_hp"] {
            let taps = prepared
                .impulses()
                .get(name)
                .ok_or("missing validated filter")?;
            let expected = fs::read(format!("verified/{name}.raw"))?;
            if !taps.iter().flat_map(|x| x.to_le_bytes()).eq(expected) {
                return Err(format!("wrong decoded taps for {name}").into());
            }
            names.push(name.to_string());
        }
    }
    assert_eq!(prepared.impulses().len(), names.len());
    Ok((prepared, names))
}

pub(super) fn prepare(rate: usize) -> Res<(Prepared, Vec<String>)> {
    let (prepared, names) = admit(rate, config::graph::read_graph("managed.json")?)?;
    let targets: Vec<_> = prepared
        .plan()
        .targets()
        .iter()
        .map(|t| {
            json!([
                t.policy.text(),
                t.destination.text(),
                t.lane,
                t.kind,
                t.version,
                t.frames,
                t.effective_frames
            ])
        })
        .collect();
    let installed = json!({"graph":prepared.graph(),"targets":targets,"cache":names,
        "required_frames":prepared.plan().required_frames()});
    let bytes = serde_json::to_vec(&installed)?;
    if std::path::Path::new("installed.json").exists() {
        assert_eq!(fs::read("installed.json")?, bytes);
    } else {
        fs::write("installed.json", bytes)?;
    }
    Ok((prepared, names))
}

fn reject_replacement(w: &mut Worker) -> Res<()> {
    let id = w.pipeline.as_ref().unwrap().graph_id;
    let before = (
        w.gate,
        w.engine.boundary(),
        w.engine.fault(),
        w.history.record.span,
    );
    let rate = w.history.record.scope.rate;
    let mut installed: Value = serde_json::from_reader(File::open("installed.json")?)?;
    let graph = &mut installed["graph"];
    if rate == 44100 {
        // Same length and format. The ordinary validator accepts both files.
        let mut swapped = graph.clone();
        swapped["filters"]["tweeter_hp"]["parameters"]["filename"] =
            graph["filters"]["mid_lp"]["parameters"]["filename"].clone();
        let err = admit(rate, serde_json::from_value(swapped)?)
            .err()
            .ok_or("swapped taps accepted")?;
        assert_eq!(err.to_string(), "wrong decoded taps for tweeter_hp");
    }
    graph["protection"]["parameters"]["policies"]
        .as_object_mut()
        .unwrap()
        .remove("hf_peak");
    let err = admit(rate, serde_json::from_value(graph.take())?)
        .err()
        .ok_or("weaker edit accepted")?;
    assert!(err.to_string().contains("coverage"), "{err}");
    assert_eq!(id, w.pipeline.as_ref().unwrap().graph_id);
    assert_eq!(
        before,
        (
            w.gate,
            w.engine.boundary(),
            w.engine.fault(),
            w.history.record.span
        )
    );
    assert!(w.history.covered());
    Ok(())
}

fn watchdog(w: &mut Worker, op: &str, now: u64, stale: bool) -> Res<()> {
    let o = w.engine.observation();
    let scope = &w.history.record.scope;
    let request = json!({"owner":"W", "nonce":scope.nonce,
        "pipeline":scope.pipeline + u64::from(stale), "attempt":o.attempt().0,
        "generation":o.generation().0, "floor":o.end(), "reset":o.reset().0,
        "until":now + if op == "hold" { 20_000_000_000u64 } else { 10_000_000 }});
    assert_eq!(w.control(op, now, &request)?, !stale, "{op} at {}", o.end());
    Ok(())
}

fn input(reader: &mut File) -> Res<Frames> {
    let mut bytes = [0; N * 16];
    reader.read_exact(&mut bytes)?;
    Ok(std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let start = 16 * i + 4 * j;
            i32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        })
    }))
}

// The ordinary computation has no access to the peer. Read its results only after
// the decision and the memory offer. Inspect in frame order for a first mismatch.
fn compare(w: &Worker, ordinary: &mut File, start: usize, signal: bool) -> Res<()> {
    let mut bytes = [0; LANES * N * 8];
    ordinary.read_exact(&mut bytes)?;
    for frame in 0..N {
        for lane in 0..LANES {
            let i = lane * N + frame;
            let expected = u64::from_le_bytes(bytes[8 * i..8 * i + 8].try_into()?);
            let actual = w.audit[i];
            if expected != actual || !f64::from_bits(actual).is_finite() {
                panic!(
                    "v5 candidate lane {lane} frame {} expected {expected:x} got {actual:x}",
                    start + frame
                );
            }
            if lane >= 5 {
                assert_eq!(
                    f64::from_bits(actual),
                    0.,
                    "silent lane {lane} frame {}",
                    start + frame
                );
            }
            let forwarded = if signal { expected } else { 0 };
            assert_eq!(
                forwarded,
                w.sink.bound_samples()[i],
                "guard lane {lane} frame {}",
                start + frame
            );
        }
    }
    Ok(())
}

fn check_fault(w: &Worker, site: &str, start: u64) {
    let (reason, lane, offset, decision) = match site {
        "peak" => (Reason::Peak, Some(0), 37, Output::Silence),
        "missing" => (Reason::Peak, Some(0), 37, Output::Discard),
        "ragged" | "short" => (Reason::Coverage, None, 0, Output::Discard),
        "nonfinite" => (Reason::Nonfinite, Some(23), 2, Output::Silence),
        "numeric" => (Reason::Numeric, Some(23), N as u64, Output::Silence),
        _ => unreachable!(),
    };
    assert_eq!(w.result, Some(decision));
    let fault = w.engine.fault().unwrap();
    assert_eq!(
        (fault.reason, fault.lane, fault.frame),
        (reason, lane, start + offset)
    );
    if reason == Reason::Peak {
        assert_eq!(fault.destination.text(), Some("tw_l"));
        assert_eq!(fault.policy.text(), Some("hf_peak"));
    }
    let incident = w.engine.incident().unwrap();
    assert_eq!(incident.complete(), site == "peak");
    if site == "missing" {
        assert!(
            incident
                .members()
                .iter()
                .any(|m| m.first.reason == Reason::Coverage)
        );
    }
    if !incident.complete() {
        assert!(!w.engine.reset_eligible());
    }
    assert_eq!(
        w.history.record.restriction[3],
        if site == "peak" { 1 } else { 2 }
    );
}

fn exercise_case(rate: usize, binding: u64, run: u64, case: &str) -> Res<()> {
    let scope = Scope {
        nonce: format!("{binding:016x}{run:016x}"),
        binding,
        dsp: run,
        rate,
        pipeline: run,
        write_id: None,
        power: false,
    };
    let mut w = Worker::new(scope.clone(), None, 0)?;
    let graph_id = format!("{:?}", w.pipeline.as_ref().unwrap().graph_id);
    assert_eq!(w.gate, Gate::Held);
    let mut files: Vec<_> = w
        .history
        .files()
        .iter()
        .map(|f| f.try_clone())
        .collect::<Result<_, _>>()?;
    w.custodian = w.history.registered(&files);
    assert!(w.custodian);
    files.push(w.assessment.file().try_clone()?);
    files.push(trip(|t| t.page.file().try_clone())?);

    let controls: Vec<([f32; 5], bool, String)> =
        serde_json::from_reader(File::open("controls.json")?)?;
    let mut source = File::open("input.s32")?;
    let mut ordinary = File::open("ordinary.f64")?;
    let mut gains = BufReader::new(File::open("ordinary.gains")?).lines();
    let healthy = case == "healthy";
    let mut trace = BufWriter::new(File::create(format!("{case}.jsonl"))?);
    let mut pcm = if healthy {
        Some(BufWriter::new(File::create("output.s24")?))
    } else {
        None
    };
    let opening = (2 * rate).div_ceil(N) + 2;
    let cut = if matches!(case, "decisive" | "stale-open") {
        opening
    } else {
        opening + 2
    };
    let mut last_end = None;
    for (index, (levels, mute, op)) in controls.into_iter().enumerate() {
        let start = index * N;
        let now = start as u64 * 1_000_000_000 / rate as u64;
        let frames = input(&mut source)?;
        let params = &w.pipeline.as_ref().unwrap().params;
        for (fader, db) in levels.into_iter().enumerate() {
            params.set_target_volume(fader, db);
        }
        params.set_mute(0, mute);
        if !op.is_empty() {
            watchdog(&mut w, &op, now, case == "stale-open" && index == cut)?;
        }
        if healthy && index == opening + 4 {
            reject_replacement(&mut w)?;
        }
        let site = if !healthy && index == cut {
            if case == "decisive" { "peak" } else { case }
        } else {
            ""
        };
        INJECT.set(site.into());
        let before = w.sink.conversions;
        w.reserve(now, N as u64)?;
        let signal = w.process(now, &frames, None)?;
        assert!(w.assessment.intact() && w.history.covered());
        let r = &w.history.record;
        let s = r.span;
        assert_eq!(w.assessment.words[11], s.ticket);
        assert_eq!(r.boundary, w.engine.boundary());
        assert_eq!(r.signal, signal || site == "corrupt");
        // A discarded assessment leaves the detector cursor at its start.
        // The next input still advances. It cannot be credited or offered.
        let after_discard = index == cut + 1 && matches!(case, "missing" | "ragged" | "short");
        let cursor = if after_discard { start - N } else { start };
        assert_eq!((s.start, s.end), (cursor as u64, (cursor + N) as u64));
        let decision = r.decision.unwrap();
        if !healthy && index == cut {
            if case == "corrupt" {
                assert_eq!(w.result, Some(Output::Candidate));
                assert!(!signal && !clear());
                assert_eq!(w.sink.conversions, before + 1);
                assert_eq!(w.sink.authorized_end, last_end);
            } else if case == "stale" {
                assert!(signal && w.sink.pending());
                assert!(!w.offer(now, &json!({"count":N})));
                assert_eq!(w.sink.cursor, 0);
            } else if case == "stale-open" {
                assert!(!signal && clear());
                assert_eq!(w.result, Some(Output::Silence));
            } else {
                check_fault(&w, site, s.start);
                assert!(!signal && !clear());
                assert_eq!(w.sink.conversions, before);
                assert_eq!(w.sink.authorized_end, last_end);
                if last_end.is_some() {
                    assert_eq!(last_end, Some(s.start));
                    assert_eq!(w.backlog, N as u64);
                }
                if case == "missing" {
                    reject_replacement(&mut w)?;
                }
            }
            INJECT.set(String::new());
            assert_eq!(w.gate, Gate::Held);
            assert!(!w.sink.pending());
            let direct = trip(|t| t.page.words[8]);
            if matches!(case, "stale" | "corrupt") {
                assert_eq!(direct, 2);
                assert!(history::restore(&files, &scope, s.ticket).is_err());
            }
            writeln!(
                trace,
                "{}",
                json!({"case":case,"run":run,"id":graph_id,"at":start,"decision":format!("{:?}",w.result.unwrap()),
                "context":decision.context(),"restriction":w.history.record.restriction,"direct":direct,
                "complete":w.engine.incident.complete(), "fault":w.engine.fault().map(|f| (f.reason,f.lane,f.frame)),
                "prior_end":last_end,"backlog":w.backlog,"conversions":w.sink.conversions-before})
            )?;
            continue;
        }
        if !healthy && index > cut {
            writeln!(
                trace,
                "{}",
                json!({"input":start, "reserved":s.start, "through":w.through})
            )?;
            assert_eq!(w.gate, Gate::Held);
            assert!(!signal && !w.sink.pending());
            assert_eq!(w.result, Some(Output::Silence));
            if case != "stale-open" {
                assert!(!clear());
                assert_eq!(w.sink.conversions, before);
            }
            break;
        }
        assert_eq!(w.sink.conversions, before + 1);
        assert_eq!(w.through, s.end);
        assert!(clear() && !r.veto && w.engine.fault().is_none());
        assert_eq!(signal, w.result == Some(Output::Candidate));
        assert_eq!(signal, w.sink.pending());
        if op == "open" {
            let saved = history::restore(&files, &scope, s.ticket)?;
            assert_eq!(saved.span, s);
            assert_eq!(saved.decision, Some(decision));
            assert!(saved.signal && saved.through == s.end);
        }
        if signal {
            assert_eq!(w.sink.authorized_end, Some(s.end));
            last_end = Some(s.end);
            if index == opening + 1 {
                assert!(w.offer(now, &json!({"count":17})));
                assert_eq!(w.sink.cursor, 17);
            }
            assert!(w.offer(now, &json!({"count":N-w.sink.cursor})));
            assert_eq!(w.sink.cursor, N);
            assert!(!w.sink.pending());
        }
        if let Some(output) = &mut pcm {
            compare(&w, &mut ordinary, start, signal)?;
            let gain: [u64; 3] = serde_json::from_str(&gains.next().unwrap()?)?;
            assert_eq!(gain, s.gain, "Main gain at frame {start}");
            let params = &w.pipeline.as_ref().unwrap().params;
            let db: [f32; 5] = std::array::from_fn(|i| params.current_volume(i));
            writeln!(
                trace,
                "{}",
                json!({"start":start,"id":graph_id,"ticket":s.ticket,"context":decision.context(),
                "credit":decision.healthy_frames(),"ready":decision.ready(),"main":decision.main(),
                "gain":s.gain,"db":db,"gate":format!("{:?}",w.gate),"signal":signal,
                "history":w.through,"accepted":if signal {N} else {0}})
            )?;
            output.write_all(w.sink.observed_bytes(signal))?;
        }
        // Leave the previous accepted block outstanding across a later fault.
        if signal && (healthy || index + 1 != cut) {
            assert!(w.apply(now, &json!({"op":"consumed"}))?.0);
        }
    }
    if let Some(mut out) = pcm {
        out.flush()?;
    }
    trace.flush()?;
    assert_eq!(w.pipeline.take().unwrap().dispose()?, (0, 0));
    Ok(())
}

#[test]
#[ignore = "private retained-pair replay"]
fn retained() -> Res<()> {
    let (rate, binding): (usize, u64) = serde_json::from_reader(File::open("scope.json")?)?;
    for (i, case) in [
        "healthy",
        "decisive",
        "peak",
        "missing",
        "ragged",
        "short",
        "nonfinite",
        "numeric",
        "stale-open",
        "stale",
        "corrupt",
    ]
    .into_iter()
    .enumerate()
    {
        exercise_case(rate, binding, i as u64 + 1, case)?;
    }
    Ok(())
}
