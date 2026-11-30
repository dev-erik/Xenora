// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent captured-trace oracle for bounded S_MEMREALTIME continuations.
//!
//! Primary derivation: AMD RDNA2 ISA 7.2.3, 7.3, SOP1/SOP2 tables 63/64/67/68,
//! and SMEM tables 73/74. Local LLVM23.1.6 llvm-mc gfx1030 corroborates clock
//! words f4940000|(sdst<<6), 00000000. No production decoder or helpers.
//! This oracle validates a supplied event trace and scalar arithmetic; it does
//! not predict timestamps or establish AMD clock frequency/epoch equivalence.
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub detail: &'static str,
    /// Number of valid clock events consumed before failure. The invalid event
    /// is excluded. Decode/input-shape errors occur before execution.
    pub consumed_samples: usize,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({} samples consumed)",
            self.detail, self.consumed_samples
        )
    }
}
impl std::error::Error for Error {}
fn error(detail: &'static str, consumed_samples: usize) -> Error {
    Error {
        detail,
        consumed_samples,
    }
}
#[derive(Clone, Copy)]
enum Source {
    Reg(usize),
    Bits(u32),
}
#[derive(Clone, Copy)]
enum Inst {
    Clock(usize),
    Mov(usize, Source),
    Add(usize, Source, Source),
    Xor(usize, Source, Source),
    Wait(bool),
    End,
}
fn source(n: u32, literal: Option<u32>) -> Result<Source, Error> {
    Ok(match n {
        0..=31 => Source::Reg(n as usize),
        128..=192 => Source::Bits(n - 128),
        193..=208 => Source::Bits((192i32 - n as i32) as u32),
        240..=248 => Source::Bits(
            [
                0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000, 0x40800000,
                0xc0800000, 0x3e22f983,
            ][(n - 240) as usize],
        ),
        255 => Source::Bits(literal.ok_or(error("truncated literal", 0))?),
        _ => return Err(error("scalar source class", 0)),
    })
}
fn decode(code: &[u8]) -> Result<(Vec<Inst>, usize), Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(error("code size", 0));
    }
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let mut pc = 0;
    let mut clocks = 0;
    let mut insts = Vec::new();
    while pc < words.len() {
        if insts.len() == 256 {
            return Err(error("instruction limit", 0));
        }
        let w = words[pc];
        pc += 1;
        let inst = match w {
            0xbf810000 => {
                if pc != words.len() {
                    return Err(error("trailing code", 0));
                }
                Inst::End
            }
            0xbf8cc07f | 0xbd7d0000 => Inst::Wait(true),
            0xbf8c3f70 | 0xbc7d0000 | 0xbbfd0000 | 0xbcfd0000 => Inst::Wait(false),
            _ if w & !0x1fc0 == 0xf4940000 => {
                let dst = ((w >> 6) & 127) as usize;
                if dst > 30 || !dst.is_multiple_of(2) {
                    return Err(error("clock destination pair", 0));
                }
                if words.get(pc) != Some(&0) {
                    return Err(error("clock second word", 0));
                }
                pc += 1;
                clocks += 1;
                if clocks > 16 {
                    return Err(error("clock count", 0));
                }
                Inst::Clock(dst)
            }
            _ if w & 0xff80ff00 == 0xbe800300 => {
                let dst = ((w >> 16) & 127) as usize;
                if dst > 31 {
                    return Err(error("scalar destination", 0));
                }
                let src = w & 255;
                let literal = if src == 255 {
                    let value = *words.get(pc).ok_or(error("truncated literal", 0))?;
                    pc += 1;
                    Some(value)
                } else {
                    None
                };
                Inst::Mov(dst, source(src, literal)?)
            }
            _ if w & 0xff800000 == 0x80000000 || w & 0xff800000 == 0x89000000 => {
                let dst = ((w >> 16) & 127) as usize;
                if dst > 31 {
                    return Err(error("scalar destination", 0));
                }
                let a = w & 255;
                let b = (w >> 8) & 255;
                if a == 255 && b == 255 {
                    return Err(error("two literal sources", 0));
                }
                let literal = if a == 255 || b == 255 {
                    let value = *words.get(pc).ok_or(error("truncated literal", 0))?;
                    pc += 1;
                    Some(value)
                } else {
                    None
                };
                let a = source(a, literal)?;
                let b = source(b, literal)?;
                if w & 0xff800000 == 0x80000000 {
                    Inst::Add(dst, a, b)
                } else {
                    Inst::Xor(dst, a, b)
                }
            }
            _ => return Err(error("unsupported encoding", 0)),
        };
        insts.push(inst);
    }
    if !matches!(insts.last(), Some(Inst::End)) {
        return Err(error("missing END", 0));
    }
    if clocks == 0 {
        return Err(error("clock count", 0));
    }
    Ok((insts, clocks))
}
fn read(
    src: Source,
    regs: &[Option<u32>; 32],
    pending: &[bool; 32],
    consumed: usize,
) -> Result<u32, Error> {
    match src {
        Source::Bits(bits) => Ok(bits),
        Source::Reg(r) => {
            if pending[r] {
                return Err(error("pending scalar source", consumed));
            }
            regs[r].ok_or(error("uninitialized scalar source", consumed))
        }
    }
}
/// Readback is low/high words from each of two even pair starts in s0..s30.
/// Bounds must have positive width; sample endpoints are inclusive in the
/// same domain as timestamps. Equal successive
/// timestamps are allowed. No host completion implicitly releases LGKM.
pub fn execute(
    code: &[u8],
    timestamps: &[u64],
    bounds: &[[u64; 2]],
    readback_pairs: [u8; 2],
) -> Result<[u32; 4], Error> {
    if readback_pairs
        .iter()
        .any(|r| *r > 30 || !r.is_multiple_of(2))
    {
        return Err(error("readback pair", 0));
    }
    let (insts, count) = decode(code)?;
    if timestamps.len() != count || bounds.len() != count {
        return Err(error("trace length", 0));
    }
    let mut regs = [None; 32];
    let mut pending = [false; 32];
    let mut consumed = 0;
    for inst in insts {
        match inst {
            Inst::Clock(dst) => {
                if pending[dst] || pending[dst + 1] {
                    return Err(error("pending clock destination", consumed));
                }
                let value = timestamps[consumed];
                let [lo, hi] = bounds[consumed];
                if value == 0
                    || value == u64::MAX
                    || lo >= hi
                    || value < lo
                    || value > hi
                    || (consumed > 0 && value < timestamps[consumed - 1])
                {
                    return Err(error("invalid timestamp", consumed));
                }
                // Validate before consuming or publishing either word.
                regs[dst] = Some(value as u32);
                regs[dst + 1] = Some((value >> 32) as u32);
                pending[dst] = true;
                pending[dst + 1] = true;
                consumed += 1;
            }
            Inst::Mov(dst, src) => {
                if pending[dst] {
                    return Err(error("pending scalar destination", consumed));
                }
                regs[dst] = Some(read(src, &regs, &pending, consumed)?);
            }
            Inst::Add(dst, a, b) | Inst::Xor(dst, a, b) => {
                if pending[dst] {
                    return Err(error("pending scalar destination", consumed));
                }
                let a = read(a, &regs, &pending, consumed)?;
                let b = read(b, &regs, &pending, consumed)?;
                regs[dst] = Some(if matches!(inst, Inst::Add(..)) {
                    a.wrapping_add(b)
                } else {
                    a ^ b
                });
                // SCC is not an admitted source; its unobserved side effect cannot
                // influence any instruction in this bounded straight-line domain.
            }
            Inst::Wait(true) => pending.fill(false),
            Inst::Wait(false) => {}
            Inst::End => {
                if pending.iter().any(|v| *v) {
                    return Err(error("pending LGKM at END", consumed));
                }
            }
        }
    }
    let mut output = [0; 4];
    for (slot, pair) in readback_pairs.into_iter().enumerate() {
        for half in 0..2 {
            output[slot * 2 + half] =
                regs[usize::from(pair) + half].ok_or(error("uninitialized readback", consumed))?;
        }
    }
    Ok(output)
}
