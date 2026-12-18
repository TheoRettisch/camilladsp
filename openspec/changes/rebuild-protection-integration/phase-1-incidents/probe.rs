// Compiled only inside the disposable protection module. Read private power after each call.
use super::*;
use crate::filters::{Filter, fftconv::FftConv};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Duration;

fn fault(f: Fault) -> Value {
    json!({"kind":f.reason.kind(), "speaker":f.destination.text(), "policy":f.policy.text(),
        "lane":f.lane, "frame":f.frame, "generation":f.generation().0,
        "origin":f.origin().0, "polarity":f.reason.polarity()})
}

fn mask(block: &[Vec<f64>]) -> u32 {
    block.iter().enumerate().fold(0, |m, (i, l)| {
        m | (u32::from(l.iter().any(|v| *v != 0.)) << i)
    })
}

pub fn run() -> crate::Res<()> {
    let mut lines = io::stdin().lock().lines();
    let setup: Value = serde_json::from_str(&lines.next().unwrap()?)?;
    let rate = setup["rate"].as_u64().unwrap() as usize;
    let geometry = Geometry {
        rate,
        block: 256,
        lanes: 24,
    };
    let doc: Value = yaml_serde::from_str(include_str!("../../testdata/protection-parity.yml"))?;
    let mut p = doc["processors"]["protection"]["parameters"].clone();
    for field in ["routing_sha256", "activity"] {
        p.as_object_mut().unwrap().remove(field);
    }
    if !setup["policies"].is_null() {
        p["policies"] = setup["policies"].clone();
    }
    let plan = Plan::compile(serde_json::from_value(p)?, geometry, CalibrationId(1))?;
    let targets: Vec<_> = plan
        .targets()
        .iter()
        .map(|t| {
            json!([
                t.kind,
                t.destination.text(),
                t.policy.text(),
                t.lane,
                t.version,
                t.effective_frames
            ])
        })
        .collect();
    let mut dsp = SignalEngine::new(
        plan,
        if setup["normal"] == true {
            Context::Normal
        } else {
            Context::PreRelease
        },
    );
    let speakers: Vec<_> = dsp.plan.destinations.iter().map(|d| d.id.text()).collect();
    println!(
        "{}",
        json!({"targets":targets,"speakers":speakers,"reserve":dsp.incident.members.capacity(),
        "required":dsp.plan.required_frames()})
    );
    let mut saved = None;
    let mut fir = None;
    let recovery = RecoveryId {
        source: 1,
        attempt: 8,
    };
    for line in lines {
        let q: Value = serde_json::from_str(&line?)?;
        let mut row = json!({});
        match q["op"].as_str().unwrap_or("block") {
            "bind" => dsp.bind_recovery(recovery),
            "save" => saved = dsp.incident().cloned(),
            "reset" => row["applied"] = json!(dsp.reset(saved.as_ref().unwrap())),
            "gap" => dsp.interrupt(),
            "observe" => dsp.begin(Context::PreRelease),
            "normal" => dsp.begin(Context::Normal),
            "cool" => {
                let interval = VerifiedOff {
                    recovery,
                    boundary: dsp.boundary(),
                    start: Duration::from_nanos(q["start"].as_u64().unwrap()),
                    end: Duration::from_nanos(q["end"].as_u64().unwrap()),
                };
                row["cool"] = json!(format!("{:?}", dsp.cool(interval)));
            }
            "fir" => {
                let mut taps = vec![0.; q["delay"].as_u64().unwrap() as usize + 1];
                taps[0] = 1.;
                *taps.last_mut().unwrap() = 1.;
                fir = Some(FftConv::new("memory", 256, &taps));
            }
            "block" => {
                let mut a = vec![vec![0.; 256]; 24];
                if let Some(entries) = q["fill"].as_array() {
                    for entry in entries {
                        let (lane, v): (usize, f64) = serde_json::from_value(entry.clone())?;
                        a[lane].fill(v);
                    }
                }
                if let Some(entries) = q["put"].as_array() {
                    for entry in entries {
                        let (lane, i, v): (usize, usize, f64) =
                            serde_json::from_value(entry.clone())?;
                        a[lane][i] = v;
                    }
                }
                match q["invalid"].as_str() {
                    Some("missing") => a[23].clear(),
                    Some("inf") => a[23][37] = f64::INFINITY,
                    Some("max") => a[23][37] = f64::MAX,
                    _ => (),
                }
                if let Some(filter) = &mut fir {
                    filter.process_waveform(&mut a[4]);
                }
                let before = a.clone();
                let main = if q["masked"] == true {
                    Main::Muted
                } else {
                    Main::Observable
                };
                let frames = if q["invalid"] == "partial" { 255 } else { 256 };
                let out = dsp.process(&mut a, frames, main, q["held"] == true);
                row = json!({"input_mask":mask(&before),"output":format!("{out:?}"),
                    "output_mask":mask(&a),"unchanged":before==a});
                if q["trace"] == true {
                    row["in4"] = json!(&before[4][..17]);
                    row["out4"] = json!(&a[4][..17]);
                }
            }
            _ => panic!("unknown operation"),
        }
        let o = dsp.observation();
        row["state"] = json!({"end":o.end(),"floor":o.floor(),"credit":o.healthy_frames(),
            "baseline":o.baseline_end(),"ready":o.ready(),"veto":o.veto(),"reset":o.reset().0,
            "context":format!("{:?}",o.context()),"eligible":dsp.reset_eligible()});
        if let Some(i) = dsp.incident() {
            let members: Vec<_> = i
                .members()
                .iter()
                .map(|v| json!([fault(v.first), fault(v.latest)]))
                .collect();
            row["incident"] = json!({"primary":fault(dsp.fault().unwrap()),"members":members,
                "generation":i.generation().0,"continuity":i.continuity(),"complete":i.complete()});
        }
        for (d, h) in dsp.plan.destinations.iter().zip(&dsp.history) {
            if d.policy.short_limit.is_some() {
                row["power"][d.id.text().unwrap()] =
                    json!([h.policy.power.short, h.policy.power.long]);
            }
        }
        println!("{row}");
    }
    Ok(())
}
