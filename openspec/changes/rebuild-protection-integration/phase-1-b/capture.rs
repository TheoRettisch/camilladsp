// Disposable probe only. Single producer, append-only, no reader dependency.
use super::*;
use nix::libc;
use serde_json::Value;
use std::sync::OnceLock;
use std::sync::atomic::Ordering::SeqCst;

const WORDS: usize = 512 + 4 * 2048;
static PAGE: OnceLock<&[AtomicU64]> = OnceLock::new();
static SOURCE: AtomicU64 = AtomicU64::new(0);
static RESET: AtomicU64 = AtomicU64::new(0);
static ATTEMPT: AtomicU64 = AtomicU64::new(0);
static PROTECTIVE: AtomicU64 = AtomicU64::new(0);

fn page() -> &'static [AtomicU64] {
    PAGE.get().unwrap()
}

fn get(i: usize) -> u64 {
    page()[i].load(SeqCst)
}

fn set(i: usize, v: u64) {
    page()[i].store(v, SeqCst);
}

pub fn install(q: &Value) {
    let fd = q["fd"].as_i64().unwrap() as i32;
    let size = WORDS * 8;
    // SAFETY: the launcher fixes and seals the size before passing the private fd.
    // The mapping is page aligned, shared and kept until this one probe exits.
    let p = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    assert_ne!(p, libc::MAP_FAILED);
    // SAFETY: exactly WORDS aligned zeroed words. All Rust accesses are atomic.
    let cells = unsafe { std::slice::from_raw_parts(p.cast::<AtomicU64>(), WORDS) };
    PAGE.set(cells).unwrap();
    for cell in cells {
        cell.store(0, SeqCst);
    }
    for (i, v) in [
        u64::from_le_bytes(*b"B3RETAIN"),
        1,
        size as u64,
        16384,
        4,
        1,
        q["incarnation"].as_u64().unwrap(),
        q["binding"].as_u64().unwrap(),
        q["rate"].as_u64().unwrap(),
    ]
    .into_iter()
    .enumerate()
    {
        set(i, v);
    }
}

pub fn arm(q: &Value) {
    SOURCE.store(q["source"].as_u64().unwrap(), SeqCst);
    RESET.store(q["reset"].as_u64().unwrap(), SeqCst);
    ATTEMPT.store(q["attempt"].as_u64().unwrap(), SeqCst);
    PROTECTIVE.store(u64::from(q["protective"] == true), SeqCst);
}

pub fn protective() -> bool {
    PROTECTIVE.load(SeqCst) != 0
}

fn slot(n: u64) -> usize {
    512 + (n as usize - 1) * 2048
}

pub fn record(f: Fault, start: u64, first: usize, last: usize, count: u64, active: bool) {
    if PAGE.get().is_none() {
        return;
    }
    let n = f.generation().0;
    set(24, n); // Restriction independent of report space or notification.
    if n > 4 || count == 0 || count > 128 {
        set(32, 1);
        return;
    }
    let base = slot(n);
    let speaker = ["mid_l", "mid_r", "sub_a", "sub_b", "tw_l", "tw_r"]
        .iter()
        .position(|s| Some(*s) == f.destination.text())
        .unwrap_or(6);
    let key = [
        f.reason as u64,
        speaker as u64,
        f.lane.unwrap_or(24) as u64,
        match f.reason.polarity() {
            Some(1) => 1,
            Some(-1) => 2,
            _ => 0,
        },
        f.frame,
        n,
    ];
    if get(base) == 0 {
        set(base, 2 * n - 1);
        for (i, v) in [
            get(0),
            get(6),
            get(7),
            get(8),
            2,
            3,
            RESET.load(SeqCst),
            ATTEMPT.load(SeqCst),
            n,
            start,
            start + 256,
            SOURCE.load(SeqCst),
            u64::MAX,
        ]
        .into_iter()
        .chain(key)
        .enumerate()
        {
            set(base + 2 + i, v);
        }
        set(base + 1, 2 * n); // Immutable primary visible before adding even the first member.
    } else if get(base) != 2 * n - 1 {
        set(32, 1);
        return;
    }
    let len = get(base + 21) as usize;
    if len == 133 {
        set(32, 1);
        return;
    }
    let entry = base + 23;
    let mut at = len;
    while at > 0 {
        let prev = entry + (at - 1) * 10;
        if (get(prev + 1), get(prev)) <= (key[1], key[0]) {
            break;
        }
        for j in 0..10 {
            set(prev + j + 10, get(prev + j));
        }
        at -= 1;
    }
    for (i, v) in key
        .into_iter()
        .chain([
            start + first as u64,
            start + last as u64,
            count,
            u64::from(active),
        ])
        .enumerate()
    {
        set(entry + at * 10 + i, v);
    }
    set(base + 21, len as u64 + 1);
}

pub fn finish(incident: Option<&Incident>, q: &Value) {
    let n = get(24);
    if n == 0 || n > 4 || get(slot(n)) != 2 * n - 1 {
        return;
    }
    set(
        slot(n) + 22,
        u64::from(incident.is_some_and(Incident::complete)),
    );
    if q["defer"] != true {
        commit();
    }
}

pub fn commit() {
    let n = get(24);
    if n == 0 || n > 4 || get(32) != 0 {
        return;
    }
    let base = slot(n);
    if get(base) != 2 * n - 1 {
        return;
    }
    let end = base + 23 + 10 * get(base + 21) as usize;
    let check = (base + 2..end).fold(0xcbf29ce484222325_u64, |h, i| {
        (h ^ get(i)).wrapping_mul(1099511628211)
    });
    set(end, check);
    set(40 + n as usize, get(base + 21));
    set(base, 2 * n);
    set(16, n);
}

// The negative control is the only caller allowed to ignore a rejected outcome.
pub fn convert(out: Output, lanes: Vec<Vec<f64>>, frames: usize, ignore: bool) -> Option<String> {
    use crate::{
        audiochunk::AudioChunk, config::BinarySampleFormat,
        utils::conversions::chunk_to_buffer_rawbytes,
    };
    use std::fmt::Write;
    if !ignore
        && (out != Output::Candidate
            || frames != 256
            || lanes.len() != 24
            || lanes
                .iter()
                .any(|l| l.len() != 256 || l.iter().any(|x| !x.is_finite())))
    {
        return None;
    }
    let chunk = AudioChunk::new(lanes, 1., -1., 256, frames);
    let mut pcm = vec![0; 256 * 24 * 3];
    let (len, clips) = chunk_to_buffer_rawbytes(chunk, &mut pcm, &BinarySampleFormat::S24_3_LE);
    if clips != 0 || len != pcm.len() {
        return None;
    }
    let mut hex = String::with_capacity(len * 2);
    for b in pcm {
        write!(hex, "{b:02x}").unwrap();
    }
    Some(hex)
}
