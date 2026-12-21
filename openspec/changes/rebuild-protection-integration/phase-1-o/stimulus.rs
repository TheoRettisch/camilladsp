//! Phase 1 O. Frame-addressed input, independent of pacing and block boundaries.
use std::io::{self, Write};

const N: usize = 256;
const TRACK: usize = 350 * N + 37;

// Distinct, bounded wideband markers. The track change leaves optical continuous.
fn marker(frame: usize, lane: usize, track: bool) -> i32 {
    let seed = [0x1e35_a7bd, 0x78df_a593, 0xb9ba_6a35, 0xe9a5_439d][lane];
    let mut x = frame as u32 ^ seed;
    if track && lane < 2 {
        x ^= 0x86b9_15c5;
    }
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    (x as i32 >> 3) | 1
}

fn short(frame: usize, opening: usize) -> [i32; 4] {
    let k = frame.checked_sub(opening);
    let mut samples =
        std::array::from_fn(|lane| marker(frame, lane, k.is_some_and(|i| i >= TRACK)));
    match k.map(|i| i / N) {
        Some(block @ 16..=175) => {
            samples.fill(0);
            if block.is_multiple_of(32) && (32..160).contains(&block) && frame % N == 37 {
                let lane = block / 32 - 1;
                samples[lane] = [1 << 29, -(1 << 29), 1 << 28, -(1 << 28)][lane];
            }
        }
        Some(176..=207) => samples[2..].fill(0),
        Some(208..=239) => samples[..2].fill(0),
        _ => {}
    }
    samples
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let rate: usize = args.next().unwrap().parse().unwrap();
    assert!(matches!(rate, 44100 | 48000));
    let full = match args.next().as_deref() {
        Some("short") => false,
        Some("combined") => true,
        _ => panic!("expected short or combined"),
    };
    assert!(args.next().is_none());
    let window = (2 * rate).div_ceil(N);
    let blocks = if full {
        (360 * rate).div_ceil(N)
    } else {
        2 + window + 537 + window + 176
    };
    let mut out = io::stdout().lock();
    for block in 0..blocks {
        let mut bytes = [0; 16 * N];
        for (i, dst) in bytes.chunks_exact_mut(16).enumerate() {
            let frame = block * N + i;
            let row = if full {
                std::array::from_fn(|lane| marker(frame, lane, frame >= 210 * rate + 37))
            } else {
                short(frame, (window + 2) * N)
            };
            for (dst, sample) in dst.chunks_exact_mut(4).zip(row) {
                dst.copy_from_slice(&sample.to_le_bytes());
            }
        }
        out.write_all(&bytes)?;
    }
    Ok(())
}
