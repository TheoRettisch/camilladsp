//! Diagnostic-only, completed processing blocks for the bounded P0 checkout.
//! Never feeds guard, control, activity or playback decisions. One producer.
//! Snapshot readers name their last consumed sequence and cannot clear loss.
use super::{AtomicRecord, FRAMES, Stamp};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

const DEPTH: usize = 32;
// Sequence, processing epoch, frame range, source end, control and edit
// revision, followed by five Volume instances, four words each.
const HEADER: usize = 9;
const WORDS: usize = HEADER + 5 * 4;

#[derive(Clone, Copy, Debug)]
pub struct Gain {
    pub(crate) fader: usize,
    pub(crate) requested: f32,
    pub(crate) muted: bool,
    pub(crate) flat: bool,
    pub(crate) first: f64,
    pub(crate) last: f64,
}

#[derive(Debug)]
pub(crate) struct Block {
    pub revision: u64,
    pub gains: [Gain; 5],
}

#[derive(Default, Debug)]
pub(crate) struct History {
    rows: [AtomicRecord<WORDS>; DEPTH],
    head: AtomicU64,
    edits: AtomicU64,
    editing: AtomicU64,
}

pub(crate) struct Edit<'a>(&'a History);

impl Drop for Edit<'_> {
    fn drop(&mut self) {
        self.0.edits.fetch_add(1, SeqCst);
        self.0.editing.fetch_sub(1, SeqCst);
    }
}

