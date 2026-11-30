// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent bounded shared-LDS oracle, with no production decoder dependency.
//! AMD RDNA2 ISA §12.13 DS61/62: one atomic +/-popcount(valid mask),
//! broadcasting the pre-operation value; §4.3 provides workgroup rendezvous.
//! Synthetic ABI: two full Wave32s, 64 lane inputs/outputs, 16 shared counters,
//! then 48 preserved words. Each workgroup occupies 128 words.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const FRAME_WORDS: usize = 128;
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub workgroup_size: usize,
    /// Maximum distinct scheduling states explored per workgroup; exhaustion fails.
    pub max_states: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            workgroup_size: 64,
            max_states: 10_000,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub &'static str);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug)]
enum Source {
    Literal(u32),
    Register(u8),
}
#[derive(Clone, Copy, Debug)]
enum Op {
    Move(u8, Source),
    Atomic { add: bool, dst: u8, counter: usize },
    Lgkm,
    Unrelated,
    Barrier,
    End,
}
fn word(code: &[u8], at: usize) -> Result<u32, Error> {
    let bytes = code
        .get(at..at + 4)
        .ok_or(Error("truncated instruction or literal"))?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}
fn decode(code: &[u8]) -> Result<Vec<Op>, Error> {
    if code.is_empty() || code.len() > 1024 {
        return Err(Error("code requires 1..1024 bytes"));
    }
    let mut result = vec![];
    let mut at = 0;
    let mut ended = false;
    while at < code.len() {
        if ended {
            return Err(Error("instruction follows end"));
        }
        let a = word(code, at)?;
        at += 4;
        let op = match a {
            0xbf810000 => {
                ended = true;
                Op::End
            }
            0xbf8a0000 => Op::Barrier,
            0xbf8cc07f | 0xbd7d0000 => Op::Lgkm,
            0xbf8c3f70 | 0xbc7d0000 | 0xbbfd0000 | 0xbcfd0000 => Op::Unrelated,
            _ if a >> 26 == 54 && matches!((a >> 18) & 255, 61 | 62) => {
                let b = word(code, at)?;
                at += 4;
                let offset = a & 65535;
                if a & 0x30000 != 0 || b & 0xffffff != 0 || offset % 4 != 0 || offset > 60 {
                    return Err(Error(
                        "DS requires LDS, aligned offset 0..60 and zero unused operands",
                    ));
                }
                Op::Atomic {
                    add: (a >> 18) & 255 == 62,
                    dst: (b >> 24) as u8,
                    counter: offset as usize / 4,
                }
            }
            _ if a & 0xfe01fe00 == 0x7e000200 => {
                let src = match a & 511 {
                    n @ 128..=192 => Source::Literal(n - 128),
                    n @ 193..=208 => Source::Literal(0u32.wrapping_sub(n - 192)),
                    n @ 240..=248 => Source::Literal(
                        [
                            0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000,
                            0x40800000, 0xc0800000, 0x3e22f983,
                        ][(n - 240) as usize],
                    ),
                    255 => {
                        let value = word(code, at)?;
                        at += 4;
                        Source::Literal(value)
                    }
                    n @ 256..=511 => Source::Register((n - 256) as u8),
                    _ => return Err(Error("MOV source outside immediate/vector contract")),
                };
                Op::Move(((a >> 17) & 255) as u8, src)
            }
            _ => return Err(Error("instruction outside shared LDS contract")),
        };
        result.push(op);
        if result.len() > 256 {
            return Err(Error("more than 256 instructions"));
        }
    }
    if !ended {
        return Err(Error("missing end"));
    }
    Ok(result)
}
fn validate(program: &[Op]) -> Result<([u64; 16], [u64; 16]), Error> {
    let mut initialized = [false; 256];
    initialized[2] = true;
    initialized[3] = true;
    let mut pending = None;
    let mut adds = [0; 16];
    let mut subs = [0; 16];
    let mut transfers = 0;
    for &op in program {
        match op {
            Op::Move(dst, src) => {
                if dst < 2 || pending == Some(dst) {
                    return Err(Error("MOV destination reserved or pending"));
                }
                if let Source::Register(r) = src
                    && (r < 2 || !initialized[r as usize] || pending == Some(r))
                {
                    return Err(Error("MOV source uninitialized, reserved or pending"));
                }
                initialized[dst as usize] = true;
            }
            Op::Atomic { add, dst, counter } => {
                if pending.is_some() {
                    return Err(Error("second DS issue while pending"));
                }
                if dst < 2 {
                    return Err(Error("DS destination reserved"));
                }
                pending = Some(dst);
                initialized[dst as usize] = true;
                transfers += 1;
                if add {
                    adds[counter] += 64;
                } else {
                    subs[counter] += 64;
                }
            }
            Op::Lgkm => pending = None,
            Op::Unrelated => {}
            Op::Barrier | Op::End => {
                if pending.is_some() {
                    return Err(Error("barrier or end with pending LGKM"));
                }
            }
        }
    }
    if transfers == 0 {
        return Err(Error("requires shared counter operation"));
    }
    Ok((adds, subs))
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Wave {
    pc: usize,
    registers: BTreeMap<u8, [u32; 32]>,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    waves: [Wave; 2],
    counters: [u32; 16],
}
// Local instructions cannot affect another wave. Collapse them between atomic
// scheduling points. Admission already checked every pending-register hazard.
fn local(wave: &mut Wave, program: &[Op]) {
    loop {
        match program[wave.pc] {
            Op::Move(dst, src) => {
                let value = match src {
                    Source::Literal(v) => [v; 32],
                    Source::Register(r) => wave.registers[&r],
                };
                wave.registers.insert(dst, value);
            }
            Op::Lgkm | Op::Unrelated => {}
            _ => break,
        }
        wave.pc += 1;
    }
}
fn normalize(state: &mut State, program: &[Op]) {
    loop {
        for w in &mut state.waves {
            local(w, program);
        }
        if state
            .waves
            .iter()
            .all(|w| matches!(program[w.pc], Op::Barrier))
        {
            for w in &mut state.waves {
                w.pc += 1;
            }
        } else {
            break;
        }
    }
}
fn enumerate(program: &[Op], frame: &[u32], limit: usize) -> Result<Vec<Vec<u32>>, Error> {
    let waves = std::array::from_fn(|wave| {
        let mut registers = BTreeMap::new();
        registers.insert(2, std::array::from_fn(|i| (wave * 32 + i) as u32));
        registers.insert(3, frame[wave * 32..wave * 32 + 32].try_into().unwrap());
        Wave { pc: 0, registers }
    });
    let mut start = State {
        waves,
        counters: frame[64..80].try_into().unwrap(),
    };
    normalize(&mut start, program);
    let mut seen = BTreeSet::new();
    seen.insert(start.clone());
    if limit == 0 {
        return Err(Error("state limit exceeded"));
    }
    let mut todo = vec![start];
    let mut outputs = BTreeSet::new();
    while let Some(state) = todo.pop() {
        if state.waves.iter().all(|w| matches!(program[w.pc], Op::End)) {
            let mut output = frame.to_vec();
            for (i, wave) in state.waves.iter().enumerate() {
                output[i * 32..i * 32 + 32].copy_from_slice(&wave.registers[&3]);
            }
            output[64..80].copy_from_slice(&state.counters);
            outputs.insert(output);
            continue;
        }
        let mut progress = false;
        for wave in 0..2 {
            if let Op::Atomic { add, dst, counter } = program[state.waves[wave].pc] {
                progress = true;
                let mut next = state.clone();
                let old = next.counters[counter];
                next.counters[counter] = if add {
                    old.checked_add(32)
                } else {
                    old.checked_sub(32)
                }
                .ok_or(Error("counter arithmetic overflow or underflow"))?;
                next.waves[wave].registers.insert(dst, [old; 32]);
                next.waves[wave].pc += 1;
                normalize(&mut next, program);
                if !seen.contains(&next) {
                    if seen.len() >= limit {
                        return Err(Error("state limit exceeded"));
                    }
                    seen.insert(next.clone());
                    todo.push(next);
                }
            }
        }
        if !progress {
            return Err(Error("unmatched barrier or invalid schedule"));
        }
    }
    Ok(outputs.into_iter().collect())
}
/// Complete allowed 128-word outputs, separately for each independent workgroup.
/// No cross-group Cartesian product and no loss of within-group correlations.
pub fn permitted_outcomes(
    code: &[u8],
    input: &[u32],
    config: Config,
) -> Result<Vec<Vec<Vec<u32>>>, Error> {
    if config.workgroup_size != 64 {
        return Err(Error("requires exactly two full Wave32s"));
    }
    if input.is_empty() || input.len() > 4096 || !input.len().is_multiple_of(FRAME_WORDS) {
        return Err(Error("requires 1..32 complete 128-word frames"));
    }
    let program = decode(code)?;
    let (adds, subs) = validate(&program)?;
    // Conservative admission bounds independently protect every possible prefix.
    for frame in input.as_chunks::<FRAME_WORDS>().0 {
        for c in 0..16 {
            let initial = u64::from(frame[64 + c]);
            if initial < subs[c] || initial + adds[c] > u64::from(u32::MAX) {
                return Err(Error("counter arithmetic may overflow or underflow"));
            }
        }
    }
    input
        .as_chunks::<FRAME_WORDS>()
        .0
        .iter()
        .map(|frame| enumerate(&program, frame, config.max_states))
        .collect()
}
/// Verify a whole output against correlated allowed states, not independent lane sets.
pub fn verify_output(
    code: &[u8],
    input: &[u32],
    output: &[u32],
    config: Config,
) -> Result<(), Error> {
    if output.len() != input.len() {
        return Err(Error("output length differs from input"));
    }
    let groups = permitted_outcomes(code, input, config)?;
    for (allowed, actual) in groups
        .iter()
        .zip(output.as_chunks::<FRAME_WORDS>().0.iter())
    {
        if !allowed
            .iter()
            .any(|candidate| candidate.as_slice() == actual.as_slice())
        {
            return Err(Error("output is not a permitted complete workgroup state"));
        }
    }
    Ok(())
}
