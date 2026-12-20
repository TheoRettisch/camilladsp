//! Single outstanding converted block. There is no submission API accepting
//! an AudioChunk. Each offer borrows precisely the unaccepted immutable suffix.
use super::*;
use crate::{config::BinarySampleFormat::S24_3_LE, utils::conversions::chunk_to_buffer_rawbytes};

const STRIDE: usize = LANES * 3;
const BYTES: usize = N * STRIDE;

pub(super) struct Sink {
    samples: Vec<u64>,
    reference: Vec<u8>,
    converted: Vec<u8>,
    accepted: Vec<u8>,
    authorized: Option<Span>,
    pub cursor: usize,
    pub uncertain: bool,
    pub conversions: u64,
    pub authorized_end: Option<u64>,
}

impl Sink {
    pub fn new() -> Self {
        Self {
            samples: vec![0; LANES * N],
            reference: vec![0; BYTES],
            converted: vec![0; BYTES],
            accepted: vec![0; BYTES],
            authorized: None,
            cursor: 0,
            uncertain: false,
            conversions: 0,
            authorized_end: None,
        }
    }

    pub fn fence(&mut self) {
        self.authorized = None;
    }
    pub fn pending(&self) -> bool {
        self.authorized.is_some()
    }

    pub fn bind(&mut self, block: &AudioChunk) {
        for (dst, sample) in self
            .samples
            .iter_mut()
            .zip(block.waveforms.iter().flatten())
        {
            *dst = sample.to_bits();
        }
    }

    pub fn convert(&mut self, block: AudioChunk) -> bool {
        if self.pending()
            || self.uncertain
            || block.channels != LANES
            || block.valid_frames != N
            || block.frames != N
            || block.waveforms.len() != LANES
            || block.waveforms.iter().any(|w| w.len() != N)
        {
            return false;
        }
        if !self
            .samples
            .iter()
            .copied()
            .eq(block.waveforms.iter().flatten().map(|x| x.to_bits()))
        {
            return false;
        }
        // Independent S24_3_LE oracle. v5 truncates to signed Q31 and keeps
        // the high three bytes, including for negative non-integral samples.
        for (frame, row) in self.reference.chunks_exact_mut(STRIDE).enumerate() {
            for (dst, lane) in row.chunks_exact_mut(3).zip(&block.waveforms) {
                let sample = lane[frame];
                if !(-1.0..1.0).contains(&sample) {
                    return false;
                }
                let value = (sample * 2147483648.) as i32;
                dst.copy_from_slice(&value.to_le_bytes()[1..]);
            }
        }
        self.conversions += 1;
        let result = chunk_to_buffer_rawbytes(block, &mut self.converted, &S24_3_LE);
        if inject("corrupt") {
            self.converted[BYTES - 1] ^= 1
        }
        cut("converted");
        result == (BYTES, 0) && self.converted == self.reference
    }

    pub fn authorize(&mut self, span: Span) {
        self.authorized = Some(span);
        self.authorized_end = Some(span.end);
        self.cursor = 0;
        self.accepted.fill(0);
    }

    pub fn offer(&mut self, span: Span, from: u64, now: u64, count: Option<usize>) -> bool {
        if inject("substitute") {
            self.converted[self.cursor * STRIDE] ^= 1
        }
        if self.authorized != Some(span)
            || self.uncertain
            || now < span.begin
            || now >= span.deadline
            || from != span.start + self.cursor as u64
            || self.cursor >= N
            || self.converted != self.reference
        {
            self.fence();
            return false;
        }
        let offset = self.cursor * STRIDE;
        let bytes = &self.converted[offset..];
        cut("dispatch");
        let Some(n) = count.filter(|&n| n <= N - self.cursor) else {
            self.uncertain = true;
            self.fence();
            return false;
        };
        self.cursor += n;
        self.accepted[offset..self.cursor * STRIDE].copy_from_slice(&bytes[..n * STRIDE]);
        if self.cursor == N {
            self.fence()
        }
        true
    }

    pub fn facts(&self) -> Value {
        let bytes = &self.accepted[..self.cursor * STRIDE];
        json!({"accepted":self.cursor,"unknown":self.uncertain,"pending":self.pending(),
            "conversions":self.conversions,"authorized_end":self.authorized_end,
            "first":bytes.get(..12),"echo":bytes.get(12..18),"marker":bytes.get(37*STRIDE..37*STRIDE+12),
            "nonzero":bytes.chunks_exact(3).filter(|b|*b!=[0,0,0]).count()})
    }
}
