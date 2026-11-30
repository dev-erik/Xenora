// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw-byte GWS oracle. RDNA2 §12.13 pp.191–193 supplies
//! resource transitions; round-robin issue and FIFO release are synthetic ABI
//! policy, not AMD fairness guarantees. No production decoder/types are used.
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub &'static str);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Copy)]
enum Operand {
    Bits(u32),
    Vector(usize),
}
#[derive(Clone, Copy)]
enum Instruction {
    Move(usize, Operand),
    Gws {
        opcode: u32,
        resource: usize,
        source: usize,
    },
    Drain,
    OtherWait,
    End,
}
fn take(code: &[u8], at: &mut usize) -> Result<u32, Error> {
    let b = code
        .get(*at..*at + 4)
        .ok_or(Error("truncated instruction"))?;
    *at += 4;
    Ok(u32::from_le_bytes(b.try_into().unwrap()))
}
fn decode(code: &[u8]) -> Result<Vec<Instruction>, Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(Error("stream size outside contract"));
    }
    let mut at = 0;
    let mut ops = Vec::new();
    let mut known = [false; 256];
    known[2] = true;
    known[3] = true;
    let mut pending = false;
    let mut ended = false;
    while at < code.len() {
        if ended {
            return Err(Error("instructions after END"));
        }
        let w = take(code, &mut at)?;
        let op = if w == 0xbf810000 {
            Instruction::End
        } else if matches!(w, 0xbf8cc07f | 0xbd7d0000) {
            Instruction::Drain
        } else if matches!(w, 0xbf8c3f70 | 0xbc7d0000 | 0xbbfd0000 | 0xbcfd0000) {
            Instruction::OtherWait
        } else if w >> 26 == 54 {
            let opcode = (w >> 18) & 255;
            let resource = (w & 65535) as usize;
            let second = take(code, &mut at)?;
            if !(24..=29).contains(&opcode) || w & 0x30000 != 0x20000 || resource > 1 {
                return Err(Error("noncanonical GWS encoding or resource"));
            }
            let has_source = matches!(opcode, 25 | 27 | 29);
            if second > 255 || (!has_source && second != 0) {
                return Err(Error("nonzero unused GWS operands"));
            }
            if (opcode == 29 && resource != 1)
                || (matches!(opcode, 24 | 26 | 27 | 28) && resource != 0)
            {
                return Err(Error("resource mode mismatch"));
            }
            if has_source && !known[second as usize] {
                return Err(Error("uninitialized GWS source"));
            }
            Instruction::Gws {
                opcode,
                resource,
                source: second as usize,
            }
        } else if w & 0xfe01fe00 == 0x7e000200 {
            let dst = ((w >> 17) & 255) as usize;
            if dst < 2 {
                return Err(Error("reserved MOV destination"));
            }
            let src = match w & 511 {
                x @ 128..=192 => Operand::Bits(x - 128),
                x @ 193..=208 => Operand::Bits(0u32.wrapping_sub(x - 192)),
                x @ 240..=248 => Operand::Bits(
                    [
                        0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000,
                        0x40800000, 0xc0800000, 0x3e22f983,
                    ][(x - 240) as usize],
                ),
                255 => Operand::Bits(take(code, &mut at)?),
                x @ 256..=511 if known[(x - 256) as usize] => Operand::Vector((x - 256) as usize),
                _ => return Err(Error("unsupported or uninitialized MOV source")),
            };
            Instruction::Move(dst, src)
        } else {
            return Err(Error("instruction outside GWS subset"));
        };
        if pending && !matches!(op, Instruction::Drain | Instruction::OtherWait) {
            return Err(Error("only waits permitted before LGKM acknowledgement"));
        }
        match op {
            Instruction::Move(dst, _) => known[dst] = true,
            Instruction::Gws { .. } => pending = true,
            Instruction::Drain => pending = false,
            Instruction::End => ended = true,
            Instruction::OtherWait => {}
        }
        ops.push(op);
        if ops.len() > 256 {
            return Err(Error("too many decoded instructions"));
        }
    }
    if !ended {
        return Err(Error("missing END"));
    }
    Ok(ops)
}
#[derive(Default)]
struct Resource {
    count: u32,
    flag: bool,
    initialized: bool,
    queue: VecDeque<usize>,
    enqueued: u32,
    woken: u32,
    generations: u32,
}
struct Wave {
    pc: usize,
    request: Option<usize>,
    ready: bool,
    ended: bool,
    registers: Vec<[u32; 32]>,
}
impl Wave {
    fn new(input: [u32; 32]) -> Self {
        let mut registers = vec![[0; 32]; 256];
        registers[2] = std::array::from_fn(|i| i as u32);
        registers[3] = input;
        Self {
            pc: 0,
            request: None,
            ready: false,
            ended: false,
            registers,
        }
    }
}
fn enqueue(r: &mut Resource, w: usize) {
    r.queue.push_back(w);
    r.enqueued += 1;
}
fn wake(r: &mut Resource, waves: &mut [Wave; 3]) -> bool {
    if let Some(w) = r.queue.pop_front() {
        waves[w].ready = true;
        r.woken += 1;
        true
    } else {
        false
    }
}
fn issue(
    op: u32,
    rid: usize,
    w: usize,
    value: u32,
    resources: &mut [Resource; 2],
    waves: &mut [Wave; 3],
) -> Result<(), u32> {
    // Validate before mutation. Runtime diagnostic convention: the failed issue
    // counts as a step but does not retire or create a request/resource change.
    // The synthetic barrier contract fixes both initial count and reload to 1;
    // semaphore initialization independently admits 0 or 1.
    if (op == 25 && (value > 1 || (rid == 1 && value != 1)))
        || (op == 27 && value > 3)
        || (op == 29 && value != 1)
    {
        return Err(4);
    }
    if op == 25 {
        if waves.iter().any(|v| v.request == Some(rid)) {
            return Err(3);
        }
    } else if !resources[rid].initialized {
        return Err(3);
    }
    if op == 24 && resources[rid].count != 0 {
        return Err(3);
    }
    let increment = match op {
        26 => 1,
        27 => value,
        _ => 0,
    };
    if resources[rid].count + increment > 1024 {
        return Err(4);
    }
    waves[w].request = Some(rid);
    waves[w].ready = true;
    let r = &mut resources[rid];
    match op {
        25 => {
            r.count = value;
            r.flag = false;
            r.initialized = true;
        }
        24 | 26 | 27 => {
            r.count = if op == 24 {
                r.queue.len() as u32
            } else {
                r.count + increment
            };
            while r.count > 0 && wake(r, waves) {
                r.count -= 1;
            }
        }
        28 => {
            if r.count > 0 {
                r.count -= 1;
            } else {
                waves[w].ready = false;
                enqueue(r, w);
            }
        }
        29 => {
            waves[w].ready = false;
            // Every barrier arrival is enqueued, including the triggering wave,
            // following the two ENQUEUE branches in the AMD pseudocode.
            enqueue(r, w);
            if r.count == 0 {
                r.flag = !r.flag;
                r.count = 1;
                r.generations += 1;
                while wake(r, waves) {}
            } else {
                r.count -= 1;
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
/// Execute independently decoded streams under the frozen synthetic schedule.
/// Returns the entire 160-word ABI, including partial state on runtime failure.
/// Admission errors are separate from runtime status words (0..4).
///
/// Diagnostic convention: enqueued/woken count actual queue insertions/removals
/// (all barrier arrivals, only blocked P); INIT retains cumulative diagnostics.
/// Runtime failures count their attempted instruction but leave PC at the fault
/// without applying the rejected operation, as specified by the frozen GPU ABI.
pub fn execute(
    streams: [&[u8]; 3],
    input: &[[u32; 32]; 3],
    step_budget: u32,
) -> Result<[u32; 160], Error> {
    if !(1..=4096).contains(&step_budget) {
        return Err(Error("step budget outside 1..4096"));
    }
    let programs = [
        decode(streams[0])?,
        decode(streams[1])?,
        decode(streams[2])?,
    ];
    if !programs
        .iter()
        .flatten()
        .any(|op| matches!(op, Instruction::Gws { .. }))
    {
        return Err(Error("no GWS instruction"));
    }
    if programs
        .iter()
        .filter(|ops| {
            ops.iter()
                .any(|op| matches!(op, Instruction::Gws { opcode: 29, .. }))
        })
        .count()
        > 2
    {
        return Err(Error("barrier appears in more than two streams"));
    }
    let mut waves = std::array::from_fn(|w| Wave::new(input[w]));
    let mut resources: [Resource; 2] = std::array::from_fn(|_| Resource::default());
    let mut cursor = 0;
    let mut steps = 0;
    let status = loop {
        if waves.iter().all(|w| w.ended) {
            break 0;
        }
        if steps == step_budget {
            break 2;
        }
        let next = (0..3).map(|d| (cursor + d) % 3).find(|&w| {
            !waves[w].ended
                && !(matches!(programs[w][waves[w].pc], Instruction::Drain)
                    && waves[w].request.is_some()
                    && !waves[w].ready)
        });
        let Some(w) = next else {
            break 1;
        };
        let instruction = programs[w][waves[w].pc];
        steps += 1;
        cursor = (w + 1) % 3;
        match instruction {
            Instruction::End => waves[w].ended = true,
            Instruction::OtherWait => {}
            Instruction::Drain => {
                waves[w].request = None;
                waves[w].ready = false;
            }
            Instruction::Move(dst, src) => {
                let value = match src {
                    Operand::Bits(v) => [v; 32],
                    Operand::Vector(r) => waves[w].registers[r],
                };
                waves[w].registers[dst] = value;
            }
            Instruction::Gws {
                opcode,
                resource,
                source,
            } => {
                let value = waves[w].registers[source][0];
                if let Err(status) = issue(opcode, resource, w, value, &mut resources, &mut waves) {
                    break status;
                }
            }
        }
        // Retirement follows successful execution, including a blocked GWS
        // issue. Its following LGKM wait stalls until the request is ready.
        waves[w].pc += 1;
    };
    let mut out = [0; 160];
    for (w, wave) in waves.iter().enumerate() {
        out[w * 32..w * 32 + 32].copy_from_slice(&wave.registers[3]);
        out[112 + w * 4..116 + w * 4].copy_from_slice(&[
            wave.pc as u32,
            u32::from(wave.request.is_some()),
            u32::from(wave.ready),
            u32::from(wave.ended),
        ]);
    }
    out[96] = status;
    out[97] = steps;
    for (i, r) in resources.iter().enumerate() {
        out[98 + i * 7..105 + i * 7].copy_from_slice(&[
            r.count,
            u32::from(r.flag),
            u32::from(r.initialized),
            r.queue.iter().fold(0, |mask, &w| mask | (1 << w)),
            r.enqueued,
            r.woken,
            r.generations,
        ]);
    }
    Ok(out)
}
