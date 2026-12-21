//! Private W -> D link. Only the two solicited setup tickets can be empty.
//! Require the entire observed interval while the mock is still asserted.
use super::*;

#[derive(serde::Serialize)]
pub(super) struct Opening {
    next: u64,
    open: u64,
    required: u64,
    ack: Option<u64>,
    pub deadline: Option<u64>,
    pub confirmed: bool,
    issued: [u64; 3],
    receipts: [u64; 3],
    baseline: Option<[u64; 3]>,
    credited: u64,
    normal: Option<u64>,
    lease: u64,
}

impl Opening {
    pub fn start(w: &mut Watch, io: &mut Session, window: &n100_a::Window) -> io::Result<Self> {
        require(
            w.measured && w.revision == 0 && w.demand.is_none(),
            "late hold",
        )?;
        let required = (2 * w.key.hz).div_ceil(256) * 256;
        let mut start = Self {
            next: 0,
            open: required + 512,
            required,
            ack: None,
            deadline: None,
            confirmed: false,
            issued: [0; 3],
            receipts: [0; 3],
            baseline: None,
            credited: 0,
            normal: None,
            lease: window.stop_ns.min(now_ns()? + 20_000 * MS),
        };
        start.issue(w, io, 0)?;
        Ok(start)
    }

    fn issue(&mut self, w: &mut Watch, io: &mut Session, index: usize) -> io::Result<()> {
        let (op, attempt, generation) = [("hold", 1, 1), ("observe", 1, 2), ("open", 2, 3)][index];
        let at = now_ns()?;
        w.expire(at);
        require(
            w.cut.is_none() && w.demand.is_none() && w.revision == 0 && at < self.lease,
            "lost inhibition",
        )?;
        let until = self.lease.min(at + 10 * MS);
        if index < 2 {
            let ticket = w.dsp.assessment.row[5] + 1;
            w.dsp.assessment.setup = Some((ticket, self.next));
            self.ack = Some(ticket);
        }
        self.deadline = Some(until);
        self.issued[index] = at;
        io.send(
            "D_out",
            &json!({"op":op, "owner":"W", "nonce":w.key._launch,
            "pipeline":w.key.pipeline, "attempt":attempt, "generation":generation, "reset":4,
            "floor":self.next, "until":if index == 0 { self.lease } else { until },
            "issued":at, "by":until}),
        )
    }

    fn check_deadline(&self, at: u64, w: &mut Watch) -> Result<(), &'static str> {
        if let Some(end) = self.deadline
            && at >= end
        {
            w.inhibit(
                at,
                Cut {
                    at: end,
                    cause: 1,
                    reason: "expired DSP command",
                },
            );
            return Err("expired DSP command");
        }
        Ok(())
    }

    pub fn service(&mut self, w: &mut Watch, io: &mut Session) -> Result<(), &'static str> {
        let at = now_ns().map_err(|_| "clock")?;
        self.check_deadline(at, w)?;
        if let Some(ticket) = self.ack
            && w.dsp.assessment.setup.is_none()
        {
            let row = w.dsp.assessment.row;
            if row[5] != ticket || row[6] != 3 || row[11] != ticket || row[7] != self.next {
                return Err("unmatched command");
            }
            self.receipts[usize::from(ticket != 1)] = at;
            self.ack = None;
            self.deadline = None;
            io.send("D_out", &json!({"seen":ticket}))
                .map_err(|_| "lost receipt")?;
        }
        let mut bytes = [0; 16 * 8 + 1];
        match io.link("D").read(&mut bytes) {
            Ok(128) => (),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            _ => return Err("incomplete DSP record"),
        }
        let v: [u64; 16] = std::array::from_fn(|i| {
            u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        });
        let [
            ticket,
            through,
            lo,
            hi,
            _,
            _,
            attempt,
            generation,
            reset,
            base,
            credit,
            required,
            pre,
            observable,
            accepted,
            floor,
        ] = v;
        if !w
            .service(at, Some(Step::HeldBlock(v[..6].try_into().unwrap())))
            .map_err(|_| "service")?
        {
            return Err("DSP service");
        }
        let at = now_ns().map_err(|_| "clock")?;
        let row = w.dsp.assessment.row;
        let start = self.next;
        let (identity, expected_floor) = if start == 0 {
            ([1, 2], 0)
        } else if start <= self.open {
            ([2, 3], 256)
        } else {
            ([3, 4], self.open + 256)
        };
        if through != start + 256
            || row[7..9] != [start, through]
            || row[11] != ticket
            || [attempt, generation] != identity
            || floor != expected_floor
            || reset != 4
            || required != self.required
            || observable != 1
            || pre != u64::from(start <= self.open)
            || base != floor + 256
            || credit != through - base
            || accepted != if start < self.open { 0 } else { 256 }
            || self.ack.is_some()
            || at >= self.lease
        {
            return Err("DSP opening evidence");
        }
        self.check_deadline(at, w)?;
        self.next = through;
        if start == 0 {
            self.issue(w, io, 1).map_err(|_| "observe")?;
        } else if start < self.open {
            if start == 256 {
                self.baseline = Some([ticket, through, credit]);
            }
            self.credited = credit;
            if through == self.open {
                if self.baseline.is_none()
                    || credit < self.required
                    || w.dsp.assessment.busy()
                    || w.dsp.assessment.safe_ticket != Some(ticket)
                {
                    return Err("incomplete window");
                }
                self.issue(w, io, 2).map_err(|_| "open")?;
            }
        } else if start == self.open {
            if self.deadline.take().is_none() || w.revision != 0 || w.demand.is_some() {
                return Err("unrequested OPEN");
            }
            self.receipts[2] = at;
        } else if start == self.open + 256 {
            if self.receipts[2] == 0 || w.revision != 0 {
                return Err("premature NORMAL");
            }
            self.normal = Some(start);
            self.confirmed = true;
        } else {
            io.event(
                at,
                "device_input",
                json!({"ticket":ticket,"through":through,"lo_ns":lo,"hi_ns":hi}),
            );
        }
        Ok(())
    }
}
