//! Two fixed slots. Each piece is an independently stamped IPC object. The
//! assessment page commits the complete set only after every piece is visible.
use super::*;
use carmilla_ipc::{Object, Publisher, Reader};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hasher};
use std::io::Cursor;

const MAGIC: u64 = u64::from_le_bytes(*b"DHIST001");
const HEADER: usize = 6;
const SIZE: usize = (512 - HEADER) * 8;
const PARTS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Scope {
    pub nonce: String,
    pub binding: u64,
    pub dsp: u64,
    pub rate: usize,
    pub pipeline: u64,
    pub write_id: Option<String>,
    pub power: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(super) struct Span {
    pub ticket: u64,
    pub start: u64,
    pub end: u64,
    pub begin: u64,
    pub deadline: u64,
    pub gain: [u64; 3],
    pub reset: u64,
    pub attempt: u64,
    pub generation: u64,
}

// A rolling snapshot must not erase the evidence for an earlier RESET
// or a recurrence behind the same primary. Exhaustion leaves the ticket busy.
#[derive(Serialize, Deserialize)]
pub(super) enum Change {
    Crossing {
        pipeline: u64,
        ticket: u64,
        at: u64,
        latest: Fault,
        occurrences: u64,
    },
    Reset {
        pipeline: u64,
        ticket: u64,
        at: u64,
        requested_floor: u64,
        applied_floor: u64,
        before: u64,
        after: u64,
        applied: bool,
    },
}

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    pub scope: Scope,
    pub span: Span,
    objects: [[u64; 2]; 2],
    pub restriction: [u64; 5],
    pub through: u64,
    pub veto: bool,
    pub signal: bool,
    pub disposed: bool,
    pub changes: Vec<Change>,
    pub decision: Option<Observation>,
    // Candidate estimates in the same load order as the retained estimates.
    // Only the latter may be restored as speaker exposure.
    pub candidate: Vec<[u64; 2]>,
    pub fade: bool,
    pub backlog: u64,
    pub normal_frames: u64,
    pub last_generation: FaultGeneration,
    pub boundary: Boundary,
    pub saved: Snapshot,
}

impl Record {
    pub fn uncertain_ns(&self) -> Option<u64> {
        Some(
            self.normal_frames
                .checked_mul(1_000_000_000)?
                .div_ceil(self.scope.rate as u64),
        )
    }
}

pub(super) struct History {
    pub record: Record,
    pages: Vec<Publisher<512>>,
    readers: Vec<Reader<512>>,
    scratch: Vec<u8>,
    hash: Option<u64>,
}

