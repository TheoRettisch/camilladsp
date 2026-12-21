// Appended to O's private workload module. The observer never supplies a decision.
use camilladsp_schema::protocol::WsCommand;
use std::io::{Seek, SeekFrom};

struct Run {
    w: Worker,
    pages: Vec<File>,
    source: File,
    frame: u64,
    rate: u64,
}

impl Run {
    fn new(id: u64) -> Res<Self> {
        let (rate, binding): (usize, u64) = serde_json::from_reader(File::open("scope.json")?)?;
        let scope = Scope {
            nonce: format!("{binding:016x}{id:016x}"),
            binding,
            dsp: id,
            rate,
            pipeline: id,
            write_id: Some("script".into()),
            power: false,
        };
        let mut w = Worker::new(scope, None, 0)?;
        let mut pages = w
            .history
            .files()
            .iter()
            .map(|f| f.try_clone())
            .collect::<Result<Vec<_>, _>>()?;
        w.custodian = w.history.registered(&pages);
        assert!(w.custodian);
        pages.push(w.assessment.file().try_clone()?);
        pages.push(trip(|t| t.page.file().try_clone())?);
        watchdog(&mut w, "hold", 0, false)?;
        Ok(Self {
            w,
            pages,
            source: File::open("input.s32")?,
            frame: 0,
            rate: rate as u64,
        })
    }

    fn now(&self) -> u64 {
        self.frame * 1_000_000_000 / self.rate
    }

    fn command(&mut self, op: &str) -> Res<()> {
        let now = self.now();
        watchdog(&mut self.w, op, now, false)
    }

    fn set(&self, command: WsCommand) {
        crate::websocket_server::exercise(
            self.w.pipeline.as_ref().unwrap().params.clone(),
            command,
        );
    }

    fn levels(&self) -> Value {
        let p = &self.w.pipeline.as_ref().unwrap().params;
        assert_eq!(p.is_mute(0), p.mutes()[0]);
        json!({"muted":p.is_mute(0),"word":observed_word(p),"targets":[p.target_volume(0),p.target_volume(1)],
               "current":[p.current_volume(0),p.current_volume(1)],"dsp":self.w.history.record.scope.dsp})
    }

