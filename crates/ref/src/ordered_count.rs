// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent lane0-only DS_ORDERED_COUNT reference. RDNA2 §12.13 p198
//! and LLVM GFX10 CountDw=1 intersect under EXEC=1 and captured source=1.
//! Launch IDs are synthetic 0,1,2. Round-robin execution and grants attached
//! to issue steps are adapter policy, not an AMD scheduling guarantee.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub stream: Option<usize>,
    pub offset: Option<usize>,
    pub reason: &'static str,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ordered reference stream {:?}, byte {:?}: {}",
            self.stream, self.offset, self.reason
        )
    }
}
impl std::error::Error for Error {}
fn error(stream: Option<usize>, offset: Option<usize>, reason: &'static str) -> Error {
    Error {
        stream,
        offset,
        reason,
    }
}
#[derive(Clone, Copy)]
enum Source {
    Register(usize),
    Bits(u32),
}
#[derive(Clone, Copy)]
enum Op {
    Move(usize, Source),
    Ordered { dst: usize, src: usize },
    Lgkm,
    Exp,
    OtherWait,
    End,
}
fn word(code: &[u8], at: &mut usize, stream: usize) -> Result<u32, Error> {
    let b = code
        .get(*at..*at + 4)
        .ok_or_else(|| error(Some(stream), Some(*at), "truncated instruction or literal"))?;
    *at += 4;
    Ok(u32::from_le_bytes(b.try_into().unwrap()))
}
fn decode(code: &[u8], stream: usize) -> Result<Vec<Op>, Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(error(Some(stream), None, "invalid code length"));
    }
    let mut at = 0;
    let mut ops = Vec::new();
    let mut ended = false;
    let mut requests = 0;
    let mut initialized = [false; 256];
    initialized[2] = true;
    let mut constants = [None; 256];
    constants[2] = Some(1u32);
    let mut destination = None;
    let mut locked = None;
    while at < code.len() {
        let offset = at;
        let fail = |reason| error(Some(stream), Some(offset), reason);
        if ended {
            return Err(fail("instructions after END"));
        }
        let a = word(code, &mut at, stream)?;
        let op = match a {
            0xbf810000 => Op::End,
            0xbd7d0000 | 0xbf8cc07f => Op::Lgkm,
            0xbcfd0000 => Op::Exp,
            0xbf8c3f70 | 0xbc7d0000 | 0xbbfd0000 => Op::OtherWait,
            0xd8fe0300 => {
                let b = word(code, &mut at, stream)?;
                if b & 0x00ffff00 != 0 {
                    return Err(fail("nonzero unused ordered DATA fields"));
                }
                Op::Ordered {
                    dst: (b >> 24) as usize,
                    src: (b & 255) as usize,
                }
            }
            _ if a & 0xfe01fe00 == 0x7e000200 => {
                let src = match a & 511 {
                    n @ 128..=192 => Source::Bits(n - 128),
                    n @ 193..=208 => Source::Bits(0u32.wrapping_sub(n - 192)),
                    n @ 240..=248 => Source::Bits(
                        [
                            0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000,
                            0x40800000, 0xc0800000, 0x3e22f983,
                        ][(n - 240) as usize],
                    ),
                    255 => Source::Bits(word(code, &mut at, stream)?),
                    n @ 256..=511 => Source::Register((n - 256) as usize),
                    _ => return Err(fail("MOV source outside immediate/vector subset")),
                };
                Op::Move(((a >> 17) & 255) as usize, src)
            }
            _ => return Err(fail("instruction outside canonical ordered-count subset")),
        };
        match op {
            Op::Move(dst, src) => {
                if dst < 2 || destination == Some(dst) || locked == Some(dst) {
                    return Err(fail("MOV destination reserved, LGKM-pending or EXP-locked"));
                }
                let value = match src {
                    Source::Bits(v) => Some(v),
                    Source::Register(r) => {
                        if r < 2 || !initialized[r] || destination == Some(r) {
                            return Err(fail("MOV source reserved, uninitialized or LGKM-pending"));
                        }
                        constants[r]
                    }
                };
                initialized[dst] = true;
                constants[dst] = value;
            }
            Op::Ordered { dst, src } => {
                if requests != 0 {
                    return Err(fail("exactly one ordered request per stream"));
                }
                if dst < 2 || src < 2 || !initialized[src] || constants[src] != Some(1) {
                    return Err(fail(
                        "ordered source must be proven one; registers must be v2..v255",
                    ));
                }
                requests += 1;
                initialized[dst] = true;
                constants[dst] = None;
                destination = Some(dst);
                locked = Some(src);
            }
            Op::Lgkm => destination = None,
            Op::Exp => locked = None,
            Op::OtherWait => {}
            Op::End => {
                if destination.is_some() || locked.is_some() {
                    return Err(fail("END requires both LGKM and EXP acknowledgement"));
                }
                ended = true;
            }
        }
        ops.push(op);
        if ops.len() > 256 {
            return Err(fail("more than 256 instructions"));
        }
    }
    if !ended {
        return Err(error(Some(stream), Some(at), "missing END"));
    }
    if requests != 1 {
        return Err(error(
            Some(stream),
            None,
            "exactly one ordered request per stream",
        ));
    }
    Ok(ops)
}
struct Wave {
    pc: usize,
    regs: [u32; 256],
    ended: bool,
    issued: bool,
    granted: bool,
    dst: usize,
    lgkm: bool,
    exp: bool,
}
impl Wave {
    fn new() -> Self {
        let mut regs = [0; 256];
        regs[2] = 1;
        Self {
            pc: 0,
            regs,
            ended: false,
            issued: false,
            granted: false,
            dst: 0,
            lgkm: false,
            exp: false,
        }
    }
}
/// Return all 32 report words for the frozen EXEC1/count1/one-final-request ABI.
/// Invalid byte programs, budgets and initial counters return admission errors.
/// Runtime attempts count as steps; only successful instructions retire their PC.
pub fn execute(streams: [&[u8]; 3], counter: u32, budget: u32) -> Result<[u32; 32], Error> {
    if !(1..=4096).contains(&budget) {
        return Err(error(None, None, "budget must be 1..4096"));
    }
    if counter > u32::MAX - 3 {
        return Err(error(
            None,
            None,
            "initial counter would overflow three increments",
        ));
    }
    let programs = [
        decode(streams[0], 0)?,
        decode(streams[1], 1)?,
        decode(streams[2], 2)?,
    ];
    let mut waves: [Wave; 3] = std::array::from_fn(|_| Wave::new());
    let mut results = [0; 3];
    let mut current = counter;
    let mut cursor = 0;
    let mut next = 0;
    let mut steps = 0;
    let mut arrival = 0;
    let mut arrived = 0;
    let mut ineligible = 0;
    let status = loop {
        if waves.iter().all(|w| w.ended) {
            break 0;
        }
        if steps == budget {
            break 2;
        }
        let runnable = (0..3).map(|d| (cursor + d) % 3).find(|&w| {
            let wave = &waves[w];
            if wave.ended {
                return false;
            }
            match programs[w].get(wave.pc) {
                Some(Op::Lgkm) => !wave.lgkm || wave.granted,
                Some(Op::Exp) => !wave.exp || wave.granted,
                _ => true,
            }
        });
        let Some(w) = runnable else {
            break 1;
        };
        steps += 1;
        let Some(&op) = programs[w].get(waves[w].pc) else {
            break 3;
        };
        match op {
            Op::Move(dst, src) => {
                let value = match src {
                    Source::Register(r) => waves[w].regs[r],
                    Source::Bits(v) => v,
                };
                waves[w].regs[dst] = value;
            }
            Op::Ordered { dst, src } => {
                // Defensive checks precede mutation; admission already proves these.
                if waves[w].issued || waves[w].regs[src] != 1 || next >= 3 || current == u32::MAX {
                    break 3;
                }
                waves[w].issued = true;
                waves[w].dst = dst;
                waves[w].lgkm = true;
                waves[w].exp = true;
                arrival |= ((w + 1) as u32) << (2 * arrived);
                arrived += 1;
                if w != next {
                    ineligible += 1;
                }
                // Grant launch order, never arrival order. Both completion
                // obligations survive grant until their respective waits.
                while next < 3 && waves[next].issued {
                    results[next] = current;
                    waves[next].regs[waves[next].dst] = current;
                    current += 1;
                    waves[next].granted = true;
                    next += 1;
                }
            }
            Op::Lgkm => waves[w].lgkm = false,
            Op::Exp => waves[w].exp = false,
            Op::OtherWait => {}
            Op::End => {
                if waves[w].lgkm || waves[w].exp || !waves[w].granted {
                    break 3;
                }
                waves[w].ended = true;
            }
        }
        waves[w].pc += 1;
        cursor = (w + 1) % 3;
    };
    let mut report = [0; 32];
    report[..3].copy_from_slice(&results);
    report[3] = current;
    report[4] = status;
    report[5] = steps;
    report[6] = next as u32;
    report[10] = arrival;
    report[11] = arrived;
    report[18] = ineligible;
    for (i, w) in waves.iter().enumerate() {
        let bit = 1 << i;
        report[12 + i] = w.pc as u32;
        if w.issued {
            report[7] |= bit;
        }
        if w.granted {
            report[8] |= bit;
        }
        if w.issued && !w.granted {
            report[9] |= bit;
        }
        if w.lgkm {
            report[15] |= bit;
        }
        if w.exp {
            report[16] |= bit;
        }
        if w.ended {
            report[17] |= bit;
        }
    }
    Ok(report)
}