fn checksum(bytes: &[u8]) -> u64 {
    // Accidental damage only. Custody and scope are verified separately.
    let mut h = DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

fn readers(files: &[&File]) -> Res<Vec<Reader<512>>> {
    files
        .iter()
        .map(|f| Ok(Reader::open(f, Object::of(f)?, MAGIC)?))
        .collect()
}

fn slot(ticket: u64) -> std::ops::Range<usize> {
    let first = (ticket as usize % 2) * PARTS;
    first..first + PARTS
}

fn read(pages: &[Reader<512>], ticket: u64, buf: &mut [u8]) -> Option<(usize, u64)> {
    let mut meta = None;
    for (i, page) in pages.get(slot(ticket))?.iter().enumerate() {
        let w = page.copy().ok()?;
        let n = usize::try_from(w[4]).ok()?;
        if ticket == 0
            || w[2] != ticket
            || w[3] != i as u64
            || n == 0
            || n > buf.len()
            || *meta.get_or_insert((n, w[5])) != (n, w[5])
        {
            return None;
        }
        for (dst, word) in buf[i * SIZE..][..SIZE]
            .chunks_exact_mut(8)
            .zip(&w[HEADER..])
        {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        if n <= (i + 1) * SIZE {
            return (checksum(&buf[..n]) == w[5]).then_some((n, w[5]));
        }
    }
    None
}

impl History {
    pub fn new(
        scope: Scope,
        engine: &SignalEngine,
        assessment: &File,
        emergency: &File,
    ) -> Res<Self> {
        let objects = [object(assessment)?, object(emergency)?];
        let pages = (0..PARTS * 2)
            .map(|_| Publisher::new())
            .collect::<std::io::Result<Vec<_>>>()?;
        let readers = readers(&pages.iter().map(Publisher::reader).collect::<Vec<_>>())?;
        Ok(Self {
            record: Record {
                scope,
                span: Span::default(),
                objects,
                restriction: [0; 5],
                through: engine.observation.end(),
                veto: false,
                signal: false,
                changes: Vec::with_capacity(32),
                last_generation: engine.incident.generation(),
                disposed: false,
                decision: None,
                candidate: vec![[0; 2]; engine.history.len()],
                fade: false,
                backlog: 0,
                normal_frames: 0,
                boundary: engine.boundary(),
                saved: engine.prepare_history(),
            },
            pages,
            readers,
            scratch: vec![0; SIZE * PARTS],
            hash: None,
        })
    }

    pub fn files(&self) -> Vec<&File> {
        self.pages.iter().map(Publisher::reader).collect()
    }

    pub fn registered(&self, files: &[File]) -> bool {
        files.len() == self.pages.len() && self.pages.iter().zip(files).all(|(page, fd)| {
            matches!((object(page.reader()), object(fd)), (Ok(a), Ok(b)) if a == b)
        })
    }

    pub fn append(&mut self, change: Change) -> bool {
        if self.record.changes.len() >= 32 {
            return false;
        }
        self.record.changes.push(change);
        true
    }

    pub fn commit(&mut self, engine: &SignalEngine, now: u64) -> bool {
        let generation = engine.incident.generation();
        if self.record.last_generation != generation {
            for member in engine.incident.members() {
                if member.latest.generation() == generation
                    && !self.append(Change::Crossing {
                        pipeline: self.record.scope.pipeline,
                        ticket: self.record.span.ticket,
                        at: now,
                        latest: member.latest,
                        occurrences: member.occurrences,
                    })
                {
                    return false;
                }
            }
            self.record.last_generation = generation;
        }
        self.record.restriction = trip(|t| t.page.words[5..].try_into().unwrap());
        self.hash = None;
        self.record.boundary = engine.boundary();
        engine.refresh(&mut self.record.saved);
        for (estimate, load) in self.record.candidate.iter_mut().zip(&engine.history) {
            let p = load.policy.preview.unwrap_or(load.policy.power);
            *estimate = [p.short.to_bits(), p.long.to_bits()];
        }
        let mut buffer = Cursor::new(&mut self.scratch[..]);
        if serde_json::to_writer(&mut buffer, &self.record).is_err() {
            return false;
        }
        let n = buffer.position() as usize;
        let hash = checksum(&self.scratch[..n]);
        let ticket = self.record.span.ticket;
        for (i, part) in self.scratch[..n].chunks(SIZE).enumerate() {
            let mut words = [0; 512];
            words[..HEADER].copy_from_slice(&[0, MAGIC, ticket, i as u64, n as u64, hash]);
            for (dst, src) in words[HEADER..].iter_mut().zip(part.chunks(8)) {
                let mut bytes = [0; 8];
                bytes[..src.len()].copy_from_slice(src);
                *dst = u64::from_le_bytes(bytes);
            }
            if self.pages[slot(ticket).start + i].publish(&words).is_none() {
                return false;
            }
            if i == 0 {
                cut("publication")
            }
        }
        self.hash = Some(hash);
        self.covered()
    }

    pub fn covered(&mut self) -> bool {
        self.hash.is_some_and(|expected| {
            read(&self.readers, self.record.span.ticket, &mut self.scratch)
                .is_some_and(|(_, hash)| hash == expected)
        })
    }

    pub fn damage(&mut self) {
        let page = &mut self.pages[slot(self.record.span.ticket).start];
        page.publish(&[0; 512]).unwrap();
    }
}

fn object(file: &File) -> Res<[u64; 2]> {
    let id = Object::of(file)?;
    Ok([id.device, id.inode])
}

// Use the surviving publisher's actual reservation, even when the previous
// intact slot and every other supplied fact agree. Exclusion is external.
pub(super) fn restore(files: &[File], scope: &Scope, ticket: u64) -> Res<Record> {
    if files.len() != 2 * PARTS + 2 {
        return Err("missing history".into());
    }
    let (pieces, edges) = files.split_at(2 * PARTS);
    let assessment = Reader::<12>::open(&edges[0], Object::of(&edges[0])?, ASSESS)?
        .copy()
        .map_err(|_| "torn assessment")?;
    let emergency = Reader::<10>::open(&edges[1], Object::of(&edges[1])?, TRIP)?
        .copy()
        .map_err(|_| "torn emergency")?;
    if assessment[2..5] != [scope.binding, scope.dsp, scope.pipeline]
        || emergency[2..5] != assessment[2..5]
        || assessment[5] != ticket
        || !matches!(assessment[6], 1 | 3)
        || assessment[11] != ticket
        || emergency[8] == 2
    {
        return Err("unresolved assessment".into());
    }
    let mut buf = vec![0; SIZE * PARTS];
    let pages = readers(&pieces.iter().collect::<Vec<_>>())?;
    let (n, _) = read(&pages, ticket, &mut buf).ok_or("uncovered reservation")?;
    let record: Record = serde_json::from_slice(&buf[..n])?;
    if &record.scope != scope
        || record.span.ticket != ticket
        || record.objects != [object(&edges[0])?, object(&edges[1])?]
        || record.restriction != emergency[5..]
        || assessment[7..10] != [record.span.start, record.span.end, record.span.begin]
        || assessment[10] < assessment[9]
    {
        return Err("foreign history".into());
    }
    Ok(record)
}

impl Record {
    // Bind the entire publication, including the incident journal and both page
    // identities. This checksum is for correlation inside a pinned launch only.
    pub fn identity(&self) -> Res<String> {
        Ok(format!("{:016x}", checksum(&serde_json::to_vec(self)?)))
    }
}
