// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent bounded normalized 1D R32_FLOAT sampling reference.
//! Sources (consulted as specifications, no upstream implementation copied):
//! AMD RDNA2 ISA §§8.2.4–5, 12.16:
//! https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf
//! LLVM llvmorg-20.1.8 SIInstrFormats.td (MIMGe_gfx10), AMDGPUBaseInfo.cpp
//! (getAddrSizeMIMGOp), and MIMGInstructions.td. G16 1D uses TWO words.
//! Comparison direction is the configured SYNTHETIC LESS_EQUAL contract,
//! not an independently established AMD sampler equation.
//! Microsoft SampleCmp documents shader reference compared against texel and
//! no [0,1] clamping for floating resources. Nearest centers reduce exactly to
//! ordinal + signed offset, then edge saturation. This is a restricted oracle,
//! not hardware validation or a general LOD/filtering implementation.
use crate::{DecodedInstruction, Op, ReferenceError, Source, WaveConfig, WaveLaunch, error};

pub(super) fn accepts(op: u8) -> bool {
    matches!(op,32..=38|40..=63|104..=111|162|163|170|171|178|179|186|187|232..=234)
}
// Normalize G16 and CD opcode variants for this zero-gradient, single-mip subset.
fn ordinary(op: u8) -> u8 {
    match op {
        162 | 163 | 170 | 171 | 178 | 179 | 186 | 187 => op - 128,
        104..=111 => [34, 35, 42, 43, 50, 51, 58, 59][usize::from(op - 104)],
        232..=234 => [34, 35, 42][usize::from(op - 232)],
        _ => op,
    }
}
pub(super) fn decode(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated sample"))?;
    let a = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let b = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = (((a >> 18) & 127) | ((a & 1) << 7)) as u8;
    // Canonical DIM=1D, DMASK=R, normalized, 32-bit coordinates/results, no NSA.
    if !accepts(opcode) || a & !0x01fc0001 != 0xf0000100 || b & 0xfc000000 != 0 {
        return Err(error(offset, "noncanonical bounded sample fields"));
    }
    Ok((
        Op::ImageSampleMemory {
            opcode,
            address: b as u8,
            data: (b >> 8) as u8,
            resource: (((b >> 16) & 31) * 4) as u8,
            sampler: (((b >> 21) & 31) * 4) as u8,
        },
        8,
    ))
}
#[derive(Clone, Copy)]
enum Step {
    Move(u8, Source),
    Sample {
        dst: u8,
        index: usize,
        reference: Option<u32>,
    },
    Store {
        src: u8,
        index: usize,
    },
    ReadWait,
    WriteWait,
}
fn positive_normal(bits: u32) -> bool {
    (0x00800000..=0x7f7fffff).contains(&bits)
}

