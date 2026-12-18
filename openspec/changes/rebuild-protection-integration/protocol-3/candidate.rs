// Scratch executable linked to the existing standalone engine. One process per observation.
use camilladsp::protection::{CalibrationId, Context, Geometry, Main, Plan, SignalEngine};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> camilladsp::Res<()> {
    let rate = std::env::args().nth(1).unwrap().parse()?;
    let geometry = Geometry {
        rate,
        block: 256,
        lanes: 24,
    };
    let mut doc: Value =
        yaml_serde::from_str(include_str!("../../../../testdata/protection-parity.yml"))?;
    let params = &mut doc["processors"]["protection"]["parameters"];
    for field in ["routing_sha256", "activity"] {
        params.as_object_mut().unwrap().remove(field);
    }
    let plan = Plan::compile(
        serde_json::from_value(params.take())?,
        geometry,
        CalibrationId(1),
    )?;
    let mut dsp = SignalEngine::new(plan, Context::PreRelease);
    let mut block = vec![vec![0.0; geometry.block]; geometry.lanes];
    for line in io::stdin().lock().lines() {
        let input: Option<(bool, Vec<(usize, usize, f64)>, bool)> = serde_json::from_str(&line?)?;
        let Some((held, samples, markers)) = input else {
            let incident = dsp.incident().unwrap().clone();
            let applied = dsp.reset(&incident);
            println!("{}", json!([applied, dsp.observation().reset().0]));
            continue;
        };
        for lane in &mut block {
            lane.fill(0.0);
        }
        for (lane, offset, value) in samples {
            block[lane][offset] = value;
        }
        if markers && !held && dsp.observation().context() == Context::PreRelease {
            dsp.begin(Context::Normal);
        }
        let before = markers.then(|| block[0].clone());
        let output = dsp.process(&mut block, geometry.block, Main::Observable, held);
        let obs = dsp.observation();
        let zero_mask = block.iter().enumerate().fold(0u32, |mask, (i, lane)| {
            mask | (u32::from(lane.iter().all(|v| *v == 0.0)) << i)
        });
        let fault = dsp.fault().map(|f| {
            json!({
                "kind": f.reason.kind(), "policy": f.policy.text(), "speaker": f.destination.text(),
                "lane": f.lane, "frame": f.frame, "generation": f.generation().0,
                "polarity": f.reason.polarity(), "members": dsp.incident().unwrap().members().len()
            })
        });
        println!(
            "{}",
            json!({
                "input":before, "rendered":markers.then_some(&block[0]),
                "output":format!("{output:?}"), "zero_mask":zero_mask, "end":obs.end(),
                "baseline":obs.baseline_end(), "credit":obs.healthy_frames(),
                "required":obs.required_frames(), "ready":obs.ready(), "veto":obs.veto(), "fault":fault
            })
        );
    }
    Ok(())
}