    fn block(&mut self, site: &str, quiet: bool) -> Res<Value> {
        let now = self.now();
        let start = self.frame;
        let frames = if quiet {
            [[0; 4]; N]
        } else {
            input(&mut self.source)?
        };
        let w = &mut self.w;
        let conversions = w.sink.conversions;
        let prior = w.sink.authorized_end;
        let entry = format!("{:?}", w.gate);
        INJECT.set(site.into());
        w.reserve(now, N as u64)?;
        let signal = w.process(now, &frames, None)?;
        INJECT.set(String::new());
        self.frame += N as u64;
        assert!(w.assessment.intact() && w.history.covered());
        let r = &w.history.record;
        let span = r.span;
        let o = r.decision.unwrap();
        assert_eq!(w.assessment.words[11], span.ticket);
        assert_eq!(r.boundary, w.engine.boundary());
        assert_eq!((r.signal, w.sink.pending()), (signal, signal));
        let complete = w.engine.incident.complete();
        if complete {
            assert_eq!(
                (span.start, span.end, w.through),
                (start, self.frame, self.frame)
            );
        }
        let mut prefixes = Vec::new();
        if clear() {
            assert_eq!(w.sink.conversions, conversions + 1);
            for (index, &bits) in w.audit.iter().enumerate() {
                let x = f64::from_bits(bits);
                assert!(x.is_finite() && (index < 5 * N || x == 0.));
                assert_eq!(w.sink.bound_samples()[index], if signal { bits } else { 0 });
            }
            if signal {
                let restored = history::restore(&self.pages, &r.scope, span.ticket)?;
                assert_eq!(restored.span, span);
                assert_eq!(restored.decision, Some(o));
                assert!(restored.signal);
                for count in [17, N - 17] {
                    let from = start + w.sink.cursor as u64;
                    if site == "suffix" && count != 17 {
                        // A new clear after the first short return, before retry.
                        w.pipeline.as_ref().unwrap().params.set_mute(0, false);
                    }
                    let ok = w.offer(now, &json!({"from":from,"count":count}));
                    let end = start + w.sink.cursor as u64;
                    assert_eq!(end - from, if ok { count as u64 } else { 0 });
                    prefixes.push([from, self.frame, end]);
                    if !ok {
                        assert_eq!(site, "suffix");
                        break;
                    }
                }
            } else {
                assert_eq!(w.result, Some(Output::Silence));
                assert_eq!(w.sink.authorized_end, prior);
                assert!(w.sink.observed_bytes(false).iter().all(|&b| b == 0));
            }
        } else {
            assert!(!signal && w.sink.conversions == conversions);
        }
        assert!(!w.sink.pending());
        let accepted = if signal { w.sink.cursor } else { 0 };
        let first = w
            .audit
            .iter()
            .enumerate()
            .filter(|(_, bits)| f64::from_bits(**bits) != 0.)
            .map(|(i, _)| i % N)
            .min();
        let fault = w.engine.fault().map(|f| (f.reason, f.lane, f.frame));
        let mut row = json!({"input":start,"span":span,"entry":entry,"gate":format!("{:?}",w.gate),
            "decision_attempt":o.attempt().0,"decision_generation":o.generation().0,
            "main":o.main(),"credit":o.healthy_frames(),"ready":o.ready(),"context":o.context(),
            "complete":complete,"through":w.through,"fault":fault,"restriction":trip(|t| t.page.words[8]),
            "assessment":format!("{:?}",w.result.unwrap()),"first_nonzero_offset":first,
            "prior_authorized_end":prior,"authorized":signal,"offers":prefixes,"accepted":accepted,
            "converted":w.sink.conversions-conversions,"backlog":w.backlog});
        row["levels"] = self.levels();
        Ok(row)
    }

    fn held(&mut self, count: u64) -> Res<Value> {
        let mut row = Value::Null;
        for _ in 0..count {
            row = self.block("", false)?;
            assert_eq!(row["accepted"], 0);
            assert_eq!(row["restriction"], 0);
            assert_eq!(row["gate"], "Held");
        }
        Ok(row)
    }

    fn qualify(&mut self) -> Res<Value> {
        // Only a new Watchdog sequence can lift HOLD. Independently count the
        // baseline and full two-second window, including the rounded last block.
        self.command("observe")?;
        let blocks = (2 * self.rate).div_ceil(N as u64);
        for i in 0..=blocks {
            let row = self.block("", false)?;
            assert_eq!(row["gate"], "Observing");
            assert_eq!(row["accepted"], 0);
            assert_eq!(row["credit"], i * N as u64);
            assert_eq!(row["ready"], i == blocks);
        }
        self.command("open")?;
        assert!(matches!(self.w.gate, Gate::Pending { .. }));
        Ok(
            json!({"baseline":N,"credited":blocks*N as u64,"attempt":self.w.engine.observation().attempt().0}),
        )
    }

    fn stop(mut self) -> Res<()> {
        self.w.hold();
        assert_eq!(self.w.pipeline.take().unwrap().dispose()?, (0, 0));
        Ok(())
    }
}

