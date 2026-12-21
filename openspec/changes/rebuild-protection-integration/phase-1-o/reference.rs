//! Ordinary beta 3, in its own export. No guard, devices, prepared cache or peer code.
use super::Pipeline;
use crate::{
    ProcessingParameters, audiochunk::AudioChunk, config, fader::FaderGain,
    filters::fftconv::ConvCoeffCache, utils::conversions::chunk_to_buffer_rawbytes,
};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::sync::Arc;

#[test]
#[ignore = "private offline comparison"]
fn ordinary() -> crate::Res<()> {
    let mut config = config::parse_config(&std::fs::read_to_string("ordinary.json")?).unwrap();
    config::validate_config(&mut config, None)?;
    let controls: Vec<([f32; 5], bool, String)> =
        serde_json::from_reader(File::open("controls.json")?)?;
    let params = Arc::new(ProcessingParameters::new(&controls[0].0, &[false; 5]));
    let mut dsp = Pipeline::from_config(config, params.clone(), None, &mut ConvCoeffCache::new());
    let mut input = File::open("input.s32")?;
    let mut candidates = BufWriter::new(File::create("ordinary.f64")?);
    let mut converted = BufWriter::new(File::create("ordinary.s24")?);
    let mut gains = BufWriter::new(File::create("ordinary.gains")?);
    for (levels, mute, _) in controls {
        for (lane, db) in levels.into_iter().enumerate() {
            params.set_target_volume(lane, db);
        }
        params.set_mute(0, mute);
        let mut bytes = [0; 4096];
        input.read_exact(&mut bytes)?;
        // Decode signed Q31 independently of the capture adapter.
        let mut lanes = vec![vec![0.; 256]; 4];
        for (i, word) in bytes.chunks_exact(4).enumerate() {
            lanes[i % 4][i / 4] = f64::from(i32::from_le_bytes(word.try_into()?)) / 2147483648.;
        }
        let block = dsp.process_chunk(AudioChunk::new(lanes, 0., 0., 256, 256));
        let applied = match dsp.faders.levels().gain(0) {
            FaderGain::Constant(v) => [1, v.to_bits(), 0],
            FaderGain::Ramp { start_db, end_db } => [
                2,
                u64::from(start_db.to_bits()),
                u64::from(end_db.to_bits()),
            ],
        };
        writeln!(gains, "{}", serde_json::to_string(&applied)?)?;
        for sample in block.waveforms.iter().flatten() {
            candidates.write_all(&sample.to_le_bytes())?;
        }
        let mut pcm = [0; 256 * 24 * 3];
        let result =
            chunk_to_buffer_rawbytes(block, &mut pcm, &config::BinarySampleFormat::S24_3_LE);
        assert_eq!(result, (pcm.len(), 0));
        converted.write_all(&pcm)?;
    }
    candidates.flush()?;
    converted.flush()?;
    gains.flush()?;
    Ok(())
}
