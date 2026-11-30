// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent DS ADDTID interpreter. AMD RDNA2 §12.13:
//! LDS_BASE + OFFSET1:OFFSET0 + M0[15:0] + TID*4.
//! Here LDS_BASE is a private 1024-byte allocation, immutable synthetic M0=0;
//! TID is the logical lane modulo the explicitly selected wave width.
use crate::{DecodedInstruction, Op, ReferenceError, Source, WaveConfig, WaveLaunch, error};
pub(super) fn decode(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated ADDTID"))?;
    let a = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let b = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = ((a >> 18) & 255) as u8;
    let store = opcode == 176;
    if a >> 26 != 54
        || !matches!(opcode, 176 | 177)
        || a & 0x30000 != 0
        || b & if store { 0xffff00ff } else { 0x00ffffff } != 0
    {
        return Err(error(offset, "noncanonical ADDTID fields"));
    }
    Ok((
        Op::LocalThreadMemory {
            opcode,
            data: if store {
                (b >> 8) as u8
            } else {
                (b >> 24) as u8
            },
            offset: a as u16,
        },
        8,
    ))
}
enum Event {
    Read(usize, u32),
    Write(usize, u32),
}
pub(super) fn execute(
    program: &[DecodedInstruction],
    code: &[u8],
    input: &[u32],
    config: WaveConfig,
) -> Result<Vec<u32>, ReferenceError> {
    let width = config.size.lanes();
    if input.is_empty() || !input.len().is_multiple_of(264) || input.len() / 264 > 128 {
        return Err(error(0, "ADDTID needs 1..128 complete 264-word frames"));
    }
    let lanes = input.len() / 264;
    if config.launch == WaveLaunch::FullWavesRequired && !lanes.is_multiple_of(width) {
        return Err(error(0, "ADDTID requires complete waves"));
    }
    if !program.last().is_some_and(|i| i.op == Op::End) {
        return Err(error(code.len(), "ADDTID requires termination"));
    }
    // Check the entire stream; no branch can bypass the separate allocation contract.
    for i in program {
        match i.op {
            Op::LocalThreadMemory { offset, data, .. } => {
                if data < 2 || offset % 4 != 0 || usize::from(offset) + width * 4 > 1024 {
                    return Err(error(
                        i.offset,
                        "ADDTID register or whole-wave span outside private LDS",
                    ));
                }
            }
            Op::Move(dst, _) => {
                let w = u32::from_le_bytes(code[i.offset..i.offset + 4].try_into().unwrap());
                if dst < 2 || w & 0xfe01fe00 != 0x7e000200 {
                    return Err(error(i.offset, "ADDTID requires plain available MOV"));
                }
            }
            Op::WaitLgkm | Op::MemoryControl { kind: 7, .. } => {}
            Op::End if i.offset + i.byte_len == code.len() => {}
            _ => {
                return Err(error(
                    i.offset,
                    "instruction outside dedicated ADDTID program",
                ));
            }
        }
    }
    let mut result = input.to_vec();
    for (lane, frame) in result.as_chunks_mut::<264>().0.iter_mut().enumerate() {
        let mut regs = [None; 256];
        regs[2] = Some(0);
        let mut pending = None;
        for i in program {
            let read = |r: u8| {
                if r < 2 || matches!(pending,Some(Event::Read(dst,_))if dst==usize::from(r)) {
                    Err(error(i.offset, "ADDTID source reserved or pending"))
                } else {
                    regs[usize::from(r)]
                        .ok_or_else(|| error(i.offset, "ADDTID source uninitialized"))
                }
            };
            match i.op {
                Op::Move(dst, src) => {
                    if matches!(pending,Some(Event::Read(r,_))if r==usize::from(dst)) {
                        return Err(error(i.offset, "MOV overwrites pending ADDTID result"));
                    }
                    let value = match src {
                        Source::Immediate(v) => v,
                        Source::Register(r) => read(r)?,
                    };
                    regs[usize::from(dst)] = Some(value);
                }
                Op::LocalThreadMemory {
                    opcode,
                    data,
                    offset,
                } => {
                    if pending.is_some() {
                        return Err(error(i.offset, "ADDTID requires prior LGKM completion"));
                    }
                    let index = usize::from(offset) / 4 + lane % width;
                    pending = Some(if opcode == 176 {
                        Event::Write(index, read(data)?)
                    } else {
                        Event::Read(usize::from(data), frame[index])
                    });
                }
                Op::WaitLgkm | Op::MemoryControl { kind: 7, .. } => match pending.take() {
                    Some(Event::Read(dst, v)) => regs[dst] = Some(v),
                    Some(Event::Write(index, v)) => frame[index] = v,
                    None => {}
                },
                Op::End => {
                    if pending.is_some() {
                        return Err(error(i.offset, "ADDTID event pending at termination"));
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(result)
}
