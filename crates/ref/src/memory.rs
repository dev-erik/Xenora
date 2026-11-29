// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent bounded GLOBAL/FLAT/SCRATCH execution (AMD RDNA2 §§9,12.18).
//! No production decoder, ISA types, or compiler helpers are used. Alignment is
//! the synthetic contract's DWORD_STRICT-style policy, not a universal GPU rule.
use super::{
    DecodedInstruction, Op, ReferenceError, Source, WaveConfig, WaveLaunch, WaveSize, error,
};

const FRAME_WORDS: usize = 24;
const GLOBAL_BYTES: usize = 64;
const SCRATCH_BYTES: usize = 32;

// Return transfer bytes, store direction, signed extension, and a retained-half
// selector (0 = low, 1 = high). D16 destinations always occupy one whole VGPR.
fn layout(opcode: u8) -> Option<(usize, bool, bool, Option<u32>)> {
    Some(match opcode {
        8 => (1, false, false, None),
        9 => (1, false, true, None),
        10 => (2, false, false, None),
        11 => (2, false, true, None),
        12..=15 => ([4, 8, 16, 12][usize::from(opcode - 12)], false, false, None),
        24..=27 => (
            if opcode < 26 { 1 } else { 2 },
            true,
            false,
            (opcode % 2 == 1).then_some(1),
        ),
        28..=31 => ([4, 8, 16, 12][usize::from(opcode - 28)], true, false, None),
        32..=37 => (
            if opcode < 36 { 1 } else { 2 },
            false,
            matches!(opcode, 34 | 35),
            Some(u32::from(opcode % 2)),
        ),
        _ => return None,
    })
}

pub(super) fn decode(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated memory instruction"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let segment = ((first >> 14) & 3) as u8;
    let opcode = ((first >> 18) & 127) as u8;
    let (size, store, _, _) =
        layout(opcode).ok_or_else(|| error(offset, "unsupported memory opcode"))?;
    if segment == 3 || (segment == 1 && !(8..=13).contains(&opcode)) {
        return Err(error(
            offset,
            "unsupported memory segment or scratch opcode",
        ));
    }
    // Cache policy, LDS transfer, reserved bit25, reserved bit55, and all
    // noncanonical scalar addresses fail closed. LLVM encodes unused FLAT SADDR
    // as NULL too. Store VDST and load DATA are unused and must be zero.
    if first >> 26 != 55
        || first & 0x02033000 != 0
        || (segment == 0 && first & (1 << 11) != 0)
        || (second >> 16) & 255 != 125
        || (store && second >> 24 != 0)
        || (!store && (second >> 8) & 255 != 0)
    {
        return Err(error(offset, "noncanonical memory fields"));
    }
    let data = if store {
        (second >> 8) as u8
    } else {
        (second >> 24) as u8
    };
    let address = second as u8;
    if usize::from(data) + size.div_ceil(4) > 256 || (segment != 1 && address == 255) {
        return Err(error(offset, "memory register span exceeds v255"));
    }
    let immediate = (first & 4095) as i16;
    let displacement = if segment == 0 {
        immediate
    } else {
        (immediate << 4) >> 4
    };
    Ok((
        Op::Memory {
            segment,
            opcode,
            address,
            data,
            displacement,
        },
        8,
    ))
}

enum Transfer {
    Load { register: usize, values: Vec<u32> },
    Store { address: usize, bytes: Vec<u8> },
}
struct Pending {
    transfer: Transfer,
    vm: bool,
    vs: bool,
    lgkm: bool,
}
impl Pending {
    fn blocks(&self, register: usize) -> bool {
        matches!(&self.transfer, Transfer::Load { register: first, values } if (*first..*first + values.len()).contains(&register))
    }
}
fn read(
    register: u8,
    registers: &[Option<u32>; 256],
    pending: &Option<Pending>,
    offset: usize,
) -> Result<u32, ReferenceError> {
    if register < 2 {
        return Err(error(
            offset,
            "memory ABI address registers cannot be read as data",
        ));
    }
    if pending
        .as_ref()
        .is_some_and(|p| p.blocks(usize::from(register)))
    {
        return Err(error(offset, "memory load destination is pending"));
    }
    registers[usize::from(register)].ok_or_else(|| error(offset, "memory operand is uninitialized"))
}

