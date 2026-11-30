// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw-byte reference for the bounded GLOBAL DWORD ADDTID ABI.
//! RDNA2 §12.18.3 p230: scalar_base64 + signed_offset12 + tid*4;
//! §9.1 pp83–84 and §13.8 define signed bytes and encoding fields.
//! Lane-local execution is sound only under the admitted whole-wave-plane
//! restriction: different lanes never access the same mutable word.

pub const FRAME_WORDS: usize = 1152;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub offset: usize,
    pub detail: &'static str,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GLOBAL ADDTID reference byte {:#x}: {}",
            self.offset, self.detail
        )
    }
}
impl std::error::Error for Error {}
fn error(offset: usize, detail: &'static str) -> Error {
    Error { offset, detail }
}
#[derive(Clone, Copy)]
enum Source {
    Register(usize),
    Bits(u32),
}
#[derive(Clone, Copy)]
enum Op {
    Load { dst: usize, displacement: i32 },
    Store { src: usize, displacement: i32 },
    Move { dst: usize, src: Source },
    Vm,
    Vs,
    OtherWait,
    End,
}
fn word(code: &[u8], at: &mut usize) -> Result<u32, Error> {
    let b = code
        .get(*at..*at + 4)
        .ok_or_else(|| error(*at, "truncated instruction or literal"))?;
    *at += 4;
    Ok(u32::from_le_bytes(b.try_into().unwrap()))
}
fn decode(code: &[u8], wave: usize) -> Result<Vec<Op>, Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(error(0, "invalid code length"));
    }
    let mut at = 0;
    let mut ops = Vec::new();
    let mut ended = false;
    let mut initialized = [false; 256];
    initialized[2] = true;
    initialized[3] = true;
    let mut loads = [false; 256];
    let mut store = false;
    while at < code.len() {
        let offset = at;
        if ended {
            return Err(error(offset, "instructions after END"));
        }
        let a = word(code, &mut at)?;
        let op = match a {
            0xbf810000 => Op::End,
            0xbf8c3f70 | 0xbc7d0000 => Op::Vm,
            0xbbfd0000 => Op::Vs,
            0xbf8cc07f | 0xbd7d0000 | 0xbcfd0000 => Op::OtherWait,
            _ if a >> 26 == 55 => {
                let b = word(code, &mut at)?;
                let opcode = (a >> 18) & 127;
                if !matches!(opcode, 22 | 23) || a & 0xfe03f000 != 0xdc008000 {
                    return Err(error(offset, "noncanonical GLOBAL ADDTID format or flags"));
                }
                if b & 0x008000ff != 0 {
                    return Err(error(offset, "nonzero reserved field or VADDR"));
                }
                if (b >> 16) & 127 != 0 {
                    return Err(error(offset, "only synthetic s[0:1] base is admitted"));
                }
                let raw = (a & 4095) as i32;
                let displacement = if raw & 2048 != 0 { raw - 4096 } else { raw };
                let first = 2048i64 + i64::from(displacement);
                let last = first + 4 * (wave as i64 - 1);
                if displacement % (4 * wave as i32) != 0 {
                    return Err(error(offset, "offset is not a whole-wave plane"));
                }
                if first < 0 || last + 4 > 4096 {
                    return Err(error(offset, "address outside global allocation"));
                }
                if opcode == 22 {
                    if b & 0xff00 != 0 {
                        return Err(error(offset, "load DATA must be zero"));
                    }
                    Op::Load {
                        dst: (b >> 24) as usize,
                        displacement,
                    }
                } else {
                    if b >> 24 != 0 {
                        return Err(error(offset, "store VDST must be zero"));
                    }
                    Op::Store {
                        src: ((b >> 8) & 255) as usize,
                        displacement,
                    }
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
                    255 => Source::Bits(word(code, &mut at)?),
                    n @ 256..=511 => Source::Register((n - 256) as usize),
                    _ => return Err(error(offset, "MOV source outside immediate/vector subset")),
                };
                Op::Move {
                    dst: ((a >> 17) & 255) as usize,
                    src,
                }
            }
            _ => return Err(error(offset, "instruction outside GLOBAL ADDTID subset")),
        };
        let ready = |r: usize| r >= 2 && initialized[r] && !loads[r];
        match op {
            Op::Load { dst, .. } => {
                if store {
                    return Err(error(offset, "memory instruction before VS0"));
                }
                if dst < 3 || loads[dst] {
                    return Err(error(offset, "reserved or pending load destination"));
                }
                initialized[dst] = true;
                loads[dst] = true;
            }
            Op::Store { src, .. } => {
                if store {
                    return Err(error(offset, "memory instruction before VS0"));
                }
                if loads.iter().any(|&p| p) {
                    return Err(error(offset, "store before VM0"));
                }
                if !ready(src) {
                    return Err(error(offset, "store source uninitialized or reserved"));
                }
                store = true;
            }
            Op::Move { dst, src } => {
                if dst < 3 || loads[dst] {
                    return Err(error(offset, "reserved or pending MOV destination"));
                }
                if let Source::Register(r) = src
                    && !ready(r)
                {
                    return Err(error(
                        offset,
                        "MOV source uninitialized, reserved or pending",
                    ));
                }
                initialized[dst] = true;
            }
            Op::Vm => loads.fill(false),
            Op::Vs => store = false,
            Op::OtherWait => {}
            Op::End => {
                if store || loads.iter().any(|&p| p) {
                    return Err(error(offset, "END with pending memory traffic"));
                }
                ended = true;
            }
        }
        ops.push(op);
        if ops.len() > 256 {
            return Err(error(offset, "more than 256 decoded instructions"));
        }
    }
    if !ended {
        return Err(error(at, "missing END"));
    }
    if !ops
        .iter()
        .any(|op| matches!(op, Op::Load { .. } | Op::Store { .. }))
    {
        return Err(error(0, "at least one GLOBAL ADDTID operation required"));
    }
    Ok(ops)
}
/// Execute the complete-wave synthetic ABI, returning all memory, output and
/// preserved words. No production instruction, decoder or address helper is used.
/// Errors at offset zero may describe configuration/input rather than code.
pub fn execute(code: &[u8], input: &[u32], wave_size: usize) -> Result<Vec<u32>, Error> {
    if !matches!(wave_size, 32 | 64) {
        return Err(error(0, "wave size must be 32 or 64"));
    }
    if input.is_empty()
        || input.len() > 32 * FRAME_WORDS
        || !input.len().is_multiple_of(FRAME_WORDS)
    {
        return Err(error(
            0,
            "input must contain 1..32 complete 1152-word frames",
        ));
    }
    let ops = decode(code, wave_size)?;
    let mut output = input.to_vec();
    for frame in output.as_chunks_mut::<FRAME_WORDS>().0 {
        for lane in 0..wave_size {
            let mut regs = [0; 256];
            regs[2] = lane as u32;
            regs[3] = frame[1024 + lane];
            for &op in &ops {
                match op {
                    Op::Load { dst, displacement } => {
                        let address = 2048i64 + i64::from(displacement) + 4 * lane as i64;
                        regs[dst] = frame[(address / 4) as usize];
                    }
                    Op::Store { src, displacement } => {
                        let captured = regs[src];
                        let address = 2048i64 + i64::from(displacement) + 4 * lane as i64;
                        frame[(address / 4) as usize] = captured;
                    }
                    Op::Move { dst, src } => {
                        regs[dst] = match src {
                            Source::Register(r) => regs[r],
                            Source::Bits(v) => v,
                        }
                    }
                    Op::Vm | Op::Vs | Op::OtherWait => {}
                    Op::End => break,
                }
            }
            frame[1024 + lane] = regs[3];
        }
    }
    Ok(output)
}
