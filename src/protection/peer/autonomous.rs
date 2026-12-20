//! Only F's private libtest build links the sibling timing library. The
//! original peer recipe has no such dependency or extra entry point.
#![allow(unexpected_cfgs)] // private rustc --cfg carmilla_autonomous

#[cfg(carmilla_autonomous)]
use super::*;

#[cfg(carmilla_autonomous)]
thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }

pub(super) fn clock(logical: u64) -> u64 {
    #[cfg(carmilla_autonomous)]
    if ACTIVE.get() {
        return n100_a::now_ns().expect("MONOTONIC out of range");
    }
    logical
}

pub(super) fn active() -> bool {
    #[cfg(carmilla_autonomous)]
    return ACTIVE.get();
    #[cfg(not(carmilla_autonomous))]
    false
}

#[cfg(carmilla_autonomous)]
#[test]
#[ignore = "private held F fixture"]
fn application() {
    ACTIVE.set(true);
    serve(false).unwrap()
}

#[cfg(not(carmilla_autonomous))]
pub(super) fn run(_: &mut super::Worker) -> crate::Res<()> {
    Err("autonomous entry unavailable".into())
}

#[cfg(carmilla_autonomous)]
pub(super) fn run(w: &mut Worker) -> Res<()> {
    use n100_a::{autonomous::Session, now_ns};
    use std::io::{Read, Write};
    let mut io = Session::open(&["input", "W"])?;
    let stimulus = io.stimulus();
    let peak = stimulus["peak"] == true;
    let suppress = stimulus["suppress"] == true;
    let pause = stimulus["pause_ns"].as_u64().unwrap_or_default();
    let skip = stimulus["skip"] == true;
    let initial_delay = stimulus["initial_delay_ns"].as_u64();
    let pending = stimulus["unfinished"] == true;
    let withhold = stimulus["withhold_pcm"] == true;
    let guard_only = stimulus["withhold_conversion"] == true;
    let s = &w.history.record.scope;
    let window = io.start(&s.nonce, s.rate as u32, &[], None)?;
    if let Some(duration) = initial_delay {
        io.sleep(window.start_ns + duration)?;
    }
    let mut bytes = [0; N * 16];
    let mut used = 0;
    let mut pcm = 0u64;
    let mut music_ended = false;
    let mut deadline = window.stop_ns;
    loop {
        let wake = io.wait(deadline, &[], &["input"])?;
        if io.stopped() || wake.service_ns >= deadline {
            if !io.stopped() && deadline < window.stop_ns {
                io.failed_point(wake.service_ns, "capture_expired", deadline);
            }
            w.hold();
            break;
        }
        let n = io.link("input").read(&mut bytes[used..])?;
        if n == 0 {
            return Err("writer lost".into());
        }
        used += n;
        if used != bytes.len() {
            continue;
        }
        used = 0;
        let available = now_ns()?;
        let mut frames: Frames = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let from = 16 * i + 4 * j;
                i32::from_le_bytes(bytes[from..from + 4].try_into().unwrap())
            })
        });
        // Inspect every received lane before mutation. The first quiet
        // seed has no source coordinate. A retired music pair stays silent.
        let mut present = [false; 2];
        if let Some(plan) = io.plan() {
            let first = w.through.saturating_sub(N as u64);
            present = [frames[0][0] != 0, frames[0][2] != 0];
            let mut valid = present[1] == (plan.combined && w.through > 0);
            let joined = w.through > 0 && first >= plan.music_start;
            if joined && !present[0] {
                music_ended = true;
            }
            valid &= !present[0] || joined && !music_ended;
            for (i, row) in frames.iter().enumerate() {
                for (pair, &active) in present.iter().enumerate() {
                    let expected = if active {
                        let position = first + i as u64;
                        n100_a::plan::marker(
                            plan.seed,
                            if pair == 0 {
                                position.saturating_sub(plan.music_start)
                            } else {
                                position
                            },
                            pair == 1,
                        )
                    } else {
                        [0, 0]
                    };
                    valid &= row[pair * 2..pair * 2 + 2] == expected;
                }
            }
            if !valid {
                w.fail(now_ns()?);
                io.failed_point(available, "marker_mismatch", first);
                break;
            }
        }
        let second = w.through == N as u64;
        let sum = frames.iter().flatten().map(|&v| i64::from(v)).sum::<i64>();
        io.point(
            available,
            "capture",
            [
                w.through,
                sum as u64,
                frames[0][0] as u64,
                frames[0][1] as u64,
                frames[37][0] as u64,
                frames[255][1] as u64,
                0,
                0,
            ],
        );
        if second && skip {
            break;
        }
        if second && peak {
            frames[37][0] = i32::MIN;
            io.point(now_ns()?, "stimulus", [293, 0, 0, 0, 0, 0, 0, 0]);
        }
        let begin = now_ns()?;
        if begin >= deadline {
            break;
        }
        w.reserve(begin, N as u64)?;
        let ticket = w.assessment.words[5];
        io.point(
            now_ns()?,
            "reserved",
            [ticket, w.through, begin, available, 0, 0, 0, 0],
        );
        if second && pending {
            break;
        }
        if second && pause != 0 {
            io.sleep((begin + pause).min(deadline))?;
        }
        let now = now_ns()?;
        if now >= deadline || now >= w.history.record.span.deadline {
            w.fail(now);
            break;
        }
        SUPPRESS.set(second && suppress);
        if w.gate != Gate::Held || w.process(now, &frames, None)? {
            return Err("held worker produced signal".into());
        }
        SUPPRESS.set(false);
        let [guard, history, publication, converted] = w.measured;
        let row = w.assessment.words;
        let veto = trip(|t| t.page.words);
        io.point(
            guard,
            "assessment",
            [
                ticket,
                row[6],
                row[7],
                row[8],
                w.through,
                w.nonzero as u64,
                0,
                0,
            ],
        );
        io.point(
            history,
            "history",
            [ticket, row[11], w.through, publication, row[10], 0, 0, 0],
        );
        if veto[8] != 0 {
            io.point(
                veto[6],
                "veto",
                [
                    veto[5],
                    veto[7],
                    veto[8],
                    veto[9],
                    trip(|t| t.published),
                    0,
                    0,
                    0,
                ],
            );
            break;
        }
        if converted == 0 || !w.history.covered() || w.sink.pending() || row[6] != 1 {
            w.fail(now_ns()?);
            break;
        }
        io.point(
            converted,
            "held_conversion",
            [
                ticket,
                w.sink.conversions,
                N as u64,
                LANES as u64,
                0,
                0,
                0,
                0,
            ],
        );
        if let Some(plan) = io.plan() {
            let first = w.through.saturating_sub(2 * N as u64);
            if present[0] {
                io.prefix(false, converted, first, first - plan.music_start, N as u64);
            }
            if present[1] {
                io.prefix(true, converted, first, first, N as u64);
            }
            io.span("guard", begin, guard);
            io.span("conversion", guard, converted);
        }
        deadline = (begin + 30_000_000).min(window.stop_ns);
        if second && withhold {
            // Omit PCM and optionally the conversion observation. Neither
            // missing observation earns any new time.
            let mut record = [0; 48];
            let reported = if guard_only { 0 } else { converted };
            for (dst, word) in record
                .chunks_exact_mut(8)
                .zip([ticket, pcm, 0, 0, guard, reported])
            {
                dst.copy_from_slice(&word.to_le_bytes());
            }
            if io.link("W").write(&record)? != record.len() {
                return Err("progress channel".into());
            }
            break;
        }
        // Separate synthetic device observation. No signal offer, OPEN or
        // physical consumption is implied by the verified zero conversion.
        let lo = now_ns()?;
        if lo >= deadline {
            break;
        }
        pcm += N as u64;
        let hi = now_ns()?;
        io.point(
            hi,
            "scripted_pcm",
            [ticket, pcm, lo, hi, guard, converted, 0, 0],
        );
        let mut record = [0; 48];
        for (dst, word) in record
            .chunks_exact_mut(8)
            .zip([ticket, pcm, lo, hi, guard, converted])
        {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        if io.link("W").write(&record)? != record.len() {
            return Err("progress channel".into());
        }
    }
    w.hold();
    io.finish(window.stop_ns)?;
    if let Some(p) = w.pipeline.take() {
        p.dispose()?;
    }
    Ok(())
}