pub(super) fn execute(
    program: &[DecodedInstruction],
    code: &[u8],
    input: &[u32],
    config: WaveConfig,
) -> Result<Vec<u32>, ReferenceError> {
    if !input.len().is_multiple_of(FRAME_WORDS) {
        return Err(error(
            0,
            "memory input must contain complete 24-word frames",
        ));
    }
    let lanes = input.len() / FRAME_WORDS;
    if config.launch == WaveLaunch::FullWavesRequired && !lanes.is_multiple_of(config.size.lanes())
    {
        return Err(error(
            0,
            "memory full waves count logical frames, not words",
        ));
    }
    if config.size == WaveSize::Wave64 && config.launch != WaveLaunch::FullWavesRequired {
        return Err(error(0, "Wave64 memory requires full waves"));
    }
    if !program.last().is_some_and(|i| i.op == Op::End) {
        return Err(error(code.len(), "memory program requires s_endpgm"));
    }
    for instruction in program {
        match instruction.op {
            Op::Memory { .. } | Op::WaitRead | Op::WaitWrite | Op::WaitLgkm => {}
            Op::Move(..) => {
                let first = u32::from_le_bytes(
                    code[instruction.offset..instruction.offset + 4]
                        .try_into()
                        .unwrap(),
                );
                if first & 0xfe01fe00 != 0x7e000200 {
                    return Err(error(
                        instruction.offset,
                        "memory program requires plain V_MOV_B32",
                    ));
                }
            }
            Op::End if instruction.offset + instruction.byte_len == code.len() => {}
            _ => {
                return Err(error(
                    instruction.offset,
                    "instruction outside full-EXEC memory contract",
                ));
            }
        }
    }
    let mut output = Vec::with_capacity(input.len());
    for (lane, frame) in input.as_chunks::<FRAME_WORDS>().0.iter().enumerate() {
        let mut memory: Vec<u8> = frame.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut registers = [None; 256];
        registers[0] = Some((lane * GLOBAL_BYTES) as u32);
        registers[1] = Some(0);
        registers[2] = Some(0);
        let mut pending: Option<Pending> = None;
        for instruction in program {
            let offset = instruction.offset;
            match instruction.op {
                Op::Move(dst, src) => {
                    if dst < 2 || pending.as_ref().is_some_and(|p| p.blocks(usize::from(dst))) {
                        return Err(error(offset, "write to reserved or pending memory VGPR"));
                    }
                    if dst == 2 && !matches!(src, Source::Immediate(_)) {
                        return Err(error(offset, "scratch offset requires a constant move"));
                    }
                    let value = match src {
                        Source::Immediate(value) => value,
                        Source::Register(register) => read(register, &registers, &pending, offset)?,
                    };
                    registers[usize::from(dst)] = Some(value);
                }
                Op::Memory {
                    segment,
                    opcode,
                    address,
                    data,
                    displacement,
                } => {
                    if pending.is_some() {
                        return Err(error(offset, "memory transfer before prior completion"));
                    }
                    if data < 3 || address != if segment == 1 { 2 } else { 0 } {
                        return Err(error(offset, "memory operands outside frame ABI"));
                    }
                    let (size, store, signed, half) = layout(opcode).unwrap();
                    let local = if segment == 1 {
                        i64::from(registers[2].unwrap())
                    } else {
                        0
                    } + i64::from(displacement);
                    let limit = if segment == 1 {
                        SCRATCH_BYTES
                    } else {
                        GLOBAL_BYTES
                    };
                    if local < 0 || local + size as i64 > limit as i64 {
                        return Err(error(offset, "memory span outside lane window"));
                    }
                    let local = local as usize;
                    if !local.is_multiple_of(size.min(4)) {
                        return Err(error(offset, "memory address violates bounded alignment"));
                    }
                    let byte_address = local + if segment == 1 { GLOBAL_BYTES } else { 0 };
                    let transfer = if store {
                        let mut bytes = Vec::with_capacity(size);
                        for word in 0..size.div_ceil(4) {
                            let value = read(data + word as u8, &registers, &pending, offset)?;
                            let value = if half == Some(1) { value >> 16 } else { value };
                            bytes.extend(value.to_le_bytes());
                        }
                        bytes.truncate(size);
                        Transfer::Store {
                            address: byte_address,
                            bytes,
                        }
                    } else {
                        let raw = &memory[byte_address..byte_address + size];
                        let values = if size >= 4 {
                            raw.as_chunks::<4>()
                                .0
                                .iter()
                                .map(|v| u32::from_le_bytes(*v))
                                .collect()
                        } else {
                            let value = if signed {
                                if size == 1 {
                                    i32::from(raw[0] as i8) as u32
                                } else {
                                    i32::from(i16::from_le_bytes([raw[0], raw[1]])) as u32
                                }
                            } else if size == 1 {
                                u32::from(raw[0])
                            } else {
                                u32::from(u16::from_le_bytes([raw[0], raw[1]]))
                            };
                            let value = if let Some(half) = half {
                                let old = read(data, &registers, &pending, offset)?;
                                let shift = half * 16;
                                (old & !(65535 << shift)) | ((value & 65535) << shift)
                            } else {
                                value
                            };
                            vec![value]
                        };
                        Transfer::Load {
                            register: usize::from(data),
                            values,
                        }
                    };
                    pending = Some(Pending {
                        transfer,
                        vm: !store,
                        vs: store,
                        lgkm: segment == 0,
                    });
                }
                Op::WaitRead | Op::WaitWrite | Op::WaitLgkm => {
                    if let Some(p) = pending.as_mut() {
                        match instruction.op {
                            Op::WaitRead => p.vm = false,
                            Op::WaitWrite => p.vs = false,
                            Op::WaitLgkm => p.lgkm = false,
                            _ => unreachable!(),
                        }
                        if !p.vm && !p.vs && !p.lgkm {
                            match pending.take().unwrap().transfer {
                                Transfer::Load { register, values } => {
                                    for (i, value) in values.into_iter().enumerate() {
                                        registers[register + i] = Some(value);
                                    }
                                }
                                Transfer::Store { address, bytes } => {
                                    memory[address..address + bytes.len()].copy_from_slice(&bytes)
                                }
                            }
                        }
                    }
                }
                Op::End => {
                    if pending.is_some() {
                        return Err(error(offset, "memory transfer pending at termination"));
                    }
                }
                _ => unreachable!("validated memory program"),
            }
        }
        output.extend(
            memory
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b)),
        );
    }
    Ok(output)
}