#[test]
#[ignore = "private U interleavings"]
fn race() -> Res<()> {
    for (id, case) in [
        "ordered", "remute", "pending", "hidden", "suffix", "missing",
    ]
    .into_iter()
    .enumerate()
    {
        let mut run = Run::new(100 + id as u64)?;
        let mut pcm = BufWriter::new(File::create(format!("{case}.s24"))?);
        let mut ordinary = File::open("ordinary.f64")?;
        let mut gains = BufReader::new(File::open("ordinary.gains")?).lines();
        run.held(1)?;
        run.qualify()?;
        let pending = case == "pending";
        let cut = if pending {
            0
        } else if case == "suffix" {
            5
        } else {
            6
        };
        ordinary.seek(SeekFrom::Start(run.frame * (LANES * 8) as u64))?;
        for _ in 0..run.frame / N as u64 {
            gains.next().unwrap()?;
        }
        let mut rows = vec![];
        for k in 0..=cut + 1 {
            if k == 2 || (pending && k == 0) {
                run.set(WsCommand::SetFaderMute {
                    fader: 0,
                    value: true,
                });
            }
            if k == cut && case != "suffix" {
                run.set(match case {
                    "pending" => WsCommand::ToggleFaderMute { fader: 0 },
                    "ordered" => WsCommand::SetFaderMute {
                        fader: 0,
                        value: false,
                    },
                    _ => WsCommand::ToggleMute {},
                });
                assert_eq!(run.levels()["muted"], false);
                if case == "hidden" {
                    run.set(WsCommand::SetMute { value: true });
                }
            }
            let site = if k == cut { case } else { "" };
            let row = run.block(site, false)?;
            let w = &mut run.w;
            let start = (run.frame - N as u64) as usize;
            if k <= cut && !(k == cut && matches!(case, "hidden" | "missing")) {
                let expected: [u64; 3] = serde_json::from_str(&gains.next().unwrap()?)?;
                assert_eq!(expected, w.history.record.span.gain);
                compare(w, &mut ordinary, start, row["authorized"] == true)?;
            }
            if k < cut {
                assert_eq!(row["accepted"], N);
                assert_eq!(row["gate"], "Open");
                if k >= 2 {
                    assert_eq!(row["main"], "Muted");
                    assert_eq!(row["credit"], 0);
                }
                if k + 1 < cut {
                    assert!(
                        w.apply(
                            run.frame * 1_000_000_000 / run.rate,
                            &json!({"op":"consumed"})
                        )?
                        .0
                    );
                }
            } else if k == cut {
                if case == "missing" {
                    check_fault(w, site, start as u64);
                }
                if row["authorized"] == true {
                    pcm.write_all(w.sink.prefix())?;
                }
                if !pending {
                    assert_eq!(row["prior_authorized_end"], start);
                }
            } else if case == "missing" {
                assert_eq!(row["fault"], rows.last().unwrap_or(&Value::Null)["fault"]);
                assert_eq!(row["through"], start - N);
                assert!(!w.engine.reset_eligible() && !clear());
            }
            rows.push(row);
        }
        // W's HOLD reaches the DSP only after both local decisions.
        run.command("hold")?;
        assert_eq!(run.w.gate, Gate::Held);
        if case == "missing" {
            assert!(run.w.engine.fault().is_some() && !run.w.engine.reset_eligible());
        }
        fs::write(format!("{case}.json"), serde_json::to_vec(&rows)?)?;
        run.stop()?;
    }
    Ok(())
}