impl History {
    pub(crate) fn edit(&self) -> Edit<'_> {
        self.editing.fetch_add(1, SeqCst);
        Edit(self)
    }

    pub(crate) fn revision(&self) -> Option<u64> {
        let n = self.edits.load(SeqCst);
        (self.editing.load(SeqCst) == 0 && self.edits.load(SeqCst) == n).then_some(n)
    }

    pub(super) fn publish(&self, stamp: &Stamp, control: u64, block: Option<Block>) {
        let seq = self.head.load(SeqCst) + 1;
        let mut words = [0; WORDS];
        // An invalid block consumes a sequence too. A subsequent flat target
        // cannot hide a missing lane, a concurrent edit or an unsupported graph.
        if let Some(block) = block
            && self.revision() == Some(block.revision)
        {
            words[..HEADER].copy_from_slice(&[
                seq,
                stamp.epoch,
                stamp.backend,
                stamp.reset,
                stamp.frame_begin,
                stamp.frame_end,
                stamp.source_end_ns,
                control,
                block.revision,
            ]);
            for (dst, gain) in words[HEADER..].chunks_exact_mut(4).zip(block.gains) {
                dst.copy_from_slice(&[
                    u64::from(gain.requested.to_bits()),
                    gain.first.to_bits(),
                    gain.last.to_bits(),
                    u64::from(gain.muted) | (u64::from(gain.flat) << 1),
                ]);
            }
        }
        self.rows[seq as usize % DEPTH].publish(words);
        self.head.store(seq, SeqCst);
    }

    // Only the ordinary-priority diagnostic connection does conversion and JSON.
    pub(super) fn read(&self, after: u64, status: &Value) -> Result<Value, &'static str> {
        let head = self.head.load(SeqCst);
        if head == 0 || after > head || head - after > DEPTH as u64 {
            return Err("unavailable_or_overrun");
        }
        let epoch = &status["epoch"];
        let mut records = Vec::new();
        for seq in (after + 1).min(head)..=head {
            let (_, row) = self.rows[seq as usize % DEPTH].read().ok_or("contention")?;
            if row[0] != seq
                || epoch["pipeline"] != row[1]
                || epoch["backend"] != row[2]
                || epoch["reset"] != row[3]
                || row[5].checked_sub(row[4]) != Some(FRAMES as u64)
                || status["control"]["revision"] != row[7]
                || row[4] < status["epoch_frame_floor"].as_u64().ok_or("unbound")?
            {
                return Err("gain_history_lost");
            }
            if seq == head
                && (status["processing"]["frames"] != row[5]
                    || status["processing"]["source_end_ns"] != row[6]
                    || self.revision() != Some(row[8]))
            {
                return Err("incoherent");
            }
            if seq == after {
                break;
            }
            let mut lanes = Vec::with_capacity(8);
            for (index, gain) in row[HEADER..].chunks_exact(4).enumerate() {
                let db = |bits| 20.0 * f64::from_bits(bits).log10();
                let (stage, start, count) = match index {
                    0 => ("main", 0, 4),
                    1 | 2 => ("aux2", index - 1, 1),
                    _ => ("aux3", index - 3, 1),
                };
                for lane in start..start + count {
                    lanes.push(json!({"stage":stage,"lane":lane,
                        "requested_db":f32::from_bits(gain[0] as u32),
                        "first_db":db(gain[1]),"last_db":db(gain[2]),
                        "flat":gain[3]&2 != 0,"muted":gain[3]&1 != 0}));
                }
            }
            records.push(
                json!({"sequence":seq,"start_frame":row[4],"end_frame":row[5],
                "source_end_ns":row[6],"edit_revision":row[8],"lanes":lanes}),
            );
        }
        if self.head.load(SeqCst) != head {
            return Err("incoherent");
        }
        Ok(
            json!({"schema":"p0-gain-history-v1","pid":std::process::id(),
            "through":head,"status":status,"records":records}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ProcessingParameters, audiochunk::AudioChunk, config, pipeline::Pipeline,
        protection::playback::Playback,
    };
    use std::sync::Arc;

    #[test]
    fn completed_music_gain_is_not_the_shared_fader_target() {
        let mut graph: Value =
            yaml_serde::from_str(include_str!("../../testdata/protection-parity.yml")).unwrap();
        for (name, fader) in [("music_gain", "Aux2"), ("music_duck", "Aux3")] {
            graph["filters"][name] =
                json!({"type":"Volume","parameters":{"fader":fader,"ramp_time":150.0}});
        }
        graph["pipeline"].as_array_mut().unwrap().insert(
            0,
            json!({"type":"Filter","channels":[0,1],"names":["music_gain","music_duck"]}),
        );
        let conf = config::validate_config(serde_json::from_value(graph).unwrap(), None).unwrap();
        let params = Arc::new(ProcessingParameters::new(
            &[-30., 0., 0., 0., 0.],
            &[false; 5],
        ));
        let mut guard = params.protection_owner.lock().unwrap();
        assert!(guard.install(&conf));
        let _playback = Playback::new(params.protection.clone());
        let mut pipeline = Pipeline::from_config(conf.config(), params.clone());
        let mut process = || {
            let input = AudioChunk::new(vec![vec![0.0; FRAMES]; 4], 0., 0., FRAMES, FRAMES);
            pipeline.process_chunk_with_final_step(input, |chunk| guard.process(chunk));
        };
        let query = |cursor| {
            let request = json!({"GetP0AppliedGains":cursor}).to_string();
            let reply = params.protection_reply(&request).unwrap();
            serde_json::from_str::<Value>(&reply).unwrap()["GetP0AppliedGains"].clone()
        };
        process();
        process();
        let ok = query(0);
        assert_eq!(ok["result"], "Ok", "{ok}");
        let records = ok["value"]["records"].as_array().unwrap();
        assert_eq!(records.len(), 2);
        let lanes = records[1]["lanes"].as_array().unwrap();
        assert_eq!(lanes.len(), 8);
        assert!(
            lanes
                .iter()
                .all(|l| l["flat"] == true && l["muted"] == false)
        );
        assert_eq!(lanes[0]["first_db"], -30.);
        params.set_target_volume(3, -6.);
        // Even a return to the original target does not undo the edit.
        params.set_target_volume(3, 0.);
        assert_eq!(query(2)["code"], "incoherent");
        process();
        params.set_target_volume(2, -3.);
        process();
        let edited = query(2);
        let next = &edited["value"]["records"][0];
        assert_eq!(next["edit_revision"], 2);
        let ramp = &edited["value"]["records"][1]["lanes"];
        for i in [4, 5] {
            assert_eq!(ramp[i]["requested_db"], -3.);
            assert_eq!(ramp[i]["flat"], false);
            assert_ne!(ramp[i]["first_db"], ramp[i]["last_db"]);
        }
        assert_eq!(ramp[6]["flat"], true);
        for _ in 0..DEPTH {
            process();
        }
        assert_eq!(query(3)["code"], "unavailable_or_overrun");
        assert_eq!(query(4)["result"], "Ok");
    }
}