pub(super) fn execute(
    program: &[DecodedInstruction],
    code: &[u8],
    input: &[u32],
    config: WaveConfig,
) -> Result<Vec<u32>, ReferenceError> {
    if input.is_empty() || !input.len().is_multiple_of(24) {
        return Err(error(
            0,
            "sample input must contain complete 24-word frames",
        ));
    }
    let lanes = input.len() / 24;
    if config.launch == WaveLaunch::FullWavesRequired && !lanes.is_multiple_of(config.size.lanes())
    {
        return Err(error(0, "sample input requires complete waves"));
    }
    if !program.last().is_some_and(|i| i.op == Op::End) {
        return Err(error(code.len(), "sample program requires explicit end"));
    }
    // Validate the whole stream and known operands before evaluating any texels.
    let mut known = [None; 256];
    known[2] = Some(0);
    let mut initialized = [false; 256];
    initialized[2] = true;
    let mut pending: Option<(bool, u8)> = None;
    let mut steps = vec![];
    for inst in program {
        let at = inst.offset;
        let read = |r: u8| -> Result<(), ReferenceError> {
            if r < 2 || !initialized[usize::from(r)] || pending == Some((true, r)) {
                Err(error(
                    at,
                    "sample register uninitialized, reserved or pending",
                ))
            } else {
                Ok(())
            }
        };
        match inst.op {
            Op::Move(dst, src) => {
                let first = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
                if first & 0xfe01fe00 != 0x7e000200 || dst < 2 || pending == Some((true, dst)) {
                    return Err(error(at, "sample requires plain MOV to available VGPR"));
                }
                let value = match src {
                    Source::Immediate(v) => Some(v),
                    Source::Register(r) => {
                        read(r)?;
                        known[usize::from(r)]
                    }
                };
                known[usize::from(dst)] = value;
                initialized[usize::from(dst)] = true;
                steps.push(Step::Move(dst, src));
            }
            Op::ImageSampleMemory {
                opcode,
                address,
                data,
                resource,
                sampler,
            } => {
                if pending.is_some() || address < 2 || data < 2 || resource != 0 || sampler != 16 {
                    return Err(error(
                        at,
                        "sample resources, registers or pending transfer outside contract",
                    ));
                }
                let op = ordinary(opcode);
                let suffix = op & 7;
                let offset = op >= 48;
                let bias = matches!(suffix, 5 | 6);
                let compare = op & 8 != 0;
                let gradients = matches!(suffix, 2 | 3);
                let tail = matches!(suffix, 1 | 3 | 4 | 6);
                let count = 1
                    + usize::from(offset)
                    + usize::from(bias)
                    + usize::from(compare)
                    + 2 * usize::from(gradients)
                    + usize::from(tail);
                let start = usize::from(address);
                if start + count > 256 {
                    return Err(error(at, "sample address span exceeds v255"));
                }
                let mut args = vec![];
                for (r, value) in known.iter().enumerate().skip(start).take(count) {
                    read(r as u8)?;
                    args.push(
                        value.ok_or_else(|| error(at, "sample addresses must be compile-known"))?,
                    );
                }
                let mut i = 0;
                let delta = if offset {
                    let bits = args[i];
                    i += 1;
                    if bits > 63 {
                        return Err(error(at, "offset has nonzero unused bits"));
                    }
                    ((bits as i32) << 26) >> 26
                } else {
                    0
                };
                if bias {
                    if args[i] != 0 {
                        return Err(error(at, "bias must be positive zero"));
                    }
                    i += 1;
                }
                let reference = if compare {
                    let value = args[i];
                    i += 1;
                    if !positive_normal(value) {
                        return Err(error(
                            at,
                            "comparison reference must be finite positive normal",
                        ));
                    }
                    Some(value)
                } else {
                    None
                };
                if gradients {
                    if args[i] != 0 || args[i + 1] != 0 {
                        return Err(error(at, "both full gradient words must be positive zero"));
                    }
                    i += 2;
                }
                let center = (0..16)
                    .find(|n| (((2 * n + 1) as f32) / 32.0).to_bits() == args[i])
                    .ok_or_else(|| {
                        error(at, "coordinate must be an exact normalized texel center")
                    })?;
                i += 1;
                if tail && args[i] != 0 {
                    return Err(error(at, "LOD or clamp must be positive zero"));
                }
                let index = (center + delta).clamp(0, 15) as usize;
                // All operands captured before an overlapping destination is invalidated.
                known[usize::from(data)] = None;
                initialized[usize::from(data)] = true;
                pending = Some((true, data));
                steps.push(Step::Sample {
                    dst: data,
                    index,
                    reference,
                });
            }
            Op::ImageMemory {
                opcode: 9,
                address,
                data,
                resource: 8,
                dmask: 1,
                returning: false,
            } => {
                if pending.is_some() || address < 2 || address == 255 || data < 2 {
                    return Err(error(
                        at,
                        "output store registers or pending transfer outside contract",
                    ));
                }
                read(address)?;
                read(address + 1)?;
                read(data)?;
                let index = known[usize::from(address)]
                    .filter(|v| *v < 8)
                    .ok_or_else(|| error(at, "output coordinate must be known 0..7"))?
                    as usize;
                if known[usize::from(address) + 1] != Some(0) {
                    return Err(error(at, "output mip must be known zero"));
                }
                pending = Some((false, 0));
                steps.push(Step::Store {
                    src: data,
                    index: 16 + index,
                });
            }
            Op::WaitRead => {
                if pending.is_some_and(|p| p.0) {
                    pending = None;
                }
                steps.push(Step::ReadWait);
            }
            Op::WaitWrite => {
                if pending.is_some_and(|p| !p.0) {
                    pending = None;
                }
                steps.push(Step::WriteWait);
            }
            Op::End if at + inst.byte_len == code.len() && pending.is_none() => {}
            _ => {
                return Err(error(
                    at,
                    "operation outside dedicated sample program or unfinished transfer",
                ));
            }
        }
    }
    // Immutable texture preflight is deliberately independent of numerical execution:
    // validate ALL sixteen source cells of EVERY frame, even unobserved texels.
    if input
        .as_chunks::<24>()
        .0
        .iter()
        .any(|f| f[..16].iter().any(|v| !positive_normal(*v)))
    {
        return Err(error(
            0,
            "sample source requires positive normal finite float texels",
        ));
    }
    let mut result = input.to_vec();
    for frame in result.as_chunks_mut::<24>().0 {
        let mut regs = [0u32; 256];
        let mut load = None;
        let mut store = None;
        for step in &steps {
            match *step {
                Step::Move(dst, src) => {
                    regs[usize::from(dst)] = match src {
                        Source::Immediate(v) => v,
                        Source::Register(r) => regs[usize::from(r)],
                    }
                }
                Step::Sample {
                    dst,
                    index,
                    reference,
                } => {
                    // Positive finite IEEE encodings have the same unsigned ordering.
                    let value = reference.map_or(frame[index], |r| {
                        if r <= frame[index] { 0x3f800000 } else { 0 }
                    });
                    load = Some((dst, value));
                }
                Step::Store { src, index } => store = Some((index, regs[usize::from(src)])),
                Step::ReadWait => {
                    if let Some((dst, v)) = load.take() {
                        regs[usize::from(dst)] = v;
                    }
                }
                Step::WriteWait => {
                    if let Some((index, v)) = store.take() {
                        frame[index] = v;
                    }
                }
            }
        }
    }
    Ok(result)
}