// One private pipe terminates at one worker. "resume" releases a test rendezvous
// after receipt. The ordinary handler sees no permission, time or user policy.
#[test]
#[ignore = "private U bound control pipe"]
fn bound() -> Res<()> {
    let id: u64 = std::env::var("U_DSP")?.parse()?;
    let mut run = Run::new(id)?;
    let fade = (4 * run.rate + 5 * N as u64) / (10 * N as u64);
    run.set(WsCommand::SetVolume { value: -35. });
    run.set(WsCommand::SetFaderVolume {
        fader: 1,
        value: -6.,
    });
    for _ in 0..=fade {
        let row = run.block("", true)?;
        assert!(row["first_nonzero_offset"].is_null() && row["accepted"] == 0);
    }
    let verified = run.levels();
    assert_eq!(verified["current"], json!([-35., -6.]));
    run.set(WsCommand::SetMute { value: true });
    let zero = run.held(fade + 1)?;
    assert_eq!(zero["span"]["gain"], json!([1, 0, 0]));
    let opening = (2 * run.rate).div_ceil(N as u64) + 2;
    run.source
        .seek(SeekFrom::Start((opening + 240) * N as u64 * 16))?;
    let emit = |v: Value| println!("U {v}");
    emit(json!({"verified":verified,"zero":zero,"levels":run.levels()}));
    let mut lines = std::io::stdin().lock().lines();
    while let Some(line) = lines.next() {
        let line = line?;
        let mut detail = Value::Null;
        match line.as_str() {
            "read" => (),
            "mute" => run.set(WsCommand::SetMute { value: true }),
            "main" => run.set(WsCommand::SetVolume { value: -35. }),
            "sub" => run.set(WsCommand::SetFaderVolume {
                fader: 1,
                value: -6.,
            }),
            "change-main" => run.set(WsCommand::SetVolume { value: -42. }),
            "change-sub" => run.set(WsCommand::SetFaderVolume {
                fader: 1,
                value: -8.,
            }),
            "clear" => {
                emit(json!({"received":id}));
                let next = lines.next().ok_or("missing rendezvous")??;
                if next == "retire" {
                    run.stop()?;
                    emit(json!({"retired":id}));
                    return Ok(());
                }
                assert_eq!(next, "resume");
                run.set(WsCommand::SetMute { value: false });
                let applied = run.levels();
                assert_eq!(applied["muted"], false);
                let first = run.held(1)?;
                assert_eq!(first["main"], "Opening");
                assert_eq!(first["credit"], 0);
                assert!(first["first_nonzero_offset"].is_number());
                detail = json!({"applied":applied,"first":first});
            }
            "settle" => detail = run.held(fade + 1)?,
            "hold" => run.command("hold")?,
            "qualify" => {
                let proof = run.qualify()?;
                let open = run.block("", false)?;
                let normal = run.block("", false)?;
                assert_eq!(open["context"], "PreRelease");
                assert_eq!(normal["context"], "Normal");
                for row in [&open, &normal] {
                    assert_eq!(row["accepted"], N);
                    assert_eq!(row["gate"], "Open");
                }
                assert!(run.w.sink.prefix().iter().any(|&b| b != 0));
                detail = json!({"observe":proof,"open":open,"normal":normal});
            }
            _ => return Err("unbound operation".into()),
        }
        emit(json!({"levels":run.levels(),"detail":detail}));
    }
    run.stop()
}

#[test]
#[ignore = "private U queue and filter retirement"]
fn retire() -> Res<()> {
    let mut run = Run::new(201)?;
    let marker = input(&mut run.source)?;
    run.block("", false)?;
    let tail = run.block("", true)?;
    assert!(tail["first_nonzero_offset"].is_number());
    run.w.pipeline.as_mut().unwrap().backlog(&marker)?;
    let now = run.now();
    let (ok, result) = run.w.apply(
        now,
        &json!({"op":"dispose","write_id":"script",
        "inhibited":true,"teardown":true,"reap":1,"exclude":2,"quiescent":3,"last_effect":4}),
    )?;
    assert!(ok && run.w.pipeline.is_none() && !run.w.sink.pending());
    let discarded = &result["result"];
    assert_eq!(discarded["partial"], 239);
    assert_eq!(discarded["discarded"], 4);
    let mut fresh = Run::new(202)?;
    for _ in 0..18 {
        let row = fresh.block("", true)?;
        assert!(row["first_nonzero_offset"].is_null() && row["accepted"] == 0);
    }
    fresh.stop()?;
    fs::write(
        "retirement.json",
        serde_json::to_vec(&json!({"run":201,"replacement":202,
        "queue":discarded,"old_tail":tail["first_nonzero_offset"],"new_zero_frames":18*N}))?,
    )?;
    Ok(())
}
